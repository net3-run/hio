[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Потоково-локален HTTP клиент на hio.

Поставя URL и пул за съединения, HTTP/1.1 съобщения, HTTP/2 мултиплексиране, HPACK, DNS, TLS и JSON на един и същи слой, но всяка компонента е самостоятелна: всяко съединение принадлежи само на едно ядро, състоянието се управлява от `Rc`, `RefCell` и `Cell`, а горещите пътеки нямат нито заключвания, нито атомни операции.

Горните нива могат да пишат `get`, `post` и `.await` като при обикновени клиенти; долното ниво повторно използва едноядрени пулове за съединения и мултиплексирани съединения; посредниците се комбинират чрез `AsyncFn` от Rust 2024, цялата верига се моноформизира при компилация и не генерира `Box<dyn ...>`.

## Основни характеристики

- Едноядро без заключвания: пуловете за съединения, таблиците на потоците и прозорците на трафика са моделирани според собствеността на потока и не се споделят между ядра.
- Повторно използване на съединения: свободните съединения на HTTP/1.1 се възстановяват по сайтове и автоматично се връщат в пула след изпразване на `keep-alive` отговорите; съединенията на HTTP/2 остават постоянни по сайтове и се повторно използват.
- Автоматично договаряне на протокола: TLS предоставя `h2` и `http/1.1` според `AlpnPolicy`; след ръкостискане се избира мултиплексирано или съобщително съединение според `alpn_protocol`; при текстов режим може директно да се използва предварително знание за HTTP/2.
- Качване с нулево копиране: `.body_file(file, offset, len)` използва `send_file` при текстови или ядрено-делегираните съединения; при TLS в потребителско пространство автоматично се превключва към шифрирано четене и записване и никога не заобикаля защитата на записите.
- Получаване с нулево копиране: `chunk_managed` на HTTP/2 директно връща пуловите кадри-блокове; HTTP/1.1 копира част от прозореца за четене на съединението и веднага го връща.
- Моноформизирани посредници: `AsyncFn`, `Next`, `pipe` и `Middleware` образуват тръба без опаковане; повторните опити, изтичането на време и заглавието за удостоверяване се инлайнят при компилация.
- Строга защита на съобщенията: конфликтните `Content-Length`, съществуващият едновременно `Transfer-Encoding` и `Content-Length`, obs-fold и други рискове от контрабанда на заявки се отхвърлят.
- Незадължителен JSON: `sonic-rs` се включва само при активиране на функцията `json`; изданието по подразбиране няма JSON зависимост.

## Бърз старт

Следният пример съответства на `examples/req_basic.rs`; стартира keep-alive сървър върху детерминиран симулиран бекенд и последователно демонстрира посредник за повторни опити, посредник за заглавие за удостоверяване, потоково-локални `get`/`post` и `into_buf`.

```rust
//! HTTP/1.1 демонстрация, изпълнена върху детерминиран симулиран бекенд.
//!
//! Програма първо стартира keep-alive сървър в процеса и нарочно прекъсва първия отговор, за да има работа за посредника за повторни опити,
//! после изпраща заявки съответно чрез типизиран клиент и потоково-локални удобни функции.
//! Целият процес не докосва реални сокети, затова може незабавно да се изпълни на всякаква платформа.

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

/// Максимален брой байтове, които демонстративният сървър чете наведнъж.
const READ_CHUNK: usize = 4096;

/// Тялото на отговора, който сървърът връща след нормално установяване на съединението.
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

    // Първата заявка среща прекъснат отговор; посредникът за повторни опити отваря ново съединение и успява.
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

    // Посредникът за заглавия инжектира поле в обикновена заявка.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Удобният път използва потоково-локален клиент по подразбиране.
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

    // Конструкторът на посредник е обикновена стойност; този ред само демонстрира, че заглавен помощен обект може да се конструира без притежаване на клиент.
    let _mid = header_mid("x-example", "value");
  });
}

/// Продължава да чете допълнителни байтове и да ги записва в `buf`; при край на входа връща `false`.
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

/// Чете едно заглавие на заявка и връща дължината му.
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

/// Обслужва keep-alive заявки; първият отговор е нарочно прекъснат.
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

## Переключватели на функционалности

По подразбиране няма активирана нито една опционална зависимост.

- `json`: активира кодиране/декодиране с `sonic-rs`, добавя `.json_body()`, `Response::json()` и `DefaultResponse::json()`.
- `tls`: активира `hio_tls` и `rustls`, добавя HTTPS, ALPN договаряне и `ClientBuilder::with_tls_cfg`.
- `ktls`: върху `tls` делегира TLS слоя за записи на ядрото на Linux; след ръкостискане съединението не заема TLS състояние в потребителско пространство; ако ядрото не е заредило модулът `tls`, автоматично се превключва към потребителско пространство.

В зависимостите в `Cargo.toml` се включат според необходимостта, например едновременно JSON и TLS: `features = ["json", "tls"]`.

## Клиент

`ClientBuilder::new(driver)` приема драйвер; след изграждане се получава клонируем `Client`. Конирането просто увеличава броителя на референции с едно, всички дръчки споделят пула за съединения, анализатора и TLS конфигурацията.

Често използвани настройки:

- `with_timeout(Duration)`: срок по подразбиране за цялата заявка; `.timeout()` може да се прикрива по заявка.
- `with_pool_cfg(PoolCfg)`: горни граници за свободни съединения на сайт и глобални, както и време за живот на свободни.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` или `H2PriorKnowledge`.
- `with_default_header(name, value)`: инжектира се, когато заявката липсва това поле.
- `with_max_redirect(u32)`: по подразбиране 5; при стойност 0 пренасоциите не се следват.
- `with_resolver(Resolver)`: заменя DNS анализатора по подразбиране.
- `with_clock(Rc<dyn Clock>)`: замяна на часовника за временни отметки на свободни; в детерминирани тестове се подава симулиран драйвер.
- `with_tls_cfg(ClientConfig)`: използва rustls конфигурация, изградена от повикващия; при изграждане все пак се прикриват `alpn_protocols` и се активира извличане на ключове за трафик.
- `with_root_cert(der)`: добавя DER якор на доверие към конфигурацията по подразбиране.

Множеството коренови сертификати в TLS конфигурацията по подразбиране е празно; за HTTPS трябва явно да се предостави якор на доверие или пълна конфигурация, в противен случай ръкостискането ще се провали поради невъзможност за верификация на сертификата на сървъра.

```rust
// system_root_li() чете платформеното хранилище за сертификати и връща списък CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Може да се повика само .with_root_cert(der) за добавяне на единичен якор на доверие.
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

`Client` предоставя `get`, `post`, `put`, `delete`, `head` и `request(method, url)`. Методите на `RequestBuilder` са верижни:

- `header(name, value)`: добавя поле, името се нормализира в малки букви.
- `body_buf(impl IoBuf)`: копира видимия префикс като тяло в памет.
- `body_local(LocalBuf)`: предава директно тялото в паметта без допълнително копиране.
- `body_file(file, offset, len)`: използва файлов интервал като тяло на заявката.
- `timeout(Duration)`: прикрива срока за текущата заявка.
- `json_body(&T)`: сериализира в JSON тяло и настройва типа на съдържанието.
- `send()`: изпраща през тръбата по подразбиране.
- `send_with(mid)`: добавя допълнителен слой посредник извън `Client::execute`.
- `into_request()`: само анализира URL и връща `Request`, удобно за персонализирани комбинации на услуги.

`Response` излагва:

- `status()`: `StatusCode` със `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` и `is_informational()`.
- `header(name)`: намира първото поле по име, без чувствителност към регистъра.
- `header_li()`: връща преглед на всички полета в линейен ред.
- `chunk_managed()`: връща следващия `LocalBuf` фрагмент; при край връща `None`.
- `into_buf()`: агрегира останалото тяло на отговора в един `LocalBuf`.
- `json::<T>()`: декодира останалото тяло на отговора като JSON.

Типовете за тяло на заявка и код на състояние са съответно `Body`, `Method`, `StatusCode` и `HeaderPair`; `Method::custom` валидира персонализирани методи по синтакса на token от RFC 9110.

## Посредници

Посредниците се базират на `AsyncFn`: услугата е произволен `AsyncFn(Request) -> Result<Response>`, посредникът е `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` комбинира двете, `Middleware` допълнително опакова комбинирания резултат, цялата верига няма динамична диспетчеризация.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Посредници, изискващи съхраняване на конфигурация, се реализират с `Mid`: методът му `run` приема вътрешната услуга като генеричен параметър, така че помощните функции нямат нужда да именува конкретния тип услуга и остават напълно моноформизирани.

- `retry_mid(RetryCfg)`: повтаря само идемпотентни методи; по подразбиране повтаря два пъти. `RetryCfg` поддържа `with_max_retry`, `with_delay`, `with_backoff` и `with_retry_if`; вграденото решение обхваща `UnexpectedEof`, презареждане на съединение, счупена тръба и изтичане на време. Заявки с тяло, което не може да се повторно изпрати (като отворен файл), не се повтарят.
- `timeout_mid(Duration)`: срок за единичен опит; при изтичане се връща `ReqError::Timeout`.
- `header_mid(name, value)`: инжектира се, когато липсва полето.
- `bearer_auth_mid(token)`: инжектира `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` приема първоначален `AsyncFn` посредник, `Middleware::with_mid` приема конструктор `Mid`; двата могат да се комбинират верижно наред.

## Потоково-локален клиент по подразбиране

`install_default_client(client)` инсталира конкретен клиент в текущия поток; `clear_default_client()` го изтрива. После могат директно да се повикат свободни функции, без явно притежаване на клиент:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Свободните функции включват `get`, `post`, `put`, `delete`, `head` и `request(method, url)`, връщат `DefaultRequestBuilder`; след изпращане се получава `DefaultResponse`. Слотът по подразбиране се пази с `thread_local! { LazyCell<RefCell<Option<...>>> }` и не се разпределя, докато не се използва.

Този удобен път изисква изтриване на конкретния тип драйвер, така че всяко повикване опакова един местен future; типизираният `Client` и цялата тръба на посредниците остават без опаковане. При липса на инсталиран клиент изпращането връща `ReqError::NoDefaultClient`.

## Повторно използване на съединения и договаряне на протокол

Съединенията на HTTP/1.1 се поставят в `ConnPool` по сайтове. Когато тялото на отговора е напълно изпразнено и `keep-alive` е валиден, наемът се връща в пула чрез `mark_reusable`; съединения, намерено отхвърлени, с грешка в протокола или с изтекъл срок, се затварят директно. Хукът за възстановяване с честота 1 Hz в изпълнителя почиства остарелите свободни съединения; `Client::idle_conn_cnt()`, `idle_site_cnt()` позволяват наблюдение на състоянието на пула.

Съединенията на HTTP/2 се съхраняват в едноядрено отображение по сайтове; множество заявки върху едно и също съединение всяка държат собствен `H2Stream`. След получаване на `GOAWAY`, неуспешен пренос или затваряне, следващото търсене премахва съединението и при нужда създава ново; отображението има лимит на брой сайтове, при надхвърляне първо се изключват недостъпните съединения.

При избор на протокол:

- Текстов режим с `H2PriorKnowledge`: директно се разделя `TcpStream` и се изпраща предварително знание за HTTP/2.
- Текстов режим с друга стратегия: използва се HTTP/1.1.
- TLS: след ръкостискане се чете ALPN; ако се договори `h2`, TLS потокът се разделя и се преминава към HTTP/2, в противен случай се използва HTTP/1.1.

Когато хостът в URL е IPv4 или IPv6 литерал, се свързва директно без DNS запитване; останалите хостовете се обработват според Happy Eyeballs v2 от RFC 8305: паралелно запитване на AAAA и A, застъпващо сортиране по семейства, всяки 250 милисекунди се инициализира следващото съединение; първото успешно печели и останалите опити се отменят. Неуспешно или празно запитване на едно семейство не забавя другото.

Пренасоциите по подразбиране са максимум 5 скока; поддържат се 301, 302, 303, 307, 308. Неидемпотентни заявки при 303 и 301/302 се превръщат в `GET` и тялото на заявката се изхвърля, едновременно се изтриват полетата, описващи тялото; 307/308 запазват метода и възпроизводимото тяло, при невъзможност за повторно предаване се връща отговорът без промени. Относителният `Location` се обединява според RFC 3986; препратки, съдържащи само фрагмент като `#fragment`, запазват текущия път и запитващата верига; пренасочване между различни източници изтрива `authorization`, `cookie`, `proxy-authorization` и старото поле `host`. При изчерпване на скока се връща `ReqError::TooManyRedirect`; при `with_max_redirect` = 0 не се следват и директно се връща `3xx` отговор.

## Структура на модулите

- `src/client.rs`: клиент, изграждащ, заявки и отговори, клиент по подразбиране и диспетacherизация на протоколи.
- `src/mid.rs`: `AsyncFn` посредници, `Next`, `pipe`, `Middleware` и повторни опити, изтичане на време, инжектиране на заглавия.
- `src/auth.rs`: анализ на URL и 24-байтно вътрешно authority.
- `src/pool.rs`: пул за свободни съединения с контрол по сайтове и общо количество, както и хук за възстановяване.
- `src/h1.rs`: сканиране на HTTP/1.1 съобщения, анализ на заглавия, декодиране на блокове и кодиране на заявки.
- `src/hpack.rs`: статична таблица от RFC 7541, стандартно Huffman кодиране и декодиране и 4 KB динамична таблица.
- `src/h2.rs`: кодиране и декодиране на кадри по RFC 9113, двунаправлено управление на трафика, автомат на състояния на потоци и вход за съединение.
- `src/error.rs`: обобщен `ReqError` с прозрачно препращане на грешки от зависимости.
- `tests/client.rs`: край-до-край тестове за HTTP/1.1, HTTP/2, качване на файлове, пренасочване, JSON, посредници, клиент по подразбиране и TLS.
- `tests/h2.rs`: регресионни тестове за HPACK кодиране и декодиране, автомат на кадри, управление на трафика, отмяна и събуждане.
- `tests/miri_mem.rs`: отмяна, повторно опитване на частични кадри, отмяна на сто потока, нулиране на възстановяване и одит на плътност на хиляда съединения.

## Тестове

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Симулираната част на `tests/miri_mem.rs` се изпълнява под Tree Borrows и строгата проверка на източника на Miri; реалната част за обратна връзка създава хиляда keep-alive съединения на Linux и macOS, изпечатва `ktls_cnt`, `user_tls_size`, `rss_delta_kb` и `kb_per_conn` и проверява, че броят на дескрипторите се връща към началната точка. На Linux с активиран `ktls` и зареден модул `tls` в ядрото, `ktls_cnt` трябва да е 1000, `user_tls_size` — 0; в противен случай се превключва към потребителска TLS с заема под 2 KB на съединение.
