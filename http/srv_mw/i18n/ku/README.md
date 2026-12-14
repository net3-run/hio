[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Îngilîzî](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Çînîya sade](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Middlewarea giştî ya HTTP ya [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): IP-ya xerîdar a pêbawer, CORS, sînordarkirina mezinahiya laşê daxwazê û tomarkirina dema dawî ya daxwazê.

Middleware tenê sernavên daxwazê, aliyê din ê girêdanê û taybetmendiyên daxwazê dixwîne; ew çarçovekirina RPC, Cookie-ya amûrê û kodên piştrastkirinê nas nake, ji ber vê yekê sepanên asayî yên aliyê serverê û navoka RPC dikarin heman qatê bi hev re bişopînin.

## Taybetmendî

- `RealIp` bi rêzê ji hêmanê dawî yê `CF-Connecting-IP`, `X-Real-IP`, `X-Forwarded-For` navnîşana xerîdar analîz dike, piştgirî dide `ip:port` û `[ipv6]:port`. Tenê dema pêbawerî bi awayekî eşkere were çalakkirin sernavên proksî tên xwendin; sernavek bi nirxekî yekane divê tam carekê derkeve û bi tevahî were analîzkirin, heke dubare be an komadayî be tê redkirin. Li gorî rêza jorîn tenê sernava yekem a heye tê analîzkirin; heke tu sernava namzed tune be an jî neyê analîzkirin, vegere aliyê din ê girêdanê. Dema pêdivî bi analîzkirina sernavekê bi awayekî cuda hebe, `RealIp::parse_head` bi kar bînin.
- `set_real_ip` `IpAddr`-a analîzkirî dinivîse nav taybetmendiyên daxwazê; `real_ip_of` / `real_ip_of_attr` wê dixwînin û heke tune be vegere aliyê din. `Ip` navnîşanê dike nirxekî daxwazê.
- `Cors` ji bo daxwazên pêşkontrolê yên `OPTIONS` ku `Access-Control-Request-Method` dihewînin bi `204` bersiv dide û rêbaz û sernavên destûrdayî eşkere dike; daxwazên asayî yên `OPTIONS` wekî normal diçin rêçê. `Cors::new` bi xwerûyî destûrê dide her çavkaniyê û bê kredîyalan e, ji ber vê yekê bersiv `*` dihewîne û qada krediyalanan tune ye; kredîyalan bi `with_credential(true)` bi awayekî eşkere tên çalakkirin, piştî wê siyaseta herî berfireh çavkaniya daxwazê nîşan dide, ne `*`. Siyaseta ku bi çavkaniya daxwazê ve girêdayî ye, heta dema daxwaz bê çavkanî be jî her tim `Vary: Origin` dişîne. `Origin`-a dubare tê redkirin: ne beşdarî pêşkontrolê dibe û ne jî tê nîşandan. `CorsOrigin` piştgirî dide çavkaniya herî berfireh, nîşandana çavkaniyê û lîsteya sabît. Bi xwerûyî tenê `content-type` di nav sernavên daxwazê de destûrdayî ye; sernavên din bi `allow_header` bi awayekî eşkere tên zêdekirin.
- `BodyLimit` dema dirêjahiya ragihandî an laşê daxwazê yê hatî wergirtin ji sînorê derbas bibe, bi `413` red dike.
- `TraceLog` bi rêya `log` li ser armanca `hio_srv_mw::trace` rêbaz, rê, statû, aliyê din û dema dawî tomar dike. Heke armanca `Info` nehatibe çalakkirin, tiştek nayê pîvandin.

## Bikaranîn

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
      // Çavkaniyên bi krediyalan û sernavên kodê piştrastkirinê divê bi awayekî eşkere bên derbaskirin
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

Ev qat dikarin rasterast li ser routerê `hio_srv` jî bên danîn.

`Ip` bi rêya derxînerê tê girêdan nav navoka RPC:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Navgîn

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` pêk tîne.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: fonksiyonên nivîsandina xwedî-tîp û xwendinê; mifteya taybetmendiyê konstanteke hundirîn e û tenê `IpAddr` dikare tê de were hilanîn.
- `Ip`: `get` û qadên navnîşanê yên eşkere; `hio_api_core::Extract` pêk tîne, fonksiyonên karûbarê bi `Ext<Ip>` wê werdigirin.
- `Cors` û `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
