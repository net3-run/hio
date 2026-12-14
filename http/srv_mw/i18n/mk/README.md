[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Англиски](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Поедноставен кинески](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Универзален HTTP-мидлвер за [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): доверени IP-адреси на клиенти, CORS, ограничување на големината на телото и евидентирање на времето на барање.

Мидлверот ги чита само заглавјата на барањето, крајната точка на врската и атрибутите на барањето; не се свесен за RPC-фраменирање, колачиња на уред и кодови за потврда, па обичните серверски апликации и RPC-јадрото можат да ги користат истите слоеви.

## Карактеристики

- `RealIp` последователно го анализира клиентскиот адресен запис од `CF-Connecting-IP`, `X-Real-IP` и последниот елемент од `X-Forwarded-For`, поддржувајќи ги форматите `ip:port` и `[ipv6]:port`. Заглавјата на проксиот се читаат само кога доверливоста е изрочно овозможена; заглавје со една вредност мора да се појави точно еднаш и да се анализира како цела вредност, а повторувањето или запирките доведуваат до одбивање. Првото постојно заглавје според наведениот редослед е единствено што се анализира; ако нема кандидат или не може да се анализира, се користи крајната точка на врската. За посебно анализирање на заглавје, повикајте `RealIp::parse_head`.
- `set_real_ip` ја запишува веќе анализираната `IpAddr` во атрибутите на барањето, `real_ip_of` / `real_ip_of_attr` ја читаат и, во случај на неуспех, се враќаат на крајната точка на врската. `Ip` го обвиткува адресниот запис во вредност на барањето.
- `Cors` одговара со `204` на претходните `OPTIONS`-барања што содржат `Access-Control-Request-Method` и ги објавува дозволените методи и заглавја; обичните `OPTIONS`-барања нормално продолжуваат кон рутирањето. `Cors::new` по подразбирање ги дозволува сите извори и не испраќа доверливи информации, па одговорот содржи `*` и нема полиња за доверливи информации; доверливите информации се овозможуваат изрочно со `with_credential(true)`, по што стратегијата со дивер знак го враќа изворот од барањето наместо `*`. Стратегиите што зависат од изворот на барањето секогаш испраќаат `Vary: Origin`, дури и кога барањето нема извор. Повторувачките вредности на `Origin` се одбиваат: ниту учествуваат во претходната проверка, ниту се враќаат во одговорот. `CorsOrigin` поддржува произволен извор, враќање на изворот и фиксна листа. По подразбирање се дозволува само `content-type`; другите заглавја се додаваат изрочно преку `allow_header`.
- `BodyLimit` одбива со `413` кога наведената должина или веќе применото тело го надминува ограничувањето.
- `TraceLog` преку `log` на целта `hio_srv_mw::trace` ги евидентира методот, патеката, статусот, крајната точка и времетраењето. Ако целта нема овозможено `Info`, не се мери ништо.

## Употреба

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
      // Изворите со доверливи информации и заглавјата со кодови за потврда мора изрочно да се дозволат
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

Овие слоеви можат директно да се прикачат и на рутирачот на `hio_srv`.

`Ip` се поврзува со RPC-јадрото преку екстрактор:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Интерфејси

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; го имплементира `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: функции за типизирано запишување и читање; клучот на атрибутот е внатрешна константа и може да содржи само `IpAddr`.
- `Ip`: `get` и јавното поле за адресата; го имплементира `hio_api_core::Extract`, а деловните функции го примаат како `Ext<Ip>`.
- `Cors` и `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
