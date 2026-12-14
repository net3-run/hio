[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Английски](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Опростен китайски](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Универсален HTTP мидлуер за [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): доверени IP адреси на клиенти, CORS, ограничение на размера на тялото на заявката и логване на времето за обработка.

Мидлуерът само чете заглавките на заявката, отдалечения край на връзката и атрибутите на заявката; не разпознава разделянето на RPC на кадри, бисквитките на устройствата и кодовете за потвърждение, поради което обикновените сървърни приложения и ядрото на RPC могат да споделят един и същ стек.

## Характеристики

- `RealIp` последователно извлича адреса на клиента от `CF-Connecting-IP`, `X-Real-IP` и последния елемент на `X-Forwarded-For`, като поддържа формати `ip:port` и `[ipv6]:port`. Заглавките на прокси сървъра се четат само когато доверието е изрично активирано; заглавките с една стойност трябва да се срещнат точно веднъж и да бъдат разпознати като цяло — при повторение или запетаи стойността се отхвърля. Първото налично заглавко в посочения ред се използва изключително за извличане; ако няма подходящо заглавко или то не може да бъде разпознато, се използва отдалеченият край на връзката. Когато е необходимо заглавкото да се разпознае отделно, се извиква `RealIp::parse_head`.
- `set_real_ip` записва вече разпознатия `IpAddr` в атрибутите на заявката, а `real_ip_of` / `real_ip_of_attr` го четат и при липса използват адреса на отдалечения край. `Ip` опакова адреса като стойност на заявката.
- `Cors` отговаря с `204` на предварителните `OPTIONS` заявки, съдържащи `Access-Control-Request-Method`, и обявява разрешените методи и заглавки; обикновените `OPTIONS` заявки преминават нормално към маршрута. `Cors::new` по подразбиране разрешава произволен източник и без идентификационни данни, поради което отговорът съдържа `*` и няма полета за идентификационни данни; идентификационните данни се активират изрично чрез `with_credential(true)`, след което стратегията с универсален символ ще отразява източника на заявката вместо `*`. Стратегиите, зависещи от източника на заявката, винаги изпращат `Vary: Origin`, дори когато заявката не съдържа източник. Повтарящите се `Origin` се отхвърлят: нито участват в предварителната проверка, нито се отразяват. `CorsOrigin` поддържа произволен източник, отразяване на източника и фиксиран списък. По подразбиране са разрешени само заглавките `content-type`; други заглавки се добавят изрично чрез `allow_header`.
- `BodyLimit` отхвърля заявката с `413`, когато заявената дължина или вече приетото тяло надхвърлят ограниченията.
- `TraceLog` записва чрез `log` върху целта `hio_srv_mw::trace` метода, пътя, състоянието, отдалечения край и времето за обработка. Ако целта не е активирана с `Info`, не се измерва нищо.

## Използване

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
      // Източниците с идентификационни данни и заглавките с кодове за потвърждение трябва да бъдат изрично разрешени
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

Тези слоеве могат също да бъдат директно прикачени към маршрутизатора на `hio_srv`.

`Ip` се интегрира в ядрото на RPC чрез извличач:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Интерфейси

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; реализира `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: типизирани функции за записване и четене; ключът на атрибута е вътрешна константа и може да съдържа само `IpAddr`.
- `Ip`: `get` и публичното поле за адреса; реализира `hio_api_core::Extract`, като бизнес функциите го приемат като `Ext<Ip>`.
- `Cors` и `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
