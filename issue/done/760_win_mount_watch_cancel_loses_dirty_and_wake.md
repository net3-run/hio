# 760 Windows `mount_watch_next` 异步快照取消或出错时丢失 `dirty`/`missed` 与并发等待唤醒
优先级: P1
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/mount/mod.rs:223-257`（`WinDriver::mount_watch_next`）
  - `kernel/win/src/mount/watch_table.rs:148-153,185-196`（`MountState::mark_dirty`、`MountState::take_notify`）
- 证据：
  1. `mount_watch_next` 先在 `poll_mount_notify` 内通过 `inner.mount.take_notify(watch.id)`（`mount/mod.rs:180`）消耗槽位的 `dirty` 与 `missed` 标志并推进 `slot.seen_gen`（`watch_table.rs:185-196`），随后挂起在 `offload.run_blocking(snapshot_mount_li).await`（`mount/mod.rs:237-240`）。
  2. 若调用方在 `snapshot_mount_li.await` 期间取消（`drop`）该 future（卷快照专门走 offload 以防 SMB/WebDAV 超时，因此超时或 `select!` 取消窗口真实存在），`match snap { Err(err) => ... }`（`mount/mod.rs:241-250`）不会执行，`slot.dirty` 保持 `false` 且 `watch.prev_li` 未更新，已消费的通知（含首次全量快照）被永久丢弃。
  3. 即使 `snapshot_mount_li` 返回 `Err(err)`（`mount/mod.rs:243-249`），`mark_dirty(watch.id)`（`watch_table.rs:149-153`）也只重设 `slot.dirty = true`，未恢复已被 `take_notify` 清零的 `missed` 溢出标志；且当同一 `WinMountWatch` 存在 `#591` 引入的并发等待（任务 A 取走 `dirty` 后任务 B 再次停靠到 `slot.wait`，随后任务 A 取消或出错）时，重设 `dirty = true` 未唤醒 `slot.wait` 中停靠的任务 B，导致任务 B 在槽位已标脏后继续永久挂起。
- 影响：异步快照期间取消或失败会吞掉卷变更/溢出通知甚至首次全量快照，并可导致同一 `WinMountWatch` 上的并发等待者丢失唤醒。

## 目标
- 在 `take_notify` 消费通知后至 `diff_mount_snapshot` 真正落地前，任何失败或取消都必须原子恢复槽位的 `dirty` 与 `missed` 状态，并唤醒当前停靠在该槽位上的全部并发等待者。

## 改法
- 在 `kernel/win/src/mount/watch_table.rs` 中将 `take_notify` 返回值改为 `Option<(bool, bool)>`（`(missed, had_notify)`，其中 `had_notify = delta > 0`），并将 `MountState::mark_dirty(&mut self, id: usize)` 替换为 `restore_pending(&mut self, id: usize, missed: bool, had_notify: bool, out_waker_li: &mut Vec<Waker>)`：若槽位仍存在，先检查 `if missed || (had_notify && slot.dirty) { slot.missed = true; }`（防止 offload 期间又来新通知时因本轮取消而丢失溢出标志），再设置 `slot.dirty = true`，并调用 `slot.wait.drain(out_waker_li)` 排空并发等待者。
- 在 `kernel/win/src/mount/mod.rs` 中为 `mount_watch_next` 新增局部 RAII 守卫 `SnapshotGuard<'a> { driver: &'a WinDriver, id: usize, missed: bool, had_notify: bool, armed: bool }`：在 `poll_mount_notify` 返回 `Ok((missed, had_notify))` 后立即构造（同时覆盖 `self.offload()` 返回 `Err` 的路径），在调用 `diff_mount_snapshot` 前显式置 `armed = false`；其 `Drop` 在 `armed` 时通过 `driver.inner().try_borrow_mut()` 调用 `restore_pending(self.id, self.missed, self.had_notify, &mut waker_li)`，并在借用释放后逐个唤醒 `waker_li`。删除原 `Err(err)` 分支中的手工 `mark_dirty` 调用，由守卫统一覆盖出错与取消两条路径。

## 验收
- 在 `kernel/win/tests/unit/mount.rs` 新增 `restore_pending_preserves_missed_and_wakes_waiters` 测试，验证 `missed` 保留、offload 期间新通知到来后取消触发 `missed` 置位以及 `WaitSet` 并发等待者全部被唤醒。
- 在 `kernel/win/tests/mount.rs` 新增并发取消回归测试：在 `mount_watch_next` 消费初始或通知快照后、等待 offload 期间取消 future，验证后续 `mount_watch_next` 仍立即产出完整事件且并发第二路等待不会被永久挂起。
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --tests --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/testRun.js -H <win_host> -p hio_win --all-features`

标签: windows, mount, cancellation, wake, soundness

## 结论
- 将 `MountState::take_notify` 调整为返回 `Option<(bool, bool)>`（`(missed, had_notify)`），以 `restore_pending` 替代 `mark_dirty` 恢复 `dirty`、在 `missed || (had_notify && slot.dirty)` 时保留/升级 `missed` 并排空唤醒 `slot.wait`，并在 `WinDriver::mount_watch_next` 中通过 `SnapshotGuard` 覆盖 offload 失败与 future 取消。
- 在 `kernel/win/tests/unit/mount.rs` 与 `kernel/win/tests/mount.rs` 新增回归测试。
- 验证：`bun tool/winCheck.js`、`bun tool/sliceCheck.js` 与远端真机 `bun tool/testRun.js -H winyx -p hio_win --all-features`（注：`testRun.js` 在代码审查仅修改 `bench/suite` 之前执行）全部通过。
