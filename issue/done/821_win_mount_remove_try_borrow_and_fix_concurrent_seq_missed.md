# 821 Windows `MountWatch` 清除 `try_borrow_mut` 防御兜底并补齐双取消溢出与乱序防倒退
优先级: P1
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/mount/mod.rs:63-80,96-111`（`MountWaitGuard::drop` 与 `SnapshotGuard::drop` 使用 `try_borrow_mut()`）
  - `kernel/win/src/mount/mod.rs:114-123,254-284`（`WinMountWatch` 缺少 `seq` 乱序防倒退）
  - `kernel/win/src/mount/watch_table.rs:148-207`（`take_notify` 在快照提交前推进 `slot.seen_gen`）
- 证据：
  1. `MountWaitGuard::drop` 与 `SnapshotGuard::drop` 使用 `try_borrow_mut()` 静默吞掉 `DriverInner` 借用冲突，与同文件 `close_inner`（`mod.rs:135-144`）“直接 `borrow_mut()` 暴露拓扑错误”矛盾，违背禁内部静默兜底铁律。
  2. `take_notify` 提前写 `slot.seen_gen = self.generation`：若通知 1 消费后取消（期间无新通知），下轮 `take_notify` 见 `delta == 0` 返回 `had_notify == false`，随后 offload 期间到达通知 2 并再次取消时，`restore_pending` 误判 `missed = false`（两次通知间实际无任何快照落地）。
  3. `WinMountWatch` 缺少 `MacMountWatch`（`kernel/mac/src/mount.rs:288-329`）的 `next_seq`/`prev_seq` 序防倒退，同一句柄两路并发 offload 乱序完成时旧快照会覆盖新 `prev_li`。
- 影响：
  - 单核拓扑错误被静默掩盖；连续两次 offload 取消折叠时丢失 `missed` 溢出标志；并发 `mount_watch_next` 乱序返回时倒退挂载基线。

## 目标
- 移除 `MountWaitGuard::drop` 与 `SnapshotGuard::drop` 的 `try_borrow_mut()` 防御兜底；仅在快照真正提交时单调推进 `slot.seen_gen`，并为 `WinMountWatch` 增加 `next_seq`/`prev_seq` 防乱序旧快照覆盖基线。

## 改法
- 在 `kernel/win/src/mount/watch_table.rs`：
  - `take_notify(&mut self, id: usize) -> Option<(bool, u64)>` 计算 `delta = self.generation.wrapping_sub(slot.seen_gen)` 与 `missed = slot.missed || delta > 1`，清零 `slot.dirty` 与 `slot.missed` 但**不推进** `slot.seen_gen`，返回 `Some((missed, self.generation))`。
  - 新增 `commit_notify(&mut self, id: usize, taken_gen: u64)`：仅当槽位存在且 `taken_gen` 严格新于 `slot.seen_gen`（`taken_gen != slot.seen_gen && taken_gen.wrapping_sub(slot.seen_gen) < (1u64 << 63)`）时更新 `slot.seen_gen = taken_gen`。
  - 精简 `restore_pending(&mut self, id: usize, missed: bool, out_waker_li: &mut Vec<Waker>)`（不再需要 `had_notify` 参数）。
- 在 `kernel/win/src/mount/mod.rs`：
  - `MountWaitGuard::drop` 与 `SnapshotGuard::drop` 直接调用 `self.driver.inner().borrow_mut()`（仍在释放 `RefMut` 后再 `drop(stale)` / `waker.wake()`）。
  - `WinMountWatch` 新增 `next_seq: Cell<u64>`、`prev_seq: Cell<u64>`、`claim_seq` 与 `apply_snapshot`（参照 `MacMountWatch`，首次或 `seq > prev_seq` 时推进 `prev_seq` 并调用 `diff_mount_snapshot`）。
  - `mount_watch_next` 在 `poll_mount_notify` 返回 `(missed, taken_gen)` 后构建 `SnapshotGuard { driver, id, missed, armed: true }`，在提交 `offload` 前调用 `watch.claim_seq()`；`offload` 返回后先 `snap_guard.armed = false`，若 `seq <= watch.prev_seq.get()` 则直接 `continue`（不提交旧世代也不覆盖基线），否则先调用 `self.inner().borrow_mut().mount.commit_notify(watch.id, taken_gen)` 再 `watch.apply_snapshot(...)`。
- 在 `kernel/win/tests/unit/mount.rs` 更新 `generation_gap_reports_overflow` 与 `restore_pending_preserves_missed_and_wakes_waiters`（补充双取消折叠溢出用例与 `apply_snapshot` 乱序防倒退用例）。

## 验收
- `cargo +nightly clippy -p hio_win --tests --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths` 通过。
- `bun tool/winCheck.js` 与 `bun tool/testRun.js -H winyx -p hio_win --all-features` 通过。

标签: windows, mount, soundness, cancellation, seq

## 结论
- 在 `kernel/win/src/mount/mod.rs` 移除 `MountWaitGuard::drop` 与 `SnapshotGuard::drop` 的 `try_borrow_mut()` 防御兜底，改为直接 `borrow_mut()`（仍在释放 `RefMut` 后释放/唤醒 waker），并为 `WinMountWatch` 补齐 `next_seq`/`prev_seq`、`claim_seq` 与 `apply_snapshot` 防乱序旧快照覆盖基线。
- 在 `kernel/win/src/mount/watch_table.rs` 将 `take_notify` 改为不提前推进 `slot.seen_gen` 并返回 `(missed, self.generation)`，新增单调的 `commit_notify` 仅在真实提交快照时推进 `seen_gen`，精简 `restore_pending` 移除 `had_notify` 参数，彻底解决双取消丢失溢出标志问题。
- 在 `kernel/win/tests/unit/mount.rs` 与 `kernel/win/tests/mount.rs` 补充双取消溢出、单调提交与乱序丢弃测试（重命名测试符合无复数规范）。
- 验证：`bun tool/winCheck.js`、`./gate.sh --strict` 与 Windows 真机 `bun tool/testRun.js -H winyx -p hio_win --all-features` 全部通过。
