[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

ក្តីតាង HTTP thread-local របស់ hio។

វាដាក់ URL, pool ការភ្ជាប់, ប៉ារ៉ាម៉ែត HTTP/1.1, multiplexing HTTP/2, HPACK, DNS, TLS និង JSON ក្នុងជាន់តែមួយ ប៉ុន្តែផ្នែក foreach ឯករាជ្យពីគ្នា៖ ការភ្ជាប់ foreach ស្ថិតនៅ core តែមួយ ស្ថានភាពត្រូវបានគ្រប់គ្រងដោយ `Rc`, `RefCell`, `Cell` ផ្លូវក្តៅ (hot path) មិនមាន lock និងសកម្មភាព atomic ទេ។

ជាន់លើអាចសរសេរ `get`, `post` និង `.await` ដូចក្តីតាងទូទៅ ជាន់ក្រោមនៅបន្តប្រើឡើងវិញ pool ការភ្ជាប់ single-core និងការភ្ជាប់ multiplexed  middleware ប្រើ `AsyncFn` របស់ Rust 2024 ដើម្បីរួមបញ្ចូល ខ្សែសង្វាក់ទាំងមូលត្រូវបាន monomorphize នៅពេល compile មិនបង្កើត `Box<dyn ...>` ទេ។

## លក្ខណៈសំខាន់

- Single-core គ្មាន lock៖ pool ការភ្ជាប់, តារាង stream, ចង្កុម (window) ពហុត្រូវបាន model តាម ownership ខ្សែរ មិន share ឆ្លង core ទេ។
- ការប្រើឡើងវិញការភ្ជាប់៖ ការភ្ជាប់ទទេ HTTP/1.1 ត្រូវបាន reclaim តាម site `keep-alive` នៅពេល response ត្រូវបាន drain រាល់ពេលឈប់ដោយស្វ័យប្រវត្តិ ការភ្ជាប់ HTTP/2 ត្រូវបានរក្សាទុកតាម site ហើយប្រើឡើងវិញ។
- ការឆ្លើយតប protocol ដោយស្វ័យប្រវត្តិ៖ TLS តាម `AlpnPolicy` ផ្តល់ `h2` និង `http/1.1` បន្ទាប់ពី handshake តាម `alpn_protocol` ជ្រើសរើស multiplexing ឬការភ្ជាប់ប៉ារ៉ាម៉ែត អត្ថបទ (plaintext) អាចប្រើ HTTP/2 prior knowledge ដោយផ្ទាល់។
- ការបង្កើត (upload) គ្មាន copy៖ `.body_file(file, offset, len)` ដើរតាម `send_file` នៅការភ្ជាប់ plaintext ឬ kernel offload នៅ user-space TLS ដ៏ស្វ័យប្រវត្តិ fallback ទៅការអាន/សរសេរ encrypted មិនឆ្លងកាត់ការការពារ record ទេ។
- ការទទួលគ្មាន copy៖ `chunk_managed` របស់ HTTP/2 ត្រឡប់ frame chunk ដែល pooled ដោយផ្ទាល់ ក្នុង HTTP/1.1 ពីការអាន read window នៃការភ្ជាប់ copy មួយក្តីរួច return window ភ្លាម។
- Middleware monomorphized៖ `AsyncFn`, `Next`, `pipe` និង `Middleware` បង្កើត pipeline គ្មាន boxing ការ retry, timeout និង header អត្តសញ្ញាណ ទាំងអស់ត្រូវបាន inline នៅពេល compile។
- ការការពារប៉ារ៉ាម៉ែតតឹងរឹង៖ ភាព conflict រវាង `Content-Length`, `Transfer-Encoding` និង `Content-Length` ក្នុងពេលតែមួយ ហានិភ័យ request smuggling ដូចជា obs-fold ទាំងអស់ត្រូវបានបដិសេធ។
- JSON ជម្រើស៖ ត្រឹមតែនៅពេល enable feature `json` ទើប import `sonic-rs` build លើកម្រិតមិនមាន JSON ជា dependency។

## ចាប់ផ្តើមរហ័ស

ឧទាហរណ៍ខាងក្រោមត្រូវគ្នានឹង `examples/req_basic.rs` បើកម្តត្រា keep-alive នៅ deterministic mock backend រួចបង្ហាញ middleware retry, middleware header អត្តសញ្ញាណ, thread-local `get`/`post` និង `into_buf`។

```rust
//! ការបង្ហាញ HTTP/1.1 ដំណើរការលើ deterministic mock backend។
//!
//! កម្មវិធីសិនបើកម៉ាស៊ីនបម្រើ keep-alive ក្នុង process ប្រព្រួល (truncate) បង្អួច (response) ទីមួយដើម្បីឱ្យ middleware retry មានកិច្ចការធ្វើ,
//! បន្ទាប់មក send request តាមរយៈ client ដែលមាន type ជាមួយ thread-local convenience function។
//! ពេលកំពុងដំណើរការមិនប៉ះ socket ពិតម្តងទេ ដូច្នេះអាចរៀបចំបានភ្លាមនៅលើ platform ណាមួយ។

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

/// ចំនួន byte អតិបរមាដែលម្តត្រា demo អាននៅពេលតែមួយ។
const READ_CHUNK: usize = 4096;

/// កម្រុង (body) response ដែលម្តត្រាចូលរៀបរូបបញ្ជ្រាយបើការភ្ជាប់ធម្មតា។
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

    // Request ទីមួយជួប response ដែលត្រូវបាន truncate middleware retry បើកការភ្ជាប់ថ្មីមួយទៀតរួចជោគជ័យ។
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

    // Middleware header ផ្ទេរ (inject) field មួយទៅ request ធម្មតា។
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // ផ្លូវ convenience ប្រើ client thread-local លើកម្រិត (default)។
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

    // Constructor របស់ middleware គឺជា value ធម្មតា ខ្ញុំខាងក្រោមនេះតែបង្ហាញថាគ្មាន client ក៏អាច construct helper តម្លៃ header បាន។
    let _mid = header_mid("x-example", "value");
  });
}

/// បន្តអាន byte បន្ថើស (more) ទៅ `buf` នៅពេល input ចប់ ត្រឡប់ `false`។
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

/// អាន request header មួយនិងត្រឡប់ប្រវែង (length) របស់វា។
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

/// បម្រើស (serve) request keep-alive បង្អួច (response) ទីមួយត្រូវបាន truncate ដោយគោលបំណង។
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

## Feature បើក/បិទ (toggle)

លើកម្រិតមិន enable dependency ជម្រើសណាមួយទេ។

- `json`៖ Enable `sonic-rs` ដើម្បី encode/decode បន្ថែម `.json_body()`, `Response::json()` និង `DefaultResponse::json()`។
- `tls`៖ Enable `hio_tls` និង `rustls` បន្ថែម HTTPS, ALPN negotiation និង `ClientBuilder::with_tls_cfg`។
- `ktls`៖ លើ `tls` បញ្ជូន (hand off) ជាន់ TLS record ទៅ Linux kernel បន្ទាប់ពី handshake ការភ្ជាប់មិនចំណាយ user-space TLS state ទៀត បើ kernel មិន load module `tls` ទេ ដ៏ស្វ័យប្រវត្តិ fallback ទៅ user-space។

បើកតាមតម្រូវការក្នុង dependency របស់ `Cargo.toml` ឧទាហរណ៍ enable JSON និង TLS ពេលតែមួយ៖ `features = ["json", "tls"]`។

## ក្តីតាង (Client)

`ClientBuilder::new(driver)` ទទួល driver មួយ បន្ទាប់ពី build ទទួលបាន `Client` ដែលអាច clone បាន។ Clone តែង increment 引用 count ម្តងគត់ ដៃ (handle) ទាំងអស់ share pool ការភ្ជាប់, resolver និង TLS កំណត់។

ការកំណត់ (configuration) ដែលប្រើញឹកញាប់៖

- `with_timeout(Duration)`៖ ពេលកំណត់ (deadline) លើកម្រិតសម្រាប់ request ទាំងមូល `.timeout()` អាច override តាម request។
- `with_pool_cfg(PoolCfg)`៖ ដែនខាងលើ (upper limit) ការភ្ជាប់ទទេសម្រាប់ site foreach និង global ពេលរស់ (survival time) នៃការភ្ជាប់ទទេ។
- `with_alpn(AlpnPolicy)`៖ `Http1Only`, `Auto` ឬ `H2PriorKnowledge`។
- `with_default_header(name, value)`៖ Inject នៅពេល request ខ្វះ field ទាំងនេះ។
- `with_max_redirect(u32)`៖ លើកម្រិត 5 បើកំណត់ 0 មិន follow redirect ទេ។
- `with_resolver(Resolver)`៖ ជំនួស DNS resolver លើកម្រិត។
- `with_clock(Rc<dyn Clock>)`៖ ជំនួស clock ដែល timestamp ទទេប្រើ ក្នុងការសាកល្បង (deterministic test) បញ្ជូន mock driver។
- `with_tls_cfg(ClientConfig)`៖ ប្រើ rustls កំណត់ដែល caller បាន build ពេល build នៅ override `alpn_protocols` ហើយ enable ការ extract key ពហុ (traffic)។
- `with_root_cert(der)`៖ បន្ថែម DER trust anchor មួយទៅកំណត់លើកម្រិត។

កំណត់ TLS លើកម្រិត root certificate ខ្លួនទទេ HTTPS ត្រូវ supply trust anchor ឬកំណត់ពេញលេញដោយច្បាស់លាស់ បើមិនមែន handshake នឹង fail ដោយសារមិនអាច verify កាតិយាបទ (certificate) របស់ម្តត្រាបាន។

```rust
// system_root_li() អានកម្រង់ (store) កាតិយាបទ (certificate) របស់ platform ត្រឡប់ list របស់ CertificateDer។
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// ក៏អាច call តែ .with_root_cert(der) ដើម្បីបន្ថែម trust anchor តែមួយ។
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

`Client` ផ្តល់ `get`, `post`, `put`, `delete`, `head` និង `request(method, url)`។ វិធីសាស្ត្រ (methods) របស់ `RequestBuilder` ទាំងអស់ជា chainable៖

- `header(name, value)`៖ បន្ថែម field ឈ្មោះត្រូវបាន convert ទៅ lowercase តាមប្រព័ន្ធ។
- `body_buf(impl IoBuf)`៖ Copy បដិទេស្ញ័យ (visible prefix) ទៅ body ក្នុង memory។
- `body_local(LocalBuf)`៖ បញ្ជូន body memory ដោយផ្ទាល់ មិន copy ទៀត។
- `body_file(file, offset, len)`៖ ប្រើ range របស់ file ជា request body។
- `timeout(Duration)`៖ Override ពេលកំណត់សម្រាប់ request នេះ។
- `json_body(&T)`៖ Serialize ទៅ JSON body ហើយ set content type។
- `send()`៖ Send តាម pipeline លើកម្រិត។
- `send_with(mid)`៖ Wrap មួយជាន់ middleware ទៀតក្រៅ `Client::execute`។
- `into_request()`៖ ត្រឹម parse URL ហើយ return `Request` សម្រាប់ compose សេវា (service) ផ្ទាល់ខ្លួន។

`Response` បង្ហាញ៖

- `status()`៖ `StatusCode` ដែលមាន `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` និង `is_informational()`។
- `header(name)`៖ ស្វែងរក field ទីមួយតាមឈ្មោះ មិន case-sensitive។
- `header_li()`៖ ត្រឡប់ view នៃ field ទាំងអស់តាម wire order។
- `chunk_managed()`៖ ត្រឡប់ `LocalBuf` chunk បន្ទាប់ នៅពេលចប់ត្រឡប់ `None`។
- `into_buf()`៖ ប្រមូល (aggregate) response body ដែលនៅសល់ទៅ `LocalBuf` មួយ។
- `json::<T>()`៖ Decode response body ដែលនៅសល់ទៅ JSON។

ប្រភេទ request body និង status code គឺ `Body`, `Method`, `StatusCode` និង `HeaderPair` រឺសម្រាប់ `Method::custom` នឹង verify វិធីសាស្ត្រ (method) ផ្ទាល់ខ្លួនតាម token វិញ្ញាសា (syntax) RFC 9110។

## Middleware

Middleware មានផ្នែកស្ថិតលើ `AsyncFn`៖ សេវា (service) គឺជា `AsyncFn(Request) -> Result<Response>`ណាមួយ middleware គឺ `AsyncFn(Request, Next<&S>) -> Result<Response>`។ `pipe` រួមបញ្ចូលទាំងពីរ `Middleware` បន្ត wrap លទ្ធផល ខ្សែសង្វាក់ទាំងមូលគ្មាន dynamic dispatch ទេ។

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Middleware ដែលត្រូវ save កំណត់ (config) ត្រូវបាន implement ដោយ `Mid`៖ វិធីសាស្ត្រ `run` របស់វាដាក់សេវា (service) ខាងក្នុងជា generic parameter ដូច្នេះ auxiliary function មិនត្រូវ name ប្រភេទ service ជាក់លាក់នៅឡើយ ត្រូវ monomorphized ពេញលេញនៅដដែល។

- `retry_mid(RetryCfg)`៖ ត្រឹម retry វិធីសាស្ត្រ (methods) ដែល idempotent លើកម្រិត retry ពីរដង។ `RetryCfg` គាំទ្រ `with_max_retry`, `with_delay`, `with_backoff` និង `with_retry_if` ការកំណត់ (predicate) ក្នុង build ច្រវាញ `UnexpectedEof`, ការ reset ការភ្ជាប់, broken pipe និង timeout។ Request ដែល response body មិនអាច replay បាន (ដូចជា file ដែលបើក) មិន retry។
- `timeout_mid(Duration)`៖ ពេលកំណត់សម្រាប់ trial តែមួយ ពេលកំណត់ (timeout) ត្រឡប់ `ReqError::Timeout`។
- `header_mid(name, value)`៖ Inject នៅពេលខ្វះ field ទាំងនេះ។
- `bearer_auth_mid(token)`៖ Inject `authorization: Bearer <token>`។

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` ភ្ជាប់ (plug in) middleware `AsyncFn` ដើម `Middleware::with_mid` ភ្ជាប់ constructor `Mid` ទាំងពីរអាច chain រវាងគ្នា។

## ក្តីតាង (Client) លើកម្រិត thread-local

`install_default_client(client)` ដាក់ client ជាក់លាក់មួយទៅ thread បច្ចុប្បន្ន `clear_default_client()` លុប។ បន្ទាប់មកអាច call free function ដោយផ្ទាល់ មិនត្រូវ hold client ដោយច្បាស់លាស់៖

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Free function រួមមាន `get`, `post`, `put`, `delete`, `head` និង `request(method, url)` ត្រឡប់ `DefaultRequestBuilder` បន្ទាប់ពី send ទទួល `DefaultResponse`។ 槽 (slot) លើកម្រិតរក្សាដោយ `thread_local! { LazyCell<RefCell<Option<...>>> }` មិន allocate នៅពេលមិនប្រើ។

ផ្លូវ convenience នេះត្រូវ type-erase driver ជាក់លាក់ ដូច្នេះ call .foreach ត្រូវ box local future មួយ ដែលមាន type របស់ `Client` និង pipeline middleware ទាំងមូលរក្សា zero-boxing។ បើមិន install client ទេ send នឹងត្រឡប់ `ReqError::NoDefaultClient`។

## ការប្រើឡើងវិញការភ្ជាប់ និង ALPN

ការភ្ជាប់ HTTP/1.1 ត្រូវបានដាក់ចូល `ConnPool` តាម site។ នៅពេល response body ត្រូវបាន drain ពេញលេញ និង `keep-alive` មានប្រសិទ្ធភាព កម្រាប់ (lease) ប្រើ `mark_reusable` ដាក់ត្រឡើងក្នុង pool ការភ្ជាប់ដែល abandon មុនពេល, protocol error ឬ timeout ត្រូវបាន close ដោយផ្ទាល់។ 1 Hz reclaim hook នៅ executor នឹង clean ការភ្ជាប់ idle ដែលផុតកំណត់ `Client::idle_conn_cnt()` និង `idle_site_cnt()` អាច observe ស្ថានភាព pool។

ការភ្ជាប់ HTTP/2 ត្រូវបានរក្សាទុកតាម site នៅ single-core map ក្នុងការភ្ជាប់តែមួយ request ច្រើន .foreach hold `H2Stream` ឯករាជ្យ។ បន្ទាប់ពីការភ្ជាប់ទទួល `GOAWAY`, transmission fail ឬ close ស្វែងរក (lookup) បន្ទាប់នឹង remove វាហើយ build ថ្មីតាមតម្រូវការ Map មាន site upper limit នៅពេលលើសជាងនេះនឹង evict ការភ្ជាប់មិនអាចប្រើបានមុន។

ពេលជ្រើសរើស protocol៖

- Plaintext កាន់ `H2PriorKnowledge`៖ Split `TcpStream` ដោយផ្ទាល់ បញ្ជូន HTTP/2 prior knowledge។
- Plaintext កាន់ strategy ផ្សេង៖ ប្រើ HTTP/1.1។
- TLS៖ បន្ទាប់ពី handshake អាន ALPN បើ negotiate បាន `h2` ឱ្យ split TLS stream ចូល HTTP/2 មិនមែនប្រើ HTTP/1.1។

បើ URL host ជា IPv4 ឬ IPv6 literal ភ្ជាប់ដោយផ្ទាល់ មិន initiate DNS query នោះ host ផ្សេងៗត្រូវបាន handle តាម RFC 8305 Happy Eyeballs v2៖ Query AAAA និង A ពេលតែមួយ (parallel) តាម family interleave sort រាល់ 250 ms initiate ការភ្ជាប់បន្ទាប់ អ្នកជោគជ័យដំបូងនឹង win ហើយ cancel attempts ផ្សេងៗ។ Query family មួយ fail ឬទទេមិន hold family មួយទៀតទេ។

Redirect លើកម្រិតច្រើនជាង 5 hop គាំទ្រ 301, 302, 303, 307, 308។ Request non-idempotent នៃ 303 និង 301/302 នឹង convert ទៅ `GET` ហើយ drop request body ក្នុងពេលដូចគ្នា លុប field ដែល describe request body នោះ 307/308 រក្សា method និង request body ដែល replayable បាន បើមិនអាច replay បាន នឹង return response ដូចដើម។ កាត់ (relative) `Location` ត្រូវបាន merge តាម RFC 3986 `#fragment` និង fragment reference ផ្សេងៗរក្សា current path និង query string cross-origin redirect នឹង delete `authorization`, `cookie`, `proxy-authorization` និង field `host` ចាស់។ បើ hops អស់នឹង return `ReqError::TooManyRedirect` បើ `with_max_redirect` កំណត់ 0 នឹងមិន follow redirect ទេ return `3xx` response ដោយផ្ទាល់។

## រចនាសម្ព័ន្ធ module

- `src/client.rs`៖ ក្តីតាង, builder, request និង response, client លើកម្រិត និង protocol dispatch។
- `src/mid.rs`៖ Middleware `AsyncFn`, `Next`, `pipe`, `Middleware` និង retry, timeout, header 注入។
- `src/auth.rs`៖ URL parsing និង authority inline 24 byte។
- `src/pool.rs`៖ Pool ការភ្ជាប់ idle ដែលគ្រប់គ្រងតាម site និង total ការគ្រប់គ្រង និង reclaim hook។
- `src/h1.rs`៖ HTTP/1.1 ប៉ារ៉ាម៉ែត (message) scanning, header parsing, chunked decoding និង request encoding។
- `src/hpack.rs`៖ RFC 7541 static table, standard Huffman encode/decode និង 4 KB dynamic table។
- `src/h2.rs`៖ RFC 9113 frame encode/decode, bidirectional flow control, stream state machine និង connection ចំណុចចូល។
- `src/error.rs`៖ `ReqError` ដែល unified ទាំងអស់ dependency errors ត្រូវបាន transparent forward។
- `tests/client.rs`៖ HTTP/1.1, HTTP/2, ការបង្កើត file, redirect, JSON, middleware, client លើកម្រិត និង TLS end-to-end test case។
- `tests/h2.rs`៖ HPACK encode/decode, frame state machine, flow control, cancellation និង wakeup regression test case។
- `tests/miri_mem.rs`៖ Cancellation, partial packet retry, 100-stream cancellation, ការ reclaim ទៅសូន្យ និង audit ការភ្ជាប់ 1000 density។

## តេស្ត

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

ផ្នែក mock របស់ `tests/miri_mem.rs` ដំណើរការក្រោម Miri Tree Borrows និង strict provenance check ផ្នែក real loopback បង្កើត 1000 keep-alive ការភ្ជាប់លើ Linux និង macOS print `ktls_cnt`, `user_tls_size`, `rss_delta_kb` និង `kb_per_conn` ហើយ verify ចំនួន descriptor ត្រឡប់ទៅចំណុចដើម។ នៅពេល Linux enable `ktls` ហើយ kernel បាន load module `tls` រួច `ktls_cnt` គួរ 1000 `user_tls_size` គួរ 0 បើមិនមែន fallback ទៅ user-space TLS ការភ្ជាប់.foreach occupy ក្រោម 2 KB។
