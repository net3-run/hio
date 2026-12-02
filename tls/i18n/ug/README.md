[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio نىڭ TLS قەۋىتى. بۇ [rustls](https://docs.rs/rustls) نىڭ بۇفرسىز ھالىت ماسىنى بىۋاسىتە ھەرىكەتلەندۈرىدۇ، ھەر قانداق `AsyncReadRent + AsyncWriteRent` ئېقىمى ئۈستىدە ئىجرا قىلىنىپ، ھەر بىر ئۇلىنىش ئۈچۈن 16 KB قوبۇل-يەتكۈزۈش بۇفرى مۇقىم ساقلىۋېلىنمايدۇ.

شىفىرلەنگەن مەتن بىر بۇفر پولى بلىكىگە ئوقۇلۇپ، ئورنىدا rustls بىلەن بىر تەرەپ قىلىنىدۇ، دېكرىپت قىلىنغان ئاق مەتنཐད་ཀར་饵لەتكۈچىنىڭ بۇفرىغا يېزىلىدۇ؛ بلىك ئىشلىتىلىپ بىتكەندە فور پولغا قايتۇرۇلىدۇ. بوشنى ساقلاپ تۇرىدىغان ئۇلىنىشلار ھېچ قانداق بۇفر بلىكىنى 차지مايدۇ، ئىشلەتكۈچى ھالىتىدىكى ھالىت ماسى تەخمىنەن 1.2 KB.

Linux  سىستېمىسىدا `ktls` ئالاھىدىلىكى قوزغالغاندىن كېيىن، قول بەشىش تاماملانغاندىلا قوبۇل-يەتكۈزۈش ئاچقۇچلىرى كېرنېلغا تاپشۇرىلىدۇ: خاتىرى مۇداپىئەسى سوكتىڭغا يۆتكىلىپ، ئىشلەتكۈچى ھالىتىدىكى TLS خاتىرىسى 0 گە تۆۋەنلىتىلىدۇ، `send_file` قاتارلىق نۆل كوپىيە يەتكۈزگۈچىلەر شىفىرلانغان ئۇلىنىشلارغا بىۋاسىتە ئىشلىتىلەلەيدۇ.

## ئاساسىي ئالاھىدىلىكلەر

- بۇفرسىز ھالىت ماسى: ئۇلىنىش پەقەت rustls نىڭ ھالىتى بىلەن ئاچقۇچ جەدۋىلىنى ساقلاپ، ئۆسۈشچان خاتىرە قوش بۇفرى قالدۇرمايدۇ.
- بوشتىن نۆل ئىگىلەش: شىفىرلەنگەن كۆزنەك (`rx_buf`) ۋە ۋاقتىنچە ساقلانغان ئاق مەتن (`PlainBuf`) مۇستەقىل ئېھتىياجىغا ئاساسەن تەلەپ قىلىنغان ئىككى بلىك بولۇپ، ھەر بىرى بوشىتىپ تىكلەنگەندە ياكى بوش ھالەتتە تۇرغاندا فور `BufPool` غا قايتۇرۇلۇپ، `live_block_cnt` 0 گە قايتىدۇ؛ شىفىرلەنگەن كۆزنەك 4 KB دىن باشلاپ ئېھتىياجقا ئاساسەن ئۆسىدۇ.
- خاتىرە دەرىجىدىكى ئېقىملىق ئوقۇش-يېزىش: بىر قېتىملىق ئوقۇش-يېزىش بىر خاتىرەنى بىر تەرەپ قىلىنىپ، چوڭ بۇفر ئاپتوماتىك بۆلۈنۈپ، كىچىك بۇفردىكى قالدۇق ئاق مەتن كېيىنكى قېتىم ئوقۇشقا ۋاقتىنچە ساقلىنىدۇ.
- ساپ يېرىم تاقاش: ئىشلەتكۈچى ھالىتىدىكى `shutdown` ئالدى بىلەن `close_notify` نى تارقىتىپ، ئاندىن تۆۋەن قەۋەتتىكى يېزىش يۆنىلىشىنى تاقايدۇ؛ قارشى تەرەپ تاقالغاندىن كېيىن ئوقۇش 0 نى قايتۇرىدۇ، قىسقارتىلسا `UnexpectedEof` خاتالىقى دوكلات قىلىنىدۇ.
- كېرنېلغا يۆتكەش: `ktls` ئالاھىدىلىكى ئاستىدا كېرنېل `tls` مودۇلىنى ئاپتوماتىك بايقاپ، قول بەشىش تاماملانغان ۋە قالدۇق سانلىق مەلۇمات يوق شارائىتتا كېرنېلغا يۆتكىلىدۇ؛ كېرنېل قوللىمىسا، ئىشلەتكۈچى ھالىتىدە توچۇقسىز قېلىپ قالىدۇ.
- شەپپەل ھەرىكەتلەندۈرۈش: `TlsStream` `AsDriverSock` نى قايتۇرۇپ يەتكۈزۈپ، `hio_fs::send_file`直接 TLS ئېقىمى ئۈستىگە يېزىلىدۇ.
- ALPN ماسلىشىش: `alpn_protocol` قول بەشىشتە تاللانغان قوللىنىش پروتوكولىنى قايتۇرىدۇ؛ `h2` بىلەن `http/1.1` بىر بېيت بەلگىسىدە ساقلىنىپ، كېرنېلغا يۆتكىلگەندىن كېيىنمۇ ئوقۇلىدۇ.
- تولۇق ئىككى تەرەپلىمىلىك بۆلۈش: `into_split_with` تېلېفون قىلغۇچى تەمىنلىگەن ئېمىس تۈپرىك بويىچە ئۇلىنىشنى ئوقۇش-يېزىش ئىككى يېرىمغا بۆلۈنۈپ، ئىككى تەرەپ بىر خىل TLS ھالىتىنى ئورتاقلىشىپ، ھەر بىر يۆنىلىشتە بىر يادرولۇق قۇلۇپ بولۇپ، ئوقۇش بىلەن يېزىشنى بىر ۋاقىتتا ئىلگىرىلەتكىلى بولىدۇ.

## كېرنېلغا يۆتكەلگەندىن كېيىنكى سېمىتىكا

خاتىرە مۇداپىئەسى كېرنېلغا يۆتكەلگەندىن كېيىن، ئىشلەتكۈچى ھالىتى ھېچ قانداق TLS خاتىرىسىنى تەھلىل قىلمايدىغان بولۇپ، بۇنىڭ بىلەن ئۈچ جايدا پەرق بارلىققا كېلىدۇ:

- ئەگەر يەتكۈزۈش `TLS_GET_RECORD_TYPE` كونترول ئۇچۇرى (`recvmsg` cmsg) نى قوللىمىسا، قول بەشىشتىن كېيىنكى كونترول خاتىرىلىرى (مەسىلەن TLS 1.3 نىڭ `NewSessionTicket`، `close_notify`) كېرنېلنىڭ ئوقۇشىنى `EIO` نامىدا مەغلۇپ قىلىپ، ئاق مەتن سۈپىتىدە قايتۇرمايدۇ. يۆتكەلگەندىن كېيىنكى سېرۋېر تەرەپتە، ئەگەر قارشى تەرەپ ئاددىي `recv`/`read` ئارقىلىق ئوقۇسا، `send_tls13_tickets = 0` بېكىتىش كېرەك.
- كېرنېل `close_notify` نى تەشەببۇسكارلىق بىلەن تارقىتىپ بېرەلمەيدىغان بولۇپ، يۆتكەلگەندىن كېيىنكى `shutdown` پەقەت TCP يېرىم تاقاشنىلا ئىجرا قىلىدۇ.
- KeyUpdate ۋە سەسسىون چېكى كەشسى ئىشلەتكۈچى ھالىتىدىكى ھالىت ماسى بىلەن بىرلىكتە بوشىتىلىپ، يۆتكەلگەندىن كېيىن داۋاملاشتۇرۇلمايدۇ.

## مودۇل قۇرۇلمىسى

- `src/stream.rs`: `TlsConnector`، `TlsAcceptor`، `TlsStream`، `TlsReadHalf`، `TlsWriteHalf`، `TlsIo`، `SecretExtract` ۋە ھالىت ماسى ھەرىكەتلەندۈرگۈچىسى.
- `src/ktls.rs`: ئاقار مەلۇمات ئاچقۇچىنى `KtlsKey` غا ئايلاندۇرىدىغان ساپ Rust ئايلاندۇرۇش، شۇنداقلا Linux كېرنېل `tls` نىڭ يۇقىرى قاتلام پروتوكولىنى بايقاش.
- `src/error.rs`: `TlsError` ۋە `io::Error` غا قارىتىلغان ئەگمە.
- `examples/tls_echo.rs`: قول بەشىش، قايتۇرۇش ۋە تاقاشنى تولۇق كۆرسىتىش.

## ئىشلىتىش

مۇقىم تەرەپ `TlsConnector::connect` نى، سېرۋېر تەرەپ `TlsAcceptor::accept` نى ئىشلىتىدۇ. ھەر ئىككىلىسى `TlsIo` نى ئەمەلگە ئاشۇرغان ھەر قانداق ئېقىمنى قوبۇل قىلىپ، بىر خىل `BufPool` نى ئورتاقلاشتۇرالايدۇ.

كېرنېلغا يۆتكەشنى قوزغاش ئۈچۈن، ئالدى بىلەن ئاچقۇچ ئېلىشنى ئېچىپ، ئاندىن Linux قۇرۇلۇشىدا `ktls` ئالاھىدىلىكىنى قوزغىتىش كېرەك:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls سەپلىمىسىگە `alpn_protocols` نى بەلگىلەگەندىن كېيىن، قول بەشىش تاماملانغاندا ماسلىشىش نەتىجىسىنى سورىغىلى بولىدۇ:

```rust
let proto = tls.alpn_protocol();
```

## ئوقۇش-يېزىشنى بۆلۈش

قول بەشىش تاماملانغاندىن كېيىن `TlsStream` نى ئىككى يېرىمغا بۆلۈپ، ئوقۇش ۋە يېزىشنى ئايرىم ئىلگىرىلەتكىلى بولىدۇ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` پەقەت بىر `FnOnce(S) -> (R, W)` نى قوبۇل قىلىدىغان بولغاچقا، TLS قەۋىتى مۇلۇم سوكتى تىپىغا تايانمايدۇ، يەتكۈزۈشنى بۆلۈشكە بولىدىغان ھەر قانداق ئېمىس تۈپرىك نورمال ئىشلىتىلىدۇ.

ئىككى يېرىم TLS ھالىتى ۋە ئىككى يۆنىلىشتىكى يەككە يادرولۇق قۇلۇپنى ئورتاقلىشىدۇ: شىفىرلەنگەن مەتننى ئوقۇش پەقەت ئوقۇش قۇلۇپىنى، خاتىرە يەتكۈزۈش پەقەت يېزىش قۇلۇپىنى ئىگىلەيدۇ، بىر تەرەپ تورنى كۈتىۋاتقاندا قارشى تەرەپ يەنىلا يەتكۈزەلەيدۇ. ھەر بىر يېرىم `is_ktls_offloaded`، `user_tls_size` ۋە `alpn_protocol` نى تەمىنلەيدۇ. بۆلۈنگەندىن كېيىنكى ALPN بىر بېيت بۇفرى ئارقىلىق جاۋاب بېرىلىدۇ، `h2`، `http/1.1` دىن باشقا پروتوكوللار پەقەت بۆلۈشتىن بۇرۇن `TlsStream` تەرىپىدىن دوكلات قىلىنىدۇ.

تۆۋەندىكى تولۇق ئىجرا قىلىشقا بولىدىغان مىسال `examples/tls_echo.rs` غا ماس كېلىدۇ:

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
