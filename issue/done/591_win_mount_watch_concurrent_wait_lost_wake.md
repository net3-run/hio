# 591 Windows 挂载监听并发等待互相覆盖且取消后者会丢失唤醒
优先级: P1
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/mount/watch_table.rs:12-21`（`MountSlot` 仅保存单个 `waker: Option<Waker>`）
  - `kernel/win/src/mount/watch_table.rs:97-100,124-149,172-185`（`MountState::close`、`on_notify`、`set_waker`、`clear_waker_if` 仅维护单个 `waker`）
  - `kernel/win/src/mount/mod.rs:52-77`（`MountWaitGuard` 保存单个 `Option<Waker>` 并在 `Drop` 时调用 `clear_waker_if`）
  - `kernel/win/src/mount/mod.rs:151-174`（`WinDriver::poll_mount_notify` 通过 `set_waker` 直接覆盖前一个等待者）
- 证据：
  1. `MountWatchDriver::mount_watch_next(&self, watch: &Self::MountWatch, ...)`（`kernel/trait/src/mount.rs`）仅借用 `&self` 与 `&Self::MountWatch`，允许对同一 `WinMountWatch` 并发发起多个等待。
  2. 任务 A 在 `poll_mount_notify` 挂起后将 waker 写入 `MountSlot::waker`；任务 B 随后在同一 `WinMountWatch` 上轮询 `mount_watch_next` 时，调用 `inner.mount.set_waker(watch.id, next_waker)`（`mount/mod.rs:162`），`slot.waker.replace(waker)`（`watch_table.rs:174`）直接覆盖并丢弃了任务 A 的 waker。
  3. 若任务 B 随后被取消，`MountWaitGuard::drop`（`mount/mod.rs:69-75`）调用 `clear_waker_if(self.id, &mine)` 匹配到 `slot.waker` 并将其置空，后续 `MOUNT_NOTIFY_KEY` 到达时 `MountState::on_notify` 没有任何 waker 可唤醒，导致先注册的任务 A 永久挂起。
  4. 同构问题已在 macOS（`#410`）与 epoll（`#411`）通过 `hio_slab::WaitSet` 修复，唯独 `kernel/win` 仍保留单 `Option<Waker>` 槽。
- 影响：在同一 `WinMountWatch` 上并发等待 `mount_watch_next` 时，先注册者会被覆盖或因后者取消而永久丢失唤醒。

## 目标
- 同一 `WinMountWatch` 上并发调用 `mount_watch_next` 时，每次等待持有独立的 `WaitId` 登记，任意顺序取消仅移除自身登记，卷变化通知到达时全部存活等待均被唤醒，且单等待路径保持零堆分配。

## 改法
- 在 `kernel/win/src/mount/watch_table.rs` 将 `MountSlot::waker: Option<Waker>` 替换为 `wait: hio_slab::WaitSet`（`hio_slab` 已是 `hio_win` 无条件依赖，单等待使用内联槽，零堆分配）。
- `MountState::on_notify` 改用 `slot.wait.drain(out_waker_li)` 收集该槽全部等待者；`MountState::close` 改为将全部等待者排入调用方传入的 `out_waker_li: &mut Vec<Waker>` 并在 `DriverInner` 借用外释放。
- 删除 `MountState::set_waker` 与 `clear_waker_if`，新增 `park_waker(&mut self, id: usize, wait_id: WaitId, waker: &Waker) -> Option<(WaitId, Option<Waker>)>` 与 `cancel_waker(&mut self, id: usize, wait_id: WaitId) -> Option<Waker>`。
- 在 `kernel/win/src/mount/mod.rs` 将 `MountWaitGuard` 改存 `wait_id: WaitId`（初始 `WaitId::None`），`Drop` 中仅移除自身 `wait_id` 并在 `DriverInner` 借用外丢弃返回 waker；`poll_mount_notify` 通过 `park_waker` 更新 `wait_guard.wait_id` 并在借用外丢弃被替换的旧 waker。

## 验收
- 在 `kernel/win/tests/unit/mount.rs` 新增并发等待与取消回归测试：同一 `MountSlot` 登记两路等待（覆盖同 waker 与不同 waker × 不取消 / 先取消前者 / 先取消后者），触发 `MountState::on_notify` 后断言存活等待者均被唤醒且无残留登记；在 `kernel/win/tests/mount.rs` 补充两路并发 `mount_watch_next` 取消其一后另一路正常收醒的测试。
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --tests --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/testRun.js -H <win_host> -p hio_win --all-features`

标签: windows, mount, cancellation, wake

## 甄别结论

核对成立：`MountSlot` 仍是单 `waker`，`set_waker` 直接 replace、`clear_waker_if` 只清唯一槽位；mac/epoll 已用 `WaitSet`，win 遗漏。

## 完成情况

- `kernel/win/src/mount/watch_table.rs`
  - `MountSlot::waker: Option<Waker>` 改为 `wait: hio_slab::WaitSet`，首个等待占用内联槽，单等待路径零堆分配。
  - 删除 `set_waker`/`clear_waker_if`，新增 `park_waker(id, wait_id, waker) -> Option<(WaitId, Option<Waker>)>` 与 `cancel_waker(id, wait_id) -> Option<Waker>`；被替换的旧 waker 交还调用方在借用外丢弃。
  - `on_notify` 改为 `slot.wait.drain(out_waker_li)`，一次唤醒该槽全部等待；`close` 把全部等待排入调用方 `Vec<Waker>` 后返回注册。
- `kernel/win/src/mount/mod.rs`
  - `MountWaitGuard` 改存 `wait_id: WaitId`，`Drop` 只撤销自身 `wait_id`（`try_borrow_mut` 避免析构期 `BorrowMutError`），返回的 waker 在借用外释放。
  - `poll_mount_notify` 通过 `park_waker` 刷新本等待的登记并回写 `wait_guard.wait_id`，替换出的旧 waker 在 `DriverInner` 借用结束后丢弃。
- 测试
  - `kernel/win/tests/unit/mount.rs`：新增并发等待/取消回归，覆盖两路同时唤醒、先取消前者、先取消后者、共享 waker 的两种取消顺序、同一等待换 waker 只替换自身、`close` 排空全部等待。
  - `kernel/win/tests/mount.rs`：新增 `cancelled_first_wait_keeps_the_second` 与 `cancelled_second_wait_keeps_the_first`，在真实 `WinDriver` 上并发 `mount_watch_next`，取消其一后注入通知并断言存活一路收到唤醒。
  - 为测试新增 `#[cfg(any(test, feature = "test-support"))] WinDriver::mount_notify_test`，模拟一次卷接口通知。
- 验证
  - `cargo +nightly clippy -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths` 通过。
  - `cargo +nightly check -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc` 通过。
  - 本机为 macOS，`hio_win` 无法在宿主运行测试，按约定仅做交叉目标校验。
- 风险
  - `MountWaitGuard::drop` 在借用冲突时跳过撤销，登记会滞留到下一次通知或 `close` 排空；这是为避免析构期 panic 的有意取舍。
- 协调者补充：winyx 上 `cancel_second_keeps_the_first_registered` 的断言方向写反（该用例复制自 `cancel_first_keeps_the_second_registered`），已改为「首等待被唤醒、被取消的第二次等待计数为 0」（`9f9004c`）。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
