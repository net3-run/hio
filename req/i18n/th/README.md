[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

HTTP client แบบ thread-local ของ hio.

รวม URL, connection pool, HTTP/1.1 message, HTTP/2 multiplexing, HPACK, DNS, TLS และ JSON ไว้ในเลเยอร์เดียวกัน แต่แต่ละส่วนแยกจากกัน: แต่ละ connection เกี่ยวข้องกับ core เดียวเท่านั้น state จัดการด้วย `Rc`, `RefCell`, `Cell` hot path ไม่มี lock และ atomic operation.

เลเยอร์บนเขียน `get`, `post` และ `.await` ได้เหมือน client ทั่วไป ส่วนล่างยังคง reuse connection pool แบบ single-core และ multiplexed connection; middleware ใช้ `AsyncFn` ของ Rust 2024 ประกอบกัน ทั้ง chain monomorphize ตอน compile ไม่เกิด `Box<dyn ...>`.

## จุดเด่นหลัก

- Single-core lock-free: connection pool, flow table, flow window ทั้งหมด model ตาม thread ownership ไม่ share ข้าม core.
- Connection reuse: idle connection ของ HTTP/1.1 ถูก recycle ตาม site หลัง response `keep-alive` หมดแล้วจะกลับเข้า pool อัตโนมัติ; HTTP/2 connection อยู่นานตาม site และ reuse.
- Protocol auto-negotiation: TLS ให้ `h2` และ `http/1.1` ตาม `AlpnPolicy` หลัง handshake เลือก multiplexing หรือ message connection ตาม `alpn_protocol`; plaintext ใช้ HTTP/2 prior knowledge ได้โดยตรง.
- Zero-copy upload: `.body_file(file, offset, len)` ใช้ `send_file` บน connection แบบ plaintext หรือ kernel offload; บน user-space TLS จะ fallback เป็น encrypted read/write อัตโนมัติ ไม่ bypass record protection เลย.
- Zero-copy receive: `chunk_managed` ของ HTTP/2 คืน pooled frame chunk โดยตรง; HTTP/1.1 copy จาก connection read window ครั้งเดียวแล้วคืน window ทันที.
- Monomorphized middleware: `AsyncFn`, `Next`, `pipe` และ `Middleware` ประกอบเป็น zero-boxing pipeline, retry, timeout และ auth header ถูก inline ตอน compile ทั้งหมด.
- Strict message protection: ความเสี่ยง request smuggling เช่น `Content-Length` ขัดแย้ง, `Transfer-Encoding` อยู่ร่วมกับ `Content-Length`, obs-fold จะถูก reject ทั้งหมด.
- JSON optional: ดึงเข้า `sonic-rs` เฉพาะเมื่อเปิด feature `json` build ค่าเริ่มต้นไม่มี JSON dependency.

## เริ่มต้นเร็ว

ตัวอย่างด้านล่างตรงกับ `examples/req_basic.rs`, เปิด keep-alive server บน deterministic mock backend แล้วสาธิต retry middleware, auth header middleware, thread-local `get`/`post` และ `into_buf` เป็นลำดับ.

```rust
//! HTTP/1.1 demo ที่ทำงานบน deterministic mock backend.
//!
//! โปรแกรมเปิด keep-alive server ในโปรเซสก่อน แล้วตัด response แรกให้ขาดจงใจเพื่อให้ retry middleware มีงานทำ,
//! จากนั้นส่ง request ผ่าน typed client และ convenience function แบบ thread-local ตามลำดับ.
//! ไม่แตะ real socket เลย จึงรันเสร็จได้ทันทีบนทุก platform.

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

/// จำนวนไบต์สูงสุดที่ demo server อ่านครั้งเดียว.
const READ_CHUNK: usize = 4096;

/// response body ที่ server คืนเมื่อ connection ปกติแล้ว.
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

    // Request แรกเจอ response ที่ถูกตัด, retry middleware เปิด connection ใหม่แล้วสำเร็จ.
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

    // Header middleware ฉีด field หนึ่งเข้า request ธรรมดา.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // Convenience path ใช้ default client แบบ thread-local.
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

    // Middleware constructor เป็นแค่ค่าธรรมดา; แถwnี้สาธิตว่าไม่จำเป็นต้องถือ client ก็สร้าง header helper value ได้.
    let _mid = header_mid("x-example", "value");
  });
}

/// อ่านไบต์เพิ่มเติมเขียนลง `buf`, คืน `false` เมื่อ input หมด.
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

/// อ่าน request header หนึ่งแล้วคืนความยาว.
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

/// รับ keep-alive request; response แรกถูกตัดจงใจ.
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

## Feature toggle

ค่าเริ่มต้นไม่เปิด optional dependency ใดเลย.

- `json`: เปิด `sonic-rs` encode/decode, เพิ่ม `.json_body()`, `Response::json()` และ `DefaultResponse::json()`.
- `tls`: เปิด `hio_tls` และ `rustls`, เพิ่ม HTTPS, ALPN negotiation และ `ClientBuilder::with_tls_cfg`.
- `ktls`: บนพื้นฐานของ `tls`, ส่ง TLS record layer ให้ Linux kernel หลัง handshake connection ไม่ใช้ user-space TLS state อีก; ถ้า kernel ยังไม่ load `tls` module จะ fallback เป็น user-space อัตโนมัติ.

เปิดตามต้องการใน dependencies ของ `Cargo.toml`, เช่นเปิด JSON กับ TLS พร้อมกัน: `features = ["json", "tls"]`.

## Client

`ClientBuilder::new(driver)` รับ driver หนึ่ง แล้ว build ได้เป็น `Client` ที่ clone ได้; clone เพิ่ม ref count แค่ครั้งเดียว, ทุก handle share connection pool, parser และ TLS config ร่วมกัน.

การตั้งค่าที่ใช้บ่อย:

- `with_timeout(Duration)`: timeout ค่าเริ่มต้นของ request ทั้งชุด, `.timeout()` overwrite ต่อ request ได้.
- `with_pool_cfg(PoolCfg)`: upper limit ของ idle connection ต่อ site และรวมทั้งหมด, idle lifetime.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` หรือ `H2PriorKnowledge`.
- `with_default_header(name, value)`: ฉีดเมื่อ request ขาด field นี้.
- `with_max_redirect(u32)`: ค่าเริ่มต้น 5; ตั้งเป็น 0 จะไม่ follow redirect.
- `with_resolver(Resolver)`: เปลี่ยน DNS resolver ค่าเริ่มต้น.
- `with_clock(Rc<dyn Clock>)`: เปลี่ยน clock ที่ใช้กับ idle timestamp, ใน deterministic test ส่ง mock driver เข้าไป.
- `with_tls_cfg(ClientConfig)`: ใช้ rustls config ที่ caller สร้าง; ตอน build จะ overwrite `alpn_protocols` และเปิด traffic key extraction อยู่ดี.
- `with_root_cert(der)`: เพิ่ม trust anchor แบบ DER เข้า default config.

Root cert collection ของ default TLS config ว่าง, HTTPS ต้อง provide trust anchor หรือ full config อย่างชัดเจน ไม่งั้น handshake จะ fail เพราะ verify server certificate ไม่ได้.

```rust
// system_root_li() อ่าน platform cert store, คืน list ของ CertificateDer.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// หรือเรียกแค่ .with_root_cert(der) เพื่อเพิ่ม trust anchor ตัวเดียวก็ได้.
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

`Client` ให้ `get`, `post`, `put`, `delete`, `head` และ `request(method, url)`; method ทั้งหมดของ `RequestBuilder` เป็น chained:

- `header(name, value)`: เพิ่ม field, ชื่อถูก normalize เป็น lowercase.
- `body_buf(impl IoBuf)`: copy visible prefix เป็น in-memory body.
- `body_local(LocalBuf)`: ส่งมอบ in-memory body โดยตรง ไม่ copy อีก.
- `body_file(file, offset, len)`: ใช้ช่วงของ file เป็น request body.
- `timeout(Duration)`: overwrite timeout ของ request รอบนี้.
- `json_body(&T)`: serialize เป็น JSON body และตั้ง content type.
- `send()`: ส่งผ่าน default pipeline.
- `send_with(mid)`: ห่อ middleware อีกชั้นนอก `Client::execute`.
- `into_request()`: แค่ parse URL แล้วคืน `Request`, สะดวกต่อการ compose service ของตัวเอง.

`Response` เปิดให้ใช้:

- `status()`: คืน `StatusCode`, มี `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` และ `is_informational()`.
- `header(name)`: ค้นหา field แรกตามชื่อ, ไม่ case-sensitive.
- `header_li()`: คืน view ของทุก field ตามลำดับใน wire.
- `chunk_managed()`: คืน `LocalBuf` chunk ถัดไป, คืน `None` เมื่อหมด.
- `into_buf()`: รวม response body ที่เหลือทั้งหมดเข้า `LocalBuf` เดียว.
- `json::<T>()`: decode response body ที่เหลือเป็น JSON.

ประเภทของ request body และ status code คือ `Body`, `Method`, `StatusCode` และ `HeaderPair` ตามลำดับ; `Method::custom` จะ validate custom method ตาม token grammar ของ RFC 9110.

## Middleware

Middleware ฐานอยู่บน `AsyncFn`: service คือ `AsyncFn(Request) -> Result<Response>` ใดก็ได้, middleware คือ `AsyncFn(Request, Next<&S>) -> Result<Response>`; `pipe` รวมทั้งสอง, `Middleware` ห่อผลลัพธ์ที่ได้ต่อ ทั้ง chain ไม่มี dynamic dispatch.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

middleware ที่ต้องเก็บ config ใช้ `Mid`: method `run` ของมันรับ internal service เป็น generic parameter ดังนั้น helper function ไม่ต้องระบุ service type เฉพาะ ยังคง monomorphized เต็มที่.

- `retry_mid(RetryCfg)`: retry เฉพาะ idempotent method; ค่าเริ่มต้น retry 2 ครั้ง; `RetryCfg` รองรับ `with_max_retry`, `with_delay`, `with_backoff` และ `with_retry_if`, built-in check ครอบคลุม `UnexpectedEof`, connection reset, broken pipe และ timeout; request ที่ response body replay ไม่ได้ (เช่น file ที่เปิดอยู่) จะไม่ retry.
- `timeout_mid(Duration)`: timeout ต่อการลองครั้งเดียว, ถ้าเกินคืน `ReqError::Timeout`.
- `header_mid(name, value)`: ฉีดเมื่อขาด field นี้.
- `bearer_auth_mid(token)`: ฉีด `authorization: Bearer <token>`.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` ต่อ raw `AsyncFn` middleware, `Middleware::with_mid` ต่อ `Mid` constructor, ทั้งสอง chain แบบสลับกันได.

## Thread-local default client

`install_default_client(client)` ติดตั้ง client เฉพาะเข้า thread ปัจจุบัน, `clear_default_client()` ล้าง; จากนั้นเรียก free function ได้โดยตรงโดยไม่ต้องถือ client:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

free function มี `get`, `post`, `put`, `delete`, `head` และ `request(method, url)`, คืน `DefaultRequestBuilder`, ส่งแล้วได้ `DefaultResponse`; default slot ใช้ `thread_local! { LazyCell<RefCell<Option<...>>> }` เก็บ, ไม่ได้ allocate เมื่อไม่ได้ใช้.

convenience path นี้ต้อง erase driver type เฉพาะ จึงต้อง box local future ทุกครั้งที่เรียก; `Client` แบบ typed กับ middleware pipeline ทั้งหมดยังคง zero-boxing; ถ้ายังไม่ได้ install client ส่งแล้วคืน `ReqError::NoDefaultClient`.

## Connection reuse และ protocol negotiation

HTTP/1.1 connection เก็บใน `ConnPool` ตาม site; เมื่อ response body ถูก drain หมดและ `keep-alive` ยัง valid, lease ใช้ `mark_reusable` คืนเข้า pool; connection ที่ถูก discard ก่อน, protocol error หรือ timeout จะถูก close โดยตรง; reaper hook 1 Hz บน executor จะเคลียร์ stale idle connection, ใช้ `Client::idle_conn_cnt()` และ `idle_site_cnt()` ดู pool state ได้.

HTTP/2 connection เก็บตาม site ใน single-core map, request หลายอันบน connection เดียวแต่ละอันถือ `H2Stream` ส่วนตัว; เมื่อ connection เจอ `GOAWAY`, transfer fail หรือถูก close, look up ครั้งหน้าจะเอาออกแล้วสร้างใหม่ตามต้องการ; map มี site limit, เกินจะ evict connection ที่ใช้ไม่ได้ก่อน.

ตอนเลือก protocol:

- plaintext กับ `H2PriorKnowledge`: สปลิต `TcpStream` โดยตรง ส่ง HTTP/2 prior knowledge.
- plaintext กับ policy อื่น: ใช้ HTTP/1.1.
- TLS: หลัง handshake อ่าน ALPN; ถ้าได้ `h2` ก็สปลิต TLS stream เข้า HTTP/2 ไม่อย่างนั้นใช้ HTTP/1.1.

ถ้า host ใน URL เป็น IPv4 หรือ IPv6 literal จะ connect โดยตรง ไม่ query DNS; host อื่นใช้ Happy Eyeballs v2 ตาม RFC 8305: query AAAA กับ A พร้อมกัน, sort แบบ interleave ตาม family, ทุก 250 ms เปิด connection ถัดไป, อันแรกสำเร็จชนะแล้ว cancel ที่เหลือ; ถ้า query family หนึ่ง fail หรือว่างจะไม่บล็อกอีก family.

Redirect ค่าเริ่มต้นสูงสุด 5 hops, รองรับ 301, 302, 303, 307, 308. 303 และ 301/302 ที่ request ไม่ idempotent จะเปลี่ยนเป็น `GET` แล้วทิ้ง request body พร้อมลบ field ที่อธิบาย body นั้น; 307/308 เก็บ method กับ replayable request body ไว้, ถ้า replay ไม่ได้จะคืน response แบบเดิม. Relative `Location` merge ตาม RFC 3986, fragment-only reference เช่น `#fragment` เก็บ path กับ query string ปัจจุบันไว้, cross-origin redirect จะลบ `authorization`, `cookie`, `proxy-authorization` และ `host` เก่า. Hops หมดจะคืน `ReqError::TooManyRedirect`; ตั้ง `with_max_redirect` เป็น 0 จะไม่ follow, คืน `3xx` response ตรงๆ.

## โครงสร้าง module

- `src/client.rs`: client, builder, request กับ response, default client กับ protocol dispatch.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` กับ retry, timeout, header injection.
- `src/auth.rs`: URL parsing กับ inline authority 24 bytes.
- `src/pool.rs`: idle connection pool ควบคุมตาม site และรวม กับ reaper hook.
- `src/h1.rs`: HTTP/1.1 message scanning, header parsing, chunked decoding กับ request encoding.
- `src/hpack.rs`: RFC 7541 static table, canonical Huffman encode/decode กับ dynamic table 4 KB.
- `src/h2.rs`: RFC 9113 frame encode/decode, bidirectional flow control, stream state machine กับ connection entry.
- `src/error.rs`: `ReqError` แบบ unified, dependency error ถูก forward อย่างโปร่งใส.
- `tests/client.rs`: end-to-end test cases สำหรับ HTTP/1.1, HTTP/2, file upload, redirect, JSON, middleware, default client กับ TLS.
- `tests/h2.rs`: regression test cases สำหรับ HPACK encode/decode, frame state machine, flow control, cancellation กับ wakeup.
- `tests/miri_mem.rs`: cancellation, half-packet retry, 100-stream cancel, reaper-to-zero กับ density audit ของ 1,000 connections.

## การทดสอบ

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

ส่วน mock ของ `tests/miri_mem.rs` รันภายใต้ Tree Borrows กับ strict provenance check ของ Miri; ส่วน real loopback สร้าง keep-alive connection หนึ่งพันบน Linux กับ macOS, พิมพ์ `ktls_cnt`, `user_tls_size`, `rss_delta_kb` และ `kb_per_conn` แล้ว verify ว่าจำนวน descriptor กลับสู่จุดเริ่มต้น; บน Linux ที่เปิด `ktls` และ kernel load `tls` module แล้ว `ktls_cnt` ควรเป็น 1000, `user_tls_size` ควรเป็น 0; ไม่อย่างนั้นจะ fallback เป็น user-space TLS, ใช้ต่อ connection น้อยกว่า 2 KB.
