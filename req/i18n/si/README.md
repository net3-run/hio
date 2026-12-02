[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio හි thread-local HTTP ක්ලයන්ටය.

එය URL සහ සම්බන්ධතා පූල්, HTTP/1.1 වාර්තා, HTTP/2 බහු-පරිහරණය, HPACK, DNS, TLS සහ JSON එකම ස්ථරයේ තබයි, නමුත් එකක් එකක් එකිනෙකින් ස්වායත්තයි: සෑම සම්බන්ධතාවක්ම එකම core එකකට ආදායික, state `Rc`, `RefCell`, `Cell` මගින් පරිපාලනය වෙනවා, hot path වල lock හෝ atomic ආයතන් නෑ.

ඉහළ ස්ථරය පොදු client එකක් වගේ `get`, `post` සහ `.await` ලියන්න පුළුවන්, පහළ ස්ථරය තවම single-core සම්බන්ධතා පූල් සහ multiplexed සම්බන්ධතා ප්‍රයෝජනට ගනවා; middleware Rust 2024 හි `AsyncFn` ඓක්‍යයෙන් භාවිතා කරනවා, සම්පූර්ණ දාමය compile-time වල monomorphized, `Box<dyn ...>` නොපානවා.

## මූලික ලක්ෂණ

- Single-core, lock-free: සම්බන්ධතා පූල්, stream table, flow window වැනි ඒවා thread ownership අනුව මාද්‍රිකය, core අතර share වෙන නෑ.
- සම්බන්ධතා නැවත භාවිතය: HTTP/1.1 idle සම්බන්ධතා site අනුව ප්‍රතිමානය, `keep-alive` response drain වූ පසු ස්වයංක්‍රීයව පූලයට ආපසු; HTTP/2 සම්බන්ධතා site අනුව දිගටම පවතිනවා සහ නැවත භාවිතා කරනවා.
- protocol ස්වයංක්‍රීය සාම්ප්‍රාප්‍රාප්‍යය: TLS `AlpnPolicy` අනුව `h2` සහ `http/1.1` ලබා දෙනවා, handshake පසු `alpn_protocol` අනුව multiplexed හෝ message-based සම්බන්ධතාව තෝරනවා; plaintext විට HTTP/2 prior knowledge සෘජුව භාවිතා කරන්න පුළුවන්.
- zero-copy upload: `.body_file(file, offset, len)` plaintext හෝ kernel offload සම්බන්ධතාවල `send_file` වෙත යනවා; user-space TLS වල ස්වයංක්‍රීයව encrypted read/write වෙත ආපසු, record protection ඉවත් කරන්න හිටිය නෑ.
- zero-copy receive: HTTP/2 හි `chunk_managed` pooled frame chunk සෘජුව ආපසු; HTTP/1.1 සම්බන්ධතාවෙන් read window එකෙන් copy එකක් කර සැණසුමෙන්ම window ආපසු.
- monomorphized middleware: `AsyncFn`, `Next`, `pipe` සහ `Middleware` zero-boxing pipeline එකක් සාදනවා, retry, timeout සහ auth header සියල්ල compile-time inline.
- දැඩි message ආරක්ෂණය: conflicting `Content-Length`, `Transfer-Encoding` සහ `Content-Length` එකවර පවතින විට, obs-fold වැනි request smuggling අවදානම් සියල්ල ප්‍රතික්ෂේප වෙනවා.
- විකල්ප JSON: `json` feature enable වුණු විට පමණක් `sonic-rs` එකතු වෙනවා, default build වල JSON dependency නෑ.

## ඉක්මන් ආරම්භය

පහත උදාහරණය `examples/req_basic.rs` අනුවයි, deterministic simulation backend එකක keepalive server ආරම්භ කර, retry middleware, auth header middleware, thread-local `get`/`post` සහ `into_buf` අනුපිළිවෙලෙන් ප්‍රදර්ශනය කරනවා.

```rust
//! deterministic simulation backend එකක run වෙන HTTP/1.1 demo එකක්.
//!
//! වැඩසිසිම පළමුව in-process keepalive server ආරම්භ කර, පළමු response එක අරමුණුවෙන් truncate කර retry middleware එකට වැඩ තබා දෙයි,
//! ඉන්පසු typed client සහ thread-local convenience functions වලින් වෙන වෙනම request යවයි.
//! සම්පූර්ණ කාලයේම real socket වලට හිටා නෑ, එබැවින් ඕනෑම platform එකක දුන්නකින්ම run වෙනවා.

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

/// demo server එකේ single read එකේ max byte සංඛ්‍යාව.
const READ_CHUNK: usize = 4096;

/// සම්බන්ධතාව normal වුණු පසු server එකෙන් ලැබෙන response body.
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

    // පළමු request truncated response එකකට හමු වෙනවා, retry middleware නව සම්බන්ධතාවක් විවෘත කර ඉමටිකම් කරනවා.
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

    // header middleware සාමාන්‍ය request එකකට field එකක් inject කරනවා.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // convenience path thread-local default client භාවිතා කරනවා.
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

    // middleware constructor සාමාන්‍ය value එකක්; මෙම line client එකක් hold කරන නොම header auxiliary value එකක් construct කරන්න පුළුවන් බව ප්‍රදර්ශනය කරනවා.
    let _mid = header_mid("x-example", "value");
  });
}

/// extra byte වැඩිපුර read කර `buf` වලට ලියයි, input ඉවර වූ විට `false` ආපසු.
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

/// request header එකක් read කර එයේ දිග ආපසු.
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

/// keepalive request handle කරනවා; පළමු response අරමුණුවෙන් truncate වෙනවා.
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

default විට optional dependency කිසිවක් enable වුණේ නෑ.

- `json`: `sonic-rs` encode/decode enable කරනවා, `.json_body()`, `Response::json()` සහ `DefaultResponse::json()` එකතු වෙනවා.
- `tls`: `hio_tls` සහ `rustls` enable කරනවා, HTTPS, ALPN negotiation සහ `ClientBuilder::with_tls_cfg` එකතු වෙනවා.
- `ktls`: `tls` ඉහළින් TLS record layer Linux kernel එකට ඉවර කරනවා, handshake පසු සම්බන්ධතාව user-space TLS state hold කරන්න නෑ; kernel එක `tls` module load වුණේ නෑ නම් ස්වයංක්‍රීයව user-space වෙත ආපසු.

`Cargo.toml` වල dependencies වල ප්‍රමාණය අනුව open කරන්න, උදා. JSON සහ TLS එකවර enable කරන්න: `features = ["json", "tls"]`.

## client

`ClientBuilder::new(driver)` driver එකක් ලබා ගනී, build වූ පසු clone-able `Client` ලැබෙනවා. clone එක reference count එකක් වැඩි කරනවා, සියලු handles සම්බන්ධතා පූල්, resolver සහ TLS config share කරනවා.

බහුලව භාවිතා වෙන config:

- `with_timeout(Duration)`: සම්පූර්ණ request එකකට default deadline, `.timeout()` request එකක් අනුව override කරන්න පුළුවන්.
- `with_pool_cfg(PoolCfg)`: site එකක සහ global idle connection ceiling, idle TTL.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` හෝ `H2PriorKnowledge`.
- `with_default_header(name, value)`: request එකේ field එකක් නෑ නම් inject කරනවා.
- `with_max_redirect(u32)`: default 5; 0 ලෙස set කළ විට redirect follow කරන්න නෑ.
- `with_resolver(Resolver)`: default DNS resolver මාරුවෙවයි.
- `with_clock(Rc<dyn Clock>)`: idle timestamp භාවිතා කරන clock මාරුවෙවයි, deterministic test වල simulation driver එකක් ගෙන එයි.
- `with_tls_cfg(ClientConfig)`: caller build කළ rustls config භාවිතා කරනවා; build විට තවමත් `alpn_protocols` override කර traffic key extraction enable කරනවා.
- `with_root_cert(der)`: default config වල DER trust anchor එකක් එකතු කරනවා.

default TLS config වල root cert set එක හිස්, HTTPS explicit trust anchor හෝ full config දෙන්න අවශ්‍යයි, නැත්නම් server cert verify කරන්න බැරි නිසා handshake fail වෙනවා.

```rust
// `system_root_li()` platform cert store එකෙන් read කර CertificateDer list එකක් ආපසු.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// හෝ `.with_root_cert(der)` පමණක් call කර single trust anchor එකක් එකතු කරන්න පුළුවන්.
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

`Client` `get`, `post`, `put`, `delete`, `head` සහ `request(method, url)` ලබා දෙනවා. `RequestBuilder` method සියල්ල chain-able:

- `header(name, value)`: field එකක් append කරයි, name lower-case වලට normalize.
- `body_buf(impl IoBuf)`: visible prefix එක memory body ලෙස copy කරනවා.
- `body_local(LocalBuf)`: memory body සෘජුව handoff කරයි, නැවත copy කරන්න නෑ.
- `body_file(file, offset, len)`: file range එක request body ලෙස.
- `timeout(Duration)`: මෙම request deadline override කරනවා.
- `json_body(&T)`: JSON body ලෙස serialize කර content type set කරනවා.
- `send()`: default pipeline වෙත send කරනවා.
- `send_with(mid)`: `Client::execute` ඉරිතුවට middleware layer එකක් වැඩි කරනවා.
- `into_request()`: URL parse කර `Request` ආපසු, custom service composition සඳහා පහසුවක්.

`Response` expose කරනවා:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` සහ `is_informational()` සමඟ.
- `header(name)`: name අනුව පළමු field එක සොයායි, case-insensitive.
- `header_li()`: wire order අනුව සියලු field view ආපසු.
- `chunk_managed()`: ඊළඟ `LocalBuf` chunk ආපසු, ඉවර වූ විට `None`.
- `into_buf()`: ඉතිරි response body එක `LocalBuf` එකකට aggregate කරනවා.
- `json::<T>()`: ඉතිරි response body decode කර JSON වලට.

request body සහ status code type වරිහා `Body`, `Method`, `StatusCode` සහ `HeaderPair`; `Method::custom` RFC 9110 token syntax අනුව custom method validate කරනවා.

## middleware

middleware `AsyncFn` මත: service එක ඕනෑම `AsyncFn(Request) -> Result<Response>` එකක්, middleware එක `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` ඉන් දෙක සංයෝජනය කරනවා, `Middleware` එකතු වූ ප්‍රතිඵලය වැඩිදුර wrap කරනවා, සම්පූර්ණ දාම dynamic dispatch නෑ.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

config store කරන්න අවශ්‍ය middleware `Mid` වලින්: එයේ `run` method internal service එක generic parameter ලෙස ගනී, එබැවින් auxiliary function specific service type නම් කරන්න අවශ්‍ය නෑ, තවමත් සම්පූර්ණ monomorphized.

- `retry_mid(RetryCfg)`: idempotent method පමණක් retry කරයි; default වාර 2. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` සහ `with_retry_if` support කරනවා, built-in check `UnexpectedEof`, connection reset, broken pipe සහ timeout ආවරණයයි. response body replay කරන්න බැරි request (උදා. විවෘත file එකක්) retry වෙන්න නෑ.
- `timeout_mid(Duration)`: single attempt deadline, timeout වූ විට `ReqError::Timeout` ආපසු.
- `header_mid(name, value)`: field එක නෑ නම් inject කරනවා.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` inject කරනවා.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` raw `AsyncFn` middleware connect කරනවා, `Middleware::with_mid` `Mid` constructor connect කරනවා, දෙකම chain විදිහට alternate combine කරන්න පුළුවන්.

## thread-local default client

`install_default_client(client)` specific client එකක් current thread එකට install කරනවා, `clear_default_client()` clear කරනවා. ඉන්පසු free function සෘජුව call කරන්න පුළුවන්, client එකක් explicit hold කරන්න අවශ්‍ය නෑ:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

free function වලට `get`, `post`, `put`, `delete`, `head` සහ `request(method, url)` ඇතුළත්, `DefaultRequestBuilder` ආපසු, send වූ පසු `DefaultResponse` ලැබෙනවා. default slot `thread_local! { LazyCell<RefCell<Option<...>>> }` වලින් store වෙනවා, භාවිතා නොවන විට allocate වෙන්න නෑ.

මෙම convenience path specific driver type erase කරන්න අවශ්‍ය, එබැවින් call එකට local future එකක් box වෙනවා; typed `Client` සහ සම්පූර්ණ middleware pipeline zero-boxing තබා ගනී. client install වුණේ නෑ නම් send `ReqError::NoDefaultClient` ආපසු.

## සම්බන්ධතා නැවත භාවිතය සහ protocol negotiation

HTTP/1.1 සම්බන්ධතා site අනුව `ConnPool` වලට තබයි. response body සම්පූර්ණයෙන් drain කර `keep-alive` valid නම්, lease `mark_reusable` මගින් pool වෙත ආපසු; early discard, protocol error හෝ timeout සම්බන්ධතා සෘජුවම close. executor වල 1 Hz recycle hook expired idle සම්බන්ධතා clean කරනවා, `Client::idle_conn_cnt()`, `idle_site_cnt()` pool state නරඹන්න පුළුවන්.

HTTP/2 සම්බන්ධතා site අනුව single-core mapping වලට store වෙනවා, එකම සම්බන්ධතාවක request කිහිපක්ම වෙන වෙනම `H2Stream` hold කරනවා. සම්බන්ධතාව `GOAWAY` ලැබුණා, transfer fail වුණා හෝ close වුණා නම්, ඊළඟ lookup එක එය remove කර අවශ්‍ය විට නව එකක් සාදයි; mapping වල site limit එකක් තියෙනවා, ඊට වැඩි වූ විට නො-usable සම්බන්ධතා ප්‍රමුඛව eliminate කරනවා.

protocol තෝරන විට:

- plaintext + `H2PriorKnowledge`: `TcpStream` සෘජුව split කර HTTP/2 prior knowledge යවයි.
- plaintext + අනෙක් policy: HTTP/1.1 භාවිතා කරනවා.
- TLS: handshake පසු ALPN read කරයි; `h2` negotiate වුණා නම් TLS stream split කර HTTP/2 වෙත යනවා, නැත්නම් HTTP/1.1 භාවිතා කරනවා.

URL host IPv4 හෝ IPv6 literal නම් සෘජුව connect කරයි, DNS query නොලැබෙනවා; අනෙක් host RFC 8305 Happy Eyeballs v2 අනුව process කරනවා: AAAA සහ A parallel query, family අනුව interleave, 250ms අතරින් ඊළඟ connect, පළමු successful එක win කර අනෙක් attempts cancel කරයි. family එකක් query fail හෝ empty වුණා නොත් අනෙක් family එක block වෙන්න නෑ.

redirect default වාර 5 පමණ, 301, 302, 303, 307, 308 support කරනවා. 303 සහ 301/302 non-idempotent request `GET` වෙත convert කර request body drop කරනවා, එම request body විස්තර කරන field ඉවත් කරනවා; 307/308 method සහ replay-able request body රඳවා ගනී, replay කරන්න බැරි නම් response original ලෙස ආපසු. relative `Location` RFC 3986 අනුව resolve කරයි, `#fragment` වැනි fragment-only reference current path සහ query string රඳවා ගනී, cross-origin hop වල `authorization`, `cookie`, `proxy-authorization` සහ old `host` field ඉවත් කරනවා. hops ගෙවුණු විට `ReqError::TooManyRedirect` ආපසු; `with_max_redirect` 0 ලෙස set කළ විට follow කරන්න නෑ, සෘජුවම `3xx` response ආපසු.

## module structure

- `src/client.rs`: client, builder, request සහ response, default client සහ protocol dispatch.
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` සහ retry, timeout, header injection.
- `src/auth.rs`: URL parse සහ 24-byte inline authority.
- `src/pool.rs`: site සහ total control idle connection pool සහ recycle hook.
- `src/h1.rs`: HTTP/1.1 message scan, header parse, chunked decode සහ request encode.
- `src/hpack.rs`: RFC 7541 static table, standard Huffman encode/decode සහ 4 KB dynamic table.
- `src/h2.rs`: RFC 9113 frame encode/decode, bidirectional flow control, stream state machine සහ connection entry.
- `src/error.rs`: unified `ReqError`, dependency error transparently forward.
- `tests/client.rs`: HTTP/1.1, HTTP/2, file upload, redirect, JSON, middleware, default client සහ TLS end-to-end use cases.
- `tests/h2.rs`: HPACK encode/decode, frame state machine, flow control, cancel සහ wake regression use cases.
- `tests/miri_mem.rs`: cancel, half-packet retry, 100-stream cancel, recycle-to-zero සහ 1000-connection density audit.

## tests

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` simulation portion Miri Tree Borrows සහ strict provenance check සමඟ run වෙනවා; real loopback portion Linux සහ macOS වල 1000 keepalive සම්බන්ධතා සාදයි, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` සහ `kb_per_conn` print කරයි, descriptor count initial value වෙත ආපසු verify කරනවා. Linux වල `ktls` enable කර kernel එක `tls` module load කර ඇත්නම්, `ktls_cnt` 1000 විය යුතුයි, `user_tls_size` 0 විය යුතුයි; නැත්නම් user-space TLS වෙත ආපසු, සෑම සම්බන්ධතාවකටම 2 KB ට අඩු memory.
