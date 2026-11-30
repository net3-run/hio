[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio चा थ्रेड-लोकल HTTP क्लायंट.

हा URL व connection pool, HTTP/1.1 message, HTTP/2 multiplexing, HPACK, DNS, TLS आणि JSON एकाच पातळीवर ठेवतो, पण प्रत्येक घटक स्वतंत्र आहे: प्रत्येक connection फक्त एका core ला अनुसरतो, अवस्था `Rc`, `RefCell`, `Cell` द्वारे व्यवस्थापित होते, आणि hot path मध्ये लॉक किंवा atomics नाहीत.

वरच्या पातळीवर सामान्य क्लायंटप्रमाणे `get`, `post` आणि `.await` लिहिता येते, कळीत single-core connection pool आणि multiplexed connections पुन्हा वापरले जातात; middleware Rust 2024 च्या `AsyncFn` ने संयोजित केले जाते, संपूर्ण lan compile-time monomorphized असून `Box<dyn ...>` तयार होत नाही.

## मुख्य वैशिष्ट्ये

- Single-core lock-free: connection pool, stream table, flow window सर्व thread ownership नुसार मॉडेल केले जाते, cross-core शेअरिंग नाही.
- Connection reuse: HTTP/1.1 idle connections साइटनुसार reclaim केली जातात, `keep-alive` response drain झाल्यावर automatically pool मध्ये परततात; HTTP/2 connections साइटनुसार resident राहून पुनर्वापरा जातात.
- Protocol auto-negotiation: TLS `AlpnPolicy` द्वारे `h2` आणि `http/1.1` दर्शवतो, handshake नंतर `alpn_protocol` नुसार multiplexing किंवा message connection निवडले जाते; plaintext मध्ये HTTP/2 prior knowledge थेट वापरता येते.
- Zero-copy upload: `.body_file(file, offset, len)` plaintext किंवा kernel-offloaded connections वर `send_file` वापरतो; user-space TLS वर automatically encrypted read/write वर परततो, record protection कधीही bypass करत नाही.
- Zero-copy receive: HTTP/2 च्या `chunk_managed` ने pooled frame chunks थेट परतवते; HTTP/1.1 connection read window मधून एक copy करून लगेच window परतवतो.
- Monomorphized middleware: `AsyncFn`, `Next`, `pipe` आणि `Middleware` zero-boxing pipeline तयार करतात, retry, timeout आणि authentication header सर्व compile-time inline होतात.
- Strict message protection: conflicting `Content-Length`, `Transfer-Encoding` आणि `Content-Length` एकत्र असणे, obs-fold इत्यादी request smuggling जोखीम reject केली जाते.
- Optional JSON: फक्त `json` feature on केल्यास `sonic-rs` include होतो, default build मध्ये JSON dependency नाही.

## सुरुवात

खालील उदाहरण `examples/req_basic.rs` शी संबंधित आहे, deterministic simulated backend वर keep-alive server start करून, retry middleware, authentication header middleware, thread-local `get`/`post` आणि `into_buf` क्रमाने demo करतो.

```rust
//! Deterministic simulated backend वर चालणारा HTTP/1.1 demo.
//!
//! Program आधी in-process keep-alive server start करतो, पहिला response हद्दपणे truncate करून retry middleware ला काम मिळवतो,
//! नंतर respectively typed client आणि thread-local convenience functions द्वारे request पाठवतो.
//! संपूर्ण प्रक्रियेत real socket छुपल जात नाही, त्यामुळे कोणत्याही platform वर त्वरित चालतो.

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

/// Demo server ने एकदा वाचण्याची कमाल bytes.
const READ_CHUNK: usize = 4096;

/// Connection ठीक झाल्यावर server ने परतवलेले response body.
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

    // पहिल्या request ला truncate झालेले response मिळते, retry middleware नवीन connection उघडून यशस्वी होते.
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

    // Header middleware साधारण request मध्ये एक field inject करतो.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Convenience path thread-local default client वापरतो.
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

    // Middleware constructor फक्त साधारण value आहे; ही line client hold न केल्यानेही header helper value तयार करता येते याचे demo देते.
    let _mid = header_mid("x-example", "value");
  });
}

/// अधिक bytes वाचून `buf` मध्ये लिहिण्यास सुरू ठेवतो, input संपल्यावर `false` परतवतो.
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

/// एक request header वाचून त्याची लांबी परतवतो.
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

/// Keep-alive request serve करतो; पहिला response हद्दपणे truncate केला आहे.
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

## feature switches

By default कोणतीही optional dependency enabled नसते.

- `json`: `sonic-rs` encode/decode on करते, `.json_body()`, `Response::json()` आणि `DefaultResponse::json()` add करते.
- `tls`: `hio_tls` आणि `rustls` on करते, HTTPS, ALPN negotiation आणि `ClientBuilder::with_tls_cfg` add करते.
- `ktls`: `tls` वर TLS record layer Linux kernel ला देतो, handshake नंतर connection user-space TLS state घेत नाही; kernel मध्ये `tls` module load नसल्यास automatically user-space वर परततो.

`Cargo.toml` च्या dependencies मध्ये आवश्यकता नुसार on करा, उदा. JSON आणि TLS दोन्ही on करणे: `features = ["json", "tls"]`.

## क्लायंट

`ClientBuilder::new(driver)` driver घेते, build नंतर cloneable `Client` मिळते. Clone फक्त reference count एक वाढवतो, सर्व handles connection pool, parser आणि TLS config शेअर करतात.

सामान्य configuration:

- `with_timeout(Duration)`: संपूर्ण request ची default deadline, `.timeout()` request-per-request override करू शकतो.
- `with_pool_cfg(PoolCfg)`: प्रत्येक site आणि global साठी idle connection limits, idle survival time.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` किंवा `H2PriorKnowledge`.
- `with_default_header(name, value)`: request मध्ये तो field नसल्यास inject करतो.
- `with_max_redirect(u32)`: default 5; 0 केल्यास redirect follow करत नाही.
- `with_resolver(Resolver)`: default DNS resolver बदलतो.
- `with_clock(Rc<dyn Clock>)`: idle timestamp साठी वापरले जाणारे clock बदलतो, deterministic tests मध्ये simulated driver pass करतो.
- `with_tls_cfg(ClientConfig)`: caller ने build केलेले rustls config वापरतो; build वेळी `alpn_protocols` override आणि traffic key extraction on होते.
- `with_root_cert(der)`: default config मध्ये एक DER trust anchor add करतो.

Default TLS config ची root certificate set खाली असते, HTTPS साठी trust anchor किंवा complete config explicitly देणे आवश्यक आहे, नाहीतर handshake server certificate verify करू नसल्याने fail होईल.

```rust
// system_root_li() platform certificate store वाचतो, CertificateDer list परतवतो.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// किंवा फक्त .with_root_cert(der) call करून एक trust anchor add करता येते.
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

`Client` मध्ये `get`, `post`, `put`, `delete`, `head` आणि `request(method, url)` उपलब्ध आहे. `RequestBuilder` चे सर्व methods chainable आहेत:

- `header(name, value)`: field add करतो, नाव unified lowercase मध्ये बदलते.
- `body_buf(impl IoBuf)`: visible prefix memory body मध्ये copy करतो.
- `body_local(LocalBuf)`: memory body थेट hand over करतो, पुन्हा copy करत नाही.
- `body_file(file, offset, len)`: file range request body म्हणून वापरतो.
- `timeout(Duration)`: या request ची deadline override करतो.
- `json_body(&T)`: JSON body मध्ये serialize करून content type set करतो.
- `send()`: default pipeline ने send करतो.
- `send_with(mid)`: `Client::execute` बाहेर एक middleware layer wrap करतो.
- `into_request()`: फक्त URL parse करून `Request` परतवतो, custom service composition साठी सुविधाजनक.

`Response` उघडतो:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` आणि `is_informational()` सह.
- `header(name)`: नावानुसार पहिले field शोधतो, case-insensitive.
- `header_li()`: wire order मध्ये सर्व field views परतवतो.
- `chunk_managed()`: पुढील `LocalBuf` chunk परतवतो, संपल्यावर `None` परतवतो.
- `into_buf()`: उरलेले response body एक `LocalBuf` मध्ये aggregate करतो.
- `json::<T>()`: उरलेले response body JSON मध्ये decode करतो.

Request body आणि status code types अनुक्रमे `Body`, `Method`, `StatusCode` आणि `HeaderPair` आहेत; `Method::custom` RFC 9110 च्या token syntax नुसार custom methods validate करते.

## middleware

Middleware `AsyncFn` वर आधारित आहे: service कोणतेही `AsyncFn(Request) -> Result<Response>` असू शकते, middleware `AsyncFn(Request, Next<&S>) -> Result<Response>` आहे. `pipe` दोन्ही combine करतो, `Middleware` combined result आणखी wrap करतो, संपूर्ण lan मध्ये dynamic dispatch नाही.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Configuration store करायच्या middleware साठी `Mid` implement करा: त्याची `run` method internal service generic parameter म्हणून घेते, त्यामुळे helper functions ला specific service type नावाची गरज नसते, तरीही पूर्णपणे monomorphized राहते.

- `retry_mid(RetryCfg)`: फक्त idempotent methods retry करतो; default दोन वेळा retry. `RetryCfg` मध्ये `with_max_retry`, `with_delay`, `with_backoff` आणि `with_retry_if` समर्थित, built-in判定 `UnexpectedEof`, connection reset, broken pipe आणि timeout कव्हर करते. Response body re-play न करता येणाऱ्या requests (उदा. open file) retry होत नाहीत.
- `timeout_mid(Duration)`: single attempt ची deadline, timeout झाल्यास `ReqError::Timeout` परतवतो.
- `header_mid(name, value)`: तो field नसल्यास inject करतो.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` inject करतो.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` raw `AsyncFn` middleware ला接入 करतो, `Middleware::with_mid` `Mid` constructor ला, दोन्ही alternating chainable combination करता येतात.

## thread-local default client

`install_default_client(client)` एक specific client current thread मध्ये install करतो, `clear_default_client()` remove करतो. नंतर free functions थेट call करता येतात, client explicitly hold करण्याची गरज नाही:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Free functions मध्ये `get`, `post`, `put`, `delete`, `head` आणि `request(method, url)` includes, `DefaultRequestBuilder` परतवतात, send नंतर `DefaultResponse` मिळते. Default slot `thread_local! { LazyCell<RefCell<Option<...>>> }` मध्ये साचवले जाते, वापर न झाल्यास allocation होत नाही.

ही convenience path specific driver type erase करणे आवश्यक असते, त्यामुळे प्रत्येक call मध्ये एक local future box होते; typed `Client` आणि संपूर्ण middleware pipeline zero-boxing राहते. Client install न झाल्यास send `ReqError::NoDefaultClient` परतवतो.

## connection reuse आणि protocol negotiation

HTTP/1.1 connections साइटनुसार `ConnPool` मध्ये ठेवले जातात. Response body पूर्णपणे drain आणि `keep-alive` वैध असल्यास, lease `mark_reusable` ने pool मध्ये परततो; early discard, protocol error किंवा timeout झालेल्या connections थेट close होतात. Executor वर 1 Hz reclaim hook expired idle connections साफ करतो, `Client::idle_conn_cnt()`, `idle_site_cnt()` ने pool status observe करता येते.

HTTP/2 connections साइटनुसार single-core map मध्ये साठवले जातात, त्याच connection वरचे multiple requests प्रत्येक स्वतंत्र `H2Stream` hold करतात. Connection ला `GOAWAY`, transport failure किंवा close मिळाल्यावर, पुढील lookup ती remove करून आवश्यकता नुसार नवीन तयार करतो; map मध्ये site limit आहे, त्यापलीकडे गेलेस तर unavailable connections आधी evict होतात.

Protocol निवडताना:

- Plaintext plus `H2PriorKnowledge`: `TcpStream` थेट split करून HTTP/2 prior knowledge पाठवतो.
- Plaintext plus इतर policy: HTTP/1.1 वापरतो.
- TLS: handshake नंतर ALPN वाचतो; ALPN ने `h2` negotiate झाल्यास TLS stream split करून HTTP/2 मध्ये जातो, नाहीतर HTTP/1.1 वापरतो.

URL host IPv4 किंवा IPv6 literal असल्यास थेट connect होतो, DNS query होत नाही; इतर hosts RFC 8305 च्या Happy Eyeballs v2 नुसार process होतात: parallel AAAA आणि A query, family-wise interleaved sort, दर 250 ms ला पुढील connection attempt, पहिली successful connection बाकी cancel करते. एका family च्या query fail किंवा empty असल्याने दुसऱ्या family वर परिणाम होत नाही.

Redirect default maximal 5 hops, 301, 302, 303, 307, 308 समर्थित. 303 आणि 301/302 चे non-idempotent requests `GET` मध्ये बदलतात आणि request body drop होतो, तसेच त्या request body वर्णन करणारे fields delete होतात; 307/308 method आणि re-playable request body राखतात, re-play न झाल्यास response तसेच परतवतो. Relative `Location` RFC 3986 नुसार merge होतो, `#fragment` सारखे fragment-only reference current path आणि query string राखतो, cross-origin jump मध्ये `authorization`, `cookie`, `proxy-authorization` आणि जुने `host` fields delete होतात. Hop limit संपल्यास `ReqError::TooManyRedirect` परतवतो; `with_max_redirect` 0 केल्यास follow करत नाही, थेट `3xx` response परतवतो.

## module structure

- `src/client.rs`: client, builder, request आणि response, default client आणि protocol dispatch.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` आणि retry, timeout, header injection.
- `src/auth.rs`: URL parsing आणि 24-byte inline authority.
- `src/pool.rs`: site आणि total control नुसार idle connection pool आणि reclaim hook.
- `src/h1.rs`: HTTP/1.1 message scan, header parsing, chunked decoding आणि request encoding.
- `src/hpack.rs`: RFC 7541 static table, standard Huffman codec आणि 4 KB dynamic table.
- `src/h2.rs`: RFC 9113 frame codec, bidirectional flow control, stream state machine आणि connection entry.
- `src/error.rs`: unified `ReqError`, dependency errors transparent forward.
- `tests/client.rs`: HTTP/1.1, HTTP/2, file upload, redirect, JSON, middleware, default client आणि TLS end-to-end cases.
- `tests/h2.rs`: HPACK codec, frame state machine, flow control, cancel आणि wakeup regression cases.
- `tests/miri_mem.rs`: cancel, partial-packet retry, hundred-stream cancel, reclaim-zero आणि thousand-connection density audit.

## tests

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` च्या simulated भाग Miri च्या Tree Borrows आणि strict provenance checks खाली चालतो; real loopback भाग Linux आणि macOS वर एक हजार keep-alive connections तयार करतो, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` आणि `kb_per_conn` छापतो, आणि descriptor count start बिंदूवर परतला आहे ते verify करतो. Linux मध्ये `ktls` on आणि kernel मध्ये `tls` module load असल्यास, `ktls_cnt` 1000, `user_tls_size` 0 असले पाहिजे; नाहीतर user-space TLS वर परततो, प्रति-connection占用 2 KB पेक्षा कमी.
