[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hioның потка махсус HTTP клиенте.

Ул URL, бәйләнешләр пулын, HTTP/1.1 мәгълүматын, HTTP/2 мультиплексациясен, HPACK, DNS, TLS һәм JSON бер ук дәрәҗәгә урнаштыра, әмма һәр компонент бәйсез: һәр бәйләнеш бер ядрога гына карый, халәт `Rc`, `RefCell`, `Cell` аша идарә ителә, җылы юлда замоклар да атомар операцияләр дә юк.

Югары катлам гадәти клиент кебек `get`, `post` һәм `.await` яза ала; түбән катлам һан да бер ядролы бәйләнешләр пулын һәм мультиплексацияле бәйләнешләрне кабат куллана. Middleware Rust 2024нең `AsyncFn` аша берләштерелә, бөтен чылбыр компиляция вакытында моноформалаштырыла, `Box<dyn ...>` тудырылмый.

## Төп үзенчәлекләр

- Бер ядролы, замоксыз: бәйләнешләр пулы, агым таблицасы, агым терезәсе — барысы да поток милке буенча модельләнә, ядролар аша уртаклаштырылмый.
- Бәйләнешләрне кабат куллану: HTTP/1.1 буш бәйләнешләр сайт буенча җыела, `keep-alive` җавабы тулысынча унелгәннан соң автоматик рәвештә пулыга кайта; HTTP/2 бәйләнешләре сайт буенча даими саклана һәм кабат кулланыла.
- Протоколы автоматик килешү: TLS `AlpnPolicy` буенча `h2` һәм `http/1.1` тәкъдим итә, аңкытаннан соң `alpn_protocol` буенча мультиплексацияле яки пакет бәйләнеше сайлана; ачык мәгатта HTTP/2 алдан белемен турыдан-туры кулланырга мөмкин.
- Нуль-копирование йөкләү: `.body_file(file, offset, len)` ачык яки ядро оффлоад ителгән бәйләнештә `send_file` аша бара; кулланучы тавызындагы TLS-та автоматик рәвештә шифрланган уку/язуга кайта, TLS яздырылмаларының яклавын һичкайда атлап үтми.
- Нуль-копирование кабул итү: HTTP/2нең `chunk_managed` пулылашкан кадр блокларын турыдан-туры кире кайтара; HTTP/1.1 бәйләнеш укыу терезәсеннән бер кисәк копияләп ала һәм шунда ук терзәне кайтарып бирә.
- Моноформал middleware: `AsyncFn`, `Next`, `pipe` һәм `Middleware` нуль-квотулау конвейерен төзи; кабатлау, вакыт чыгу һәм авторизация тәрәзәләре барысы да компиляция вакытында инлайнлана.
- Каты мәгълүмат яклавы: бәрешкә килгән `Content-Length`, `Transfer-Encoding` һәм `Content-Length` бергә булу, obs-fold һ.б. тәкъдимне җибәрү хәүпсезлек факторлары барысы да кире кагыла.
- Ияртеп алына торган JSON: `json` функциясен активлашканда гына `sonic-rs` кертелә, тәкъдим ителгән төзүдә JSON бәйлелеге юк.

## Тиз башлау

Түбәндәге мисал `examples/req_basic.rs` файлына туры килә; билгеле симуляция арыянда keep-alive сервисын йөртеп, кабатлау middlewareне, авторизация тәрәзә middlewareне, потка махсус `get`/`post` һәм `into_buf` тәртип белән күрсәтә.

```rust
//! Билгеле симуляция арыянда эшләүче HTTP/1.1 демонстрациясе.
//!
//! Программа башта процесс эчендә keep-alive сервисын йөртә, беренче җавапны максатчан кисеп бетерә,
//! аннары аерым аерым типлы клиент аша һәм потка махсус җиңел функцияләр аша тәкъдимнәр җибәрә.
//! Бөтен процесста чын socketларга тиеп бетми, шуңа күрә кайсы платформада да шунда ук тәмамлана。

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

/// Демонстрация сервисы бер ук укытуда ала ала иң зур байт саны.
const READ_CHUNK: usize = 4096;

/// Бәйләнеш нормаль хәлдә булганда сервис кире кайтаручы җавап теле.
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

    // Беренче тәкъдим киселгән җавапка очрый, кабатлау middleware яңа бәйләнеш ачканнан соң уңышлы тәмамлана.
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

    // Тәрәзә middleware гади тәкъдимгә бер өлеш кертә。
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Җиңел юл потка махсус тәкъдим ителгән клиентны куллана。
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

    // Middleware конструкторы гади кыйммәткә генә тәэсир итә; бу юл клиент сакламыйча да тәрәзә ярдәмче кыйммәтен төзергә мөмкинлеген күрсәтә。
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf`-ка тагын да күбрәк байт укуны дәвам итә, кертеп тамамланганда `false` кире кайтара。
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

/// Тәкъдим тәрәзәсен укый һәм аның озынлыгын кире кайтара。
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

/// Keep-alive тәкъдимнәрен хезмәт итә; беренче җавап максатчан киселгән。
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

## Функцияләр ачкычлары

Тәкъдим ителгән рәвештә ияртеп алына торган бәйлелекләрнең берсе дә активлаштырылмый。

- `json`: `sonic-rs` кодлау/декодлау активлана, `.json_body()`, `Response::json()` һәм `DefaultResponse::json()` өстәлә.
- `tls`: `hio_tls` һәм `rustls` активлана, HTTPS, ALPN килешүе һәм `ClientBuilder::with_tls_cfg` өстәлә.
- `ktls`: `tls` өстеннән TLS яздырылмалар дәрәҗәсен Linux ядросына бирә, аңкытаннан соң бәйләнеш кулланучы тавызындагы TLS халәтен сакламый; ядро `tls` модулен йөкләмәгәндә автоматик рәвештә кулланучы тавызына кайта。

`Cargo.toml` бәйлелекләрендә кирәк булганда ача, мәсәлән JSON һәм TLS бергә активлаштыру: `features = ["json", "tls"]`.

## Клиент

`ClientBuilder::new(driver)` драйверны кабул итә, төзелгәннән соң клонланучан `Client` алына. Клонлаштыру бары тик бер тапкыр референция саналдыруын арттыра; барлык句柄лар бәйләнешләр пулын, парсерны һәм TLS конфигурациясен уртак куллана.

Гадәти конфигурация:

- `with_timeout(Duration)`: бөтен тәкъдим өчен тәкъдим ителгән вакыт чиге, `.timeout()` тәкъдим буенча алмаштырыла ала。
- `with_pool_cfg(PoolCfg)`: һәр сайт һәм гомуми өчен буш бәйләнешләр өсте чиге, буш яшәү вакыты。
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` яки `H2PriorKnowledge`.
- `with_default_header(name, value)`: тәкъдимдә бу өлеш булмаса кертә。
- `with_max_redirect(u32)`: тәкъдим ителгән 5; 0 иткәндә юнәлтеп җибәрүне тәмам итми。
- `with_resolver(Resolver)`: тәкъдим ителгән DNS парсерны алмаштыра。
- `with_clock(Rc<dyn Clock>)`: буш вакыт билгеләрен кулланучы сәгатьне алмаштыра, билгеле тестларда симуляция драйверы кертә。
- `with_tls_cfg(ClientConfig)`: чакыручы ясаган rustls конфигурациясен куллана; төзү вакытында `alpn_protocols`ны һан да яза һәм агым ачкычларын алуны ача。
- `with_root_cert(der)`: тәкъдим ителгән конфигурациягә бер DER ышаныч ноктасын өсти。

Тәкъдим ителгән TLS конфигурациясенең ышаныч сертификатлар җыелмасы буш; HTTPS ачык ышаныч ноктасын яки тулы конфигурацияне бирергә кирәк, әлгә аңкытан сервер сертификатын тикшерә алмау сәбәпле уңышсыз була。

```rust
// system_root_li() платформа сертификатлар китепханәсен укый, CertificateDer исемлеген кире кайтара。
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) ялгыз чакыру аша бер ышаныч ноктасын өстәргә дә мөмкин。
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

`Client` `get`, `post`, `put`, `delete`, `head` һәм `request(method, url)` тәкъдим итә. `RequestBuilder` ысуллары барысы да чылбырлы:

- `header(name, value)`: өлеш өсти, исеме бәет хәрефләргә әйләндерелә。
- `body_buf(impl IoBuf)`: күренүче алдан тирәлекне хәтердәге телгә копияли。
- `body_local(LocalBuf)`: хәтердәге телне турыдан-туры тапшыра, копияләми。
- `body_file(file, offset, len)`: файл кисәген тәкъдем теленә итеп куллана。
- `timeout(Duration)`: бу тәкъдимнең вакыт чиген алмаштыра。
- `json_body(&T)`: JSON теленә сериализацияли һәм эчке төрне бәяли。
- `send()`: тәкъдим ителгән конвейер аша җибәрә。
- `send_with(mid)`: `Client::execute` тышына тагын бер middleware катламын салап җибәрә。
- `into_request()`: URL гына парслый һәм `Request` кире кайтара, үз тәшкил ителгән хезмәтләрне берләштерү өчен ыңгай。

`Response` ача:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` һәм `is_informational()` белән.
- `header(name)`: исеменнән беренче өлешне таба, хәреф зурлыгына карами。
- `header_li()`: линия тәртибендә барлык өлешләр күренешен кире кайтара。
- `chunk_managed()`: киләсе `LocalBuf` фрагментын кире кайтара, тамамланганда `None` кире кайтара。
- `into_buf()`: калган җавап телен бер `LocalBuf`-ка җыя。
- `json::<T>()`: калган җавап телен JSON-нан декодлый。

Тәкъдем теле һәм халәт коды типлары — `Body`, `Method`, `StatusCode` һәм `HeaderPair`; `Method::custom` RFC 9110нең token синтаксисы буенча үз ысулын тикшерә。

## Middleware

Middleware `AsyncFn` нигезләнгән: хезмәт теләсә кайсы `AsyncFn(Request) -> Result<Response>`, middleware — `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` икесеңне берләштерә, `Middleware` берләштерелгән нәтиҗәне тагын урамлаштыра, бөтен чылбырда динамик таныклык юк。

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Конфигурация сакларга кирәк булган middleware `Mid` аша реализация ителә: аның `run` ысулы эчке хезмәтне дженерик параметр итеп ала, шуңа күрә ярдәмче функцияләр конкрет хезмәт типын атап булмый, һан да тулысынча моноформалаштырыла。

- `retry_mid(RetryCfg)`: бары тик идемпотент ысулларны гына кабатлый; тәкъдим ителгән ике тапкыр кабатлый。`RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` һәм `with_retry_if` тәкъдим итә; эчке тикшерү `UnexpectedEof`, бәйләнешне яңадан урнаштыру, өтерү һәм вакыт чыгуны каплый。Җавап теле кабатлана алмаган тәкъдимнәр (мәсәлән ачылган файл) кабатланмый。
- `timeout_mid(Duration)`: бер тапкырлану өчен вакыт чиге, вакыт чыкканда `ReqError::Timeout` кире кайтара。
- `header_mid(name, value)`: бу өлеш булмаса кертә。
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` кертә。

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` баштагы `AsyncFn` middlewareне тоташтыра, `Middleware::with_mid` `Mid` конструкторын тоташтыра; икесе чылбырлап алышып алына ала。

## Потка махсус тәкъдим ителгән клиент

`install_default_client(client)` конкрет клиентны яңагы потка урнаштыра, `clear_default_client()` бетерә. Шуннан соң ирекле функцияләрне турыдан-туры чакырып була, клиентны ачык тотып торырга кирәк түгел:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Ирекле функцияләр арасында `get`, `post`, `put`, `delete`, `head` һәм `request(method, url)`; `DefaultRequestBuilder` кире кайтара, җибәрелгәннән соң `DefaultResponse` алына。Тәкъдим ителгән урын `thread_local! { LazyCell<RefCell<Option<...>>> }` аша саклана, кулланылмаганда бүленми。

Бу ыңгай юл конкрет драйвер тиен бәяләргә тиеш, шуңа күрә һәр чакыруда бер локаль future квотулана; типлы `Client` һәм бөтен middleware конвейер нуль-квотулауны саклый。Клиент урнаштырылмаса җибәрү `ReqError::NoDefaultClient` кире кайтара。

## Бәйләнешләрне кабат куллану һәм протокол килешүе

HTTP/1.1 бәйләнешләре сайт буенча `ConnPool`-га куела。Җавап теле тулысынча бәләгән һәм `keep-alive` дөрес булганда, аренда `mark_reusable` аша пулыга кайта; алдан ыргытылган, протокол хатасы яки вакыт чыккан бәйләнешләр турыдан-туры ябыла。Тәмамлаучыдагы 1 Hz җыю хукы җире киткән буш бәйләнешләрне бетерә; `Client::idle_conn_cnt()`, `idle_site_cnt()` пулы халәтен күзәтергә мөмкин。

HTTP/2 бәйләнешләре сайт буенча бер ядролы картада саклана; бер бәйләнештәге берничә тәкъдим һәрберсе үз бәйсез `H2Stream` тотып тора。Бәйләнеш `GOAWAY` алганда, юнәлешкә уңышсызлык яки ябылганнан соң киләсе эзләү аны чыгара һәм кирәк булганда яңасын ясый; картада сайт чиге тәкъдим ителгән, чик артканда башта файдаланылмый торган бәйләнешләр бетерелә。

Протокол сайлаганда:

- Ачык мәгат + `H2PriorKnowledge`: `TcpStream`-ны турыдан-туры аералы, HTTP/2 алдан белем җибәрә。
- Ачык мәгат + башка сәяси: HTTP/1.1 куллана。
- TLS: аңкытаннан соң ALPN укый; `h2` килешкәндә TLS агымын аералып HTTP/2-гә керә, ә юк иткән HTTP/1.1 куллана。

URL хуҗысы IPv4 яки IPv6 литералы булганда турыдан-тури тоташа, DNS соравы җибәрми; башка хуҗалар RFC 8305нең Happy Eyeballs v2 буенча эшләнә: AAAA һәм A параллель сорала, адрес гаҗәләр буенча алышып тәртипләнә, 250 миллисекунт саң киләсе бәйләнеш башлана, беренче уңышлы җиңеп калган калган тырышлыкларны бетерә。Бер адрес гаҗәле соравы уңышсыз яки буш булса да икенче гаҗәлне тартып тормый。

Юнәлтеп җибәрү тәкъдим ителгән иң күп 5 адым; 301, 302, 303, 307, 308 тәкъдим ителә。303 һәм 301/302нең идемпотент булмаган тәкъдимнәре `GET`-ка әйләндерелә, тәкъдем теле атыла, шул ук вакытта шул телне тасвирлаучы өлешләр чыгарыла; 307/308 ысулны һәм кабатланырга мөмкин тәкъдем телен саклый, кабатлар мөмкин булмаса җавап үзлегенчә кире кайтарыла。Чагыштырмачы `Location` RFC 3986 буенча берләштерелә; `#fragment` кебек фрагмент гына чысылмалар яңагы юлны һәм сорав җисемен саклый; чәйрәчә аралашканда `authorization`, `cookie`, `proxy-authorization` һәм элекке `host` өлешләре бетерелә。Адымнар беткәндә `ReqError::TooManyRedirect` кире кайтара; `with_max_redirect` 0 иткәндә юнәлтеп җибәрүне тәмам итми, турыдан-туры `3xx` җавабын кире кайтара。

## Модуль структурасы

- `src/client.rs`: клиент, төзүче, тәкъдем һәм җавап, тәкъдим ителгән клиент һәм протокол бүлү。
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` һәм кабатлау, вакыт чыгу, тәрәзә кертү。
- `src/auth.rs`: URL парсингы һәм 24 байтлык инлайн authority。
- `src/pool.rs`: сайт һәм гомуми күләм буенча идарә ителгән буш бәйләнешләр пулы һәм җыю хукы。
- `src/h1.rs`: HTTP/1.1 мәгълүмат сканы, тәрәзә парсингы, фрагмент декодлавы һәм тәкъдем кодлавы。
- `src/hpack.rs`: RFC 7541 статик таблицасы, стандарт Huffman кодлау/декодлавы һәм 4 KB динамик таблицасы。
- `src/h2.rs`: RFC 9113 кадр кодлау/декодлавы, ике яклы агым контроль, агым халәт машинасы һәм бәйләнеш кереге。
- `src/error.rs`: бердәм `ReqError`, бәйлелек хаталары ачык тапшырыла。
- `tests/client.rs`: HTTP/1.1, HTTP/2, файл йөкләү, юнәлтеп җибәрү, JSON, middleware, тәкъдим ителгән клиент һәм TLS баштан-ахырга тестлар。
- `tests/h2.rs`: HPACK кодлау/декодлавы, кадр халәт машинасы, агым контроль, булдыру һәм уяту регрессия тестлары。
- `tests/miri_mem.rs`: булдыру, ярты пакет кабатлау, йөз агым булдыру, җыю нульдә калу һәм мең бәйләнеш тыгызлыгы аудиты。

## Тестлар

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`нең симуляция өлеше Miriнең Tree Borrows һәм каты чыганак тикшерү астында эшли; чын loopback өлеше Linux һәм macOS-та мең keep-alive бәйләнеш тоташтыра, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` һәм `kb_per_conn` чыгара, ә дескрипторлар санын башлангыч ноктага кайтканын тикшерә。Linux-та `ktls` активланган һәм ядро `tls` модулен йөкләгән булса, `ktls_cnt` 1000 булырга тиеш, `user_tls_size` 0 булырга тиеш; юк иткән кулланучы тавызындагы TLS-ка кайта, һәр бәйләнеш 2 KB-тан аз урын билә。
