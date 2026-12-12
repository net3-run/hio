# hio_srv

The HTTP server for hio. HTTP/1.1 is provided by default, with HTTP/2 and HTTP/3 available via feature flags.

Request headers are parsed in place within the read window; routes and middleware are composed into generic types at compile time. Responses support one-shot buffering and streaming. Each connection stays on the core that accepted it; the request path contains no `Arc`, locks, `dyn` objects, or boxed futures.

## Core Features

- Zero-copy request header parsing: field names and values are byte spans within the read window, not copied into `String`; SIMD scanning, RFC 9110 token tables, and chunked decoding come from `hio_http1`, sharing the same security kernel as the client.
- Strict request-smuggling prevention: rejects concurrent `Content-Length` and `Transfer-Encoding`, duplicate length values, obs-fold, and control characters; caps request header size and field count.
- Supports empty request bodies, `Content-Length` bodies, and `Transfer-Encoding: chunked` bodies, all decoded into a uniform `LocalBuf`.
- `H1Conn` can read the request body into a `LocalBuf` or yield it chunk by chunk; the `Router` path collects the complete request body before dispatch, so handler functions always receive the full content.
- Responses support one-shot buffering and chunked streaming; the streaming send handle is `ChunkTx`.
- `StreamBody::deferred` and `ChunkTx::write_head` support deferred flushing of response headers; the synchronous `ChunkTx::release_head` is available for `Drop` guards. Together they enable a write-header barrier at the upper layer.
- When a connection write fails, the channel is closed immediately; subsequent `ChunkTx` sends return errors, allowing business coroutines to cancel at once.
- The generic `Router` supports `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, and `layer`.
- Optional `tls` feature: server-side handshakes via `hio_tls`.
- Optional `h2` feature: an HTTP/2 server with HPACK, multiplexed streams, flow control, `PRIORITY` parsing, `PING`, `RST_STREAM`, and `GOAWAY`.
- Optional `h3` feature: an HTTP/3 server built on `hio_quic`, supporting RFC 9114 frames, RFC 9204 QPACK, dual-stack TCP/UDP listening on the same port, and `Alt-Svc` discovery. When this feature is disabled, no HTTP/3 or QUIC code is compiled.
- TLS connections are dispatched by ALPN; plaintext connections first probe for an h2c connection preface, and HTTP/1.1 requests are handed to the HTTP/1.1 parser without waiting for the preface.
- HTTP/2 streaming responses reuse `ChunkTx` and the deferred-header barrier, with flow-control back-pressure; when the peer resets the stream, the business side is aborted immediately.
- Graceful shutdown via the Ctrl+C/SIGTERM latch provided by `hio_signal::ShutdownFlag` and `watch_ctrl_c`, waiting for in-flight connections to drain within the configured window.

## Usage

The example below corresponds to `examples/hello.rs`.

```rust
use hio::{Runtime, rt::current_net_core, signal::ShutdownFlag};
use hio_srv::{Response, Router, Server};

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { Response::ok("hello") })
      .get("/health", || async { Response::ok("ok") });
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .with_shutdown_flag(ShutdownFlag::new())
      .serve(app)
      .await
  })
}
```

This crate only exposes the explicit, receive-driven `Server::on` and `Server::with_listener`. The implicit, runtime-capturing `bind` and `with_ctrl_c` are provided by the façade [`hio::srv::Server`](https://atomgit.com/net3/hio/blob/main/hio/i18n/zh/README.md), avoiding a reverse dependency from the protocol crate to the façade.

## API

- `Router`: `new`, `with_state`, `route`, `get`, `post`, `put`, `delete`, `patch`, `head`, `nest`, `merge`, `layer`.
- `Server`: `on`, `with_listener`, `cfg`, `with_shutdown_flag`, `with_alt_svc`, `with_tls`, `local_addr`, `serve`, `serve_h3`.
- `H3Cfg`: `new`, `with_qpack`; the QUIC endpoint and QPACK table parameters for `serve_h3`; connection limits and timeouts are uniformly sourced from `SrvCfg`.
- `Response`: `new`, `ok`, `text`, `from_vec`, `header`, `set_cookie`, `with_alt_svc`, `stream`, `stream_deferred`.
- `StreamBody` and `ChunkTx`: `channel`, `deferred`, `send`, `try_send`, `write_head`, `release_head`; before the deferred header is flushed, `header`, `set_cookie`, and `set_status` can still be called.
- `Layer` and `Service`: the middleware contract, wrapping the inner service by value.
- `Ctx`: `peer`, `method`, `path`, `query`, `body`, `header`, `state`, `param`, `attr`.
- `SrvCfg`: request header and body limits, keep-alive connections, per-read timeout, total header budget, drain window, and `with_max_stream_limit`; `with_head_timeout` sets the `head_timeout` total header budget, which respectively bounds the TLS handshake, plaintext HTTP/2 probing, the post-handshake preface, and the span from the first header byte to the complete request header; a single HTTP/3 request header is also subject to the same budget; keep-alive idle waiting on an established connection remains governed solely by `read_timeout`.
## File Layout

- `src/server.rs`: `Server` binding, listening, graceful shutdown, and protocol dispatch.
- `src/router.rs`, `src/layer.rs`: generic routing, method matching, and middleware layers.
- `src/ctx.rs`, `src/body.rs`, `src/http.rs`: public types for request context, request body, HTTP version, and so on.
- `src/response.rs`, `src/write.rs`: buffered responses, `StreamBody`, `ChunkTx`, and the write-header barrier.
- `src/h1/`: HTTP/1.1 connections and header views; framing grammar, field splitting, and chunked decoding come from `hio_http1`; `scan.rs` retains only the server-side specializations.
- `src/h2/`: HTTP/2 connections and stream tables; `conn/` is split into dispatch, frames, lifecycle, pump, and state.
- `src/h3/`: HTTP/3 header views and write coroutines.

## TLS

After enabling the `tls` feature, pass `hio_tls::TlsAcceptor` to `Server::with_tls`. When disabled, no TLS dependencies are introduced.

## HTTP/2

Enables the `h2` feature. The default build still includes only HTTP/1.1; when disabled, no dependencies are added.

TLS connections are dispatched by ALPN: negotiating `h2` enters an HTTP/2 connection, negotiating `http/1.1` or failing to negotiate a protocol enters HTTP/1.1, and other protocols are closed directly. The server declares the supported protocol list using built-in constants:

```rust
// The rustls server configuration lists the ALPN protocols supported by this service.
server_cfg.alpn_protocols = vec![
  hio_srv::ALPN_PROTOCOL_H2.to_vec(),
  hio_srv::ALPN_PROTOCOL_HTTP11.to_vec(),
];
```

Plaintext connections probe the HTTP/2 connection preamble, comparing byte by byte and stopping at the first mismatch; therefore, short HTTP/1.1 requests are handed to the HTTP/1.1 parser without waiting for subsequent bytes. Bytes read during probing are replayed unchanged to that parser.

In an HTTP/2 request, the handler reads `Version::Http2` and continues using the same `Ctx`, `Router`, `Response`, `StreamBody`, and `ChunkTx`. Buffered responses are encoded as one `HEADERS` frame and flow-controlled `DATA` frames; before sending headers, streaming responses honor the delayed header barrier, then split each data block according to the peer frame size and the connection- and stream-level send windows. When the peer sends `RST_STREAM`, the stream is aborted immediately, and the next `ChunkTx::send` on the application side returns `StreamClosed`. `SrvCfg::with_max_stream_limit` sets the advertised concurrent stream limit.

On shutdown, the connection sends a `GOAWAY` carrying the first rejected stream number, rejects new streams, and waits for accepted streams to complete; the connection is closed after the stream table is cleared or the drain window expires.

## HTTP/3

Enabling the `h3` feature integrates QUIC transport and the HTTP/3 protocol stack; when disabled, the build contains no HTTP/3 or QUIC code.

`Server::serve_h3` binds a UDP socket on the same address as the TCP listener and drives both transports concurrently. HTTP/1.1 and HTTP/2 connections use TCP, while QUIC connections use UDP and are converted into HTTP/3 request streams. Both transports share the same `Router`, the same shutdown switch, and the same `Ctx`, `Response`, `StreamBody`, and `ChunkTx`: the handler reads `Version::Http3`, and all other behavior is exactly the same as HTTP/1.1 and HTTP/2. Delayed response headers and streaming response bodies use the same header-write barrier and cancellation semantics.

When any loop ends, `serve_h3` stops the remaining transports and returns the error that caused the termination. Graceful shutdown and QUIC drain completion return `Ok`.

The QUIC TLS configuration must list `hio_h3::ALPN_H3`. After learning the endpoint through `Alt-Svc`, the client connects to the same port over UDP.

```rust
use core::net::SocketAddr;

let addr: SocketAddr = "127.0.0.1:8443".parse()?;
let app = Router::new().get("/", || async { Response::ok("hello") });
Server::on(current_net_core(), addr)?
  .with_alt_svc(addr.port())
  .serve_h3(app, H3Cfg::new(addr, quic_server_cfg))
  .await
```

`Server::with_alt_svc` and `Response::with_alt_svc` append `Alt-Svc: h3=":PORT"; ma=86400` to HTTP/1.1, HTTP/2, and HTTP/3 responses. If the response already has an `alt-svc` field, its original value is preserved; when the port is 0, it is ignored. If QUIC is terminated by a reverse proxy, pass the proxy's own port.

When the client sends `STOP_SENDING` for a response stream, the HTTP/3 write coroutine is awakened immediately. The write coroutine discards the response body receiver, and the next `ChunkTx::send` on the application side immediately returns `StreamClosed`; streaming RPC generators do not need to wait for a request that will never complete.

During a hot restart, the QUIC endpoint carries the generation and core number in the DCID issued by the server. The eBPF `SK_REUSEPORT` program sends short-header packets from the old generation back to the socket holding their keys, while new Initial packets follow the current generation. After the shutdown switch is triggered, the old endpoint sends a `GOAWAY` with the first rejected stream number, rejects new requests, continues serving all accepted streams, and exits after the endpoint is drained.
