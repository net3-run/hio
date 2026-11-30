[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Sraith TLS hio. Treoraíonn sí go díreach meaisín staid gan chomhordan [rustls](https://docs.rs/rustls), ag rith ar aon sruth `AsyncReadRent + AsyncWriteRent` aonair; níl aon chomhordan 16 KB glactha/aise a choinneáil i gcónaí do gach ceangal.

Luithtar criptiúchan isteach i mbloc ó phol caighnéad agus seoltar ina suí chuig rustls le haghaidh próiseála; scríobhtar an t-ianas díreach isteach i gcomhordan an glaoigh; aistrítear an bloc ar ais don phol láithreach nuair a bhíonn sé ag críoch. Níl aon bhloc caighnéid ag ceangail rianaíochta foighidigh, agus tá meaisín staid i spás an úsáideora thart ar 1.2 KB.

Ar Linux nuair atá an ghné `ktls` ar siúl, seoltar na heochracha glactha/aise don chroisme nuair a bhíonn an lámhacháil críochnaithe: aistrítear cosaint taifid go dtí an soicéad, laghdaíonn cuimhne TLS i spás an úsáideora go 0, agus is féidir le seoladóraí gan aistriú cosúil le `send_file` oibriú go díreach ar an gceangal criptithe.

## Príomhghnéithe

- Meaisín staid gan chomhordan: ní choinníonn an ceangal ach staid agus táblaí eochrach rustls, gan chomhordan taifid dhúbailte a fheabhsú.
- Gníomhaíocht nialasamhach nuair atá an ceangal foighidigh: is iad an fuinneog chriptíochta (`rx_buf`) agus an t-ianas idirthimpeall (`PlainBuf`) dhá bhloc neamhspleách a dhéantar iarratas orthu ar an bhféachas, agus aistrítear gceann acu ar ais chuig `BufPool` láithreach nuair a bhíonn sé folamh nó foighidigh, agus athghabhann `live_block_cnt` 0; feabhsaíonn an fuinneog chriptíochta ó 4 KB de réir iarrатаis.
- Léamh/scríobh sruthúil ag leibhéal taifid: léann/scríobhann gach oibreach taifid amháin, roinnthear mórchaighnéid go huathchruinneach, agus stáitsear an t-ianas iolra ó chomhordán beag go dtí an chéad léamh eile.
- Leath-dhúnmaireacht ghlan: ar an bpointe in-spás-úsáideora, sheolann `shutdown` `close_notify` ar dtús ansin dúnnann sé treo an scríobh bunaithe; tar éis don chomhpháirtí dúnmhaireacht a dhéanamh, ariseann an léamh 0, má tá gearradh, tuairtear `UnexpectedEof`.
- Dhealú don chroisme: faoin ngné `ktls`, aithníonn go huathchruinnigh modúl `tls` an chroisimh, aistrítear go dtí an croisme nuair atá an lámhacháil críochnaithe agus gan aon suimhneacha fuartha; má ní thacaíonn an croisme, fanann sé i spás an úsáideora go seasmhach.
- Treoróir tréshreabha: seolann `TlsStream` `AsDriverSock`, is féidir le `hio_fs::send_file` a scríobh go díreach ar an tsruth TLS.
- Comhaontú ALPN: aiseann `alpn_protocol` an prótacal aicse a roghaíodh sa lámhacháil; a stóradh `h2` agus `http/1.1` i gcomhartha aon nialais, inléamh fiú tar éis dhealuithe don chroisme.
- Scoilt dhúbailte iomláin: roinneann `into_split_with` an ceangal ina dhá leath léimhe agus scríobha de réir dul-asc a sholáthraítear ag an ngalóir, roinneann an dá thaobh an chéad staid TLS, le gát núicléin amháin in gach treo, agus is féidir léamh agus scríobh dul ar aghaidh ag an am céanna.

## Ciall tar éis dhealaithe don chroisme

Nuair a sheoltar cosaint taifid don chroisme, ní dhéanann spás an úsáideora aon taifid TLS a pharsaigh a thuilleadh, ón méid a bhfuil trí dhifríocht ann:

- Mura tacaíonn an t-iompar le hiairiseán rialaithe `TLS_GET_RECORD_TYPE` (cmsg `recvmsg`), déanfaidh taifid rialaithe tar éis an lámhachála (m.sh. `NewSessionTicket` TLS 1.3, `close_notify`) an léamh ón gcroisme a theip le `EIO`, seachas a bheith ar ais mar ianas. I gcúplaí in-dealtaithe fiú má léann an chomhpháirtí le `recv`/`read` gáhn, ba cheart `send_tls13_tickets = 0` a shocrú.
- Ní féidir leis an gcroisme `close_notify` a sheoladh go gníomhach, ní dhéanann `shutdown` in-dealtaithe ach leath-dhúnú TCP.
- Scaoiltear KeyUpdate agus cásca ceannróca seisiúin le meaisín staid spás an úsáideora in aon dáile, ní choinnítear a thuilleadh tar éis dhealaithe.

## Struchtúr na módúl

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` agus treoróir na meaisíní staid.
- `src/ktls.rs`: Tiontaíocht Rust ghlan ó eochracha sreabhadh go `KtlsKey`, agus aithint prótacaill uachtair `tls` an chroisimh ar Linux.
- `src/error.rs`: `TlsError` agus a mhapáil go `io::Error`.
- `examples/tls_echo.rs`: Taispeántas iomlán ar an lámhacháil, ar an eclaí agus ar an ngradamh.

## Úsáid

Úsáideann an t-úsáideoir `TlsConnector::connect`, agus úsáideann an seirbhiseáil `TlsAcceptor::accept`. Glacann an dá cheann aon sruth a dhéanann `TlsIo`, agus is féidir aon `BufPool` a roinnt.

Chun dhealú don chroisme a chumasú, oscail tarrnaingt eochrach ar dtús, ansin cumasaigh an ghné `ktls` i tógáil Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Tar éis `alpn_protocols` a shocrú i gcumraíocht rustls, is féidir toradh an chomhaontaithe a iarrtar nuair a bhíonn an lámhacháil críochnaithe:

```rust
let proto = tls.alpn_protocol();
```

## Scoilt léamh/scríobh

Tar éis an lámhachála, is féidir `TlsStream` a scoilteadh ina dhá leath, chun léamh agus scríobh a ligean dul ar aghaidh go neamhspleách:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

Ní ghlacann `into_split_with` ach dul-asc amháin `FnOnce(S) -> (R, W)`, mar sin ní bhraitheann an sraith TLS ar chineál soicéid ar leith, is féidir aon dul-asc a roinneann an t-iompar.

Roinníonn an dá leath staid TLS agus gátha núicléin amháin in dhá threo: ní ghlacann léamh criptíochta ach an gát léimhe, ní ghlacann seoladh taifid ach an gát scríobha, agus is féidir an taobh eile seoladh fiú má tá taobh amháin ag feithiúint ar an ngréasán. Soláthraíonn gach leath `is_ktls_offloaded`, `user_tls_size` agus `alpn_protocol`. Freagraíonn ALPN tar éis scoilte ó chásca aon nialais, agus ní thugtar tuairisc ar phróitocail eile seachas `h2`, `http/1.1` ach amháin le `TlsStream` sula scoiltear.

An sampla iomlán rithiúil a leanas a fhreagraíonn do `examples/tls_echo.rs`:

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
