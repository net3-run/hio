[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

کڵیانی HTTP ێکی لۆکالی هێڵی hio.

ئەو URL، پوڵی پەیوەندی، ڕاپۆرتی HTTP/1.1، چەندەها ڕێڕەوی HTTP/2، HPACK، DNS، TLS و JSON لە هەمان قاتدا کۆدەکاتەوە، بەڵام هەر بەشێک سەربەخۆیە: هەر پەیوەندییەک تەنیا بۆ یەک کرۆ کەوتووە، دۆخ بە `Rc`، `RefCell`، `Cell` بەڕێوە دەچێت، و ڕێڕەوی گەرم هیچ قفڵ و کردەوەی ئاتۆمی نییە.

قاتی سەرەوە دەتوانێت وەک کڵیانی ئاسایی `get`، `post` و `.await` بنووسێت، قاتی خوارەوە هەر پوڵی پەیوەندییەکی یەککرۆیی و پەیوەندییە چەندەها ڕێڕەوە بەکاردەهێنێتەوە؛ مۆدیالوورەکان بە ڕێکەوتی `AsyncFn` ڕۆستی 2024 کۆدەکرێنەوە، هەموو زنجیرەکە لە کاتی کۆمپایلکردن ڕێکخراو دەکرێت، و `Box<dyn ...>` دروست ناکات.

## تایبەتمەندی سەرەکییەکان

- یەککرۆیی بێ قفڵ: پوڵی پەیوەندی، خشتەی ڕەوت، پەنجەرەی بار هەموو بە خاوەنداریی هێڵ مۆدێل کراون، و لە نێوان کرۆکاندا پەڕاوا ناکرێن.
- بەکارهێنانەوەی پەیوەندی: پەیوەندییە خاوێنەکانی HTTP/1.1 بەپێی سایت پەڕاوا دەکرێن، دوای تەواوکردنی ڕەسپۆنی `keep-alive` بە شێوەیەکی ئۆتۆماتیکی دەگەڕێنەوە پۆل؛ پەیوەندییەکانی HTTP/2 بەپێی سایت جێگیر دەبنەوە و بەکار دەهێنرێنەوە.
- ڕاهەڵاستنی ئۆتۆماتیکی پرۆتۆکۆڵ: TLS بەپێی `AlpnPolicy`، `h2` و `http/1.1` پێشکەش دەکات، دوای دەستپێکردن بەپێی `alpn_protocol` هەڵبژاردنی چەندەها ڕێڕەو یان پەیوەندیی ڕاپۆرت دەکات؛ ڕووکاری ڕاستەقینە دەتوانێت ڕاستەوخۆ زانیاری پێشوەختی HTTP/2 بەکاربەخات.
- بارکردنی بەبێ کۆپی: `.body_file(file, offset, len)` لەسەر پەیوەندییە ڕاستەقینەکان یان ئەوانەی بارەکەیان بۆ کرناڵ گواسترایتەوە، لە ڕێگەی `send_file` تێدەپەڕێت؛ لە TLS ڕەوتی بەکارهێنەرەوە بە شێوەیەکی ئۆتۆماتیکی دەگەڕێتەوە بۆ خوێندنەوە و نووسینی فەرمانڕەوایی، هەرگیز پاراستنی ڕیکۆرت ناکەوێت.
- وەرگرتنی بەبێ کۆپی: `chunk_managed` ی HTTP/2 بە ڕاستەوخۆیەوە بەشەکانی چوارچێوەی پۆلکراو دەگەڕێنێتەوە؛ HTTP/1.1 یەک کۆپی لە پەنجەرەی خوێندنەوەی پەیوەندی وەردەگرێت و ڕاست لە دواییدا پەنجەرەکە دەگەڕێنێتەوە.
- مۆدیالووری ڕێکخراو: `AsyncFn`، `Next`، `pipe` و `Middleware` پایپێکی بێ بۆکسکردن دروست دەکەن، هەوڵدانەوە، کۆتایی کات و سەرپاڵی ناسنامە هەموو لە کاتی کۆمپایلکردن inline دەکرێن.
- پاراستنی سەختی ڕاپۆرت: ململانێی `Content-Length`، هەبوونی `Transfer-Encoding` و `Content-Length` لە تەنیشت یەکتر، obs-fold و مەترسییەکانی بڕدنی دەرەکی داواکردن هەموو ڕەت دەکرێنەوە.
- JSON ێکی هەڵبژاردنی: تەنیا کاتێک تایبەتمەندی `json` چالاک بێت `sonic-rs` تێدەخایەنرێت، بچووککردنەوەی بنەڕەتی هیچ سەرنجی JSON نییە.

## دەستپێکردنی خێرا

نموونەی خوارەوە لەگەڵ `examples/req_basic.rs` تێکەڵاوە، لەسەر دواپەیمانی مۆدێلی دیاریکراو سێرڤەرێکی جێگیر دەستپێدەکات، بە ڕیز هەوڵدانەوەی مۆدیالوور، سەرپاڵی ناسنامەی مۆدیالوور، `get`/`post` ێکی لۆکالی هێڵ و `into_buf` پیشان دەدات.

```rust
//! نمایشی HTTP/1.1 کە لەسەر دواپەیمانی مۆدێلی دیاریکراو دەڕوات.
//!
//! بەرنامە سەرەتا لە ناو پرۆسەکەدا سێرڤەرێکی جێگیر دەستپێدەکات، بە ئامانج یەکەم ڕەسپۆن کورت دەکاتەوە بۆ ئەوەی مۆدیالووری هەوڵدانەوە کارێکی هەبێت،
//! لە دوایدا بە جیاواز بە کڵیانی تایبەتمەن و فەنکشنی خێرای لۆکالی هێڵ داواکردن دەنێرێت.
//! هەموو ڕووکارەکە هیچ سۆکێتی ڕاستەقینەیەک تێناگات، بۆیە لە هەر پلاتفۆرمێکدا بە خێرایی تەواو دەبێت.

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

/// زۆرترین بایت کە سێرڤەری نمایش لە یەک خوێندنەوەدا دەگرێت.
const READ_CHUNK: usize = 4096;

/// نەرمی ڕەسپۆن کە سێرڤەر دوای پەیوەندی ڕاستەوخۆ دەگەڕێنێتەوە.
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

    // یەکەم داواکردن لەگەڵ ڕەسپۆنێکی کورتکراوە ڕووبەڕوو دەبێتەوە، مۆدیالووری هەوڵدانەوە پەیوەندییەکی نوێ دەکرێتەوە و سەرکەوتوو دەبێت.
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

    // مۆدیالووری سەرپاڵ یەک خانەی بۆ داواکردنی ئاسایی تێدا دەخات.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // ڕێڕەوی خێرا کڵیانی بنەڕەتی لۆکالی هێڵ بەکاردەهێنێت.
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

    // دروستکەری مۆدیالوور تەنیا بەشێکی ئاساییە؛ ئەم هێڵە تەنیا پیشان دەدات کە بەبێ دەرەوتنی کڵیانت دەتوانرێت بەشی یارمەتیدەری سەرپاڵ دروست بکرێت.
    let _mid = header_mid("x-example", "value");
  });
}

/// بەردەوامبوون لە خوێندنەوەی زیاتری بایت و نووسینیان بۆ `buf`، کاتی کۆتایی داهات `false` دەگەڕێنێتەوە.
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

/// یەک سەرپاڵی داواکردن دەخوێنێتەوە و درێژییەکی دەگەڕێنێتەوە.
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

/// خزمەتگوزاری داواکردنی جێگیر؛ یەکەم ڕەسپۆن بە ئامانج کورت دەکرێتەوە.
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

## سووێچی تایبەتمەندی

بنەڕەت هیچ سەرنجی هەڵبژاردەیەک چالاک ناکرێت.

- `json`: چالاککردنی فەرمانڕەوایی و ڕووبەڕووبوونەوەی `sonic-rs`، زیادکردنی `.json_body()`، `Response::json()` و `DefaultResponse::json()`.
- `tls`: چالاککردنی `hio_tls` و `rustls`، زیادکردنی HTTPS، ڕاهەڵاستنی ALPN و `ClientBuilder::with_tls_cfg`.
- `ktls`: لەسەر `tls`، قاتی ڕیکۆرتی TLS دەباتە دەستی کرناڵی Linux، دوای دەستپێکردن پەیوەندی هەر خاوی TLS ڕەوتی بەکارهێنەر نییە؛ کاتێک کرناڵ مۆدیوولی `tls` نەباریت بێت بە شێوەیەکی ئۆتۆماتیکی دەگەڕێتەوە بۆ ڕەوتی بەکارهێنەر.

لە سەرنجی `Cargo.toml` بەپێی پێویست چالاک بکرێن، بۆ نموونە JSON و TLS لە کاتی یەکدا چالاک بکرێن: `features = ["json", "tls"]`.

## کڵیانت

`ClientBuilder::new(driver)` یەک درایڤ وەردەگرێت، دوای بچووککردنەوە `Client` ێکی کلۆنکراو بەدەست دێت. کلۆنکردن تەنیا یەک ژمارەی ڕاسپاردن زیاد دەکات، هەموو دەستەکان پوڵی پەیوەندی، ڕووبەڕووبوونەوە و ڕێکخستنی TLS یەکتریان دەکەون.

ڕێکخستنە باوەکان:

- `with_timeout(Duration)`: کاتی بنەڕەتی بۆ هەموو داواکردنەکە، `.timeout()` دەتوانێت بەپێی داواکردن جێگیر بکرێت.
- `with_pool_cfg(PoolCfg)`: بەرزترین ژمارەی پەیوەندییە خاوێنەکان بۆ هەر سایتێک و گەڵکی، کاتی جێگیری خاوێنی.
- `with_alpn(AlpnPolicy)`: `Http1Only`، `Auto` یان `H2PriorKnowledge`.
- `with_default_header(name, value)`: کاتێک داواکردن ئەو خانەیە نییە تێدا دەخات.
- `with_max_redirect(u32)`: بنەڕەت 5ە؛ کاتێک 0 لێنرێتەوە بەردەوامبوون لەگەڵ ڕەدایرێکت نییە.
- `with_resolver(Resolver)`: جێگرتنی ڕووبەڕووبوونەوەی بنەڕەتی DNS.
- `with_clock(Rc<dyn Clock>)`: جێگرتنی کاتژمێرەکەی بۆ خاوەندی کاتی خاوێن، لە تاقیکردنەوە دیاریکراوەکاندا درایڤی مۆدێلی دەنێرێت.
- `with_tls_cfg(ClientConfig)`: بەکارهێنانی ڕێکخستنی rustls ێکی دروستکراو لەلایەن ڕاسپێڕەرەوە؛ لە کاتی بچووککردنەوەدا هەر `alpn_protocols` جێگیر دەکرێت و بڕیاردنی ڕەیکەت جێگیر دەکرێت.
- `with_root_cert(der)`: یەک ئاڤێنەی ڕەواندنی DER بۆ ڕێکخستنی بنەڕەت زیاد دەکات.

کۆگاکان بۆ ڕێکخستنی بنەڕەتی TLS بەتاڵە، HTTPS پێویستە بە ڕووت ئاڤێنەی ڕەواندن یان ڕێکخستنی تەواو پێشکەش بکات، ئەگینا دەستپێکردن بە هۆی نەتوانینی پشکنینی ڕاپۆرتی سێرڤەر شکست دەخوات.

```rust
// system_root_li() کۆگای ڕاپۆرتی پلاتفۆرم دەخوێنێتەوە، لیستی CertificateDer دەگەڕێنێتەوە.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// دەتوانرێت تەنیا .with_root_cert(der) ڕاسپێریت بۆ زیادکردنی یەک ئاڤێنەی ڕەواندن.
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

`Client` `get`، `post`، `put`، `delete`، `head` و `request(method, url)` پێشکەش دەکات. فەنکشنەکانی `RequestBuilder` هەموو زنجیرەییەن:

- `header(name, value)`: خانەی زیاد دەکات، ناوەکان هەموو بۆ پیتی بچووک دەگۆڕدرێن.
- `body_buf(impl IoBuf)`: پێشەکی دەرنەکراوی بۆ نەرمی یادەوەر کۆپی دەکات.
- `body_local(LocalBuf)`: ڕاستەوخۆ نەرمی یادەوەر دەگوازێتەوە، هەرگیز کۆپی ناکات.
- `body_file(file, offset, len)`: ناوچەی فایل وەک نەرمی داواکردن بەکاردەهێنێت.
- `timeout(Duration)`: جێگرتنی کاتی ئەم داواکردنە.
- `json_body(&T)`: بۆ نەرمی JSON سیسەما دەکات و جۆری ناوەڕۆک دێت.
- `send()`: بە ڕێڕەوی بنەڕەت دەنێرێت.
- `send_with(mid)`: قاتێکی دیکەی مۆدیالوور لە دەرەوەی `Client::execute` دەکات.
- `into_request()`: تەنیا URL ڕووبەڕوودەکاتەوە و `Request` دەگەڕێنێتەوە، بۆ ڕێکخستنی خزمەتگوزاری تایبەتی.

`Response` پێشکەش دەکات:

- `status()`: `StatusCode`، لەگەڵ `is_success()`، `is_redirection()`، `is_client_error()`، `is_server_error()` و `is_informational()`.
- `header(name)`: یەکەم خانە بەپێی ناو دەدۆزێتەوە، بەبێ پەرەگای پیتە گەورەکان و بچووکەکان.
- `header_li()`: هەموو خانەکان بە ڕیزبەندی ڕووبەڕووبوونەوە دەگەڕێنێتەوە.
- `chunk_managed()`: داهاتوو `LocalBuf` یشی دەگەڕێنێتەوە، کاتی کۆتایی `None` دەگەڕێنێتەوە.
- `into_buf()`: ماوەی نەرمی ڕەسپۆن کۆدەکاتەوە بۆ یەک `LocalBuf`.
- `json::<T>()`: ماوەی نەرمی ڕەسپۆن بۆ JSON ڕووبەڕوودەکاتەوە.

جۆری نەرمی داواکردن و کۆدی دۆخ تەنیا `Body`، `Method`، `StatusCode` و `HeaderPair`؛ `Method::custom` بە ڕێکەوتی توکنی RFC 9110 ڕاستی ڕایدی تایبەتی پشکنین دەکات.

## مۆدیالوور

مۆدیالوورەکان لەسەر `AsyncFn` بنەڕەت پێکدێن: خزمەتگوزاری هەر `AsyncFn(Request) -> Result<Response>` یەکە، مۆدیالوور `AsyncFn(Request, Next<&S>) -> Result<Response>`ە. `pipe` هەردووکیان کۆدەکاتەوە، `Middleware` ئەنجامی ڕێکخستنی بەردەوام دەپچینێتەوە، هەموو زنجیرەکە هیچ پەڕاوەی داینامیکی نییە.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

مۆدیالوورەکانی پێویستە ڕێکخستن بپارێزن بە `Mid` جێبەجێ دەکرێنەوە: فەنکشنی `run` ەکی ناوەوەی خزمەتگوزاری وەک پارامەتری ژانەریک بەکاردەهێنێت، بۆیە فەنکشنە یارمەتیدەرەکان پێویست ناکات جۆری تایبەتی خزمەتگوزاری ناسنامە بکەن، هێشتا بە تەواوی ڕێکخراون.

- `retry_mid(RetryCfg)`: تەنیا ڕایدەکانی ئەدێمپۆتنت هەوڵدانەوەی هەیە؛ بنەڕەت دوو جار هەوڵدانەوە. `RetryCfg` پشتگیری `with_max_retry`، `with_delay`، `with_backoff` و `with_retry_if` هەیە، پشکنینی ناوخۆیی `UnexpectedEof`، ڕێکخستنەوەی پەیوەندی، شکاندنی پەیوەندی و کۆتایی کات دەگرێتەوە. داواکردنەکانی نەرمی ڕەسپۆنی نەدرایەوە (وەک فایلێکی کردنوو) هەوڵدانەوەیان نییە.
- `timeout_mid(Duration)`: کاتی هەوڵدانەوەی تاک، کاتێک کات تێپەڕێت `ReqError::Timeout` دەگەڕێنێتەوە.
- `header_mid(name, value)`: کاتێک ئەو خانەیە نییە تێدا دەخات.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` تێدا دەخات.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` مۆدیالووری ڕەسەنی `AsyncFn` دەگرێت، `Middleware::with_mid` دروستکەری `Mid` دەگرێت، هەردووکیان دەکرێن بە شێوەیەکی گۆڕەپانی زنجیرەیی کۆبکرێنەوە.

## کڵیانی بنەڕەتی لۆکالی هێڵ

`install_default_client(client)` یەک کڵیانی تایبەت بەسەر هێڵی ئێستای دا دەنێرێت، `clear_default_client()` تەواو دەبەسێت. دوای ئەوە دەتوانرێت ڕاستەوخۆ فەنکشنە ئازادەکان ڕاسپێریت، پێویست ناکات ڕاستەوخۆ کڵیانت ڕادەرەوتیت:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

فەنکشنە ئازادەکان لەناودا `get`، `post`، `put`، `delete`، `head` و `request(method, url)` هەیەن، `DefaultRequestBuilder` دەگەڕێنێتەوە، دوای ناردن `DefaultResponse` بەدەست دێت. شوێنی بنەڕەت بە `thread_local! { LazyCell<RefCell<Option<...>>> }` پارێزراوە، کاتێک بەکارناهێنرێت هیچ جێگایەک بەتاڵ ناکرێت.

ئەم ڕێڕەوی خێرایە پێویستە جۆری درایڤی تایبەت لادەگرێت، بۆیە هەر جارێک ڕاسپێردن یەک future ێکی ناوخۆیی بۆکس دەکات؛ `Client` ێکی جۆردار و هەموو پایپە مۆدیالوورەکە بێ بۆکس دەمێننەوە. کاتێک کڵیانت دانەنرێت ناردن `ReqError::NoDefaultClient` دەگەڕێنێتەوە.

## بەکارهێنانەوەی پەیوەندی و ڕاهەڵاستنی پرۆتۆکۆڵ

پەیوەندییەکانی HTTP/1.1 بەپێی سایت بۆ `ConnPool` دەنڕێن. کاتێک نەرمی ڕەسپۆن تەواو بەتاڵ بێت و `keep-alive` چالاک بێت، یاسا بە `mark_reusable` دەگەڕێتەوە پۆل؛ پەیوەندییەکانی بەردەوامبوونی پێشوەخت، هەڵەی پرۆتۆکۆل یان کۆتایی کات ڕاستەوخۆ داخراون. هێکی ڕاکێشان لەسەر جێبەجێکەری 1 Hz پەیوەندییە خاوێنە پاشەکشەکان ڕادەگرن، `Client::idle_conn_cnt()` و `idle_site_cnt()` دەکرێت دۆخی پۆل سەیر بکەن.

پەیوەندییەکانی HTTP/2 بەپێی سایت لە نەخشەیەکی یەککرۆیی دا دەپارێزن، چەند داواکردنێک لەسەر یەک پەیوەندی هەریەکەیان `H2Stream` ێکی سەربەخۆ هەیە. کاتێک پەیوەندی `GOAWAY` وەرگرێت، گوازاردن شکست بێت یان داخرا بێت، هەڵدەگەڕێتەوەی داهاتوو دەیسڕێتەوە و پێویست بەکاردێت نوێ دروست دەکات؛ لە نەخشەکەدا بەرزترین ژمارەی سایتەکان دیاریکراوە، کاتێک پەڕێتەوە سەرەتا پەیوەندییە نەدرایەوەکان ڕادەگرن.

کاتی هەڵبژاردنی پرۆتۆکۆڵ:

- ڕاستەقینە لەگەڵ `H2PriorKnowledge`: ڕاستەوخۆ `TcpStream` تەنەکان، ناردنی زانیاری پێشوەختی HTTP/2.
- ڕاستەقینە لەگەڵ پۆلیسی تر: بەکارهێنانی HTTP/1.1.
- TLS: دوای دەستپێکردن ALPN دەخوێنێتەوە؛ کاتێک `h2` ڕاهەڵاست ب

کاتێک ناوی URL IPv4 یان IPv6 ێکی نووسراوە بێت ڕاستەوخۆ پەیوەندی دەکرێت، هیچ پرسیاری DNS ناکرێن؛ ناوەکانی تر بە ڕێکەوتی Happy Eyeballs v2 ێکی RFC 8305 ڕوون دەکرێنەوە: پرسیاری AAAA و A بە وردەیی، ڕیزبەندی بە نێوان خێڵەکان، هەر 250 ملیشەکنێک پەیوەندییەکی داهاتوو دەکرێتەوە، یەکەمی سەرکەوتوو دەکێشێتەوە و هەوڵدانەکانی تر هەڵدەگیرێن. شکستی پرسیاری یەک خێڵ یان بەتاڵبوونەوەی هەرگیز خێڵی تر بەرهەم ناهێنێت.

ڕەدایرێکت بنەڕەت زۆرترین 5 پەڕە، پشتگیریی 301، 302، 303، 307، 308 هەیە. داواکردنە نائەدێمپۆتنتەکانی 303 و 301/302 بۆ `GET` دەگۆڕدرێن و نەرمی داواکردن لادەدرێت، لەگەڵ لابردنی خانەکانی تێگەیشتنی ئەو نەرمەدا؛ 307/308 ڕاید و نەرمی داواکردنی درایەوە دەپارێزن، کاتێک ڕایانە نەدرایەوە ڕەسپۆن بەبێ گۆڕانکردن دەگەڕێنرێتەوە. `Location`ی تەنیشت بەپێی ڕێکەوتنی RFC 3986 یەکدەگرێتەوە، ڕاگەیاندنی تەنیا جۆری `#fragment` ڕێڕەو و زنجیرەی پرسیاری ئێستا دەپارێزێت، ڕەدایرێکتی پێداچوونەوە سەرچاوە `authorization`، `cookie`، `proxy-authorization` و خانەی کۆنی `host` دەسڕێتەوە. کاتێک ژمارەی پەڕەکان تەواو بێت `ReqError::TooManyRedirect` دەگەڕێنێتەوە؛ کاتێک `with_max_redirect` بە 0 دانرێت بەردەوامبوون نییە، ڕاستەوخۆ ڕەسپۆنی `3xx` دەگەڕێنێتەوە.

## پێکهاتەی مۆدیوولەکان

- `src/client.rs`: کڵیانت، دروستکەر، داواکردن و ڕەسپۆن، کڵیانی بنەڕەتی و ڕەوتکردنی پرۆتۆکۆڵ.
- `src/mid.rs`: مۆدیالووری `AsyncFn`، `Next`، `pipe`، `Middleware` و هەوڵدانەوە، کۆتایی کات و تێخستنی سەرپاڵ.
- `src/auth.rs`: ڕوونکردنەوەی URL و authority ێکی 24 بایتی ناوەکە.
- `src/pool.rs`: پۆلی پەیوەندییە خاوێنەکانی کۆنترۆڵکراو بەپێی سایت و کۆی گشتی، و هێکی گەڕانەوە.
- `src/h1.rs`: وەرگرتنی ڕاپۆرتی HTTP/1.1، ڕوونکردنەوەی سەرپاڵ، ڕووبەڕووبوونەوەی بەشدارکردن و کۆدکردنی داواکردن.
- `src/hpack.rs`: خشتەی ستاتیکی RFC 7541، ڕووبەڕووبوونەوە و کۆدکردنی Huffman ێکی ڕێک و خشتەی داینامیکی 4 KB.
- `src/h2.rs`: ڕووبەڕووبوونەوە و کۆدکردنی چوارچێوەی RFC 9113، کۆنترۆڵی باری دوو ڕووکار، مۆشینی دۆخی ڕەوت و دەستەی پەیوەندی.
- `src/error.rs`: `ReqError` ێکی یەکگرتوو، هەڵەی سەرچاوە بە شێوەیەکی ڕوون ڕادەگوازێتەوە.
- `tests/client.rs`: ڕووداوەکانی HTTP/1.1، HTTP/2، بارکردنی فایل، ڕەدایرێکت، JSON، مۆدیالوور، کڵیانی بنەڕەتی و TLS ێکی سەرەتایە کۆتایی.
- `tests/h2.rs`: ڕووداوە گەڕاوچەکانی ڕووبەڕووبوونەوە و کۆدکردنی HPACK، مۆشینی دۆخی چوارچێوە، کۆنترۆڵی بار، هەڵگرتن و ڕاهێنانەوە.
- `tests/miri_mem.rs`: هەڵگرتن، هەوڵدانەوەی نیمچەپۆک، هەڵگرتنی سەد ڕەوت، گەڕانەوەی بۆ سفر و پشکنینی تێکڕای هەزار پەیوەندی.

## تاقیکردنەوە

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

بەشی مۆدێلی `tests/miri_mem.rs` لە ژێر ڕێکخستنی Tree Borrows و پشکنینی سەرچاوەی سەختی Miri دەڕوات؛ بەشی لۆپبیکی ڕاستەقینە لەسەر Linux و macOS هەزار پەیوەندی جێگیر دروست دەکات، `ktls_cnt`، `user_tls_size`، `rss_delta_kb` و `kb_per_conn` دەنووسێتەوە، و پشکنینی گەڕانەوەی ژمارەی دێسکرێتەر بۆ دۆخی سەرەتایی ڕادەﮔۆڕدرێت. کاتێک Linux ڕای `ktls` چالاک بێت و کرناڵ مۆدیوولی `tls` بار بکات، `ktls_cnt` دەبێت 1000 بێت، `user_tls_size` دەبێت 0 بێت؛ ئەگینا دەگەڕێتەوە بۆ TLSی ڕەوتی بەکارهێنەر، بڕی پانەکەی هەر پەیوەندییەک لە 2 KB کەمترە.
