[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio ৰ থ্ৰেড-স্থানীয় HTTP ক্লিয়েন্ট।

ইয়াত URL, সংযোগ পুল, HTTP/1.1 মেছেজ, HTTP/2 মাল্টিপ্লেক্সিং, HPACK, DNS, TLS আৰু JSON একেই স্তৰত ৰাখিছে, কিন্তু প্ৰতিটো অংশ পৰস্পৰ স্বাধীন: প্ৰতিটো সংযোগ কেৱল এটা কোাৰৰ, অৱস্থা `Rc`, `RefCell`, `Cell` ৰ দ্বাৰা পৰিচালিত, গৰম পথত কোনো লক বা পৰমাণু ক্ৰিয়া নাথাকে।

ওপৰৰ স্তৰত সাধাৰণ ক্লিয়েন্টৰ দৰে `get`, `post` আৰু `.await` লিখিব পাৰি, তলৰ স্তৰত একক-কোাৰ সংযোগ পুল আৰু মাল্টিপ্লেক্স সংযোগ পুনৰ্ব্যৱহাৰ কৰা হয়; মিডলৱেৰ Rust 2024 ৰ `AsyncFn` ৰে সংযোজিত, গোটেই চেইনটো কম্পাইল-সময়ত মন'মৰফাইজ, `Box<dyn ...>` সৃষ্টি নহয়।

## মূল বৈশিষ্ট্য

- একক-কোাৰ লকমুক্ত: সংযোগ পুল, স্ট্ৰীম টেবুল, ট্ৰাফিক উইন্ড' প্ৰতিটোৱেই থ্ৰেড মালিকীত্ব অনুসৰি মডেল কৰা, কোাৰ-অতিক্ৰমীয়া শেয়াৰ নহয়।
- সংযোগ পুনৰ্ব্যৱহাৰ: HTTP/1.1 খালী সংযোগ সাইট অনুসৰি পুনৰুদ্ধাৰ কৰা হয়, `keep-alive` ৰেসপ'ন্স সম্পূৰ্ণ নিৰ্গত হ'লে স্বয়ংক্ৰিয়ভাৱে পুললৈ ঘূৰি আহে; HTTP/2 সংযোগ সাইট অনুসৰি স্থায়ী আৰু পুনৰ্ব্যৱহাৰ কৰা হয়।
- প্ৰ'ট'কল স্বয়ংক্ৰিয় সাক্ৰমণ: TLS-এ `AlpnPolicy` অনুসৰি `h2` আৰু `http/1.1` প্ৰদান কৰে, হেণ্ডশেকৰ পিছত `alpn_protocol` অনুসৰি মাল্টিপ্লেক্স বা মেছেজ সংযোগ বাছি লয়; প্লেইনেক্সত HTTP/2 পূৰ্বজ্ঞ প্ৰাস্তাৱলিক ব্যৱহাৰ কৰিব পাৰি।
- শূন্য-কপি আপল'ড: `.body_file(file, offset, len)` প্লেইনেক্স বা কেৰনেল-অফল'ড সংযোগত `send_file` ৰে যায়; ইউজাৰ-ষ্টেট TLS-ত স্বয়ংক্ৰিয়ভাৱে এনক্ৰিপ্টেড ৰিড/ৰাইটলৈ ঘূৰি, ৰেক'ৰ্ড সংৰক্ষণ কেতিয়াও চৰচা নকৰা।
- শূন্য-কপি গ্ৰহণ: HTTP/2 ৰ `chunk_managed` পুলাইজড ফ্ৰেম ব্লক প্ৰাস্তাৱলিক ঘূৰাই দিয়ে; HTTP/1.1 সংযোগৰ পঢ়া উইন্ড'ৰ পৰা এটা কপি কৰি দৰ্ঘেই উইন্ড' ঘূৰাই দিয়া হয়।
- মন'মৰফাইজড মিডলৱেৰ: `AsyncFn`, `Next`, `pipe` আৰু `Middleware` শূন্য-বক্সিং পাইপলাইন গঠন কৰে, ৰিট্ৰাই, টাইমআউট আৰু প্ৰমাণন হেডাৰ সকলো কম্পাইল-সময়ত ইনলাইন কৰা।
- কঠ'ৰ মেছেজ সুৰক্ষা: সংঘৰ্ষপূৰ্ণ `Content-Length`, `Transfer-Encoding` আৰু `Content-Length` একেলগে থাকি, obs-fold আদি প্ৰাৰ্থনা-স্মাৰ্টিং বিপদ সকলো নাকচ কৰা হয়।
- পৰিৱৰ্তনশীল JSON: কেৱল `json` ফিচাৰ সক্ৰিয় কৰিলেহে `sonic-rs` অন্তৰ্ভুক্ত কৰা হয়, ডিফ'ল্ট বীল্ডত JSON নিৰ্ভৰশীলতা নাথাকে।

## দ্ৰুত আৰম্ভ

তলৰ উদাহৰণ `examples/req_basic.rs`-ৰ সৈতে মিলে, নিৰ্ধাৰীত প্ৰত্যাৰ্হ প্ৰ'থৰত কেপ-অলাইৱ স'ৰ্ভাৰ চলাই ৰিট্ৰাই মিডলৱেৰ, প্ৰমাণন হেডাৰ মিডলৱেৰ, থ্ৰেড-স্থানীয় `get`/`post` আৰু `into_buf` ক্ৰমে প্ৰদৰ্শন কৰে।

```rust
//! নিৰ্ধাৰীত প্ৰত্যাৰ্হ প্ৰ'থৰত চলন কৰা HTTP/1.1 প্ৰদৰ্শন।
//!
//! প্ৰগ্ৰামটো প্ৰথমে প্ৰ'চেশ-আভ্যন্তৰীণতে কেপ-অলাইৱ স'ৰ্ভাৰ চলাই, প্ৰথম ৰেসপ'ন্স ইচ্ছাকৃতভাৱে কেটাউন কৰি ৰিট্ৰাই মিডলৱেৰক কাম দিয়া,
//! তাৰ পিছত টাইপেড ক্লিয়েন্ট আৰু থ্ৰেড-স্থানীয় সুবিধা-ফাংকশ্যনৰে প্ৰাৰ্থনা পঠিয়াওঁ।
//! গোটেই প্ৰক্ৰিয়াত প্ৰকৃত ছ'কেটৰ সৈতে সম্পৰ্ক নাই, সেয়ে প্ৰতিটো প্লেটফৰ্মত তৎক্ষণাৎ চলিব পাৰে।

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

/// প্ৰদৰ্শন স'ৰ্ভাৰৰ এক পঢ়াত সৰ্বাধিক বাইট সংখ্যা।
const READ_CHUNK: usize = 4096;

/// সংযোগ স্বাভাৱিক হ'লৰ পিছত স'ৰ্ভাৰে ঘূৰাই দিয়া ৰেসপ'ন্স বডি।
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

    // প্ৰথম প্ৰাৰ্থনাই কেটাউন ৰেসপ'ন্স সন্মুখীন হয়, ৰিট্ৰাই মিডলৱেৰে আন এটা সংযোগ খুলি সফল হয়।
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

    // হেডাৰ মিডলৱেৰে সাধাৰণ প্ৰাৰ্থনাত এটা ফিল্ড ইনজেক্ট কৰে।
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // সুবিধা-পথত থ্ৰেড-স্থানীয় ডিফ'ল্ট ক্লিয়েন্ট ব্যৱহাৰ কৰা হয়।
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

    // মিডলৱেৰ ক'ন্ষ্ট্ৰাক্টাৰ কেৱল সাধাৰণ মান; এই লাইনত ক্লিয়েন্ট হেল্ড নকৰাকৈও হেডাৰ সহকাৰী মান গঠন কৰাটো প্ৰদৰ্শন কৰা হ'ল।
    let _mid = header_mid("x-example", "value");
  });
}

/// `buf`-ত অধিক বাইট পঢ়ি লিখি থাকে, ইনপুট শেষত `false` ঘূৰাই দিয়ে।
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

/// এটা ৰিকোৱেষ্ট হেডাৰ পঢ়ি ইয়াৰ দৈৰ্ঘ্য ঘূৰাই দিয়ে।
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

/// কেপ-অলাইৱ প্ৰাৰ্থনা সেৱা; প্ৰথম ৰেসপ'ন্স ইচ্ছাকৃতভাৱে কেটাউন।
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

## ফিচাৰ সুইচ

ডিফ'ল্টতে কোনো পৰিৱৰ্তনশীল নিৰ্ভৰশীলতা সক্ৰিয় নহয়।

- `json`: `sonic-rs` এনক'ড/ডিক'ড সক্ৰিয় কৰে, `.json_body()`, `Response::json()` আৰু `DefaultResponse::json()` যোগ কৰে।
- `tls`: `hio_tls` আৰু `rustls` সক্ৰিয় কৰে, HTTPS, ALPN সাক্ৰমণ আৰু `ClientBuilder::with_tls_cfg` যোগ কৰে।
- `ktls`: `tls`-ৰ ওপৰত TLS ৰেক'ৰ্ড স্তৰ Linux কেৰনেললৈ হস্তান্তৰ কৰে, হেণ্ডশেকৰ পিছত সংযোগে ইউজাৰ-ষ্টেট TLS অৱস্থা আৰু প্ৰয়োগ নকৰা; কেৰনেলে `tls` ম'ডুল ল'ড নকৰাকৈত স্বয়ংক্ৰিয়ভাৱে ইউজাৰ-ষ্টেটলৈ ঘূৰি।

`Cargo.toml` ৰ নিৰ্ভৰশীলতাত প্ৰয়োজন অনুসৰি খোলক, যেনে JSON আৰু TLS একেলগে সক্ৰিয় কৰা: `features = ["json", "tls"]`।

## ক্লিয়েন্ট

`ClientBuilder::new(driver)` এটা ড্ৰাইভাৰ গ্ৰহণ কৰে, বীল্ড কৰাৰ পিছত ক্ল'ন-যোগ্য `Client` পোৱা যায়। ক্ল'নে কেৱল এটা চৰাই-গণনা বৃদ্ধি কৰে, সকলো হেণ্ডল সংযোগ পুল, পাৰ্সাৰ আৰু TLS কনফিগেচ্যন শেয়াৰ কৰে।

সাধাৰণ কনফিগেচ্যন:

- `with_timeout(Duration)`: গোটেই প্ৰাৰ্থনাৰ ডিফ'ল্ট মেয়াদ, `.timeout()` প্ৰাৰ্থনা অনুসৰি ওভাৰৰাইড কৰিব পাৰি।
- `with_pool_cfg(PoolCfg)`: প্ৰতিটো সাইট আৰু গ্ল'বেল খালী সংযোগৰ সীমা, খালী অৱস্থাত ৰাহিৰ সময়।
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` বা `H2PriorKnowledge`।
- `with_default_header(name, value)`: প্ৰাৰ্থনাত এই ফিল্ড নাথাকিলে ইনজেক্ট কৰা হয়।
- `with_max_redirect(u32)`: ডিফ'ল্ট ৫; ০ কৰিলে ৰিডাইৰেক্ট ফলো কৰা নহয়।
- `with_resolver(Resolver)`: ডিফ'ল্ট DNS ৰিজ'লৱাৰ প্ৰতিস্থাপন কৰে।
- `with_clock(Rc<dyn Clock>)`: খালী টাইমষ্টাম্পত ব্যৱহাৰ কৰা ক্ল'ক প্ৰতিস্থাপন কৰে, নিৰ্ধাৰীত পৰীক্ষাত সিমুলেচন ড্ৰাইভাৰ দিয়া হয়।
- `with_tls_cfg(ClientConfig)`: কলিং চাৰ্ণে গঠন কৰা rustls কনফিগেচ্যন ব্যৱহাৰ কৰে; বীল্ডত তথাপি `alpn_protocols` ওভাৰৰাইড কৰি ট্ৰাফিক কী নিষ্কাষণ সক্ৰিয় কৰা হয়।
- `with_root_cert(der)`: ডিফ'ল্ট কনফিগেচ্যনত এটা DER ট্ৰাষ্ট অঞ্চ যোগ কৰা হয়।

ডিফ'ল্ট TLS কনফিগেচ্যনৰ ৰুট চাৰ্টিফিকেট ছেট খালী, HTTPS-ৰ বাবে স্বচ্ছভাৱে ট্ৰাষ্ট অঞ্চ বা পূৰ্ণ কনফিগেচ্যন দিব লাগিব, নহ'লে স'ৰ্ভাৰ চাৰ্টিফিকেট প্ৰমাণ কৰিব নপোৱাত হেণ্ডশেক ব্যৰ্থ হ'ব।

```rust
// system_root_li() প্লেটফৰ্ম চাৰ্টিফিকেট বুলি পঢ়ি, CertificateDer তালিকা ঘূৰাই দিয়ে।
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) কল কৰিও একেলগে এটা ট্ৰাষ্ট অঞ্চ যোগ কৰিব পাৰি।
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

`Client`-য়ে `get`, `post`, `put`, `delete`, `head` আৰু `request(method, url)` প্ৰদান কৰে। `RequestBuilder` ৰ পদ্ধতি সকলো চেইনড:

- `header(name, value)`: ফিল্ড যোগ কৰে, নামটো নিয়মিত ল' চাৰ্টলৈ ৰূপান্তৰ কৰা হয়।
- `body_buf(impl IoBuf)`: দৃশ্যমান পূৰ্বাৰ্ধ মেম'ৰী বডিলৈ কপি কৰে।
- `body_local(LocalBuf)`: মেম'ৰী বডি প্ৰাস্তাৱলিক হস্তান্তৰ কৰে, আনকি কপি নকৰা।
- `body_file(file, offset, len)`: ফাইল পৰ্যায়ক প্ৰাৰ্থনা বডি হিচাপে ব্যৱহাৰ কৰে।
- `timeout(Duration)`: এই প্ৰাৰ্থনাৰ মেয়াদ ওভাৰৰাইড কৰে।
- `json_body(&T)`: JSON বডিলৈ ছেৰিয়ালাইজ কৰি ক'ণ্টেণ্ট টাইপ স্থাপিত কৰে।
- `send()`: ডিফ'ল্ট পাইপলাইনৰে পঠিয়াওঁ।
- `send_with(mid)`: `Client::execute`-ৰ বাহিৰত আন এটা স্তৰ মিডলৱেৰ লাগোৱে।
- `into_request()`: কেৱল URL পাৰ্স কৰি `Request` ঘূৰাই দিয়ে, কাস্টম স'ৰ্ভেছ সংযোজনৰ সুবিধাৰ বাবে।

`Response` প্ৰকাশ কৰে:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` আৰু `is_informational()` ৰ সৈতে।
- `header(name)`: নামৰে প্ৰথম ফিল্ড সন্ধান কৰে, কেছ-সেন্সিটিভ নহয়।
- `header_li()`: ৰাইন-অৰ্ডত সকলো ফিল্ডৰ দৃশ্য ঘূৰাই দিয়ে।
- `chunk_managed()`: পৰৱৰ্তী `LocalBuf` খণ্ড ঘূৰাই দিয়ে, শেষত `None` ঘূৰাই দিয়ে।
- `into_buf()`: বাকী ৰেসপ'ন্স বডি এটা `LocalBuf`-ত সম্বল কৰে।
- `json::<T>()`: বাকী ৰেসপ'ন্স বডি JSON-লৈ ডিক'ড কৰে।

প্ৰাৰ্থনা বডি আৰু স্টেটু কোড টাইপ ক্ৰমে `Body`, `Method`, `StatusCode` আৰু `HeaderPair`; `Method::custom` RFC 9110 ৰ ট'কেণ ব্যাকৰণ অনুসৰি কাস্টম মেথ'ড প্ৰমাণ কৰে।

## মিডলৱেৰ

মিডলৱেৰ `AsyncFn`-ৰ ওপৰত: স'ৰ্ভেছ হৈছে যিকোনো `AsyncFn(Request) -> Result<Response>`, মিডলৱেৰ হৈছে `AsyncFn(Request, Next<&S>) -> Result<Response>`। `pipe` দুয়োটা সংযোজিত কৰে, `Middleware`-এ সংযোজন ফলটো আকৌ বক্স কৰে, গোটেই চেইনত ডাইনামিক ডিছপাচ নাথাকে।

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

কনফিগেচ্যন ৰাখিব লগা মিডলৱেৰ `Mid`-এ ৰাখিব পাৰে: ইয়াৰ `run` পদ্ধতিয়ে ভিতৰৰ স'ৰ্ভেছক জেনেৰিক প্যাপাৰেমিটা হিচাপে লয়, সেয়ে সহকাৰী ফাংকশ্যনে সংক্ৰিষ্ট স'ৰ্ভেছ টাইপ নাম দিব নালাগে, তথাপি সম্পূৰ্ণ মন'মৰফাইজড।

- `retry_mid(RetryCfg)`: কেৱল আইডেমপ'টেণ্ট মেথ'ড ৰিট্ৰাই কৰে; ডিফ'ল্ট দুবাৰ ৰিট্ৰাই। `RetryCfg`-য়ে `with_max_retry`, `with_delay`, `with_backoff` আৰু `with_retry_if` সমৰ্থন কৰে, বিল্ট-ইন নিৰ্ণয়ত `UnexpectedEof`, সংযোগ ৰিছেট, ব্ৰ'কেন পাইপ আৰু টাইমআউট অন্তৰ্ভুক্ত। ৰেসপ'ন্স বডি পুনৰায় পঠিয়াব নোৱাৰা প্ৰাৰ্থনা (যেনে খোলা ফাইল) ৰিট্ৰাই নহয়।
- `timeout_mid(Duration)`: একেটা প্ৰত্যাৰ্হৰ মেয়াদ, টাইমআউটত `ReqError::Timeout` ঘূৰাই দিয়ে।
- `header_mid(name, value)`: এই ফিল্ড নাথাকিলে ইনজেক্ট কৰে।
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ইনজেক্ট কৰে।

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with`-এ প্ৰকৃত `AsyncFn` মিডলৱেৰ সংযোগ কৰে, `Middleware::with_mid`-এ `Mid` ক'ন্ষ্ট্ৰাক্টাৰ সংযোগ কৰে, দুয়োটা পৰিৱৰ্তনে চেইনড সংযোজন কৰিব পাৰি।

## থ্ৰেড-স্থানীয় ডিফ'ল্ট ক্লিয়েন্ট

`install_default_client(client)`-এ এটা সংক্ৰিষ্ট ক্লিয়েন্ট বৰ্তমান থ্ৰেডত ইনষ্টল কৰে, `clear_default_client()`-ই মুছে। তাৰ পিছত প্ৰাস্তাৱলিক ফ্ৰি ফাংকশ্যন কল কৰিব পাৰি, ক্লিয়েন্ট স্বচ্ছভাৱে হেল্ড কৰিব লাগিব না:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ফ্ৰি ফাংকশ্যনত `get`, `post`, `put`, `delete`, `head` আৰু `request(method, url)` অন্তৰ্ভুক্ত, `DefaultRequestBuilder` ঘূৰাই দিয়ে, পঠিয়াওঁাৰ পিছত `DefaultResponse` পোৱা যায়। ডিফ'ল্ট ছ'ট `thread_local! { LazyCell<RefCell<Option<...>>> }`-ত ৰখা হয়, ব্যৱহাৰ নকৰাকৈ অল'কেচ্যন নহয়।

এই সুবিধা-পথত সংক্ৰিষ্ট ড্ৰাইভাৰ টাইপ মুছুৱাব লাগে, সেয়ে প্ৰতি কলত এটা ঠাইীয় ফিউছাৰ বক্স কৰা হয়; টাইপেড `Client` আৰু গোটেই মিডলৱেৰ পাইপলাইন শূন্য-বক্সিং ৰাখে। ক্লিয়েন্ট ইনষ্টল নকৰাকৈ পঠিয়ালে `ReqError::NoDefaultClient` ঘূৰাই দিয়ে।

## সংযোগ পুনৰ্ব্যৱহাৰ আৰু প্ৰ'ট'কল সাক্ৰমণ

HTTP/1.1 সংযোগ সাইট অনুসৰি `ConnPool`-ত ৰখা হয়। ৰেসপ'ন্স বডি সম্পূৰ্ণ নিৰ্গত আৰু `keep-alive` বৈধ হ'লে, লীজ `mark_reusable`-ৰে পুললৈ ঘূৰে; আগতে বৰ্জন, প্ৰ'ট'কল ত্ৰুটি বা টাইমআউট হ'লে সংযোগ প্ৰাস্তাৱলিক বন্ধ। এক্সিকিউটাৰত 1 Hz ৰিকোৱাৰী হুক পুৰণি খালী সংযোগ সাৱাৰণ কৰে, `Client::idle_conn_cnt()`, `idle_site_cnt()`-ৰে পুল অৱস্থা দেখা যায়।

HTTP/2 সংযোগ সাইট অনুসৰি একক-কোাৰ মেপত ৰখা হয়, একে সংযোগত বহু প্ৰাৰ্থনা প্ৰতিটোৱে স্বাধীন `H2Stream` ৰাখে। সংযোগত `GOAWAY` গ্ৰহণ, ট্ৰান্সফাৰ ত্ৰুটি বা বন্ধ হ'লে, পৰৱৰ্তী সন্ধানত ইাক আঁতৰাই প্ৰয়োজন অনুসৰি নতুন সৃষ্টি কৰা হয়; মেপত সাইট সীমা আছে, অতিক্ৰম কৰিলে প্ৰথমে অবিভাৱ্য সংযোগ বৰ্জন।

প্ৰ'ট'কল বাছনি কৰিলে:

- প্লেইনেক্স + `H2PriorKnowledge`: প্ৰাস্তাৱলিক `TcpStream` বিচ্ছেদ কৰি HTTP/2 পূৰ্বজ্ঞ পঠিয়াওঁ।
- প্লেইনেক্স + আন নীতি: HTTP/1.1 ব্যৱহাৰ।
- TLS: হেণ্ডশেকৰ পিছত ALPN পঢ়া; `h2` সাক্ৰমণ হ'লে TLS স্ট্ৰীম বিচ্ছেদ কৰি HTTP/2-লৈ যায়, নহ'লে HTTP/1.1 ব্যৱহাৰ।

URL-ৰ হ'ষ্ট IPv4 বা IPv6 লিটাৰেল হ'লে প্ৰাস্তাৱলিক সংযোগ, DNS জৰুৰা নকৰা; আন হ'ষ্ট RFC 8305-ৰ হেপ্পি আইবালাস v2 অনুসৰি প্ৰ'চাৰ কৰা হয়: সমান্তৰাল AAAA আৰু A জৰুৰা, ফেচেলি ইণ্টাৰলিউভড সৰ্টিং, প্ৰতি 250 মিলিছেকেণ্ডত পৰৱৰ্তী সংযোগ আৰম্ভ, প্ৰথম সফলজনে জয় আৰু বাকী চেষ্টা বাতিল। এটা ফেচেলি জৰুৰা ব্যৰ্থ বা খালী হ'লেও আনটো টানি ধৰা নহয়।

ৰিডাইৰেক্ট ডিফ'ল্ট সৰ্বাধিক ৫ হ'প, 301, 302, 303, 307, 308 সমৰ্থিত। 303 আৰু 301/302-ৰ অ-আইডেমপ'টেণ্ট প্ৰাৰ্থনা `GET`-লৈ ৰূপান্তৰ কৰি প্ৰাৰ্থনা বডি বৰ্জন কৰে, একেলগে সেই বডি-বিৱৰ্ণ ফিল্ড মুছে; 307/308-এ মেথ'ড আৰু পুনৰায় পঠিয়াব পৰা প্ৰাৰ্থনা বডি ৰাখে, পুনৰায় পঠিয়াব নোৱাৰাকৈত ৰেসপ'ন্স কঁচা ৰূপত ঘূৰাই দিয়ে। আপেক্ষিক `Location` RFC 3986 অনুসৰি মিলাই, `#fragment`-ৰ দৰে কেৱল ফ্ৰেমেন্টত পোৱা ৰেফাৰেন্স বৰ্তমান পথ আৰু কোৱাৰী টাৰি ৰাখে, ক্ৰ'ছ-ৰ'স হ'পত `authorization`, `cookie`, `proxy-authorization` আৰু পুৰণি `host` ফিল্ড মুছে। হ'প শেষত `ReqError::TooManyRedirect` ঘূৰাই দিয়ে; `with_max_redirect` ০ কৰিলে ফলো নকৰি প্ৰাস্তাৱলিক `3xx` ৰেসপ'ন্স ঘূৰাই দিয়ে।

## ম'ডুল গঠন

- `src/client.rs`: ক্লিয়েন্ট, বিল্ডাৰ, প্ৰাৰ্থনা আৰু ৰেসপ'ন্স, ডিফ'ল্ট ক্লিয়েন্ট আৰু প্ৰ'ট'কল ডিছপাচ।
- `src/mid.rs`: `AsyncFn` মিডলৱেৰ, `Next`, `pipe`, `Middleware` আৰু ৰিট্ৰাই, টাইমআউট, হেডাৰ ইনজেক্স্যন।
- `src/auth.rs`: URL পাৰ্সিং আৰু 24 বাইট ইনলাইন অথ'ৰিটি।
- `src/pool.rs`: সাইট আৰু মুঠ পৰিমাণ নিয়ন্ত্ৰিত খালী সংযোগ পুল আৰু ৰিকোৱাৰী হুক।
- `src/h1.rs`: HTTP/1.1 মেছেজ স্কেনিং, হেডাৰ পাৰ্সিং, চাৰ্কিং ডিক'ডিং আৰু প্ৰাৰ্থনা এনক'ডিং।
- `src/hpack.rs`: RFC 7541 স্টেটিক টেবুল, ষ্টাণ্ডাৰ্ড হাফমেন এন/ডিক'ডিং আৰু 4 KB ডাইনামিক টেবুল।
- `src/h2.rs`: RFC 9113 ফ্ৰেম এন/ডিক'ডিং, দ্বিমুখী ট্ৰাফিক নিয়ন্ত্ৰণ, স্ট্ৰীম ষ্টেট মেচিন আৰু সংযোগ এণ্ট্ৰি।
- `src/error.rs`: একীভূত `ReqError`, নিৰ্ভৰশীল ত্ৰুটি স্বচ্ছভাৱে ফৰৱাৰ্ড।
- `tests/client.rs`: HTTP/1.1, HTTP/2, ফাইল আপল'ড, ৰিডাইৰেক্ট, JSON, মিডলৱেৰ, ডিফ'ল্ট ক্লিয়েন্ট আৰু TLS এণ্ড-ত' এণ্ড কেস।
- `tests/h2.rs`: HPACK এন/ডিক'ডিং, ফ্ৰেম ষ্টেট মেচিন, ট্ৰাফিক নিয়ন্ত্ৰণ, ক্যান্সেল আৰু ৱেক-আপ ৰিগ্ৰেছ্যন কেস।
- `tests/miri_mem.rs`: ক্যান্সেল, আধা-পেকেট ৰিট্ৰাই, শ' টা স্ট্ৰীম ক্যান্সেল, ৰিকোৱাৰী শূন্যক্ৰমে আৰু হাজাৰ সংযোগ ঘনত্ব ব'ডিট।

## পৰীক্ষা

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs`-ৰ সিমুলেচন অংশ Miri ৰ ট্ৰি ব'ৰ'উছ আৰু কঠ'ৰ ছ'চ চেকত চলি যায়; প্ৰকৃত লুপবেক অংশ Linux আৰু macOS-ত হাজাৰ কেপ-অলাইৱ সংযোগ গঠন কৰি `ktls_cnt`, `user_tls_size`, `rss_delta_kb` আৰু `kb_per_conn` প্ৰিণ্ট কৰি, ডিছক্ৰি'টৰ সংখ্যা আৰম্ভ-বিন্দুলৈ ঘূৰি আহিল পৰীক্ষা কৰে। Linux-ত `ktls` সক্ৰিয় আৰু কেৰনেলে `tls` ম'ডুল ল'ড কৰা হৈ থাকিলে, `ktls_cnt` 1000 আৰু `user_tls_size` 0 হ'ব লাগে; নহ'লে ইউজাৰ-ষ্টেট TLS-লৈ ঘূৰি, প্ৰতি সংযোগত 2 KB-তকৈ কম প্ৰয়োগ।
