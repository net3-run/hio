# 592 `WinMountWatch::close_inner` 在 `CM_Unregister_Notification` 前释放 `inner_rc` 与 waker 可能导致 IOCP 句柄过早关闭
优先级: P1
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/mount/mod.rs:105-113`（`WinMountWatch::close_inner` 的清理顺序：`drop(inner_rc); drop(stale_waker); drop(notify);`）
  - `kernel/win/src/mount/cm.rs:164-173,222-234,253-294`（`MountNotifyCtx::iocp` 存裸 `usize` 完成端口句柄，系统线程回调 `mount_notify_callback` 直接调用 `PostQueuedCompletionStatus`）
  - `kernel/win/src/iocp/mod.rs:426-432`（`DriverInner` 明确要求 `mount` 先于 `wake` 析构，确保 `CM_Unregister_Notification` 在完成端口句柄关闭前等待所有回调结束）
- 证据：
  1. `WinMountWatch::close_inner`（`mount/mod.rs:105-113`）先在 `inner_rc.borrow_mut()` 内从 `MountState` 取出 `(stale_waker, notify)` 并结束借用，随后依次执行：
     ```rust
     drop(inner_rc);
     drop(stale_waker);
     drop(notify);
     ```
  2. `stale_waker` 是用户传入的 `Waker`，其析构函数可重入并释放最后一个 `Rc<WinDriver>`（例如任务/执行器在最后一个等待取消或销毁时同步销毁 driver）。
  3. 由于 `inner_rc` 已在 `drop(stale_waker)` 前释放，若 `stale_waker` 析构期间释放了最后一个 `WinDriver`，`DriverInner` 连同 `wake: WinWake`（其内 `iocp: OwnedHandle`）会立即关闭完成端口内核句柄，而此时 `notify`（`MountNotify`）尚未调用 `CM_Unregister_Notification`！
  4. 在 `iocp` 关闭后至第 112 行 `drop(notify)` 完成反注册的窗口内，Windows PnP 系统线程上的 `mount_notify_callback`（`mount/cm.rs:278`）会向已关闭或已被 OS 复用的 `ctx.iocp` 句柄执行 `PostQueuedCompletionStatus`。
- 影响：用户 waker 析构顺序与 driver 生命周期耦合时，系统线程可能向已关闭或已被复用的完成端口内核句柄投递通知，造成跨线程句柄 UAF / 误投递。

## 目标
- `WinMountWatch::close_inner` 必须保证 `CM_Unregister_Notification`（`MountNotify::drop`）在 `inner_rc` 仍持有存活 `DriverInner`、`iocp` 句柄确定未关闭期间完成，先于任何用户 waker 析构与 `inner_rc` 释放。

## 改法
- 调整 `kernel/win/src/mount/mod.rs:110-112`（及若 `#591` 将 `stale_waker` 改为 `waker_li` 时的对应清理块）的析构顺序，在 `RefMut<DriverInner>` 结束之后立即先 `drop(notify)`，再释放 waker 与 `inner_rc`：
  ```rust
  drop(notify);
  drop(stale_waker);
  drop(inner_rc);
  ```
- 说明：`notify`（`MountNotify`）仅调用 `CM_Unregister_Notification`，不接触 `DriverInner` 与任何用户 waker，且 `inner_rc` 此时未处于 `borrow_mut()` 状态，可确保反注册全程 `iocp` `OwnedHandle` 存活，同时保持用户 waker 在无任何 `RefCell` 借用时析构。

## 验收
- 在 `kernel/win/tests/mount.rs` 或 `kernel/win/tests/waker_reentry.rs` 增加回归测试：在最后一个 `WinMountWatch` 上挂起一个自定义 `Waker`（其 `Drop` 释放持有的最后一份 `Rc<WinDriver>`），随后关闭/丢弃 `WinMountWatch`（触发 `close_inner`），验证反注册在 `WinDriver` 析构前完成、无 `BorrowMutError` 与异常发生。
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --tests --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/testRun.js -H <win_host> -p hio_win --all-features`

标签: windows, mount, handle, lifecycle, safety

## 甄别结论

核对成立：`close_inner` 顺序为 `drop(inner_rc)` → `drop(stale_waker)` → `drop(notify)`，用户 waker 析构可释放最后一个 driver 并关闭 IOCP，而 `CM_Unregister_Notification` 尚未执行；应先 drop `notify`。

## 完成情况

- `kernel/win/src/mount/mod.rs`
  - `WinMountWatch::close_inner` 调整为：结束 `RefMut<DriverInner>` 后先 `drop(notify)`（`CM_Unregister_Notification`），再 `drop(stale_li)`（全部用户 waker），最后 `drop(inner_rc)`。
  - 反注册全程 `inner_rc` 持有存活 `DriverInner`，完成端口 `OwnedHandle` 未关闭；用户 waker 析构时无任何 `RefCell` 借用，且可能释放最后一个 `Rc<WinDriver>` 也不会早于反注册。
  - 与 `#591` 同时落地：`close` 改为把槽内全部 `WaitSet` 等待排入 `stale_li`，因此被排空的是一组 waker，而非单个 `stale_waker`。
- `kernel/win/src/mount/watch_table.rs`
  - 新增 `#[cfg(any(test, feature = "test-support"))] MountState::unregister_cnt`，由 `MountNotify::drop` 递增；`WinDriver::mount_unregister_cnt` 暴露给测试探针。
- 测试
  - `kernel/win/tests/waker_reentry.rs`：新增 `mount_close_unregisters_before_the_parked_waker_drops`。构造 `Drop` 会重入 driver 的探针 waker，泄漏已挂起的 `mount_watch_next` 使其保留在槽内，关闭 watch 时断言探针析构发生在反注册之后（观察到计数为 1）、无 `BorrowMutError` 且探针恰好析构一次。
- 验证
  - `cargo +nightly clippy -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths` 通过。
  - `cargo +nightly check -p hio_win --all-features --all-targets --target aarch64-pc-windows-msvc` 通过。
  - 本机为 macOS，`hio_win` 无法在宿主运行测试，按约定仅做交叉目标校验。
- 风险
  - 反注册顺序依赖 `close_inner` 为唯一清理入口（显式关闭与 `Drop` 均经过它）；新增其他释放路径时需保持 `notify → waker → inner_rc` 顺序。
- 协调者补充：`mount_close_unregisters_before_the_parked_waker_drops` 在 winyx 上首轮未通过——新建 watch 的槽位初始为 dirty，首次 `mount_watch_next` 走快照而不是停靠；用例已改为先 `drive` 掉初始快照、再停靠并 close（`e25ce02`），winyx 5 项 `waker_reentry` 全绿。
- 协调者验证（提交 `5069d72`/`9f9004c`/`e25ce02`/`294173c`）：本机 `./test.sh` 2436 项通过、workspace clippy `-D warnings -W clippy::absolute_paths` 无告警、`bun tool/sliceCheck.js` 与 `bun tool/winCheck.js` 通过；c1（Linux）`cargo test --workspace --all-features` 2702 项通过；winyx（Windows）全量测试 0 失败。
