[![crates.io](https://img.shields.io/crates/v/hio_api_cookie.svg)](https://crates.io/crates/hio_api_cookie) [![docs.rs](https://img.shields.io/docsrs/hio_api_cookie)](https://docs.rs/crate/hio_api_cookie) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/cookie/README.md) [![Simplified Chinese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/cookie/i18n/zh/README.md)

# hio_api_cookie

The device cookie middleware and `DeviceId` extractor for [hio_api_core](https://atomgit.com/net3/hio/tree/main/api/core).

A device obtains a stable random identity even without logging in. The middleware resolves the identity before routing, reissues it when the issue date exceeds the renewal interval, and writes the result into request attributes for the extractor to read.

## Core Features

- A single `i` cookie is used, with a value of the unpadded base64url encoding of a 16-byte identifier followed by a 3-byte issue date, with no delimiter. The value is always 26 characters; the identifier prefix remains unchanged on renewal, allowing edge proxies to pin a device to the same backend.
- A missing or invalid identifier is replaced with random bytes. A missing or corrupted issue date preserves the identifier and only triggers reissue; corruption at the tail does not lose the identity.
- The cookie has a 400-day validity period with `HttpOnly`, `Secure`, `Path=/`, and `Partitioned`. Within the renewal interval it is reused without writing response headers.
- The domain policy supports automatic eTLD+1, a validated fixed domain, and host-only.
- `DeviceId` implements `hio_api_core::Extract`, reading the identifier and flags via `Ctx::attr`; when the middleware is not mounted a new identity is generated and client-supplied cookies are not trusted.

## Usage

The following example corresponds to `examples/cookie.rs`.

```rust
use std::rc::Rc;

use hio::rt::{Runtime, current_net_core};
use hio_api_cookie::{CookieDomain, CookieI, DeviceId};
use hio_api_core::{Ctx, FrameTx, RpcHandler, RpcService};
use hio_srv::{Router, Server};

// Demo dispatcher
struct Api;

impl RpcHandler for Api {
  fn writes_head(&self, _func_id: u32) -> bool {
    false
  }

  async fn call(&self, ctx: Rc<Ctx>, _func_id: u32, _call_id: u32, _arg: Vec<u8>, tx: FrameTx) {
    match ctx.extract::<DeviceId>().await {
      Ok(device) => {
        let _ = tx.ok(&device.as_b64()).await;
      }
      Err(err) => {
        let _ = tx.send_state(err.0, err.1).await;
      }
    }
  }
}

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .put("/rpc", RpcService::new(Api))
      .layer(CookieI::new().with_domain(CookieDomain::AUTO_TLD));
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

The generated dispatcher passes the value to the business function via `Ext<DeviceId>`; `Ext` dereferences to the extractor:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(device: Ext<hio_api_cookie::DeviceId>) -> Result<String> {
  Ok(device.as_b64())
}
```

## API

- `CookieI`: `new`, `with_name`, `with_domain`, `with_fixed_domain`, `with_renew_sec`, and `with_tld_level`; implements `hio_srv::Layer`.
- `CookieDomain`: `AUTO_TLD`, `HOST_ONLY`, and `fixed`; returns `CookieErr::BadDomain` when the name is invalid.
- `CookieErr`: raised when the name or domain is invalid, or the automatic eTLD+1 has fewer than 2 labels.
- `DeviceId`: `bin`, `as_b64`, `is_new`, and `is_renew`; implements `Extract`.
- `DEVICE_ID_LEN`: the byte length of the raw identifier.
