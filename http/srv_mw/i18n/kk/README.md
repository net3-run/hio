[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Қытайша (жеңілдетілген)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) жобасының әмбебап HTTP аралық бағдарламасы: сенімді клиенттік IP-мекенжай, CORS, сұрау денесінің көлем шегі және сұрау орындалу уақыты туралы журнал.

Аралық бағдарлама тек сұрау басын, қосылған қарсы тарапты және сұрау қасиеттерін оқиды; RPC фреймдерін, құрылғы Cookie-лерін және тексеру кодтарын танымайды, сондықтан кәдімгі серверлік қолданбалар мен RPC ядросы бірдей қабаттар жиынтығын пайдалана алады.

## Ерекшеліктері

- `RealIp` клиент мекенжайын кезең-кезеңімен `CF-Connecting-IP`, `X-Real-IP` және `X-Forwarded-For` бастықтарының соңғы элементінен талдайды; `ip:port` және `[ipv6]:port` нысандарын қолдайды. Прокси бастықтары тек сенімділік анық қосылғанда ғана оқылады; бір мәнді бастық дәл бір рет кездесіп, тұтас мән ретінде талдануы керек, ал қайталануы немесе үтір қамтуы оны қабылдамауға әкеледі. Жоғарыдағы ретпен алғаш кездескен бастық талдауды толық иеленеді; егер ешбір үміткер бастық болмаса немесе оны талдау мүмкін болмаса, қосылған қарсы тарапқа ауысады. Бастықты жеке талдау қажет болса, `RealIp::parse_head` функциясын шақырыңыз.
- `set_real_ip` талданған `IpAddr` мәнін сұрау қасиеттеріне жазады, ал `real_ip_of` / `real_ip_of_attr` оны оқып, қарсы тарапқа ауысады. `Ip` мекенжайды сұрау мәні ретінде қаптайды.
- `Cors` `Access-Control-Request-Method` белгісі бар алдын ала `OPTIONS` сұрауына `204` жауабымен жауап береді, сондай-ақ рұқсат етілген әдістер мен сұрау бастықтарын жариялайды; кәдімгі `OPTIONS` сұраулары әдеттегідей маршрутқа өтеді. `Cors::new` әдепкі бойынша кез келген дереккөзді қолдайды және анықтамалық деректерді жібермейді, сондықтан жауапта `*` көрсетіліп, анықтамалық деректер өрістері болмайды. Анықтамалық деректерді `with_credential(true)` арқылы анық қосу керек; содан кейін жалпы саясат `*` орнына сұраудағы дереккөзді қайталайды. Сұрау дереккөзіне тәуелді саясат сұрауда дереккөз болмаса да, әрдайым `Vary: Origin` бастығын жібереді. Қайталанатын `Origin` қабылданбайды: ол алдын ала тексеруге қатыспайды және қайталанбайды. `CorsOrigin` кез келген дереккөзді, дереккөзді қайталауды және бекітілген тізімді қолдайды. Әдепкі сұрау бастықтары тек `content-type`-ке рұқсат етеді, ал басқа бастықтар `allow_header` арқылы анық қосылады.
- `BodyLimit` белгіленген ұзындық немесе қабылданған сұрау денесі шектен асқанда `413` жауабымен қабылдамайды.
- `TraceLog` `log` арқылы `hio_srv_mw::trace` нысанына әдісті, жолды, жауап статусын, қарсы тарапты және орындалу уақытын жазып отырады. Нысан `Info` режимін қоспаған кезде ештеңе өлшенбейді.

## Пайдалану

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
      // Анықтамалық деректері бар дереккөздер мен тексеру коды бастықтарын анық рұқсат ету қажет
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

Бұл қабаттарды тікелей `hio_srv` маршрутизаторына да жалғауға болады.

`Ip` экстрактор арқылы RPC ядросына қосылады:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Интерфейстер

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` интерфейсін іске асырады.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: типтелген жазу және оқу функциялары; қасиет кілттері ішкі тұрақтылар болып табылады және тек `IpAddr` сақтай алады.
- `Ip`: `get` және ашық мекенжай өрістері; `hio_api_core::Extract` интерфейсін іске асырады, ал бизнес-функциялар оны `Ext<Ip>` түрінде қабылдайды.
- `Cors` және `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
