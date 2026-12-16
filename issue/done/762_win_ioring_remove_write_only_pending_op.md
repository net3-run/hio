# 762 清理 `IoRingBridge::pending_op` 只写不读死状态
优先级: P3
批次: R7
前置依赖: 无

## 现象
- 位置：
  - `kernel/win/src/ioring/bridge.rs:64,233,377,379`（`IoRingBridge::pending_op` 定义、初始化与 `flush_submit` 扣减）
  - `kernel/win/src/ioring/build.rs:185,197-199`（`build_sqe` 的 `is_op: bool` 参数与递增）
- 证据：
  1. 全仓检索 `pending_op` 仅在 `ioring/bridge.rs` 与 `ioring/build.rs` 出现：`build_sqe` 仅在 `is_op == true` 时对 `self.pending_op` 加 1，`flush_submit` 在提交后对 `self.pending_op` 做饱和扣减，但整个 crate 从未读取 `pending_op` 的值。
  2. `build_sqe` 的 `is_op: bool` 参数仅服务于更新这一死字段。
- 影响：保留只写不读的冗余字段与传参，违背清理只写不读死状态规范。

## 目标
- 移除 `IoRingBridge::pending_op` 字段及 `IoRingBridge::build_sqe` 的冗余 `is_op` 参数，行为保持不变。

## 改法
- 在 `kernel/win/src/ioring/bridge.rs` 删除 `pending_op: u32` 字段、初始化 `pending_op: 0` 及 `flush_submit` 中 `submitted_op` 与 `self.pending_op -= submitted_op`。
- 在 `kernel/win/src/ioring/build.rs` 移除 `build_sqe` 的 `is_op: bool` 参数及所有调用点（`build_read`、`build_write`、`build_flush`、`register_file_li`、`register_buf_li`、`cancel_op`）的布尔实参。

## 验收
- 执行验收命令：
  - `cargo +nightly clippy -p hio_win --tests --all-targets --all-features --target aarch64-pc-windows-msvc -- -D warnings -W clippy::absolute_paths`
  - `bun tool/winCheck.js`
  - `bun tool/sliceCheck.js`

标签: windows, ioring, cleanup, dead-state

## 结论
- 删除 `IoRingBridge::pending_op` 只写不读字段、初始化及 `flush_submit` 扣减，并移除 `IoRingBridge::build_sqe` 的冗余 `is_op: bool` 形参与 6 处调用实参。
- 验证：`bun tool/winCheck.js`、`bun tool/sliceCheck.js` 与 `cargo +nightly clippy --workspace ...` 均通过。
