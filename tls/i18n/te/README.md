[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio ప్రత్యేక అంతర్గత TLS ప్రత్యవేక్షణ. ఇది [rustls](https://docs.rs/rustls) యొక్క బఫర్‌లేని స్టేట్ మెషీన్‌ను నేరుగా నడిపిస్తుంది, ఏదైనా `AsyncReadRent + AsyncWriteRent` ప్రవాహంపై పనిచేస్తుంది, మరియు ప్రతి కనెక్షన్‌లో 16 KB ట్రాన్స్‌మిట్/రిసీవ్ బఫర్‌ను నిరంతరం నిలబెట్టాల్సిన అవసరం లేదు.

గుప్త అక్షరాలు ఒక బఫర్ పూల్ బ్లాక్‌లోకి ప్రవేశించిన తర్వాత, అదే స్థానంలో rustls ప్రక్రియకు అందించబడతాయి, మరియు డిక్రిప్ట్ చేయபడ్డ స్పష్ట అక్షరాలు కాల్సినవానికి అందించే బఫర్‌లోకి నేరుగా రాయబడతాయి; బ్లాక్ ఉపయోగం ముగిసిన వెంటనే అది పూల్‌లోకి తిరిగి ఇవ్వబడుతుంది. నిష్క్రియాత్మంగా ఉండే కీప్ అలివ్ కనెక్షన్‌లు ఏ బఫర్ బ్లాక్‌ను కూడా ఆక్రమించవు, మరియు యూజర్ స్టేట్ మెషీన్ సుమారు 1.2 KB మాత్రమే ఉంటుంది.

Linux పై `ktls` ఫీటర్ ఆన్ చేసిన తర్వాత, హాండ్‌షేక్ పూర్తైన వెంటనే రసీవు-ట్రాన్స్‌మిట్ రహస్యాలు కెర్నల్‌కు అందించబడతాయి: రికార్డ్ రక్షణ సాకెట్‌లోకి మారుతుంది, యూజర్-స్టేట్ TLS నిశ్చిత చౌక శైలి స్థలం 0 గా తగ్గుతుంది, మరియు `send_file` వంటి జీరో-కాపీ సందేశ ప్రసారకాలు ప్రారంభంలోనే గుప్తీకరించిన కనెక్షన్‌పై నేరుగా పని చేయవచ్చు.

## ముఖ్య లక్షణాలు

- బఫర్‌లేని స్టేట్ మెషీన్: కనెక్షన్ rustls యొక్క స్టేట్ మరియు రహస్యాల టేబుల్‌ను మాత్రమే నిలబెట్టుకుంటుంది, పెరిగే రికార్డ్ డబుల్-బఫర్ ఏదైనా ఉండదు.
- నిష్క్రియ సమయంలో చౌక శైలి ఆక్రమణ: గుప్తమైన అక్షరాలు వేడుక (`rx_buf`) మరియు తాత్కాలిక స్పష్ట అక్షరాలు (`PlainBuf`) అనేవి ప్రయోజనాన్ని బట్టి కోరే రెండు స్వతంత్ర బ్లాక్‌లు, వాటిలో ఏదైనా ఖాళీ అయిన వెంటనే `BufPool`‌లోకి తిరిగి ఇవ్వబడతాయి, `live_block_cnt` మళ్లీ 0 కి వెళుతుంది; గుప్తమైన అక్షరాలు వేడుక 4 KB నుండి ప్రయోజనాన్ని బట్టి పెరుగుతుంది.
- రికార్డ్-స్థాయి ప్రవాహ రాయడం-చదవడం: ఒక సారి చదవడం-రాయడంలో ఒక రికార్డ్ ప్రక్రియ చేయబడుతుంది, పెద్ద బఫర్ అంతఃక్షేపణ చేయబడుతుంది, చిన్న బఫర్‌లో మిగిలిపోయిన స్పష్ట అక్షరాలు తర్వాతి చదవడం వరకు తాత్కాలికంగా నిలబెట్టబడతాయి.
- స్వచ్ఛమైన అర్ధ-నిలుపు: యూజర్-స్టేట్ మార్గంలో `shutdown` ముందుగా `close_notify` పంపిన తర్వాత అంతర్లీన రాయడ దిశను నిలిపిస్తుంది; ఎదుటి పక్షం మూసివేయడంతో చదవడం 0 ని తిరిగి ఇస్తుంది, ఆపివేయడం సంభవించినప్పుడు `UnexpectedEof` ని ప్రకటిస్తుంది.
- కెర్నల్ ఆఫ్‌లోడ్: `ktls` ఫీటర్ కింద కెర్నల్ `tls` మాడ్యూల్ యొక్క స్వయంచాలక నిర్ధారణ జరుగుతుంది, మరియు హాండ్‌షేక్ పూర్తైనప్పుడు మిగిలిపోయిన డేటా లేనప్పుడు కెర్నల్‌కు మారుతుంది; కెర్నల్ సమర్థించకపోతే యూజర్-స్టేట్‌లోనే ఏదైనా అడ్డంకి లేకుండా నిలిచిపోతుంది.
- ప్రత్యక్ష ప్రోత్సాహం: `TlsStream` `AsDriverSock` ను ముందుకు మారుస్తుంది, `hio_fs::send_file` TLS ప్రవాహంపై నేరుగా రాయవచ్చు.
- ALPN సమాయోజన: `alpn_protocol` హాండ్‌షేక్‌లో ఎంచుకున్న అప్లికేషన్ ప్రొటోకాల్‌ను తిరిగి ఇస్తుంది; `h2` మరియు `http/1.1` ఒక బిట్ సూచనలో నిలబెట్టబడతాయి, మరియు కెర్నల్ ఆఫ్‌లోడ్ అయిన తర్వాత కూడా చదవవచ్చు.
- పూర్ణ డ్యూప్లెక్స్ విభజన: `into_split_with` కాల్సినవాని ద్వారా అందించిన క్లోజర్ ఆధారంగా కనెక్షన్‌ను చదవడం మరియు రాయడం రెండు భాగాలుగా విభజిస్తుంది, రెండు పక్షాలు ఒకే TLS స్టేట్‌ను పంచుకుంటాయి, ప్రతి దిశలో ఒక సింగుల్-కోర్ గేట్ ఉంటుంది, చదవడం మరియు రాయడం ఒకే సమయంలో ముందుకు సాగవచ్చు.

## కెర్నల్ ఆఫ్‌లోడ్ తర్వాత ప్రామాణికత

రికార్డ్ రక్షణ కెర్నల్‌కు అందించిన తర్వాత, యూజర్-స్టేట్‌లో ఇక ఏదైనా TLS రికార్డ్‌లను వియోగించబడదు, దీని ఫలితంగా మూడు విధాల వ్యత్యాసాలు ఏర్పడతాయి:

- ప్రవాహం `TLS_GET_RECORD_TYPE` నియంత్రణ సందేశం (`recvmsg` cmsg) ను సమర్థించకపోతే, హాండ్‌షేక్ తర్వాతి నియంత్రణ రికార్డ్‌లు (TLS 1.3 `NewSessionTicket`, `close_notify` వంటివి) కెర్నల్ చదవడాన్ని `EIO` ముగింపుగా మారుస్తాయి, బదులుగా స్పష్ట అక్షరాలుగా తిరిగి ఇవ్వబడవు. ఆఫ్‌లోడ్ చేసిన సర్వర్‌లో ఎదుటి పక్షం సాధారణ `recv`/`read` ఉపయోగించి చదివినట్లయితే, `send_tls13_tickets = 0` గా సెట్ చేయాలి.
- కెర్నల్ స్వయంచాలకంగా `close_notify` పంపలేదు, ఆఫ్‌లోడ్ అయిన తర్వాత `shutdown` TCP అర్ధ-నిలుపు మాత్రమే చేస్తుంది.
- KeyUpdate మరియు సమావేశ టిక్కెట్ బఫర్‌లు యూజర్-స్టేట్ స్టేట్ మెషీన్‌తో కలిసి విముక్తి చేయబడతాయి, ఆఫ్‌లోడ్ తర్వాత ఇక నిర్వహించబడవు.

## మాడ్యూల్ నిర్మాణం

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` మరియు స్టేట్ మెషీన్ నడిపించడం.
- `src/ktls.rs`: ప్రవాహ రహస్యాల నుండి `KtlsKey` కు పూర్తిగా Rust లో మార్పిడి, మరియు Linux కెర్నల్ `tls` పైన ఉన్న ప్రొటోకాల్ నిర్ధారణ.
- `src/error.rs`: `TlsError` మరియు `io::Error` వద్దకు మార్పిడి.
- `examples/tls_echo.rs`: హాండ్‌షేక్, ప్రతిద్వని మరియు నిలుపు పూర్తి ప్రదర్శన.

## ఉపయోగం

క్లయింట్ `TlsConnector::connect` ను ఉపయోగిస్తుంది, సర్వర్ `TlsAcceptor::accept` ను ఉపయోగిస్తుంది. ఇవిరెండిటి కూడా `TlsIo` ను అమలు చేసే ఏదైనా ప్రవాహాన్ని పురమాయిస్తాయి, మరియు ఒకే `BufPool` ను పంచుకోవచ్చు.

కెర్నల్ ఆఫ్‌లోడ్‌ను ప్రారంభించాలనుకుంటే, ముందుగా రహస్యాల వెలికితీతను ఆన్ చేసి, తర్వాత Linux నిర్మాణంలో `ktls` ఫీటర్ ను ప్రారంభించండి:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls నిర్వచనంలో `alpn_protocols` ను సెట్ చేసిన తర్వాత, హాండ్‌షేక్ ముగిసిన వెంటనే సమాయోజన ప్రామాణికతను పరిశీలించవచ్చు:

```rust
let proto = tls.alpn_protocol();
```

## చదవడం మరియు రాయడం విభజన

హాండ్‌షేక్ పూర్తైన తర్వాత `TlsStream` ను రెండు భాగాలుగా విభజించవచ్చు, చదవడం మరియు రాయడం ప్రతిదీ ముందుకు సాగాల్సిందిగా చేయడానికి:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` `FnOnce(S) -> (R, W)` మాత్రమే తీసుకుంటుంది, కాబట్టి TLS పట్టి నిర్దిష్ట సాకెట్ రకాన్ని అవలంబించదు, ప్రవాహాన్ని విభజించగల ఏదైనా క్లోజర్ అనుకూలమే.

రెండు భాగాలు TLS స్టేట్ మరియు రెండు దిశల సింగుల్-కోర్ గేట్‌లను పంచుకుంటాయి: గుప్తమైన అక్షరాలు చదవడం చదవడ గేట్‌ను మాత్రమే ఆక్రమిస్తుంది, రికార్డ్‌లు పంపడం రాయడ గేట్‌ను మాత్రమే ఆక్రమిస్తుంది, ఒక పక్షం నెట్‌వర్క్ కోసం కాదుగా ఉన్నప్పుడు మరో పక్షం ఇంకా పంపగలదు. ప్రతి భాగం కూడా `is_ktls_offloaded`, `user_tls_size` మరియు `alpn_protocol` ను అందిస్తుంది. విభజన తర్వాత ALPN ఒక బిట్ బఫర్ ద్వారా సమాధానం ఇవ్వబడుతుంది, `h2`, `http/1.1` కంటే భిన్నమైన ప్రొటోకాల్‌లు విభజన ముందు `TlsStream` ద్వారా మాత్రమే ప్రకటించబడతాయి.

క్రింద ఇచ్చిన పూర్తిగా అమలుచేయదగిన ప్రదర్శన `examples/tls_echo.rs` కు సంబంధించింది:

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
