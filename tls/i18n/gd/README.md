[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Sreath TLS aig hio. Bidh e a’ stiùireadh inneal-stàite gun bhufradh [rustls](https://docs.rs/rustls) gu dìreach, a’ ruith os cionn sruth `AsyncReadRent + AsyncWriteRent` sam bith, gun bhufraichean seòlaidh is faighinn 16 KB a’ fuireach airson gach ceangail tuilleadh.

Bidh cìphir-theacsa air a leughadh a-steach do bhloc ann am pul bhufraichean agus ga thoirt seachad dha rustls san aon àite; bidh an teacsa soilleir a gheibhear à dì-chrioptachadh air a sgrìobhadh dìreach gu bufair a’ neach-gairm. Cho luath ’s a thèid am bloc a chleachdadh suas, thèid a thoirt air ais dhan phuil. Chan eil ceanglaichean cumail-beò diomhain a’ gabhail bloc bufair sam bith, agus tha an inneal-stàite ann am fànas a’ chleachdaiche mu 1.2 KB.

Air Linux, nuair a thèid am feart `ktls` a chur an comas, thèid na h-iuchraichean seòlaidh is faighinn a thoirt dhan chròilean cho luath ’s a thèid crathadh-làimhe a chrìochnachadh: gluaisidh dìon chlàran a-steach dhan t-socaid, tuitidh cuimhne TLS ann am fànas a’ chleachdaiche gu 0, agus faodaidh cuirtean gun lethbhreacadh mar `send_file` obrachadh dìreach air ceanglaichean air an crioptachadh.

## Prìomh fheartan

- Inneal-stàite gun bhufradh: chan eil aig a’ cheangal ach stàit rustls agus sgeideal iuchraichean, gun dà-bhufradh chlàran a dh’fhaodas fàs.
- Gun gabhail àite nuair a tha e diomhain: tha uinneag a’ chìphir-theacsa (`rx_buf`) agus an teacsa soilleir air a chumail rè seal (`PlainBuf`) nam bloic neo-eisimeileach a thèid iarraidh mar a dh’fheumar; thèid gach fear a thoirt air ais dhan `BufPool` cho luath ’s a thèid a fhalamhachadh no nuair a bhios e diomhain, agus bidh `live_block_cnt` air ais aig 0; tòiseachaidh uinneag a’ chìphir-theacsa aig 4 KB agus fàsaidh i mar a dh’fheumar.
- Leughadh is sgrìobhadh sruthail aig ìre a’ chlàir: làimhsichidh gach leughadh no sgrìobhadh aon chlàr, thèid bufraichean mòra a roinn gu fèin-ghluasadach, agus thèid an teacsa soilleir air fhàgail ann am bufraichean beaga a chumail rè seal chun an ath leughaidh.
- Leth-dhunadh glan: air slighe fhànas a’ chleachdaiche, cuiridh `shutdown` `close_notify` an toiseach agus an uairsin dùinidh e taobh sgrìobhaidh a’ bhun-sruth; nuair a dhùineas am peir, tillidh an leughadh 0, agus ma thèid a ghearradh goirid, thèid `UnexpectedEof` a thoirt seachad.
- Cur thairis air a’ chròilean: le feart `ktls`, lorgaidh e modal `tls` a’ chròilain gu fèin-ghluasadach, agus gluaisidh e chun a’ chròilain nuair a bhios an crathadh-làimhe seachad agus gun dàta air fhàgail; mura cuir an cròilean taic ris, fanaidh e ann am fànas a’ chleachdaiche gun bhriseadh.
- Dràibhear seachad-thairis: bidh `TlsStream` a’ cur `AsDriverSock` air adhart, agus faodar `hio_fs::send_file` a sgrìobhadh dìreach air sruth TLS.
- Co-rèiteachadh ALPN: tillidh `alpn_protocol` am pròtacal taghaidh a chaidh a thaghadh anns a’ chrathadh-làimhe; thèid `h2` agus `http/1.1` a stòradh ann an comharradh aon bhaidht, agus gabhar a leughadh fhathast às dèidh a chur thairis air a’ chròilean.
- Sgaradh làn-dhùplex: roinnidh `into_split_with` an ceangal na dà leth, leughaidh agus sgrìobhaidh, a-rèir an dùinidh a bheir an neach-gairm seachad; bidh an dà thaobh a’ co-roinn na h-aon stàit TLS, le geata aon-chròileig airson gach comhair, agus faodaidh leughadh is sgrìobhadh adhartachadh aig an aon àm.

## Brìgh às dèidh a chur thairis air a’ chròilean

Nuair a thèid dìon chlàran a thoirt dhan chròilean, chan eil fànas a’ chleachdaiche a’ parsadh clàr TLS sam bith tuilleadh, agus tha trì eadar-dhealachaidhean a’ tighinn à sin:

- Mura cuir an còmhdhail taic ri teachdaireachd smachd `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg), bheir clàran smachd às dèidh a’ chrathaidh-làimhe (mar `NewSessionTicket` ann an TLS 1.3 agus `close_notify`) air leughaidhean a’ chròilain fàiligeadh le `EIO`, seach an tilleadh mar theacsa soilleir. Air frithealaiche a chaidh a chur thairis air a’ chròilean, ma bhios am peir a’ leughadh le `recv`/`read` àbhaisteach, bu chòir `send_tls13_tickets = 0` a shuidheachadh.
- Chan urrainn dhan chròilean `close_notify` a chur a-mach leis fhèin, agus mar sin chan eil `shutdown` às dèidh a chur thairis ach a’ dèanamh leth-dhunadh TCP.
- Thèid KeyUpdate agus tasgadan thiogaidean seisein a leigeil ma sgaoil còmhla ris an inneal-stàite ann am fànas a’ chleachdaiche, agus cha tèid an cumail suas às dèidh an cur thairis air a’ chròilean.

## Structar nam mòidealan

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` agus dràibhear an inneal-stàite.
- `src/ktls.rs`: tionndadh ann an Rust a-mhàin bho iuchraichean trafaig gu `KtlsKey`, agus sgrùdadh air pròtacal na h-ìre uachdaraich `tls` ann an cròilean Linux.
- `src/error.rs`: `TlsError` agus a mhapadh gu `io::Error`.
- `examples/tls_echo.rs`: taisbeanadh iomlan air crathadh-làimhe, mac-talla is dunadh.

## Cleachdadh

Cleachdaidh an cliaint `TlsConnector::connect`, agus am frithealaiche `TlsAcceptor::accept`. Gabhaidh an dà chuid ri sruth sam bith a chuireas `TlsIo` an gnìomh, agus faodaidh iad an aon `BufPool` a cho-roinn.

Airson cur thairis air a’ chròilean a chur an comas, cuir an toiseach tarraing a-mach iuchraichean an comas, agus an uairsin cuir feart `ktls` an comas ann an togail Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Às dèidh `alpn_protocols` a shuidheachadh ann an rèiteachadh rustls, faodar toradh a’ chòrdaidh a cheasnachadh cho luath ’s a thèid an crathadh-làimhe a chrìochnachadh:

```rust
let proto = tls.alpn_protocol();
```

## Sgaradh leughaidh is sgrìobhaidh

Nuair a bhios an crathadh-làimhe seachad, faodar `TlsStream` a sgaradh na dà leth, gus leughadh is sgrìobhadh adhartachadh fa leth:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Chan eil `into_split_with` a’ gabhail ach aon `FnOnce(S) -> (R, W)`, agus mar sin chan eil an sreath TLS an crochadh air seòrsa socaid sònraichte; obraichidh dùineadh sam bith a bhios comasach air an còmhdhail a sgaradh.

Bidh an dà leth a’ co-roinn stàit TLS agus geataichean aon-chròileig airson an dà chomhair: chan eil leughadh a’ chìphir-theacsa a’ gabhail ach geata an leughaidh, chan eil cur chlàran a’ gabhail ach geata an sgrìobhaidh, agus nuair a bhios aon taobh a’ feitheamh ris an lìonra, faodaidh an taobh eile a bhith a’ cur fhathast. Tha `is_ktls_offloaded`, `user_tls_size` agus `alpn_protocol` aig gach leth. Às dèidh an sgaraidh, gheibhear freagairt ALPN à tasgadan aon bhaidht, agus cha toir `TlsStream` aithris air pròtacailean seach `h2` agus `http/1.1` ach ro an sgaradh.

Tha an eisimpleir iomlan so-ruith a leanas a’ freagairt ri `examples/tls_echo.rs`:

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
