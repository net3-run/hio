# 761 Windows `mount_watch_close` 与 `dir_watch_close` 缺失跨驱动归属校验
优先级: P1
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/mount/mod.rs:259-263`（`MountWatchDriver::mount_watch_close`）
  - `kernel/win/src/watch/driver.rs:138-142`（`WatchDriver::dir_watch_close`）
- 证据：
  1. `WinDriver` 在 `sock_close`（`net/driver.rs:152`）、`file_close`（`fs/driver/mod.rs:260`）、`signal_close`（`signal.rs:517`）及 `mount_watch_next`（`mount/mod.rs:174`）、`dir_watch_next`（`watch/driver.rs:59`）中均校验句柄归属当前 `WinDriver` 并拒绝异环句柄。
  2. 同仓 `kernel/mac/src/mount.rs:487-498`、`kernel/mac/src/watch.rs:605-615`、`kernel/uring/src/mount.rs:116-119` 与 `kernel/epoll/src/mount.rs:309-312` 在 `mount_watch_close` / `dir_watch_close` 均校验归属并返回 `InvalidInput`（分别有 `kernel/mac/tests/mount.rs:92`、`kernel/mac/tests/watch.rs:351`、`kernel/epoll/tests/mount.rs:291` 覆盖）。
  3. 唯独 `kernel/win/src/mount/mod.rs:259-263` 与 `kernel/win/src/watch/driver.rs:138-142` 直接执行 `watch.close_inner(); drop(watch); Ok(())`，对来自另一 `WinDriver` 的未关闭 `WinMountWatch` / `WinDirWatch` 返回 `Ok(())` 而未报错。
- 影响：跨循环误传监听句柄调用关闭时，Windows 后端静默成功而与 macOS/Linux 后端契约不一致。

## 目标
- `WinDriver::mount_watch_close` 与 `WinDriver::dir_watch_close` 对归属其他存活 `WinDriver` 的未关闭句柄返回 `ErrorKind::InvalidInput`（`TXT_FOREIGN_MOUNT` / `TXT_FOREIGN_WATCH`），与 `mac`/`uring`/`epoll` 及同仓其他 `*_close` 接口行为一致。

## 改法
- 在 `kernel/win/src/mount/mod.rs` 的 `mount_watch_close` 中（参照 `kernel/mac/src/mount.rs:491-498`）：在调用 `watch.close_inner()` 前检查 `if !watch.closed.get() && watch.driver.upgrade().is_some_and(|owner| !Rc::ptr_eq(&owner, self.inner())) { return Err(input_error(TXT_FOREIGN_MOUNT)); }`。
- 在 `kernel/win/src/watch/driver.rs` 的 `dir_watch_close` 中（参照 `kernel/mac/src/watch.rs:608-615`）：在调用 `watch.close_inner()` 前检查 `if !watch.closed.get() && watch.driver.upgrade().is_some_and(|owner| !Rc::ptr_eq(&owner, self.inner())) { return Err(input_error(TXT_FOREIGN_WATCH)); }`。

## 验收
- 在 `kernel/win/tests/mount.rs`（补导入 `ErrorKind`）新增 `foreign_mount_watch_close_is_rejected` 断言异环关闭返回 `ErrorKind::InvalidInput` 且 `owner.mount_watch_cnt() == 0 && !owner.mount_notify_active()`；在 `kernel/win/tests/watch.rs` 新增 `foreign_dir_watch_close_is_rejected` 测试，断言异环关闭返回 `ErrorKind::InvalidInput`、`owner.live_slot_cnt() == 0 && owner.orphan_cnt() == 0` 且可在 `owner` 上重新打开与关闭目录监听。
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --tests --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/testRun.js -H <win_host> -p hio_win --all-features`

标签: windows, mount, watch, contract

## 结论
- 在 `WinDriver::mount_watch_close` 与 `WinDriver::dir_watch_close` 补充异环活句柄归属校验并返回 `InvalidInput`（`TXT_FOREIGN_MOUNT` / `TXT_FOREIGN_WATCH`），在 `kernel/win/tests/mount.rs` 与 `kernel/win/tests/watch.rs` 新增回归测试。
- 验证：`bun tool/winCheck.js`、`bun tool/sliceCheck.js` 与远端真机 `bun tool/testRun.js -H winyx -p hio_win --all-features` 均通过。
