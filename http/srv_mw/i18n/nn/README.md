[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Engelsk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![forenkla kinesisk](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Den generelle HTTP-mellomvaren til [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): påliteleg klient-IP, CORS, avgrensing av førespørselsstorleik og logg over førespørselsvarigheit.

Mellomvaren les berre førespørselshovud, den tilknytte parten og førespørselsegenskapar. Han kjenner ikkje att RPC-rammedeling, einingscookiear eller valideringskodar, og vanlege tenesteapplikasjonar og RPC-kjernen kan difor dele det same lagoppsettet.

## Funksjonar

- `RealIp` analyserer klientadressa i rekkjefølgje frå `CF-Connecting-IP`, `X-Real-IP` og den siste delen av `X-Forwarded-For`. Han støttar `ip:port` og `[ipv6]:port`. Proksyhovud blir berre lese når tillit er aktivert uttrykkeleg. Eit enkeltverdi-hovud må førekomme nøyaktig éin gong og analyserast som heil verdi; gjentak eller komma fører til avvising. Det første hovudet som finst i den oppførte rekkjefølgja, står åleine for analysen. Dersom ingen aktuell hovud eksisterer, eller analysen mislykkast, går ein tilbake til den tilknytte parten. Når hovudet må analyserast separat, kallast `RealIp::parse_head`.
- `set_real_ip` skriv den analyserte `IpAddr`-adressa inn i førespørselsegenskapane, medan `real_ip_of` / `real_ip_of_attr` les henne og går tilbake til den tilknytte parten. `Ip` pakkar adressa inn som ein førespørselsverdi.
- `Cors` svarar med `204` på førehandsprøvande `OPTIONS`-førespørslar som inneheld `Access-Control-Request-Method`, og opplyser kva metodar og førespørselshovud som er tillatne. Vanlege `OPTIONS`-førespørslar går som normalt vidare til rutinga. `Cors::new` tillèt som standard alle opphav utan legitimasjon, og svaret bærer difor `*` utan legitimasjonsfelt. Legitimasjon blir aktivert uttrykkeleg med `with_credential(true)`, og deretter viser den globale strategien opphavet frå førespørselen i staden for `*`. Strategiar som er avhengige av førespørselsopphavet sender alltid `Vary: Origin`, sjølv om førespørselen ikkje har noko opphav. Gjentekne `Origin`-verdiar blir avviste: Dei deltek ikkje i førehandsprøvinga og blir heller ikkje viste tilbake. `CorsOrigin` støttar alle opphav, opphav som blir viste tilbake, og ei fast liste. Som standard er berre `content-type` tillatt som førespørselshovud; andre hovud må leggjast til uttrykkeleg med `allow_header`.
- `BodyLimit` avslår førespørselen med `413` dersom den deklarerte lengda eller det mottatte førespørselsinnhaldet overstig avgrensinga.
- `TraceLog` nyttar `log` til å logge metode, sti, status, motpart og tidsbruk på målet `hio_srv_mw::trace`. Når målet ikkje har `Info` slått på, blir det ikkje målt noko.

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
      // Kjelde med legitimasjon og CAPTCHA-hovud må tillatast uttrykksvis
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

Desse laga kan òg hengjast direkte på ruteren til `hio_srv`.

`Ip` er kopla til RPC-kjernen via ein ekstraktør:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Grensesnitt

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, og implementerer `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: typiserte skrive- og lesefunksjonar; attributtnøkkelen er ein intern konstant og kan berre lagre `IpAddr`.
- `Ip`: `get`, i tillegg til dei opne adressefelt; implementerer `hio_api_core::Extract`, og forretningsfunksjonar tek imot `Ext<Ip>`.
- `Cors` og `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
