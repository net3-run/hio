# 165 hio 门面导出 cert、signal、buf、slab 与 PlatWake

优先级: P2
批次: R12
前置依赖: 无

## 现象
- 位置：`hio/Cargo.toml`、`hio/src/{lib.rs,signal.rs,buf.rs,slab.rs,rt/mod.rs}`、`tool/sliceCheck.js`
- 证据：`hio` 门面 crate 尚未聚合导出 `hio_cert`/`hio_cert_trait`；`hio::signal` 未重导出 `PlatSignal`、`PlatControl`、`open_control`、`open_signal` 与 `watch_reload`；`hio::buf` 漏导 `CLASS_CNT`、`ManagedBuf` 等类型，`hio::slab` 漏导侵入式链表与唤醒槽核心原语，`PlatWake` 仍带 `#[doc(hidden)]`。
- 影响：下游项目被迫直接绕过 `hio` 门面引入大量内部子 crate，并重复维护版本号。

## 目标
- 统一补齐 `hio` 门面的模块与符号导出、`cert` / `srv-cert` 特性及分层切片校验配置。

## 改法
- 在 `hio/Cargo.toml` 与 `hio/src/lib.rs` 新增可选依赖与 `cert` / `srv-cert` 特性并导出 `pub mod cert`，将 `cert` 加入 `full` 特性与 `tool/sliceCheck.js` 的 `SLICE_LI`。
- 在 `hio/src/signal.rs` 导出 `PlatSignal`、`PlatControl`、`open_control`、`open_signal`、`watch_reload`。
- 补全 `hio::buf`（`CLASS_CNT`、`ManagedBuf`、`ManagedBufPool`、`copy_managed`、`copy_managed_pooled`）与 `hio::slab`（`IntrusiveList`、`LinkNode`、`LinkTarget`、`DrainGuard`、`WakerSlot`、`WeakHookList`、`DeferOwner`、`DeferQueue`）导出，去掉 `hio::rt::PlatWake` 的 `#[doc(hidden)]` 并补充文档注释。

## 验收
- `cargo +nightly clippy -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
- `bun tool/sliceCheck.js` 与 `RUSTDOCFLAGS="-D warnings" cargo +nightly doc -p hio --all-features --no-deps` 通过。

标签: refactor, facade
