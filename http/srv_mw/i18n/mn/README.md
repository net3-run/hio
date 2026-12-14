[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Англи](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Хялбарчилсан хятад](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv)-ийн нийтлэг HTTP интервар: итгэлтэй клиентийн IP, CORS, хүсэлтийн биеийн хэмжээний хязгаарлалт, хүсэлтийн хугацааны лог.

Интервар зөвхөн хүсэлтийн толгой, холбогдсон тал болон хүсэлтийн шинж чанарыг уншдаг бөгөөд RPC-ийн багц хуваалт, төхөөрөмжийн Cookie, баталгаажуулалтын кодыг таньдаггүй. Иймээс энгийн серверийн аппликэйшн болон RPC-ийн цөм нь ижил давхаргыг хамтран ашиглаж болно.

## Шинж чанар

- `RealIp` нь `CF-Connecting-IP`, `X-Real-IP`, `X-Forwarded-For`-ийн сүүлийн утгаас дараалан клиентийн хаягийг задарна. `ip:port` болон `[ipv6]:port` хэлбэрийг дэмжинэ. Итгэлтэй байдлыг ил тодорхой идэвхжүүлсэн тохиолдолд л проксины толгойг уншна; ганц утгатай толгой яг нэг удаа орж, бүхэл утгаар задарсан байх ёстой, давтагдсан эсвэл таслал агуулсан бол татан бууна. Дээрх дарааллаар эхний олдсон толгойг л задарна; тохирох толгой байхгүй эсвэл задрах боломжгүй бол холбогдсон талын хаяг руу буцна. Толгойг тусад нь задрах шаардлагатай бол `RealIp::parse_head`-ийг дуудна.
- `set_real_ip` нь задарсан `IpAddr`-ыг хүсэлтийн шинж чанарт бичнэ, `real_ip_of` / `real_ip_of_attr` нь түүнийг уншиж, боломжгүй бол холбогдсон талын хаяг руу буцна. `Ip` нь хаягийг хүсэлтийн утга болгон ороолно.
- `Cors` нь `Access-Control-Request-Method` агуулсан урьдчилсан `OPTIONS` хүсэлтэд `204` хариу өгч, зөвшөөрөгдсөн арга болон хүсэлтийн толгойнуудыг зарладог, энгийн `OPTIONS` хүсэлт хэвийн замаар маршрутад шилжинэ; `Cors::new` нь анхнаас дурын эх үүсвэрийг зөвшөөрч баталгаажуулалт агуулдаггүй тул хариу `*` агуулж баталгаажуулалтын талбаргүй байна, баталгаажуулалтыг `with_credential(true)`-ээр ил тодорхой идэвхжүүлнэ, ингэснээр дурын эх үүсвэрийн бодлого нь `*`-ийн оронд хүсэлтийн эх үүсвэрийг буцааж харуулна. Хүсэлтийн эх үүсвэрт тулгуурласан бодлого нь хүсэлт эх үүсвэр агуулаагүй байсан ч `Vary: Origin`-ийг заавал илгэнэ. Давхар `Origin`-ийг татан бууна: урьдчилсан шалгалтад оролцохгүй, буцааж ч харуулахгүй. `CorsOrigin` нь дурын эх үүсвэр, эх үүсвэрийг буцааж харуулах, тогтсон жагсаалтыг дэмжинэ. Анхны хүсэлтийн толгойн хувьд зөвхөн `content-type`-ийг зөвшөөрдөг бөгөөд бусад толгойг `allow_header`-ээр ил тодорхой нэмнэ.
- `BodyLimit` нь зарласан урт эсвэл хүлээн авсан хүсэлтийн бие хязгаарыг давсан тохиолдолд `413` кодоор татан бууна.
- `TraceLog` нь `log`-ийн тусламжтайгаар `hio_srv_mw::trace` байрлалд арга, зам, статус, холбогдсон тал болон хугацааг тэмдэглэнэ. Байрлалд `Info`-г идэвхжүүлээгүй бол ямар ч хэмжилт хийхгүй.

## Ашиглах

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
      // Баталгаажуулалттай эх үүсвэр болон баталгаажуулалтын кодын толгойг ил тодорхой зөвшөөрөх шаардлагатай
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

Эдгээр давхаргыг `hio_srv`-ийн маршрутизаторт шууд холбож болно.

`Ip` нь экстракторын тусламжтайгаар RPC-ийн цөмд холбогдоно:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Интерфейс

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, мөн `Layer`-ийг хэрэгжүүлнэ.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: төрөлжүүлсэн бичих болон унших функцүүд; шинж чанарын түлхүүр нь дотоод тогтмол бөгөөд зөвхөн `IpAddr` хадгалах боломжтой.
- `Ip`: `get` болон хаягийн нээлттэй талбарууд; `hio_api_core::Extract`-ийг хэрэгжүүлж, бизнесийн функцүүд `Ext<Ip>`-ээр хүлээн авна.
- `Cors` болон `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
