# 410 macOS 挂载监听并发等待互相覆盖且取消后者会丢失唤醒
优先级: P1
批次: R5
前置依赖: 无

## 现象
- 位置：
  - `kernel/mac/src/mount.rs:104-111`（`MountSlot` 仅保存单个 `waker: Option<Waker>` 与 `waker_gen: u64`）
  - `kernel/mac/src/mount.rs:162-173`（`MountState::mark_all` 仅 `slot.waker.take()` 唤醒单个等待者）
  - `kernel/mac/src/mount.rs:207-211,250-263`（`MacMountWatch::close_inner` 与 `apply_close` 仅取出单个 `waker`）
  - `kernel/mac/src/mount.rs:272-297`（`MountWaitGuard` 仅比对 `slot.waker_gen == self.waker_gen`）
  - `kernel/mac/src/mount.rs:305-352`（`wait_change` 通过 `slot.waker.replace(...)` 覆盖前一个等待者）
  - `kernel/mac/src/mount.rs:418-425`（`MacMountWatch::mount_watch_next` 并发首轮未在 `.await` 后复核 `seeded`）
  - `kernel/mac/tests/unit/mount.rs:130-176`（仅测取消旧等待者保留新等待者）
- 证据：
  1. `MountWatchDriver::mount_watch_next(&self, watch: &Self::MountWatch, ...)`（`kernel/trait/src/mount.rs:167-171`）仅借用 `&self` 与 `&Self::MountWatch`，允许同一 `MacMountWatch` 上并发存在多个等待。
  2. 任务 A 在 `wait_change` 挂起后写入 `slot.waker`（`waker_gen = 1`），任务 B 随后进入 `wait_change` 时通过 `slot.waker.replace(cx.waker().clone())` 直接覆盖任务 A 的 waker（`waker_gen = 2`）。
  3. 若任务 B 被提前取消，`MountWaitGuard::drop` 发现 `slot.waker_gen == 2` 并执行 `slot.waker.take()` 清空唯一的 `waker`，后续 `EVFILT_FS` 到来时 `mark_all` 无法唤醒任务 A；即使任务 B 未取消，双任务共存时也仅 B 能收到唤醒。
  4. 首次建基线阶段（`!watch.seeded.get()`），两个并发任务都会进入 `snapshot_mount_async(self).await`，后完成者直接执行 `watch.prev_li.replace(cur_li)`，可能覆盖先完成者建立的基线并吞掉期间发生的挂载事件。
- 影响：在同一 `MacMountWatch` 上并发等待时，取消后注册的等待者或双任务并发会导致先注册者永久挂起丢失唤醒；并发首轮建基线可能漏报挂载变化。

## 目标
- 同一 `MacMountWatch` 上并发调用 `mount_watch_next` 时，每个等待独立持有登记标识，任意顺序取消仅撤销自身登记，内核 `EVFILT_FS` 到达时所有存活等待均被唤醒且首轮建基线不互相覆盖，单等待路径零堆分配。

## 改法
- 将 `kernel/mac/src/mount.rs` 中 `MountSlot` 的 `waker: Option<Waker>` 与 `waker_gen: u64` 替换为 `wait: WaitSet`（复用 `hio_slab::wait::WaitSet`，与同包 `kernel/mac/src/watch.rs:83` 的 `WatchKind::Dir` 一致）。
- `MountState::mark_all` 改用 `slot.wait.drain(out_waker_li)` 收集全部等待者；`MacMountWatch::close_inner` 与 `apply_close` 通过 `slot.wait.drain(&mut waker_li)` 在 `DriverInner` 借用外释放 waker。
- `MountWaitGuard` 改存 `wait: WaitId`，在 `Drop` 中调用 `slot.wait.remove(self.wait)` 并于借用外丢弃；`wait_change` 调用 `slot.wait.park(guard.wait, cx.waker())` 刷新本等待并在借用外丢弃被替换的 `stale`。
- 在 `MacMountWatch::mount_watch_next` 的首次 `snapshot_mount_async(self).await` 返回后再次检查 `watch.seeded.get()`：若尚未设置再写入 `watch.prev_li` 并置位 `seeded`，否则直接与既有 `watch.prev_li` 做 `diff_mount_snapshot` 并在 `added > 0` 时直接返回。
- 同步更新 `kernel/mac/tests/unit/mount.rs`，移除依赖 `waker_gen` 的旧测试并新增基于 `WaitSet` 与真实 `mount_watch_next` 并发取消（同/不同 waker × 先取消 A/先取消 B）的回归测试。

## 验收
- 在 `kernel/mac/tests/unit/mount.rs` 覆盖：同 waker 与不同 waker 下并发等待 `wait_change` / `mount_watch_next`，分别先取消前者与先取消后者后触发 `EVFILT_FS`（`MountState::on_event`），断言存活等待者必收到唤醒。
- 补充测试：双任务并发执行首轮 `mount_watch_next` 时不覆盖已有 `prev_li` 基线。
- 执行验收命令：
  - `./test.sh -p hio_mac --all-features`
  - `bun tool/sliceCheck.js`

标签: macos, mount, cancellation, wake

## 甄别结论

核对成立：`MountSlot` 只有 `waker` + `waker_gen`，`wait_change` 直接 `replace`，取消后者会清空唯一槽位；首次 `snapshot` 后未复核 `seeded`。

## 完成情况

- `kernel/mac/src/mount.rs`
  - `MountSlot` 的 `waker: Option<Waker>` + `waker_gen: u64` 替换为 `hio_slab::wait::WaitSet`；`MountState::mark_all` 改用 `slot.wait.drain(out_waker_li)` 一次性取走全部等待者。
  - `MacMountWatch::close_inner` 与 `apply_close` 排空整个 `WaitSet`，waker 在 `DriverInner` 借用结束后才丢弃；`apply_close` 改为写入调用方的 `out_waker_li` 并只返回需要摘除 `EVFILT_FS` 的 `kq_fd`。
  - `MountWaitGuard` 改存 `WaitId`，`Drop` 中调用 `slot.wait.remove(self.wait)`，只撤销本等待的登记；`wait_change` 改用 `slot.wait.park(guard.wait, cx.waker())`，被替换的 stale waker 在借用外丢弃。
  - 新增 `SeedOutcome` 与 `MacMountWatch::seed_or_diff`：首轮快照返回后用 `Cell::replace(true)` 判定谁建立基线，落后者改为对既有 `prev_li` 求 diff 并在 `added > 0` 时直接返回，不再覆盖基线。
- `kernel/mac/src/kqueue/driver.rs`：`DeferOp::Mount` 分支适配新的 `apply_close` 签名。
- `kernel/mac/tests/unit/mount.rs`：移除依赖 `waker_gen` 的旧测试，新增回归测试
  - `cancelled_first_wait_leaves_the_second_parked` / `cancelled_second_wait_leaves_the_first_parked`（不同 waker）
  - `cancelled_first_of_two_waits_sharing_a_waker_keeps_one_wake` / `cancelled_second_of_two_waits_sharing_a_waker_keeps_one_wake`（同 waker）
  - 以上均在取消后用 `MountState::on_event` 触发 `EVFILT_FS`，断言存活等待者恰好收到一次唤醒
  - `concurrent_first_snapshot_keeps_the_established_baseline`：并发首轮快照对已建立基线做 diff，且新增挂载不再被吞掉
- 验证：`cargo test -p hio_mac --all-features` 全绿；`cargo +nightly clippy -p hio_mac -p hio_epoll --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 通过。
- 说明：按本次委派约定未执行 `./test.sh` 与 `bun tool/sliceCheck.js`（由协调者统一运行）；单等待路径仍是 `WaitSet` 内联槽，无堆分配。
