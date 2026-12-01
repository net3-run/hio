[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio کا تھریڈ-لوکل HTTP کلاینٹ۔

یہ URL، کنکشن پول، HTTP/1.1 پیغامات، HTTP/2 ملٹی پلکسینگ، HPACK، DNS، TLS اور JSON کو ایک ہی لیول پر رکھتا ہے، مگر ہر حصہ خود مختار ہے: ہر کنکشن صرف ایک کور سے تعلق رکھتی ہے، حالت `Rc`، `RefCell`، `Cell` سے منظم ہوتی ہے، ہوٹ پاتھ پر نہ لاک ہیں نہ ایٹمک آپریشنز۔

اوپر کی تہیں عام کلاینٹ کی طرح `get`، `post` اور `.await` لکھ سکتی ہیں، نیچے کی تہیں پھر بھی سنگل کور کنکشن پول اور ملٹی پلکسڈ کنکشنز دوبارہ استعمال کرتی ہیں; میڈل ویئر Rust 2024 کے `AsyncFn` امتزاج پر مبنی ہے، پورا چین کمپائل ٹائم پر مونومورفو کیا جاتا ہے، `Box<dyn ...>` پیدا نہیں ہوتا۔

## بنیادی خصوصیات

- سنگل کور لاک فری: کنکشن پول، اسٹریم ٹیبل، فلو ونڈوز سب تھریڈ ملکیت کے مطابق ماڈل کیے جاتے ہیں، کراس کور شیئر نہیں ہوتے۔
- کنکشن ری یوز: HTTP/1.1 کی اداس کنکشنز سائٹ کے مطابق واپس لی جاتی ہیں، `keep-alive` ریسپانس مکمل خالی ہونے کے بعد خود بخود پول میں واپس آ جاتی ہیں; HTTP/2 کنکشنز سائٹ کے مطابق مستقل رہتی ہیں اور دوبارہ استعمال ہوتی ہیں۔
- پروٹوکول خودکار ٹھہرائی: TLS `AlpnPolicy` کے مطابق `h2` اور `http/1.1` فراہم کرتا ہے، ہینڈشک کے بعد `alpn_protocol` کے مطابق ملٹی پلکسڈ یا پیغام کنکشن چنیا جاتا ہے; پلین ٹیکسٹ میں HTTP/2 پرائیئر نالیج کا براہِ راست استعمال ممکن ہے۔
- زیرو کاپی اپلوڈ: `.body_file(file, offset, len)` پلین ٹیکسٹ یا کینل آف لوڈ شدہ کنکشنز پر `send_file` استعمال کرتا ہے; یوزر اسپیس TLS پر خود بخود انکرپٹڈ ریڈ/لائٹ پر واپس آ جاتا ہے، ریکارڈ تحفظ کبھی نہیں ٹالتا۔
- زیرو کاپی ریسیپٹ: HTTP/2 کی `chunk_managed` براہِ راست پولڈ فریم چنکس واپس دیتی ہے; HTTP/1.1 کنکشن ریڈ ونڈو سے ایک کاپی لیتی ہے اور فوراً ونڈو واپس کر دیتی ہے۔
- مونومورفو میڈل ویئر: `AsyncFn`، `Next`، `pipe` اور `Middleware` ایک زیرو بکسنگ پائپ لائن بنتے ہیں، ری ٹرائی، ٹائم آؤٹ اور اتھنٹکیشن ہیڈرز سب کمپائل ٹائم پر ان لائن کیے جاتے ہیں۔
- سخت پیغام تحفظ: متصادم `Content-Length`، `Transfer-Encoding` اور `Content-Length` کا ساتھ ہونا، obs-fold وغیرہ ریکویسٹ اسمگلنگ کے خطرات سب مسترد کیے جاتے ہیں۔
- اختیاری JSON: `sonic-rs` صرف تب شامل ہوتا ہے جب `json` فیچر فعال ہو، ڈیفالٹ بلڈ میں JSON کا انحصار نہیں ہوتا۔

## تیزی سے شروع

نیچے دی گئی مثال `examples/req_basic.rs` سے مطابقت رکھتی ہے، یہ ایک ڈیٹرمنسٹک سمولیٹیڈ بیک اینڈ پر کیپ آلے سرور کو چلاتا ہے، ترتیب سے ری ٹرائی میڈل ویئر، اتھ ہیڈر میڈل ویئر، تھریڈ لوکل `get`/`post` اور `into_buf` کا مظاہرہ کرتا ہے۔

```rust
//! ڈیٹرمنسٹک سمولیٹیڈ بیک اینڈ پر چلنے والا HTTP/1.1 مظاہرہ۔
//!
//! پروگرام پہلے پروسیس اندر کیپ آلے سرور کو شروع کرتا ہے، پہلا ریسپانس ارادی طور پر کاٹ دیتا ہے تاکہ ری ٹرائی میڈل ویئر کو کام ملے،
//! پھر ٹائیپڈ کلاینٹ اور تھریڈ لوکل کنونینس فنکشنز کے ذریعے الگ الگ ریکویسٹس بھیجتا ہے۔
//! پورے عمل میں حقیقی سکیٹیں استعمال نہیں ہوتیں، اس لیے کسی بھی پلیٹ فارم پر فوراً چلا سکتا ہے۔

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

/// مظاہرہ سرور کی ایک بار میں زیادہ سے زیادہ بائٹس۔
const READ_CHUNK: usize = 4096;

/// کنکشن مکمل ہونے کے بعد سرور کے واپس کرنے والا ریسپانس باڈی۔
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

    // پہلی ریکویسٹ کو کاٹا ہوا ریسپانس ملتا ہے، ری ٹرائی میڈل ویئر نئی کنکشن کھول کر کامیابی حاصل کرتا ہے۔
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

    // ہیڈر میڈل ویئر عام ریکویسٹ میں ایک فیلڈ شامل کرتا ہے۔
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // کنونینس پاتھ تھریڈ لوکل ڈیفالٹ کلاینٹ استعمال کرتا ہے۔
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

    // میڈل ویئر کنسٹرکٹر بس ایک عام ویلیو ہے; یہ قطار صرف یہ دکھاتی ہے کہ کلاینٹ بغیر رکھے بھی ہیڈر ہیلپر ویلیو بنائی جا سکتی ہے۔
    let _mid = header_mid("x-example", "value");
  });
}

/// مزید بائٹس پڑھ کر `buf` میں لکھتا ہے، ان پٹ ختم ہونے پر `false` واپس کرتا ہے۔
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

/// ایک ریکویسٹ ہیڈر پڑھ کر اس کی لمبائی واپس کرتا ہے۔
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

/// کیپ آلے ریکویسٹس سروس کرنا; پہلا ریسپانس ارادی طور پر کاٹا گیا ہے۔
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

## فیچر سچ

ڈیفالٹ طور پر کوئی اختیاری انحصار فعال نہیں ہوتا۔

- `json`: `sonic-rs` کوڈیک فعال کرتا ہے، `.json_body()`، `Response::json()` اور `DefaultResponse::json()` شامل ہوتے ہیں۔
- `tls`: `hio_tls` اور `rustls` فعال کرتا ہے، HTTPS، ALPN ٹھہرائی اور `ClientBuilder::with_tls_cfg` شامل ہوتے ہیں۔
- `ktls`: `tls` کے اوپر TLS ریکارڈ لیول کو Linux کینل کے سپرد کرتا ہے، ہینڈشک کے بعد کنکشنز یوزر اسپیس TLS سٹیٹ استعمال نہیں کرتیں; کینل میں `tls` ماڈول لوڈ نہ ہو تو خود بخود یوزر اسپیس پر واپس آ جاتا ہے۔

`Cargo.toml` کے انحصارات میں ضرورت کے مطابق فعال کریں، مثلاً JSON اور TLS دونوں فعال کرنے کے لیے: `features = ["json", "tls"]`۔

## کلاینٹ

`ClientBuilder::new(driver)` ایک ڈرائیور وصول کرتا ہے، بلڈنگ کے بعد کلون ایبل `Client` ملتا ہے۔ کلوننگ صرف ایک بار ریفرانس کاؤنٹ بڑھاتی ہے، تمام ہینڈلز کنکشن پول، پارسر اور TLS کنفیگ شیئر کرتے ہیں۔

عام کنفیگیشن:

- `with_timeout(Duration)`: پورے ریکویسٹ کا ڈیفالٹ ٹائم لیمٹ، `.timeout()` ریکویسٹ کے مطابق اوور رائید کر سکتا ہے۔
- `with_pool_cfg(PoolCfg)`: ہر سائٹ اور عالمی اداس کنکشنز کی حد، اداس لائیف ٹائم۔
- `with_alpn(AlpnPolicy)`: `Http1Only`، `Auto` یا `H2PriorKnowledge`۔
- `with_default_header(name, value)`: جب ریکویسٹ میں یہ فیلڈ غائب ہو تو شامل کی جاتی ہے۔
- `with_max_redirect(u32)`: ڈیفالٹ 5; 0 پر مقرر کرنے سے ری ڈائیکٹس فالو نہیں کیے جاتے۔
- `with_resolver(Resolver)`: ڈیفالٹ DNS ریزولر کو تبدیل کرتا ہے۔
- `with_clock(Rc<dyn Clock>)`: اداس ٹائم اسٹیمپ کے لیے استعمال ہونے والی کلاک کو تبدیل کرتا ہے، ڈیٹرمنسٹک ٹیسٹ میں سمولیٹیڈ ڈرائیور دیا جاتا ہے۔
- `with_tls_cfg(ClientConfig)`: کالر کے بنائے ہوئے rustls کنفیگ استعمال کرتا ہے; بلڈنگ کے دوران پھر بھی `alpn_protocols` اوور رائید کیے جاتے ہیں اور ٹریفک کلے ekstrakشن فعال کی جاتی ہے۔
- `with_root_cert(der)`: ڈیفالٹ کنفیگ میں ایک DER ٹرسٹ اینکر شامل کرتا ہے۔

ڈیفالٹ TLS کنفیگ کا روٹ سرٹیفکیٹ سیٹ خالی ہوتا ہے، HTTPS کے لیے ٹرسٹ اینکر یا مکمل کنفیگ کا ظاہری فراہم کرنا ضروری ہے، ورنہ سرور سرٹیفکیٹ کی تصدیق نہ ہونے کی وجہ سے ہینڈشک ناکام ہو جائے گا۔

```rust
// system_root_li() پلیٹ فارم سرٹیفکیٹ اسٹور پڑھتا ہے، CertificateDer فہرست واپس کرتا ہے۔
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// صرف .with_root_cert(der) کال کر کے بھی ایک ٹرسٹ اینکر شامل کیا جا سکتا ہے۔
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

`Client` میں `get`، `post`، `put`، `delete`، `head` اور `request(method, url)` دستیاب ہیں۔ `RequestBuilder` کی تمام میتھڈز چین ایبل ہیں:

- `header(name, value)`: فیلڈ شامل کرتا ہے، نام خودکار طور پر لوکیسر میں بدلا جاتا ہے۔
- `body_buf(impl IoBuf)`: نمایاں پیش کردہ حصے کو میموری باڈی کے طور پر کاپی کرتا ہے۔
- `body_local(LocalBuf)`: میموری باڈی کو براہِ راست منتقل کرتا ہے، کاپی نہیں ہوتی۔
- `body_file(file, offset, len)`: فائل رینج کو ریکویسٹ باڈی کے طور پر استعمال کرتا ہے۔
- `timeout(Duration)`: موجودہ ریکویسٹ کا ٹائم لیمٹ اوور رائید کرتا ہے۔
- `json_body(&T)`: JSON باڈی میں سیریلایز کرتا ہے اور کنٹینٹ ٹائپ مقرر کرتا ہے۔
- `send()`: ڈیفالٹ پائپ لائن سے بھیجتا ہے۔
- `send_with(mid)`: `Client::execute` کے باہر ایک اور میڈل ویئر لیول شامل کرتا ہے۔
- `into_request()`: صرف URL پارس کر کے `Request` واپس کرتا ہے، کسٹم سروس کمپوزیشن کے لیے مناسب۔

`Response` میں یہ دستیاب ہیں:

- `status()`: `StatusCode`، جس میں `is_success()`، `is_redirection()`، `is_client_error()`، `is_server_error()` اور `is_informational()` شامل ہیں۔
- `header(name)`: نام کے مطابق پہلا فیلڈ تلاش کرتا ہے، کیس سینسیٹو۔
- `header_li()`: وائر آرڈر میں تمام فیلڈز کے ویوز واپس کرتا ہے۔
- `chunk_managed()`: اگلا `LocalBuf` چنک واپس کرتا ہے، ختم ہونے پر `None` واپس کرتا ہے۔
- `into_buf()`: باقی ریسپانس باڈی کو ایک `LocalBuf` میں ملا کر واپس کرتا ہے۔
- `json::<T>()`: باقی ریسپانس باڈی کو JSON میں ڈیکوڈ کرتا ہے۔

ریکویسٹ باڈی اور اسٹیٹس کوڈ ٹائپس بالترتیب `Body`، `Method`، `StatusCode` اور `HeaderPair` ہیں; `Method::custom` RFC 9110 کے ٹوکن سِنٹیکس کے مطابق کسٹم میتھڈز کی تصدیق کرتا ہے۔

## میڈل ویئر

میڈل ویئر `AsyncFn` پر مبنی ہے: سروس کوئی بھی `AsyncFn(Request) -> Result<Response>` ہے، میڈل ویئر `AsyncFn(Request, Next<&S>) -> Result<Response>` ہے۔ `pipe` دونوں کو ملاتا ہے، `Middleware` ملا ہوا نتیجہ کو مزید لفٹا ہے، پورے چین میں کوئی ڈائنامک ڈسپیچ نہیں ہوتی۔

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

کنفیگیشن محفوظ کرنے والے میڈل ویئر `Mid` سے بنائے جاتے ہیں: اس کی `run` میتھڈ اندرونی سروس کو جنرک پیرامیٹر کے طور پر لیتی ہے، اس لیے ہیلپر فنکشنز کو مخصوص سروس ٹائپ کا نام لینے کی ضرورت نہیں، پھر بھی مکمل طور پر مونومورفو رہتا ہے۔

- `retry_mid(RetryCfg)`: صرف آئیڈیمپوٹنٹ میتھڈز کو ری ٹرائی کرتا ہے; ڈیفالٹ دو بار ری ٹرائی۔ `RetryCfg` میں `with_max_retry`، `with_delay`، `with_backoff` اور `with_retry_if` دستیاب ہیں، درجہ بند جانچوں میں `UnexpectedEof`، کنکشن ری سیٹ، برکن پائپ اور ٹائم آؤٹ شامل ہیں۔ ریسپانس باڈی دوبارہ کھلا نہ ہو سکے کے ریکویسٹس (جیسے کھلی فائل) کو ری ٹرائی نہیں کیا جاتا۔
- `timeout_mid(Duration)`: ایک بار کی کوشش کا ٹائم لیمٹ، ٹائم آؤٹ پر `ReqError::Timeout` واپس ہوتا ہے۔
- `header_mid(name, value)`: فیلڈ غائب ہو تو شامل کی جاتی ہے۔
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` شامل کرتا ہے۔

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` خام `AsyncFn` میڈل ویئر کو جڑتا ہے، `Middleware::with_mid` `Mid` کنسٹرکٹر کو جڑتا ہے، دونوں کو متبادل طور پر چین کیا جا سکتا ہے۔

## تھریڈ لوکل ڈیفالٹ کلاینٹ

`install_default_client(client)` موجودہ تھریڈ پر ایک مخصوص کلاینٹ انسٹال کرتا ہے، `clear_default_client()` اسے صاف کرتا ہے۔ اس کے بعد فری فنکشنز براہِ راست کال کیے جا سکتے ہیں، کلاینٹ ظاہری طور پر رکھے بغیر:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

فری فنکشنز میں `get`، `post`، `put`، `delete`، `head` اور `request(method, url)` شامل ہیں، یہ `DefaultRequestBuilder` واپس کرتے ہیں، بھیجنے کے بعد `DefaultResponse` ملتا ہے۔ ڈیفالٹ سلاٹ `thread_local! { LazyCell<RefCell<Option<...>>> }` میں محفوظ ہوتا ہے، استعمال نہ ہونے پر الوکیشن نہیں ہوتی۔

یہ کنونینس پاتھ مخصوص ڈرائیور ٹائپ کی محوگی ضرورت ہوتی ہے، اس لیے ہر کال میں ایک لوکل فیوچر بکس کیا جاتا ہے; ٹائیپڈ `Client` اور پوری میڈل ویئر پائپ لائن زیرو بکسنگ رہتی ہے۔ کلاینٹ انسٹال نہ ہو تو بھیجنے پر `ReqError::NoDefaultClient` واپس ہوتا ہے۔

## کنکشن ری یوز اور پروٹوکول ٹھہرائی

HTTP/1.1 کنکشنز سائٹ کے مطابق `ConnPool` میں رکھی جاتی ہیں۔ ریسپانس باڈی مکمل خالی ہونے اور `keep-alive` درست ہونے پر، لیسی `mark_reusable` کے ذریعے پول میں واپس آتی ہے; پہلے سے چھوٹ دی گئی، پروٹوکول غلطی والی یا ٹائم آؤٹ شدہ کنکشنز براہِ راست بند ہو جاتی ہیں۔ ایکسیوٹر پر 1 Hz ری کلیمیشن ہُک متعش اداس کنکشنز صاف کرتی ہے، `Client::idle_conn_cnt()`، `idle_site_cnt()` سے پول کی حالت دیکھی جا سکتی ہے۔

HTTP/2 کنکشنز سائٹ کے مطابق سنگل کور میپ میں محفوظ ہوتیں ہیں، ایک ہی کنکشن پر متعدد ریکویسٹس ہر ایک اپنے الگ `H2Stream` رکھتی ہیں۔ کنکشن کو `GOAWAY` ملنے، ٹرانسپورٹ ناکامی یا بند ہونے کے بعد، اگلے لوک آپ میں اسے ہٹا دیا جاتا ہے اور ضرورت کے مطابق نئی بنائی جاتی ہے; میپ میں سائٹ کی حد مقرر ہے، تجاوز پر پہلے غیر فعال کنکشنز خارج کی جاتی ہیں۔

پروٹوکول منتخب کرتے وقت:

- پلین ٹیکسٹ + `H2PriorKnowledge`: براہِ راست `TcpStream` کو توڑتا ہے، HTTP/2 پرائیئر نالیج بھیجتا ہے۔
- پلین ٹیکسٹ + دیگر پالیسی: HTTP/1.1 استعمال ہوتا ہے۔
- TLS: ہینڈشک کے بعد ALPN پڑھا جاتا ہے; `h2` ٹھہری ہو تو TLS اسٹریم توڑ کر HTTP/2 میں داخل ہوتا ہے، ورنہ HTTP/1.1 استعمال ہوتا ہے۔

URL ہوسٹ IPv4 یا IPv6 لیٹرل ہو تو براہِ راست کنکشن بنایا جاتا ہے، DNS کوئری نہیں بھیجی جاتی; دیگر ہوسٹ RFC 8305 کے Happy Eyeballs v2 کے مطابق ہاتلے جاتے ہیں: AAAA اور A کوئریز متوازی چلائی جاتی ہیں، فیملی کے مطابق الٹ باٹ کر کے ترتیب دی جاتی ہے، ہر 250 ملی سیکنڈ بعد اگلا کنکشن شروع کیا جاتا ہے، پہلی کامیاب کوشش جیتی ہے اور باقی کوششیں منسوخ کر دی جاتی ہیں۔ کسی ایک فیملی کی کوئری ناکام یا خالی ہونے سے دوسری فیملی نہیں رکتی۔

ری ڈائیکٹس ڈیفالٹ میں زیادہ سے زیادہ 5 ہاپس، 301، 302، 303، 307، 308 سپورٹ ہوتے ہیں۔ 303 اور 301/302 پر نان آئیڈیمپوٹنٹ ریکویسٹس `GET` میں تبدیل کیے جاتے ہیں اور ریکویسٹ باڈی چھوڑ دی جاتی ہے، ساتھ ہی اس باڈی کے بیان والے فیلڈز بھی ہٹا دیے جاتے ہیں; 307/308 میتھڈ اور دوبارہ کھلا سکتی باڈی برقرار رکھتے ہیں، دوبارہ کھلا نہ ہو سکے تو ریسپانس جیسا ہے ویسا واپس دیا جاتا ہے۔ ریلیٹو `Location` RFC 3986 کے مطابق ملا دیا جاتا ہے، `#fragment` جیسے صرف فریگمنٹ ریفرنسز موجودہ پاتھ اور کوئری اسٹرنگ برقرار رکھتے ہیں، کراس اورجن ہاپس `authorization`، `cookie`، `proxy-authorization` اور پرانی `host` فیلڈ ہٹا دیتے ہیں۔ ہاپس ختم ہو جائیں تو `ReqError::TooManyRedirect` واپس ہوتا ہے; `with_max_redirect` کو 0 مقرر کرنے سے فالو نہیں کیا جاتا، براہِ راست `3xx` ریسپانس واپس آتا ہے۔

## ماڈول ڈھانچہ

- `src/client.rs`: کلاینٹ، بلڈر، ریکویسٹ اور ریسپانس، ڈیفالٹ کلاینٹ اور پروٹوکول ڈسپیچ۔
- `src/mid.rs`: `AsyncFn` میڈل ویئر، `Next`، `pipe`، `Middleware` اور ری ٹرائی، ٹائم آؤٹ، ہیڈر انجیکشن۔
- `src/auth.rs`: URL پرنگ اور 24 بائٹ ان لائن اتھارٹی۔
- `src/pool.rs`: سائٹ اور کل تعداد کنٹرول کے مطابق اداس کنکشن پول اور ری کلیمیشن ہُکس۔
- `src/h1.rs`: HTTP/1.1 پیغام اسکیننگ، ہیڈر پرنگ، چنکڈ ڈیکوڈنگ اور ریکویسٹ اینکوڈنگ۔
- `src/hpack.rs`: RFC 7541 اسٹیٹک ٹیبل، معیاری ہافمین کوڈیک اور 4 KB ڈائنامک ٹیبل۔
- `src/h2.rs`: RFC 9113 فریم کوڈیک، دو طرفہ فلو کنٹرول، اسٹریم اسٹیٹ مشین اور کنکشن ان ٹری۔
- `src/error.rs`: متحدہ `ReqError`، انحصاری غلطیاں شفاف طور پر آگے بھیجی جاتی ہیں۔
- `tests/client.rs`: HTTP/1.1، HTTP/2، فائل اپلوڈ، ری ڈائیکٹ، JSON، میڈل ویئر، ڈیفالٹ کلاینٹ اور TLS اینڈ ٹو اینڈ کیسز۔
- `tests/h2.rs`: HPACK کوڈیک، فریم اسٹیٹ مشین، فلو کنٹرول، منسوخی اور ریوکیکنگ رجیشن کیسز۔
- `tests/miri_mem.rs`: منسوخی، آدھا پیکٹ ری ٹرائی، سو اسٹریم منسوخی، ری کلیمیشن صفر ہونا اور ہزار کنکشنز کثافت آڈٹ۔

## ٹیسٹنگ

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` کا سمولیٹیڈ حصہ Miri کے ٹری بوروز اور سخت پرووننس چیکنگ کے تحت چلتا ہے; حقیقی لوپ بیک حصہ Linux اور macOS پر ایک ہزار کیپ آلے کنکشنز قائم کرتا ہے، `ktls_cnt`، `user_tls_size`، `rss_delta_kb` اور `kb_per_conn` پرنٹ کرتا ہے، اور ڈیسکرپٹر تعداد کی تصدیق کرتا ہے کہ وہ شروع کے مقام پر واپس آ گئی ہے۔ Linux پر `ktls` فعال ہو اور کینل میں `tls` ماڈول لوڈ ہو تو `ktls_cnt` 1000 ہونا چاہیے اور `user_tls_size` 0 ہونا چاہیے; ورنہ یوزر اسپیس TLS پر واپس آ جاتا ہے، فی کنکشن استعمال 2 KB سے کم رہتا ہے۔
