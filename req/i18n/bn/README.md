[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio-এর থ্রেড-লোকাল HTTP ক্লায়েন্ট।

এটি URL ও কানেকশন পুল, HTTP/1.1 মেসেজ, HTTP/2 মাল্টিপ্লেক্সিং, HPACK, DNS, TLS ও JSON একই স্তরে রাখে, কিন্তু প্রতিটি অংশ পরস্পর থেকে স্বাধীন: প্রতিটি কানেকশন কেবল একটি কোরের অধীন, স্টেট `Rc`, `RefCell`, `Cell` দিয়ে পরিচালিত, হট প্যাথে কোনো লক বা অ্যাটমিক অপারেশন নেই।

উপরের স্তরে সাধারণ ক্লায়েন্টের মতো `get`, `post` ও `.await` লেখা যায়, নিচের স্তরে সিংল-কোর কানেকশন পুল ও মাল্টিপ্লেক্সড কানেকশন পুনরায় ব্যবহার হয়; মিডলওয়্যার Rust 2024-এর `AsyncFn` দিয়ে কম্পোজ করা, পুরো চেইন কম্পাইল-টাইমে মনোমোর্ফাইজড, `Box<dyn ...>` তৈরি হয় না।

## মূল বৈশিষ্ট্য

- সিংল-কোর লকফ্রি: কানেকশন পুল, স্ট্রিম টেবিল, ফ্লো উইন্ডো — সবই থ্রেড-অ্যাওয়ারেনেস মডেলিং, কোর-ক্রস শেয়ারিং নেই।
- কানেকশন পুনঃব্যবহার: HTTP/1.1 আইডল কানেকশন সাইটভিত্তিক রিক্লাইমড, `keep-alive` রেসপন্স খালি হয়ে গেলে স্বয়ংক্রিয়ভাবে পুলে ফেরত যায়; HTTP/2 কানেকশন সাইটভিত্তিক স্থায়ী ও পুনঃব্যবহারযোগ্য।
- স্বয়ংক্রিয় প্রোটোকল ন্যাগোশিয়েশন: TLS `AlpnPolicy` অনুযায়ী `h2` ও `http/1.1` প্রদান করে, হ্যান্ডশকের পর `alpn_protocol` অনুযায়ী মাল্টিপ্লেক্সড বা মেসেজ কানেকশন নির্বাচিত হয়; প্লেনটেক্সটে HTTP/2 প্রায়র নলেজ সরাসরি ব্যবহার করা যায়।
- জিরো-কপি আপলোড: `.body_file(file, offset, len)` প্লেনটেক্সট বা কার্নেল-আনলোডেড কানেকশনে `send_file` চলে; ইউজার-স্পেস TLS-এ স্বয়ংক্রিয়ভাবে এনক্রিপ্টেড রিড-রাইটে ফেরত যায়, রেকর্ড প্রোটেকশন কখনো বাইপাস হয় না।
- জিরো-কপি রিসিভ: HTTP/2-এর `chunk_managed` সরাসরি পুলড ফ্রেম ব্লক রিটার্ন করে; HTTP/1.1 কানেকশন রিড উইন্ডো থেকে একটি কপি নিয়ে তাৎক্ষণিকভাবে উইন্ডো রিটার্ন করে।
- মনোমোর্ফাইজড মিডলওয়্যার: `AsyncFn`, `Next`, `pipe` ও `Middleware` মিলিয়ে জিরো-বক্সিং পাইপলাইন, রিট্রাই, টাইমআউট ও অথেনটিকেশন হেড — সব কম্পাইল-টাইমে ইনলাইন।
- কঠোর মেসেজ প্রোটেকশন: সংঘর্ষের `Content-Length`, `Transfer-Encoding` ও `Content-Length` সহাবস্থান, obs-fold — এইসব রিকোয়েস্ট স্মাগলিং ঝুঁকি বাতিল করা হয়।
- অপশনাল JSON: শুধু `json` ফিচার চালু থাকলে `sonic-rs` অন্তর্ভুক্ত করা হয়, ডিফল্ট বিল্ডে কোনো JSON ডিপেন্ডেন্সি নেই।

## দ্রুত শুরু

নিচের উদাহরণ `examples/req_basic.rs`-এর সাথে মিলে, ডিটারমিনিস্টিক সিমুলেটেড ব্যাকএন্ডে কিপ-অ্যালাইভ সার্ভার চালু করে ক্রমানুসারে রিট্রাই মিডলওয়্যার, অথেনটিকেশন হেড মিডলওয়্যার, থ্রেড-লোকাল `get`/`post` ও `into_buf` দেখায়।

```rust
//! ডিটারমিনিস্টিক সিমুলেটেড ব্যাকএন্ডে চালিত HTTP/1.1 ডেমো।
//!
//! প্রোগ্রাম প্রথমে ইন-প্রসেস কিপ-অ্যালাইভ সার্ভার চালু করে, প্রথম রেসপন্স ইচ্ছাকৃতভাবে কাটি দিয়ে রিট্রাই মিডলওয়্যারকে কাজ দিতে দেয়,
//! তারপর টাইপেড ক্লায়েন্ট ও থ্রেড-লোকাল কনভেনিয়েন্স ফাংশন দিয়ে নিব্বিভাবে রিকোয়েস্ট পাঠায়।
//! পুরো প্রক্রিয়ায় আসল সকেট ছোঁওয়া হয় না, তাই যেকোনো প্ল্যাটফর্মে সাথে সাথেই শেষ হয়ে যায়।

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

/// ডেমো সার্ভার একবারে সর্বোচ্চ কত বাইট পড়তে পারে।
const READ_CHUNK: usize = 4096;

/// কানেকশন ঠিকঠাক থাকলে সার্ভার যে রেসপন্স বডি রিটার্ন করে।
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

    // প্রথম রিকোয়েস্ট কাটা রেসপন্সের মুখোমুখি হয়, রিট্রাই মিডলওয়্যার নতুন কানেকশন খুলে সফল হয়।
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

    // হেড মিডলওয়্যার সাধারণ রিকোয়েসটে একটি ফিল্ড ইনজেক্ট করে।
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // কনভেনিয়েন্স প্যাথ থ্রেড-লোকাল ডিফল্ট ক্লায়েন্ট ব্যবহার করে।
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

    // মিডলওয়্যার কনস্ট্রাক্টর কেবল একটি সাধারণ ভ্যালু; এই লাইন দেখায় ক্লায়েন্ট ছাড়াও হেড সহায়ক ভ্যালু তৈরি করা যায়।
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf`-এ আরও বাইট পড়তে থাকে, ইনপুট শেষে `false` রিটার্ন করে।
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

/// একটি রিকোয়েস্ট হেড পড়ে তার লেংথ রিটার্ন করে।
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

/// কিপ-অ্যালাইভ রিকোয়েস্ট সার্ভ করে; প্রথম রেসপন্স ইচ্ছাকৃতভাবে কাটা।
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

## ফিচার সুইচ

ডিফল্টে কোনো অপশনাল ডিপেন্ডেন্সি চালু নেই।

- `json`: `sonic-rs` কোডেক চালু করে, `.json_body()`, `Response::json()` ও `DefaultResponse::json()` যোগ হয়।
- `tls`: `hio_tls` ও `rustls` চালু করে, HTTPS, ALPN ন্যাগোশিয়েশন ও `ClientBuilder::with_tls_cfg` যোগ হয়।
- `ktls`: `tls`-এর ওপর TLS রেকর্ড লেয়ার লিনাক্স কার্নেলকে তুলে দেয়, হ্যান্ডশেকের পর কানেকশন আর ইউজার-স্পেস TLS স্টেট দখল করে না; কার্নেল `tls` মডিউল লোড না করলে স্বয়ংক্রিয়ভাবে ইউজার-স্পেসে ফেরত যায়।

`Cargo.toml`-এর ডিপেন্ডেন্সিতে প্রয়োজনে চালু করুন, যেমন একসাথে JSON ও TLS: `features = ["json", "tls"]`।

## ক্লায়েন্ট

`ClientBuilder::new(driver)` একটি ড্রাইভার গ্রহণ করে, বিল্ড শেষে ক্লোনযোগ্য `Client` পায়। ক্লোন শুধু একবার রিফারেন্স কাউন্ট বাড়ায়, সব হ্যান্ডেল কানেকশন পুল, পার্সার ও TLS কনফিগেশন শেয়ার করে।

সাধারণ কনফিগেশন:

- `with_timeout(Duration)`: পুরো রিকোয়েস্টের ডিফল্ট ডেডলাইন, `.timeout()` রিকোয়েস্টভিত্তিক ওভাররাইড।
- `with_pool_cfg(PoolCfg)`: প্রতি সাইট ও গ্লোবাল আইডল কানেকশন সীমা, আইডল সাইভ-টাইম।
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` বা `H2PriorKnowledge`।
- `with_default_header(name, value)`: রিকোয়েস্টে ফিল্ডটি না থাকলে ইনজেক্ট করে।
- `with_max_redirect(u32)`: ডিফল্ট 5; 0 করলে রিডাইরেক্ট ফলো হবে না।
- `with_resolver(Resolver)`: ডিফল্ট DNS রিজলভার পরিবর্তন।
- `with_clock(Rc<dyn Clock>)`: আইডল টাইমস্ট্যাম্পের ঘড়ি পরিবর্তন; ডিটারমিনিস্টিক টেস্টে সিমুলেটেড ড্রাইভার পাঠানো হয়।
- `with_tls_cfg(ClientConfig)`: কলার-বিল্ট rustls কনফিগ ব্যবহার; বিল্ডে `alpn_protocols` ওভাররাইড ও ট্রাফিক কি এক্সট্রাকশন চালু করা হয়।
- `with_root_cert(der)`: ডিফল্ট কনফিগে একটি DER ট্রাস্ট অ্যাংকর যোগ করে।

ডিফল্ট TLS কনফিগের রুট সার্টিফিকেট সেট খালি, HTTPS-এ এক্সপ্লিসিটলি ট্রাস্ট অ্যাংকর বা পূর্ণ কনফিগ দিতে হবে, নইলে হ্যান্ডশেক সার্ভার সার্টিফিকেট ভেরিফাই করতে না পেরে ফেল হবে।

```rust
// system_root_li() প্ল্যাটফর্ম সার্টিফিকেট রেপোজিটরি পড়ে, CertificateDer তালিকা রিটার্ন করে।
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) দিয়ে শুধু একটি ট্রাস্ট অ্যাংকর যোগ করাও সম্ভব।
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

`Client` দেয় `get`, `post`, `put`, `delete`, `head` ও `request(method, url)`। `RequestBuilder`-এর মেথডগুলো সব চেইনযোগ্য:

- `header(name, value)`: ফিল্ড যোগ করে, নাম লোয়ারকেসে ইউনিফর্ম করা হয়।
- `body_buf(impl IoBuf)`: ভিজিবল প্রিফিক্স মেমোরি বডিতে কপি করে।
- `body_local(LocalBuf)`: মেমোরি বডি সরাসরি হস্তান্তর করে, আর কপি হয় না।
- `body_file(file, offset, len)`: ফাইল রেঞ্জকে রিকোয়েস্ট বডিতে ব্যবহার করে।
- `timeout(Duration)`: বর্তমান রিকোয়েস্টের ডেডলাইন ওভাররাইড।
- `json_body(&T)`: JSON বডিতে সিরিয়ালাইজ করে কন্টেন্ট টাইপ সেট করে।
- `send()`: ডিফল্ট পাইপলাইনে পাঠায়।
- `send_with(mid)`: `Client::execute`-এর বাইরে আরেক লেয়ার মিডলওয়্যার দিয়ে মমরে।
- `into_request()`: শুধু URL পার্স করে `Request` রিটার্ন করে, কাস্টম সার্ভিং কম্পোজিশনের সুবিধার্থে।

`Response` প্রকাশ করে:

- `status()`: `StatusCode`, সাথে `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ও `is_informational()`।
- `header(name)`: নামে প্রথম ফিল্ড খুঁজে, কেস-ইনসেনসিটিভ।
- `header_li()`: লাইন-অর্ডারে সব ফিল্ডের ভিউ রিটার্ন করে।
- `chunk_managed()`: পরের `LocalBuf` চাংক রিটার্ন করে, শেষে `None`।
- `into_buf()`: অবশিষ্ট রেসপন্স বডি একটি `LocalBuf`-এ একত্র করে।
- `json::<T>()`: অবশিষ্ট রেসপন্স বডি JSON থেকে ডিকোড করে।

রিকোয়েস্ট বডি ও স্ট্যাটাস কোড টাইপ আলাদা করে `Body`, `Method`, `StatusCode` ও `HeaderPair`। `Method::custom` RFC 9110-এর টোকেন সিনট্যাক্স অনুযায়ী কাস্টম মেথড ভ্যালিডেট করে।

## মিডলওয়্যার

মিডলওয়্যার `AsyncFn`-ভিত্তিক: সার্ভিস যেকোনো `AsyncFn(Request) -> Result<Response>`, মিডলওয়্যার `AsyncFn(Request, Next<&S>) -> Result<Response>`। `pipe` দুটিকে কম্পোজ করে, `Middleware` কম্পোজড ফলাফল আরেকবার রাপ করে, পুরো চেইনে ডাইনামিক ডিসপ্যাচ নেই।

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

কনফিগ সংরক্ষণের দরকার এমন মিডলওয়্যার `Mid` দিয়ে ইমপ্লিমেন্ট করা হয়: এর `run` মেথড ইন্টারনাল সার্ভিসকে জেনেরিক প্যারামেটার হিসেবে রাখে, তাই সহায়ক ফাংশন স্পেসিফিক সার্ভিস টাইপের নাম দিতে হয় না, তবুও পূর্ণতায় মনোমোর্ফাইজড থাকে।

- `retry_mid(RetryCfg)`: শুধু আইডিওটেনেন্ট মেথড রিট্রাই করে; ডিফল্টে দুবার রিট্রাই। `RetryCfg`-এ `with_max_retry`, `with_delay`, `with_backoff` ও `with_retry_if` আছে, বিল্ট-ইন চেক `UnexpectedEof`, কানেকশন রিসেট, ব্রকেন পাইপ ও টাইমআউট কভার করে। রেসপন্স বডি রি-প্লেযোগ্য না হলে (যেমন খোলা ফাইল) রিট্রাই হয় না।
- `timeout_mid(Duration)`: একটি চেষ্টার ডেডলাইন, টাইমআউটে `ReqError::Timeout` রিটার্ন।
- `header_mid(name, value)`: ফিল্ডটি না থাকলে ইনজেক্ট করে।
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ইনজেক্ট করে।

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` প্রিমিটিভ `AsyncFn` মিডলওয়্যার লেগে, `Middleware::with_mid` `Mid` কনস্ট্রাক্টর লেগে, দুটো পরপর চেইন করা যায়।

## থ্রেড-লোকাল ডিফল্ট ক্লায়েন্ট

`install_default_client(client)` বর্তমান থ্রেডে একটি কনক্রিট ক্লায়েন্ট ইনস্টল করে, `clear_default_client()` মুছে ফেলে। তারপর ফ্রি ফাংশন সরাসরি কল করা যায়, ক্লায়েন্ট এক্সপ্লিসিটলি রাখতে হবে না:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ফ্রি ফাংশনগুলো `get`, `post`, `put`, `delete`, `head` ও `request(method, url)`, রিটার্ন `DefaultRequestBuilder`, সেন্ডের পর `DefaultResponse` পায়। ডিফল্ট স্লট `thread_local! { LazyCell<RefCell<Option<...>>> }`-এ রাখা, ব্যবহার না করলে অ্যালোকেশন হয় না।

এই কনভেনিয়েন্স প্যাথ কনক্রিট ড্রাইভার টাইপ ইরাশনের দরকার, তাই প্রতি কলে একটি লোকাল ফিউচার বক্স করা হয়; টাইপেড `Client` ও পুরো মিডলওয়্যার পাইপলাইন জিরো-বক্সিং রক্ষা করে। ক্লায়েন্ট ইনস্টল না থাকলে সেন্ড `ReqError::NoDefaultClient` রিটার্ন করে।

## কানেকশন পুনঃব্যবহার ও প্রোটোকল ন্যাগোশিয়েশন

HTTP/1.1 কানেকশন সাইটভিত্তিক `ConnPool`-এ রাখা হয়। রেসপন্স বডি সম্পূর্ণ খালি ও `keep-alive` বৈধ থাকলে, লিজ `mark_reusable` দিয়ে পুলে ফেরত যায়; আগে ডিসকার্ড, প্রোটোকল এরর বা টাইমআউটে কানেকশন সরাসরি বন্ধ হয়। এক্সিকিউটরের 1 Hz রিক্লাইম হুক পুরনো আইডল কানেকশন পরিষ্কার করে, `Client::idle_conn_cnt()`, `idle_site_cnt()` দিয়ে পুলের স্টেট দেখা যায়।

HTTP/2 কানেকশন সাইটভিত্তিক সিংল-কোর ম্যাপে রাখা হয়, একই কানেকশনে একাধিক রিকোয়েস্ট প্রতিটি স্বাধীন `H2Stream` রাখে। কানেকশনে `GOAWAY` পেলো, ট্রান্সমিশন ফেল চাই কানেকশন বন্ধ হলো — পরের লুকআপে সেটি সরিয়ে প্রয়োজনে নতুন খোলা হয়; ম্যাপে সাইট সীমা আছে, সেটি পেরিয়ে গেলে প্রথমে অবৈধ কানেকশন বাতিল হয়।

প্রোটোকল নির্বাচনের সময়:

- প্লেনটেক্সট + `H2PriorKnowledge`: সরাসরি `TcpStream` স্প্লিট, HTTP/2 প্রায়র নলেজ পাঠানো।
- প্লেনটেক্সট + অন্য পলিসি: HTTP/1.1 ব্যবহার।
- TLS: হ্যান্ডশকের পর ALPN পড়া; `h2` ন্যাগোশিয়েট হলে TLS স্ট্রিম স্প্লিট করে HTTP/2-এ যাই, নইলে HTTP/1.1 ব্যবহার।

URL হোস্ট IPv4 বা IPv6 লিটারাল হলে সরাসরি কানেক্ট, DNS কুয়েরি চালাওয়া হয় না; অন্য হোস্ট RFC 8305 Happy Eyeballs v2 অনুযায়ী হ্যান্ডেল: AAAA ও A প্যারালেল কুয়েরি, ফ্যামিলি-ইন্টারলিউকড সর্ট, প্রতি 250ms পর পরের কানেকশন চালু, প্রথম সফল জেতায় বাকি চেষ্টা বাতিল। কোনো এক ফ্যামিলির কুয়েরি ফেল বা খালি হলেও অন্য ফ্যামিলি আটকে থাকে না।

রিডাইরেক্ট ডিফল্টে সর্বোচ্চ 5 হপ, 301, 302, 303, 307, 308 সাপোর্টেড। 303 ও 301/302-এর নন-আইডিওটেনেন্ট রিকোয়েস্ট `GET`-এ রূপান্তরিত ও রিকোয়েস্ট বডি ডিসকার্ড করা হয়, সাথে বডির বিবরণী ফিল্ডও মুছে ফেলা হয়; 307/308 মেথড ও রি-প্লেযোগ্য বডি রাখে, রি-প্লে সম্ভব না হলে রেসপন্স হেঁকে দিলে দিতে রিটার্ন হয়। রিলেটিভ `Location` RFC 3986 অনুযায়ী মার্জ, `#fragment`-শুধু ফ্র্যাগমেন্ট রেফারেন্স বর্তমান প্যাথ ও কুয়েরি স্ট্রিং রাখে, ক্রস-অরিজিন হপে `authorization`, `cookie`, `proxy-authorization` ও পুরনো `host` ফিল্ড মুছে ফেলা হয়। হপ সীমা শেষে `ReqError::TooManyRedirect` রিটার্ন; `with_max_redirect` 0 করলে ফলো না করে সরাসরি `3xx` রেসপন্স রিটার্ন হয়।

## মডিউল স্ট্রাকচার

- `src/client.rs`: ক্লায়েন্ট, বিল্ডার, রিকোয়েস্ট ও রেসপন্স, ডিফল্ট ক্লায়েন্ট ও প্রোটোকল ডিসপ্যাচ।
- `src/mid.rs`: `AsyncFn` মিডলওয়্যার, `Next`, `pipe`, `Middleware` ও রিট্রাই, টাইমআউট, হেড ইনজেকশন।
- `src/auth.rs`: URL পার্সিং ও 24-বাইট ইনলাইন অথোরিটি।
- `src/pool.rs`: সাইট ও টোটাল-কন্ট্রোলড আইডল কানেকশন পুল ও রিক্লাইম হুক।
- `src/h1.rs`: HTTP/1.1 মেসেজ স্ক্যানিং, হেডার পার্সিং, চাংকড ডিকোডিং ও রিকোয়েস্ট এনকোডিং।
- `src/hpack.rs`: RFC 7541 স্ট্যাটিক টেবিল, নর্মালাইজড হাফম্যান কোডেক ও 4 KB ডাইনামিক টেবিল।
- `src/h2.rs`: RFC 9113 ফ্রেম কোডেক, দ্বিমুখী ফ্লো কন্ট্রোল, স্ট্রিম স্টেট মেশিন ও কানেকশন এন্ট্রি পয়েন্ট।
- `src/error.rs`: ইউনিফাইড `ReqError`, ডিপেন্ডেন্সি এরর ট্রান্সপারেন্টলি ফরওয়ার্ড।
- `tests/client.rs`: HTTP/1.1, HTTP/2, ফাইল আপলোড, রিডাইরেক্ট, JSON, মিডলওয়্যার, ডিফল্ট ক্লায়েন্ট ও TLS এন্ড-টু-এন্ড টেস্টকেস।
- `tests/h2.rs`: HPACK কোডেক, ফ্রেম স্টেট মেশিন, ফ্লো কন্ট্রোল, ক্যানসেল ও ওয়াকআপ রিগ্রেশন টেস্টকেস।
- `tests/miri_mem.rs`: ক্যানসেল, হাফ-প্যাকেট রিট্রাই, শতাধিক স্ট্রিম ক্যানসেল, রিক্লাইম-শূন্যতা ও সহস্র-কানেকশন ডেনসিটি অডিট।

## টেস্ট

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-এর সিমুলেটেড অংশ Miri-এর ট্রি বোরোজ ও স্ট্রিক্ট প্রভেনিঞ্চ চেকের নিচে চলে; রিয়েল লুপব্যাক অংশ লিনাক্স ও macOS-এ এক হাজার কিপ-অ্যালাইভ কানেকশন বসায়, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ও `kb_per_conn` প্রিন্ট করে, ডেসক্রিপ্টর কাউন্ট শুরুতে ফিরেছে কিনা ভ্যালিডেট করে। লিনাক্সে `ktls` চালু ও কার্নেলে `tls` মডিউল লোডড থাকলে, `ktls_cnt` 1000 ও `user_tls_size` 0 হওয়া উচিত; নইলে ইউজার-স্পেস TLS-এ ফেরত, প্রতি কানেকশনে 2 KB-এর কম জায়গা দখল।
