[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

De TLS-laag van hio. Hij stuurt de bufferloze statemachine van [rustls](https://docs.rs/rustls) direct aan en draait bovenop elke `AsyncReadRent + AsyncWriteRent`-stream; per verbinding worden er geen vaste 16 KB verzend- en ontvangstbuffers meer aangehouden.

Cijfertekst wordt in een bufferpoolblok gelezen en ter plaatse aan rustls toegevoerd; de ontcijferde plaintext gaat direct naar de buffer van de aanroeper. Een blok wordt zodra het is geledigd onmiddellijk aan de pool teruggegeven. Inactieve keepalive-verbindingen verbruiken geen enkele bufferblok; de gebruikersruimte-statemachine is circa 1,2 KB.

Op Linux met de `ktls`-feature ingeschakeld worden de verzend- en ontvangsleutels direct na voltooiing van de handshake aan de kernel overgedragen: recordbescherming verhuist naar de socket, de TLS-geheugenruimte in de gebruikersruimte daalt tot 0, en zero-copy-verzenders zoals `send_file` kunnen rechtstreeks op de versleutelde verbinding opereren.

## Belangrijkste kenmerken

- Bufferloze statemachine: een verbinding houdt alleen de rustls-status en het sleuteltableau aan, zonder opschuifbare record-dubbelbuffer.
- Nul-geheugenvoetprint bij inactiviteit: het cijfertekstvenster (`rx_buf`) en de gestaged plaintext (`PlainBuf`) zijn twee onafhankelijke, bij gebruik toegewezen blokken; elk wordt onmiddellijk aan `BufPool` teruggegeven zodra het is geledigd of inactief, `live_block_cnt` keert terug naar 0; het cijfertekstvenster groeit bij gebruik vanuit 4 KB.
- Recordniveau streaming lezen/schrijven: elke lees- of schrijfactie verwerkt één record; grote buffers worden automatisch opgesplitst, resterende plaintext in kleine buffers wordt gestaged voor de volgende leescocht.
- Schone half-close: `shutdown` op het gebruikersruimte-pad stuurt eerst `close_notify` en sluit daarna de onderliggende schrijfrichting; nadat de tegenpartij is gesloten, geeft lezen 0 terug, bij afkappen wordt `UnexpectedEof` gerapporteerd.
- Kernel-offload: met de `ktls`-feature wordt de kernel-`tls`-module automatisch gedetecteerd; zodra de handshake is voltooid en er geen restdata aanwezig is, wordt overgeschakeld naar de kernel; wordt de kernel niet ondersteund, dan blijft de verbinding naadloos in de gebruikersruimte.
- Passthrough-driver: `TlsStream` doorgeeft `AsDriverSock`, waardoor `hio_fs::send_file` rechtstreeks op de TLS-stream kan schrijven.
- ALPN-negotiatie: `alpn_protocol` geeft het tijdens de handshake geselecteerde applicatieprotocol terug; `h2` en `http/1.1` worden in een een-byte marker opgeslagen en blijven leesbaar na kernel-offload.
- Volledig duplex split: `into_split_with` splitst de verbinding via de door de aanroeper aangeleverde closure in een lees- en een schrijhelft; beide kanten delen dezelfde TLS-status, per richting is één per-core-slot aanwezig, en lezen en schrijven kunnen gelijktijdig doorgaan.

## Semantiek na kernel-offload

Nadat recordbescherming aan de kernel is overgedragen, verwerkt de gebruikersruimte geen enkele TLS-record meer; hierdoor ontstaan drie verschillen:

- Ondersteunt de transportlaag `TLS_GET_RECORD_TYPE`-controlberichten (`recvmsg` cmsg) niet, dan zorgen controlrecords na de handshake (zoals TLS 1.3 `NewSessionTicket` en `close_notify`) ervoor dat het kernel-lezen faalt met `EIO` in plaats van als plaintext terug te keren. Een server na offload waarvan de tegenpartij via gewone `recv`/`read` leest, moet `send_tls13_tickets = 0` instellen.
- De kernel kan geen `close_notify` initiëren; `shutdown` na offload voert alleen een TCP-halfclose uit.
- KeyUpdate en de sessieticket-cache worden samen met de gebruikersruimte-statemachine vrijgegeven en na offload niet langer onderhouden.

## Moduliestructuur

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` en de statemachine-driver.
- `src/ktls.rs`: pure Rust-conversie van verbindingsleutels naar `KtlsKey` en detectie van het Linux-kernel `tls`-upper protocol.
- `src/error.rs`: `TlsError` en de mapping naar `io::Error`.
- `examples/tls_echo.rs`: volledige demo van handshake, echo en afsluiten.

## Gebruik

De client gebruikt `TlsConnector::connect`, de server gebruikt `TlsAcceptor::accept`. Beide accepteren elke stream die `TlsIo` implementeert en kunnen dezelfde `BufPool` delen.

Om kernel-offload in te schakelen, activeer eerst sleutelextractie en enable daarna de `ktls`-feature in de Linux-build:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Nadat `alpn_protocols` in de rustls-configuratie is ingesteld, kan na voltooiing van de handshake het onderhandelingsresultaat worden opgevraagd:

```rust
let proto = tls.alpn_protocol();
```

## Lezen en schrijven splitsen

Na voltooiing van de handshake kan `TlsStream` in twee helften worden gesplitst, zodat lezen en schrijven elk hun eigen pad volgen:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` accepteert slechts één `FnOnce(S) -> (R, W)`, waardoor de TLS-laag niet afhankelijk is van een specifiek sockettype; elke closure die de transport kan splitsen is geschikt.

Beide helften delen de TLS-status en de per-core-sloten in beide richtingen: cijfertekst lezen belegt alleen het leesslot, record versturen belegt alleen het schrijfslot, en de andere kant kan doorgaan als één kant op het netwerk wacht. Elke helft biedt `is_ktls_offloaded`, `user_tls_size` en `alpn_protocol`. ALPN na splitsing wordt beantwoord door een een-byte cache; protocollen buiten `h2` en `http/1.1` worden alleen vóór de splitsing door `TlsStream` gerapporteerd.

Het volgende complete, draaibare voorbeeld correspondeert met `examples/tls_echo.rs`:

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
