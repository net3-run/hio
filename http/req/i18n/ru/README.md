[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Поточно-локальный HTTP-клиент для hio.

Он объединяет URL, пул соединений, сообщения HTTP/1.1, мультиплексирование HTTP/2, HPACK, DNS, TLS и JSON в одном слое, но каждый компонент автономен: каждое соединение принадлежит лишь одному ядру, состояние управляется через `Rc`, `RefCell` и `Cell`, в горячих путях нет блокировок и атомарных операций.

На верхнем уровне можно писать `get`, `post` и `.await` как в обычных клиентах, а на нижнем по-прежнему переиспользуются одноядерный пул соединений и мультиплексированные соединения; мидлвар комбинируется через `AsyncFn` Rust 2024, вся цепочка монотипизируется на этапе компиляции, `Box<dyn ...>` не создаётся.

## Основные особенности

- Одноядерная без блокировок: пул соединений, таблица потоков и окна управления потоком моделируются по владению потоком и не разделяются между ядрами.
- Повторное использование соединений: простаивающие соединения HTTP/1.1回收аются по сайтам, после полного дренирования `keep-alive`-ответа автоматически возвращаются в пул; соединения HTTP/2 постоянно驻живают по сайтам и переиспользуются.
- Автоматическое согласование протокола: TLS по `AlpnPolicy` предлагает `h2` и `http/1.1`, после рукопожатия по `alpn_protocol` выбирается мультиплексированное или сообщенияное соединение; в режиме без шифрования можно сразу использовать prior knowledge HTTP/2.
- Загрузка без копирования: `.body_file(file, offset, len)` на незашифрованных или ядро-разгруженных соединениях использует `send_file`; при пользовательском TLS автоматически откатывается на шифрованное чтение/запись, защита записей никогда не обходится.
- Приём без копирования: `chunk_managed` в HTTP/2 возвращает пулированные кадравые блоки напрямую; в HTTP/1.1 из окна чтения соединения делается одна копия, после чего окно немедленно возвращается.
- Монотипизированный мидлвар: `AsyncFn`, `Next`, `pipe` и `Middleware` образуют конвейер без boxing, повторы, таймауты и заголовки аутентификации инлайнятся на этапе компиляции.
- Строгая защита сообщений: конфликтующие `Content-Length`, сосуществование `Transfer-Encoding` и `Content-Length`, obs-fold и другие риски контрабанды запросов отклоняются.
- Необязательный JSON: `sonic-rs` подключается только при включённой функции `json`, в сборке по умолчанию нет зависимости от JSON.

## Быстрый старт

Приведённый ниже пример соответствует `examples/req_basic.rs`, запускает keep-alive-сервер на детерминированном имитационном бэкенде и поочерёдно демонстрирует мидлвар повторов, мидлвар заголовков аутентификации, поточно-локальные `get`/`post` и `into_buf`.

```rust
//! HTTP/1.1-демо, работающее на детерминированном имитационном бэкенде.
//!
//! Программа сначала запускает keep-alive-сервер в процессе, намеренно обрезает первый ответ, чтобы мидлвар повторов получил работу,
//! затем отправляет запросы через типизированный клиент и поточно-локальные удобные функции.
//! Реальные сокеты не используются, поэтому программа может завершиться мгновенно на любой платформе.

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// Максимальное число байтов, которые демо-сервер читает за один вызов.
const READ_CHUNK: usize = 4096;

/// Тело ответа, которое сервер возвращает после нормального установления соединения.
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // Первый запрос встречает обрезанный ответ; мидлвар повторов открывает новое соединение и завершается успешно.
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // Мидлвар заголовков внедряет одно поле в обычный запрос.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Удобный путь использует поточно-локальный клиент по умолчанию.
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // Конструктор мидлвар — обычное значение; эта строка лишь показывает, что вспомогательное значение заголовка можно сконструировать без владения клиентом.
    let _mid = header_mid("x-example", "value");
  });
}

/// Продолжает читать байты в `buf`, возвращает `false` в конце ввода.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// Читает заголовок запроса и возвращает его длину.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// Обслуживает keep-alive-запросы; первый ответ намеренно обрезан.
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## Функциональные переключатели

По умолчанию ни одна необязательная зависимость не включается.

- `json`: включает кодирование/декодирование `sonic-rs`, добавляет `.json_body()`, `Response::json()` и `DefaultResponse::json()`.
- `tls`: включает `hio_tls` и `rustls`, добавляет HTTPS, согласование ALPN и `ClientBuilder::with_tls_cfg`.
- `ktls`: поверх `tls` передаёт TLS-уровень записей ядру Linux; после рукопожатия соединения не занимают TLS-состояние в пользовательском пространстве; при не загруженном модуле `tls` ядра автоматически откатывается в пользовательский режим.

Включаем по необходимости в зависимостях `Cargo.toml`, например одновременное включение JSON и TLS: `features = ["json", "tls"]`.

## Клиент

`ClientBuilder::new(driver)` принимает драйвер и после сборки возвращает клонируемый `Client`. Клонирование лишь увеличивает счётчик ссылок на единицу; все дескрипторы разделяют пул соединений, резолвер и конфигурацию TLS.

Часто используемые параметры конфигурации:

- `with_timeout(Duration)`: срок по умолчанию для всего запроса, `.timeout()` позволяет переопределить по запросу.
- `with_pool_cfg(PoolCfg)`: лимиты и время жизни простаивающих соединений по сайтам и глобально.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` или `H2PriorKnowledge`.
- `with_default_header(name, value)`: внедряется, если в запросе нет данного поля.
- `with_max_redirect(u32)`: по умолчанию 5; при значении 0 перенаправлениям не следует.
- `with_resolver(Resolver)`: заменяет DNS-резолвер по умолчанию.
- `with_clock(Rc<dyn Clock>)`: заменяет часы, используемые для меток времени простоя; в детерминированных тестах передаётся имитационный драйвер.
- `with_tls_cfg(ClientConfig)`: использует конфигурацию rustls, собранную вызывающей стороной; при сборке всё равно переопределяет `alpn_protocols` и включает извлечение ключей трафика.
- `with_root_cert(der)`: добавляет в конфигурацию по умолчанию один DER-якорь доверия.

Набор корневых сертификатов в конфигурации TLS по умолчанию пуст; для HTTPS необходимо явно указать якорь доверия или полную конфигурацию, иначе рукопожатие завершится ошибкой из-за невозможности проверить сертификат сервера.

```rust
// system_root_li() читает системный хранилище сертификатов и возвращает список CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Можно также вызвать только .with_root_cert(der), чтобы добавить один якорь доверия.
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client` предоставляет `get`, `post`, `put`, `delete`, `head` и `request(method, url)`. Методы `RequestBuilder` все цепляющиеся:

- `header(name, value)`: добавляет поле, имя приводится к нижнему регистру.
- `body_buf(impl IoBuf)`: копирует видимый префикс в тело в памяти.
- `body_local(LocalBuf)`: передаёт тело в памяти напрямую без копирования.
- `body_file(file, offset, len)`: использует диапазон файла в качестве тела запроса.
- `timeout(Duration)`: переопределяет срок данного запроса.
- `json_body(&T)`: сериализует в JSON-тело и выставляет тип содержимого.
- `send()`: отправляет через конвейер по умолчанию.
- `send_with(mid)`: оборачивает ещё одним слоем мидлвар снаружи `Client::execute`.
- `into_request()`: лишь разбивает URL и возвращает `Request`, удобно для пользовательской композиции сервисов.

`Response` предоставляет:

- `status()`: `StatusCode` с `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` и `is_informational()`.
- `header(name)`: находит первое поле по имени, регистронезависимо.
- `header_li()`: возвращает представления всех полей в порядке записи.
- `chunk_managed()`: возвращает следующий фрагмент `LocalBuf`, в конце — `None`.
- `into_buf()`: агрегирует оставшееся тело ответа в один `LocalBuf`.
- `json::<T>()`: декодирует оставшееся тело ответа как JSON.

Типы тела запроса и кода состояния — соответственно `Body`, `Method`, `StatusCode` и `HeaderPair`; `Method::custom` проверяет пользовательский метод по синтаксису token из RFC 9110.

## Мидлвар

Мидлвар основан на `AsyncFn`: сервис — произвольный `AsyncFn(Request) -> Result<Response>`, мидлвар — `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` комбинирует их, `Middleware` продолжает обвязку результата; динамической диспетчеризации по всей цепи нет.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Мидлвар, требующий хранения конфигурации, реализуется через `Mid`: его метод `run` принимает внутренний сервис как параметр-обобщение, поэтому вспомогательным функциям не нужно указывать конкретный тип сервиса — полная монотипизация сохраняется.

- `retry_mid(RetryCfg)`: повторяются только идемпотентные методы; по умолчанию две повторы. `RetryCfg` поддерживает `with_max_retry`, `with_delay`, `with_backoff` и `with_retry_if`, встроенные проверки покрывают `UnexpectedEof`, сброс соединения, разрыв трубы и таймаут. Запросы с невоспроизводимым телом ответа (например, открытый файл) не повторяются.
- `timeout_mid(Duration)`: срок одной попытки; при превышении возвращается `ReqError::Timeout`.
- `header_mid(name, value)`: внедряется при отсутствии данного поля.
- `bearer_auth_mid(token)`: внедряет `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` подключает исходный `AsyncFn`-мидлвар, `Middleware::with_mid` подключает конструктор `Mid`; оба можно чередовать в цепочке.

## Поточно-локальный клиент по умолчанию

`install_default_client(client)` устанавливает конкретный клиент в текущий поток, `clear_default_client()` очищает. После этого свободные функции можно вызывать напрямую, не удерживая клиент явно:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Свободные функции включают `get`, `post`, `put`, `delete`, `head` и `request(method, url)`, возвращают `DefaultRequestBuilder`, после отправки получают `DefaultResponse`. Слот по умолчанию хранится в `thread_local! { LazyCell<RefCell<Option<...>>> }`, память не выделяется, пока не используется.

Этот удобный путь требует стирания конкретного типа драйвера, поэтому при каждом вызове boxing локального future; типизированный `Client` и весь конвейер мидлвар сохраняют нулевой boxing. При отсутствии установленного клиента отправка возвращает `ReqError::NoDefaultClient`.

## Повторное использование соединений и согласование протокола

Соединения HTTP/1.1 помещаются в `ConnPool` по сайтам. При полностью дренированном теле ответа и валидном `keep-alive` лизинг возвращается в пул через `mark_reusable`; соединения, отбрасываемые досрочно, с ошибкой протокола или по таймауту закрываются сразу. Хук сбора на 1 Гц у исполнителя чистит устаревшие простаивающие соединения; состояние пула можно наблюдать через `Client::idle_conn_cnt()` и `idle_site_cnt()`.

Соединения HTTP/2 хранятся в одноядерном маппинге по сайтам; несколько запросов на одном соединении имеют независимые `H2Stream`. После получения `GOAWAY`, ошибки передачи или закрытия при следующем поиске соединение удаляется и при необходимости создаётся новое; в маппинге установлен лимит сайтов, при превышении сначала вытесняются недоступные соединения.

При выборе протокола:

- Без шифрования + `H2PriorKnowledge`: `TcpStream` непосредственно разворачивается, отправляется prior knowledge HTTP/2.
- Без шифрования + другая стратегия: используется HTTP/1.1.
- TLS: после рукопожатия читается ALPN; при согласовании `h2` TLS-поток разворачивается в HTTP/2, иначе используется HTTP/1.1.

Если хост в URL — литерал IPv4 или IPv6, подключение идёт напрямую без DNS-запроса; другие хосты обрабатываются по Happy Eyeballs v2 (RFC 8305): параллельные запросы AAAA и A, чередование по семействам, каждое новое соединение через 250 мс, первый успешный отменяет остальные попытки. Сбой или пустой ответ одного семейства не блокируют другое.

Перенаправления по умолчанию до 5 прыжков, поддерживаются 301, 302, 303, 307, 308. Неидемпотентные запросы при 303 и 301/302 преобразуются в `GET` с отбрасыванием тела запроса и удалением полей, описывающих это тело; 307/308 сохраняют метод и воспроизводимое тело запроса, при невозможности воспроизведения ответ возвращается как есть. Относительные `Location` объединяются по RFC 3986, ссылки только на фрагмент `#fragment` сохраняют текущий путь и строку запроса; при переходе между источниками удаляются `authorization`, `cookie`, `proxy-authorization` и старое поле `host`. При исчерпании прыжков возвращается `ReqError::TooManyRedirect`; при `with_max_redirect = 0` перенаправлениям не следует и напрямую возвращается ответ `3xx`.

## Структура модулей

- `src/client.rs`: клиент, конструктор, запросы и ответы, клиент по умолчанию и диспетчеризация протокола.
- `src/mid.rs`: мидлвар на `AsyncFn`, `Next`, `pipe`, `Middleware` и повторы, таймауты, внедрение заголовков.
- `src/auth.rs`: разбор URL и инлайновое поле authority на 24 байта.
- `src/pool.rs`: пул простаивающих соединений с контролем по сайтам и общему объёму, а также хук сбора.
- `src/h1.rs`: сканирование сообщений HTTP/1.1, разбор заголовков, декодирование чанков и кодирование запросов.
- `src/hpack.rs`: статическая таблица RFC 7541, каноническое кодирование/декодирование Хаффмана и динамическая таблица на 4 КБ.
- `src/h2.rs`: кодирование/декодирование кадров RFC 9113, двунаправленное управление потоком, конечный автомат потоков и точка входа соединения.
- `src/error.rs`: унифицированный `ReqError` с прозрачной передачей ошибок зависимостей.
- `tests/client.rs`: сквозные сценарии HTTP/1.1, HTTP/2, загрузки файлов, перенаправлений, JSON, мидлвар, клиента по умолчанию и TLS.
- `tests/h2.rs`: регрессионные сценарии кодирования/декодирования HPACK, конечного автомата кадров, управления потоком, отмены и пробуждения.
- `tests/miri_mem.rs`: отмена, повтор при неполном пакете, отмена ста потоков, обнуление счётчика сбора и аудит плотности тысячи соединений.

## Тесты

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Имитационная часть `tests/miri_mem.rs` работает под Miri с Tree Borrows и строгим контролем источников; реальная loopback-часть на Linux и macOS устанавливает тысячу keep-alive-соединений, выводит `ktls_cnt`, `user_tls_size`, `rss_delta_kb` и `kb_per_conn` и проверяет, что число дескрипторов вернулось к исходному. На Linux при включённом `ktls` и загруженном модуле `tls` ядра `ktls_cnt` должен быть 1000, `user_tls_size` — 0; иначе откат в пользовательский TLS, потребление на соединение менее 2 КБ.
