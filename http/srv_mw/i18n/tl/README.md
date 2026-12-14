[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Siminhong Tsino](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Ang pangkalahatang HTTP middleware ng [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): mapagkakatiwalaang IP ng kliyente, CORS, limitasyon sa laki ng request body, at log ng oras ng pagproseso ng request.

Binabasa lamang ng middleware ang mga request header, ang kabilang dulo ng koneksyon, at mga katangian ng request; hindi nito kinikilala ang RPC frame segmentation, device cookie, at verification code, kaya maaaring magbahagi ang ordinaryong server-side application at ang RPC kernel ng iisang set ng layer.

## Mga tampok

- Sunud-sunod na kinukuha ng `RealIp` ang address ng kliyente mula sa `CF-Connecting-IP`, `X-Real-IP`, at sa huling item ng `X-Forwarded-For`; sinusuportahan nito ang `ip:port` at `[ipv6]:port`. Binabasa lamang nito ang mga proxy header kapag hayagang pinagana ang pagtitiwala; kung isang value ang header, dapat itong lumitaw nang eksaktong isang beses at mabasa bilang buong value—kung mayroon itong mga ulit o kuwit, ito ay tatanggihan. Ang unang umiiral na header ayon sa nabanggit na pagkakasunod-sunod ang siyang eksklusibong babasahin; kung walang angkop na header o hindi ito mabasa, babalik ito sa kabilang dulo ng koneksyon. Kapag kailangang basahin nang hiwalay ang isang header, tawagin ang `RealIp::parse_head`.
- Isinusulat ng `set_real_ip` ang nabasang `IpAddr` sa mga katangian ng request; binabasa naman ng `real_ip_of` / `real_ip_of_attr` ito at babalik sa kabilang dulo kung wala. Ibinabalot ng `Ip` ang address bilang isang request value.
- Sumasagot ang `Cors` ng `204` sa mga preflight na `OPTIONS` na may `Access-Control-Request-Method` at inilalantad ang mga pinahihintulutang method at request header; ang mga ordinaryong `OPTIONS` ay karaniwang dumadaan sa routing. Sa default, pinahihintulutan ng `Cors::new` ang anumang pinagmulan at walang credentials, kaya naglalaman ang tugon ng `*` at walang mga field para sa credentials; hayagang pinagagana ang credentials gamit ang `with_credential(true)`, at pagkatapos nito ay ipapakita na ng wildcard na patakaran ang pinagmulan ng request sa halip na `*`. Kahit walang pinagmulan ang request, palaging ipinapadala ng patakarang nakadepende sa pinagmulan ang `Vary: Origin`. Tatanggihan ang mga paulit-ulit na `Origin`: hindi ito isasama sa preflight at hindi rin ito ipapakita. Sinusuportahan ng `CorsOrigin` ang anumang pinagmulan, pagpapakita ng pinagmulan, at isang nakapirming listahan. Sa default, `content-type` lamang ang pinahihintulutan sa mga request header; ang ibang mga header ay kailangang hayagang idagdag gamit ang `allow_header`.
- Itinatanggi ng `BodyLimit` ang request gamit ang `413` kapag ang idineklarang haba o ang natanggap nang request body ay lumampas sa limitasyon.
- Itinatala ng `TraceLog` sa pamamagitan ng `log` sa target na `hio_srv_mw::trace` ang method, path, status, kabilang dulo, at oras ng pagproseso. Kung hindi naka-enable ang `Info` sa target, wala itong sinusukat.

## Paggamit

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
      // Kailangang hayagang payagan ang mga pinagmulang may credentials at ang verification code header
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

Maaari ring direktang ikabit ang mga layer na ito sa router ng `hio_srv`.

Kinokonekta ng `Ip` ang sarili sa RPC kernel sa pamamagitan ng extractor:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Mga interface

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, at nagpapatupad ng `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: mga type-safe na function para sa pagsulat at pagbasa; ang key ng katangian ay isang panloob na constant at maaari lamang maglaman ng `IpAddr`.
- `Ip`: `get` at ang pampublikong field para sa address; nagpapatupad ng `hio_api_core::Extract`, at tumatanggap ang mga business function nito bilang `Ext<Ip>`.
- `Cors` at `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
