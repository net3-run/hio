[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

ເຄືອຂ່າຍ HTTP ຄ້າຍເຊັກເທ thread ຂອງ hio.

ໂມງນຳ URL, connection pool, HTTP/1.1 message, HTTP/2 multiplexing, HPACK, DNS, TLS ແລະ JSON ໃສ່ໂຄງສ້າງດຽວກັນ, ແຕ່ແຕ່ລະສ່ວນເປັນເອກະລາກກັນ: ແຕ່ລະ connection ມີສ່ວນຊັບຂອງ core ເດັດດ່າວ, ສະຖານະການດູແລໂດຍ `Rc`, `RefCell`, `Cell`, ຖ່າງເຮັດວຽກໂຮງບໍ່ມີ lock ແລະ atomic operation.

ແຜ່ນເທິງສາມາດຂຽນ `get`, `post` ແລະ `.await` ດຽວກັບ client ປົກກະຕິ, ຖ່າງລຸ່ມຍັງຄຸນຈຸ້ນ single-core connection pool ແລະ multiplexing connection; middleware ນຳ Rust 2024 ເຂົ້າໃຊ້ `AsyncFn` ອັດຕາມຮ່ວມກັນ, ວົງເທັບທັງໝົດມີ monomorphization ໃນ compile time, ບໍ່ສ້າງ `Box<dyn ...>`.

## ຄຸນສົມບັດຫຼັກ

- ລະດັບ core ເດັດດ່າວ ແລະ ບໍ່ມີ lock: connection pool, stream table, flow window ມີໂຄງສ້າງຕາມ thread ownership, ບໍ່ໂພກສ່ວນຊັບຂ້າມ core.
- ການຄຸນຈຸ້ນ connection: HTTP/1.1 idle connection ຮັບຊົມຕາມ site, ນຳ `keep-alive` response drain ຄົບແລ້ວສະແດງກັບ pool ຢ່າງອັດຕະໂນມັດ; HTTP/2 connection ພັກຊົນຕາມ site ແລະ ຄຸນຈຸ້ນ.
- ການຕົກລົງ protocol ຢ່າງອັດຕະໂນມັດ: TLS ສະໜາງ `h2` ແລະ `http/1.1` ຕາມ `AlpnPolicy`, ນຳ handshake ແລ້ວ ວັນໄວ້ຕາມ `alpn_protocol` ອັດຕາ multiplexing ຫຼື message connection; plaintext ສາມາດໃຊ້ HTTP/2 prior knowledge ໂດຍກົງ.
- ການ upload zero-copy: `.body_file(file, offset, len)` ໃຊ້ `send_file` ໃນ plaintext ຫຼື kernel offload connection; ໃນ user-space TLS ອັດຕາ encrypt read/write ຢ່າງອັດຕະໂນມັດ, ບໍ່ເລີກ record protection.
- ການ receive zero-copy: HTTP/2 `chunk_managed` ສະແດງກັບ pooled frame block ໂດຍກົງ; HTTP/1.1 ຈາກ connection read window ສຳເນັດ copy ແລ້ວ ສະແດງກັບ window ໂດຍໄວ.
- Monomorphized middleware: `AsyncFn`, `Next`, `pipe` ແລະ `Middleware` ສ້າງ zero-boxing pipeline, retry, timeout ແລະ authentication header ທັງໝົດມີ inline ໃນ compile time.
- ການປ້ອງກັນ message ທີ່ໜຶ່້ນ: conflict `Content-Length`, `Transfer-Encoding` ແລະ `Content-Length` ອັດຕາມຢູ່ຮ່ວມກັນ, obs-fold ແລະ ຄວາມສ່ຽງຂອງ request smuggling ທັງໝົດຈະຖືກປະຕິເສດ.
- JSON ທີ່ສາມາດເລືອກ: ຕັ້ງ `sonic-rs` ອາດໃຊ້ໄດ້ເມື່ອ active `json` feature, default build ບໍ່ມີ JSON dependency.

## ເລີ່ມຕົ້ນໄວ

ຕົວຢ່າງລຸ່ມນີ້ມີສ່ວນຢ່າງກັບ `examples/req_basic.rs`, ຕັ້ງ keep-alive server ໃນ deterministic mock backend, ຮັບຜົນສະແດງ retry middleware, authentication header middleware, thread-local `get`/`post` ແລະ `into_buf` ຕາມລຳດັບ.

```rust
//! ເຮັດວຽກ HTTP/1.1 demo ໃນ deterministic mock backend.
//!
//! ພາບບັດຈະ start keep-alive server ໃນ process ກ່ອນ, ຕັ້ງໃຈ truncate response ທຳອິດ ເພື່ອໃຫ້ retry middleware ມີວຽກ,
//! ຈາກນັ້ນ ແຍກເສີ່ງ request ຜ່ານ typed client ແລະ thread-local convenience function.
//! ທັງໝົດບໍ່ແຕະ real socket, ດ້ວຍເຫດນີ້ສາມາດ run ຄົບໃນ platform ທຸກຢ່າງ.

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

/// ເທດບຸນສູງສຸດຂອງ server demo ເຮັດວຽກ read ໃນຮູບດາວໜຶ່ງ.
const READ_CHUNK: usize = 4096;

/// Response body ທີ່ server ສະແດງກັບຫຼັງຈາກ connection ສຳເລັດ.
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

    // Request ທຳອິດ ກໍ່ຕົກໃສ່ response ທີ່ truncated, retry middleware ເປີດ connection ອີກທາງ ແລ້ວສຳເລັດ.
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

    // Header middleware ເພີ່ມ field ໃສ່ request ປົກກະຕິ.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Convenience path ໃຊ້ thread-local default client.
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

    // Middleware constructor ຄື value ປົກກະຕິ; ເຫຼັງນີ້ພຽງ demo build header helper value ໂດຍບໍ່ hold client.
    let _mid = header_mid("x-example", "value");
  });
}

/// ສືບຕໍ່ read ເພີ່ມໄປຂຽນໃສ່ `buf`, ສິ້ນສຸດ input ສະແດງກັບ `false`.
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

/// Read request header ແລະ ສະແດງກັບ length.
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

/// Serve keep-alive request; truncate response ທຳອິດໂດຍໃຈຕັ້ງ.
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

## Feature flags

ບໍ່ active optional dependency ດ້ວຍ default.

- `json`: active `sonic-rs` encode/decode, ເພີ່ມ `.json_body()`, `Response::json()` ແລະ `DefaultResponse::json()`.
- `tls`: active `hio_tls` ແລະ `rustls`, ເພີ່ມ HTTPS, ALPN negotiation ແລະ `ClientBuilder::with_tls_cfg`.
- `ktls`: ໃນ `tls` ເອີ້ນ TLS record layer ໂດຍ Linux kernel, ນຳ handshake ແລ້ວ connection ບໍ່ຄຸ້ມ user-space TLS ຊົນ; ເມື່ອ kernel ບໍ່ໄດ້ load `tls` module, ອັດຕາ user-space ຢ່າງອັດຕະໂນມັດ.

ໃນ `Cargo.toml` dependencies ສາມາດ active ຕາມຄວາມຕ້ອງການ, ຕົວຢ່າງ active JSON ແລະ TLS ຮ່ວມກັນ: `features = ["json", "tls"]`.

## Client

`ClientBuilder::new(driver)` ຮັບ driver ເກົ່າ, ສ້າງແລ້ວຖືໄດ້ `Client` ທີ່ສາມາດ clone. Clone ມີ reference count ເພີ່ມ 1 ຄັ້ງ, ທັງໝົດ handle ພ້ອມ connection pool, parser ແລະ TLS ຕັ້ງຄວາມ.

ຕັ້ງຄວາມໃຊ້ຈຳນວນຫຼາຍ:

- `with_timeout(Duration)`: deadline ສຳລັບ request ທັງໝົດ, `.timeout()` ສາມາດ override ຕາມ request.
- `with_pool_cfg(PoolCfg)`: idle connection limit ຕາມ site ແລະ global, idle lifetime.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ຫຼື `H2PriorKnowledge`.
- `with_default_header(name, value)`: inject ເມື່ອ request ບໍ່ມີ field ນີ້.
- `with_max_redirect(u32)`: default 5; ໃນຄ່າ 0 ບໍ່ follow redirect.
- `with_resolver(Resolver)`: ໂທນ default DNS resolver.
- `with_clock(Rc<dyn Clock>)`: ໂທນ clock ທີ່ໃຊ້ idle timestamp, deterministic test ນຳ mock driver.
- `with_tls_cfg(ClientConfig)`: ໃຊ້ rustls config ທີ່ caller ສ້າງ; build time ຍັງ override `alpn_protocols` ແລະ active flow key extraction.
- `with_root_cert(der)`: ເພີ່ມ DER trust anchor ໃສ່ default config.

Default TLS config ສູນ root cert ຖື່ນ, HTTPS ຕ້ອງໃຫ້ trust anchor ຫຼື full config ໂດຍກົງ, ສ້ອນ handshake ຈະ fail ເພາະບໍ່ສາມາດ verify server cert.

```rust
// system_root_li() ລາຍ platform cert store, ສະແດງກັບ CertificateDer list.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// ກໍ່ສາມາດເອີ້ນ .with_root_cert(der) ເພື່ອເພີ່ມ trust anchor ດຽວໜຶ່ງ.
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

`Client` ສະໜາງ `get`, `post`, `put`, `delete`, `head` ແລະ `request(method, url)`. `RequestBuilder` methods ທັງໝົດ chain:

- `header(name, value)`: append field, ຊື່ ບັນວ່າ lowercase.
- `body_buf(impl IoBuf)`: copy visible prefix ເປັນ in-memory body.
- `body_local(LocalBuf)`: ໂພກສ່ວນ in-memory body ໂດຍກົງ, ບໍ່ copy ອີກ.
- `body_file(file, offset, len)`: ໃຊ້ file range ເປັນ request body.
- `timeout(Duration)`: override ນີ້ request deadline.
- `json_body(&T)`: serialize ເປັນ JSON body ແລະ ຕັ້ງ content type.
- `send()`: ເສີ່ງໃນ default pipeline.
- `send_with(mid)`: ໂຫລ່ມ middleware ອີກຊັ້ນໆນອກ `Client::execute`.
- `into_request()`: ຫຍໍ້ວ່າ parse URL ແລະ ສະແດງກັບ `Request`, ເພື່ອ custom service combination.

`Response` ສະໜາງ:

- `status()`: `StatusCode`, ມີ `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ແລະ `is_informational()`.
- `header(name)`: search first field ຕາມ name, case-insensitive.
- `header_li()`: ສະແດງກັບ all field views ຕາມ wire order.
- `chunk_managed()`: ສະແດງກັບ next `LocalBuf` chunk, end ສະແດງກັບ `None`.
- `into_buf()`: aggregate ບ່ອນບ້ານ response body ເປັນ `LocalBuf`.
- `json::<T>()`: decode ບ່ອນບ້ານ response body ເປັນ JSON.

Request body ແລະ status code types ຄື `Body`, `Method`, `StatusCode` ແລະ `HeaderPair`; `Method::custom` ຈະ validate custom method ຕາມ RFC 9110 token syntax.

## Middleware

Middleware ເຊື່ອມຢູ່ເທິງ `AsyncFn`: service ຄື arbitrary `AsyncFn(Request) -> Result<Response>`, middleware ຄື `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` ອັດຕາສອງສ່ວນ, `Middleware` ວຽມກອງຜົນລັບສ້າງເພີ່ມ, ວົງເທັບທັງໝົດບໍ່ມີ dynamic dispatch.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware ທີ່ຕ້ອງ save config ໃຊ້ `Mid` implement: `run` method ຂອງມັນ ນຳ internal service ເປັນ generic parameter, ດ້ວຍເຫດນີ້ helper function ບໍ່ຕ້ອງ name concrete service type, ຍັງ monomorphized ທັງໝົດ.

- `retry_mid(RetryCfg)`: retry ຫ້າງ method ທີ່ idempotent; default retry 2 ຄັ້ງ. `RetryCfg` ສະໜາງ `with_max_retry`, `with_delay`, `with_backoff` ແລະ `with_retry_if`, built-in predicate ຕາບ `UnexpectedEof`, connection reset, broken pipe ແລະ timeout. Request ທີ່ body ບໍ່ສາມາດ replay ໄດ້ (ຕົວຢ່າງ file ທີ່ເປີດໄວ້) ບໍ່ retry.
- `timeout_mid(Duration)`: deadline ສຳລັບ single attempt, timeout ສະແດງກັບ `ReqError::Timeout`.
- `header_mid(name, value)`: inject ເມື່ອ field ນີ້ບໍ່ມີ.
- `bearer_auth_mid(token)`: inject `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` ນຳ raw `AsyncFn` middleware, `Middleware::with_mid` ນຳ `Mid` constructor, ສອງສ່ວນສາມາດ chain alternate.

## Thread-local default client

`install_default_client(client)` ໃສ່ concrete client ໃສ່ current thread, `clear_default_client()` ລ້າງ. ຫຼັງຈາກນີ້ສາມາດ call free function ໂດຍກົງ, ບໍ່ຕ້ອງ hold client:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Free functions ສະຫຼຸບ `get`, `post`, `put`, `delete`, `head` ແລະ `request(method, url)`, ສະແດງກັບ `DefaultRequestBuilder`, ນຳ send ແລ້ວ ໄດ້ `DefaultResponse`. Default slot ໃຊ້ `thread_local! { LazyCell<RefCell<Option<...>>> }` save, ບໍ່ allocate ເມື່ອບໍ່ໃຊ້.

ທາງເພີດເພີ່ມນີ້ຕ້ອງ erase concrete driver type, ດ້ວຍເຫດນີ້ call ທຸກຄັ້ງ box local future; concrete `Client` ແລະ middleware pipeline ທັງໝົດຍັງ zero-boxing. ເມື່ອບໍ່ install client, send ສະແດງກັບ `ReqError::NoDefaultClient`.

## Connection reuse ແລະ protocol negotiation

HTTP/1.1 connection ໃສ່ `ConnPool` ຕາມ site. ເມື່ອ response body drain ຄົບ ແລະ `keep-alive` valid, lease ໃຊ້ `mark_reusable` ກັບ pool; ສັ້ນນັ້ນ, protocol error ຫຼື timeout connection ຊ້າງ direct close. 1 Hz recycle hook ໃນ executor ຈະ clean expired idle connections, `Client::idle_conn_cnt()`, `idle_site_cnt()` ສາມາດ observe pool state.

HTTP/2 connections ພັກຊົນຕາມ site ໃນ single-core map, ນຳ connection ດຽວກັນ multiple requests ທັງໝົດມີ independent `H2Stream`. ເມື່ອ connection ຮັບ `GOAWAY`, transport failure ຫຼື close, ສະເດີ່ນ search ຈະ remove ແລ້ວ create new ຕາມຄວາມຕ້ອງການ; map ມີ site limit, ດຽວນຳ limit ຈະ evict unavailable connections ກ່ອນ.

ວັນໄວ້ protocol:

- Plaintext + `H2PriorKnowledge`: direct split `TcpStream`, ເສີ່ງ HTTP/2 prior knowledge.
- Plaintext + ອື່ນໆ policy: ໃຊ້ HTTP/1.1.
- TLS: ນຳ handshake ແລ້ວ read ALPN; negotiate `h2` ຈາກນັ້ນ split TLS stream ເຂື້ນ HTTP/2, ສ້ອນ ໃຊ້ HTTP/1.1.

URL host ຄື IPv4 ຫຼື IPv6 literal ຈາກນັ້ນ direct connect, ບໍ່ issue DNS query; host ອື່ນໆ ຕາມ RFC 8305 Happy Eyeballs v2: parallel query AAAA ແລະ A, sort ຕາມ family interleave, ທຸກ 250 ms ເລີ່ມ connection ຕໍ່ໄປ, ທີ່ສຳເລັດທຳອິດ ຊະນະ ແລະ cancel ອື່ນໆ. ເມື່ອ family ດ້ວຍ fail ຫຼື empty ບໍ່ delay ອື່ນ.

Redirect default ທາງສູງສຸດ 5 hops, ສະໜາງ 301, 302, 303, 307, 308. 303 ແລະ 301/302 non-idempotent requests ຈະ convert ເປັນ `GET` ແລະ discard request body, ຫໍ່ຖອຍ field ທີ່ describe request body; 307/308 ຫ້າງ method ແລະ replayable request body, ບໍ່ replay ໄດ້ ຈາກນັ້ນ return response ດ້ວຍມຸມ. ຖິ່ງ relative `Location` ຕາມ RFC 3986 combine, `#fragment` ດຽວ fragment reference ຫ້າງ current path ແລະ query string, cross-origin redirect ຈະ remove `authorization`, `cookie`, `proxy-authorization` ແລະ ໂຮງ `host` field. ເມື່ອ hops ສຳເລັດ return `ReqError::TooManyRedirect`; ໃນ `with_max_redirect` ໃສ່ 0 ບໍ່ follow, direct return `3xx` response.

## Module structure

- `src/client.rs`: client, builder, request ແລະ response, default client ແລະ protocol dispatch.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` ແລະ retry, timeout, header injection.
- `src/auth.rs`: URL parsing ແລະ 24-byte inline authority.
- `src/pool.rs`: idle connection pool ຕາມ site ແລະ total control ແລະ recycle hook.
- `src/h1.rs`: HTTP/1.1 message scanning, header parsing, chunked decoding ແລະ request encoding.
- `src/hpack.rs`: RFC 7541 static table, canonical Huffman encode/decode ແລະ 4 KB dynamic table.
- `src/h2.rs`: RFC 9113 frame encode/decode, bidirectional flow control, stream state machine ແລະ connection entry.
- `src/error.rs`: ຕາບ `ReqError`, dependency error transparent forwarding.
- `tests/client.rs`: HTTP/1.1, HTTP/2, file upload, redirect, JSON, middleware, default client ແລະ TLS end-to-end cases.
- `tests/h2.rs`: HPACK encode/decode, frame state machine, flow control, cancel ແລະ wakeup regression cases.
- `tests/miri_mem.rs`: cancel, half-packet retry, hundred-stream cancel, recycle zero ແລະ thousand-connection density audit.

## Test

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` ເຮັດວຽກ simulated part ໃນ Miri Tree Borrows ແລະ strict provenance check; real loopback part ໃນ Linux ແລະ macOS ສ້າງ 1000 keep-alive connections, print `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ແລະ `kb_per_conn`, ແລະ validate descriptor count ກັບ start point. Linux active `ktls` ແລະ kernel ໄດ້ load `tls` module, `ktls_cnt` ຄວນເປັນ 1000, `user_tls_size` ຄວນເປັນ 0; ສ້ອນ ອັດຕາ user-space TLS, per-connection occupancy ໃຫຍ່ກວ່າ 2 KB.
