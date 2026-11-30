[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-এর TLS স্তর। এটি [rustls](https://docs.rs/rustls)-এর বাফারবিহীন স্টেট মেশিনকে সরাসরি ড্রাইভ করে এবং যেকোনো `AsyncReadRent + AsyncWriteRent` স্ট্রিমের উপর চলে; আর প্রতিটি কানেকশনের জন্য ১৬ KB সেন্ড-রিসিভ বাফার স্থায়ীভাবে রাখা হয় না.

চিফারটেক্সট একটি বাফার পুল ব্লকে পড়ে তারপরই in-place rustls-এর কাছে দেওয়া হয়; ডিক্রিপ্ট করা প্লেইনটেক্সট কলারের বাফারে সরাসরি লেখা হয়; ব্লক ব্যবহার শেষ হলে তা তৎক্ষণাৎ পুলে ফেরত দেওয়া হয়। আইডল কিপ-অ্যালাইভ কানেকশন কোনো বাফার ব্লক দখল করে না; ইউজার-স্পেস স্টেট মেশিন প্রায় ১.২ KB.

Linux-এ `ktls` ফিচার চালু করলে, হ্যান্ডশেক সম্পন্ন হতেই সেন্ড/রিসিভ কীগুলো কার্নেলের কাছে দেওয়া হয়: রেকর্ড প্রোটেকশন সকেটে চলে যায়, ইউজার-স্পেস TLS মেমোরি ০-এ নেমে যায়, `send_file`-সহ জিরো-কপি সেন্ডারগুলো সরাসরি এনক্রিপ্টেড কানেকশনে কাজ করতে পারে.

## মূল বৈশিষ্ট্য

- বাফারবিহীন স্টেট মেশিন: কানেকশন শুধু rustls-এর স্টেট ও কী শিডিউল রাখে, কোনো গrowable রেকর্ড ডুইল-বাফার নেই.
- আইডলে শূন্য দখল: চিফারটেক্সট উইন্ডো (`rx_buf`) ও স্টেজড প্লেইনটেক্সট (`PlainBuf`) দুটি স্বাধীন অন-ডিমান্ড অ্যালাকেশন ব্লক; প্রত্যেকটি ড্রেন বা আইডল হলে তৎক্ষণাৎ `BufPool`-এ ফেরত দেওয়া হয়, `live_block_cnt` ০-এ ফিরে আসে; চিফারটেক্সট উইন্ডো ৪ KB থেকে শুরু করে অন-ডিমান্ড গড়ে.
- রেকর্ড-লেভেল স্ট্রিমিং আয়ো: একটি রিড/রাইটে একটি রেকর্ড প্রসেস করা হয়, বড় বাফার স্বয়ংক্রিয়ভাবে চাঙ্ক করা হয়, ছোট বাফারের অবশিষ্ট প্লেইনটেক্সট পরবর্তী রিডের জন্য স্টেজ করা থাকে.
- পরিষ্কার হাফ-ক্লোজ: ইউজার-স্পেস পাথের `shutdown` প্রথমে `close_notify` পাঠায় তারপর আন্ডারলাইিং রাইট ডিরেকশন বন্ধ করে; পেয়ার ক্লোজ করার পর রিড ০ রিটার্ন করে, ট্রাঙ্কেটেড হলে `UnexpectedEof` রিপোর্ট হয়.
- কার্নেল অফলোড: `ktls` ফিচারে কার্নেলের `tls` মডিউল স্বয়ংক্রিয়ভাবে ডিটেক্ট করা হয়, হ্যান্ডশে সম্পন্ন ও কোনো রেসিডুয়াল ডেটা না থাকলে কার্নেলে সোয়াইচ করা হয়; কার্নেল সাপোর্ট না করলে সেমলি ইউজার-স্পেসেই থাকে.
- পাসথ্রু ড্রাইভার: `TlsStream` `AsDriverSock` ফরওয়ার্ড করে, `hio_fs::send_file` সরাসরি TLS স্ট্রিমে লেখা করতে পারে.
- ALPN নেগোসিয়েশন: `alpn_protocol` হ্যান্ডশেতে নির্বাচিত অ্যাপ্লিকেশন প্রোটোকল রিটার্ন করে; `h2` ও `http/1.1` একটি বাইট মার্কার হিসেবে সংরক্ষিত, কার্নেল অফলোডের পরও পড়া যায়.
- ফুল-ডিপ্লেক্স স্প্লিট: `into_split_with` কলার-প্রদত্ত ক্লোজুর অনুযায়ী কানেকশনকে রিড ও রাইট দুই অংশে ভাগ করে, দুই পাশ একই TLS স্টেট শেয়ার করে, প্রতিটি ডিরেকশনে একটি সিঙ্গেল-কোর গেট, রিড ও রাইট সমান্তরালভাবে এগোতে পারে.

## কার্নেল অফলোডের পরের সেম্যান্টিক্স

রেকর্ড প্রোটেকশন কার্নেলের কাছে দেওয়ার পর, ইউজার-স্পেস আর কোনো TLS রেকর্ড পার্স করে না, ফলে তিনটি পার্থক্য দেখা দেয়:

- যদি ট্রান্সপোর্ট `TLS_GET_RECORD_TYPE` কন্ট্রোল মেসেজ (`recvmsg` cmsg) সাপোর্ট না করে, হ্যান্ডশেয়ের পরের কন্ট্রোল রেকর্ড (যেমন TLS 1.3 `NewSessionTicket`, `close_notify`) কার্নেল রিডকে `EIO` দিয়ে ফেল করাতে পারে, প্লেইনটেক্সট হিসেবে রিটার্ন না করে। অফলোড করা সার্ভারে যদি পেয়ার সাধারণ `recv`/`read` ব্যবহার করে পড়ে, তাহলে `send_tls13_tickets = 0` সেট করা উচিত.
- কার্নেল স্বয়ংক্রিয়ভাবে `close_notify` পাঠাতে পারে না, অফলোডের পর `shutdown` শুধু TCP হাফ-ক্লোজ করে.
- KeyUpdate ও সেশন টিকেট ক্যাশ ইউজার-স্পেস স্টেট মেশিনের সাথে একসাথে মুক্ত হয়, অফলোডের পর আর মেইনটেইন করা হয় না.

## মডিউল গঠন

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` এবং স্টেট মেশিন ড্রাইভার.
- `src/ktls.rs`: ট্রাফিক কী থেকে `KtlsKey`-এর পিউর Rust কনভার্সন, এবং Linux কার্নেল `tls` আউপার-লেভেল প্রোটোকল ডিটেকশন.
- `src/error.rs`: `TlsError` এবং `io::Error`-এর ম্যাপিং.
- `examples/tls_echo.rs`: হ্যান্ডশে, ইকো ও শাটডাউনের সম্পূর্ণ ডেমো.

## ব্যবহার

ক্লায়েন্ট `TlsConnector::connect` ব্যবহার করে, সার্ভার `TlsAcceptor::accept` ব্যবহার করে। উভয়ই যেকোনো `TlsIo` ইমপ্লিমেন্টেশন স্ট্রিম গ্রহণ করে এবং একটি `BufPool` শেয়ার করতে পারে.

কার্নেল অফলোড চালু করতে, প্রথমে কী এক্সট্রাকশন চালু করুন, তারপর Linux বিল্ডে `ktls` ফিচার সক্রিয় করুন:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls কনফিগারেশনে `alpn_protocols` সেট করার পর, হ্যান্ডশে সম্পন্ন হলেই নেগোসিয়েশন ফলাফল জানতে পারা যায়:

```rust
let proto = tls.alpn_protocol();
```

## রিড-রাইট স্প্লিটিং

হ্যান্ডশে সম্পন্ন হলে `TlsStream` দুই অংশে ভাগ করা যায়, যাতে রিড ও রাইট স্বাধীনভাবে এগোতে পারে:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` শুধু একটি `FnOnce(S) -> (R, W)` গ্রহণ করে, তাই TLS লেভেল কোনো নির্দিষ্ট সকেট টাইপের উপর নির্ভরশীল নয়; যেকোনো ক্লোজার যা ট্রান্সপোর্ট স্প্লিট করতে পারে তা কাজ করবে.

দুই অংশ TLS স্টেট ও দুই ডিরেকশনের সিঙ্গেল-কোর গেট শেয়ার করে: চিফারটেক্সট পড়ে শুধু রিড গেট দখল করে, রেকর্ড পাঠিয়ে শুধু রাইট গেট দখল করে, এক প্রান্ত নেটওয়ার্কের জন্য অপেক্ষা করলে অন্য প্রান্ত পাঠাতে পারে। প্রতিটি অংশে `is_ktls_offloaded`, `user_tls_size` ও `alpn_protocol` রয়েছে। স্প্লিটের পর ALPN একটি বাইট ক্যাশে থেকে উত্তর দেয়; `h2`, `http/1.1`-এর বাইরের প্রোটোকল শুধু স্প্লিটের আগে `TlsStream` রিপোর্ট করে.

নিচের সম্পূর্ণ রানযোগ্য উদাহরণ `examples/tls_echo.rs`-এর সাথে মিলে যায়:

```rust
//! Echoes one payload through a TLS listener and a TLS client.
//!
//! The program runs on the deterministic in-memory backend: the certificate is
//! generated in-process, both handshakes are polled by the single-core
//! executor, and the printed payload length is identical on every platform.

#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{error::Error, io, net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, DriverCfg};
use rcgen::{CertifiedKey, generate_simple_self_signed};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};

/// Server name the self-signed certificate carries.
const SERVER_NAME: &str = "localhost";

/// Bytes the client sends and expects back.
const PAYLOAD_LEN: usize = 64 * 1024;

/// Builds the client and server configurations of one self-signed certificate.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let CertifiedKey { cert, signing_key } =
    generate_simple_self_signed(vec![SERVER_NAME.to_string()]).expect("self-signed certificate");
  let cert_der: CertificateDer<'static> = cert.der().clone();
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(signing_key.serialize_der()));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder()
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder()
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let connector = TlsConnector::new(client_cfg);
  let acceptor = TlsAcceptor::new(server_cfg);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // The server accepts one connection, reads one payload and echoes it back.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // The client closes first; the echo stays readable until then.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, io::Error>(PAYLOAD_LEN)
    });

    let bound = TcpSock::new_v4(core).set_nodelay(true);
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // The close notification of the client ends the server read, and the
    // server answers with its own before the transport is closed.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), io::Error>(())
  })?;
  Ok(())
}
```
