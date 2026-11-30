[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio का TLS लेयर। यह [rustls](https://docs.rs/rustls) की बिना-बफ़र स्टेट मशीन को सीधे चलाता है, जो किसी भी `AsyncReadRent + AsyncWriteRent` स्ट्रीम पर चलती है, और अब हर कनेक्शन के लिए 16 KB की स्थायी इन/आउट बफ़र नहीं रखता।

सिफ्रेटेड डेटा को एक बफ़र पूल ब्लॉक में पढ़ने के बाद उसे जगह पर rustls को सौंपा जाता है; डीक्रिप्टेड प्लेनटेक्स्ट को कॉलर की बफ़र में सीधे लिखा जाता है; ब्लॉक जैसे ही खाली होता है तुरंत पूल में वापस कर दिया जाता है। आइडल क़ीप-अलिव कनेक्शन किसी भी बफ़र ब्लॉक का उपयोग नहीं करते, यूजर-स्पेस स्टेट मशीन लगभग 1.2 KB होती है।

Linux पर `ktls` फीचर चालू करने के बाद, हैंडशेक पूरा होते ही इन/आउट कीज़ को कर्नल को सौंप दिया जाता है: रिकॉर्ड प्रोटेक्शन सोकेट में शामिल हो जाती है, यूजर-स्पेस TLS मेमोरी 0 हो जाती है, `send_file` जैसे ज़ीरो-कॉपी सेंडर सीधे एन्क्रिप्टेड कनेक्शन पर काम कर सकते हैं।

## मूल फीचर्स

- बिना-बफ़र स्टेट मशीन: कनेक्शन केवल rustls की स्थिति और कीज़ तालिका रखता है, बढ़ने योग्य रिकॉर्ड डूबल-बफ़र नहीं होता।
- आइडल ज़ीरो उपयोग: सिफ्रेटेड विंडो (`rx_buf`) और ट्रांसपॉज़ प्लेनटेक्स्ट (`PlainBuf`) दो स्वतंत्र ऑन-डिमांड ब्लॉक हैं, प्रत्येक खाली होने या आइडल होने पर तुरंत `BufPool` में वापस कर दिए जाते हैं, `live_block_cnt` 0 पर लौट जाता है; सिफ्रेटेड विंडो 4 KB से शुरू होकर ऑन-डिमांड बढ़ती है।
- रिकॉर्ड-लेवल स्ट्रीमिंग रीड/राइट: एक रीड/राइट में एक रिकॉर्ड प्रोसेस होता है, बड़ी बफ़र अपने-आप चिड़ी जाती हैं, छोटी बफ़र का शेष प्लेनटेक्स्ट अगली रीड के लिए ट्रांसपॉज़ हो जाता है।
- साफ़ हॉफ़-क़्लोज़: यूजर-स्पेस पाथ की `shutdown` पहले `close_notify` भेजती है फिर बेसलाइन राइट दिशा बंद करती है; काउंटरपार्टी बंद होने पर रीड 0 लौटता है, ट्रंकेशन पर `UnexpectedEof` रिपोर्ट होती है।
- कर्नल ऑफ़लॉड: `ktls` फीचर के तहत कर्नल का `tls` मॉड्यूल ऑटो-डिटेक्ट होता है, हैंडशेक पूरा होकर शेष डेटा न होने पर कर्नल में स्विच होता है; कर्नल सपोर्ट न करे तो बिना किसी ब्रेक के यूजर-स्पेस में रहता है।
- ट्रांसपॉरेंट ड्राइवर: `TlsStream` `AsDriverSock` फॉरवर्ड करता है, `hio_fs::send_file` सीधे TLS स्ट्रीम पर लिख सकता है।
- ALPN नेगोशिएशन: `alpn_protocol` हैंडशेक में चुना गया ऐप प्रोटोकॉल लौटाना है; `h2` और `http/1.1` एक बाइट मार्कर में स्टोर होते हैं, कर्नल ऑफ़लॉड के बाद भी पढ़े जा सकते हैं।
- फ़ुल-डुप्लेक्स स्प्लिट: `into_split_with` कॉलर द्वारा प्रदान किए गए क्लोज़र से कनेक्शन को रीड/राइट आधे में बाँटता है, दोनों पक्ष एक ही TLS स्थिति साझा करते हैं, हर दिशा में एक सिंगल-कोर गेट, रीड और राइट एक साथ आगे बढ़ सकते हैं।

## कर्नल ऑफ़लॉड के बाद की सेंमैनटिक्स

रिकॉर्ड प्रोटेक्शन कर्नल को सौंपने के बाद, यूजर-स्पेस कोई भी TLS रिकॉर्ड पार्स नहीं करता, जिनसे तीन अंतर उत्पन्न होते हैं:

- यदि ट्रांसपोर्ट `TLS_GET_RECORD_TYPE` कंट्रोल मैसेज (`recvmsg` cmsg) का सपोर्ट नहीं करता, तो हैंडशेक के बाद के कंट्रोल रिकॉर्ड (जैसे TLS 1.3 `NewSessionTicket`, `close_notify`) कर्नल रीड को `EIO` से फेल कर देंगे, प्लेनटेक्स्ट के रूप में लौटने के बजाय। ऑफ़लॉडेड सर्वर में यदि काउंटरपार्टी साधारण `recv`/`read` से पढ़ता है, तो `send_tls13_tickets = 0` सेट करना चाहिए।
- कर्नल स्वयं `close_notify` भेज नहीं सकता, ऑफ़लॉडेड `shutdown` केवल TCP हॉफ़-क़्लोज़ करता है।
- KeyUpdate और सेशन टिकट कैश यूजर-स्पेस स्टेट मशीन के साथ ही रिलीज़ हो जाते हैं, ऑफ़लॉड के बाद उनका रखरखाव नहीं होता।

## मॉड्यूल संरचना

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` और स्टेट मशीन ड्राइवर।
- `src/ktls.rs`: ट्रैफ़िक कीज़ से `KtlsKey` की शुद्ध Rust कन्वर्ज़न, और Linux कर्नल `tls` अपर-लेयर प्रोटोकॉल डिटेक्शन।
- `src/error.rs`: `TlsError` और `io::Error` की मैपिंग।
- `examples/tls_echo.rs`: हैंडशेक, इको और क्लोज़ का पूरा डेमो।

## उपयोग

क्लाइंट `TlsConnector::connect` का उपयोग करता है, सर्वर `TlsAcceptor::accept` का। दोनों किसी भी `TlsIo` इम्प्लीमेंटिंग स्ट्रीम को स्वीकार करते हैं, और एक ही `BufPool` साझा कर सकते हैं।

कर्नल ऑफ़लॉड चालू करने के लिए, पहले की एक्सट्रैक्शन खोलें, फिर Linux बिल्ड में `ktls` फीचर चालू करें:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls कॉन्फ़िग में `alpn_protocols` सेट करने के बाद, हैंडशेक समाप्त होते ही नेगोशिएटेड रिजल्ट पूछा जा सकता है:

```rust
let proto = tls.alpn_protocol();
```

## रीड/राइट स्प्लिट

हैंडशेक पूरा होने के बाद `TlsStream` को दो आधे में बाँटा जा सकता है, ताकि रीड और राइट स्वतंत्र रूप से आगे बढ़ सकें:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` केवल एक `FnOnce(S) -> (R, W)` स्वीकार करता है, इसलिए TLS लेयर किसी विशेष सोकेट टाइप पर निर्भर नहीं है, कोई भी क्लोज़र जो ट्रांसपोर्ट को स्प्लिट कर सके काम करेगा।

दोनों आधे TLS स्थिति और दोनों दिशाओं के सिंगल-कोर गेट साझा करते हैं: सिफ्रेटेड डेटा पढ़ने में केवल रीड गेट लॉक होता है, रिकॉर्ड भेजने में केवल राइट गेट, एक सिरे नेटवर्क की प्रतीक्षा करता है तब दूसरा सिरा भेज सकता है। प्रत्येक आधा में `is_ktls_offloaded`, `user_tls_size` और `alpn_protocol` उपलब्ध हैं। स्प्लिट के बाद ALPN एक बाइट कैश से जवाब देता है, `h2`, `http/1.1` के अलावा अन्य प्रोटोकॉल केवल स्प्लिट से पहले `TlsStream` रिपोर्ट करता है।

निम्नलिखित पूरा चालू करने योग्य उदाहरण `examples/tls_echo.rs` से मेल खाता है:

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
