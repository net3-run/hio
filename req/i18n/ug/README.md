[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio نىڭ خېت ئالاھىدىلىكىدىكى HTTP ئىستىمالچىسى.

ئۇ URL بىلەن ئۇلىنىش سائىلى، HTTP/1.1 ئۇچۇرى، HTTP/2 كۆپ يوللۇق ئىشلىتىش، HPACK، DNS، TLS ۋە JSON نى بىر قەۋەتكە قويىدۇ، ئەمما ھەر بىر قىسىم ئۆز-ئارا مۇستەقىل: ھەر بىر ئۇلىنىش پەقەت بىر يادروغا تەۋە، ھالەت `Rc`، `RefCell`، `Cell` ئارقىلىق باشقۇرۇلىدۇ، قىزغىن يولدا قۇلۇپ ۋە ئاتوم ئامىل يوق۔

يۇقىرى قەۋەت ئاددىي ئىستىمالچى غا ئوخشاش `get`، `post` ۋە `.await` يازالايدۇ، تۆۋەن قەۋەت يەنىلا يەككە يadro ئۇلىنىش سائىلى ۋە كۆپ يوللۇق ئۇلىنىشنى قايتا ئىشلىتىدۇ؛ ئوتتۇرا قاتلام Rust 2024 نىڭ `AsyncFn` بىلەن بىرىكتۈرۈلىدۇ، پۈتۈن زەڃىر تەرجىمەلىنىش مەزگىلىدە يەككە كۆرۈنمە بولىدۇ، `Box<dyn ...>` پەيدا قىلمايدۇ.

## مۇھىم ئالاھىدىلىكلەر

- يەككە يadro، قۇلۇپسىز: ئۇلىنىش سائىلى، ئاقار جەدۋىلى، ئاقار تېرىزىسى ھەممىسى خېت ئىگىلىكى بويىچە مودېللەندۈرۈلگەن، يadro ئارىلىق ئورتاقلىشىلمايۇ.
- ئۇلىنىش قايتا ئىشلىتىش: HTTP/1.1 بوش ئۇلىنىشلىرى سائىت بويىچە قايتۇرۇلىدۇ، `keep-alive` جاۋاب تولۇق ئوقۇلغاندىن كېيىن ئاپتوماتىق سائىلغا قايتىدۇ؛ HTTP/2 ئۇلىنىشلىرى سائىت بويىچە داۋاملىق تۇرۇپ قايتا ئىشلىتىلىدۇ.
- پروتوكول ئاپتوماتىق كېلىشىش: TLS `AlpnPolicy` بويىچە `h2` ۋە `http/1.1` نى تەمىنلەيدۇ، تىزىم تۇتۇشتىن كېيىن `alpn_protocol` غا قاراپ كۆپ يوللۇق ياكى ئۇچۇر ئۇلىنىشىنى تاللايدۇ؛ ئاق تېكىستتا HTTP/2 نىڭ ئالدىن بىلىمى بىۋاسىتە ئىشلىتىلىدۇ۔
- نۆل كوپىلاش يۈكلىش: `.body_file(file, offset, len)` ئاق تىل ياكى يادرە يۈكلەش ئۇلىنىشىدا `send_file` دىن ئۆتىدۇ؛ ئىشلىتىكۈچى ھالىتى TLS دە ئاپتوماتىق شىفىرلىق ئوقۇش-يازغۇچىغا قايتىدۇ، ھەرگىز يازما مۇداپىئىسىنى ھالقىمايدۇ.
- نۆل كوپىلاش ئېلىش: HTTP/2 نىڭ `chunk_managed` سائىللىق كادىر پارچىسىنى بىۋاسىتە قايتۇرىدۇ؛ HTTP/1.1 ئۇلىنىش ئوقۇش تېرىزىسىدىن بىر مۇنۇچ كوپىلاپ ئانان تېرىزىنى قايتۇرىدۇ.
- يەككە كۆرۈنمە ئوتتۇرا قاتلام: `AsyncFn`، `Next`، `pipe` ۋە `Middleware` نۆل قۇتۇلاش بۇرىلۇقىنى ھاسىل قىلىدۇ، قايتىلاش، ۋاقىت چىقىش ۋە دەلىل ئالدى قىسىملىرى ھەممىسى تەرجىمەلىنىش مەزگىلىدە ئىچكى ئورۇنلاشتۇرۇلىدۇ.
- قاتتىق ئۇچۇر مۇداپىئىسى: زىتلىقلۇق `Content-Length`، `Transfer-Encoding` بىلەن `Content-Length` نىڭ تۇلۇن تۇرۇشى، obs-fold قاتارلىق تەلەپ ساقچىلىق خەۋپى ھەممىسى رەت قىلىنىدۇ.
- تاللاشقان JSON: پەقەت `json` خوسۇسى قوزغىتىلغاندا `sonic-rs` كىرىلىدۇ، تەۋرىە قۇرۇلۇشتا JSON باغلىنىشى يوق.

## تېز باشلاش

تۆۋەندىكى مىسال `examples/req_basic.rs` گە مۇناسىۋەتلىك، ئېنىق سىمۇلياتسىيە تەرىپىدە ھاياتلىق سېرۋېرنى قوزغىتىدۇ، ئارقىمۇ-ئارقىدىن قايتىلاش ئوتتۇرا قاتلامى، دەلىل ئالدى ئوتتۇرا قاتلامى، خېت ئالاھىدىلىكىدىكى `get`/`post` ۋە `into_buf` نى كۆرسىتىدۇ.

```rust
//! ئېنىق سىمۇلياتسىيە تەرىپىدە ئىجرا قىلىنىدىغان HTTP/1.1 كۆرسىتىلىشى۔
//!
//! ئۇلارما ئالدى بىلەن جەريان ئىچىدە ھاياتلىق سېرۋېرنى قوزغىتىدۇ، بىرىنچى جاۋابنى ئۇمۇمىي قېسىپ قايتىلاش ئوتتۇرا قاتلامىغا ئىش بېرىدۇ،
//! ئانان تىپى بار ئىستىمالچى ۋە خېت ئالاھىدىلىكىدىكى قولايلىق فۇنكسىيە ئارقىلىق تەلەپلەرنى يۆتكەيدۇ۔
//! پۈتۈن جەرياندا ھەقىقىي سوكرېتنى تۇتالماستىن، شۇڭا ھەر قانداق پلاتفورمىدا دەرھال تاماملىغىلى بولىدۇ۔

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

/// كۆرسىتىلىش سېرۋېرى بىر قېتىمدا ئوقۇيدىغان ئەڭ چوڭ بىت سانى.
const READ_CHUNK: usize = 4096;

/// ئۇلىنىش نورمال بولغاندىن كېيىن سېرۋېر قايتۇرىدىغان جاۋاب تەنى.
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

    // بىرىنچى تەلەپ قېسىلغان جاۋابقا ئۇچرايدۇ، قايتىلاش ئوتتۇرا قاتلامى يېڭى ئۇلىنىش ئاچقاندىن كېيىن مۇۋفەقىيەتلىك بولىدۇ.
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

    // ئالدى ئوتتۇرا قاتلامى ئاددىي تەلەپكە بىر قىسىم تاقاشىدۇ.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // قولايلىق يول خېت ئالاھىدىلىكىدىكى تەۋرىە ئىستىمالچىنى ئىشلىتىدۇ.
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

    // ئوتتۇرا قاتلام قۇرغۇچى پەقەت ئاددىي قىممەت؛ بۇ سىرت پەقەت ئىستىمالچىنى ئىگەللىمىسىمۇ ئالدى ياردەم قىممىتىنى قۇرغىلى بولىدۇ دېگەننى كۆرسىتىدۇ.
    let _mid = header_mid("x-example", "value");
  });
}

/// تېخىمۇ كۆپ بىتنى `buf` غا يازىشنى داۋاملاشتۇرىدۇ، كىرگۈزۈش تاماملىنغاندا `false` قايتۇرىدۇ.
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

/// بىر تەلەپ ئالدىنى ئوقۇپ ئۇزۇنلۇقىنى قايتۇرىدۇ.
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

/// ھاياتلىق تەلەپكە مۇلازىمەت كۆرسىتىدۇ؛ بىرىنچى جاۋاب ئۇمۇمىي قېسىلىدۇ.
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

## خوسۇس ئالماشتۇرغۇچ

تەۋرىە ھېچقانداق تاللاشقان باغلىنىشنى قوزغىمايدۇ.

- `json`: `sonic-rs` كودلاش-دېكودلاشنى قوزغىتىدۇ، `.json_body()`، `Response::json()` ۋە `DefaultResponse::json()` قوشۇلىدۇ.
- `tls`: `hio_tls` ۋە `rustls` نى قوزغىتىدۇ، HTTPS، ALPN كېلىشىش ۋە `ClientBuilder::with_tls_cfg` قوشۇلىدۇ.
- `ktls`: `tls` ئۈستىدە TLS يازما قەۋىتىنى Linux يادىرىغا بەرىدۇ، تىزىم تۇتۇشتىن كېيىن ئۇلىنىش تېخى ئىشلىتىكۈچى ھالىتى TLS ھالىتىنى ئىگىلىمايدۇ؛ يادرە `tls` مودۇلىنى يۈكلەمىگەن بولسا ئاپتوماتىق ئىشلىتىكۈچى ھالىتىگە قايتىدۇ.

`Cargo.toml` نىڭ باغلىنىشلىرى ئىچىدە كېرەكلىككە قاراپ ئېچىلىدۇ، مەسىلەن JSON بىلەن TLS نى بىللە قوزغىتىش: `features = ["json", "tls"]`.

## ئىستىمالچى

`ClientBuilder::new(driver)` بىر سۆرەتكۈچنى قوبۇل قىلىدۇ، قۇرغۇشتىن كېيىن كوپىلاشقا بوغۇلغان `Client` ھاسىل بولىدۇ. كوپىلاش پەقەت بىر قېتىم ئىشارە سانىنى ئاشۇرىدۇ، ھەممە قول تىزگىنى ئۇلىنىش سائىلى، تەھلىلگۈچ ۋە TLS تەرتىپلىمىسىنى ئورتاق ئىشلىتىدۇ.

كۆپ ئىشلىتىلىدىغان تەرتىپلىمىلەر:

- `with_timeout(Duration)`: پۈتۈن تەلەپنىڭ تەۋرىە ۋاقىت چەكلىمىسى، `.timeout()` تەلەپكە قاراپ ئالماشتۇرالايدۇ.
- `with_pool_cfg(PoolCfg)`: ھەر بىر سائىت ۋە جۇملىلىق بوش ئۇلىنىش چەكلىمىسى، بوش ياشاش ۋاقتى.
- `with_alpn(AlpnPolicy)`: `Http1Only`، `Auto` ياكى `H2PriorKnowledge`.
- `with_default_header(name, value)`: تەلەپتە بۇ قىسىم يوق بولسا تاقاشىدۇ.
- `with_max_redirect(u32)`: تەۋرىە 5؛ 0 گە قويسا قايتا يۆنەلتىشنى ئەگلىمەيدۇ.
- `with_resolver(Resolver)`: تەۋرىە DNS تەھلىلگۈچىنى ئالماشتۇرىدۇ.
- `with_clock(Rc<dyn Clock>)`: بوش ۋاقىت بەلگىسى ئىشلىتىدىغان سائەتنى ئالماشتۇرىدۇ، ئېنىقلىق سىناقلاشتا سىمۇلياتسىيە سۆرەتكۈچنى كىرگۈزىدۇ.
- `with_tls_cfg(ClientConfig)`: چاقىرغۇچى قۇرغان rustls تەرتىپلىمىسىنى ئىشلىتىدۇ؛ قۇرغۇشتا يەنىلا `alpn_protocols` نى قاپلايدۇ ۋە ئاقار ئاچقۇچ ئېلىشنى قوزغىتىدۇ.
- `with_root_cert(der)`: تەۋرىە تەرتىپلىمىسىگە بىر DER ئىشەنچ ئاساسىنى قوشىدۇ.

تەۋرىە TLS تەرتىپلىمىسىدىكى يىلتىز گۋاھنامە توپلىمى بوش، HTTPS دا ئىشەنچ ئاساسى ياكى تولۇق تەرتىپلىمىنى ئاشكارى قىلماقچىلىق كېرەك، بولمىسا تىزىم تۇتۇش سېرۋېر گۋاھنامىسىنى دەلىللەشكە بولمىغانلىقتىن مەغلۇپ بولىدۇ.

```rust
// system_root_li() ئامېل گۋاھنامە سائىلىنى ئوقۇيدۇ، CertificateDer تىزىملىكىنى قايتۇرىدۇ.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// يەنە پەقەت .with_root_cert(der) نى چاقىرىپ يەككە ئىشەنچ ئاساسىنى قوشقىلى بولىدۇ.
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

`Client` دا `get`، `post`، `put`، `delete`، `head` ۋە `request(method, url)` بار. `RequestBuilder` نىڭ مېتودلىرى ھەممىسى زەڃىرلىك:

- `header(name, value)`: قىسىم قوشىدۇ، ئاتى بىرلىكتە كىچىك ھەرفكە ئايلاندۇرۇلىدۇ.
- `body_buf(impl IoBuf)`: كۆرۈنەرلىك ئالدىنى يادىئە تەن قىلىپ كوپىلايدۇ۔
- `body_local(LocalBuf)`: يادىئە تەننى بىۋاسىتە تاپشۇرىدۇ، تېخى كوپىلانمايدۇ۔
- `body_file(file, offset, len)`: ھۆججەت ئارىلىقىنى تەلەپ تەن قىلىدۇ۔
- `timeout(Duration)`: بۇ تەلەپنىڭ ۋاقىت چەكلىمىسىنى قاپلايدۇ۔
- `json_body(&T)`: JSON تەنگە تەرتىپلەپ مەزمۇن تىپىنى بەلگىلەيدۇ۔
- `send()`: تەۋرىە بۇرىلۇقتىن يۆتكەيدۇ۔
- `send_with(mid)`: `Client::execute` نىڭ سىرتىدا يەنە بىر قاتلام ئوتتۇرا قاتلام بىلەن ئوراپ يۆتكەيدۇ۔
- `into_request()`: پەقەت URL نى تەھلىل قىلىپ `Request` قايتۇرىدۇ، ئۆزىڭىز تەرتىپلىگەن مۇلازىمەت بىرىكتۈرۈشىگە قولايلىق۔

`Response` دا تۆۋەندىكىلەر بار:

- `status()`: `StatusCode`، `is_success()`، `is_redirection()`، `is_client_error()`، `is_server_error()` ۋە `is_informational()` بىلەن.
- `header(name)`: ئات بويىچە بىرىنچى قىسىمنى ئىزدەيدۇ، چوڭ-كىچىك ھەرگە سەزگۈر ئەمەس۔
- `header_li()`: سىرتلىق تەرتىپ بويىچە بارلىق قىسىم كۆرۈنمىسىنى قايتۇرىدۇ۔
- `chunk_managed()`: كېلەركى `LocalBuf` پارچىسىنى قايتۇرىدۇ، تاماملىنغاندا `None` قايتۇرىدۇ۔
- `into_buf()`: قالغان جاۋاب تەننى بىر `LocalBuf` كە توپلايدۇ۔
- `json::<T>()`: قالغان جاۋاب تەننى JSON غا دېكودلايدۇ۔

تەلەپ تەن ۋە ھالەت كودى تىپلىرى ماس ھالدا `Body`، `Method`، `StatusCode` ۋە `HeaderPair`؛ `Method::custom` RFC 9110 نىڭ token گىرامماتىكىسى بويىچە ئۆزگەرتىلگەن مېتودنى تەكشۈرىدۇ۔

## ئوتتۇرا قاتلام

ئوتتۇرا قاتلام `AsyncFn` ئاساسىدا: مۇلازىمەت ھەر قانداق `AsyncFn(Request) -> Result<Response>`، ئوتتۇرا قاتلام بولسا `AsyncFn(Request, Next<&S>) -> Result<Response>`؛ `pipe` بۇ ئىككىسىنى بىرىكتۈرىدۇ، `Middleware` بىرىكتۈرۈش نەتىجىسىنى داۋاملىق ئوراپ، پۈتۈن زەڃىردە دىنامىك تارقات يوق۔

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

تەرتىپلىمىنى ساقلاش كېرەك بولغان ئوتتۇرا قاتلام `Mid` بىلەن ئىجرا قىلىنىدۇ: ئۇنىڭ `run` مېتودى ئىچكى مۇلازىمەتنى گېنېرۇس پارامېتىر قىلىپ قويىدۇ، شۇڭا ياردەم فۇنكسىيىسى مۇلۇم مۇلازىمەت تىپىنى ئاتىلاشتۇرمىسىمۇ، يەنىلا تولۇق يەككە كۆرۈنمە بولىدۇ۔

- `retry_mid(RetryCfg)`: پەقەت ئىدېمپوۋېنت مېتودلارنى قايتىلايدۇ؛ تەۋرىە ئىككى قېتىم قايتىلايدۇ۔ `RetryCfg` دا `with_max_retry`، `with_delay`، `with_backoff` ۋە `with_retry_if` قوللىنىلىدۇ، ئىچكى قارار `UnexpectedEof`، ئۇلىنىش قايتا باشلاش، بۇزۇلغان بۇرۇق ۋە ۋاقىت چىقىشنى قاپلايدۇ۔ جاۋاب تەنى قايتا قويۇشقا بوغۇلمايدىغان تەلەپلەر (مەسىلەن ئېچىلغان ھۆججەت) قايتىلانمايدۇ۔
- `timeout_mid(Duration)`: بىر قېتىملىق تېرىلنىش ۋاقىت چەكلىمىسى، ۋاقىت ئۆتسە `ReqError::Timeout` قايتۇرىدۇ۔
- `header_mid(name, value)`: بۇ قىسىم يوق بولسا تاقاشىدۇ۔
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` نى تاقاشىدۇ۔

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` ئەسلى `AsyncFn` ئوتتۇرا قاتلامىغا تۇتاشىدۇ، `Middleware::with_mid` `Mid` قۇرغۇچىغا تۇتاشىدۇ، بۇ ئىككىسى ئالماشتۇرۇپ زەڃىرلىك بىرىكتۈرۈلىدۇ۔

## خېت ئالاھىدىلىكىدىكى تەۋرىە ئىستىمالچى

`install_default_client(client)` مۇلۇم ئىستىمالچىنى جارىلان خېتكە ئورنىتىدۇ، `clear_default_client()` پاكىزلايدۇ. شۇندىن كېيىن ئېرىن فۇنكسىيىلىرىنى بىۋاسىتە چاقىرالايسىز، ئىستىمالچىنى ئاشكارى قىلماقچىلىق ئىگىلىمەسلىمۇ بولىدۇ:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ئېرىن فۇنكسىيىلەر `get`، `post`، `put`، `delete`، `head` ۋە `request(method, url)` نى ئۆزىگە ئالىدۇ، `DefaultRequestBuilder` قايتۇرىدۇ، يۆتكىلىپ بولغاندا `DefaultResponse` ھاسىل بولىدۇ۔ تەۋرىە ئورنى `thread_local! { LazyCell<RefCell<Option<...>>> }` بىلەن ساقلىنىدۇ، ئىشلىتىلمىگەندە ئورۇن تەقسىملىنمەيدۇ۔

بۇ قولايلىق يول مۇلۇم سۆرەتكۈچ تىپىنى ئېتىۋېتىشنى تەلەپ قىلىدۇ، شۇڭا ھەر قېتىم چاقىرىشتا يەرلىك future نى بىر قۇتۇدا ئورنىتىدۇ؛ تىپى بار `Client` ۋە پۈتۈن ئوتتۇرا قاتلام بۇرىلۇقى نۆل قۇتۇلاشتا ساقلىنىدۇ۔ ئىستىمالچى ئورنىتىلمىغاندا يۆتكەش `ReqError::NoDefaultClient` قايتۇرىدۇ۔

## ئۇلىنىش قايتا ئىشلىتىش ۋە پروتوكول كېلىشىش

HTTP/1.1 ئۇلىنىشلىرى سائىت بويىچە `ConnPool` غا قويۇلىدۇ۔ جاۋاب تەن تولۇق بوشىتىلغان ۋە `keep-alive` كۈچلۈك بولسا، ئىجاراتى `mark_reusable` بىلەن سائىلغا قايتىدۇ؛ ئالدىن تاشلانغان، پروتوكول خاتالىقى ياكى ۋاقىت چىقىش ئۇلىنىشلىرى بىۋاسىتە يېپىلىدۇ۔ ئىجرا قىلغۇچىدىكى 1 Hz قايتۇرۇش سىيرىسى ۋاقتى ئۆتكەن بوش ئۇلىنىشلارنى پاكىزلايدۇ، `Client::idle_conn_cnt()`، `idle_site_cnt()` بىلەن سائىل ھالىتىنى كۆرۈشكە بولىدۇ۔

HTTP/2 ئۇلىنىشلىرى سائىت بويىچە يەككە يادرو خەرىتىسىدە ساقلىنىدۇ، ئوخشاش ئۇلىنىشتىكى كۆپ تەلەپلەر ھەر بىرى مۇستەقىل `H2Stream` نى ئىگىلەيدۇ۔ ئۇلىنىش `GOAWAY` قوبۇل قىلغاندا، يۆتكىلىش مەغلۇپ بولغاندا ياكى يېپىلغاندا، كېلەركى ئىزدەشتە ئۇنى يۆلەپ كېرەكلىك بولسا يېڭى قۇرىدۇ؛ خەرىتەدە سائىت چەكلىمىسى بار، ئېشىپ كەتسە ئالدى بىلەن ئىشلىتىشكە بوغۇلمايدىغان ئۇلىنىشلار سىرتقىلىنىدۇ۔

پروتوكولنى تاللاشتا:

- ئاق تېكىست بىلەن `H2PriorKnowledge`: `TcpStream` نى بىۋاسىتە بۆلۈپ، HTTP/2 ئالدىن بىلىمى يۆتكىلىدۇ۔
- ئاق تېكىست بىلەن باشقا سىياسەت: HTTP/1.1 ئىشلىتىلىدۇ۔
- TLS: تىزىم تۇتۇشتىن كېيىن ALPN نى ئوقۇيدۇ؛ `h2` كېلىشىلگەن بولسا TLS ئاقىرى ھەم بۆلۈنۈپ HTTP/2 گە ئۆتىدۇ، ئەمما كەلمىسە HTTP/1.1 ئىشلىتىلىدۇ۔

URL ئۇيۇندى IPv4 ياكى IPv6 ھەقىقىي قىممەت بولسا بىۋاسىتە ئۇلىنىدۇ، DNS سوراقلىشى ئېچىلمايدۇ؛ باشقا ئۇيۇندىلار RFC 8305 نىڭ Happy Eyeballs v2 بويىچە قىلىنىدۇ: AAAA بىلەن A سوراقلىشىنى پاراللېل ئېلىپ بېرىدۇ، ئائىلە بويىچە ئالماشتۇرۇپ تەرتىپلەيدۇ، ھەر 250 مىللىسېكۇنتتە كېلەركى ئۇلىنىشنى ئېچىدۇ، بىرىنچى مۇۋفەقىيەتلىك بولغىنى غەلىبە قىلىپ قالغان سىناقلىرىنى بىكار قىلىدۇ۔ بىر ئائىلە سوراقلىشى مەغلۇپ ياكى بوش بولسىمۇ يەنە بىر ئائىلىنى توختىتمايدۇ۔

قايتا يۆنەلتىش تەۋرىە ئەڭ كۆپ 5 قېتىم، 301، 302، 303، 307، 308 نى قوللىنىدۇ۔ 303 ۋە 301/302 نىڭ ئىدېمپوۋېنت ئەمەس تەلەپلىرى `GET` كە ئايلاندىرۇلۇپ تەلەپ تەنى تاشلىنىدۇ، بىلەن ئۇ تەلەپ تەنىنى تەسۋىرلىگەن قىسىملار ئۆچۈرىلىدۇ؛ 307/308 مېتود ۋە قايتا قويغىلى بولىدىغان تەلەپ تەننى ساقلايدۇ، قايتا قويغىلى بولمىسا جاۋابنى ئەسلى ھالىتىدە قايتۇرىدۇ۔ سېلىشتۇرمىلىق `Location` RFC 3986 بويىچە بىرىكتۈرۈلىدۇ، `#fragment` قاتارلىق پەقەت پارچە سىلانچىلار جارىلان يول ۋە سوراقلۇق تىزىملىكنى ساقلايدۇ، قىتا بۇيۇرۇم ئۆتۈش `authorization`، `cookie`، `proxy-authorization` ۋە كۆن `host` قىسىملىرىنى ئۆچۈرىدۇ۔ قېتىم سانى تاماملىنسە `ReqError::TooManyRedirect` قايتۇرىدۇ؛ `with_max_redirect` نى 0 گە قويسا ئەگلىمەيدۇ، بىۋاسىتە `3xx` جاۋابنى قايتۇرىدۇ۔

## مودۇل قۇرۇلمىسى

- `src/client.rs`: ئىستىمالچى، قۇرغۇچى، تەلەپ ۋە جاۋاب، تەۋرىە ئىستىمالچى ۋە پروتوكول تارقات۔
- `src/mid.rs`: `AsyncFn` ئوتتۇرا قاتلام، `Next`، `pipe`، `Middleware` ۋە قايتىلاش، ۋاقىت چىقىش، ئالدى تاقاش۔
- `src/auth.rs`: URL تەھلىل ۋە 24 بىت ئىچكى authority۔
- `src/pool.rs`: سائىت ۋە جۇملىق بويىچە كونترول قىلىنغان بوش ئۇلىنىش سائىلى ۋە قايتۇرۇش سىيرىسى۔
- `src/h1.rs`: HTTP/1.1 ئۇچۇر سىناقلاش، ئالدى تەھلىل، پارچە دېكودلاش ۋە تەلەپ كودلاش۔
- `src/hpack.rs`: RFC 7541 تۇراقلىق جەدۋىل، ئۆلچەملىك Huffman كودلاش-دېكودلاش ۋە 4 KB دىنامىك جەدۋىل۔
- `src/h2.rs`: RFC 9113 كادىر كودلاش-دېكودلاش، ئىككى تەرەپلىك ئاقار كونترول، ئاقار ھالەت ماشىنىسى ۋە ئۇلىنىش كىرىش ئىشىكى۔
- `src/error.rs`: بىرلىك `ReqError`، باغلىنىش خاتالىقلارنى ئاشكارى يۆتكەش۔
- `tests/client.rs`: HTTP/1.1، HTTP/2، ھۆججەت يۈكلىش، قايتا يۆنەلتىش، JSON، ئوتتۇرا قاتلام، تەۋرىە ئىستىمالچى ۋە TLS ئۇچ-ئۇچ ئىجتىماعلىرى۔
- `tests/h2.rs`: HPACK كودلاش-دېكودلاش، كادىر ھالەت ماشىنىسى، ئاقار كونترول، بىكار قىلىش ۋە ئايغىزلىتىش رېگرېسسىيە ئىجتىماعلىرى۔
- `tests/miri_mem.rs`: بىكار قىلىش، يېرىم پاكېت قايتىلاش، يۈز ئاقار بىكار قىلىش، قايتۇرۇش نۆلگە قايتىش ۋە مىڭ ئۇلىنىش زىچلىق تەكشۈرۈش۔

## سىناقلاش

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` نىڭ سىمۇلياتسىيە بۆلۈمى Miri نىڭ Tree Borrows ۋە قاتتىق مەنبە تەكشۈرۈش ئاستىدا ئىجرا قىلىنىدۇ؛ ھەقىقىي لۇپباك بۆلۈمى Linux بىلەن macOS دا مىڭ دانە ھاياتلىق ئۇلىنىش قۇرىدۇ، `ktls_cnt`، `user_tls_size`، `rss_delta_kb` ۋە `kb_per_conn` نى چىقىرىدۇ، ۋە تەسۋىرلىگۈچى سانىنىڭ باشلانغۇچقا قايتقانلىقىنى دەلىللەيدۇ۔ Linux تە `ktls` قوزغىتىلغان ۋە يادرە `tls` مودۇلى يۈكلەنگەن بولسا، `ktls_cnt` 1000 بولۇشى كېرەك، `user_tls_size` 0 بولۇشى كېرەك؛ ئەكسىچە ئىشلىتىكۈچى ھالىتى TLS غە قايتىدۇ، ھەر ئۇلىنىش 2 KB دىن ئاز ئورۇن ئىگىلەيدۇ۔
