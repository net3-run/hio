[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelsk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Forenklet kinesisk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Den generelle HTTP-mellomvaren til [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): pålitelig klient-IP, CORS, begrensning av forespørselsinnholdets størrelse og logging av forespørselsvarighet.

Mellomvaren leser bare forespørselshoder, forbindelsens motpart og forespørselsegenskaper. Den kjenner ikke til RPC-rammedeling, enhetscookies eller verifikasjonskoder, slik at vanlige serverapplikasjoner og RPC-kjernen kan dele samme lag.

## Funksjoner

- `RealIp` analyserer klientadressen i tur og orden fra `CF-Connecting-IP`, `X-Real-IP` og den siste verdien i `X-Forwarded-For`. Den støtter `ip:port` og `[ipv6]:port`. Proksyhoder leses bare når tillit er aktivert eksplisitt. Et enkeltverdi-hode må forekomme nøyaktig én gang og kunne analyseres som en hel verdi; gjentakelser eller kommaer medfører avvisning. Det første hodefeltet som finnes i den angitte rekkefølgen står alene for analysen. Hvis ingen aktuelle hoder finnes, eller de ikke kan analyseres, faller den tilbake på forbindelsens motpart. Når hoder må analyseres separat, kalles `RealIp::parse_head`.
- `set_real_ip` skriver den analyserte `IpAddr`-en til forespørselsegenskapene, mens `real_ip_of` / `real_ip_of_attr` leser den og faller tilbake på motparten hvis den ikke finnes. `Ip` pakker adressen inn som en forespørselsverdi.
- `Cors` besvarer forhåndsvaliderende `OPTIONS`-forespørsler som inneholder `Access-Control-Request-Method` med `204` og opplyser tillatte metoder og forespørselshoder. Vanlige `OPTIONS`-forespørsler sendes som vanlig videre til rutingen. `Cors::new` tillater som standard alle opphav og ingen legitimasjon, slik at svaret inneholder `*` og ingen legitimasjonsfelt. Legitimasjon aktiveres eksplisitt med `with_credential(true)`. Deretter gjengis forespørselens opphav i stedet for `*` i jokertegnet strategien. Strategier som er avhengige av forespørselens opphav sender alltid `Vary: Origin`, selv om forespørselen ikke har noe opphav. Gjentatte `Origin`-verdier avvises: De inngår verken i forhåndsvalideringen eller gjengis. `CorsOrigin` støtter alle opphav, gjengivelse av opphavet og en fast liste. Som standard tillates bare `content-type` blant forespørselshoder; andre hoder må legges til eksplisitt med `allow_header`.
- `BodyLimit` avviser forespørselen med `413` hvis den deklarerte lengden eller det mottatte forespørselsinnholdet overskrider grensen.
- `TraceLog` logger metode, sti, status, motpart og varighet via `log` på målet `hio_srv_mw::trace`. Hvis målet ikke har `Info` aktivert, måles ingenting.

## Bruk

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
      // Opphav med legitimasjon og hoder med verifikasjonskoder må tillates eksplisitt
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

Disse lagene kan også kobles direkte til ruteren i `hio_srv`.

`Ip` kobles til RPC-kjernen via en ekstraktor:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Grensesnitt

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, implementerer `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: typiserte funksjoner for skriving og lesing; egenskapsnøkkelen er en intern konstant og kan bare lagre `IpAddr`.
- `Ip`: `get` og de offentlige adressefeltene; implementerer `hio_api_core::Extract`, og forretningsfunksjoner mottar den som `Ext<Ip>`.
- `Cors` og `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
