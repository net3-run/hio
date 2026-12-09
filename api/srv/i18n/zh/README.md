# hio_api_srv

hio 的 HTTP/1.1 服务端。

请求头在读取窗口内原地解析，路由与中间件在编译期组合成泛型类型，响应支持一次性缓冲与流式推送。每个连接都留在接受它的核上，请求路径中没有 `Arc`、锁、`dyn` 对象或装箱 future。

## 核心特点

- 零拷贝请求头解析：字段名与值都是读取窗口内的字节跨度，不复制成 `String`。
- 严格防请求走私：拒绝 `Content-Length` 与 `Transfer-Encoding` 并存、重复长度、obs-fold、控制字符，并限制请求头大小与字段数量。
- 支持空请求体、`Content-Length` 与 `Transfer-Encoding: chunked` 请求体，统一解码为 `LocalBuf`。
- `H1Conn` 可把请求体读入一个 `LocalBuf`，也可逐块产出；`Router` 路径会在分发前收集完整请求体，handler 拿到的总是完整内容。
- 响应支持一次性缓冲与分块流式推送，流式发送句柄为 `ChunkTx`。
- `StreamBody::deferred` 与 `ChunkTx::write_head` 支持延迟刷出响应头，可在上层实现写头屏障。
- 连接写入失败时立即关闭通道，`ChunkTx` 的发送随即报错，业务协程可以马上取消。
- 泛型 `Router` 支持 `route`、`get`、`post`、`put`、`delete`、`patch`、`head`、`nest`、`merge` 与 `layer`。
- 可选 `tls` 特性，基于 `hio_tls` 完成服务端握手。
- 通过 `hio_signal::ShutdownFlag` 与 `hio_ctrl_c` 优雅停机，等待在途连接在排空窗口内结束。

## 使用

以下示例对应 `examples/hello.rs`。

```rust
use hio_api_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = hio::rt::Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

## 接口

- `Router`：`new`、`with_state`、`route`、`get`、`post`、`put`、`delete`、`patch`、`head`、`nest`、`merge`、`layer`。
- `Server`：`bind`、`on`、`with_listener`、`cfg`、`with_shutdown_flag`、`with_ctrl_c`、`with_tls`、`serve`。
- `Response`：`new`、`ok`、`text`、`bytes`、`header`、`set_cookie`、`stream`、`stream_deferred`。
- `StreamBody` 与 `ChunkTx`：`channel`、`deferred`、`send`、`try_send`、`write_head`。
- `Layer` 与 `Service`：中间件契约，按值包装内层服务。
- `Ctx`：`peer`、`method`、`path`、`query`、`body`、`header`、`state`、`param`、`attr`。
- `SrvCfg`：请求头与请求体上限、长连接、读超时与排空窗口。

## TLS

启用 `tls` 特性后，把 `hio_tls::TlsAcceptor` 传给 `Server::with_tls`。未启用时不引入 TLS 依赖。
