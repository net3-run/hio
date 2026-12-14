[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Кытайча](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) өчен гомуми HTTP-аралашу катламы: ышанычлы клиент IP, CORS, сорав тәненең зурлыгы чиге һәм сорав башкару вакыты журналы.

Аралашу катламы сорав башлыкларын, тоташу очын һәм сорав атрибутларын гына укый; ул RPC кадрларына бүлүне, җайланма кукиларын һәм тикшерү кодларын танымый, шуңа күрә гади сервер кушымталары белән RPC җөге бер үк катламнар җыелмасын уртак кулланырга мөмкин.

## Мөмкинлекләр

- `RealIp` клиент адресын чиратлап `CF-Connecting-IP`, `X-Real-IP` һәм `X-Forwarded-For` башлыкларының соңгы элементыннан ачыклый; `ip:port` һәм `[ipv6]:port` форматларын хуплый. Прокси башлыклары бары тик ышанычлылык ачык кабызылганда гына укыла; бер кыйммәтле башлык нәкь бер тапкыр очрый һәм тулысынча ачыкланырга тиеш, кабатлану яки өтер булу очрагында ул кире кагыла. Югарыда күрсәтелгән тәртиптә беренче табылган башлык ачыклауны ялгыз үз өстенә ала; әгәр яраклы башлыклар булмаса яки аларны ачыклап булмаса, тоташу очына күчелә. Башлыкны аерым ачыклау өчен `RealIp::parse_head` функциясен чакырыгыз.
- `set_real_ip` ачыкланган `IpAddr`-ны сорав атрибутларына яза, `real_ip_of` / `real_ip_of_attr` аны укый һәм очына күчә. `Ip` адресны сорав кыйммәте итеп уратып бирә.
- `Cors` `Access-Control-Request-Method` булган алдан тикшерү `OPTIONS` соравына `204` җавабы белән җавап бирә һәм рөхсәт ителгән ысулларны һәм сорав башлыкларын игълан итә; гади `OPTIONS` соравы гадәти рәвештә маршрутлаштыргычка тапшырыла; `Cors::new` дефолт рәвештә теләсә нинди чыганакны кабул итә һәм идентификация мәгълүматларын кулланмый, шуңа күрә җавапта `*` күрсәтелә һәм идентификация кырлары юк; идентификация мәгълүматларын `with_credential(true)` ачык кабыза, аннары дөйем стратегия `*` урынына сорав чыганагын кире кайтара. Сорав чыганагына бәйле стратегияләр соравта чыганак булмаса да һәрвакыт `Vary: Origin` башлыгын җибәрә. Кабатланган `Origin` кире кагыла: ул алдан тикшерүдә катнашмый һәм кире дә кайтарылмый. `CorsOrigin` теләсә нинди чыганакны, чыганакны кире кайтаруны һәм билгеләнгән исемлекне хуплый. Дефолт рәвештә сорав башлыклары арасында `content-type` гына рөхсәт ителә; башка башлыклар `allow_header` аша ачык өстәлә.
- `BodyLimit` күрсәтелгән озынлык яки кабул ителгән сорав тәненең зурлыгы чиктән артканда `413` хатасы белән кире кага.
- `TraceLog` `log` ярдәмендә `hio_srv_mw::trace` максатында ысулны, юлны, халәтне, тоташу очын һәм башкару вакытын терки. Максатта `Info` кабызылмаган булса, берни дә үлчәнми.

## Куллану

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
      // Идентификация мәгълүматлары һәм тикшерү коды башлыклары өчен ачык рөхсәт итү кирәк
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

Бу катламнарны турыдан-туры `hio_srv` маршрутлаштыргычына да беркетеп була.

`Ip` экстрактор аша RPC җөгенә тоташа:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Интерфейслар

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; `Layer` гамәлгә ашрыла.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: типлаштырылган язу һәм уку функцияләре; атрибут ачкычы эчке константа, анда бары тик `IpAddr` саклана ала.
- `Ip`: `get` һәм ачык адрес кырлары; `hio_api_core::Extract` гамәлгә ашрыла, эш функцияләре аны `Ext<Ip>` рәвешендә кабул итә.
- `Cors` һәм `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
