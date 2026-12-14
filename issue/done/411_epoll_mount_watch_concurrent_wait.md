# 411 epoll 挂载监听并发等待互相覆盖且取消后者会丢失唤醒
优先级: P1
批次: R5
前置依赖: 无

## 现象
- 位置：
  - `kernel/epoll/src/mount.rs:38-50`（`MountSlot` 仅保存单个 `waker: Option<Waker>` 与 `waker_gen: u64`）
  - `kernel/epoll/src/mount.rs:101-132`（`MountState::on_event`、`remove`、`clear_waker_if` 仅维护单个 `waker`）
  - `kernel/epoll/src/mount.rs:189-214`（`MountWaitGuard` 仅比对 `slot.waker_gen == self.waker_gen`）
  - `kernel/epoll/src/mount.rs:217-262`（`wait_change` 通过 `slot.waker.replace(...)` 覆盖前一个等待者）
  - `kernel/epoll/src/epoll/wait.rs:118-123`（`DeferOp::Mount` 仅收集单个 `Option<Waker>`）
- 证据：
  1. `MountWatchDriver::mount_watch_next(&self, watch: &Self::MountWatch, ...)`（`kernel/trait/src/mount.rs:167-171`）允许对同一 `EpollMountWatch` 并发发起多个等待，但 `MountSlot` 仅有一个 `waker` 槽位。
  2. 任务 A 在 `wait_change` 挂起后写入 `slot.waker`（`waker_gen = 1`），任务 B 随后进入 `wait_change` 执行 `slot.waker.replace(cx.waker().clone())` 直接覆盖掉 A 的 waker（`waker_gen = 2`）。
  3. 若任务 B 被取消，`MountWaitGuard::drop` 匹配 `slot.waker_gen == 2` 并清空唯一的 `slot.waker`，后续 `MOUNT_UDATA` 到来时 `MountState::on_event` 无法唤醒任务 A；即使未取消，不同任务共存时也仅 B 能被唤醒。
- 影响：在同一 `EpollMountWatch` 上并发等待时，取消后注册的等待者或双任务共存会使先注册者永久失去唤醒。

## 目标
- 同一 `EpollMountWatch` 上并发调用 `mount_watch_next` 时，每个等待拥有独立登记标识，任意顺序取消仅移除自身登记，事件到达时全部存活等待均被唤醒，且单等待路径零堆分配。

## 改法
- 将 `kernel/epoll/src/mount.rs` 中 `MountSlot` 的 `waker: Option<Waker>` 与 `waker_gen: u64` 替换为 `wait: hio_slab::wait::WaitSet`（复用已引入 `watch` 特性的 `hio_slab`），移除 `MountState::clear_waker_if`。
- `MountState::on_event` 改用 `slot.wait.drain(out_waker_li)` 收集全部等待者；`MountState::remove`（或配套排水方法）将槽内全部 waker 移入 `Vec<Waker>`，使 `EpollMountWatch::drop`（`kernel/epoll/src/mount.rs:172-184`）与 `DeferOp::Mount`（`kernel/epoll/src/epoll/wait.rs:118-123`）均在 `DriverInner` 借用外释放 waker。
- `MountWaitGuard` 改存 `wait: WaitId`，在 `Drop` 中调用 `slot.wait.remove(self.wait)` 并于借用外丢弃；`wait_change` 调用 `slot.wait.park(guard.wait, cx.waker())` 并在借用外丢弃被替换的 `stale`。
- 在 `kernel/epoll/tests/unit/mount.rs` 新增并发等待取消（同 waker 与不同 waker × 先取消 A/先取消 B）与双活唤醒单元测试。

## 验收
- 在 `kernel/epoll/tests/unit/mount.rs` 覆盖：同一 `MountSlot` 登记两路等待后，分别先取消前者、先取消后者及都不取消再触发 `on_event`，断言所有存活等待者必被唤醒。
- 执行验收命令（需在 Linux 主机运行；macOS 上 `hio_epoll` 编译为空库）：
  - `bun tool/sliceCheck.js`
  - `bun tool/testRun.js -H <linux_host> -p hio_epoll --all-features`

标签: epoll, linux, mount, cancellation, wake

## 甄别结论

核对成立：与 #410 同构，`EpollMountWatch` 单 waker 槽，`DeferOp::Mount` 只收集单个 waker。

## 完成情况

已修复。

- `kernel/epoll/src/mount.rs`
  - `MountSlot` 的 `waker: Option<Waker>` + `waker_gen: u64` 换成 `wait: hio_slab::wait::WaitSet`，单等待仍落在内联槽，零堆分配。
  - `MountState::on_event` 用 `slot.wait.drain(out_waker_li)` 收集全部等待者。
  - `MountState::remove` 改为 `remove(key, out_waker_li)`，释放槽时把全部 waker 排入调用方的 `Vec<Waker>`，在 `DriverInner` 借用外丢弃。
  - 删除 `clear_waker_if`，新增 `cancel(key, id)` 精确移除单条登记。
  - `MountWaitGuard` 只持有 `WaitId`，`Drop` 调 `cancel`；`wait_change` 调 `slot.wait.park(guard.wait, cx.waker())`，替换出的旧 waker 在借用外丢弃。
- `kernel/epoll/src/epoll/wait.rs`：`DeferOp::Mount` 直接 `inner.mount.remove(slot, &mut released_waker_li)`，排空全部 waker。
- `kernel/epoll/src/epoll/lifecycle.rs` 无改动（本 issue 未涉及）。
- `kernel/epoll/tests/unit/mount.rs`
  - 新增 `release_drains_every_parked_wait`、`cancelling_one_registration_keeps_the_other`。
  - 新增同一 `EpollMountWatch` 上两路 `mount_watch_next` 并发等待的六组用例：同 waker / 不同 waker × 不取消 / 先取消前者 / 先取消后者，断言存活等待全部被唤醒且取消者不残留登记。
  - 既有用例适配 `remove` 新签名。
- `kernel/epoll/i18n/zh/README.md` 更新 `src/mount.rs` 说明。

验证（macOS 交叉编译到 Linux）：

- `cargo +nightly clippy -p hio_epoll --all-features --tests --all-targets --target x86_64-unknown-linux-gnu -- -D warnings -W clippy::absolute_paths` 通过。
- `cargo check -p hio_epoll --all-features --tests --all-targets --target x86_64-unknown-linux-gnu` 通过。
- 单元测试需在 Linux 主机执行（macOS 上 `hio_epoll` 为空库），由协调者运行。
