[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

нити-локални HTTP клијент за hio.

Он спаја URL са базом веза, HTTP/1.1 порукама, HTTP/2 мултиплексирањем, HPACK-ом, DNS-ом, TLS-ом и JSON-ом у истом слоју, али је сваки део међусобно независан: свака веза припада једном јеру, стање се управља помоћу `Rc`, `RefCell`, `Cell`, а на топом путу нема брава нити атомских операција.

Горњи слој може да пише `get`, `post` и `.await` као код обични клијенти, а доњи слој и даље поново користи једнојерну базу веза и мултиплексиране везе; middleware-и се комбују у Rust 2024 помоћу `AsyncFn`, цела ланка се мономорфише у времену компилације, без генерисања `Box<dyn ...>`.

## Основне карактеристике

- Једнојерно без брава: база веза, табла потока и прозор протока су моделирани према нити-власништву, без дељења између јера.
- Поновна употреба веза: HTTP/1.1 неактивне везе се рециклирају по сајту, након исцрпљивања `keep-alive` одговора се аутоматски враћају у базу; HTTP/2 везе остају по сајту и поново се користе.
- Аутоматски преговор протокола: TLS пружа `h2` и `http/1.1` преко `AlpnPolicy`, након рукања се према `alpn_protocol` бира мултиплексирање или поруковна веза; у отвореном тексту се директно може користити HTTP/2 претходно знање.
- Нулта копија при слању: `.body_file(file, offset, len)` иде кроз `send_file` у отвореном тексту или на вези са кернелским откивањем; на корисничком TLS-у се аутоматски враћа на енкриптовано читање и писање, никада не заобилази заштиту записа.
- Нулта копија при пријему: `chunk_managed` за HTTP/2 директно враћа пул-фрам блокове; HTTP/1.1 копира један пут из прозора везе и одмах врати прозор.
- Мономорфизовани middleware: `AsyncFn`, `Next`, `pipe` и `Middleware` формирају цевовод без паковања, понављање, истек времена и ауторизациона заглавља се инлайнирају у времену компилације.
- Стриктна заштита порука: сукобљење `Content-Length`, истовремено постојање `Transfer-Encoding` и `Content-Length`, obs-fold и други ризици крађе захтева биће одбијени.
- Опционални JSON: `sonic-rs` се уводи само када је укључена `json` карактеристика, подразумевана изградња нема JSON зависности.

## Брзи почетак

Примери доле одговарају `examples/req_basic.rs`, на детерминистичком симулационом позадини покрећу keep-alive сервер, редом демонстрирају middleware за понављање, middleware за ауторизационо заглавље, нити-локални `get`/`post` и `into_buf`.

```rust
//! Демонстрација HTTP/1.1 која ради на детерминистичком симулационом позадини.
//!
//! Програм прво покрене keep-alive сервер у процесу, намерно пресече први одговор да би middleware за понављање имала посла,
//! затим шаље захтеве одвојено кроз типизовани клијент и нити-локалне функције за лакше коришћење.
//! Ништа не додирује стварне сокове, стога се одмах заврши на било којој платформи.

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

/// Највећи број бајта које сервер чита у једном прочитом.
const READ_CHUNK: usize = 4096;

/// Тело одговора које сервер враћа након што се веза обично успостави.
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

    // Први захтев наиђе на прекинути одговор, middleware за понављање отвори нову везу и успостави га.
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

    // Middleware за заглавље додаје поље у обичан захтев.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Лакши пут користи нити-локални подразумевани клијент.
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

    // Конструктор middleware-а је обична вредност; ова линија само демонстрира да се заглавље-помоћна вредност може конструисати без држања клијента.
    let _mid = header_mid("x-example", "value");
  });
}

/// Настави да читаш више бајтова и пиши у `buf`, враћа `false` када се улаз заврши.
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

/// Прочитај једно захтевно заглавље и врати његову дужину.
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

/// Сервирај keep-alive захтеве; први одговор је намерно прекинут.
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

## Прекидачи карактеристика

Подразумевано није укључена нити једна опционална зависност.

- `json`: укључује `sonic-rs` код/декод, додаје `.json_body()`, `Response::json()` и `DefaultResponse::json()`.
- `tls`: укључује `hio_tls` и `rustls`, додаје HTTPS, ALPN преговорање и `ClientBuilder::with_tls_cfg`.
- `ktls`: на врху `tls` предаје TLS записни слој Линукс кернелу, након рукања веза више не заузима кориснички TLS стање; када кернел није учитао `tls` моду, аутоматски се враћа на кориснички.

У зависности `Cargo.toml`-а отворите према потреби, на пример истовремено укључите JSON и TLS: `features = ["json", "tls"]`.

## Клијент

`ClientBuilder::new(driver)` прима један драйвер, након изградње даје клонирајући `Client`. Клонирање само повећа један број референци, све ручке деле базу веза, парсер и TLS конфигурацију.

Честа конфигурација:

- `with_timeout(Duration)`: подразумевани рок за цео захтев, `.timeout()` може по захтеву преписати.
- `with_pool_cfg(PoolCfg)`: лимит неактивних веза по сајту и глобално, време живљења неактивних.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` или `H2PriorKnowledge`.
- `with_default_header(name, value)`: додаје се када захтев недостаје то поље.
- `with_max_redirect(u32)`: подразумева 5; постављање на 0 значи да се не прати прерускирање.
- `with_resolver(Resolver)`: замењује подразумевани DNS резолвер.
- `with_clock(Rc<dyn Clock>)`: замењује сат који се користи за неактивне временске ознаке, у детерминистичким тестовима се преноси симулациони драйвер.
- `with_tls_cfg(ClientConfig)`: користи rustls конфигурацију коју је позиваћ изградио; при изградњи се и даље преписују `alpn_protocols` и укључује извлачење кључева протока.
- `with_root_cert(der)`: додаје један DER анкер поверења у подразумевану конфигурацију.

Подразумевани TLS конфигурациски скуп корен сертификата је празан, HTTPS мора експлицитно да пружи анкер поверења или комплетну конфигурацију, иначе рукање неће успети због немогућности верификације серверског сертификата.

```rust
// system_root_li() чита платформи сертификатну базу, враћа листу CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Такође може да се позове само .with_root_cert(der) да додаје један анкер поверења.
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

`Client` пружа `get`, `post`, `put`, `delete`, `head` и `request(method, url)`. Методи `RequestBuilder`-а су ланчани:

- `header(name, value)`: додаје поље, име се претвара у мала слова.
- `body_buf(impl IoBuf)`: копира видио префикс као меморијско тело.
- `body_local(LocalBuf)`: директно предаје меморијско тело, више се не копира.
- `body_file(file, offset, len)`: користи интервал фајла као тело захтева.
- `timeout(Duration)`: преписује рок за овај захтев.
- `json_body(&T)`: серијализује у JSON тело и поставља садржајни тип.
- `send()`: шаље кроз подразумевани цевовод.
- `send_with(mid)`: додаје још један middleware слој ван `Client::execute`.
- `into_request()`: само парсира URL и враћа `Request`, погодно за комбиновање сопствених сервиса.

`Response` излаже:

- `status()`: `StatusCode`, са `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` и `is_informational()`.
- `header(name)`: тражи прво поље према имену, без разлике величине слова.
- `header_li()`: враћа све погледе на поља у редоследу линије.
- `chunk_managed()`: враћа следећи `LocalBuf` одломак, враћа `None` када се заврши.
- `into_buf()`: агрегира преостало тело одговора у један `LocalBuf`.
- `json::<T>()`: декодује преостало тело одговора у JSON.

Типови тела захтева и кода статуса су `Body`, `Method`, `StatusCode` и `HeaderPair`; `Method::custom` проверава сопствене методе према token синтакси RFC 9110.

## Middleware

Middleware-и се граде на `AsyncFn`: сервис је било који `AsyncFn(Request) -> Result<Response>`, middleware је `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` комбује обоја, `Middleware` даље пакује комбиновани резултат, цела ланка нема динамичку диспетчу.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware-и који морају да чувају конфигурацију се реализују преко `Mid`: његова `run` метода користи унутрашњи сервис као генерички параметар, стога помоћне функције не морају да назову конкретан тип сервиса, и даље потпуно мономорфизовани.

- `retry_mid(RetryCfg)`: понавља само идемпотентне методе; подразумева понављање два пута. `RetryCfg` подржава `with_max_retry`, `with_delay`, `with_backoff` и `with_retry_if`, уграђена одлучивања покривају `UnexpectedEof`, ресету везе, лом цеви и истек времена. Захтеви са телом одговора које се не може поново пуштати (као отворен фајл) неће бити поновљени.
- `timeout_mid(Duration)`: рок за један покушај, при истек враћа `ReqError::Timeout`.
- `header_mid(name, value)`: додаје када поље недостаје.
- `bearer_auth_mid(token)`: додаје `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` повезује оригинални `AsyncFn` middleware, `Middleware::with_mid` повезује `Mid` конструктор, оба се могу алтернативно ланчано комбиновати.

## Нити-локални подразумевани клијент

`install_default_client(client)` инсталира конкретан клијент на тренутну нит, `clear_default_client()` обрише. Након тога директно се могу позивати слободне функције, не мораш да експлицитно држиш клијент:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Слободне функције обухватају `get`, `post`, `put`, `delete`, `head` и `request(method, url)`, враћају `DefaultRequestBuilder`, након слања дају `DefaultResponse`. Подразумевани слот се чува у `thread_local! { LazyCell<RefCell<Option<...>>> }`, не додељује се када није у употреби.

Овај лакши пут мора да уклони конкретан тип драйвера, стога сваки позив пакује локални future; типизовани `Client` и цео middleware цевовод остају без паковања. Када нема инсталираног клијента, слање враћа `ReqError::NoDefaultClient`.

## Поновна употреба веза и преговор протокола

HTTP/1.1 везе се стављају у `ConnPool` по сајту. Када је тело одговора потпуно исцрпљено и `keep-alive` важи, изданица се враћа у базу преко `mark_reusable`; везе одбачене раније, са протоковом грешком или истеком времена се директно затварају. 1 Hz рециклеријања хук на извршиоцу чисти истеке неактивних веза, `Client::idle_conn_cnt()`, `idle_site_cnt()` могу да посматрају стање базе.

HTTP/2 везе се чувају по сајту у једнојерној мапи, више захтева на истој вези сваки држи независни `H2Stream`. Након што веза прими `GOAWAY`, доживи преносни неуспех или се затвори, следеће потраживање ће је уклонити и при потреби створити нову; мапа има лимит по сајту, када се преломе прво елиминишу недоступне везе.

При избору протокола:

- Отворени текст са `H2PriorKnowledge`: директно расцепај `TcpStream`, пошаљи HTTP/2 претходно знање.
- Отворени текст са другим стратегијама: користи HTTP/1.1.
- TLS: након рукања чита ALPN; ако се преговори `h2`, расцепај TLS поток у HTTP/2, иначе користи HTTP/1.1.

Када је домаћин URL-а IPv4 или IPv6 литерал, директно се везује, без DNS упита; други домови се обрађују према RFC 8305 Happy Eyeballs v2: паралелни упити AAAA и A, наизменичко поредање по породицама, на сваких 250 милисекунда покрени следећу везу, први успешан побеђује и поништи остале покушаје. Неуспех или празнина упита једне породице неће успорити другу.

Прерускирање подразумева највише 5 скока, подржава 301, 302, 303, 307, 308. Неидемпотентни захтеви са 303 и 301/302 се конвертују у `GET` и одбацују тело захтева, истовремено бришу поља која описују тело захтева; 307/308 задржавају метод и поново пуштано тело, када се не може поново пуштати враћа одговор као што је. Релативни `Location` се споја према RFC 3986, `#fragment` и сличне само фрагментне референце задржавају тренутни пут и стринг упита, међуизворни скок брише `authorization`, `cookie`, `proxy-authorization` и старо `host` поље. Када се скокови потроше, враћа `ReqError::TooManyRedirect`; постављање `with_max_redirect` на 0 значи да се не прати, директно враћа `3xx` одговор.

## Модулска структура

- `src/client.rs`: клијент, изграђивач, захтев и одговор, подразумевани клијент и протоковски диспач.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` и понављање, истек времена, инжектирање заглавља.
- `src/auth.rs`: URL парсирање и 24-бајтски инлајн authority.
- `src/pool.rs`: неактивна база веза према сајту и укупном контроли и рециклеријања хук.
- `src/h1.rs`: HTTP/1.1 порукова скенирање, заглавља парсирање, ченк декодирање и захтев енкодовање.
- `src/hpack.rs`: RFC 7541 статичка табла, нормални Хафман енкод/декод и 4 KB динамичка табла.
- `src/h2.rs`: RFC 9113 фрам енкод/декод, бидирекционална контрола протока, стање потока и улаз везе.
- `src/error.rs`: уједначени `ReqError`, зависне грешке се транспарентно преносе.
- `tests/client.rs`: HTTP/1.1, HTTP/2, фајл слање, прерускирање, JSON, middleware, подразумевани клијент и TLS крај-до-крај случајеви.
- `tests/h2.rs`: HPACK енкод/декод, фрам стање машина, контрола протока, поништавање и буди регресија случајеви.
- `tests/miri_mem.rs`: поништавање, пола пакет понављање, сто поток поништавање, рециклеријања на нулу и хиљада веза густина аудит.

## Тестови

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

Симулациони део `tests/miri_mem.rs`-а ради под Miri Tree Borrows и строгом изворном провером; стварни лупбек део на Линукс и macOS-у успостави хиљаду keep-alive веза, исписује `ktls_cnt`, `user_tls_size`, `rss_delta_kb` и `kb_per_conn`, и провери да број дескриптора врати на почетну тачку. На Линуксу када је `ktls` укључен и кернел је учитао `tls` моду, `ktls_cnt` треба да буде 1000, `user_tls_size` треба да буде 0; иначе се враћа на кориснички TLS, по вези заузимање мање од 2 KB.
