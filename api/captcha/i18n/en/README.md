[![crates.io](https://img.shields.io/crates/v/hio_api_captcha.svg)](https://crates.io/crates/hio_api_captcha) [![docs.rs](https://img.shields.io/docsrs/hio_api_captcha)](https://docs.rs/crate/hio_api_captcha) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/captcha/README.md) [![Simplified Chinese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/captcha/i18n/zh/README.md)

# hio_api_captcha

The captcha retry credential extractor for [hio_api_core](https://atomgit.com/net3/hio/tree/main/api/core).

After a call returns a captcha status, the browser retries with the verification credential in the `c` header. The extractor decodes that header into a `CaptchaToken`, so the RPC kernel needs no awareness of this business field.

## Core Features

- Decodes the `c` header as unpadded base64url, rejecting padding, foreign characters, and non-zero trailing bits.
- When the header is absent, extraction yields a none marker; when the header is present but empty or malformed, it returns `State::ArgsInvalid` — the two cases are distinguishable.
- `require` returns `State::Captcha` when no credential is present; this status error can be converted into any business result via `?`.
- `CAPTCHA_HEADER` provides the header name for use with CORS `allow_header` and in tests.

## Usage

The examples below correspond to `examples/captcha.rs`.

```rust
use std::rc::Rc;

use hio::rt::{Runtime, current_net_core};
use hio_api_captcha::CaptchaToken;
use hio_api_core::{Ctx, FrameTx, Result, RpcHandler, RpcService};
use hio_srv::{Router, Server};

// Demo dispatcher
struct Api;

impl RpcHandler for Api {
  fn writes_head(&self, _func_id: u32) -> bool {
    false
  }

  async fn call(&self, ctx: Rc<Ctx>, _func_id: u32, _call_id: u32, _arg: Vec<u8>, tx: FrameTx) {
    let _ = tx.reply(verify(&ctx).await).await;
  }
}

// Business function: pass through the credential via `?`
async fn verify(ctx: &Ctx) -> Result<Vec<u8>> {
  let token = ctx.extract::<CaptchaToken>().await?;
  Ok(token.require()?.to_vec())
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

The generated dispatcher hands the credential to the business function via `Ext<CaptchaToken>`:

```rust
use hio_api_core::{Ext, Result};

pub async fn verify(token: Ext<hio_api_captcha::CaptchaToken>) -> Result<Vec<u8>> {
  Ok(token.require()?.to_vec())
}
```

When mounting `hio_srv_mw::Cors`, use `.allow_header(hio_api_captcha::CAPTCHA_HEADER)` to allow the retry request header.

## API

- `CaptchaToken`: `from_head`, `none`, `as_ref`, `is_some`, and `require`; implements `Extract`.
- `CAPTCHA_HEADER`: the request header name.
