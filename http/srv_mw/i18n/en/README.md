[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Simplified Chinese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

General-purpose HTTP middleware for [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): trusted client IPs, CORS, request body size limits, and request latency logging.

The middleware only reads request headers, the connection peer, and request attributes. It is unaware of RPC frame segmentation, device cookies, and verification codes, so regular server-side applications and the RPC kernel can share the same layer stack.

## Features

- `RealIp` parses the client address in sequence from `CF-Connecting-IP`, `X-Real-IP`, and the last entry in `X-Forwarded-For`, supporting `ip:port` and `[ipv6]:port`. Proxy headers are read only when trust is explicitly enabled; a single-value header must appear exactly once and be parsed as a whole value—duplicates or commas cause rejection. The first existing header in the above order is exclusively used for parsing; if no candidate headers exist or the applicable one is unparseable, it falls back to the connection peer. Call `RealIp::parse_head` when a header needs to be parsed in isolation.
- `set_real_ip` writes the parsed `IpAddr` into the request attributes, while `real_ip_of` / `real_ip_of_attr` read it and fall back to the peer. `Ip` wraps the address into a request value.
- `Cors` responds to preflight `OPTIONS` requests carrying `Access-Control-Request-Method` with `204`, advertising the allowed methods and request headers; regular `OPTIONS` requests proceed to routing as usual. `Cors::new` allows any origin by default without credentials, so the response carries `*` and omits the credential field; credentials are explicitly enabled via `with_credential(true)`, after which the wildcard policy echoes the request origin instead of `*`. Policies that depend on the request origin always send `Vary: Origin`, even when the request carries no origin. Duplicate `Origin` headers are rejected: they are excluded from preflight checks and not echoed back. `CorsOrigin` supports any origin, echoing the origin, and a fixed list. The default allowed request header is `content-type` only; other headers must be explicitly appended via `allow_header`.
- `BodyLimit` rejects requests with `413` when the declared length or the received body exceeds the limit.
- `TraceLog` records the method, path, status, peer, and latency on the `hio_srv_mw::trace` target via `log`. No measurements are taken if the target does not have `Info` enabled.

## Usage

```rust
use hio::rt::current_net_core;
use hio_srv::{Router, Server};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

fn main() -> hio::IoResult<()> {
  let rt = hio::Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { "hello" })
      .layer(RealIp::new().trusted())
      // Origins with credentials and verification code headers must be explicitly allowed
      .layer(
        Cors::new()
          .with_origin(CorsOrigin::Echo)
          .with_credential(true)
          .allow_header("c"),
      )
      .layer(BodyLimit::new(1024 * 1024))
      .layer(TraceLog::new());
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

These layers can also be mounted directly on the `hio_srv` router.

`Ip` hooks into the RPC kernel via an extractor:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Interfaces

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; implements `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: typed write and read functions; the attribute key is an internal constant and can only hold an `IpAddr`.
- `Ip`: `get` and public address fields; implements `hio_api_core::Extract`, so business functions can receive it as `Ext<Ip>`.
- `Cors` and `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
