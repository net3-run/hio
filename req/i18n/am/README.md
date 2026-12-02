[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio የ thread-local HTTP ክሊየንት።

ይህ URL ከግንኙነት ፒውል፣ HTTP/1.1 ማረጋገጫ ማሳወቂያዎች፣ HTTP/2 ማልቲፕሌክሲንግ፣ HPACK፣ DNS፣ TLS እና JSON ጋር በአንድ ደረጃ ውስጥ ያጣመረ ነው፤ ነገር ግን እያንዳንዱ ክፍል ከሌላው ነጻ ነው። እያንዳንዱ ግንኙነት ከአንድ ኮር ብቻ ጋር ሲገናኘው፣ ሁኔታው በ `Rc`፣ `RefCell`፣ `Cell` ይገዛል፤ በሞቃት መንገድ ላይ ምንም ቀርጫት ወይም አቶሚክ ስራዎች የሉም።

የላይኛው ደረጃ ከተለመደ ክሊየንት ጋር ተመሳሳይ ሆኖ `get`፣ `post` እና `.await` ሊጽሕፍ ይችላል፤ በላብ መሠረት ግን single-core ግንኙነት ፒውል እና ማልቲፕሌክሲንግ ግንኙነቶች እስካጠቀማሉ፤ መካከለኛዎች በ Rust 2024 `AsyncFn` ይጣመራሉ፣ ሙሉው ሰንሰለት በ compile-time monomorphized ሲሆን `Box<dyn ...>` አይፈጥርም።

## ዋና ዋና ባህሪያት

- single-core lock-free፦ ግንኙነት ፒውል፣ ፍሰት ሰንጠረዥ፣ ፍሰት መስክ (flow window) እያንዳንዱ በ thread ownership ላይ የተገነባ ሲሆን ኮሮች መካከል አይኛደርም።
- ግንኙነት ጥቀም (reuse)፦ HTTP/1.1 ያልተጠቀሙ ግንኙነቶች በሳይት መሠረት ይመለሳሉ፣ `keep-alive` ምላሽ ሙሉ በሙሉ ከተጠቀመ በኋላ በራስ-ራስ ወደ ፒውል ይመልሳሉ፤ HTTP/2 ግንኙነቶች በሳይት መሠረት በቋሚነት ይጠቀማሉ።
- ፕሮቶኮል ራስ-ተኝ (auto-negotiation)፦ TLS በ `AlpnPolicy` መሠረት `h2` እና `http/1.1` ይሰጣል፣ ከ handshake በኋላ በ `alpn_protocol` መሠረት ማልቲፕሌክሲንግ ወይም ማረጋገጫ ማሳወቂያ ግንኙነት ይምረጣል፤ plaintext በቀጥታ HTTP/2 prior-knowledge ሊጠቀም ይችላል።
- ዜሮ-ኮፒ (zero-copy) አቀሳሰል፦ `.body_file(file, offset, len)` በ plaintext ወይም kernel offload ግንኙነት ላይ በ `send_file` ያልፋል፤ በ user-space TLS ላይ በራስ-ራስ ወደ encrypted read/write ይመልሳል፣ record protection ምንም ሲሁንም አያሸሽንም።
- ዜሮ-ኮፒ (zero-copy) ማግኘት፦ HTTP/2 ሉ `chunk_managed` በቀጥታ pooled frame chunk ይመልሳል፤ HTTP/1.1 ከግንኙነት read window ቅጅት አድርጎ ወዲያውኑ window ይመልሳል።
- monomorphized middleware፦ `AsyncFn`፣ `Next`፣ `pipe` እና `Middleware` ዜሮ-ቦክሲንግ (zero-boxing) ፒፕላይን ይፈጥራሉ፣ retry፣ timeout እና auth header ሁሉም በ compile-time inlined ስለሆኑ።
- ጥብቅ ማረጋገጫ ማሳወቂያ ጥገት፦ ግጭት ያለው `Content-Length`፣ `Transfer-Encoding` ከ `Content-Length` ጋር በአንድነት መኖር፣ obs-fold ያሉ ጥያቄ መንሸፈኛ (request smuggling) ሁኔታዎች ሁሉም ይነቀጫሉ።
- ማማረጫ JSON፦ `json` feature ተነቀጥቶ ሲፈጠር ብቻ `sonic-rs` ይገባል፣ default build ላይ JSON dependency የለም።

## ፈጠን ጅማሪ

ታችኛው ምሳሌ ለ `examples/req_basic.rs` የተቃራኒ ሲሆን፣ በ deterministic simulated backend ላይ keep-alive server ማነሳት፣ በተከብብ order retry middleware፣ auth header middleware፣ thread-local `get`/`post` እና `into_buf` ያሳያል።

```rust
//! በ deterministic simulated backend ላይ የሚሰጣ HTTP/1.1 ጥያቄ።
//!
//! ፕሮግራሙ በመጀመሪያ በ process ውስጥ keep-alive server ያነሳል፣ የመጀመሪያውን ምላሽ በቆጣቢነት truncation ማድረግገ ለ retry middleware ስራ እንዲኖረው፣
//! ከዚያም በ typed client እና በ thread-local convenience function በተፈላጊነታቸው ጥያቄ ይላኩ።
//! በሙሉው ሂደት ውስጥ ምንም real socket አይገናኝም፣ ስለዚህ በማንኛውም platform ወዲያውኑ ሊጨርስ ይችላል።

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

/// የ demo server በአንድ ጊዜ ይነቃው ከፍተኛ byte ብዛት።
const READ_CHUNK: usize = 4096;

/// ግንኙነት በጥራት ሲሆን server ይመልሰው response body።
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

    // የመጀመሪያው ጥያቄ truncated ምላሽ ሲያገኝ፣ retry middleware ሌላ ግንኙነት ክፈቶ ይሳካል።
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

    // header middleware በመደበኛ ጥያቄ ውስጥ አንድ field ያስገባል።
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Convenience path thread-local default client ይጠቀማል።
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

    // middleware constructor ቀላል value ብቻ ነው፤ ይህ ቀጥራ ያለ client ያለመያዝ header helper value ሊገነብ እንደሚችል ያሳያል።
    let _mid = header_mid("x-example", "value");
  });
}

/// ተጨማሪ byte ተክኖ በ `buf` ውስጥ ይጻፋል፣ input ሲጠናቀቅ `false` ይመልሳል።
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

/// አንድ request header ክትኖ እና ርዝመቱን ይመልሳል።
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

/// keep-alive ጥያቄዎችን ይያዛል፤ የመጀመሪያው ምላሽ በቆጣቢነት truncated ነው።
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

## Feature flag

በ default ምንም optional dependency አይነቀጥም።

- `json`፦ `sonic-rs` encoding/decoding ይነቀጭ፣ `.json_body()`፣ `Response::json()` እና `DefaultResponse::json()` ይጨምራል።
- `tls`፦ `hio_tls` እና `rustls` ይነቀጭ፣ HTTPS፣ ALPN negotiation እና `ClientBuilder::with_tls_cfg` ይጨምራል።
- `ktls`፦ ከ `tls` በላይ TLS record layerን Linux kernel ለእሱ ይሰጣል፣ handshake በኋላ ግንኙነት user-space TLS state አይጠቀምም፤ kernel `tls` module አያቆየው ሲሆን በራስ-ራስ ወደ user-space ይመልሳል።

በ `Cargo.toml` dependencies ውስጥ በፍላጎት ይነቀጡ፣ ለምሳሌ JSON እና TLS በአንድነት፦ `features = ["json", "tls"]`።

## Client

`ClientBuilder::new(driver)` driverን ይቀበላል፣ በ build በኋላ clone-able `Client` ይፈጥራል። Clone በአንድ ጊዜ reference count ብቻ ያጨምራል፣ ሁሉም handles ግንኙነት ፒውል፣ parser እና TLS configuration ይካፈላሉ።

ተደጋጋሚ configuration፦

- `with_timeout(Duration)`፦ ለሙሉ ጥያቄው የሚሆነ default deadline፣ `.timeout()` በጥያቄ መሠረት ሊገደብ ይችላል።
- `with_pool_cfg(PoolCfg)`፦ ለእያንዳንዱ site እና በጠቅላላው idle connection limit እና idle lifetime።
- `with_alpn(AlpnPolicy)`፦ `Http1Only`፣ `Auto` ወይም `H2PriorKnowledge`።
- `with_default_header(name, value)`፦ ጥያቄው ይህ field አልቦ ሲሆን ያስገባል።
- `with_max_redirect(u32)`፦ default 5 ነው፤ 0 ሲቆይ redirect አይከተልም።
- `with_resolver(Resolver)`፦ default DNS resolverን ይተካል።
- `with_clock(Rc<dyn Clock>)`፦ idle timestamp ለምሳሌ የሚጠቀመውን clock ይተካል፣ በ deterministic test ውስጥ simulated driver ይላካል።
- `with_tls_cfg(ClientConfig)`፦ በ caller ገነብቶታል rustls configuration ይጠቀማል፤ በ build ጊዜ `alpn_protocols` ይተካል እና traffic key extraction ይነቀጣል።
- `with_root_cert(der)`፦ ከ default configuration ምስጠ (DER trust anchor) ይጨምራል።

default TLS configuration root certificate set ባዶ (empty) ስለሆነ፣ HTTPS በ explicit ይሆን trust anchor ወይም complete configuration ማግኘት አለበት፣ ወይም handshake server certificate ማረጋገጠ ሳይችል ይጋደለል።

```rust
// system_root_li() የ platform certificate storeን ክትኖ ሲሆን CertificateDer list ይመልሳል።
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// ወይም `.with_root_cert(der)` ብቻ በማድረግ አንድ trust anchor ማጨመር ይቻላል።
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

`Client` `get`፣ `post`፣ `put`፣ `delete`፣ `head` እና `request(method, url)` ይሰጣል። `RequestBuilder` ዘዴዎች ሁሉ chainable ናቸው፦

- `header(name, value)`፦ field ይጨምራል፣ ስም ጠቅልል (lowercase) ይቀየራል።
- `body_buf(impl IoBuf)`፦ የሚታየውን ክፍል (visible prefix) ወደ memory body ይቅዳዳል።
- `body_local(LocalBuf)`፦ memory bodyን በቀጥታ ይሰጣል፣ ደጋግሞ ቅጂ አያደርግም።
- `body_file(file, offset, len)`፦ የፋይል ክፍል (file range) ሆኖ request body ይሆናል።
- `timeout(Duration)`፦ በአሁኑ ጥያቄ deadline ይተካል።
- `json_body(&T)`፦ ወደ JSON body ይቀይራል እና content type ያስገባል።
- `send()`፦ በ default pipeline ይላካል።
- `send_with(mid)`፦ ከ `Client::execute` ውጭ ሌላ layer middleware ይጨምራል።
- `into_request()`፦ URL ብቻ ይገንዘብና `Request` ይመልሳል፣ ለ custom service composition ተጠቃሚ ይሆናል።

`Response` የሚሰጣው፦

- `status()`፦ `StatusCode`፣ `is_success()`፣ `is_redirection()`፣ `is_client_error()`፣ `is_server_error()` እና `is_informational()` ያሉት ከሆኑ።
- `header(name)`፦ በስም መሠረት የመጀመሪያውን field ይፈልጋል፣ case-insensitive ነው።
- `header_li()`፦ በ wire order ሁሉም field views ይመልሳል።
- `chunk_managed()`፦ ውድቃ (next) `LocalBuf` chunk ይመልሳል፣ ሲጠናቀቅ `None` ይመልሳል።
- `into_buf()`፦ ቀሪው response bodyን ወደ አንድ `LocalBuf` ይሰብስባል።
- `json::<T>()`፦ ቀሪው response bodyን ወደ JSON ይተርጉማል።

Request body እና status code ቅጅያት በቅደም ተከተል `Body`፣ `Method`፣ `StatusCode` እና `HeaderPair` ናቸው፤ `Method::custom` በ RFC 9110 token syntax መሠረት custom method ያረጋግጣል።

## Middleware

Middleware በ `AsyncFn` ላይ የተመሰረተ ነው፦ service የማንኛውም `AsyncFn(Request) -> Result<Response>` ሲሆን፣ middleware `AsyncFn(Request, Next<&S>) -> Result<Response>` ነው። `pipe` ሁለቱን ይጣመራል፣ `Middleware` ውጤቱን እንደገና ያጣጥፋል፣ ሙሉው chain ላይ dynamic dispatch የለም።

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

configuration መቀመጥ የሚፈልግ middleware በ `Mid` ይሳተማል፦ `run` ዘዱ internal serviceን generic parameter ለሆነው ስለሚያስገባ፣ helper function ትክክለኛውን service type ማስፈጸሙ አያስፈልግም፣ ግን ይልቅ (completely) monomorphized ይቀራል።

- `retry_mid(RetryCfg)`፦ idempotent methods ብቻ ያፋጣል፤ በ default ሁለት ጊዜ ይፋጠሳል። `RetryCfg` `with_max_retry`፣ `with_delay`፣ `with_backoff` እና `with_retry_if` ይደግፋል፣ built-in detection `UnexpectedEof`፣ connection reset፣ broken pipe እና timeoutን ያሳካል። Response body non-replayable ሆኖ ጥያቄ (ለምሳሌ የተከፈተ ፋይል) አይፋጠስም።
- `timeout_mid(Duration)`፦ single attempt deadline፣ ሲያልፍ `ReqError::Timeout` ይመልሳል።
- `header_mid(name, value)`፦ field አልቦ ሲሆን ያስገባል።
- `bearer_auth_mid(token)`፦ `authorization: Bearer <token>` ያስገባል።

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` raw `AsyncFn` middlewareን ይገባል፣ `Middleware::with_mid` `Mid` constructorን ይገባል፣ ሁለቱም በተገባ (alternately) chain-able ናቸው።

## Thread-local default client

`install_default_client(client)` concrete clientን በአሁኑ thread ላይ ያስቀምጣል፣ `clear_default_client()` ያጽዳል። ከዚያ በኋላ free function በቀጥታ ሊጠራ ይችላል፣ clientን በ explicit ማያዝ ያልፈለገ፦

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Free functions ሁሉም `get`፣ `post`፣ `put`፣ `delete`፣ `head` እና `request(method, url)` ያካትታሉ፣ `DefaultRequestBuilder` ይመልሳሉ፣ ሲላኩ `DefaultResponse` ያገኛሉ። Default slot በ `thread_local! { LazyCell<RefCell<Option<...>>> }` ይቆያል፣ ሳይጠቀሙ allocation አይሰራም።

ይህ convenience path concrete driver type ማጥፋት ስለሚፈልግ፣ እያንዳንዱ call local futureን boxing ያደርጋል፤ typed `Client` እና ሙሉው middleware pipeline zero-boxing ይቆያል። Client አልቀመጠ ሲሆን send `ReqError::NoDefaultClient` ይመልሳል።

## ግንኙነት ጥቀም እና ፕሮቶኮል negotiation

HTTP/1.1 ግንኙነቶች በ site መሠረት በ `ConnPool` ውስጥ ይገባሉ። Response body ሙሉ በሙሉ ሲታገስ (drained) እና `keep-alive` ሲሆን፣ lease በ `mark_reusable` ወደ pool ይመልሳል፤ በቀጥታ የተቀመጠ፣ protocol error ወይም timeout ያለው ግንኙነት በቀጥታ ይዘጋል። Executor ላይ ያለ 1 Hz reclaim hook stale idle connectionsን ያጽዳል፣ `Client::idle_conn_cnt()`፣ `idle_site_cnt()` pool statusን ማሳይ ይችላሉ።

HTTP/2 ግንኙነቶች በ site መሠረት በ single-core map ውስጥ ይቆያሉ፣ በአንድ ግንኙነት ላይ ያሉ ርቀታት (multiple) requests እያንዳንዱ ራሱን ገደፈው (independent) `H2Stream` ይይዛል። ግንኙነት `GOAWAY` ሲቀበል፣ transfer ሲጋድል ወይም ሲዘጋ፣ የሚቀጥለው lookup ያንን ይወጣል እና ሲፈለገው ማደስ ያደርጋል፤ map ለ site limit አለው፣ ሲያልፍ መጀመሪያ ላይ unavailable connectionsን ይወጣል።

ፕሮቶኮል ሲመረጥ፦

- plaintext ከ `H2PriorKnowledge` ጋር፦ `TcpStream`ን በቀጥታ ይከፍላል፣ HTTP/2 prior knowledge ይላካል።
- plaintext ከሌላ policy ጋር፦ HTTP/1.1 ይጠቀማል።
- TLS፦ ከ handshake በኋላ ALPNን ይነባል፤ `h2` ሲገኝ TLS streamን ይከፍላ ወደ HTTP/2 ይገባል፣ ካልሆነ HTTP/1.1 ይጠቀማል።

URL hostname IPv4 ወይም IPv6 literal ሲሆን በቀጥታ ይገናኛል፣ DNS query አይጀምርም፤ ሌሎች hostnames በ RFC 8305 Happy Eyeballs v2 መሠረት ይቆጣጠራሉ፦ AAAA እና A queries በአንድነት (parallel)፣ በ family interleaved sorting፣ በሁለተኛ 250 milliseconds ሁልጊዜ አንድ ግንኙነት ይጀምራል፣ የመጀመሪያው ያሳካ ይሸንፋል እና ሌሎቹን ይሰርዝ። አንዱ family query ሲጋድል ወይም ክፉ ሲሆን ሌላውን family አይጠበቅም።

Redirect በ default ከፍተኛ 5 hops፣ 301፣ 302፣ 303፣ 307፣ 308 ይደግፋል። 303 እና 301/302 non-idempotent requests ወደ `GET` ይቀየራሉ፣ request body ይቅይራሉ፣ ይህንን body የሚገልጹትን fieldsም ይሰርዛሉ፤ 307/308 method እና replayable request body ይጠብቃሉ፣ replay ሊደረግ ካልቻለው ምላሽ በቀላሉ ይመልሳል። Relative `Location` በ RFC 3986 መሠረት ይጣመራል፣ `#fragment` ምንጭ (fragment-only) references የአሁኑ path እና query string ይጠብቃሉ፣ cross-origin jumps `authorization`፣ `cookie`፣ `proxy-authorization` እና የቀድሞውን `host` fields ይሰርዛሉ። Hop count ሲጠናቀቅ `ReqError::TooManyRedirect` ይመልሳል፤ `with_max_redirect` 0 ሲቆይ አይከተልም፣ በቀጥታ `3xx` response ይመልሳል።

## Module structure

- `src/client.rs`፦ client፣ builder፣ request እና response፣ default client እና protocol dispatch።
- `src/mid.rs`፦ `AsyncFn` middleware፣ `Next`፣ `pipe`፣ `Middleware` እና retry፣ timeout፣ header injection።
- `src/auth.rs`፦ URL parsing እና 24-byte inline authority።
- `src/pool.rs`፦ በ site እና በ total quantity የሚቆጣጠር idle connection pool እና reclaim hook።
- `src/h1.rs`፦ HTTP/1.1 message scanning፣ header parsing፣ chunked decoding እና request encoding።
- `src/hpack.rs`፦ RFC 7541 static table፣ standard Huffman encoding/decoding እና 4 KB dynamic table።
- `src/h2.rs`፦ RFC 9113 frame encoding/decoding፣ bidirectional flow control፣ stream state machine እና connection entry።
- `src/error.rs`፦ ሙሉ የተጣመረ `ReqError`፣ dependency errors በ ብቁነት (transparently) ይፈጸማሉ።
- `tests/client.rs`፦ HTTP/1.1፣ HTTP/2፣ file upload፣ redirect፣ JSON፣ middleware፣ default client እና TLS end-to-end cases።
- `tests/h2.rs`፦ HPACK encoding/decoding፣ frame state machine፣ flow control፣ cancellation እና wakeup regression cases።
- `tests/miri_mem.rs`፦ cancellation፣ half-packet retry፣ hundred-stream cancellation፣ reclaim-to-zero እና thousand-connection density audit።

## Tests

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` simulation portion በ Miri Tree Borrows እና strict provenance check ስር ይሰራል፤ real loopback portion በ Linux እና macOS ላይ 1000 keep-alive connections ይፍጠራል፣ `ktls_cnt`፣ `user_tls_size`፣ `rss_delta_kb` እና `kb_per_conn` ያሳያል፣ እና descriptor count ወደ መነሻው እንደነበረ መመለሱን ያረጋግጣል። Linux `ktls` ሲነቀጥ እና kernel `tls` module ሲከፈት፣ `ktls_cnt` 1000 ሆኑ፣ `user_tls_size` 0 ሆኑ፤ ያልሆነ ያልሆነ ወደ user-space TLS ይመልሳል፣ ከ connection በ 2 KB ዝቅ ይሆናል።
