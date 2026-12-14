[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Béarla](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Cínise Shimplí](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) an meánchearnál ginearálta HTTP: IP gléasóra inbhraite, CORS, teorainneacha méid choirp an iarrata agus logáil ama iarrata.

Ní lúnn an meánchearnál ach ceannta iarrata, túsáin an naisc agus airíonna iarrata; ní aithníonn sé fhrámiú RPC, biaicíní gléas ná códanna dearbhaithe, mar sin is féidir le feidhmeacha féadán ginearálta agus croí RPC na céanna sraitheanna a roinnt.

## Gnéithe

- Parsaíonn `RealIp` seansuíomh an ghléasóra, in ord, ó `CF-Connecting-IP`, `X-Real-IP`, `X-Forwarded-For` (an t-earaíon), agus tacaíonn sé le `ip:port` agus `[ipv6]:port`. Ní lúntar ceannta an chomhlacht ach nuair a bhíonn inbhraiteacht curtha i bhfeidhm go sonraitheach; ní mór ceann luach-amháin a bheith i láthair go díreach uair amháin agus an luach iomlán a pharsáil, agus díbhraítear é má dhúblaítear nó má tá comairne ann. Parsaíonn an chéad cheann a bhíonn i láthair de réir an ord thuas go neamhspleách, agus má níl ceann i gcúis ná má shéanmhaireann sé, titeann sé ar an túsáil an naisc. Nuair a theastaíonn ceann a pharsáil go neamhspleách, glaoch ar `RealIp::parse_head`.
- Scríobhann `set_real_ip` `IpAddr` parsaite chun airíonna an iarrata, agus léann `real_ip_of` / `real_ip_of_attr` agus titeann ar an túsáil. Fascann `Ip` an seansuíomh ina luach iarrata.
- A fhreagraíonn `Cors` le `204` ar `OPTIONS` réamhcheiste a bhaineann le `Access-Control-Request-Method` agus osclaíonn sé na modhanna agus na ceannta ceadaithe; téann `OPTIONS` ginearálta isteach sa rúta de ghaith. De ghnáth, cheadaíonn `Cors::new` aon fhoinse gan creidmheas, mar sin iolraíonn an freagra `*` gan réimse creidmheas; cuireann `with_credential(true)` creidmheas i bhfeidhm go sonraitheach, agus ó shin iolraíonn an polasaic na hfhoinsí iarrata seachas `*`. I gcás polasaic a bhíonn ag brath ar fhoinse an iarrata, sheolann sí `Vary: Origin` i gcónaí fiú má níl foinse ag an n-iarrat. Díbhraítear `Origin` dhúbailte: ní ghlacann sé le réamhcheist ná ní iolraíonn sé. Tacaíonn `CorsOrigin` le aon fhoinse, iolrú foinsí agus liosta seasta. De ghnáth, cheadaíonn an ceann iarrata `content-type` amháin, agus cuitear ceannta eile go sonraitheach trí `allow_header`.
- Díbhraíonn `BodyLimit` le `413` nuair a sháraíonn fad léirithe nó an coirp iarrata fágtach an teorainn.
- Tá `TraceLog` ag comharrú modh, slí, stádas, túsáil agus fad trí `log` ar sprioc `hio_srv_mw::trace`. Ní thomhaiseann sé aon rud nuair nach bhfuil `Info` ar siúl ar an sprioc.

## Úsáid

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
      // Tá gá le foinsí le creidmheas agus ceannta cód dearbhaithe a chheadú go sonraitheach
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

Is féidir na sraitheanna seo a chur go díreach ar rúthaí `hio_srv`.

Téann `Ip` isteach sa chroí RPC trí thógadóra:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Idirlíne

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, cuimsíonn `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: feidhmeanna scríofa agus léamha cáithéadaithe; is tairisigh inmheánacha iad na heochracha airí, ní féidir ach `IpAddr` a chur isteach.
- `Ip`: `get`, agus réimsí seansuímh poiblí; cuimsíonn `hio_api_core::Extract`, glacann feidhmeanna gnó le `Ext<Ip>`.
- `Cors` agus `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
