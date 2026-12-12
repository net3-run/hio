[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/core/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/core/i18n/zh/README.md)

# hio_api_core

Streaming batch RPC kernel built on the hio thread-local runtime and [icode](https://atomgit.com/i18n-site/rs/tree/main/icode), on top of [hio_srv](https://atomgit.com/net3/hio/tree/main/srv).

This crate sits above the protocol server and is not re-exported by the `hio`
facade; application code depends on it directly.

One PUT request carries a batch of icode-encoded calls. The server runs every call concurrently on the core that accepted the connection and writes the results into an explicitly framed response stream in completion order; one call may also keep pushing items. When the batch contains a call that writes response headers, the head waits for the last such call and is sent once with every accumulated field.

- [Features](#features)
- [Usage](#usage)
- [Interfaces](#interfaces)

## Features

- The request body is a `CallLi`: parallel lists hold the call ids, function ids and icode-encoded arguments. Decoding validates equal lengths, non-zero, unique call ids and the count and byte limits, and rejects an oversized body before the columnar decoder allocates.
- The response stream uses explicit frames inside the HTTP chunked body: `[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]`. Call ids start at 1; call id 0 is reserved for a batch-level protocol error. Parsing never depends on transport packet boundaries, and the compact LEB128 varint rejects values wider than the target integer as well as non-minimal encodings with redundant bytes.
- Frame parsing borrows the response buffer instead of copying payloads, so a caller can read frames in arrival order without extra allocation. A failed decode leaves the caller's cursor untouched.
- Status codes cover success, stream items, stream end, business errors, captcha, unauthenticated, forbidden, rate limit, unknown function, invalid arguments, batch limit, internal failure and middleware failure.
- The error model separates framework status from strongly typed business errors. A business error converts through `?`, a status may be returned bare or with an encoded payload, and a status from an extractor converts into any business result.
- Concurrent calls of one batch share the request context. A custom extractor is cached by type: one `from_ctx` runs while the others wait; a failure is shared too, and a cancelled owner fails its waiters instead of hanging them.
- `Ctx::attr` exposes the request attributes a mounted middleware attached, so an external `Extract` implementation reads them without the kernel knowing any business field. Device cookies, captcha tokens and the trusted client IP live in [hio_api_cookie](https://atomgit.com/net3/hio/tree/main/api/cookie), [hio_api_captcha](https://atomgit.com/net3/hio/tree/main/api/captcha) and [hio_srv_mw](https://atomgit.com/net3/hio/tree/main/srv_mw).
- The write-head barrier follows a compile-time signature flag: without a head-writing call the response head is sent at once; with one, every call still starts concurrently, ordinary result frames wait in the writer, and the last head-writing call merges the accumulated headers and releases them together. The barrier is accounted from the call sender's `Drop`, so a panicking or cancelled head call still releases the head.
- A call closes after its terminal frame; later frames of the same call are ignored.
- A server-streaming call pushes items through `StreamTx`. When the client closes the connection the underlying sender fails at once, so the producer can stop.
- All state stays in `Rc`, `Cell` and `RefCell`: no cross-core lock, atomic or boxed future enters the path.

## Usage

The following example matches `examples/rpc.rs`.

```rust
use core::str::from_utf8;
use std::rc::Rc;

use hio::rt::{Runtime, current_net_core};
use hio_api_core::{Ctx, Extract, FrameTx, Result, RpcHandler, RpcService, SetCookie, State};
use hio_srv::{Router, Server};

// Demo dispatcher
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

// Signed-in user, extracted once per batch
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

// Demo business error
#[derive(Debug, icode::Encode)]
enum BizErr {
  Locked,
}

// Business function: `?` forwards an extractor status through `Result<_, BizErr>`
async fn profile(ctx: &Ctx) -> Result<String, BizErr> {
  let user = ctx.extract::<AuthUser>().await?;
  if user.name.is_empty() {
    return Err(BizErr::Locked.into());
  }
  Ok(user.name.clone())
}

// Echoes one UTF-8 argument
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

`Extract::from_ctx` returns the crate `Result`, while `Ctx::extract` returns `StatusErr`; these conversions let a business function use `?` whether it returns `Result<T>` or `Result<T, BizErr>`.

## Interfaces

- `RpcHandler`: `writes_head` and `call`; generated code implements the dispatch of one function group.
- `RpcService`: `new`, `with_cfg` and `with_batch_limit`; it implements `Handler`, mounts directly through `Router::put` and accepts middleware layers.
- `Ctx`: `peer`, `ip`, `attr`, `attr_li`, `method`, `method_str`, `version`, `path`, `target`, `query`, `head`, `header`, `body` and `extract`.
- `Extract` and `Ext`: the custom extractor contract and the wrapper handed to business functions.
- `SetHeader`: append response fields and override the status. `SetCookie`: append cookies.
- `FrameTx`: `send_state`, `send_status`, `ok`, `reply`, `reply_stream` and `stream_tx`.
- `StreamTx`: `send`, writing `StreamItem` frames.
- `State`, `ApiErr`, `StatusErr` and `Result`: status codes, the error carrier, the extractor status and the result alias.
- `Frame`, `FrameRef`, `FrameReader`, `FrameErr` and `decode_frame_li`: response frame codec, where `FrameRef` borrows payloads from the source buffer.
- `CallLi` and `RpcCfg`: the request batch and its count, length and raw-body limits.
