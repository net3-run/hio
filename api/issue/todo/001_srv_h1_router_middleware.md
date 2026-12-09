# 001 hio_api_srv HTTP/1.1 服务端核心、路由与中间件栈

## 背景

`hio` 当前在 `req` 中提供了线程局部 HTTP/1.1 与 HTTP/2 客户端，但尚未提供 HTTP 服务端、路由与中间件层。需要新建 `api/srv`（crate 名 `hio_api_srv`），为上层 RPC 框架与通用 HTTP 服务提供统一的高性能 thread-per-core 服务端底座。

## 对标参考

- `/Users/z/rs/io/_ref/hyper`（HTTP/1.1 报文解析边界与防请求走私规则）
- `/Users/z/rs/io/_ref/monoio-http`（thread-per-core `Rc`/`RefCell` 单核 I/O 模型）
- `/Users/z/rs/io/_ref/axum`（`Router`、`MethodRouter` 与 `Layer` 组合人体工学）
- `/Users/z/rs/io/hio/req`（复用 `hio` 仓库代码风格、`hio_buf`、`hio_tcp`、`hio_tls`、`hio_ctrl_c`）

## 设计规格

1. Workspace 接入与规范约束：
   - 新建 `/Users/z/rs/io/hio/api/srv`，在根目录 `Cargo.toml` 加入 `"api/srv"`，并设置 `[lints] workspace = true`。
   - 严格遵守 `clippy.toml` 与 `skill/rust.md`：单核无锁，禁止 `Arc`/`Mutex`/`RwLock`/`Atomic*`/`std::collections::HashMap`/`std::thread::spawn`/`println!`；哈希表使用 `ihash`；避免 `dyn`，路由分发与中间件链使用泛型单态化或轻量 enum 静态分发。
   - 命名禁用英文复数，多值使用 `_li` 后缀；代码注释全英文；禁用 `#[allow(...)]` 绕过警告。
2. HTTP/1.1 协议引擎：
   - 基于单次状态机零拷贝解析请求行（`Method`、URI path/query、HTTP/1.0 / 1.1 版本）与请求头（对标 `hio_req/src/h1/scan.rs`）。
   - 严格防请求走私：拒绝同时存在 `Content-Length` 与 `Transfer-Encoding`、多冲突 `Content-Length`、obs-fold、非法控制字符、超长请求头（可配置 `max_head_len` 与 `max_header_cnt`）。
   - 支持请求体按需读取：空请求体、`Content-Length`、以及 `Transfer-Encoding: chunked`（含 chunk-size 边界校验与 trailer 跳过），支持读取为 `LocalBuf` 或流式逐块读取。
   - 支持 HTTP/1.1 Keep-Alive（请求未读完请求体时安全排空或关闭连接）与服务端写响应头（含多值 `Set-Cookie` 追加）。
3. 响应抽象与流式推送：
   - 支持一次性缓冲响应与流式响应：流式响应通过单核通道（`hio_chan`）关联 `ChunkTx` 发送句柄，自动按 HTTP/1.1 `Transfer-Encoding: chunked` 编码刷出，并在底层写入错误（客户端断开、`BrokenPipe`/`ConnectionReset`）时立即关闭通道通知业务协程退出。
   - 支持延迟发头 / 写头回调或流式响应启动模式，为上层 `WritesHead` 屏障提供原生支持（或允许上层 handler 先构建流式响应体、再通过可控制头部的 writer 发送头与后续 chunk）。
4. 泛型 `Router` 与 `Layer` 中间件栈：
   - `Router` 支持 `.route(path, method, handler)`、`.get`、`.post`、`.put`、`.delete`、`.nest`、`.merge` 与 `.layer(layer)`。
   - `Layer` 与 `Service` 基于 Rust 2024 `impl Future` / `AsyncFn` 实现零 `Box<dyn ...>` 单态化组合；请求上下文携带连接对端 `SocketAddr`（`PeerAddr`）与可扩展本地状态。
   - 提供 `tls` 可选 feature（集成 `hio_tls` 服务端握手），默认构建不强依赖 `tls`。
5. 优雅停机：
   - 集成 `hio_ctrl_c` 与 `hio_signal::ShutdownFlag`（及 `hio_exec::spawn_local`），收到 `SIGINT` / `SIGTERM` 后停止接收新连接，等待在途连接与流式任务在可配置 `drain_timeout` 内完成并退出。

## 验收标准

- `cargo +nightly fmt --all -- --check` 通过。
- `cargo +nightly clippy --workspace --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过。
- `tests/` 包含完整集成测试：Keep-Alive 多请求复用、`Transfer-Encoding: chunked` 请求与流式响应、客户端半路断开触发服务端 `ChunkTx` 感知退出、请求走私畸形报文拒绝（400/关闭）、路由匹配与多 `Layer` 执行顺序、`tls` feature 握手测试、`ShutdownFlag` 触发优雅排空测试。
- `./test.sh -p hio_api_srv` 全量通过。

## 标签

api, srv, http1, router, middleware, graceful-shutdown
