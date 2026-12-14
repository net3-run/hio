[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Beurla](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Sìneach Shìmplidh](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Am meadhan-bhogadh HTTP coitcheann aig [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): IP an neach-daoimh earbsach, CORS, crìochan air meud bodhaig an iarrtais agus logadh ùine an iarrtais.

Cha leugh am meadhan-bhogadh ach ceannan an iarrtais, an neach eile sa cheangal agus feartan an iarrtais; chan aithnich e roinneadh-pacaid RPC, coookiean inneil no còd dearbhaidh, agus mar sin faodaidh aplacaidean frithealaiche àbhaisteach agus e-karnel RPC an aon sreath a cho-roinn.

## Feartan

- Bidh `RealIp` a' mìneachadh seòladh an neach-daoimh a-rèir ùire bho `CF-Connecting-IP`, an uair sin `X-Real-IP` agus mu dheireadh bho phàirt dheireannach `X-Forwarded-For`; tha e a' toirt taic do `ip:port` agus `[ipv6]:port`. Cha leugh e ceannan progsaidh ach nuair a thathar a' cur earbsachd gu soilleir an cèill; feumaidh ceann aon-luach nochdadh aon turas dìreach agus a bhith air a mhìneachadh mar luach slàn, agus tèid a dhiùltadh ma tha e dùbailte no a' gabhail a-steach comaig. Tha a' chiad cheann a tha ann a rèir an ùire gu h-àrd a' faighinn a' mhìneachaidh gu tur; mura h-eil ceann iomchaidh ann no nach gabh a mhìneachadh, thèid tilleadh gu neach eile sa cheangal. Nuair a dh'fheumar ceann a mhìneachadh fa leth, glèidh `RealIp::parse_head`.
- Sgrìobhas `set_real_ip` an `IpAddr` a chaidh a mhìneachadh gu feartan an iarrtais; leughaidh `real_ip_of` / `real_ip_of_attr` e agus thèid tilleadh gu neach eile sa cheangal ma dh'fhàilligeas e. Bidh `Ip` a' cuimseachadh an t-seòlaidh mar luach iarrtais.
- Freagras `Cors` le `204` air iarrtasan ro-sgrùdaidh `OPTIONS` aig a bheil `Access-Control-Request-Method`, agus foillsichidh e na dòighean agus na ceannan iarrtais a tha ceadaichte; thèid iarrtasan `OPTIONS` àbhaisteach a chur air adhart chun an ruitheadair mar as àbhaist. Le `Cors::new`, tha a h-uile tùs ceadaichte mar bhunaiteach agus chan eil creideasan an sàs, agus mar sin tha `*` san fhreagairt gun fhiolaidhean creideasan. Thèid creideasan a chomasachadh gu soilleir le `with_credential(true)`; às dèidh sin, nochdaidh an ro-innleachd chuibheasach tùs na h-iarrtais seach `*`. Ma tha an ro-innleachd an urra ri tùs na h-iarrtais, thèid `Vary: Origin` a chur an-còmhnaidh fiù 's mura h-eil tùs ann san iarrtas. Tèid dùblachan `Origin` a dhiùltadh: cha bhi iad an sàs ann an ro-sgrùdadh agus cha tèid an nochdadh a-rithist. Tha `CorsOrigin` a' toirt taic do thùsan saor, tùsan a thèid an nochdadh a-rithist agus liostaichean stèidhichte. Mar bhunaiteach, chan eil ach `content-type` ceadaichte mar cheann iarrtais; feumar ceannan eile a chur ris gu soilleir le `allow_header`.
- A' diùltadh le `413` nuair a thèid fad a chaidh ainmeachadh no bodhaig na h-iarrtais a chaidh a chruinneachadh thar na crìche, le `BodyLimit`.
- Clàras `TraceLog` dòigh, slighe, staid, neach eile sa cheangal agus ùine tro `log` air amas `hio_srv_mw::trace`. Mura h-eil `Info` air a chomasachadh air an amas, cha thèil dad a thomhas.

## Cleachdadh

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
      // Feumar tùsan le creideasan agus ceannan còd dearbhaidh a leigeil troimhe gu soilleir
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

Faodar na sreathan seo a cheangal gu dìreach air ruitheadair `hio_srv` cuideachd.

Bidh `Ip` a' ceangal ris e-karnel RPC tro tharraingear:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Eadar-aghaidhean

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, a' coileanadh `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: gnìomhan sgrìobhaidh is leughaidh seòrsichte; 's e seasmhachd bhroinn a th' ann an euchd an fheairt, agus chan fhaodar ach `IpAddr` a stòradh ann.
- `Ip`：`get`，agus raon seòlaidh fosgailte；cuir `hio_api_core::Extract` an gnìomh，agus gabhaidh gnìomhan gnìomhachais a-steach tro `Ext<Ip>`。
- `Cors` agus `CorsOrigin`：`new`、`with_origin`、`allow_method`、`allow_header`、`with_credential`、`with_max_age`。
- `BodyLimit`：`new`。
- `TraceLog`：`new`。
