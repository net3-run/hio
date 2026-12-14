[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angla](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Simpligita ĉina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Ĝenerala HTTP-mezfaco de [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): fidindebla klienta IP-adreso, CORS, limigo de la grandeco de la petokorpo kaj logado de la daŭro de petoj.

La mezfaco nur legas petkapojn, la kontraŭan finon de la konekto kaj petajn ecojn; ĝi ne rekonas RPC-fragmentadon, aparatajn kuketojn nek kontrolkodojn, do ordinaraj servilaj aplikoj kaj la RPC-kerno povas kune uzi la saman aron da mezfacoj.

## Trajtoj

- `RealIp` sinsekve elprenas la klientan IP-adreson el `CF-Connecting-IP`, `X-Real-IP` kaj la lasta elemento de `X-Forwarded-For`; ĝi subtenas `ip:port` kaj `[ipv6]:port`. Prokuraj kapoj estas legataj nur kiam fido estas eksplicite aktivigita; unuvalora kapo devas aperi precize unufoje kaj esti tute analizebla – ripeto aŭ koma signo kaŭzas rifuzon. La unua ekzistanta kapo laŭ la supra ordo estas ekskluzive analita; se nenia kandidata kapo ekzistas aŭ ĝi ne estas analizebla, oni revenas al la kontraŭa fino de la konekto. Por aparte analizi kapon, nomu `RealIp::parse_head`.
- `set_real_ip` skribas la jam analizitan `IpAddr` en la petajn ecojn; `real_ip_of` / `real_ip_of_attr` legas ĝin kaj revenas al la kontraŭa fino. `Ip` envolvas la adreson en petan valoron.
- `Cors` respondas per `204` al antaŭaj `OPTIONS`-petoj enhavantaj `Access-Control-Request-Method` kaj anoncas la permesitajn metodojn kaj petkapojn; ordinaraj `OPTIONS`-petoj normale iras al la rutado. `Cors::new` defaŭlte permesas ĉiun fonton sen kredencialoj, tial la respondo enhavas `*` kaj neniun kredencialan kampon; kredencialoj estas eksplicite aktivigitaj per `with_credential(true)`, post kio la ĝenerala politiko reprenas la petfonton anstataŭ `*`. Politiko dependanta de la petfonto ĉiam sendas `Vary: Origin`, eĉ se la peto ne enhavas fonton. Ripetaj `Origin`-valoroj estas rifuzataj: ili nek partoprenas en antaŭaj kontroloj nek estas reprenataj. `CorsOrigin` subtenas ĉiun fonton, reprenadon de la fonto kaj fiksan liston. Defaŭlte nur `content-type` estas permesita inter petkapoj; aliaj kapoj devas esti eksplicite aldonitaj per `allow_header`.
- `BodyLimit` rifuzas per `413`, se la deklarita longo aŭ la jam ricevita petokorpo superas la limon.
- `TraceLog` per `log` registras la metodon, vojon, staton, kontraŭan finon kaj daŭron ĉe la celo `hio_srv_mw::trace`. Se la celo ne havas `Info` aktivigitan, nenio estas mezurata.

## Uzo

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
      // Fontoj kun kredencialoj kaj kontrolkodaj kapoj devas esti eksplicite permesataj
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

Ĉi tiuj mezfacoj ankaŭ povas esti rekte aldonitaj al la rutilo de `hio_srv`.

`Ip` konektiĝas al la RPC-kerno per eltirilo:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Interfacoj

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; efektivigas `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: tipecigitaj funkcioj por skribado kaj legado; la ecoŝlosilo estas interna konstanto kaj povas enhavi nur `IpAddr`.
- `Ip`: `get` kaj publikaj kampoj pri la adreso; efektivigas `hio_api_core::Extract`, kaj aplikaj funkcioj ricevas ĝin per `Ext<Ip>`.
- `Cors` kaj `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
