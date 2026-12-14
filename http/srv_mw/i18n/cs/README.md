[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angličtina](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Zjednodušená čínština](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Univerzální HTTP middleware pro [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): důvěryhodné IP klientů, CORS, omezení velikosti těla požadavku a protokolování doby zpracování.

Middleware čte pouze hlavičky požadavku, vzdálený konec spojení a atributy požadavku; nerozumí fragmentaci RPC, cookies zařízení ani ověřovacím kódům, takže běžné serverové aplikace i jádro RPC mohou sdílet stejnou sadu vrstev.

## Funkce

- `RealIp` postupně řeší adresu klienta z `CF-Connecting-IP`, `X-Real-IP` a posledního prvku `X-Forwarded-For`; podporuje formáty `ip:port` i `[ipv6]:port`. Hlavičky proxy se čtou pouze při explicitním povolení důvěry; jednoprvková hlavička se musí objevit přesně jednou a analyzovat se jako celá hodnota, duplicitní výskyt nebopresence čárky se zamítá. První existující hlavička v uvedeném pořadí má výhradní právo k analýze; pokud žádná kandidátní hlavička neexistuje nebo ji nelze analyzovat, přepne se na vzdálený konec spojení. Pro samostatnou analýzu hlavičky volejte `RealIp::parse_head`.
- `set_real_ip` zapisuje již analyzovanou hodnotu `IpAddr` do atributů požadavku; `real_ip_of` / `real_ip_of_attr` ji čtou s přepnutím na vzdálený konec. `Ip` obaluje adresu do hodnoty požadavku.
- `Cors` odpovídá kódem `204` na předchozí `OPTIONS` s `Access-Control-Request-Method` a oznamuje povolené metody a hlavičky požadavku; běžné `OPTIONS` se zpracovávají podle směrování jako obvykle. `Cors::new` výchozově povoluje libovolný zdroj bez ověření, takže odpověď obsahuje `*` a žádné pole pro ověření. Ověření se explicitně zapíná přes `with_credential(true)`; poté zobrazí wildcard strategie zdroj požadavku místo `*`. Strategie závislé na zdroji požadavku vždy odesílají `Vary: Origin`, i když požadavek žádný zdroj neobsahuje. Duplicitní `Origin` se zamítá: nepodílí se na předchozím ověření ani se nezobrazuje. `CorsOrigin` podporuje libovolný zdroj, zobrazení zdroje i pevný seznam. Výchozově jsou povoleny pouze hlavičky `content-type`; ostatní se explicitně přidávají přes `allow_header`.
- `BodyLimit` zamítne kódem `413`, pokud deklarovaná délka nebo již přijaté tělo požadavku překročí limit.
- `TraceLog` přes `log` zapisuje na cíl `hio_srv_mw::trace` metodu, cestu, stav, vzdálený konec a dobu zpracování. Pokud cíl nemá zapnutou úroveň `Info`, neměří se nic.

## Použití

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
      // Zdroje s ověřením a hlavičky ověřovacích kódů je třeba explicitně povolit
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

Tato vrstva lze také připojit přímo ke směrovači `hio_srv`.

`Ip` se do jádra RPC připojuje prostřednictvím extraktoru:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Rozhraní

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; implementuje `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: typované funkce pro zápis a čtení; klíč atributu je interní konstanta a lze do něj uložit pouze `IpAddr`.
- `Ip`: `get` a veřejná pole adresy; implementuje `hio_api_core::Extract`, aplikační funkce jej přijímají jako `Ext<Ip>`.
- `Cors` a `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
