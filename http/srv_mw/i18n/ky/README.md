[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Жөнөкөй кытайча](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) үчүн жалпы максаттуу HTTP ортомчусу: ишенимдүү кардар IP дареги, CORS, сурам денесинин көлөмүн чектөө жана сурамдын аткарылуу убактысы боюнча логдоо.

Ортомчу сурам баштыктарын, байланышкан тарапты жана сурам касиеттерин гана окуп алат; RPC фреймдерин бөлүүнү, түзмөк кукилерин жана текшерүү коддорун тааныбайт. Ошондуктан кадимки сервердик колдонмолор менен RPC өзөгү бирдей катмарлар топтомун пайдалана алат.

## Өзгөчөлүктөр

- `RealIp` кардар дарегин кезеги менен `CF-Connecting-IP`, `X-Real-IP` жана `X-Forwarded-For` баштыктарынын акыркы маанисинен чечмелейт; `ip:port` жана `[ipv6]:port` форматтарын колдойт. Прокси баштыктары ишеним ачык жандатылган учурда гана окулат; бир маанилүү баштык так бир жолу гана кездешип, толук мааниси менен чечмелениши керек, кайталануусу же үтүр камтылышы четтетүүгө алып келет. Жогорудагы иретте биринчи табылган баштык чечмелөөнү толук ээлеп алат; талап кылынган баштыктардын эч бири жок болсо же аны чечмелөө мүмкүн болбосо, байланышкан тараптын дарегине кайрылат. Баштыкты өзүнчө чечмелөө керек болсо, `RealIp::parse_head` функциясын чакырыңыз.
- `set_real_ip` чечмеленген `IpAddr` маанисин сурам касиетине жазат, ал эми `real_ip_of` / `real_ip_of_attr` аны окуп алып, жетишпесе байланышкан тараптын дарегине кайрылат. `Ip` даректи сурам мааниси катары ороп берет.
- `Cors` `Access-Control-Request-Method` бар алдын ала `OPTIONS` сурамына `204` жообун кайтарып, уруксат берилген ыкмаларды жана сурам баштыктарын жарыялайт; кадимки `OPTIONS` сурамдары адаттагыдай эле маршрут аркылуу өтөт. `Cors::new` демейки боюнча каалаган булакка уруксат берет жана ишеним маалыматын жөнөтпөйт, ошондуктан жоопто `*` белгиси болот жана ишеним талаалары жок. Ишеним маалыматы `with_credential(true)` аркылуу ачык жандатылат; андан кийин жалпылаштырылган стратегия `*` ордуна сурам келген булакты кайталап көрсөтөт. Сурамдын булагына таянган стратегиялар сурамда булак көрсөтүлбөсө да, дайыма `Vary: Origin` баштыгын жөнөтөт. Кайталанган `Origin` четтетилет: ал алдын ала текшерүүгө катышпайт жана жоопто кайталанбайт. `CorsOrigin` каалаган булакты, кайталанган булакты жана туруктуу тизмени колдойт. Демейки сурам баштыктарынын ичинен `content-type` гана уруксат берилет, калган баштыктар `allow_header` аркылуу ачык кошулат.
- `BodyLimit` белгиленген узундугу же кабыл алынган сурам денесинин көлөмү чектен ашканда `413` жообу менен четтетет.
- `TraceLog` `log` аркылуу `hio_srv_mw::trace` максатына ыкма, жол, абал, байланышкан тарап жана аткарылуу убактысы тууралуу маалыматты жазат. Эгер максатта `Info` деңгээли жандатылбаса, эч нерсе өлчөнбөйт.

## Колдонуу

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
      // Ишеним маалыматы жана текшерүү коду бар булактарды ачык уруксат берүү керек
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

Бул катмарларды `hio_srv` маршрутизаторуна түздөн-түз да кошууга болот.

`Ip` экстрактор аркылуу RPC өзөгүнө туташат:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Интерфейстер

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` интерфейсин ишке ашырат.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: типтелген жазуу жана окуу функциялары; касиет ачкычы ички туруктуу болуп саналат жана ага `IpAddr` гана сакталат.
- `Ip`: `get` жана ачык көрсөтүлгөн дареги; `hio_api_core::Extract` интерфейсин ишке ашырат, иш функциялары аны `Ext<Ip>` түрүндө кабыл алат.
- `Cors` жана `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
