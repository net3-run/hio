# hio_api_core

Built on the hio single-core runtime and the streaming batch RPC kernel from [icode](https://atomgit.com/i18n-site/rs/tree/main/icode), atop [hio_srv](https://atomgit.com/net3/hio/tree/main/srv).

A single PUT request carries a batch of icode-encoded calls. The server concurrently executes all subcalls on the core that accepted the connection and writes results into an explicitly framed response stream in completion order; individual calls can also continuously push data. When the batch contains calls that write response headers, the headers are held until the last header-writing call finishes, then sent together.

## Key Features

- The request body is `CallLi`; parallel lists respectively provide the call sequence number, function ID, and icode-encoded input arguments; during decoding, validate that their lengths match, call sequence numbers are non-zero and unique, and the batch count and byte limit are respected; an over-limit request body is rejected before columnar decoding allocates memory.
- The response stream uses explicit framing within the HTTP chunked body: `[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]`; call sequence numbers start at 1, with 0 reserved for batch-level protocol errors; parsing does not depend on transport-layer packet boundaries; variable-length integers use compact LEB128, and non-minimal encodings that exceed the integer width or use redundant bytes are rejected as protocol errors.
- Frame parsing borrows the response buffer directly without copying payloads, allowing callers to read frames in arrival order. On a decode failure the caller's cursor is not advanced.
- Status codes cover success, streaming entry, stream end, business error, verification code, unauthenticated, unauthorized, rate-limited, function not found, invalid input, batch limit exceeded, internal error, and middleware error.
- The error model distinguishes framework status from strongly typed business errors. Business errors can be auto-converted with `?`; status codes can be returned bare or carry an encoded payload. Status returned by extractors can also be converted into any business error type.
- Concurrent subcalls within the same batch share the request context. Custom extractors are cached by type: when multiple subcalls extract the same type simultaneously, `from_ctx` runs only once and the rest wait to reuse the result. Failures are likewise shared; if the extraction task is cancelled, waiters receive the error rather than hanging indefinitely.
- `Ctx::attr` exposes request attributes mounted by middleware, so external `Extract` implementations can read them without the kernel needing to know about any business fields. Device cookies, verification codes, and trusted client IPs are provided by [hio_api_cookie](https://atomgit.com/net3/hio/tree/main/api/cookie), [hio_api_captcha](https://atomgit.com/net3/hio/tree/main/api/captcha), and [hio_srv_mw](https://atomgit.com/net3/hio/tree/main/srv_mw) respectively.
- The header-write barrier is marked at compile time by signature: if the batch contains no header-writing calls, response headers are sent immediately. If it does, all subcalls are first executed concurrently, result frames from ordinary calls are held, and when the last header-writing call finishes, the headers are merged and released in one shot. The barrier is settled by the `Drop` of the call sender, so headers are still released even if a header-writing call panics or is cancelled.
- A call is closed after its termination frame; subsequent duplicate sends are ignored.
- The server-side streaming interface continuously sends entries via `StreamTx`; when a client disconnect closes the underlying channel, the send returns an error immediately, allowing the business task to exit.
- All state uses `Rc`, `Cell`, and `RefCell`; no cross-core locks, atomic operations, or boxed futures are introduced.

## Usage

The example below corresponds to `examples/rpc.rs`.

```rust
use core::str::from_utf8;
use std::rc::Rc;

use hio::rt::{Runtime, current_net_core};
use hio_api_core::{Ctx, Extract, FrameTx, Result, RpcHandler, RpcService, SetCookie, State};
use hio_srv::{Router, Server};

// Demonstrates the dispatcher
struct Api;

impl RpcHandler for Api {
  fn writes_head(&self, func_id: u32) -> bool {
    func_id == 2
  }

  async fn call(
    &self,
    ctx: Rc<Ctx>,
    func_id: u32,
    _call_id: u32,
    arg: Vec<u8>,
    tx: FrameTx,
  ) {
    match func_id {
      1 => {
        let _ = tx.reply(echo(&arg)).await;
      }
      2 => {
        SetCookie::new(Rc::clone(&ctx)).set_max("sid", "token");
        let _ = tx.ok(&"signed in").await;
      }
      3 => {
        let stream = tx.stream_tx::<u32>();
        for item in [1, 2, 3] {
          if stream.send(&item).await.is_err() {
            return;
          }
        }
        let _ = tx.reply_stream::<()>(Ok(())).await;
      }
      4 => {
        let _ = tx.reply(profile(&ctx).await).await;
      }
      _ => {
        let _ = tx.send_status(State::MissFunc).await;
      }
    }
  }
}

// Extracts the logged-in user once per batch
struct AuthUser {
  name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let Some(name) = ctx.header("x-user") else {
      return Err(State::NeedSignin.into());
    };
    Ok(Self {
      name: name.to_owned(),
    })
  }
}

// Demonstrates business errors
#[derive(Debug, icode::Encode)]
enum BizErr {
  Locked,
}

// Business function: `?` propagates extractor status to `Result<_, BizErr>`
async fn profile(ctx: &Ctx) -> Result<String, BizErr> {
  let user = ctx.extract::<AuthUser>().await?;
  if user.name.is_empty() {
    return Err(BizErr::Locked.into());
  }
  Ok(user.name.clone())
}

// Echoes back a UTF-8 parameter
fn echo(arg: &[u8]) -> Result<String> {
  Ok(from_utf8(arg).unwrap_or_default().to_owned())
}

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new().put("/rpc", RpcService::new(Api));
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

`Extract::from_ctx` returns the crate's `Result`; `Ctx::extract` returns `StatusErr`. Both conversions let a business function use `?` to propagate errors directly, whether it returns `Result<T>` or `Result<T, BizErr>`.

## Interfaces

- `RpcHandler`: `writes_head` and `call`; generated code implements dispatch for each function group.
- `RpcService`: `new`, `with_cfg`, `with_batch_limit`; implements `Handler` and can be mounted directly on `Router::put` with additional middleware layers stacked on top.
- `Ctx`: `peer`, `ip`, `attr`, `attr_li`, `method`, `method_str`, `version`, `path`, `target`, `query`, `head`, `header`, `body`, `extract`.
- `Extract` and `Ext`: the contract for custom extractors and a wrapper type for business functions.
- `SetHeader`: appends response headers and overrides the status code. `SetCookie`: appends a cookie.
- `FrameTx`: `send_state`, `send_status`, `ok`, `reply`, `reply_stream`, `stream_tx`.
- `StreamTx`: `send`, which sends a `StreamItem` frame.
- `State`, `ApiErr`, `StatusErr`, `Result`: status codes, error carriers, extractor status, and result aliases.
- `Frame`, `FrameRef`, `FrameReader`, `FrameErr`, and `decode_frame_li`: response frame encoding/decoding, where `FrameRef` borrows the source buffer with zero copy.
- `CallLi` and `RpcCfg`: request batch with limits on call count, length, and raw request body size.
