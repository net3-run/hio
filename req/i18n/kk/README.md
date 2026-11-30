[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio-ның жіпке жергілікті HTTP клиенті.

Ол URL мен байланыс пулын, HTTP/1.1 хабарламасын, HTTP/2 мультиплексіні, HPACK-ты, DNS-ті, TLS-ті және JSON-ды бір қабатқа береді, бірақ әр құрамдас бөлік бір-біріне тәуелсіз: әр байланыс бір ғана ядроға тиесілі, күйін `Rc`, `RefCell`, `Cell` басқарады, ыстық жолда құспа мен атомдық амалдар жоқ.

Жоғарғы қабат әдеттегі клиенттер сияқты `get`, `post` және `.await` жазуға мүмкіндік береді, төменгі қабат әлі де бір ядролы байланыс пулын және мультиплекс байланыстарды қайта пайдаланады; ортақтар Rust 2024-тің `AsyncFn` арқылы құбылымы жасалады, бүкіл тізбек жинақ кезінде моноформалы етіледі, `Box<dyn ...>` тудырмайды.

## Негізгі ерекшеліктер

- Бір ядролы, құспасыз: байланыс пулы, ағын кестесі, трафик терезесі жіп меншігі бойынша модельденеді, ядролар арасында бөлістірмейді.
- Байланысты қайта пайдалану: HTTP/1.1 бос байланыстар сайт бойынша қайта жиналады, `keep-alive` жауабы толығымен оқылғаннан кейін автоматты түрде пулға оралады; HTTP/2 байланыстары сайт бойынша тұрақты сақталады және қайта пайдаланылады.
- Протоколдың автоматты келісімі: TLS `AlpnPolicy` бойынша `h2` мен `http/1.1` ұсынады, қол алысу соңында `alpn_protocol` бойынша мультиплекс немесе хабарлама байланысы таңдалады; ашық мәтінде HTTP/2 алдын ала білімін тікелей қолдануға болады.
- Нөл көшірулі жүктеу: `.body_file(file, offset, len)` ашық мәтін немесе ядро тастап жіберілген байланыста `send_file` арқылы жүреді; пайдаланушы деңгейіндегі TLS-та автоматты түрде шифрланған оқу/жазуға ауысады, ешқашан жазба қорғанысын айналып өтпеу.
- Нөл көшірулі қабылдау: HTTP/2-нің `chunk_managed` пулдаған кадр бөліктерін тікелей қайтарады; HTTP/1.1 байланыстан оқу терезесінен бір көшірмені жасап, соңында терезені дереу қайтарады.
- Моноформалы ортақтар: `AsyncFn`, `Next`, `pipe` және `Middleware` нөл қораптаулы құбыр құрайды, қайталау, мерзімнің өтуі және авторизация басқа ерігі жинақ кезінде инлайндалады.
- Қатты хабарлама қорғанысы: қақтығысушы `Content-Length`, `Transfer-Encoding` және `Content-Length` бір мезгілде болуы, obs-fold секілді сұрақ жасыру қаупі барлық жағдайда қабылданбайды.
- Таңдаулы JSON: тек `json` мүмкіндігі қосылғанда ғана `sonic-rs` енгізіледі, әдіскер жинақтауда JSON тәуелділігі жоқ.

## Жылдам бастау

Төмендегі мысал `examples/req_basic.rs` сәйкес, анықтамалық модельді артқы жақта keep-alive қызметкерін іске қосып, ретімен қайталау ортағын, авторизация басқа ерігі ортағын, жіпке жергілікті `get`/`post` және `into_buf` көрсетеді.

```rust
//! Анықтамалық модельді артқы жақта жүретін HTTP/1.1 демонстрациясы。
//!
//! Бағдарлама алдымен процестің ішінде keep-alive қызметкерін іске қосып, алғашқы жауапты арнайы қысқартып, қайталау ортағының ісі болсын，
//! соңында типтелген клиент пен жіпке жергілікті ыңғайлы функция арқылы сұрақтар жібереді。
//! Бүкіл процесте нақты сокеттерге қол тимейді, сондықтан кез келген платформада дереу орындалады。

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

/// Демонстрациялық қызметкердің бір ретте оқитын максималды байт саны.
const READ_CHUNK: usize = 4096;

/// Байланыс қалыпты болғаннан кейін қызметкер қайтаратын жауап денесі.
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

    // Алғашқы сұрақ қысқартылған жауапқа тап болып, қайталау ортағы жаңа байланыс ашып сәтті орындайды.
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

    // Басқа ерігі ортағыы қалыпты сұраққа бір өрісті енгізеді.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Ыңғайлы жол жіпке жергілікті әдіскер клиентті пайдаланады.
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

    // Ортағының конструкторы жай ғана мәндік; бұл жол тек клиент ұстамай-ақ басқа ерігі көмектесу мәнін құруды ғана көрсетеді.
    let _mid = header_mid("x-example", "value");
  });
}

/// Тағы да байттарды оқып `buf`-қа жазады, кіріс аяқталғанда `false` қайтарады.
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

/// Бір сұрақ басқа ерігін оқып, оның ұзындығын қайтарады.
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

/// Keep-alive сұрақтарын қызмет көрсетеді; алғашқы жауап арнайы қысқартылады.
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

## Мүмкіндіктер қоспа

Әдіскер жағдайда ешбір таңдаулы тәуелділік қосылмайды.

- `json`: `sonic-rs` кодтау/декодтауды қосады, `.json_body()`, `Response::json()` және `DefaultResponse::json()` қосылады.
- `tls`: `hio_tls` және `rustls` қосылады, HTTPS, ALPN келісімі және `ClientBuilder::with_tls_cfg` қосылады.
- `ktls`: `tls` үстінде TLS жазба қабатын Linux ядросына береді, қол алысу соңында байланыс пайдаланушы деңгейіндегі TLS күйін босатып қоймайды; ядро `tls` модулін жүктемегенде пайдаланушы деңгейіне автоматты түрде қайтады.

`Cargo.toml`-дағы тәуелділіктерден қажеттісін қосыңыз, мысалы JSON мен TLS-ті бір мезгілде қосқыңыз: `features = ["json", "tls"]`.

## Клиент

`ClientBuilder::new(driver)` бір драйверді қабылдайды, құрылғаннан кейін клондауға болатын `Client` алынады. Клондау тек бір рет сілтеме санағышын арттырады, барлық құлыстар байланыс пулын, талдаушыны және TLS конфигурациясын бөліседі.

Жиі қолданылатын конфигурация:

- `with_timeout(Duration)`: бүкіл сұрақтың әдіскер мерзімі, `.timeout()` сұрақ бойынша өзгертуге болады.
- `with_pool_cfg(PoolCfg)`：әр сайт пен жалпы бос байланыстар ең жоғары саны, бос өмір сүру уақыты。
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` немесе `H2PriorKnowledge`.
- `with_default_header(name, value)`: сұрақта бұл өріс болмаса енгізіледі.
- `with_max_redirect(u32)`: әдіскер 5; 0 деп қойылса, қайта бағыттауды баспау.
- `with_resolver(Resolver)`: әдіскер DNS талдаушыны алмастыру.
- `with_clock(Rc<dyn Clock>)`: бос уақыт белгісін пайдаланатын сағатты алмастыру, анықтамалық тесттерде модельді драйвер беру.
- `with_tls_cfg(ClientConfig)`: шақырушы құрған rustls конфигурациясын пайдалану; құрастырғанда да `alpn_protocols` жазып шығуы және трафик кілтін алуын қосылуы.
- `with_root_cert(der)`: әдіскер конфигурацияға бір DER сенімді кілтін қосу.

Әдіскер TLS конфигурациясының түбір сертификаттары жиі бос, HTTPS-те сенімді кілт немесе толық конфигурацияны нақты көрсету міндетті, әйтпесе қол алысу қызметкер сертификатын растай алмау себебінен сәтсіз болады.

```rust
// system_root_li() платформа сертификаттар қоймасын оқиды, CertificateDer тізімін қайтарады.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) ғана шақырып, бір сенімді кілтті қосуға да болады.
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

`Client` `get`, `post`, `put`, `delete`, `head` және `request(method, url)` ұсынады. `RequestBuilder` әдістерінің бәрі тізбекті:

- `header(name, value)`: өрісті қосады, аты біркелкі кіші әріпке айналады.
- `body_buf(impl IoBuf)`: көрінетін алдыңғы бөлікті жады денесіне көшіреді.
- `body_local(LocalBuf)`: жады денесін тікелей береді, көшірме жасамайды.
- `body_file(file, offset, len)`: файл аралығын сұрақ денесі ретінде қолданады.
- `timeout(Duration)`: бұл сұрақтың мерзімін өзгертеді.
- `json_body(&T)`: JSON денесіне тізбектендіріп, контент түрін орнатады.
- `send()`: әдіскер құбыр арқылы жібереді.
- `send_with(mid)`: `Client::execute` сыртына тағы бір ортақ қабатын орайды.
- `into_request()`: тек URL-ді талдап `Request` қайтарады, қалыптастырылған қызметтерді біріктіруге ыңғайлы.

`Response` ашады:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` және `is_informational()` бар.
- `header(name)`: аты бойынша алғашқы өрісті іздейді, регистрге көз қылмайды.
- `header_li()`: сызба ретімен барлық өрістердің көрінбесін қайтарады.
- `chunk_managed()`: келесі `LocalBuf` бөлігін қайтарады, аяқталғанда `None` қайтарады.
- `into_buf()`: қалған жауап денесін бір `LocalBuf`-қа жинайды.
- `json::<T>()`: қалған жауап денесін JSON-ға декодтауы.

Сұрақ денесі мен күй коды типтері сәйкесінше `Body`, `Method`, `StatusCode` және `HeaderPair`; `Method::custom` RFC 9110-дің token синтаксисі бойынша бейнеміс әдістерді тексереді.

## Ортақтар

Ортақтар `AsyncFn` негізінде: қызмет кез келген `AsyncFn(Request) -> Result<Response>`, ортақ `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` екеуін біріктіреді, `Middleware` біріктіру нәтижесін одан әрі орайды, бүкіл тізбекте динамикалық тарату жоқ.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Конфигурацияны сақтау қажетті ортақтар `Mid` арқылы жүзеге асады: оның `run` әдісі ішкі қызметті жалпы параметр ретінде алады, сондықтан көмектесу функциялары нақты қызмет типін атауы міндетті емес, әлі де толық моноформалы етіледі.

- `retry_mid(RetryCfg)`: тек идемпотенттік әдістерді қайталайды; әдіскер екі рет қайталау. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` және `with_retry_if` қолдайды, ішкі шешім `UnexpectedEof`, байланысты қайта орну, үзілген құбыр және мерзім өтуін қамтиды. Жауап денесін қайта ойнауға болмайтын сұрақтар (мысалы, ашық файл) қайталанбайды.
- `timeout_mid(Duration)`: бір реттік талпыну мерзімі, мерзім өтсе `ReqError::Timeout` қайтарады.
- `header_mid(name, value)`: бұл өріс болмаса енгізеді.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` енгізеді.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` бастапқы `AsyncFn` ортағын қосады, `Middleware::with_mid` `Mid` конструкторын қосады, екеуі бір-біріне ауысып тізбекті біріктіруге болады.

## Жіпке жергілікті әдіскер клиент

`install_default_client(client)` нақты клиентті ағымдағы жіпке орнатады, `clear_default_client()` тазалайды. Одан кейін бос функцияларды тікелей шақыруға болады, клиентті аяққала ұстау міндетті емес:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Бос функциялар `get`, `post`, `put`, `delete`, `head` және `request(method, url)` қамтиды, `DefaultRequestBuilder` қайтарады, жіберілген соң `DefaultResponse` алынады. Әдіскер ұяшық `thread_local! { LazyCell<RefCell<Option<...>>> }` арқылы сақталады, пайдаланбағанда бөлінбейді.

Бұл ыңғайлы жол нақты драйвер типін жасыруы керек, сондықтан әр шақыруда бір жергілікті future қорақтауы; типтелген `Client` және бүкіл ортақ құбыры нөл қораптауы сақталады. Клиент орналмаса, жіберу `ReqError::NoDefaultClient` қайтарады.

## Байланысты қайта пайдалану және протокол келісімі

HTTP/1.1 байланыстар сайт бойынша `ConnPool`-ға қойылады. Жауап денесі толығымен оқылған және `keep-alive` күшінде болғанда, жалғау `mark_reusable` арқылы пулға оралады; алдын ала тасталған, протокол қатесі немесе мерзім өткен байланыстар тікелей жабылады. Әрсімдегі 1 Hz жинау хукиі мерзімі өткен бос байланыстарды тазалайды, `Client::idle_conn_cnt()`, `idle_site_cnt()` пул күйін бақылауға мүмкіндік береді.

HTTP/2 байланыстар сайт бойынша бір ядролы сәйкестікте сақталады, бір байланыстағы бірнеше сұрақтар әрқайсысы тәуелсіз `H2Stream` ұстайды. Байланыс `GOAWAY` алған, жіберу сәтсіз болған немесе жабылғаннан кейін, келесі іздеу оны алмастырып, қажеттілік бойынша жаңасын жасайды; сәйкестікте сайт шектері бар, шектен шыққанда алдымен қолданбасыз байланыстар тасталады.

Протоколды таңдау кезінде:

- Ашық мәтін + `H2PriorKnowledge`: `TcpStream`-ді тікелей бөліп, HTTP/2 алдын ала білімін жібереді.
- Ашық мәтін + басқа саясат: HTTP/1.1 пайдаланылады.
- TLS: қол алысу соңында ALPN оқиды; `h2` келісінді болса TLS ағынын бөліп HTTP/2-ге өтеді, әйтпесе HTTP/1.1 пайдаланады.

URL қожайыны IPv4 немесе IPv6 мәтіндік болса, тікелей қосылады, DNS сұрауы жіберілмейді; басқа қожайындар RFC 8305-тің Happy Eyeballs v2 бойынша өңделеді: AAAA мен A параллельді сұраныс, отбасы бойынша кезектестіру, әр 250 миллисекундта келесі байланыс басталады, алғашқы сәттісі жеңіп, қалғанын тоқтатады. Бір отбасының сұрауы сәтсіз немесе бос болса да, екінші отбасын ұстап қалмайды.

Қайта бағыттау әдіскер ең көбі 5 секіріс, 301, 302, 303, 307, 308 қолданылады. 303 және 301/302-дің идемпотенттік емес сұрақтары `GET`-ке айналып, сұрақ денесі тасталады, сонымен қатар осы денені сипаттайтын өрістер жойылады; 307/308 әдісі мен қайта ойнауға болатын сұрақ денесін сақтайды, қайта ойнау мүмкін болмаса жауап өз күйінде қайтарылады. Шартты `Location` RFC 3986 бойынша біріктіріледі, `#fragment` секілді тек фрагмент сілтемелері ағымдағы жол мен сұрау тізбегін сақтайды, бөтен көзге секіруде `authorization`, `cookie`, `proxy-authorization` және ескі `host` өрістері жойылады. Секірістер саны бітсе `ReqError::TooManyRedirect` қайтарылады; `with_max_redirect` 0 деп қойылса қосылмайды, тікелей `3xx` жауабы қайтарылады.

## Модуль құрылымы

- `src/client.rs`: клиент, құрастырғыш, сұрақтар мен жауаптар, әдіскер клиент және протокол жіберу.
- `src/mid.rs`: `AsyncFn` ортақтары, `Next`, `pipe`, `Middleware` және қайталау, мерзім өтуі, басқа ерігін енгізу.
- `src/auth.rs`: URL талдау және 24 байт инлайн authority.
- `src/pool.rs`: сайт пен жалпы көлем бойынша басқарылатын бос байланыс пулы мен жинау хукиі.
- `src/h1.rs`: HTTP/1.1 хабарламаны сканерлеу, басқа ерікті талдау, блоктарды декодтау және сұрақ кодтау.
- `src/hpack.rs`: RFC 7541 статикалық кестесі, нормативті Huffman кодтау/декодтау және 4 KB динамикалық кесте.
- `src/h2.rs`: RFC 9113 кадр кодтау/декодтау, қос бағытты трафик басқару, ағын күй машинасы және байланыс кірісі.
- `src/error.rs`: бірыңғай `ReqError`, тәуелділік қателерін мөлдір етіп беру.
- `tests/client.rs`: HTTP/1.1, HTTP/2, файл жүктеу, қайта бағыттау, JSON, ортақтар, әдіскер клиент және TLS үш жағынан бір жағына тесттер.
- `tests/h2.rs`: HPACK кодтау/декодтау, кадр күй машинасы, трафик басқару, бітету мен ояту регрессиялық тесттер.
- `tests/miri_mem.rs`: бітету, жартылай пакет қайталау, жүз ағын бітету, жинау нөлге келу және мың байланыс тығыздығы аудиті.

## Тестілеу

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-тің модельді бөлімі Miri-нің Tree Borrows және қатты көз тексерісі астында орындалады; нақты loopback бөлімі Linux және macOS-та мың keep-alive байланыс орнатады, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` және `kb_per_conn` басып шығарады, сондай-ақ дескриптор саны бастапқы нүктеге оралғанын растайды. Linux-те `ktls` қосылған және ядро `tls` модулін жүктеген жағдайда, `ktls_cnt` 1000 болуы керек, `user_tls_size` 0 болуы керек; әйтпесе пайдаланушы деңгейіндегі TLS-ке қайтады, әр байланыс 2 KB-дан аз босады.
