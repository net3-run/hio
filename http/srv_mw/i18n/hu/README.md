[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angol](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Egyszerűsített kínai](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

A [hio_srv](https://atomgit.com/net3/hio/tree/main/srv) általános HTTP-közvetítőprogramja: megbízható ügyfél-IP-címek, CORS, kérésbelyegtartalom-nagyság-korlátozás és a kérések időtartamának naplózása.

A közvetítőprogram csak a kérésfejléceket, a csatlakozás másik végét és a kérésattribútumokat olvassa; nem ismeri fel az RPC-csomagolást, az eszközökhöz tartozó sütiket és az ellenőrző kódokat, ezért a hagyományos szerveralkalmazások és az RPC-mag ugyanazt a réteget használhatják.

## Jellemzők

- A `RealIp` sorrendben a `CF-Connecting-IP`, az `X-Real-IP` és az `X-Forwarded-For` utolsó eleméből elemzi az ügyfél címét; támogatja az `ip:port` és az `[ipv6]:port` formátumot. A proxyfejléceket csak kifejezett engedélyezés esetén olvassa; egy értéket tartalmazó fejlécnek pontosan egyszer kell megjelennie, és teljes egészében le kell tudnia elemződni, különben elutasítás következik. A fenti sorrendben elsőként megtalált fejléc kizárólagosan kerül elemzésre; ha nincs megfelelő fejléc, vagy nem elemezhető, akkor a csatlakozás másik vége kerül felhasználásra. Ha a fejlécet külön kell elemzni, hívja a `RealIp::parse_head` függvényt.
- A `set_real_ip` a már elemzett `IpAddr` értéket a kérésattribútumokba írja; a `real_ip_of` / `real_ip_of_attr` leolvassa, és szükség esetén a csatlakozás másik végére tér vissza. Az `Ip` a címet kérésértékké csomagolja.
- A `Cors` `204`-es kóddal válaszol az `Access-Control-Request-Method` fejlécet tartalmazó előzetes `OPTIONS`-kérésre, és közzéteszi az engedélyezett módszereket és fejléceket; a hagyományos `OPTIONS`-kérések továbbra is az útvonalba kerülnek. A `Cors::new` alapértelmezés szerint minden forrást engedélyez hitelesítés nélkül, ezért a válasz `*` értéket tartalmaz és nincs hitelesítési mező. A hitelesítést a `with_credential(true)` hívással kell kifejezetten engedélyezni; ezután a wildcardszabály a kérés forrását tükrözi vissza, nem pedig a `*` értéket. A forrástól függő szabályok akkor is mindig elküldik a `Vary: Origin` fejlécet, ha a kérés nem tartalmaz forrást. Az ismétlődő `Origin` értékeket elutasítja: sem az előzetes ellenőrzésben nem vesznek részt, sem vissza nem tükröződnek. A `CorsOrigin` támogatja a minden forrás engedélyezését, a forrás visszaadását és a rögzített listát. Alapértelmezésben csak a `content-type` fejléc engedélyezett; a többi fejlécet az `allow_header` segítségével kell kifejezetten hozzáadni.
- A `BodyLimit` `413`-as kóddal elutasítja a kérést, ha a megadott hosszúság vagy a már fogadott kérésbelyegtartalom meghaladja a korlátot.
- A `TraceLog` a `log` segítségével a `hio_srv_mw::trace` célon naplózza a módszert, az útvonalat, az állapotot, a másik végét és az időtartamot. Ha a cél nem engedélyezi az `Info` szintet, semmit sem mér.

## Használat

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
      // A hitelesítéssel járó forrásokat és az ellenőrző kód fejléceit kifejezetten engedélyezni kell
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

Ezeket a rétegeket közvetlenül a `hio_srv` útvonalazójához is csatolhatják.

Az `Ip` kinyerőn keresztül kapcsolódik az RPC-maghoz:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Felület

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; megvalósítja a `Layer` interfészt.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: típusos írási és olvasási függvények; az attribútumkulcs belső konstans, és csak `IpAddr` értéket tárolhat.
- `Ip`: `get`, valamint a nyilvános címező mezők; megvalósítja a `hio_api_core::Extract` interfészt, az üzleti függvények pedig `Ext<Ip>` formájában fogadják.
- `Cors` és `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
