[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

ڕوویەکی TLS-ی hio. ئەو هەڵگیرساندنی ڕاستەوخۆی ماشینەی دۆخی بێ بۆفری [rustls](https://docs.rs/rustls) هەیە، لەسەر هەر ڕووی `AsyncReadRent + AsyncWriteRent` دەڕوات، و ئێدی بۆ هەر پەیوەندییەک بۆفی 16 KB-ی ناردن/وەرگرتن بە ڕێگەیی بەردەوام نەدەستێنرێنێتەوە.

گۆڕاوە دوای وەرگرتن بۆ بەشێک لە دەستەی بۆفر، بە ڕاستی دەنێردرێتە rustls بۆ پڕۆسێسکردن؛ دەقە ڕوونەکان بە ڕاستی نووسدراون بۆ بۆفری بانگهێڵکەر؛ بەمەنەوە بەشەکە تێچوو، بەخێرایی بۆ دەستە بگەڕێنرێتەوە. پەیوەندییەکانی keep-alive کاتێک بەردەستن هیچ بەشێکی بۆفر نییە، ماشینەی دۆخی دۆخی بارەمەند نەزیکەی 1.2 KB-ە.

کاتێک تایبەتمەندی `ktls` لەسەر Linux کرایەوە، بەمەنەوە هەڵپەردان تەواو بوو، کلیلەکانی ناردن/وەرگرتن دەنێردرێنە ناوەڕاست: پاراستنی تۆمار دەبێتە ناو سوکیس، بیرەوەری TLS-ی دۆخی بارەمەند دەبێتە 0، و `send_file` و ئەلەکی ناردنی بێ کۆپی ڕاستەوخۆ دەکرێن بۆ پەیوەندی گۆڕاوە.

## تایبەتمەندی سەرەکی

- ماشینەی دۆخی بێ بۆفر: پەیوەندی تەنها دۆخ و خەڵاتی کلیلی rustls هەڵدەگرێت، هیچ بۆفر دوو لایەنی تۆمارە کە گەشە بکات نییە.
- بەردەستیی بێ ئاوەدانی: پەنجەرەی گۆڕاو (`rx_buf`) و دەقە ڕوونەکەی گۆڕاوە (`PlainBuf`) دوو بەشی سەربەخۆن بە درەختی پێویست، کاتێک هەریەکە بەتاڵ بێت یان بەردەست بێت، بەخێرایی بۆ `BufPool` بگەڕێنرێنەوە، `live_block_cnt` دەگەڕێتەوە بۆ 0؛ پەنجەرەی گۆڕاو لە 4 KBەوە بە پێی پێویست گەشە دەکات.
- خوێندن/نووسینی ڕەوتی تۆمار: هەر خوێندن/نووسینێک تۆمارێک دەکا، بۆفرە گەورەکان بە خۆکارانە جیا دەکرێنەوە، باوەشی دەقە ڕوونە بچووکەکان بۆ خوێندنی داهاتووی دەپەڕێنن.
- نیوەداخستنە ڕەوان: `shutdown` لە ڕێڕەوەی دۆخی بارەمەند سەرەتا `close_notify` دەنێرێت، پاشان ڕووی ناردن لە خوارەوە دادەخات؛ دوای داخستنی لایەنی تر، خوێندن 0 دەگەڕێنێتەوە، و کورتبوونەوە دەبێتە `UnexpectedEof`.
- هەڵبەشێنان بۆ ناوەڕاست: لە ژێر تایبەتمەندی `ktls`، بە خۆکارانە ماoduڵی `tls` لە ناوەڕاستدا دۆزرایەوە، کاتێک هەڵپەردان تەواو بوو و هیچ داتایەکی دەرماوە نییە، بۆ ناوەڕاست دەگۆڕدرێت؛ ئەگەر ناوەڕاست پشتیوانی نەکات، بە شێوازێکی ڕووانە لە دۆخی بارەمەند دەمێنێتەوە.
- ڕەوتی ڕاستەوخۆ: `TlsStream` `AsDriverSock` گواشتەوە دەکات، `hio_fs::send_file` دەکرێت ڕاستەوخۆ لەسەر ڕووی TLS بنووسرێت.
- هاوکاڵی ALPN: `alpn_protocol` پرۆتۆکۆڵی بەرنامەی کە هەڵپەردان هەڵیبیستەوە دەگەڕێنێتەوە؛ `h2` و `http/1.1` لە ڕووی یەکبایتی نیشانەدا دەستێنرێنن، هەتا دوای هەڵبەشێنان بۆ ناوەڕاستەوە دەکرێن بخوێنرێنەوە.
- جیاکردنەوەی فۆڵ داپڵکس: `into_split_with` بە پێی ڕووی کە بانگهێڵکەر دایناوێت، پەیوەندییەکە جیا دەکاتەوە بۆ ڕووی خوێندن و ڕووی نووسین، هەردوو لایەن هەمان دۆخی TLS بە هاوبەشی دەکەن، هەر ڕوویەک یەک قافلی سەربەخۆ هەیە، خوێندن و نووسین دەکرێت لە یەک کاتدا پێشکەوتن.

## واتای هەڵبەشێنان بۆ ناوەڕاست

پاراستنی تۆمار کە ناوەڕاستی بۆ بڵێیەوە، دۆخی بارەمەند ئێدی هیچ تۆمارێکی TLS نەهەڵدەگرێتەوە، لەوانە سێ جیاوازی:

- ئەگەر ڕووی پشتیوانی نامەی کۆنتڕۆڵی `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg) نەکات، تۆمارە کۆنتڕۆڵییەکانی دوای هەڵپەردان (وەک `NewSessionTicket`-ی TLS 1.3، `close_notify`) ناوەڕاست دەکەن کە خوێندن بە `EIO` شکێت، وەک دەقە ڕوونە نەگەڕێنرێتەوە. ڕووی ناوکارەکان کە هەڵبەشێنن کە لایەنی تر بە `recv`/`read` بخوێنێتەوە، دەبێت `send_tls13_tickets = 0` دابنێن.
- ناوەڕاست ناتوانێت ڕاستەوخۆ `close_notify` بنێرێت، `shutdown` دوای هەڵبەشێنان تەنها نیوەداخستنی TCP دەکات.
- KeyUpdate و کاشێی تیکسیتی سێشەن لەگەڵ ماشینەی دۆخی دۆخی بارەمەند یەکتر دەکرێنەوە، دوای هەڵبەشێنان ئێدی پشتیوانی ناکان.

## دارایی ماoduڵ

- `src/stream.rs`: `TlsConnector`، `TlsAcceptor`، `TlsStream`، `TlsReadHalf`، `TlsWriteHalf`، `TlsIo`، `SecretExtract` و هەڵگیرساندنی ماشینەی دۆخ.
- `src/ktls.rs`: گۆڕینەوەی ڕاستەوخۆی Rust لە کلیلی ڕوویەوە بۆ `KtlsKey`، و دۆزینەوەی پرۆتۆکۆڵی سەرەوەی `tls` لە ناوەڕاستی Linux.
- `src/error.rs`: `TlsError` و گۆڕینەوە بۆ `io::Error`.
- `examples/tls_echo.rs`: پیشاندنی تەواوی هەڵپەردان، وەڵامدانەوە و داخستن.

## بەکارهێنان

ڕووی بەکارهێنەر `TlsConnector::connect` بەکار دێنێت، ڕووی ناوکار `TlsAcceptor::accept` بەکار دێنێت. هەردووکیان هەر ڕوویەک وەردەگرێن کە `TlsIo` جێبەجێ دەکات، و دەکرێت هەمان `BufPool` بە هاوبەشی بکەن.

بۆ چالاککردنی هەڵبەشێنان بۆ ناوەڕاست، سەرەتا کێشکردنی کلیل بکە، پاشان لە دروستکردنی Linux-دا تایبەتمەندی `ktls` چالاک بکە:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

دوای دابەزاندنی `alpn_protocols` لە ڕێکخستنی rustls، دوای تەواوبوونی هەڵپەردان دەکرێت ئەنجامی هاوکاڵی بپرسێن:

```rust
let proto = tls.alpn_protocol();
```

## جیاکردنەوەی خوێندن و نووسین

دوای تەواوبوونی هەڵپەردان، دەکرێت `TlsStream` بۆ دوو بەش جیا بکەنەوە، بۆ ئەوەی خوێندن و نووسین هەر یەک بە ڕێگەیی خۆی بڕوات:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` تەنها یەک `FnOnce(S) -> (R, W)` وەردەگرێت، بۆیە ڕووی TLS هیچ پەیوەندییەکی تایبەت بە جۆری سوکیس نییە، هەر ڕوویەک کە ڕاستەوخۆ ڕاستەوخۆ بکرێت دەکرێت.

هەردوو بەش دۆخی TLS و هەردوو ڕووی قافلی سەربەخۆ بە هاوبەشی دەکەن: خوێندنی گۆڕاوە تەنها قافلی خوێندن دەگرێت، ناردنی تۆمار تەنها قافلی نووسین دەگرێت، کاتێک یەکە لە خۆڕاوەی تۆڕەوە دەچێت، ئەوی تر دەکرێت بنێرێتەوە. هەر بەشەک `is_ktls_offloaded`، `user_tls_size` و `alpn_protocol` بەخۆی دەداتەوە. ALPN-ی دوای جیاکردنەوە بە کاشێی یەکبایت وەڵامی دەدۆتەوە، پرۆتۆکۆڵەکانی دەرەوەی `h2` و `http/1.1` تەنها پێش جیاکردنەوە لەلایەن `TlsStream`ەوە ڕاپۆرت دەکرێن.

نموونەی تەواوی ڕاکرانی خوارەوە دەبێتە `examples/tls_echo.rs`:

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
