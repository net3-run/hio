[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio-ren TLS geruza. [rustls](https://docs.rs/rustls)-en bufferrarik gabeko egoera-makina zuzenean gidatzen du, edozein `AsyncReadRent + AsyncWriteRent` korrontearen gainean, eta ez du jadanik konexio bakoitzeko 16 KB-ko bidalketa- eta harrera-buffer iraunkorrik mantentzen.

Testu zifratua buffer-pool bateko bloke batean irakurtzen da, eta rustls-ek bertan prozesatzen du; deszifratutako testu arrunta deitzailearen bufferrean zuzenean idazten da, eta blokea agortu bezain laster pool-era itzultzen da. Inaktibo dauden keep-alive konexioek ez dute buffer-blokerik okupatzen, eta erabiltzaile-espazioko egoera-makinak 1,2 KB inguru hartzen ditu.

Linuxen `ktls` eginbidea gaituta dagoenean, esku-ematea amaitu bezain laster bidalketa- eta harrera-gakoak kernelari ematen zaizkio: erregistro-babesa socket-era eramaten da, erabiltzaile-espazioko TLS memoria 0ra jaisten da, eta `send_file` bezalako zero-copy bidaltzaileek zifratutako konexioetan zuzenean eragin dezakete.

## Ezaugarri nagusiak

- Bufferrarik gabeko egoera-makina: konexioek rustls-en egoera eta gako-taula baino ez dute mantentzen, eta ez dute hazi daitezkeen erregistro-buffer bikoitzik.
- Inaktibitatean okupazio nulua: testu zifratuaren leihoa (`rx_buf`) eta aldi baterako gordetako testu arrunta (`PlainBuf`) beharren arabera eskatzen diren bi bloke independente dira; bakoitza husten denean edo inaktibo dagoenean berehala itzultzen da `BufPool`-era, eta `live_block_cnt` 0ra itzultzen da; testu zifratuaren leihoa 4 KB-tik abiatzen da eta beharren arabera handitzen da.
- Erregistro mailako fluxu-irakurketa eta -idazketa: irakurketa edo idazketa bakoitzak erregistro bat prozesatzen du; buffer handiak automatikoki zatitzen dira, eta buffer txikietan geratzen den testu arrunta hurrengo irakurketarako aldi baterako gordetzen da.
- Erdi-itxiera garbia: erabiltzaile-espazioko bidearen `shutdown`-ek `close_notify` bidaltzen du lehenengo, eta gero azpiko idazketa-norabidea itxi; aurkako aldeak itxi ondoren, irakurketak 0 itzultzen du, eta transmisioa mozten bada `UnexpectedEof` errorea ematen du.
- Kernel-deskarga: `ktls` eginbidearekin, kernelaren `tls` modulua automatikoki detektatzen da; esku-ematea amaitu eta gainerako daturik ez dagoenean kernelera aldatzen da; kernelak ez badu onartzen, erabiltzaile-espazioan geratzen da oztoporik gabe.
- Pasabideko kontrolatzailea: `TlsStream`-ek `AsDriverSock` birbideratzen du, eta `hio_fs::send_file` TLS korrontean zuzenean idatz daiteke.
- ALPN negoziazioa: `alpn_protocol`-ek esku-ematean hautatutako aplikazio-protokoloa itzultzen du; `h2` eta `http/1.1` byte bateko marka batean gordetzen dira, eta kernelera deskargatu ondoren ere irakur daitezke.
- Banaketa duplex osoa: `into_split_with`-ek konexioa irakurketa- eta idazketa-erdi banatan banatzen du, deitzaileak emandako itxieraren arabera; bi aldeek TLS egoera bera partekatzen dute, norabide bakoitzak nukleo bakarreko ate bat du, eta irakurketa eta idazketa aldi berean aurrera egin dezakete.

## Kernelera deskargatu ondorengo semantika

Erregistro-babesa kernelari eman ondoren, erabiltzaile-espazioak ez du TLS erregistorik gehiago analizatzen, eta ondorioz hiru desberdintasun daude:

- Garraioak `TLS_GET_RECORD_TYPE` kontrol-mezua (`recvmsg` cmsg) ez badu onartzen, esku-ematearen ondorengo kontrol-erregistroek (adib. TLS 1.3 `NewSessionTicket`, `close_notify`) kernelaren irakurketak `EIO` errorearekin huts egitea eragiten dute, testu arrunt gisa itzuli beharrean. Deskarga egin ondorengo zerbitzariak, aurkako aldeak `recv`/`read` arrunta erabiltzen badu irakurtzeko, `send_tls13_tickets = 0` ezarri behar du.
- Kernelak ezin du bere kabuz `close_notify` bidali, eta deskargatu ondorengo `shutdown`-ek TCP erdi-itxiera baino ez du egiten.
- KeyUpdate eta saio-txartelen cache-a erabiltzaile-espazioko egoera-makinarekin batera askatzen dira, eta deskargatu ondoren ez dira gehiago mantentzen.

## Modulu-egitura

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` eta egoera-makinaren kontrolatzailea.
- `src/ktls.rs`: trafiko-gakoak `KtlsKey` bihurtzeko Rust puruko bihurketa, eta Linux kernelaren `tls` goi-geruzako protokoloaren detekzioa.
- `src/error.rs`: `TlsError` eta `io::Error`-ra egindako mapatzea.
- `examples/tls_echo.rs`: esku-ematea, oihartzuna eta itxiera erakusten dituen adibide osoa.

## Erabilera

Bezeroek `TlsConnector::connect` erabiltzen dute, eta zerbitzariek `TlsAcceptor::accept`. Biek `TlsIo` inplementatzen duen edozein korronte onartzen dute, eta `BufPool` bera parteka dezakete.

Kernel-deskarga gaitzeko, gaitu gakoen erauzketa lehenengo, eta gero gaitu `ktls` eginbidea Linuxerako eraikuntzetan:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls-en konfigurazioan `alpn_protocols` ezarri ondoren, negoziazioaren emaitza kontsulta daiteke esku-ematea amaitu bezain laster:

```rust
let proto = tls.alpn_protocol();
```

## Irakurketa eta idazketa banatzea

Esku-ematea amaitu ondoren, `TlsStream` bi erditan bana daiteke, irakurketa eta idazketa independenteki aurrera eramateko:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with`-ek `FnOnce(S) -> (R, W)` bat baino ez du onartzen; horregatik, TLS geruza ez dago socket mota jakin baten mende, eta garraioa bana dezakeen edozein itxierak balio du.

Bi erdiek TLS egoera eta bi norabideetako nukleo bakarreko ateak partekatzen dituzte: testu zifratua irakurtzeak irakurketa-atea baino ez du okupatzen, eta erregistroak bidaltzeak idazketa-atea; alde batek sarea itxaroten duen bitartean, besteak bidaltzen jarrai dezake. Erdi bakoitzak `is_ktls_offloaded`, `user_tls_size` eta `alpn_protocol` eskaintzen ditu. Banatu ondoren, ALPN byte bateko cache batetik erantzuten da, eta `h2` eta `http/1.1` ez diren protokoloak banatu aurretik `TlsStream`-ek baino ez ditu jakinarazten.

Hona hemen `examples/tls_echo.rs` fitxategiari dagokion adibide oso eta exekutagarria:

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
