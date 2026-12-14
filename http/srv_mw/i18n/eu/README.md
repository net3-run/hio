[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Ingelesa](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Txineraz sinplifikatua](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) tresna orokorraren HTTP bitartekari orokorra: bezero fidagarrien IP, CORS, eskaera-gorputzaren tamaina-muga eta eskaeren iraupenaren egunkaria.

Bitartekariak eskaera-buruak, konexioaren muturra eta eskaeraren atributuak baino ez ditu irakurtzen; ez ditu ezagutzen RPCren markaketa, gailuen cookieak edo egiaztapen-kodeak. Horregatik, zerbitzari-aplikazio arruntek eta RPCren nukleoak geruza bera parteka dezakete.

## Ezaugarriak

- `RealIp`-k bezeroaren helbidea, hurrenez hurren, `CF-Connecting-IP`, `X-Real-IP` eta `X-Forwarded-For` buruetako azken elementutik analizatzen du; `ip:port` eta `[ipv6]:port` formatuak onartzen ditu. Proxien buruak fidagarritzat adierazita daudenetan baino ez ditu irakurtzen; balio bakarreko buruak behin bakarrik agertu behar du eta osorik analizatu, eta bikoiztuta agertuz gero edo konak baditu, baztertzen da. Aurreko ordenan existitzen den lehen buruak bakarrik erabiltzen da; hautagarri bat ere ez badago edo ezin bada analizatu, konexioaren muturrera itzultzen da. Buru bat bereizita analizatu behar denean, deitu `RealIp::parse_head` funtzioari.
- `set_real_ip`-k analizatutako `IpAddr` eskaeraren atributuan idazten du; `real_ip_of` / `real_ip_of_attr` funtzioek irakurtzen dute eta, behar izanez gero, konexioaren muturrera itzultzen dira. `Ip`-k helbidea eskaeraren balio gisa piztutzen du.
- `Cors`-k `204` erantzunarekin erantzuten dio `Access-Control-Request-Method` duen aurre-eskaera `OPTIONS` bati, eta baimendutako metodoak eta eskaera-buruak argitaratzen ditu; `OPTIONS` arruntek, berriz, ohiko moduan bideratzearengana sartzen dira. `Cors::new`-k, berez, edozein jatorri onartzen du kredentzialik gabe; beraz, erantzunak `*` dakar eta ez du kredentzialerik. Kredentzialak `with_credential(true)` bidez adieraziz aktibatzen dira; ondoren, jatorri orokorreko politikak eskaeraren jatorria islatuko du `*`-ren ordez. Eskaeraren jatorrian oinarritutako politikek beti bidaltzen dute `Vary: Origin`, eskaerak jatorririk ez badakar ere. `Origin` bikoiztuak baztertzen dira: ez dira aurre-eskaeretan sartzen, eta ez dira islatzen. `CorsOrigin`-k edozein jatorri, jatorria islatzea eta zerrenda finkoak onartzen ditu. Eskaera-buru onartuak, berez, `content-type` baino ez dira; gainerako buruak `allow_header` bidez adieraziz gehitzen dira.
- `BodyLimit`-k `413` erantzuna ematen du adierazitako luzera edo jasotako eskaera-gorputza mugatik gainditzen denean.
- `TraceLog`-k, `log` bidez, metodoa, bidea, egoera, muturra eta iraupena erregistratzen ditu `hio_srv_mw::trace` helburuan. Helburuak `Info` aktibatuta ez badu, ez du ezer neurtzen.

## Erabilera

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
      // Kredentzialak dituzten jatorriak eta egiaztapen-kodeko buruak argi eta garbi baimendu behar dira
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

Geruza hauek zuzenean `hio_srv`-ren bideratzaileari ere gehitu zaitezke.

`Ip` erauzle baten bidez RPC nukleora sartzeko:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Interfazeak

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` inplementatzen du.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: idazteko eta irakurtzeko funtzio motatuta; atributuaren giltza barneko konstantea da, eta `IpAddr` baino ezin da gordetzen.
- `Ip`: `get` eta helbidearen eremu publikoa; `hio_api_core::Extract` inplementatzen du, eta aplikazio-funtzioek `Ext<Ip>` jasotzen dute.
- `Cors` eta `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
