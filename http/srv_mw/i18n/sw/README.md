[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Kiingereza](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Kichina cha Kisasa](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Middleware ya jumla ya HTTP ya [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): IP za wateja zinazothibitika, CORS, mipaka ya ukubwa wa mwili wa ombi na kumbukumbu za muda wa ombi.

Middleware husoma vichwa vya ombi, mbele ya muunganisho na sifa za ombi pekee; haielewi utenganishaji wa RPC, Cookie za kifaa wala misimbo ya uthibitisho, hivyo programu za kawaida za seva na kiini cha RPC zinaweza kushiriki seti moja ya safu.

## Sifa

- `RealIp` huchanganua anwani ya mteja kwa mpangilio kutoka `CF-Connecting-IP`, `X-Real-IP` na sehemu ya mwisho ya `X-Forwarded-For`; inaruhusu `ip:port` na `[ipv6]:port`. Vichwa vya proksi hujifunuliwa tu uaminifu umewashwa wazi; kichwa cha thamani moja lazima jitoke mara moja hasa na kichanganuliwe kama thamani nzima, ukurupuka au kuwa na alama ya mwingiliano hukataliwa. Kichwa cha kwanza kilichopo katika mpangilio huo ndicho pekee kinachopata haki ya kuchanganuliwa; ikiwa hakuna kichwa kinachodhibikika au hakiwezi kuchanganuliwa, inarudi kwenye mbele ya muunganisho. Ikiwa unahitaji kuchanganua kichwa kando, ita `RealIp::parse_head`.
- `set_real_ip` huandika `IpAddr` iliyochanganuliwa katika sifa za ombi; `real_ip_of` / `real_ip_of_attr` husoma na kurudi kwenye mbele ya muunganisho ikiwa haijapatikana. `Ip` hufunga anwani kuwa thamani ya ombi.
- `Cors` hujibu `OPTIONS` ya awali yenye `Access-Control-Request-Method` kwa `204` na kutangaza mbinu pamoja na vichwa vya ombi vinavyoruhusiwa; `OPTIONS` za kawaida huanza kufika kwenye njia kwa kawaida. `Cors::new` huruhusu chanzo chochote bila taarifa za ukaribu kwa chaguo-msingi, hivyo jibu huwa na `*` na haina uga wa taarifa za ukaribu; taarifa za ukaribu huwashwa wazi kwa `with_credential(true)`, na baada ya hapo sera ya alama ya jumla hurejesha chanzo cha ombi badala ya `*`. Sera zinazotegemea chanzo cha ombi zinapeleka `Vary: Origin` daima hata ikiwa ombi halina chanzo. `Origin` zinazorudiwa hukataliwa: hazishiriki katika uchunguzi wa awali wala hazirejeshwi. `CorsOrigin` inaruhusu chanzo chochote, kurejesha chanzo na orodha thabiti. Kwa chaguo-msingi, vichwa vya ombi vinavyoruhusiwa ni `content-type` pekee; vichwa vingine huzidishwa wazi kwa `allow_header`.
- `BodyLimit` hukataa kwa `413` ikiwa urefu uliotangazwa au mwili wa ombi uliokusanywa unazidi kikomo.
- `TraceLog` hurekodi mbinu, njia, hali, mbele ya muunganisho na muda kupitia `log` kwenye lengo la `hio_srv_mw::trace`. Ikiwa lengo halijawashwa kwa `Info`, hakuna kinachopimwa.

## Matumizi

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
      // vichwa vya taarifa za ukaribu na misimbo ya uthibitisho vinahitaji kuruhusiwa wazi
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

Safu hizi pia zinaweza kuunganishwa moja kwa moja kwenye router ya `hio_srv`.

`Ip` huingia kwenye kiini cha RPC kupitia kivunja:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Interface

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, na inatekeleza `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: vitendaji vya kuandika na kusoma vinavyoainishwa kwa aina; ufunguo wa sifa ni kizima cha ndani na unahifadhi `IpAddr` pekee.
- `Ip`: `get`, pamoja na vifaa vya anwani vilivyoangaziwa; inatekeleza `hio_api_core::Extract`, na vitendaji vya biashara havikubali `Ext<Ip>`.
- `Cors` na `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
