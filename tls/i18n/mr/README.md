[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio ची TLS पातळी. ती [rustls](https://docs.rs/rustls) च्या बफरहीन स्थितिकी मशीनला थेट चालवते आणि कोणत्याही `AsyncReadRent + AsyncWriteRent` प्रवाहावर चालते, प्रत्येक कनेक्शनसाठी 16 KB ग्रहण-पठन बफर टिकून ठेवण्याची गरज राहिली नाही.

छिफ़्टन एका बफर-पूल ब्लॉकमध्ये वाचून ठिकाणीच rustls ला निष्कासनासाठी दिली जाते; उद्घाटन झालेला मूळ मजकूर थेट कॉलर्स बफरमध्ये लिहिले जातो; ब्लॉक वापरून संपताच तो लगेच पूलमध्ये परतला जातो. निष्क्रिय कंटिन्ज्युटी कनेक्शन कोणताही बफर ब्लॉक घेत नाही, यूझर-स्टेट मशीन सुमारे 1.2 KB आहे.

Linux वर `ktls` वैशिष्ट्य सुरू केल्यानंतर, हँडशेक पूर्ण होताच ग्रहण-पठन किई कर्नेलना दिली जातात: रिकॉर्ड सुरक्षा सोकेटमध्ये ऱ्हावली, यूझर-स्टेट TLS मेमरी 0 वर आली, आणि `send_file` सारखे जिरा-कॉपी पठावणारे थेट एन्क्रिप्टेड कनेक्शनवर परिणाम करू शकतात.

## मुख्य वैशिष्ट्ये

- बफरहीन स्थितिकी मशीन: कनेक्शन फक्त rustls ची स्थिती आणि किई-तालिका राखते, वाढवता येणारी रिकॉर्ड ड्यूल-बफर नाही.
- निष्क्रिय वेळी शून्य वापर: छिफ़्टन विंडो (`rx_buf`) आणि आंतरिम मूळ मजकूर (`PlainBuf`) हे दोन स्वतंत्र आवश्यकतेनुसार विचारले जाणारे ब्लॉक आहेत, प्रत्येक शून्य किंवा निष्क्रिय झाल्यावर लगेच `BufPool` मध्ये परतले जाते, `live_block_cnt` 0 वर परत जातो; छिफ़्टन विंडो 4 KB पासून आवश्यकतेनुसार वाढते.
- रिकॉर्ड-स्तरीय प्रवाही वाचन-लेखन: एका वाचन-लेखनक्रियेत एक रिकॉर्ड प्रक्रिया होते, मोठे बफर आपोआप विभागले जातात, लहान बफरमधील शिल्लक मूळ मजकूर पुढील वाचनापर्यंत आंतरिम ठेवला जातो.
- स्वच्छ अर्ध-बंद: यूझर-स्टेट मार्गाचा `shutdown` आधी `close_notify` पाठवतो आणि मग मूल-स्तरातील लेखन दिशा बंद करतो; विरोधी टोकाचा बंद झाल्यानंतर वाचन 0 परत करते, कट झाल्यास `UnexpectedEof` अहवाल देते.
- कर्नेल ऑफ्लोड: `ktls` वैशिष्ट्याखाली कर्नेल `tls` मॉड्यूल आपोआप शोधले जाते, हँडशेक पूर्ण आणि शिल्लक डेटा नसल्यास कर्नेलवर बदल केले जाते; कर्नेलला सहाय्य नसेल तर सहज यूझर-स्टेटमध्येच राहिले जाते.
- पारदर्शक ड्राइव्हर: `TlsStream` हे `AsDriverSock` पुनर्निर्देशित करते, `hio_fs::send_file` थेट TLS प्रवाहावर लिहिऊ शकते.
- ALPN सौकळ: `alpn_protocol` हँडशेकने निवडलेला अ‍ॅप्लिकेशन प्रोटोकॉल परत करते; `h2` आणि `http/1.1` एका बायट चिन्हात साठवले जातात, कर्नेल ऑफ्लोडनंतरही ते वाचता येते.
- फुल-दुपलेक्स विभाजन: `into_split_with` कॉलराने दिलेल्या क्लोजरनुसार कनेक्शन वाचन आणि लेखन अशा दोन भागांत विभागते, दोन्ही बाजू एकाच TLS स्थितीचे सामंभागीत करतात, प्रत्येक दिशेसाठी एक सिंगल-कोर लॉक, वाचन आणि लेखन एकाच वेळी पुढे नेता येते.

## कर्नेल ऑफ्लोडनंतरची अर्थव्यत्ता

रिकॉर्ड सुरक्षा कर्नेलना दिल्यानंतर, यूझर-स्टेट आता कोणतेही TLS रिकॉर्ड वाचून न्याय करत नाही, यापासून तीन फरक निर्माण होतात:

- जर ट्रांसपोर्ट `TLS_GET_RECORD_TYPE` नियंत्रण संदेशास (`recvmsg` cmsg) सपोर्ट न करत असेल, तर हँडशेकनंतरचे नियंत्रण रिकॉर्ड (उदा. TLS 1.3 `NewSessionTicket`, `close_notify`) कर्नेल वाचन `EIO` मुळे अपयशी करे, मूळ मजकूर म्हणून परत नये. ऑफ्लोडनंतरचा सर्व्हर विरोधी टोकास सामान्य `recv`/`read` ने वाचतो असल्यास, `send_tls13_tickets = 0` सेट करावे.
- कर्नेल सक्रियरित्या `close_notify` पाठवू शकत नाही, ऑफ्लोडनंतरचा `shutdown` फक्त TCP अर्ध-बंद करतो.
- KeyUpdate आणि सेशन टिकट कॅश यूझर-स्टेट मशीनसोबत एकत्र मूक्त होते, ऑफ्लोडनंतर तीं तजवीज न ठेवली जाते.

## मॉड्यूल रचना

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` आणि स्थितिकी मशीन चालक.
- `src/ktls.rs`: ट्रैफिक किई ते `KtlsKey` मधील शुद्ध Rust रूपांतर, तसेच Linux कर्नेल `tls` वरच्या-स्तरातील प्रोटोकॉल शोध.
- `src/error.rs`: `TlsError` आणि `io::Error` मधील mapping.
- `examples/tls_echo.rs`: हँडशेक, इको आणि बंद करण्याचे संपूर्ण प्रदर्शन.

## वापर

क्लाईंट `TlsConnector::connect` वापरतो, सर्व्हर `TlsAcceptor::accept` वापरतो. दोन्ही कोणताही `TlsIo` अमल करणारा प्रवाह स्वीकारतात आणि एकच `BufPool` सामायिक करू शकतात.

कर्नेल ऑफ्लोड सुरू करण्यासाठी, आधी किई एक्सट्रॅक्शन सुरू करा, मग Linux बिल्डमध्ये `ktls` वैशिष्ट्य सुरू करा:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls सेटिंगमध्ये `alpn_protocols` सेट केल्यान, हँडशेक पूर्ण होताच सौकळ निकाल तपासता येतो:

```rust
let proto = tls.alpn_protocol();
```

## वाचन-लेखन विभाजन

हँडशेक पूर्ण झाल्यावर `TlsStream` दोन भागांत विभागले जाऊ शकते, वाचन आणि लेखन प्रत्येक स्वतंत्रपणे पुढे नेतात:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` फक्त एक `FnOnce(S) -> (R, W)` स्वीकारते, त्यामुळे TLS पातळी विशिष्ट सोकेट प्रकारावर अवलंबून नसते, ट्रांसपोर्ट विभाजन करू शकणाऱ्या कोणत्याही क्लोजरने चालेल.

दोन भाग TLS स्थिती आणि दोन्ही दिशांचे सिंगल-कोर लॉक सामायिक करतात: छिफ़्टन वाचन फक्त वाचन लॉक वापरते, रिकॉर्ड पाठवणे फक्त लेखन लॉक वापरते, एका टोकाचे नेटवर्कची वाट पाहत असताना दुसरा टोका पाठवू शकतो. प्रत्येक भाग `is_ktls_offloaded`, `user_tls_size` आणि `alpn_protocol` प्रदान करते. विभाजनानंतरचे ALPN एका बायट कॅशेने उत्तर देते, `h2`, `http/1.1` सोबत इतर प्रोटोकॉल फक्त विभाजनापूर्वी `TlsStream` द्वारे नोंदवले जातात.

खालील संपूर्ण चालवता येणारे उदाहरण `examples/tls_echo.rs` ला संबंधित आहे:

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
