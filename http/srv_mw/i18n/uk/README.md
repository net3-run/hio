[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Англійська](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Спрощена китайська](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Універсальний HTTP-проміжний шар для [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): довірені IP-адреси клієнтів, CORS, обмеження розміру тіла запиту та логі тривалості обробки.

Проміжний шар лише зчитує заголовки запиту, адресу протилежного кінця з'єднання та властивості запиту; він не розуміє фрагментацію RPC, пристроєві cookie та коди перевірки, тому звичайні серверні застосунки та ядро RPC можуть спільно використовувати той самий набір шарів.

## Можливості

- `RealIp` послідовно розбирає адресу клієнта з `CF-Connecting-IP`, `X-Real-IP` та останнього значення `X-Forwarded-For`; підтримує формати `ip:port` і `[ipv6]:port`. Заголовки проксі зчитуються лише за явно ввімкненої довіри; заголовок із одним значенням має з'явитися рівно один раз і бути розібраним цілісно — у разі дублювання або наявності коми він відхиляється. Перший наявний заголовок із наведеної послідовності використовується для розбору виключно; якщо жоден заголовок-кандидат відсутній або його неможливо розібрати, відбувається відкат до адреси протилежного кінця з'єднання. Для окремого розбору заголовка викликайте `RealIp::parse_head`.
- `set_real_ip` записує вже розібрану `IpAddr` у властивості запиту, а `real_ip_of` / `real_ip_of_attr` зчитують її з відкатом до адреси протилежного кінця. `Ip` інкапсулює адресу як значення запиту.
- `Cors` відповідає кодом `204` на попередні `OPTIONS`-запити, що містять `Access-Control-Request-Method`, і оголошує дозволені методи та заголовки запиту; звичайні `OPTIONS`-запити як і раніше передаються до маршрутизатора. `Cors::new` за замовчуванням дозволяє будь-які джерела без облікових даних, тому відповідь містить `*` і не має полів облікових даних. Облікові дані вмикаються явно за допомогою `with_credential(true)`; після цього стратегія «будь-що» відображатиме джерело запиту замість `*`. Стратегії, що залежать від джерела запиту, завжди надсилають `Vary: Origin`, навіть якщо запит не містить джерела. Повторювані значення `Origin` відхиляються: вони не беруть участі ані в попередній перевірці, ані в відображенні. `CorsOrigin` підтримує будь-які джерела, відображення джерела та фіксований список. За замовчуванням дозволено лише заголовок `content-type`; інші заголовки додаються явно через `allow_header`.
- `BodyLimit` відхиляє запит кодом `413`, якщо заявлена довжина або вже отримане тіло запиту перевищують обмеження.
- `TraceLog` за допомогою `log` записує на ціль `hio_srv_mw::trace` метод, шлях, стан, адресу протилежного кінця та тривалість. Якщо для цілі не ввімкнено рівень `Info`, жодних вимірювань не виконується.

## Використання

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
      // Джерела з обліковими даними та заголовки кодів перевірки потрібно явно дозволити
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

Ці шари також можна безпосередньо прикріпити до маршрутизатора `hio_srv`.

`Ip` інтегрується з ядром RPC через витягувач:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Інтерфейси

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; реалізує `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: функції типізованого запису та читання; ключ властивості є внутрішньою константою, і в нього можна зберігати лише `IpAddr`.
- `Ip`: `get`, а також відкрите поле адреси; реалізує `hio_api_core::Extract`, а бізнес-функції приймають його як `Ext<Ip>`.
- `Cors` та `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
