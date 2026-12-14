[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Английский](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Китайский (упрощённый)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Универсальный HTTP-мидлвар для [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): доверенный IP клиента, CORS, ограничение размера тела запроса и журнал времени выполнения.

Мидлвар считывает только заголовки запроса, удалённую сторону соединения и атрибуты запроса; он не распознаёт фрагментацию RPC, куки устройств и коды подтверждения, поэтому обычные серверные приложения и ядро RPC могут совместно использовать один и тот же набор слоёв.

## Возможности

- `RealIp` последовательно извлекает адрес клиента из `CF-Connecting-IP`, `X-Real-IP` и последнего элемента `X-Forwarded-For`; поддерживаются форматы `ip:port` и `[ipv6]:port`. Заголовки прокси считываются только при явном включении доверия; заголовок с одиночным значением должен встречаться ровно один раз и разбираться целиком — при повторе или наличии запятой он отклоняется. В указанном порядке первый существующий заголовок имеет приоритет; если подходящих заголовков нет или их не удалось разобрать, используется удалённая сторона соединения. Для отдельного разбора заголовка вызывается `RealIp::parse_head`.
- `set_real_ip` записывает разобранный `IpAddr` в атрибуты запроса, `real_ip_of` / `real_ip_of_attr` — читают его, а при отсутствии возвращают удалённую сторону. `Ip` оборачивает адрес в значение запроса.
- `Cors` отвечает кодом `204` на предварительные `OPTIONS` с `Access-Control-Request-Method`, объявляя разрешённые методы и заголовки; обычные `OPTIONS` по-прежнему передаются в маршрутизатор. `Cors::new` по умолчанию разрешает любые источники и не передаёт учётные данные, поэтому ответ содержит `*` и не имеет полей учётных данных; учётные данные включаются явно через `with_credential(true)`, после чего стратегия подстановки возвращает исходный адрес запроса вместо `*`. Стратегии, зависящие от источника, всегда отправляют `Vary: Origin`, даже если запрос не содержит источника. Повторяющиеся значения `Origin` отклоняются: они не участвуют в предварительной проверке и не возвращаются в ответе. `CorsOrigin` поддерживает произвольные источники, возврат источника и фиксированный список. По умолчанию разрешён только заголовок `content-type`; остальные добавляются явно через `allow_header`.
- `BodyLimit` отклоняет запрос кодом `413`, если заявленная длина или уже полученное тело превышает установленный предел.
- `TraceLog` с помощью `log` записывает на цель `hio_srv_mw::trace` метод, путь, статус, удалённую сторону и время выполнения. Если для цели не включён уровень `Info`, измерения не производятся.

## Использование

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
      // Источники с учётными данными и заголовки кодов подтверждения необходимо явно разрешать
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

Эти слои также можно подключить непосредственно к маршрутизатору `hio_srv`.

`Ip` подключается к ядру RPC через извлекатель:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Интерфейс

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; реализует `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: типизированные функции записи и чтения; ключ атрибута является внутренней константой и может хранить только `IpAddr`.
- `Ip`: `get`, а также публичное поле адреса; реализует `hio_api_core::Extract`, бизнес-функции принимают его как `Ext<Ip>`.
- `Cors` и `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.
