# 824 修复 `hio_bench` `reqwest` 纯 HTTP 缺加密提供方、移除静默重连回退并懒启动 `mesh` 线程
优先级: P2
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/src/case/req/mod.rs:435-447,653-658,688-696`
  - `bench/suite/src/case/mesh.rs:25-88`
- 证据：
  1. `bench/suite/Cargo.toml:186` 为 `reqwest` 启用了 `rustls-no-provider`，而 `RivalCase::build()` 仅在 `srv.tls` 为 `Some` 时调用 `.tls_backend_preconfigured(...)`，导致 `req/http_keepalive`、`req/http_concurrent_16`、`req/http_body_64k` 3 条纯 HTTP 基准在构建 `reqwest` 客户端时 panic（`No rustls crypto provider is configured`）并被跳过。
  2. `HyperCase::prep_conn` 在解析 `srv.base` 时使用防御性回退 `split_once("://").map_or(srv.base.as_str(), ...)`，且在 `prep_conn` 对 `sender_slot.is_closed()` 做静默重连兜底（掩盖持久连接意外断开）。
  3. `bench/suite/src/case/mesh.rs:34-43,74-87` 在 `registry()` 注册阶段即调用 `Sharded::start(CORE_CNT, ...)` 提前拉起 4 个绑核线程（`tests/sanity.rs` 双 `registry()` 下翻倍为 8 个）。
- 影响：
  - `req/` 基准无法测出 `reqwest` 纯 HTTP 数据；基准夹具残留静默兜底并在 `--list`/`tests/sanity.rs` 预占绑核线程。

## 目标
- `req/` 全部 16 条用例稳定可测（不再跳过 `reqwest` 纯 HTTP），移除 `HyperCase` 的回退与隐式重连兜底，并将 `mesh` 集群线程启动推迟到 `SyncCase::prep`。

## 改法
- 修改 `bench/suite/src/case/req/mod.rs`：
  - 在 `RivalCase::build()` 中统一调用 `.tls_backend_preconfigured(...)`：HTTPS 复用 `tls.client.clone()`，纯 HTTP 通过 `ClientConfig::builder_with_provider(Arc::new(rustls_graviola_quic::default_provider()))` 构造空根证书 `ClientConfig`；
  - 将 `HyperCase::prep_conn` 中 `split_once("://").map_or(...)` 改为 `split_once("://").expect("hyper server base scheme").1`；
  - 移除 `if sender_slot.is_closed()` 隐式重连循环，改为仅在 `self.sender_li.is_empty()` 时一次性建立 `self.concurrent` 条持久连接。
- 修改 `bench/suite/src/case/mesh.rs`：
  - 在 `reg(reg)` 中仅通过 `hio::PlatPlatform::probe_topo()` 与 `topo.select_core_li(CORE_CNT, Placement::PerfCoreFirst).len()` 探测可用分片数，无可用核时直接 `reg.skip(...)`（不启动任何线程）；
  - 将 `RemoteWake::sharded` 改为 `Option<Sharded<()>>`（字段顺序为 `rt` 之前，确保先析构 `sharded` 或按运行时依赖收尾——保持 `rt` 在前还是 `sharded` 在前需核对：`run` 中 `rt` 借用 `sharded`，drop 时 `rt` 已完成所有 future，声明 `rt` 在 `sharded` 前或 `sharded` 在前无 `Arc` 交叉引用；按基准统一约定置 `sharded` 于 `rt` 前或后均安全，但不可在 `new()` 启动），在幂等 `SyncCase::prep(&mut self)` 中执行 `Sharded::start`。

## 验收
- `cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench` 通过。
- `cargo run --profile bench -p hio_bench --example bench -- --filter req/ --sec 0.005` 实测 `measured 16/16 case(s)`（全部 `reqwest` 纯 HTTP 行非 0）。
- `cargo run --profile bench -p hio_bench --example bench -- --filter spawn/remote_wake --sec 0.005` 实测 `measured 1/1 case(s)`。

标签: hio_bench, reqwest, mesh, cleanup

## 结论
- 在 `bench/suite/src/case/req/mod.rs` 为 `RivalCase::build()` 统一提供 `tls_backend_preconfigured`（纯 HTTP 构造 `rustls_graviola_quic::default_provider()` 空根证书配置），移除 `HyperCase::prep_conn` 中的 `split_once("://").map_or` 回退与 `sender_slot.is_closed()` 隐式重连兜底。
- 在 `bench/suite/src/case/mesh.rs` 的 `reg()` 仅通过 `PlatPlatform::probe_topo()` 探测核数，并将 `Sharded::start` 推迟至幂等 `SyncCase::prep`。
- 验证：`./gate.sh --strict`、`bun tool/testRun.js -H n1 -p hio_bench --all-features` 及 `req/`（16/16 全过，4 条 `reqwest` 均非 0）、`spawn/remote_wake`（1/1）冒烟基准全部通过。
