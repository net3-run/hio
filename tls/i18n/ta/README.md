[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio இன் TLS அடுக்கு. இது [rustls](https://docs.rs/rustls) இன் குவியில்லா நிலை இயந்திரத்தை நேரடியாக இயக்குகிறது; எந்த `AsyncReadRent + AsyncWriteRent` பாய்களின் மீதும் இயங்குகிறது, இனி ஒவ்வொரு இணைப்பிற்கும் 16 KB அனுப்பு/வாங்கு குவியிழை நிரந்தரமாக வைக்கப்படுவதில்லை.

குறியாக்கப்பட்ட தரவு ஒரு குவியிழை தொகுப்பில் படிக்கப்பட்டு அப்படியே rustls-க்கு வழங்கப்படுகிறது; பிளெயின்டெகஸ்டு நேரடியாக அழைப்பவரின் குவியிழையில் எழுதப்படுகிறது; தொகுப்பு முடிந்ததுமே உடனே குவியிழை தொகுப்பிற்கு மீட்டப்படுகிறது. இடுப்பில் உள்ள ஒப்புத்தர இணைப்புகள் எந்த குவியிழை தொகுப்பையும் எடுக்காது; பயனர்-நிலை இயந்திரம் சுமார் 1.2 KB.

Linux-இல் `ktls` சக்தி திறக்கப்பட்டால், கைபிடி முடிந்ததுமே அனுப்பு/வாங்கு விசைகள் அடிப்படைக்கு வழங்கப்படுகின்றன: பதிவு பாதுகாப்பு சாக்ட்டுக்குள் நகர்த்தப்படுகிறது, பயனர்-நிலை TLS நினைவகம் 0-க்கு குறைகிறது, `send_file` போன்ற நகல்-இல்லா அனுப்பிகள் குறியாக்கப்பட்ட இணைப்பில் நேரடியாக செயல்படலாம்.

## முக்கிய அம்சங்கள்

- குவியில்லா நிலை இயந்திரம்: இணைப்புகள் rustls நிலையும் விசை அட்டவணைகளும் மட்டுமே வைத்திருக்கும், விரிவாக்கக்கூடிய பதிவு இரு-குவியிழை இல்லை.
- இடுப்பில் சுழ்நிலை: குறியாக்க துடுப்பு (`rx_buf`) மற்றும் பிளெயின்டெகஸ்டு முன்நிலை (`PlainBuf`) ஆகியவை இரண்டு தனி தேவைக்கிணங்க உருவாக்கப்படும் தொகுப்புகள்; ஒவ்வொன்றும் காலியாகவும் இடுப்பிலும் இருந்தவுடன் உடனே `BufPool`-க்கு மீட்டப்பட்டு, `live_block_cnt` 0-க்கு திரும்பும்; குறியாக்க துடுப்பு 4 KB-லிருந்து தேவைக்கிணங்க வளரும்.
- பதிவு-நிலை ஓட்டமிக்க படி/எழுது: ஒரு படி அல்லது எழுது ஒரு பதிவை மட்டுமே கையாள்வது, பெரிய குவியிழைகள் தானாக பிரிக்கப்படும், சிறிய குவியிழையின் மீதமைந்த பிளெயின்டெகஸ்டு அடுத்த படியில் முன்நிலை செய்யப்படும்.
- தூய அரை-மூடல்: பயனர்-நிலை பாதையின் `shutdown` முதலில் `close_notify` அனுப்பி பிறகு கீழ்நிலை எழுதும் திசையை மூடுகிறது; மறுமுனை மூடப்பட்ட பிறகு படித்தல் 0 திருப்பி அளிக்கிறது, வெட்டுத்தொடர்ச்சியில் `UnexpectedEof` தெரிவிக்கிறது.
- அடிப்படை வெளியேற்றம்: `ktls` சக்தியில் அடிப்படை `tls` தொகுப்பை தானாக கண்டறியும்; கைபிடி முடிந்து மீதமில்லாத தரவு இல்லாதபோது அடிப்படைக்கு நகர்த்தும்; அடிப்படை ஆதரவளிக்கவில்லை என்றால் பாவனையற்ற பயனர்-நிலையில் தொடரும்.
- வழித்தட இயக்கி: `TlsStream` `AsDriverSock` ஐ முன்னொக்குகிறது, `hio_fs::send_file` TLS பாயில் நேரடியாக எழுத முடியும்.
- ALPN கலந்தொடர்பு: `alpn_protocol` கைபிடியில் தேர்ந்தெடுக்கப்பட்ட பயன்பாட்டு சட்டத்தை திருப்பி அளிக்கிறது; `h2` மற்றும் `http/1.1` ஒரே எழுத்து குறியீட்டில் சேமிக்கப்படுகிறது, அடிப்படை வெளியேற்றத்திற்கு பிறகும் படிக்க முடியும்.
- முழு-இரட்டை பிளவு: `into_split_with` அழைப்பவரால் வழங்கப்பட்ட மூடுபொறி மூலம் இணைப்பை படி/எழுது இரண்டாகப் பிரிக்கிறது; இரண்டு பாகங்களும் ஒரே TLS நிலையை பகிர்ந்து கொள்கின்றன, ஒவ்வொரு திசைக்கும் ஒரு ஒற்றை-கர்ள் மூடு, படித்தலும் எழுதுதலும் ஒரே நேரத்தில் முன்னேற முடியும்.

## அடிப்படை வெளியேற்றத்திற்கு பிறகான அர்த்தவியல்

பதிவு பாதுகாப்பு அடிப்படைக்கு வழங்கப்பட்ட பிறகு, பயனர்-நிலையில் எந்த TLS பதிவும் திரும்ப விளக்கப்படவில்லை; இதனால் மூன்று வித்தியாசங்கள் எழுகின்றன:

- தரவுப்பரிமாற்றம் `TLS_GET_RECORD_TYPE` கட்டுப்பாட்டு செய்திகளை (`recvmsg` cmsg) ஆதரவளிக்கவில்லை என்றால், கைபிடிக்கு பிறகான கட்டுப்பாட்டு பதிவுகள் (TLS 1.3 `NewSessionTicket`, `close_notify` போன்றவை) அடிப்படை படிப்புகளை `EIO`-யுடன் தோல்வியுறச் செய்யும், பிளெயின்டெகஸ்டாக திருப்பி அளிக்காது. வெளியேற்றப்பட்ட சர்வரில் மறுமுனை பொதுவான `recv`/`read` மூலம் படிக்கிறது என்றால், `send_tls13_tickets = 0` அமைக்க வேண்டும்.
- அடிப்படை தன்னுடைய `close_notify` ஐ அனுப்ப முடியாது; வெளியேற்றத்திற்கு பிறகு `shutdown` TCP அரை-மூடல் மட்டுமே செய்யும்.
- KeyUpdate மற்றும் அமர்வு டிக்கெட் முன்நிலை பயனர்-நிலை இயந்திரத்துடன் சேர்த்தே விடுதலை செய்யப்படுகிறது; வெளியேற்றத்திற்கு பிறகும் பராமரிக்கப்படுவதில்லை.

## தொகுப்பு அமைப்பு

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` மற்றும் நிலை இயந்திர இயக்கி.
- `src/ktls.rs`: உரையாடல் விசைகளிலிருந்து `KtlsKey`-க்கான தூய Rust பரிமாற்றம், மற்றும் Linux அடிப்படை `tls` மேல்-அடுக்கு சட்ட கண்டிப்பு.
- `src/error.rs`: `TlsError` மற்றும் `io::Error`-க்கான பரிமாற்றம்.
- `examples/tls_echo.rs`: கைபிடி, மீள்-எதிரொளிப்பு, மூடல் ஆகியவற்றின் முழுமையான நிரூபணம்.

## பயன்பாடு

வாடிக்கையாளர் `TlsConnector::connect` பயன்படுத்துகிறார்; சர்வர் `TlsAcceptor::accept` பயன்படுத்துகிறது. இரண்டும் `TlsIo`-ஐ அமுல்படுத்தும் எந்த பாயையும் ஏற்கின்றன, ஒரே `BufPool` ஐ பகிர்ந்து கொள்ளலாம்.

அடிப்படை வெளியேற்றத்தை திறக்க, முதலில் விசை பிரிவை திறந்து, பிறகு Linux கட்டுப்பாட்டில் `ktls` சக்தியை திறக்கவும்:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls உள்ளமைவில் `alpn_protocols` ஐ அமைத்த பிறகு, கைபிடி முடிந்ததும் கலந்தொடர்பு முடிவை விசாவிடலாம்:

```rust
let proto = tls.alpn_protocol();
```

## படி/எழுது பிளவு

கைபிடி முடிந்த பிறகு `TlsStream` ஐ இரண்டாகப் பிரித்து படித்தலும் எழுதுதலும் தனித்தனியாக முன்னேறச் செய்யலாம்:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ஒரே ஒரு `FnOnce(S) -> (R, W)` மட்டுமே ஏற்கிறது; எனவே TLS அடுக்கு எந்த குறிப்பிட்ட சாகட் வகையின் மீதும் சாராது, பரிமாற்றத்தைப் பிரிக்கக்கூடிய எந்த மூடுபொறியும் வேலை செய்யும்.

இரண்டும் TLS நிலையும் இரண்டு திசைகளின் ஒற்றை-கர்ள் மூடுகளையும் பகிர்ந்து கொள்கின்றன: குறியாக்க தரவை படிப்பது படி மூட்டையை மட்டுமே எடுக்கும், பதிவு அனுப்புவது எழுது மூட்டையை மட்டுமே எடுக்கும்; ஒரு முனை வலைக்காக காத்திருக்கும்போது மற்ற முனை இன்னும் அனுப்ப முடியும். ஒவ்வொரு பாகத்தும் `is_ktls_offloaded`, `user_tls_size` மற்றும் `alpn_protocol` ஐ வழங்குகிறது. பிளவுக்கு பிறகான ALPN ஒரே எழுத்து முன்நிலையால் பதிலளிக்கப்படுகிறது; `h2`, `http/1.1`-க்கு தவிர மற்ற சட்டங்கள் பிளவுக்கு முன் `TlsStream` மட்டுமே தெரிவிக்கும்.

கீழே உள்ள முழுமையான இயக்கக்கூடிய எடுத்துகாட்டு `examples/tls_echo.rs`-க்கு பொருந்தும்:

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
