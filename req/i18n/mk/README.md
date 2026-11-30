[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

Нишко-локален HTTP клиент на hio.

Тоа ги држи URL, базата на врски, HTTP/1.1 пораки, HTTP/2 мултиплексирање, HPACK, DNS, TLS и JSON во ист слој, но секој дел е меѓусебно независен: секоја врска припаѓа само на едно јадро, состојбата се управува преку `Rc`, `RefCell`, `Cell`, а горешите патишта немаат бравови ниту атомски операции.

Горниот слој може да пишува `get`, `post` и `.await` како секојдневен клиент, додека долниот слој продолжува да ги користи јадро-локалните бази на врски и мултиплексирани врски; посредниците се комбинираат преку `AsyncFn` од Rust 2024, целиот ланец се монотипизира во фаза на компајлирање, без да создава `Box<dyn ...>`.

## Клучни карактеристики

- Јадро-локално, без бравови: базата на врски, табелата на потоци и прозорците за сообраќај се моделирани според сопственоста на нишката и не се споделуваат меѓу јадра.
- Повторно користење на врски: HTTP/1.1 неделните врски се собираат по сајт, одговорот со `keep-alive` по целосно испразнување се враќа автоматски во базата; HTTP/2 врските остануваат резидентни по сајт и се повторно користат.
- Автоматско преговарање на протокол: TLS преку `AlpnPolicy` нуди `h2` и `http/1.1`, по handshake според `alpn_protocol` се избира мултиплексирање или порака-поврзана врска; во plaintext директно може да се користи HTTP/2 пред-знаење.
- Нула-копирање крчење: `.body_file(file, offset, len)` на plaintext или kernel-offloaded врска го користи `send_file`; на user-space TLS автоматски се враќа на шифрирано читање/запишување, никогаш не заобиколувајќи ја заштита на записи.
- Нула-копирање прием: `chunk_managed` од HTTP/2 директно враќа пулирани кадар-блокови; HTTP/1.1 од прозорецот за читање на врската копира еден примерок и веднаш го враќа прозорецот.
- Монотипизирани посредници: `AsyncFn`, `Next`, `pipe` и `Middleware` формираат нула-пакување цевка, повторување, истекување и автентикациони заглавја се инлајнираат во фаза на компајлирање.
- Строга заштита на пораки: конфликти на `Content-Length`, едновремено постојење на `Transfer-Encoding` и `Content-Length`, obs-fold и слични ризици од проследување на барања се отфрлаат.
- Опционален JSON: `sonic-rs` се воведува само кога е вклучена функцијата `json`; подразбираното собирање нема JSON зависност.

## Брз почеток

Следниот пример одговара на `examples/req_basic.rs`, стартува keep-alive сервер на детерминистички симулиран позадински слој и последователно ги покажува посредникот за повторување, посредникот за заглавја за автентикација, нишко-локален `get`/`post` и `into_buf`.

```rust
//! HTTP/1.1 демонстрација која работи на детерминистички симулиран позадински слој.
//!
//! Програмот прво стартува keep-alive сервер во процесот, намерно го скратува првиот одговор за да даде работа на посредникот за повторување,
//! потоа преку типизиран клиент и нишко-локални удобно-функции испраќа барања.
//! Целиот процес не допира вистински сокови, па затоа на било која платформа може веднаш да заврши.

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

/// Максимален број на бајти што демонстрацискиот сервер ги чита во една операција.
const READ_CHUNK: usize = 4096;

/// Тело на одговорот што серверот го враќа кога врската е нормална.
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

    // Првото барање се соочува со скратен одговор, посредникот за повторување отвора нова врска и успешно завршува.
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

    // Посредникот за заглавја вметнува едно поле во обично барање.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Удобниот пат користи нишко-локален подразбиран клиент.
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

    // Конструкторот на посредник е обична вредност; овој ред само покажува дека може да се изгради заглавен помошен вредност без држење клиент.
    let _mid = header_mid("x-example", "value");
  });
}

/// Продолжува да чита повеќе бајти во `buf`, враќа `false` кога крајот на влезот е достигнат.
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

/// Чита едно заглавно поле на барање и го враќа неговата должина.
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

/// Сервисира keep-alive барања; првиот одговор е намерно скратен.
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

## Прекинувачи за функции

По подразбирање нема вклучени опционални зависности.

- `json`: вклучува кодирање/декодирање преку `sonic-rs`, додава `.json_body()`, `Response::json()` и `DefaultResponse::json()`.
- `tls`: вклучува `hio_tls` и `rustls`, додава HTTPS, ALPN преговарање и `ClientBuilder::with_tls_cfg`.
- `ktls`: над `tls` го предава TLS записниот слој на Linux јадрото, по handshake врската повеќе не зазема user-space TLS состојба; кога јадрото нема зареден `tls` модул, автоматски се враќа во user-space.

Во зависностите во `Cargo.toml` ги вклучуваат според потреба, на пр. истовремено JSON и TLS: `features = ["json", "tls"]`.

## Клиент

`ClientBuilder::new(driver)` прима驱动, по собирање дава клонируем `Client`. Клионирањето само го зголемува броењето на референции за еднаш, сите рачки ги делат базата на врски, парсерот и TLS конфигурацијата.

Честа конфигурација:

- `with_timeout(Duration)`: подразбиран рок за целото барање, `.timeout()` може да го покрие по барање.
- `with_pool_cfg(PoolCfg)`: лимит на неделни врски по сајт и глобално, време за опстанок на неделни врски.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` или `H2PriorKnowledge`.
- `with_default_header(name, value)`: се вметнува кога барањето нема тоа поле.
- `with_max_redirect(u32)`: по подразбирање 5; поставено на 0 нема пратени преусмерувања.
- `with_resolver(Resolver)`: го заменува подразбираниот DNS резолвер.
- `with_clock(Rc<dyn Clock>)`: го заменува часовникот што се користи за неделни временски печати, во детерминистички тестови се внесува симулиран驱动.
- `with_tls_cfg(ClientConfig)`: користи rustls конфигурација изградена од повикувачот; при собирање сепак се надградува `alpn_protocols` и се вклучува извлекување на сообраќајни клучеви.
- `with_root_cert(der)`: додава еден DER анкер на доверба во подразбираната конфигурација.

Подразбираната TLS конфигурација има празен сет на корен-сертификати, HTTPS мора експлицитно да обезбеди анкер на доверба или целосна конфигурација, инаку handshake ќе не успеа бидејќи не може да се верификува сертификатот на серверот.

```rust
// system_root_li() чита платформен сертификатски склад, враќа листа на CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Може и само да се повика .with_root_cert(der) за да се додаде еден анкер на доверба.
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

`Client` нуди `get`, `post`, `put`, `delete`, `head` и `request(method, url)`. Методите на `RequestBuilder` се сите ланци:

- `header(name, value)`: додава поле, името се унифицира во мали букви.
- `body_buf(impl IoBuf)`: копира видливиот преден дел како мемориско тело.
- `body_local(LocalBuf)`: директно предава мемориско тело, без понатамошно копирање.
- `body_file(file, offset, len)`: користи датотечен интервал како тело на барањето.
- `timeout(Duration)`: го покрива роковите за ова барање.
- `json_body(&T)`: сериализира во JSON тело и го поставува типот на содржина.
- `send()`: испраќа преку подразбираната цевка.
- `send_with(mid)`: вие еден додатен посреднички слој надвор од `Client::execute`.
- `into_request()`: само го парсира URL и враќа `Request`, за полесно комбинирање на прилагодени сервиси.

`Response` нуди:

- `status()`: `StatusCode`, со `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` и `is_informational()`.
- `header(name)`: бара прво поле според име, без разлика на големи/мали букви.
- `header_li()`: враќа поглед на сите полиња во редослед на линијата.
- `chunk_managed()`: враќа следниот `LocalBuf` парче, крајот враќа `None`.
- `into_buf()`: го агрегира преостанатото тело на одговорот во еден `LocalBuf`.
- `json::<T>()`: го декодира преостанатото тело на одговорот во JSON.

Типовите за тело на барање и статус код се `Body`, `Method`, `StatusCode` и `HeaderPair`; `Method::custom` ги проверува прилагодените методи според token синтаксата од RFC 9110.

## Посредници

Посредниците се базирани на `AsyncFn`: сервисот е било кој `AsyncFn(Request) -> Result<Response>`, посредникот е `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` ги комбинира двете, `Middleware` го продолжува пакувањето на комбинираниот резултат, целиот ланец нема динамичка диспација.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Посредниците што бараат чување конфигурација се имплементираат преку `Mid`: неговата `run` метод го става внатрешниот сервис како генерички параметар, така што помошните функции не мора да го именуваат конкретниот сервис тип, сепак целосно монотипизирани.

- `retry_mid(RetryCfg)`: повторно обидува само идемпотентни методи; по подразбирање повторно обидува двапати. `RetryCfg` поддржува `with_max_retry`, `with_delay`, `with_backoff` и `with_retry_if`, вграденото одлучување ги покрива `UnexpectedEof`, ресет на врска, скршен цевка и истекување. Барања со непреодувачко тело на одговор (како отворена датотека) не се повторно пробуваат.
- `timeout_mid(Duration)`: рок за поединечно обидување, при истекување враќа `ReqError::Timeout`.
- `header_mid(name, value)`: се вметнува кога тоа поле е отсустно.
- `bearer_auth_mid(token)`: вметнува `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` поврзува оригинален `AsyncFn` посредник, `Middleware::with_mid` поврзува `Mid` конструктор, двете може наизменичко да се комбинираат во ланец.

## Нишко-локален подразбиран клиент

`install_default_client(client)` инсталира конкретен клиент во тековната нишка, `clear_default_client()` го брише. Потоа директно може да се повикаат слободни функции, без да се држи експлицитно клиент:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Слободните функции вклучуваат `get`, `post`, `put`, `delete`, `head` и `request(method, url)`, враќаат `DefaultRequestBuilder`, по испраќање даваат `DefaultResponse`. Подразбираното место се чува со `thread_local! { LazyCell<RefCell<Option<...>>> }`, кога не се користи не се алокира.

Овој удобно пат бара бришење на конкретниот тип на驱动, па секој повик пакува локален future; типизирано `Client` и целиот посреднички ланец остануваат нула-пакување. При испраќање без инсталиран клиент се враќа `ReqError::NoDefaultClient`.

## Повторно користење на врски и преговарање на протокол

HTTP/1.1 врските се ставаат во `ConnPool` по сајт. Кога телото на одговорот е целосно испразнето и `keep-alive` е валидно, наемот се враќа во базата преку `mark_reusable`; врските што се фрлени претходно, со протоколска грешка или истечен рок се затвораат директно. 1 Hz прибрајка хук на извршувањето ги чисти истечените неделни врски, `Client::idle_conn_cnt()`, `idle_site_cnt()` овозможуваат набљудување на состојбата на базата.

HTTP/2 врските се чуваат по сајт во јадро-локална мапа, повеќето барања на иста врска држат поединечни `H2Stream`. Кога врската прима `GOAWAY`, транспортна грешка или е затворена, следното пребарување ја отстранува и создава нова по потреба; мапата има лимит по сајт, над него прво се отстрануваат недостапните врски.

При избор на протокол:

- Plaintight со `H2PriorKnowledge`: директно се дели `TcpStream`, испраќа HTTP/2 пред-знаење.
- Plaintight со друга политика: се користи HTTP/1.1.
- TLS: по handshake се чита ALPN; ако е преговорено `h2`, TLS стримот се дели и влегува во HTTP/2, инаку се користи HTTP/1.1.

Кога хостот на URL е IPv4 или IPv6 литерал, директно се поврзува, не се иницира DNS прашување; други хости се третираат според RFC 8305 Happy Eyeballs v2: паралелни прашувања AAAA и A, наизменично поредени по фамилија, секој 250 милисекунди се иницира следна врска, првиот успешен ги поништува останатите обиди. Грешка или празен одговор од една фамилија не го задржува другата.

Преусмерувањето по подразбирање е најмногу 5 скока, поддржани се 301, 302, 303, 307, 308. 303 и 301/302 неидемпотентни барања се преведуваат во `GET` и се одбива телото на барањето, истовремено се бришат полјата што го опишуваат телото; 307/308 го задржуваат методот и препродуктивното тело на барањето, кога не може да се препродуцира одговорот се враќа непроменет. Релативните `Location` се спојуваат според RFC 3986, `#fragment` како само-фрагмент-референца ги задржува тековниот пат и претрага, меѓу-изворско пресокотражување го брише `authorization`, `cookie`, `proxy-authorization` и старото `host` поле. Кога скоковите ќе се истечат се враќа `ReqError::TooManyRedirect`; поставувајќи `with_max_redirect` на 0 нема пратени преусмерувања, директно се враќа `3xx` одговор.

## Модуларна структура

- `src/client.rs`: клиент, конструктор, барања и одговори, подразбиран клиент и дистрибуција на протоколи.
- `src/mid.rs`: `AsyncFn` посредници, `Next`, `pipe`, `Middleware` и повторување, истекување, вметнување заглавја.
- `src/auth.rs`: парсирање на URL и 24-бајтен inline авторитет.
- `src/pool.rs`: база на неделни врски со контрола по сајт и вкупна количина и прибирачки хукови.
- `src/h1.rs`: скенирање на HTTP/1.1 пораки, парсирање заглавја, декодирање на парчиња и кодирање на барања.
- `src/hpack.rs`: статичка табела од RFC 7541, стандардно Huffman кодирање/декодирање и 4 KB динамичка табела.
- `src/h2.rs`: RFC 9113 кадар кодирање/декодирање, двунасочна контрола на сообраќај, појдовна машина на плинот и влезна точка на врска.
- `src/error.rs`: унифициран `ReqError`, грешки од зависности се проѕирно проследени.
- `tests/client.rs`: крај-до-крај случаи за HTTP/1.1, HTTP/2, крчење датотеки, преусмерувања, JSON, посредници, подразбиран клиент и TLS.
- `tests/h2.rs`: регресиони случаи за HPACK кодирање/декодирање, појдовна машина на кадар, контрола на сообраќај, откажување и будење.
- `tests/miri_mem.rs`: откажување, повторување на полу-пакување, откажување на сто плин, нулирање на прибирање и ревизија на густинa на илјадници врски.

## Тестирање

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Симулаторскиот дел од `tests/miri_mem.rs` работи под Tree Borrows и строг проверка на потекло на Miri; вистинскиот loopback дел на Linux и macOS создава илјада keep-alive врски, печата `ktls_cnt`, `user_tls_size`, `rss_delta_kb` и `kb_per_conn`, и проверува дека бројот на дескриптори се вратил на почетната точка. На Linux со вклучен `ktls` и зареден `tls` модул во јадрото, `ktls_cnt` треба да биде 1000, `user_tls_size` треба да биде 0; инаку се враќа во user-space TLS, заземање по врска под 2 KB.
