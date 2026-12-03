[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio को TLS तह। यो सिधै [rustls](https://docs.rs/rustls) को बफररहित state machine चलाउँछ, जुन कुनै पनि `AsyncReadRent + AsyncWriteRent` stream मा चल्छ, अब प्रत्येक connection को लागि निबाध 16 KB पठाउने-पढ्ने buffer राख्दैन।

Ciphertext एउटा buffer-pool block मा पढिएपछि in-place rustls लाई दिइन्छ, decrypt भएको plaintext सिधै caller को buffer मा लेखिन्छ; block एकपटक सकिएपछि तुरुन्तै pool मा फिर्ता जान्छ। विश्राममा रहेका keep-alive connection ले कुनै पनि buffer block प्रयोग गर्दैनन्, user-mode state machine लगभग 1.2 KB हुन्छ।

Linux मा `ktls` feature चालु गर्दा, handshake पूरा भएपछि नै send/receive keys kernel मा दिइन्छ: record protection socket मा सर्छ, user-mode TLS memory 0 मा झर्छ, `send_file` जस्ता zero-copy sender हरूले encrypted connection मा सिधै काम गर्न सक्छन्।

## मूल विशेषताहरू

- बफररहित state machine: connection ले rustls को state र key schedule मात्र राख्छ, growth-योग्य record double-buffer छैन।
- विश्राममा शून्य प्रयोग: ciphertext window (`rx_buf`) र staged plaintext (`PlainBuf`) दुई स्वतन्त्र on-demand block हुन्, प्रत्येक drain वा विश्राममा गइएपछि तुरुन्तै `BufPool` मा फिर्ता हुन्छन्, `live_block_cnt` 0 मा फर्कन्छ; ciphertext window 4 KB बाट on-demand बढ्छ।
- Record-level streaming read/write: एकपटक read/write ले एक record प्रक्रिया गर्छ, ठूला buffer स्वतः खण्डित हुन्छन्, सानो buffer को बाँकी plaintext अर्को read मा staged हुन्छ।
- साफ half-close: user-mode path को `shutdown` ले पहिले `close_notify` पठाएर त्यसपछि bottom-layer write direction बन्द गर्छ; peer बन्द भएपछि read ले 0 return गर्छ, truncation भए `UnexpectedEof` report हुन्छ।
- Kernel offload: `ktls` feature मा kernel `tls` module स्वतः detect हुन्छ, handshake पूरा भई बाँकी data नभएको बेला kernel मा switch हुन्छ; kernel support नभए seamless रूपमा user-mode मा नै रहन्छ।
- Passthrough driver: `TlsStream` ले `AsDriverSock` forward गर्छ, `hio_fs::send_file` ले TLS stream मा सिधै write गर्न सक्छ।
- ALPN negotiation: `alpn_protocol` ले handshake मा छनौट भएको application protocol return गर्छ; `h2` र `http/1.1` एक byte flag मा store हुन्छन्, kernel offload पछि पनि read गर्न सकिन्छ।
- Full-duplex split: `into_split_with` ले caller द्वारा दिइएको closure अनुसार connection लाई read/write दुई आधा भागमा बाँड्छ, दुई तिर समान TLS state साझा हुन्छ, प्रत्येक direction मा एक spinlock, read र write एकसाथ अगाडि बढ्न सक्छन्।

## Kernel offload पछिका semantics

Record protection kernel मा दिइएपछि, user-mode ले कहिल्यै TLS record parse गर्दैन, जसबाट तीन भिन्नता उत्पन्न हुन्छन्:

- यदि transport ले `TLS_GET_RECORD_TYPE` control message (`recvmsg` cmsg) support गर्दैन भने, handshake पछिका control record (जस्तै TLS 1.3 `NewSessionTicket`, `close_notify`) ले kernel read `EIO` बाट fail हुन्छ, plaintext रूपमा return हुँदैन। offload भएको server मा peer ले साधारण `recv`/`read` ले पढ्दा, `send_tls13_tickets = 0` set गर्नुपर्छ।
- Kernel ले स्वतः `close_notify` पठाउन सक्दैन, offload पछिको `shutdown` ले TCP half-close मात्र गर्छ।
- KeyUpdate र session ticket cache user-mode state machine सँगै release हुन्छन्, offload पछि maintain गरिँदैन।

## Module संरचना

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` र state machine driver।
- `src/ktls.rs`: traffic keys को `KtlsKey` मा pure Rust conversion, र Linux kernel `tls` upper-layer protocol probe।
- `src/error.rs`: `TlsError` र `io::Error` मा mapping।
- `examples/tls_echo.rs`: handshake, echo र shutdown को पूर्ण demonstration।

## प्रयोग

Client ले `TlsConnector::connect` प्रयोग गर्छ, server ले `TlsAcceptor::accept` प्रयोग गर्छ। दुवैले `TlsIo` implement गर्ने कुनै पनि stream ग्रहण गर्छन्, र समान `BufPool` साझा गर्न सक्छन्।

Kernel offload चालु गर्न, पहिले key extraction खोल्नुपर्छ, त्यसपछि Linux build मा `ktls` feature चालु गर्नुपर्छ:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls config मा `alpn_protocols` set गरेपछि, handshake सकिनासाथ negotiated result query गर्न सकिन्छ:

```rust
let proto = tls.alpn_protocol();
```

## Read/write split

Handshake पूरा भएपछि `TlsStream` लाई दुई आधा भागमा split गर्न सकिन्छ, read र write ले आफ्नै गतिमा अगाडि बढ्न सक्छन्:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ले एक मात्र `FnOnce(S) -> (R, W)` ग्रहण गर्छ, त्यसैले TLS layer ले कुनै specific socket type मा depend गर्दैन, transport split गर्न सक्ने कुनै पनि closure हुन्छ।

दुई आधा भागमा TLS state र दुई direction को spinlock साझा हुन्छ: ciphertext read ले read lock मात्र occupy गर्छ, record send ले write lock मात्र occupy गर्छ, एक side network मा wait गर्दा अर्को side ले send गर्न सक्छ। प्रत्येक आधा भागले `is_ktls_offloaded`, `user_tls_size`, र `alpn_protocol` supply गर्छ। Split पछिको ALPN एक byte cache ले answer गर्छ, `h2` र `http/1.1` बाका protocol split अघि मात्र `TlsStream` ले report गर्छ।

तलको पूर्ण चलाउन सकिने example `examples/tls_echo.rs` सँग मेल खान्छ:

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
