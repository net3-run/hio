[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio ၏ thread-local HTTP client ဖြစ်သည်။

URL, connection pool, HTTP/1.1 messages, HTTP/2 multiplexing, HPACK, DNS, TLS နှင့် JSON ကို တစ်ပင်လမ်းမတစ်လမ်းတွင် စုစည်းထားသော်လည်း အပိုင်းအစတစ်ခုစီသည် ပြွေလွတ်ဖြစ်သည်: connection တစ်ခုချင်းစီသည် core တစ်ခုတည်းကို ပိုင်ဆိုင်ပြီး၊ state များကို `Rc`, `RefCell`, `Cell` ဖြင့် စီမံခန့်ခွဲသည်၊ hot path မှာ lock များနှင့် atomic operations မရှိပါ။

Layer အပေါ်တွင် သုံးသော client များကဲ့သို့ `get`, `post` နှင့် `.await` ကို ရေးနိုင်ပြီး၊ အောက်ယူနစ်မှာ single-core connection pool နှင့် multiplexed connections များကို အသုံးပြုလျက်ရှိသည်; middleware သည် Rust 2024 ၏ `AsyncFn` ဖြင့် compose လုပ်ပြီး၊ chain တစ်ခုလုံးကို compile-time တွင် monomorphize လုပ်ကာ `Box<dyn ...>` မဖြစ်စေပါ။

## အဓိဂုဏ်သတ္တိများ

- Single-core lock-free: connection pool, stream table, flow window များအားလုံးသည် thread ownership ဖြင့် model လုပ်ထားပြီး core များအကြား share မလုပ်ပါ။
- Connection reuse: HTTP/1.1 idle connection များကို site နှင့်အတူ recycle လုပ်ပြီး၊ `keep-alive` response များကို drain ပြီးနောက် pool သို့ အလိုအလျောက် ပြန်ပို့သည်; HTTP/2 connection များကို site နှင့်အတူ တည်တံ့အသုံးပြုပြီး reuse လုပ်သည်။
- Protocol auto-negotiation: TLS သည် `AlpnPolicy` ဖြင့် `h2` နှင့် `http/1.1` ကို supply လုပ်ပြီး၊ handshake ပြီးနောက် `alpn_protocol` ဖြင့် multiplexing သို့ message connection ကို ရွေးချယ်သည်; plaintext connection တွင် HTTP/2 prior knowledge ကို တိုက်ရိုက်သုံးနိုင်သည်။
- Zero-copy upload: `.body_file(file, offset, len)` သည် plaintext သို့မဟုတ် kernel-offloaded connections တွင် `send_file` ကို သုံးသည်; user-space TLS တွင် အလိုအလျောက် encrypted read/write သို့ ပြန်ကျသွားပြီး၊ record protection ကို အမြဲမဝင်ရောက်ပါ။
- Zero-copy receive: HTTP/2 ၏ `chunk_managed` သည် pooled frame chunks ကို တိုက်ရိုက် return လုပ်သည်; HTTP/1.1 သည် connection read window မှ ခွဲစိတ် copy ပြီး ချက်ချင်းပဲ window ကို ပြန်ပေးသည်။
- Monomorphized middleware: `AsyncFn`, `Next`, `pipe` နှင့် `Middleware` သည် zero-boxing pipeline ဖြစ်စေပြီး၊ retry, timeout နှင့် auth headers များအားလုံးကို compile-time တွင် inline လုပ်သည်။
- Strict message protection: `Content-Length` တုံ့ဆက်မှုများ၊ `Transfer-Encoding` နှင့် `Content-Length` တစ်ပြိုင်နက်ရှိနေမှု၊ obs-fold စသည့် request smuggling ဝန်ရဲများကို အားလုံး reject လုပ်သည်။
- Optional JSON: `json` feature ကို ဖွင့်ထားသည့်အခါ သာမက `sonic-rs` ကို introduce လုပ်ပြီး၊ default build တွင် JSON dependency မရှိပါ။

## မြန်မြန်သင်ခန်းစာ

ဥပမာသည် `examples/req_basic.rs` နှင့် ကိုက်ညီပြီး၊ deterministic mock backend ပေါ်တွင် keepalive server ကို စတင်ကာ retry middleware, auth header middleware, thread-local `get`/`post` နှင့် `into_buf` တို့ကို အစဉ်လိုက် ပြသသည်။

```rust
//! deterministic mock backend ပေါ်တွင် အလုပ်လုပ်သော HTTP/1.1 demo။
//!
//! စီမိုဂလာမ先在 process အတွင်း keepalive server ကို စတင်ပြီး၊ ပထမ response ကို truncation လုပ်ကာ retry middleware သည် အလုပ်ရရှိစေရန် ပြင်ဆင်ထားသည်၊
//! ထို့နောက် type-annotated client နှင့် thread-local convenience function များဖြင့် request များကို အသီးသီး ဖြစ်ပေါ်စေသည်။
//! တစ်လျှောက်တိုင်း real socket မထိသင့်သဖြင့်၊ platform မည်သည့်အခါမဆို မြန်မြန်အောင်မြင်စေနိုင်သည်။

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

/// demo server ၏ တစ်ကြိမ်တွင် ဖတ်ရှုနိုင်သော အများဆုံး byte ပမာဏ။
const READ_CHUNK: usize = 4096;

/// connection မှန်ကန်ပြီးနောက် server ၏ ပြန်အပ်သော response body။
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

    // ပထမ request သည် truncated response နှင့် တွေ့ရသည်၊ retry middleware သည် connection အသစ်ဖွင့်ပြီး အောင်မြင်သည်။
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

    // header middleware သည် သာမန် request တွင် field တစ်ခု ထည့်သွင်းသည်။
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // convenience path သည် thread-local default client ကို သုံးသည်။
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

    // middleware constructor သည် သာမန် value တစ်ခုသာဖြစ်ပြီး၊ row မှာ client မပိုင်ဘဲ header auxiliary value ကို ဖြစ်ပေါ်စေနိုင်ကြောင်း သက်သေပြသည်။
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf` သို့ ပိုမိုသော byte များကို ဆက်လက်ဖတ်ရှုပြီး၊ input ပြီးဆုံးလျှင် `false` ကို ပြန်အပ်သည်။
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

/// request header တစ်ခုကို ဖတ်ရှုပြီး ၎င်း၏ length ကို ပြန်အပ်သည်။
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

/// keepalive request များကို serve လုပ်သည်; ပထမ response ကို အဓိပ္ပာယ်ရှိစွာ truncation လုပ်ထားသည်။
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

## Feature Flags

optional dependency မည်သို့မျှ default တွင် ဖွင့်ထားမှုမရှိပါ။

- `json`: `sonic-rs` encoding/decoding ကို ဖွင့်ပြီး၊ `.json_body()`, `Response::json()` နှင့် `DefaultResponse::json()` တို့ ထပ်လောင်းထည့်သည်။
- `tls`: `hio_tls` နှင့် `rustls` ကို ဖွင့်ပြီး၊ HTTPS, ALPN negotiation နှင့် `ClientBuilder::with_tls_cfg` တို့ ထပ်လောင်းထည့်သည်။
- `ktls`: `tls` ပေါ်တွင် TLS record layer ကို Linux kernel သို့ အပ်နှံပြီး၊ handshake ပြီးနောက် connection သည် user-space TLS state ကို မတည်ရှိတော့ပါ; kernel တွင် `tls` module မ load ခဲ့လျှင် user-space သို့ အလိုအလျောက် ပြန်သွားသည်။

`Cargo.toml` ၏ dependency များတွင် လိုအပ်သည့်အတိုင်း ဖွင့်ပါ၊ ဥပမာ JSON နှင့် TLS ကို တစ်ပြိုင်နက်ဖွင့်ခြင်း: `features = ["json", "tls"]`။

## Client

`ClientBuilder::new(driver)` သည် driver တစ်ခုကို ဝင်ရိုးခံပြီး၊ build ပြီးနောက် cloneable `Client` ကို ရရှိသည်။ clone သည် reference count ကို တစ်ကြိမ်တည်း တိုးပြီး၊ handle အားလုံးသည် connection pool, parser နှင့် TLS configuration များကို share လုပ်သည်။

သုံးသော configuration များ:

- `with_timeout(Duration)`: request တစ်ခုလုံး၏ default timeout၊ `.timeout()` ကို request တစ်ခုချင်းစီအတွက် override လုပ်နိုင်သည်။
- `with_pool_cfg(PoolCfg)`: site တစ်ခုချင်းနှင့် global အတွက် idle connection အထက်တိုင်ပမာဏ, idle သက်တမ်း။
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` သို့မဟုတ် `H2PriorKnowledge`။
- `with_default_header(name, value)`: request တွင် field ထိုမျှမရှိလျှင် ထည့်သွင်းသည်။
- `with_max_redirect(u32)`: default သည် 5 ဖြစ်ပြီး; 0 အဖြစ် set လျှင် redirect မ follow လုပ်သည်။
- `with_resolver(Resolver)`: default DNS resolver ကို အစားထိုးသည်။
- `with_clock(Rc<dyn Clock>)`: idle timestamp သုံးသော clock ကို အစားထိုးသည်၊ deterministic test တွင် mock driver ကို pass လုပ်သည်။
- `with_tls_cfg(ClientConfig)`: caller ၏ rustls configuration ကို သုံးသည်; build မှာ `alpn_protocols` ကို override လုပ်ပြီး traffic key extraction ကို ဖွင့်သည်။
- `with_root_cert(der)`: default configuration တွင် DER trust anchor တစ်ခု ထပ်ထည့်သည်။

Default TLS configuration ၏ root certificate set သည် ဗလာဖြစ်ပြီး၊ HTTPS အတွက် trust anchor သို့မဟုတ် full configuration ကို တိုက်ရိုက် supply လုပ်ရမည်၊ မဟုတ်လျှင် handshake သည် server certificate ကို မစစ်ဆေးနိုင်သောကြောင့် မအောင်မြင်ပါ။

```rust
// system_root_li() သည် platform certificate store ကို ဖတ်ပြီး CertificateDer list ကို ပြန်အပ်သည်။
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) ကို တစ်ခုတည်း call လုပ်၍ trust anchor တစ်ခုတည်း ထပ်ထည့်နိုင်သည်။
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

`Client` သည် `get`, `post`, `put`, `delete`, `head` နှင့် `request(method, url)` တို့ကို supply လုပ်သည်။ `RequestBuilder` ၏ method များသည် chain ပုံစံဖြစ်သည်:

- `header(name, value)`: field ထပ်ထည့်သည်၊ name ကို lower-case သို့ ပြောင်းသည်။
- `body_buf(impl IoBuf)`: visible prefix ကို memory body အဖြစ် copy လုပ်သည်။
- `body_local(LocalBuf)`: memory body ကို တိုက်ရိုက် hand over လုပ်ပြီး၊ copy မလုပ်တော့ပါ။
- `body_file(file, offset, len)`: file range ကို request body အဖြစ် သုံးသည်။
- `timeout(Duration)`: request အသက်တမ်းကို override လုပ်သည်။
- `json_body(&T)`: JSON body အဖြစ် serialize လုပ်ပြီး content type ကို set လုပ်သည်။
- `send()`: default pipeline ဖြင့် ပြန်ပို့သည်။
- `send_with(mid)`: `Client::execute` အပြင် ထပ်တစ်လွှာ middleware ပြန်ထည့်သည်။
- `into_request()`: URL ကို သာမက parse လုပ်၍ `Request` ကို ပြန်အပ်သည်၊ custom service composition အတွက် လွယ်ကူစေသည်။

`Response` သည် မျက်နှာဖော်သည်:

- `status()`: `StatusCode`၊ `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` နှင့် `is_informational()` တို့ပါဝင်သည်။
- `header(name)`: name အရ field ပထမတစ်ခုကို ရှာဖွေသည်၊ case-insensitive ဖြစ်သည်။
- `header_li()`: line order အရ field အားလုံး၏ view ကို ပြန်အပ်သည်။
- `chunk_managed()`: `LocalBuf` chunk နောက်တစ်ခုကို ပြန်အပ်သည်၊ ပြီးဆုံးလျှင် `None` ပြန်အပ်သည်။
- `into_buf()`: ကျန်ရစ်သော response body ကို `LocalBuf` တစ်ခုထဲ စုဆောင်းသည်။
- `json::<T>()`: ကျန်ရစ်သော response body ကို JSON အဖြစ် decode လုပ်သည်။

Request body နှင့် status code type များတွင် `Body`, `Method`, `StatusCode` နှင့် `HeaderPair` တို့ရှိပြီး; `Method::custom` သည် RFC 9110 ၏ token syntax ဖြင့် custom method များကို verify လုပ်သည်။

## Middleware

Middleware သည် `AsyncFn` ပေါ်တွင် အခြေခံသည်: service သည် `AsyncFn(Request) -> Result<Response>` မည်သည့်အရာမဆို ဖြစ်ပြီး၊ middleware သည် `AsyncFn(Request, Next<&S>) -> Result<Response>` ဖြစ်သည်။ `pipe` သည် နှစ်ခုကို compose လုပ်ပြီး၊ `Middleware` သည် compose ဖြစ်ခြင်းကို ထပ်လောင်း wrap လုပ်သည်၊ chain အတွင်း dynamic dispatch မရှိပါ။

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

Configuration သိမ်းစောင့်ရမည့် middleware များသည် `Mid` ဖြင့် implement လုပ်သည်: ၎င်း၏ `run` method သည် internal service ကို generic parameter အဖြစ် ထည့်သွင်းသဖြင့်၊ auxiliary function များသည် concrete service type ကို naming မလိုတော့ဘဲ၊ တစ်လျှောက် monomorphized ဖြစ်နေသည်။

- `retry_mid(RetryCfg)`: idempotent method များကို သာမက retry လုပ်ပြီး; default တွင် နှစ်ကြိမ် retry လုပ်သည်။ `RetryCfg` သည် `with_max_retry`, `with_delay`, `with_backoff` နှင့် `with_retry_if` တို့ကို support လုပ်ပြီး၊ built-in detection သည် `UnexpectedEof`, connection reset, broken pipe နှင့် timeout ကို ကာမိသည်။ Response body ကို replay မလုပ်နိုင်သော request များ (ဥပမာ open file) ကို retry မလုပ်ပါ။
- `timeout_mid(Duration)`: attempt တစ်ကြိမ်၏ timeout၊ timeout ဖြစ်လျှင် `ReqError::Timeout` ကို ပြန်အပ်သည်။
- `header_mid(name, value)`: field ထိုမျှမရှိလျှင် ထည့်သွင်းသည်။
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ကို ထည့်သွင်းသည်။

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` သည် raw `AsyncFn` middleware ကို ချိတ်ဆက်ပြီး၊ `Middleware::with_mid` သည် `Mid` constructor ကို ချိတ်ဆက်သည်၊ နှစ်ခုလုံးကို chain ပုံစံဖြင့် compose လုပ်နိုင်သည်။

## Thread-Local Default Client

`install_default_client(client)` သည် concrete client တစ်ခုကို current thread တွင် install လုပ်ပြီး၊ `clear_default_client()` ဖြင့် clear လုပ်သည်။ ထို့နောက် free function များကို တိုက်ရိုက် call လုပ်နိုင်ပြီး၊ client ကို explicitly မပိုင်ဆိုင်စရာမလိုပါ:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

Free function များတွင် `get`, `post`, `put`, `delete`, `head` နှင့် `request(method, url)` ပါဝင်ပြီး၊ `DefaultRequestBuilder` ကို ပြန်အပ်ကာ၊ send ပြီးနောက် `DefaultResponse` ကို ရရှိသည်။ Default slot သည် `thread_local! { LazyCell<RefCell<Option<...>>> }` ဖြင့် store လုပ်ထားပြီး၊ မသုံးသည့်အခါ memory မဝေစပ်ပါ။

Convenience path ဤသည် concrete driver type ကို erase လုပ်ရသဖြင့်၊ call တစ်ကြိမ်တိုင်း local future တစ်ခုကို box လုပ်သည်; type-annotated `Client` နှင့် middleware pipeline တစ်ခုလုံးသည် zero-boxing ဖြစ်နေသည်။ Client မ install ခဲ့လျှင် send သည် `ReqError::NoDefaultClient` ကို ပြန်အပ်သည်။

## Connection Reuse and Protocol Negotiation

HTTP/1.1 connection များကို site အလိုက် `ConnPool` သို့ ထည့်သွင်းသည်။ Response body ကို လုံးဝ drain ပြီးပြီး `keep-alive` မှန်ကန်သည့်အခါ၊ lease သည် `mark_reusable` ဖြင့် pool သို့ ပြန်သွားသည်; အစောက ကျွန်ကျလျက်၊ protocol error သို့မဟုတ် timeout ဖြစ်သော connection များကို တိုက်ရိုက် close လုပ်သည်။ Executor ပေါ်တွင် 1 Hz recycle hook သည် expired idle connection များကို clean လုပ်ပြီး၊ `Client::idle_conn_cnt()`, `idle_site_cnt()` တို့ဖြင့် pool state ကို ကြည့်ရှုနိုင်သည်။

HTTP/2 connection များကို site အလိုက် single-core mapping တွင် သိမ်းဆည်းထားပြီး၊ connection တစ်ခုတည်းပေါ်တွင် request အသီးသီးသည် `H2Stream` သီးခြားစီကို ပိုင်ဆိုင်သည်။ Connection တွင် `GOAWAY` ရရှိသည်၊ transmission မအောင်မြင်သည် သို့မဟုတ် close ဖြစ်ပြီးနောက်၊ lookup နောက်တစ်ကြိမ်တွင် ၎င်းကို ဖယ်ရှားပြီး လိုအပ်လျှင် အသစ်ဖွင့်သည်; mapping တွင် site limit သတ်မှတ်ထားပြီး၊ ကျော်လွန်လျှင် အသုံးမပြုနိုင်သော connection များကို အစစ စီဖယ်ရှားသည်။

Protocol ရွေးချယ်သည့်အခါ:

- Plaintext နှင့် `H2PriorKnowledge`: `TcpStream` ကို တိုက်ရိုက် split လုပ်ပြီး HTTP/2 prior knowledge ကို ပြန်ပို့သည်။
- Plaintext နှင့် policy အခြားများ: HTTP/1.1 ကို သုံးသည်။
- TLS: Handshake ပြီးနောက် ALPN ကို ဖတ်ရှုသည်; `h2` negotiate ခဲ့လျှင် TLS stream ကို split လုပ်၍ HTTP/2 သို့ ဝင်ရောက်သည်၊ အခြား HTTP/1.1 ကို သုံးသည်။

URL ၏ host သည် IPv4 သို့မဟုတ် IPv6 literal ဖြစ်လျှင် တိုက်ရိုက် connect လုပ်ပြီး DNS query မလုပ်ပါ; အခြား host များကို RFC 8305 ၏ Happy Eyeballs v2 အရ process လုပ်သည်: AAAA နှင့် A ကို parallel ဖြင့် query လုပ်ပြီး၊ family အလိုက် interleave sort လုပ်ကာ၊ 250 ms တိုင်း connection နောက်တစ်ခုကို စတင်သည်၊ ပထမအောင်မြင်သူ အနိုင်ရပြီး ကျန်လုပ်ဆောင်မှုများကို cancel လုပ်သည်။ Family တစ်ခု၏ query မအောင်မြင်သို့မဟုတ် လွတ်လပ်လျှင် family အခြားကို မဆက်ဆွဲပါ။

Redirect default တွင် အများဆုံး 5 hops၊ 301, 302, 303, 307, 308 ကို support လုပ်သည်။ 303 နှင့် 301/302 ၏ non-idempotent request များကို `GET` သို့ ပြောင်းပြီး request body ကို ဖယ်ရှားသည်၊ ထို request body ကို ဖော်ပြသော field များကိုလည်း ဖျက်သည်; 307/308 သည် method နှင့် replayable request body ကို ထိန်းသိမ်းပြီး၊ replay မလုပ်နိုင်သည့်အခါ response ကို မပြောင်းလဲဘဲ ပြန်အပ်သည်။ Relative `Location` ကို RFC 3986 အရ merge လုပ်ပြီး၊ `#fragment` အသုံးအနှာပြင်သော fragment-only reference သည် current path နှင့် query string ကို ထိန်းသိမ်းသည်၊ cross-origin redirect တွင် `authorization`, `cookie`, `proxy-authorization` နှင့် ရှေး `host` field များကို ဖျက်သည်။ Hops ကုန်သွားလျှင် `ReqError::TooManyRedirect` ကို ပြန်အပ်သည်; `with_max_redirect` ကို 0 အဖြစ် set လျှင် follow မလုပ်ဘဲ `3xx` response ကို တိုက်ရိုက် ပြန်အပ်သည်။

## Module Structure

- `src/client.rs`: Client, builder, request နှင့် response, default client နှင့် protocol dispatch။
- `src/mid.rs`: `AsyncFn` middleware, `Next`, `pipe`, `Middleware` နှင့် retry, timeout, header injection။
- `src/auth.rs`: URL parsing နှင့် 24-byte inline authority။
- `src/pool.rs`: Site နှင့် total အလိုက် control လုပ်သော idle connection pool နှင့် recycle hook။
- `src/h1.rs`: HTTP/1.1 message scanning, header parsing, chunked decoding နှင့် request encoding။
- `src/hpack.rs`: RFC 7541 static table, canonical Huffman encoding/decoding နှင့် 4 KB dynamic table။
- `src/h2.rs`: RFC 9113 frame encoding/decoding, bidirectional flow control, stream state machine နှင့် connection entry။
- `src/error.rs`: Unified `ReqError`၊ dependency error များကို transparent forwarding လုပ်သည်။
- `tests/client.rs`: HTTP/1.1, HTTP/2, file upload, redirect, JSON, middleware, default client နှင့် TLS end-to-end test cases။
- `tests/h2.rs`: HPACK encoding/decoding, frame state machine, flow control, cancellation နှင့် wakeup regression cases။
- `tests/miri_mem.rs`: Cancellation, half-packet retry, 100-stream cancellation, recycle-to-zero နှင့် 1000-connection density audit။

## Tests

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` ၏ simulation portion သည် Miri ၏ Tree Borrows နှင့် strict provenance check အောက်တွင် run လုပ်သည်; real loopback portion သည် Linux နှင့် macOS ပေါ်တွင် keepalive connection 1000 ခုကို build လုပ်ပြီး `ktls_cnt`, `user_tls_size`, `rss_delta_kb` နှင့် `kb_per_conn` တို့ကို print လုပ်ကာ，descriptor ပမာဏ မူလသို့ ပြန်သွားကြောင်း verify လုပ်သည်။ Linux တွင် `ktls` ကို ဖွင့်ထားပြီး kernel တွင် `tls` module ကို load ခဲ့လျှင် `ktls_cnt` သည် 1000 ဖြစ်သင့်ပြီး `user_tls_size` သည် 0 ဖြစ်သင့်သည်; အခြား user-space TLS သို့ ပြန်သွားပြီး connection တစ်ခုအတွက် 2 KB ထက် နည်းသင့်သည်။
