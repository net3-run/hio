[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Поточно-локальний HTTP-клієнт hio.

Він об'єднує URL, пул з'єднань, повідомлення HTTP/1.1, мультиплексування HTTP/2, HPACK, DNS, TLS і JSON на одному рівні, причому кожен компонент незалежний: кожне з'єднання належить лише одному ядру, стан керується через `Rc`, `RefCell`, `Cell`, а гарячий шлях не містить блоків і атомарних операцій.

Верхній рівень дозволяє писати `get`, `post` і `.await` так, як у звичайних клієнтах; на нижчому рівні по-реже повторне використання од'ядрового пулу з'єднань і мультиплексованих з'єднань; міжпрограми комбінуються через `AsyncFn` Rust 2024, увесь ланцюг монотипізується на етапі компіляції без утворення `Box<dyn ...>`.

## Основні особливості

- Од'ядровий безблоковий: пул з'єднань, таблиця потоків та вікна контролу пропускної здатності модельовані за власністю потоку, без спільного доступу між ядрами.
- Повторне використання з'єднань: вільні з'єднання HTTP/1.1 повертаються в пул за сайтом, після повного дренування відповіді `keep-alive` автоматично повертаються в пул; з'єднання HTTP/2 утримуються за сайтом і повторно використовуються.
- Автоматичний вибір протоколу: TLS через `AlpnPolicy` пропонує `h2` та `http/1.1`, після рукопожаття вибирається мультиплексоване або повідомленне з'єднання за `alpn_protocol`; для відкритого трафіку безпосередньо доступне першочергове знання HTTP/2.
- Завантаження без копіювання: `.body_file(file, offset, len)` на відкритих або з'єднаннях із зняттям на ядро використовує `send_file`; для TLS на рівні користувача автоматично повертається до зашифрованого читання/запису, ніколи не обходячи захист записів.
- Прийом без копіювання: `chunk_managed` для HTTP/2 безпосередньо повертає пульовані кадри; HTTP/1.1 копіює дані з вікна читання з'єднання та одразу повертає вікно.
- Монотипізовані міжпрограми: `AsyncFn`, `Next`, `pipe` та `Middleware` утворюють конвеєр без укороблення; повторні спроби, тайм-аути та заголовки автентифікації інлайнуються на етапі компіляції.
- Строгий захист від повідомлень: конфліктні значення `Content-Length`, водночас наявність `Transfer-Encoding` і `Content-Length`, obs-fold та інші ризики контрабанди запитів відхиляються.
- Довільний JSON: `sonic-rs` підключається лише при вмикаєній функції `json`; у вихідній збірці немає залежності від JSON.

## Швидкий старт

Наступний приклад відповідає `examples/req_basic.rs`: на детермінованому імітаційному бекенді запускається сервер зі збереженням з'єднань, послідовно демонструються міжпрограма повторних спроб, міжпрограма заголовків автентифікації, поточно-локальні `get`/`post` та `into_buf`.

```rust
//! Демонстрація HTTP/1.1 на детермінованому імітаційному бекенді.
//!
//! Програма спочатку запускає в процесі сервер зі збереженням з'єднань, свідомо обриває першу відповідь, щоб міжпрограмі повторних спроб була робота,
//! потім надсилає запити окремо через типізований клієнт і поточно-локальні зручні функції.
//! Уся дія не торкається реальних сокетів, тому може виконуватися на будь-якій платформі.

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

/// Максимальна кількість байтів для одного читання на демонстраційному сервері.
const READ_CHUNK: usize = 4096;

/// Тіло відповіді, яке сервер повертає після успішного з'єднання.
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

    // Перший запит стикається з обірваною відповіддю; міжпрограма повторних спроб відкриває нове з'єднання й успішно завершує.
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

    // Міжпрограма заголовків вставляє поле у звичайний запит.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Зручний шлях використовує поточно-локальний типовий клієнт.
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

    // Конструктор міжпрограми — звичайне значення; цей рядок лише демонструє побудову допоміжного заголовка без утримання клієнта.
    let _mid = header_mid("x-example", "value");
  });
}

/// Продовжує читання додаткових байтів у `buf`, повертає `false` за завершення вхідних даних.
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

/// Читає заголовок запиту та повертає його довжину.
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

/// Обслуговує запити зі збереженням з'єднання; перша відповідь свідомо обрізається.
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

## Перемикачі функцій

За типово не вмикається жодна необов'язкова залежність.

- `json`: вмикає кодування/декодування `sonic-rs`, додає `.json_body()`, `Response::json()` та `DefaultResponse::json()`.
- `tls`: вмикає `hio_tls` та `rustls`, додає HTTPS, договірність ALPN та `ClientBuilder::with_tls_cfg`.
- `ktls`: поверх `tls` передає записний шар TLS ядру Linux; після рукопожаття з'єднання не використовує стан TLS на рівні користувача; якщо ядро не завантажило модуль `tls`, автоматично повертається до рівня користувача.

У залежностях `Cargo.toml` вмикайте за потреби, наприклад одночасно JSON і TLS: `features = ["json", "tls"]`.

## Клієнт

`ClientBuilder::new(driver)` приймає драйвер; після побудови отримується клонування `Client`. Клонування лише збільшує лічильник посилань на один; усі дескриптори спільно використовують пул з'єднань, розв'язувач та конфігурацію TLS.

Застосовна конфігурація:

- `with_timeout(Duration)`: типовий строк для всього запиту; `.timeout()` може перевизначити для окремого запиту.
- `with_pool_cfg(PoolCfg)`: обмеження на вільні з'єднання за сайтом та глобально, час перебування вільного з'єднання.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` або `H2PriorKnowledge`.
- `with_default_header(name, value)`: вставляється, якщо у запиті відсутнє це поле.
- `with_max_redirect(u32)`: типово 5; при значенні 0 перехід за переспрямовуванням не виконується.
- `with_resolver(Resolver)`: замінює типовий DNS-розв'язувач.
- `with_clock(Rc<dyn Clock>)`: замінює годинник для часових позначок вільних з'єднань; у детермінованих тестах передається імітаційний драйвер.
- `with_tls_cfg(ClientConfig)`: використовує конфігурацію rustls, побудовану викликом; при побудові по-реже перевиписує `alpn_protocols` та вмикає витягування трафікових ключів.
- `with_root_cert(der)`: додає якор довіри в форматі DER до типової конфігурації.

У типовій конфігурації TLS набір кореневих сертифікатів порожній; для HTTPS необхідно явно вказати якор довіри або повну конфігурацію, інакше рукопожаття завершиться невдачею через неможливість верифікації сертифіката сервера.

```rust
// system_root_li() читає платформовий сховище сертифікатів, повертає список CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Також можна лише викликати .with_root_cert(der), щоб додати одинарний якор довіри.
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

`Client` надає `get`, `post`, `put`, `delete`, `head` та `request(method, url)`. Методи `RequestBuilder` усі ланцюгові:

- `header(name, value)`: додає поле, ім'я уніфіковано в нижній регістр.
- `body_buf(impl IoBuf)`: копіює видимий префікс як тіло в пам'яті.
- `body_local(LocalBuf)`: безпосередньо передає тіло в пам'яті без копіювання.
- `body_file(file, offset, len)`: використовує діапазон файлу як тіло запиту.
- `timeout(Duration)`: перевизначає строк для цього запиту.
- `json_body(&T)`: серіалізує в тіло JSON та встановлює тип вмісту.
- `send()`: надсилає через типовий конвеєр.
- `send_with(mid)`: додає ще один шар міжпрограми навколо `Client::execute`.
- `into_request()`: лише розв'язує URL і повертає `Request`, що полегшує власні комбінації обслуговування.

`Response` надає:

- `status()`: `StatusCode` з `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` та `is_informational()`.
- `header(name)`: шукає перше поле за назвою, не чутливо до регістру.
- `header_li()`: повертає перегляд усіх полів у лінійному порядку.
- `chunk_managed()`: повертає наступний фрагмент `LocalBuf`, за завершення повертає `None`.
- `into_buf()`: збирає залишок тіла відповіді в один `LocalBuf`.
- `json::<T>()`: декодує залишок тіла відповіді як JSON.

Типи тіла запиту та коду стану — відповідно `Body`, `Method`, `StatusCode` та `HeaderPair`; `Method::custom` перевіряє власні методи за синтаксисом токенів RFC 9110.

## Міжпрограми

Міжпрограми базуються на `AsyncFn`: обслуговування — довільний `AsyncFn(Request) -> Result<Response>`, міжпрограма — `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` комбінує їх, `Middleware` подальше обгортає результат комбінації; у всьому ланцюзі немає динамічного диспетчування.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Міжпрограми, що потребують зберігання конфігурації, реалізуються через `Mid`: його метод `run` приймає внутрішнє обслуговування як параметр узагальнення, тому допоміжні функції не мають називати конкретний тип обслуговування, при цьому повністю зберігається монотипізація.

- `retry_mid(RetryCfg)`: повторює лише ідемпотентні методи; типово два повторні спроби. `RetryCfg` підтримує `with_max_retry`, `with_delay`, `with_backoff` та `with_retry_if`; вбудоване визначення покриває `UnexpectedEof`, скидання з'єднання, розрив каналу та тайм-аут. Запити з невідтворюваним тілом відповіді (наприклад, відкритий файл) не повторюються.
- `timeout_mid(Duration)`: строк для одної спроби; за перевищення повертається `ReqError::Timeout`.
- `header_mid(name, value)`: вставляється, якщо поле відсутнє.
- `bearer_auth_mid(token)`: вставляє `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` підключає первинну міжпрограму `AsyncFn`, `Middleware::with_mid` — конструктор `Mid`; обидва можна чергувати ланцюгово.

## Поточно-локальний типовий клієнт

`install_default_client(client)` встановлює конкретний клієнт у поточний потік, `clear_default_client()` — очищує. Після цього безпосередньо викликаються вільні функції без явного утримання клієнта:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Вільні функції включають `get`, `post`, `put`, `delete`, `head` та `request(method, url)`, повертають `DefaultRequestBuilder`; після надсилання отримується `DefaultResponse`. Типовий слот зберігається через `thread_local! { LazyCell<RefCell<Option<...>>> }`, не розподіляється, доки не використовується.

Цей зручний шлях потребує стираєння конкретного типу драйвера, тому при кожному виклику укороблюється локальний future; типізований `Client` та весь конвеєр міжпрограм лишаються без укороблення. Якщо клієнт не встановлено, надсилання повертає `ReqError::NoDefaultClient`.

## Повторне використання з'єднань та вибір протоколу

З'єднання HTTP/1.1 розташовуються у `ConnPool` за сайтом. Якщо тіло відповіді повністю дренується і `keep-alive` діє, ліцензія повертається в пул через `mark_reusable`; з'єднання, що були відкинуті заздалегідь, з помилкою протоколу або тайм-аутом, закриваються одразу. Гачок прибирання з частотою 1 Гц на виконавці очищує прострочені вільні з'єднання; стан пулу можна спостерігати через `Client::idle_conn_cnt()` та `idle_site_cnt()`.

З'єднання HTTP/2 зберігаються за сайтом у од'ядровому відображенні; кілька запитів на одному з'єднанні утримують незалежні `H2Stream`. Після отримання `GOAWAY`, помилки передачі або закриття з'єднання наступний пошук видаляє його та створює нове за потреби; у відображенні є обмеження на кількість сайтів, при перевищенні спочатку відсікаються недоступні з'єднання.

При виборі протоколу:

- Відкритий трафік із `H2PriorKnowledge`: безпосередньо розподіляє `TcpStream`, надсилає першочергове знання HTTP/2.
- Відкритий трафік з іншою стратегією: використовується HTTP/1.1.
- TLS: після рукопожаття читається ALPN; якщо договорено `h2` — розподіляє TLS-потік у HTTP/2, інакше використовується HTTP/1.1.

Якщо хост URL — літерал IPv4 або IPv6, з'єднання встановлюється безпосередньо без запиту DNS; інші хости обробляються за Happy Eyeballs v2 RFC 8305: паралельні запити AAAA та A, чергування за сім'ями, кожні 250 мс ініціюється наступне з'єднання; перше успішне перемагає, решта скасовується. Невдаха або порожній запит однієї сім'ї не затримує іншу.

Переспрямовування типово до 5 переходів, підтримуються 301, 302, 303, 307, 308. Неемпотентні запити 303 та 301/302 перетворюються на `GET` з відкиданням тіла запиту, водночас видаляються поля, що описують це тіло; 307/308 зберігають метод і відтворюване тіло запиту, за неможливості відтворення повертається відповідь як є. Відносний `Location` збирається за RFC 3986; посилання лише на фрагмент, наприклад `#fragment`, зберігає поточний шлях та рядок запиту; перехід між джерелами видаляє поля `authorization`, `cookie`, `proxy-authorization` та застаріле `host`. При вичерпанні кількості переходів повертається `ReqError::TooManyRedirect`; встановлення `with_max_redirect` у 0 вимикає перехід і повертає відповідь `3xx` як є.

## Структура модулів

- `src/client.rs`: клієнт, конструктор, запити та відповіді, типовий клієнт і розподіл протоколу.
- `src/mid.rs`: міжпрограми `AsyncFn`, `Next`, `pipe`, `Middleware` та повторні спроби, тайм-аут, вставлення заголовків.
- `src/auth.rs`: розв'язування URL та 24-байтовий вбудований authority.
- `src/pool.rs`: пул вільних з'єднань із контролем за сайтом та загальним обсягом, гачок прибирання.
- `src/h1.rs`: сканування повідомлень HTTP/1.1, розв'язування заголовків, декодування за блоками та кодування запитів.
- `src/hpack.rs`: статична таблиця RFC 7541, канонічне кодування/декодування Хаффмана та динамічна таблиця 4 КБ.
- `src/h2.rs`: кодування/декодування кадрів RFC 9113, двостороннє керування пропускною здатністю, автомат фінітних станів потоку та вхідний пункт з'єднання.
- `src/error.rs`: уніфікований `ReqError`, прозоре переспрямовування помилок залежностей.
- `tests/client.rs`: кінцеві сценарії HTTP/1.1, HTTP/2, завантаження файлів, переспрямовування, JSON, міжпрограм, типового клієнта та TLS.
- `tests/h2.rs`: регресійні сценарії кодування/декодування HPACK, автомат фінітних станів кадрів, керування пропускною здатністю, скасування та пробудження.
- `tests/miri_mem.rs`: скасування, повтор спроби напівпакетів, скасування сотень потоків, повернення прибирання до нуля та аудит густини тисячі з'єднань.

## Тестування

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Імітаційна частина `tests/miri_mem.rs` виконується в Miri з Tree Borrows та суворим контролем джерела; реальна петлева частина на Linux і macOS встановлює тисячу з'єднань зі збереженням, виводить `ktls_cnt`, `user_tls_size`, `rss_delta_kb` та `kb_per_conn` і перевіряє, що кількість дескрипторів повернулася до початкового стану. На Linux з увімкненим `ktls` та завантаженим модулем `tls` ядра `ktls_cnt` має бути 1000, а `user_tls_size` — 0; інакше повертається до TLS на рівні користувача, при цьому обсяг на з'єднання нижчий за 2 КБ.
