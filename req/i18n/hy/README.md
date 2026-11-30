[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio-ի թրեդ-լոկալ HTTP կլիենտ։

Այն URL-ը, կապերի բաքը, HTTP/1.1 հաղորդագրությունները, HTTP/2 մուլթիփլեքսինգը, HPACK-ը, DNS-ը, TLS-ը և JSON-ը դասավորում է մեկ մակարդակում, բայց յուրաքանչյուր բաղադրիչը ինքնուրույն է. յուրաքանչյուր կապը պատկանում է միայն մեկ միկրոպրոցեսորի, վիճակը կառավարվում է `Rc`-, `RefCell`- և `Cell`-ով, տաք ճանապարհին ճոմբեր և ատոմար օպերացիաներ չկան։

Վերին մակարդակում կարելի է ընթացիկ կլիենտների նման գրել `get`, `post` և `.await`, իսկ ներքին մակարդակում շարունակում է վերօգտագործվել մեկ միկրոպրոցեսորի կապերի բաքը և մուլթիփլեքսված կապերը. միջցանցը ձուգվում է Rust 2024-ի `AsyncFn`-ով, ամբողջ շղթան կոմպիլյացիայի ժամանակ մոնոմորֆիզացվում է, `Box<dyn ...>` չի առաջանում։

## Հիմնական առանձնահատկություններ

- Մեկ միկրոպրոցեսոր, ճոմբերից ազատ. կապերի բաքը, հոսքի արձագանցումը և հոսքի անհատը մոդելավորված են թրեդի սեփականության համաձայն և չեն բաժանվում միկրոպրոցեսորների միջև։
- Կապերի վերօգտագործում. HTTP/1.1 անմատույր կապերը վերադարձվում են կայքից կայք, `keep-alive` պատասխանը դատարկ դարձնելուց հետո ավտոմատ վերադարձվում են բաք, HTTP/2 կապերը մշտական են կայքի համար և վերօգտագործվում են։
- Պրոտոկոլի ավտոմատ համաձայնեցում. TLS-ը `AlpnPolicy`-ով առաջարկում է `h2` և `http/1.1`, ձեռքաբռնումից հետո `alpn_protocol`-ով ընտրվում է մուլթիփլեքսված կամ հաղորդագրական կապ, հստակ տեքստում կարելի է անմիջապես օգտագործել HTTP/2 նախավերցված գիտելիք։
- Զրոյական կոփիր վերբեռնում. `.body_file(file, offset, len)` հստակ կամ քեռնելից բացված կապերում անցնում է `send_file`-ով, օգտատիրոջ տիրույթի TLS-ում ավտոմատ վերադառնում է գաղտնափակված ընթեցում/գրում, երբեք չի շրջանցում գրանցումների պաշտպանությունը։
- Զրոյական կոփիր ընդունում. HTTP/2-ի `chunk_managed`-ը անմիջապես վերադարձնում է բաքից բլոկ, HTTP/1.1-ում կապի ընթեցման անհատից կոփիրում է մեկ օրինակ և անմիջապես վերադարձնում անհատը։
- Մոնոմորֆիզացված միջցանց. `AsyncFn`, `Next`, `pipe` և `Middleware` ձուգվում են զրոյական արձագանչման խողովակ, վերափորձումներ, ժամանակաշրջաններ և մատուցման արձագանցներ կոմպիլյացիայի ժամանակ ներգրավվում են։
- Սուրակ հաղորդագրության պաշտպանություն. Հակասող `Content-Length`, `Transfer-Encoding` և `Content-Length` միաժամանակ գոյություն ունենալը, obs-fold և այլ հարցումների զարգացման ռիսկերը մերժվում են։
- Ընտրովի JSON. `sonic-rs` ներմուծվում է միայն `json` առանձնահատկությունը ակտիվ լինելիս, չեզոք կառուցվածքում JSON կախվածություն չկա։

## Արագ սկսել

Տված օրինակը համապատասխանում է `examples/req_basic.rs`-ին, որում անհատական սիմուլյացիոն հետին մասում գրանցվում է անկապ կապերի սերվեր, հաջորդաբար ցուցադրվում են վերափորձման միջցանց, մատուցման արձագանցների միջցանց, թրեդ-լոկալ `get`/`post` և `into_buf`։

```rust
//! Անհատական սիմուլյացիոն հետին մասում գործարկվող HTTP/1.1 ցուցադրություն։
//!
//! Տրամաբանական գրագիծ սկզբում գրանցում է անկապ կապերի սերվեր, իմացորեն կրճատում է առաջին պատասխանը, որ վերափորձման միջցանցին աշխատանք տա,
//! ապա տարբեր կերպերով՝ տեսակավորված կլիենտով և թրեդ-լոկալ հարմար կոչերով, ուղարկում է հարցումներ։
//! Խաղաղ ծրագիր, իրական համատեղումներից չի անցնում, ուստի կարող է վերադարձվել ցանկացած հարթակում։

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

/// Կրճատ պատասխանի ամենամեծ բայթերի քանակը, որ սերվերը կարդում է մեկ անգամ։
const READ_CHUNK: usize = 4096;

/// Պատասխանի մարմինը, որ սերվերը վերադարձնում է կապից հետո։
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

    // Առաջին հարցումը բախվում է կրճատ պատասխանի, վերափորձման միջցանցը բացում է նոր կապ և հաջողությամբ շարունակում։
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

    // Արձագանցների միջցանցը սովորական հարցումներ ներմուծում է մեկ դաշտ։
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Հարմար փոխարինումը օգտագործում է թրեդ-լոկալ չեզոք կլիենտ։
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

    // Միջցանցի կոնստրուկտորը պարզապես արժեք է. այս տողը ցույց է տալիս, որ առանց կլիենտի կարելի է կառուցել արձագանցների օգտագործող արժեք։
    let _mid = header_mid("x-example", "value");
  });
}

/// Շարունակում է ավելի շատ բայթեր գրել `buf`-ում, վերադարձնում է `false` արձագանչի ավարտի դեպքում։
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

/// Կարդում է մեկ հարցման արձագանց և վերադարձնում է նրա երկարությունը։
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

/// Սպասարկում է անկապ կապերի հարցումներ. առաջին պատասխանը իմացորեն կրճատված է։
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

## Առանձնահատկությունների արտադրատեսակներ

Չեզոք կարգավորմամբ բացարձակապես ընտրովի կախվածություններ չեն ակտիվ։

- `json`. `sonic-rs` արտադրատեսակի ակտիվացում, ավելացնում է `.json_body()`, `Response::json()` և `DefaultResponse::json()`։
- `tls`. `hio_tls` և `rustls` ակտիվացում, ավելացնում է HTTPS, ALPN համաձայնեցում և `ClientBuilder::with_tls_cfg`։
- `ktls`. `tls`-ի վրա TLS գրանցումների շերտը փոխանցվում է Linux քեռնելին, ձեռքաբռնումից հետո կապը չի զբաղեցնում օգտատիրոջ տիրույթի TLS վիճակ. եթե քեռնելում `tls` մոդուլը չի բեռնված, ավտոմատ վերադարձնում է օգտատիրոջ տիրույթ։

`Cargo.toml`-ի կախվածությունների բաժնում անհատական ընտրելով, օրինակ միաժամանակ ակտիվացնել JSON և TLS. `features = ["json", "tls"]`։

## Կլիենտ

`ClientBuilder::new(driver)` ստանում է մեկ հարթակ, կառուցվածքից հետո ստացվում է կլոնարվող `Client`։ Կլոնավորելը միայն մեկ անգամ ավելացնում է արձագանցի հաշվիչ, բոլոր ձեռքերը միաժամանակ են միևնույն կապերի բաքը, վերլուծիչը և TLS կարգավորումը։

Հաճախ օգտագործվող կարգավորումներ.

- `with_timeout(Duration)`. Ամբողջ հարցման չեզոք սպասում, `.timeout()`-ը կարող է յուրաքանչյուր հարցման հատուկ փոխարինել։
- `with_pool_cfg(PoolCfg)`. Յուրաքանչյուր կայքի և ընդհանուր անմատույր կապերի սահման, անմատույր ժամանակաշրջան։
- `with_alpn(AlpnPolicy)`. `Http1Only`, `Auto` կամ `H2PriorKnowledge`։
- `with_default_header(name, value)`. Հարցումը չունի այդ դաշտը, արձագանցը ներմուծվում է։
- `with_max_redirect(u32)`. Չեզոք 5. Կարգավորվում է 0, ապա վերադարձ չի հետևում։
- `with_resolver(Resolver)`. Չեզոք DNS վերլուծիչը փոխարինվում է։
- `with_clock(Rc<dyn Clock>)`. Անմատույր ժամանակացույցի սկավառակը փոխարինվում է, անհատական փորձարկումներում փոխանցվում է սիմուլյացիոն հարթակ։
- `with_tls_cfg(ClientConfig)`. Օգտատիրոջ կառուցվածքի rustls կարգավորում. կառուցվածքի ժամանակ արձագանցում է `alpn_protocols` և ակտիվացնում հոսքի բանալիների ստանձնում։
- `with_root_cert(der)`. Չեզոք կարգավորմանը ավելացնում է մեկ DER վստահության արգասիք։

Չեզոք TLS կարգավորման արգասիքների հավաքածուն դատարկ է, HTTPS-ը պետք է անհատական ընտրել վստահության արգասիք կամ ամբողջական կարգավորում, թե այն դեպքում ձեռքաբռնումը կարող է ձախողվել սերվերի սերտիֆիկատի վերապահման խնդրի պատճառով։

```rust
// system_root_li() կարդում է հարթակի սերտիֆիկատների հավաքածու, վերադարձնում է CertificateDer շարք։
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// Կարելի է նաև միայն `.with_root_cert(der)` կոչել, որպեսզի ավելացնի մեկ վստահության արգասիք։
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

`Client`-ը փոխանցում է `get`, `post`, `put`, `delete`, `head` և `request(method, url)`։ `RequestBuilder`-ի մեթոդները բոլորը շղթայական են.

- `header(name, value)`. Ավելացնում է դաշտ, անունը խնդրվում է ցածրատար։
- `body_buf(impl IoBuf)`. Հայտնի շրջանից օգտագործվողի պատճենում է հիշողության մարմին։
- `body_local(LocalBuf)`. Կից հիշողության մարմինը անմիջապես փոխանցում է, չի կրկնապատկվում։
- `body_file(file, offset, len)`. Վերապատկերից օգտագործվում է որպես հարցման մարմին։
- `timeout(Duration)`. Վերահսկում է այս հարցման սպասումը։
- `json_body(&T)`. Տեղադրվում է JSON մարմին և կարգավորվում է բովանդակության տեսակ։
- `send()`. Բախվում է չեզոք խողովակով ուղարկելու։
- `send_with(mid)`. `Client::execute`-ի դուրս ևս մեկ միջցանցի շերտ ավելացնում է։
- `into_request()`. Միայն URL-ը վերլուծում է և վերադարձնում է `Request`, հարմար է անհատական ծառայությունների համար։

`Response` բաց է.

- `status()`. `StatusCode`, ունի `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` և `is_informational()`։
- `header(name)`. Անվան համաձայն փնտրում է առաջին դաշտը, տարբերանք չի տալիս։
- `header_li()`. Անհատական վերադարձնում է բոլոր դաշտերի տեսարանը։
- `chunk_managed()`. Վերադարձնում է հաջորդ `LocalBuf` բլոկը, ավարտի դեպքում վերադարձնում է `None`։
- `into_buf()`. Մնացած պատասխանի մարմինը միավորում է մեկ `LocalBuf`-ում։
- `json::<T>()`. Մնացած պատասխանի մարմինը վերլուծում է JSON-ով։

Հարցման մարմնի և վիճակի կոդի տեսակները համապատասխանաբար `Body`, `Method`, `StatusCode` և `HeaderPair` են. `Method::custom`-ը RFC 9110-ի token բառագրության համաձայն ստուգում է անհատական մեթոդները։

## Միջցանց

Միջցանցը հիմնվում է `AsyncFn`-ի վրա. սպասարկումը ցանկացած `AsyncFn(Request) -> Result<Response>` է, միջցանցը `AsyncFn(Request, Next<&S>) -> Result<Response>` է։ `pipe`-ը ձուգվում է երկուսին, `Middleware`-ը ձուգվում է ձուգված արդյունքը, ամբողջ շղթան դինամիկ բաշխում չունի։

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Կարգավորում պահող միջցանցը իրականացնում է `Mid`-ով. նրա `run` մեթոդը ներքին սպասարկումը որպես ընդհանուր պարամետր փոխանցում է, ուստի օգտագործող ֆունկցիաները կոնկրետ սպասարկման տեսակը անվանելու անհրաժեշտություն չունեն, ինչը լիովին մոնոմորֆիզացված է։

- `retry_mid(RetryCfg)`. Վերափորձում է միայն պատահական մեթոդներ, չեզոք անգամներ 2 անգամ։ `RetryCfg`-ը փոփոխում է `with_max_retry`, `with_delay`, `with_backoff` և `with_retry_if`, ներառական որոշումները ծածկում են `UnexpectedEof`, կապի փակում, բացված արգասիք և ժամանակաշրջան։ Պատասխանի մարմինը, որ չի կրկնապատկվում (օրինակ բացված ֆայլ), չի վերափորձվում։
- `timeout_mid(Duration)`. Մեկ փորձի սպասում, ժամանակաշրջանի դեպքում վերադարձնում է `ReqError::Timeout`։
- `header_mid(name, value)`. Դաշտի բացաճառ դեպքում ներմուծում է։
- `bearer_auth_mid(token)`. Ներմուծում է `authorization: Bearer <token>`։

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` միացնում է իրական `AsyncFn` միջցանց, `Middleware::with_mid` միացնում է `Mid` կոնստրուկտոր, երկուսը կարող են փոխադարձ շղթայվել։

## Փոխարինվող չեզոք կլիենտ

`install_default_client(client)` կոնկրետ կլիենտը միանում է ընթացիկ թրեդ, `clear_default_client()` մաքրում է։ Հետո կարելի է անմիջապես կոչել ազատ ֆունկցիաներ, կլիենտը բացահայտ չէ պահել.

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Ազատ ֆունկցիաները ներառում են `get`, `post`, `put`, `delete`, `head` և `request(method, url)`, վերադարձնում են `DefaultRequestBuilder`, ուղարկումից հետո ստանում եք `DefaultResponse`։ Չեզոք սլոթը պահվում է `thread_local! { LazyCell<RefCell<Option<...>>> }`-ով, օգտագործման դեպքում առանց բաշխման։

Այս հարմար ճանապարհը կոնկրետ հարթակի տեսակը ջնջելու անհրաժեշտություն ունի, ուստի յուրաքանչյուր կոչում տեղական future փաթեթավորվում է. տեսակավորված `Client`-ը և ամբողջ միջցանցի խողովակը զրոյական արձագանչում է։ Կլիենտը չմիանալիս ուղարկումը վերադարձնում է `ReqError::NoDefaultClient`։

## Կապերի վերօգտագործում և պրոտոկոլի համաձայնեցում

HTTP/1.1 կապերը կայքից կայք դրվում են `ConnPool`-ում։ Պատասխանի մարմինը լիովին դատարկ և `keep-alive` վավեր է, ապա կապը `mark_reusable`-ով վերադարձվում է բաք. անհատական, պրոտոկոլային սխալ կամ ժամանակաշրջան կապը փակվում է։ Հաշվիչի վրա 1 Hz փոքրիկը մաքրում է ընթացքի անմատույր կապերը, `Client::idle_conn_cnt()`-ը, `idle_site_cnt()`-ը կարող են խնդրել բաքի վիճակը։

HTTP/2 կապերը կայքի համար պահվում են մեկ միկրոպրոցեսորի արձագանցումից, նույն կապի վրա բազմաթիվ հարցումներ յուրաքանչյուրը ունի իր `H2Stream`-ը։ Կապը `GOAWAY` ստանալիս, փոխանցման ավարտից կամ փակումից հետո, հաջորդ փնտրումը այն հեռացնում է և անհրաժեշտության դեպքում ստեղծում է նոր. արձագանցումը կայքերի սահման ունի, գերազանցելիս նախ անցանկալի կապերը վարակվում են։

Պրոտոկոլի ընտրությունը.

- Հստակ տեքստ `H2PriorKnowledge`-ով. անմիջապես բաժանում է `TcpStream`-ը, ուղարկում է HTTP/2 նախավերցված գիտելիք։
- Հստակ տեքստ այլ հարթակներով. օգտագործում է HTTP/1.1։
- TLS. Ձեռքաբռնումից հետո կարդում է ALPN. `h2` համաձայնված դեպքում բաժանում է TLS արձագանցումը և անցնում HTTP/2, թե չէ՝ HTTP/1.1։

URL-ի հյուսիսը IPv4 կամ IPv6 անհատական հղում է, ապա անմիջապես կապվում է, DNS փնտրություն չի կատարվում. մյուս հյուսիսները RFC 8305-ի Happy Eyeballs v2-ով. զուգընթաց փնտրում AAAA և A, արձագանցումների միջև անհատական դասավորություն, ամեն 250 միլիվայրկյան նոր կապ, առաջին հաջողվածը հաղթում է և մյուս փորձերը զրկվում են։ Մեկ արձագանցման ձախողումը կամ դատարկությունը չի խնդրում մյուս արձագանցումը։

Վերադարձները չեզոք զուտ 5 քայլ, աջակցում է 301, 302, 303, 307, 308։ 303 և 301/302-ի ոչ պատահական հարցումները փոխարինվում են `GET` և հարցման մարմինը նահատակվում, միաժամանակ մարմինը նկարագրող դաշտերը ջնջվում են. 307/308 պահպանում է մեթոդը և կրկնապատկվող հարցման մարմինը, չկրկնապատկվող դեպքում պատասխանը նույնպես վերադարձվում է։ Պարամետրի `Location` RFC 3986-ով միավորվում է, `#fragment`-ի նման միայն արձագանցումները պահպանում են ընթացիկ ուղին և հարցման շղվածքը, անհատական փոխադարձությունները ջնջում են `authorization`, `cookie`, `proxy-authorization` և հին `host` դաշտերը։ Քայլերի սահմանը հասնելիս վերադարձնում է `ReqError::TooManyRedirect`. `with_max_redirect`-ը 0 կարգավորելիս վերադարձ չի հետևում, անմիջապես վերադարձնում է `3xx` պատասխան։

## Մոդուլների կառուցվածք

- `src/client.rs`. Կլիենտ, կառուցվածք, հարցումներ և պատասխաններ, չեզոք կլիենտ և պրոտոկոլի բաշխում։
- `src/mid.rs`. `AsyncFn` միջցանց, `Next`, `pipe`, `Middleware` և վերափորձում, ժամանակաշրջան, արձագանցի ներմուծում։
- `src/auth.rs`. URL վերլուծում և 24 բայթ ներդրված authority։
- `src/pool.rs`. Կայքերով և ընդհանուր քանակով վերահսկվող անմատույր կապերի բաք և փոքրիկներ։
- `src/h1.rs`. HTTP/1.1 հաղորդագրությունների փնտրում, արձագանցի վերլուծում, բլոկավորված դեկոդավորում և հարցման կոդավ
- `src/hpack.rs`. RFC 7541 ստատիկ աղ, ստանդարտացված Huffman կոդավորում/դեկոդավորում և 4 KB դինամիկ աղ։
- `src/h2.rs`. RFC 9113 ֆրեյմի կոդավորում/դեկոդավորում, երկկողմանի հոսքի վերահսկում, հոսքի վիճակի մեքենա և կապի մուտքագիծ։
- `src/error.rs`. Ընդհանուր `ReqError`, կախվածությունների սխալները թափանցիկ ձևով փոխանցվում են։
- `tests/client.rs`. HTTP/1.1, HTTP/2, ֆայլերի վերբեռնում, վերադարձ, JSON, միջցանց, չեզոք կլիենտ և TLS ծայր-ից-ծայր փորձարկումներ։
- `tests/h2.rs`. HPACK կոդավորում/դեկոդավորում, ֆրեյմի վիճակի մեքենա, հոսքի վերահսկում, ընդհատում և արթնացում՝ ռեգրեսիոն փորձարկումներ։
- `tests/miri_mem.rs`. Ընդհատում, կես փաթեթի վերափորձ, հարյուր հոսքերի ընդհատում, վերադարձ ցրո և հազար կապերի խտության ստուգում։

## Փորձարկումներ

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-ի սիմուլյացիոն մասը գործարկվում է Miri-ի Tree Borrows և խիստ աղբյուրների ստուգման պայմաններում. իրական loopback մասը Linux և macOS-ում հաստատում է հազար անկապ կապ, դուրս է բերում `ktls_cnt`, `user_tls_size`, `rss_delta_kb` և `kb_per_conn`, և ստուգում է, որ նկարագրիչների քանակը վերադարձել է սկզբնական դիրք։ Եթե Linux-ում `ktls` ակտիվ է և քեռնելում `tls` մոդուլը բեռնված է, ապա `ktls_cnt`-ը պետք է լինի 1000, `user_tls_size`-ը՝ 0. Որպես այլ դեպք՝ վերադառնում է օգտատիրոջ տիրույթի TLS, յուրաքանչյուր կապ զբաղեցնում է 2 KB-ից քիչ։
