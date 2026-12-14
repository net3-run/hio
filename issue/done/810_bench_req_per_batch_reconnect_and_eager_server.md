# 810 bench/suite req 用例在 prep/每批重建客户端连接与服务端懒启动缺失
优先级: P1
批次: R15
前置依赖: 无

## 现象
- 位置：
  - `bench/suite/src/case/req/mod.rs:288-365 (HioCase), 404-481 (RivalCase), 548-650 (HyperCase)`
  - 调度调用点：`bench/suite/src/report.rs:130, 164, 289, 297`
  - 实测数据：`bench/suite/bench/data/c1.json`
- 证据：
  - `report.rs` 在 15 个计时样本的每一个样本前（`130`）及 128 次单操作探测 `lat_probe` 的每一次前（`164`）均会调用 `(entry.prep)()`。
  - `HioCase::prep`（`req/mod.rs:315-317`）与 `RivalCase::prep`（`436-438`）每次都无条件执行 `self.client = Some(self.build())`，丢弃已有连接池并重新构建空池客户端；`HyperCase`（`548-650`）无 `prep`，在每次 `batch(iter)` 内从头建立 TCP 连接、TLS 握手与 `hyper_http1::handshake`。
  - 这导致 `lat_probe` 的 128 次探测（`lat_iter = 1`）以及每个采样批次的首个请求全部在测冷 TCP 建链与 TLS 1.3 握手（`Server` 侧也随之不断 `thread::spawn` 新 handler 线程）。`bench/suite/bench/data/c1.json` 已呈现 12–20 倍的尾延迟倒挂：
    - `req/http_keepalive`：`hio-req` `ns_med = 54838`、`ns_p50 = 1102620`；`reqwest` `ns_med = 72712`、`ns_p50 = 995177`；`hyper-ct` `ns_med = 55464`、`ns_p50 = 1127567`；
    - `req/https_keepalive`：`hio-req` `ns_med = 67191`、`ns_p50 = 1153474`；`reqwest` `ns_med = 84743`、`ns_p50 = 1107557`。
  - 此外，三类用例的 `new()`（`291, 408, 574`）均在 `registry()` 注册阶段直接调用 `Server::new`，导致未选中测试或仅 `--list` 时即提前绑定 16 个 TCP listener 并启动 16 个后台 accept 线程（同批次 `tls.rs:340, 588` 与 `#671` 的 `net/scene.rs` 已改为懒启动）。
- 影响：
  - `req/*` 的 `p50`/`p99`/`p999` 测到的全是冷建链与 TLS 握手耗时，而非模块文档声明的 HTTP/1.1 keep-alive 连接池复用开销；`registry()` 阶段平白占用 16 个后台 OS 线程与监听套接字。

## 目标
- `req/*` 用例在 `registry()` 阶段不打开监听套接字或后台线程，在 `prep()` 中幂等初始化服务端与持久化客户端连接池/连接，跨样本与 `lat_probe` 复用长连接，并在 `Drop` 时按先客户端后服务端的顺序停机回收。

## 改法
- 修改 `bench/suite/src/case/req/mod.rs`：
  - 为 `HioCase`、`RivalCase`、`HyperCase` 补存 `wire: Wire`，将 `srv` 字段改为 `Option<Server>`，并将 `RivalCase` 的 `rt`/`local` 与 `HyperCase` 的 `rt`（避免在 `registry()` 阶段提前启动 16 个 Tokio 多线程 worker 与运行时 FD）均改为 `Option` 懒构造。严格保持字段声明顺序为 `client/pool -> local -> rt -> srv`，确保析构时先关闭客户端连接使服务端 handler 立即看到 EOF，再停止 `Server`。`new()` 只保存配置参数（`HioCase` 保留 `HioRt` 以支持 `profile_meta()`），不调用 `Server::new` 或创建 Tokio 运行时。
  - 在 `HioCase::prep` 与 `RivalCase::prep` 中改为幂等初始化：仅当 `self.srv.is_none()` 时启动 `Server`、按需创建 `rt`/`local` 并构建一次 `self.client`（`if self.client.is_none()`）。
  - 为 `HyperCase` 实现幂等 `prep(&mut self)`：仅首次创建 `rt`、启动 `Server` 并建立 `self.concurrent` 条复用的 HTTP/1.1 持久连接（持有一个 `SendRequest` 与对应后台连接任务的集合），`prep` 时对 `sender.is_closed()` 的条目按需重建。`run(iter)` 复用已就绪连接发送 `iter` 轮请求（`concurrent == 1` 直接 `&mut sender_li[0]`，`concurrent > 1` 将每个 `SendRequest` move 进 `tokio::spawn` 并归还 `(sender, got)`），并在 `Drop for HyperCase<MT>` 中先销毁所有 `SendRequest`、再在 `rt` 上 `block_on` 等待所有 `conn_task` 结束，最后按字段顺序释放 `rt` 与 `srv`。

## 验收
- `cargo +nightly fmt --all -- --check` 通过。
- `cargo +nightly clippy -p hio_bench --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `./test.sh -p hio_bench` 通过。
- 运行 `cargo run --profile bench -p hio_bench --example bench -- --filter req/ --sec 0.005`，确认 `req/http_keepalive`、`req/https_keepalive`、`req/http_body_64k`、`req/http_concurrent_16` 的 `ns_p50` 与 `ns_med` 处于同量级，不再出现 10–20 倍的建链跳变。

标签: hio_bench, req, 公平性, 资源生命周期

## 结论
- 在 `bench/suite/src/case/req/mod.rs` 为 `HioCase`、`RivalCase`、`HyperCase` 补存 `wire: Wire`，将 `srv`（以及 `RivalCase`/`HyperCase` 的 Tokio `rt`/`local`）改为幂等 `prep()` 懒初始化，严格按 `client/pool -> url/authority -> local -> rt -> srv` 顺序析构；在 `HioCase`/`RivalCase` 复用连接池并在 `prep` 缓存 `url: Option<Rc<str>>`；在 `HyperCase` 维护 `concurrent` 条 HTTP/1.1 持久连接与缓存 `authority: Option<Arc<str>>` 并在 `Drop` 中驱动连接任务退出。
- 验证：全仓 clippy、`./test.sh`（`hio_bench` 14 passed）及 `req/` 冒烟基准通过（`ns_p50` 与 `ns_med` 恢复同量级）。
