[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Haen TLS hio. Mae'n gyrru machine cyflwr heb bffer [rustls](https://docs.rs/rustls) yn uniongyrch, ar unrhyw llif `AsyncReadRent + AsyncWriteRent`, heb gynhwysydd anfon/derbyn 16 KB ar gyfer pob cysylltiad.

Ar ôl i'r cyfrwydd gael ei darllen i bloc yn y pool cynhwysydd, caiff ei drosglwyddo i rustls yn lleol; ysgrifennir y clirwydd wedi'i ddatgwrithynnu'n uniongyrch i gynhwysydd y galwr; unwaith y caiff bloc ei ddefnyddio'n llawn, caiff ei dychwelyd i'r pool yn syth. Nid yw cysylltiadau cadw byw gwaedog yn cymryd unrhyw bloc cynhwysydd; mae maint y machine cyflwr gofod defnysswr tua 1.2 KB.

Ar Linux, pan gaiff yr eiddon `ktls` ei chychwynnu, caiff yr allwyddion anfon/derbyn eu rhoi i'r craidd ar olgorffennu'r cyflwyniad: symudir amddiffyn record i'r seig, gostyngir gofod TLS gofod defnysswr i 0, a gellir defnyddio anfonwyr heb gopi o fath `send_file` yn uniongyrch ar y cysylltiad wedi'i amgrydu.

## Nodweddion craidd

- Machine cyflwr heb bffer: dim ond cyflwr a thabl allwyddion rustls y mae'r cysylltiad yn cadw, heb gynhwysydd dwbl record cynnyddol.
- Gwaedog sero: mae ffynhonnell cyfrwydd (`rx_buf`) a chynhwysydd clirwydd dros dro (`PlainBuf`) yn ddau floc annibynnol a elir eu hawlio ar ddiofyn; pan fydd un yn wag neu'n gwaedog, caiff ei dychwelyd i `BufPool` yn syth, `live_block_cnt` yn dychwelyd i 0; mae ffynhonnell cyfrwydd yn dechrau o 4 KB ac yn tyfu ar ddiofyn.
- Darllen/ysgrifennu llif record-fyrdd: darllen/ysgrifennu un record ar y tro, rhannir cynhwysyddion mawr yn awtomatig, a chynhwysyddion clirwydd bach sydd weddill caiff eu storio ar gyfer y darllen nesaf.
- Hanner-cau glân: mae `shutdown` y llwybr gofod defnysswr yn anfon `close_notify` yn gyntaf ac yn cau'r cyfeiriad anfon craidd; ar olgorffennu i'r gwrthwyneb cau, dychweliwch 0 ar darllen, a pherthyn `UnexpectedEof` os torri.
- Oflaiddio craidd: o dan eiddon `ktls`, canfod awtomatig modwl `tls` y craidd, troi at y craidd ar olgorffennu'r cyflwyniad pan nad oes data weddill; os na yceir cefnogaet y craidd, aros yn glan yn y gofod defnysswr.
- Pasio trwy: mae `TlsStream` yn cyflwyno `AsDriverSock`, a gellir ysgrifennu `hio_fs::send_file` yn union ar y llif TLS.
- Negodyrru ALPN: mae `alpn_protocol` yn dychwelyd y protocol cymwysol a ddewiswyd yn y cyflwyniad; caiff `h2` a `http/1.1` eu cadw mewn marc un-byte, ac ellir eu darllen ar olgorffennu oflaidio craidd.
- Sgorio dwylo llawn: mae `into_split_with` yn rannu'r cysylltiad yn ddwy hanner darllen/anfon yn ôl cais gweithred y galwr, gyda'r ddwy ochr yn rhannu yr un cyflwr TLS, un gât un-choer fesul cyfeiriad, a gall darllen a hysgrifennu symud ymlaen ar yr un pryd.

## Semanteg ar olgorffennu oflaidio craidd

Ar olgorffennu rhoi amddiffyn record i'r craidd, nid yw gofod defnysswr yn dadansoddi unrhyw record TLS, ac mae hyn yn creu tri gwahaniaeth:

- Os nad yw'r trosglwyddiad yn cefnogi negeseuon rheolaeth `TLS_GET_RECORD_TYPE` (cmsg `recvmsg`), bydd recordau rheolaeth ar olgorffennu'r cyflwyniad (e.e. TLS 1.3 `NewSessionTicket`, `close_notify`) yn achosi i'r craidd darllen methu gyda `EIO`, yn hytrach na'u dychwelyd fel clirwydd. Os yw gwas ar olgorffennu oflaidio'n defnyddio `recv`/`read` arferol i ddarllen, dylid gosod `send_tls13_tickets = 0`.
- Ni all y craidd anfon `close_notify` yn annibynnol; mae `shutdown` ar olgorffennu oflaidio'n gwneud hanner-cau TCP yn unig.
- Mae gwyliwch KeyUpdate a phwmpis sesiwn yn cael eu rhyddhau gyda'r machine cyflwr gofod defnysswr; nid ydynt yn cael eu cynnal ar olgorffennu oflaidio.

## Strwythur modiwlaidd

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` a chodiad y machine cyflwr.
- `src/ktls.rs`: Trosi pur Rust o allwyddion llif i `KtlsKey`, a chanfod protocol craidd uchaf `tls` Linux.
- `src/error.rs`: `TlsError` a mapio i `io::Error`.
- `examples/tls_echo.rs`: Dangos llawn o gyflwyniad, adlew a chau.

## Defnyddio

Mae cleifion yn defnyddio `TlsConnector::connect`, a gwasanaetwyr yn defnyddio `TlsAcceptor::accept`. Mae'r ddau yn derbyn unrhyw llif sy'n gweithredu `TlsIo`, a gellid rhannu'r un `BufPool`.

I gychwynnu oflaidio craidd, agor tynnu allwyddion yn gyntaf, yna chychwynnu eiddon `ktls` mewn adeiladu Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Ar olgorffennu gosod `alpn_protocols` mewn cyflwyniad rustls, gellir ymchwilio canlyniadau negodyrru ar olgorffennu'r cyflwyniad:

```rust
let proto = tls.alpn_protocol();
```

## Sgorio darllen/anfon

Ar olgorffennu'r cyflwyniad, gellir rhannu `TlsStream` yn ddwy hanner, gan ganiatáu i ddarllen a hysgrifennu symud ymlaen yn annibynnol:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Mae `into_split_with` yn derbyn un `FnOnce(S) -> (R, W)` yn unig, felly nid yw haen TLS yn dibynnu ar fath seig benodol; gall unrhyw cais sy'n gallu rhannu'r trosglwyddiad weithredu.

Mae'r ddwy hanner yn rhannu cyflwr TLS a gât un-choer ar gyfer pob cyfeiriad: nid yw darllen cyfrwydd yn cymryd y gât darllen yn unig, nid yw anfon record yn cymryd y gât anfon yn unig, ac os yw un pen yn aros am y rhwydwaith, gall yr arall anfon. Mae pob hanner yn cynnig `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`. Mae ALPN wedi'i rannu'n cael ei ateb gan grynhyddiad un-byte; ni chaiff protocols eraill naill i `h2` a `http/1.1` eu hysbysu ond gan `TlsStream` cyn rhannu.

Mae'r enghraifft ddadansoddiad llawn canlynol yn cyfateb i `examples/tls_echo.rs`:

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
