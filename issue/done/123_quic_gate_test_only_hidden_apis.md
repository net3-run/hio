# 123 hio_quic 无条件暴露测试专用 #[doc(hidden)] 模块与方法
优先级: P2
批次: R12
前置依赖: 无

## 现象
`hio_quic` 在默认生产编译下无条件对外 `pub` 暴露了仅用于集成测试/诊断的内部模块与方法（行号按 HEAD 0fddbae 核对）：

- `transport/quic/src/lib.rs:13-28`：`#[doc(hidden)] pub mod` 暴露 `crypto`、`dcid`、`frame`、`packet`、`recovery`、`stream`、`transport` 共 7 个模块。生产 crate `hio_h3` 的 `src/` 只使用 `hio_quic::varint`；但 `http/h3/examples/echo.rs:23`、`http/h3/tests/e2e.rs:26`、`http/srv/examples/proto_bench.rs:30`、`http/srv/tests/h3.rs:21` 通过 `hio_quic::crypto::provider` 构造 rustls provider，因此这些 dev/example 目标必须显式启用新 feature。
- `transport/quic/src/handle.rs:42,110,117,125,133,139`：`QuicConn` 无条件公开 6 个 `#[doc(hidden)]` 测试/诊断方法：`notify_generation`、`encode_test_frame`、`update_key_phase`、`key_phase`、`key_space`、`challenge_token`。
- `transport/quic/src/endpoint.rs:886,892`：`Endpoint` 无条件公开 `reset_token` 与 `debug_li`。`debug_li` 内含大段 `format!`，且其独占的 `Inner::accept_cnt`、`reset_hit`、`note_li` 及 `Notify::generation` 在默认构建中只写不读。
- 门控模块可见性后，rustc 在默认构建中进一步报出仅测试使用的死代码：`crypto::suite::provider`、`crypto::TlsSession::side`/`side()`/`server_name()`、`packet::encode_retry`、`stream::StreamKind::dir`/`first_id`、`conn::{encode_test_frame,update_key_phase,key_data}`、`Conn::challenge_token`。其中 `TlsSession::side` 字段已完全无人读取，应直接删除而不是门控。

同仓 `hio_req`（`test-support = []`）与 `hio_restart`（`test-support = []` + `#[cfg(any(test, feature = "test-support"))]`）已是该约定。

## 目标
清除 `hio_quic` 默认生产构建中的测试专用公开 API 与相关状态，收窄公开表面、编译产物与死代码。

## 改法
1. `transport/quic/Cargo.toml` 增加 `test-support = []`。
2. `lib.rs` 把 7 个模块在 `any(test, feature = "test-support")` 下声明为 `#[doc(hidden)] pub mod`，其余情况声明为私有 `mod`（宏统一展开，避免重复）；`varint` 保持无条件公开。
3. `handle.rs` 的 6 个方法、`endpoint.rs` 的 `reset_token`/`debug_li` 加 `#[cfg(any(test, feature = "test-support"))]`；同时门控 `Notify::generation`、`Inner::{accept_cnt,reset_hit,note_li}` 及其写点（用 cfg 块包住自增语句，rustc 不允许对表达式语句直接加 cfg）、`conn` 的 3 个底层方法、`crypto::provider`、`packet::encode_retry`、`stream::StreamKind::{dir,first_id}`、`TlsSession::server_name`；删除 `TlsSession::side` 字段、赋值与 `side()`。
4. `http/h3/Cargo.toml` 与 `http/srv/Cargo.toml` 的 `[dev-dependencies]` 各加 `hio_quic = { path = "../../transport/quic", features = ["test-support"] }`，让 example/integration test 目标可用 `crypto::provider`，生产 lib 不受影响。

## 验收
- `cargo +nightly check -p hio_quic -p hio_h3`（默认，无 `test-support`）通过。
- `cargo +nightly check -p hio_quic -p hio_h3 --all-features`（`hio_quic` 启用 `test-support`）通过。
- `cargo +nightly check -p hio_h3 --tests --all-features` 与 `cargo +nightly check -p hio_srv --features h3 --all-targets` 通过。
- `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 与 `./test.sh -p hio_quic` 通过。

标签: api-surface, test-only, cleanup, quic

## 结论（集成合入）

VALID。修正提交 `1822539`（cherry-pick 自 `96376c5`）。

- `cargo +nightly check -p hio_quic -p hio_h3`：通过（默认无 `test-support`）。
- `cargo +nightly check -p hio_quic -p hio_h3 --all-features`：通过。
- `cargo +nightly clippy -p hio_quic --tests --all-targets --all-features -- -D warnings`：通过。
- `./test.sh -p hio_quic`：通过（nextest 114 tests，114 passed，0 skipped）。
- 无额外修正；`hio_req`/`hio_restart` 的 `test-support` 约定在 `hio_quic` 上保持一致。
