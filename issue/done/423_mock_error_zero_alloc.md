# 423 Mock 统一错误构造经由 std::io::Error::new 产生无用堆分配

优先级: P3
批次: R6
前置依赖: 无

## 现象
- 位置：
  - `kernel/mock/src/error.rs:11-14`（`err(kind: io::ErrorKind, msg: &'static str) -> IoError`）
  - `kernel/trait/src/error.rs:311-321,359-367,382-393`（`IoError::invalid_input`、`From<StdIoErrorKind>`、`From<StdIoError>`）
- 证据：
  - `IoError` 在 `hio_trait` 中仅保存 `(ErrorKind, os_code)`，不携带字符串消息；`From<StdIoError> for IoError`（`kernel/trait/src/error.rs:390`）在 `raw_os_error()` 为 `None` 时直接调用 `Self::new(ErrorKind::from_std(err.kind()))` 并丢弃 `StdIoError`。
  - `kernel/mock/src/error.rs:13` 仍执行 `IoError::from(io::Error::new(kind, msg))`，每次报错（包含 `WouldBlock`、`NotFound`、`PermissionDenied`、`InvalidInput` 等高频路径）都先在堆上分配 `std::io::Error` 的 `Custom` 对象，随后在转换为 `IoError` 时立即释放丢弃。
  - 此前 #222 仅消除了 `reserve_target` 处的一处调用，其余 mock 错误路径仍全部经由 `error::err` 触发该无用分配。
- 影响：每次 mock 错误返回都产生一次无意义的堆分配与释放，增加 Miri 内存检查与高频混沌测试开销。

## 目标
- `kernel/mock/src/error.rs::err` 构造 `IoError` 时零堆分配，保留调用处静态文本常量作为编译期说明而不破坏现有错误种类语义。

## 改法
- 将 `kernel/mock/src/error.rs:12-13` 改为直接复用 `hio_trait` 的零分配 `From<io::ErrorKind>` 转换（与 `IoError::invalid_input` 同构）：
  ```rust
  #[inline]
  pub(crate) fn err(kind: io::ErrorKind, _msg: &'static str) -> IoError {
    IoError::from(kind)
  }
  ```

## 验收
- 执行：
  - `./test.sh -p hio_mock`
  - `bun tool/miriTest.js -p hio_mock`
  - `cargo +nightly clippy -p hio_mock --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`

标签: mock, error, allocation

## 甄别结论

核对成立：`err` 走 `io::Error::new` 产生 `Custom` 堆分配后被丢弃。

## 完成情况

- `kernel/mock/src/error.rs::err` 改为 `IoError::from(kind)`，不再经 `io::Error::new` 构造 `Custom` 堆对象；静态消息参数保留为 `_msg`，仅作文档用途，调用点无需改动。
- 文档注释说明 `IoError` 只携带 error kind 与 OS code，转换零分配。
- 验证：`cargo test -p hio_mock --all-features` 全部通过；`cargo +nightly clippy -p hio_mock --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 无告警。
