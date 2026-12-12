[![crates.io](https://img.shields.io/crates/v/hio_api_cookie.svg)](https://crates.io/crates/hio_api_cookie) [![docs.rs](https://img.shields.io/docsrs/hio_api_cookie)](https://docs.rs/crate/hio_api_cookie) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/cookie/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/cookie/i18n/zh/README.md)

# hio_api_cookie

Device cookie middleware and `DeviceId` extractor for [hio_api_core](https://atomgit.com/net3/hio/tree/main/api/core).

A device gets one stable random identity that survives sessions without a login. The middleware resolves it before the router, renews it when its issue day passes the interval, and stores the result in a request attribute that the extractor reads.

- [Features](#features)
- [Usage](#usage)
- [Interfaces](#interfaces)

## Features

- One `i` cookie holds a sixteen-byte id in unpadded base64url followed by the issue day as a three-byte count, with no separator. The value is twenty-six characters, and the id prefix stays stable across renewals, so an edge proxy can pin a device to one upstream.
- A missing or malformed id is replaced with random bytes. A bare or corrupted day keeps the id and only forces a reissue, so a damaged tail never drops the identity.
- The cookie carries a 400-day lifetime, `HttpOnly`, `Secure`, `Path=/` and `Partitioned`. Reusing it inside the renewal interval writes no header.
- The domain policy is the automatic registrable domain, a validated fixed domain, or host-only.
- `DeviceId` implements `hio_api_core::Extract` and reads the id and its flags through `Ctx::attr`; without the layer it generates a fresh identity instead of trusting a client cookie.

## Usage

The following example matches `examples/cookie.rs`.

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

The generated dispatcher hands the value to a business function as `Ext<DeviceId>`, which derefs to the extractor:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(device: Ext<hio_api_cookie::DeviceId>) -> Result<String> {
  Ok(device.as_b64())
}
```

## Interfaces

- `CookieI`: `new`, `with_name`, `with_domain`, `with_fixed_domain`, `with_renew_sec` and `with_tld_level`; it implements `hio_srv::Layer`.
- `CookieDomain`: `AUTO_TLD`, `HOST_ONLY` and `fixed`; an invalid name returns `CookieErr::BadDomain`.
- `CookieErr`: an invalid name or domain, or an automatic-domain label count below two.
- `DeviceId`: `bin`, `as_b64`, `is_new` and `is_renew`; it implements `Extract`.
- `DEVICE_ID_LEN`: byte length of the raw id.
