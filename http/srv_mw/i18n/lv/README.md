[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angļu valoda](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Vienkāršotā ķīniešu valoda](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) universālais HTTP starpārsteklis: uzticamu klientu IP, CORS, pieprasījuma ķermeņa lieluma ierobežojums un pieprasījumu izpildes laika žurnāls.

Starpārsteklis nolas tikai pieprasījuma virsrakstus, savienošanās galapunktu un pieprasījuma atribūtus; tas neizprot RPC kadru sadalījumu, ierīču sīkfailus un verifikācijas kodus, tāpēc parastās servera lietojumprogrammas un RPC kodols var izmantot vienu un to pašu slāni.

## Iespējas

- `RealIp` secīgi analizē klienta adresi no `CF-Connecting-IP`, `X-Real-IP` un pēdējā `X-Forwarded-For` ieraksta; atbalsta formātus `ip:port` un `[ipv6]:port`. Prokstu virsraksti tiek nolasīti tikai tad, ja uzticamība ir skaidri aktivizēta; vienas vērtības virsrakstam jāparādās tieši vienreiz un tas jāizanalizē kā vesela vērtība — atkārtošanās vai komas klātbūtne izraisa atteikumu. Pēc iepriekš minētās secības tiek analizēts tikai pirmais esošais virsraksts; ja nav neviena kandidāta vai to nav iespējams izanalizēt, tiek izmantots savienošanās galapunkts. Ja nepieciešams atsevišķi analizēt virsrakstu, izsauciet `RealIp::parse_head`.
- `set_real_ip` ieraksta jau analizēto `IpAddr` pieprasījuma atribūtā, bet `real_ip_of` / `real_ip_of_attr` to lasa un atgriež galapunktu, ja tas nav pieejams. `Ip` ietina adresi pieprasījuma vērtībā.
- `Cors` ar `204` atbildi apstrādā priekšpārbaudes `OPTIONS` pieprasījumus, kuros ir `Access-Control-Request-Method`, un paziņo atļautās metodes un pieprasījuma virsrakstus; parastie `OPTIONS` pieprasījumi tiek tālāk nodoti maršrutam; `Cors::new` pēc noklusējuma ļauj jebkuru avotu un neizmanto autentifikācijas datus, tāpēc atbildē tiek norādīts `*` un nav autentifikācijas datu lauku; autentifikācijas datus skaidri aktivizē ar `with_credential(true)`, un pēc tam vispārējā politika atgriež pieprasījuma avotu, nevis `*`. Politika, kas balstīta uz pieprasījuma avotu, vienmēr nosūta `Vary: Origin`, pat ja pieprasījumā avots nav norādīts. Atkārtoti `Origin` tiek noraidīti: tie neiesaistās priekšpārbaudē un netiek atgriezti. `CorsOrigin` atbalsta jebkuru avotu, avota atgriešanu un fiksētu sarakstu. Pēc noklusējuma pieprasījuma virsrakstos ir atļauts tikai `content-type`; citus virsrakstus skaidri pievieno ar `allow_header`.
- `BodyLimit` ar `413` atteikumu bloķē pieprasījumu, ja deklarētais garums vai jau saņemtais pieprasījuma ķermenis pārsniedz ierobežojumu.
- `TraceLog` ar `log` reģistrē mērķa `hio_srv_mw::trace` vietā metodi, ceļu, statusu, galapunktu un izpildes laiku. Ja mērķī nav aktivizēts `Info`, nekas netiek mērīts.

## Izmantošana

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
      // Avoti ar autentifikācijas datiem un verifikācijas kodu virsraksti jāatļauj skaidri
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

Šos slāņus var arī tieši pievienot `hio_srv` maršrutētājam.

`Ip` tiek integrēts RPC kodolā, izmantojot ekstraktoru:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Saskarnes

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; īsteno `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: tipizētas ierakstīšanas un lasīšanas funkcijas; atribūta atslēga ir iekšējs konstants, un tajā var glabāt tikai `IpAddr`.
- `Ip`: `get` un publiskais adreses lauks; īsteno `hio_api_core::Extract`, un biznesa funkcijas to saņem kā `Ext<Ip>`.
- `Cors` un `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
