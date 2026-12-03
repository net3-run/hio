[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio se TLS-laag. Dit dryf [rustls](https://docs.rs/rustls) se ongebufferde toestansmasjien direk en werk oor enige `AsyncReadRent + AsyncWriteRent`-stroom, sonder 'n permanente 16 KB stuur- en ontvangstebuffer per verbinding.

Versleutelde data word in 'n bufferpoelblok gelees en dan op die plek aan rustls oorgedra vir verwerking; die gedekodeerde heldertekst word direk in die aanroeper se buffer geskryf; sodra 'n blok uitgeput is, word dit onmiddellik aan die poel teruggegee. Vrye hou-lewendige verbindings beslaan geen bufferblokke nie; die gebruikersruimte-toestansmasjien is ongeveer 1.2 KB.

Op Linux, sodra die `ktls`-kenmerk geaktiveer is, word die stuur- en ontvangstesleutels sodra die handdruk voltooi is aan die kern oorgegee: rekordbeveiliging word na die sokkiet verskuif, gebruikersruimte TLS-geheue daal na 0, en nul-uiskrif-stuurders soos `send_file` kan direk op die versleutelde verbinding werk.

## Kernkenmerke

- Ongebufferde toestansmasjien: 'n verbinding behou slegs rustls se toestand en sleuteltabel, sonder 'n uitbreibare rekord-dubbelbuffer.
- Vrye nul-gebruik: Die versleutelde-inhoud-venster (`rx_buf`) en die voorlopige heldertekst (`PlainBuf`) is twee onafhanklike blokke wat op aanvraag geallokeer word; sodra hulle geëdigeer of vry is, word hulle onmiddellik aan `BufPool` teruggegee, en `live_block_cnt` keer terug na 0; die versleutelde-inhoud-venster groei vanaf 4 KB op aanvraag.
- Rekordvlak stroomlees/skryf: Elke lees- of skryfoperasie verwerk een rekord; groot buffers word outomaties opgesny, en die oorblywende heldertekst in klein buffers word voorlopig stoor tot die volgende leesaanslae.
- Skone halfsluiting: Die gebruikersruimte-pad se `shutdown` stuur eers `close_notify` voordat dit die onderliggende skryf-gerigting sluit; na die teenoormatige se sluiting lewer lees 0 terug, en afkapping lewer `UnexpectedEof`.
- Kernafskakeling: Onder die `ktls`-kenmerk word die kern se `tls`-module outomaties opgespoor; wanneer die handdruk voltooi is en geen oorblywende data is nie, word na die kern omgeschakel; indien die kern dit nie ondersteun nie, bly dit naataand in die gebruikersruimte.
- Deursendrywer: `TlsStream` doen `AsDriverSock` oor, en `hio_fs::send_file` kan direk op die TLS-stroom skryf.
- ALPN-onderhandeling: `alpn_protocol` gee die by die handdruk gekose toepassingprotokol terug; `h2` en `http/1.1` word in 'n een-byte merker gestoor en kan nog steeds gelees word ná kernafskakeling.
- Volledige dubbelrigting-opsplitsing: `into_split_with` verdeel die verbinding in lees- en skryfhelfte, volgens die door die aanroeper verskafde sluiting; beide kante deel dieselfde TLS-toestand, met 'n enkel-kernpoort per rigting; lees en skryf kan gelyktydig vorder.

## Semantika na kernafskakeling

Nadat rekordbeveiliging aan die kern oorgegee is, ontleed die gebruikersruimte geen TLS-rekorde meer, wat tot drie verskille lei:

- As die oordrag `TLS_GET_RECORD_TYPE`-beheerboodskappe (`recvmsg` cmsg) nie ondersteun nie, sal beheerrekorde ná die handdruk (soos TLS 1.3 `NewSessionTicket`, `close_notify`) veroorsaak dat die kern se lees met `EIO` misluk in plaas van as heldertekst teruggegee word. 'n Afskakelde bediener waar die teenoormatige kant met gewone `recv`/`read` lees, moet `send_tls13_tickets = 0` instel.
- Die kern kan `close_notify` nie aktief uitstuur nie; die afskakelde `shutdown` doen slegs 'n TCP-halfsluiting.
- KeyUpdate en sessie-ticketkas word saam met die gebruikersruimte-toestansmasjien vrygestel en word ná afskakeling nie meer gehandhaaf nie.

## Modulstruktuur

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` en die toestansmasjien-dryf.
- `src/ktls.rs`: 'n Suiwer Rust-omskakeling van stroomsleutels na `KtlsKey`, sowel as Linux-kern `tls`-bo-afsonderling protokol-opsporing.
- `src/error.rs`: `TlsError` en die oorskakeling na `io::Error`.
- `examples/tls_echo.rs`: 'n Volledige demo van handdruk, terugslaan en sluiting.

## Gebruik

Die kliënt gebruik `TlsConnector::connect`, en die bediener gebruik `TlsAcceptor::accept`. Beide aanvaar enige stroom wat `TlsIo` implementeer en kan dieselfde `BufPool` deel.

Om kernafskakeling te aktiveer, skakel eers sleuteluittrekking aan, en aktiveer dan die `ktls`-kenmerk in die Linux-bou:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Na die instelling van `alpn_protocols` in die rustls-konfigurasie, kan die onderhandelingsresultaat ná die handdruk nagekop word:

```rust
let proto = tls.alpn_protocol();
```

## Lees/skryf-opsplitsing

Ná die voltooiing van die handdruk kan `TlsStream` in twee helftes gesplits word, sodat lees en skryf elk op hulle eie kan vorder:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` aanvaar slegs een `FnOnce(S) -> (R, W)`, dus hang die TLS-laag nie van 'n spesifieke sokkiet-tipe af; enige sluiting wat die oordrag kan splits, kan gebruik word.

Die twee helftes deel die TLS-toestand en die enkel-kernpoorte in beide rigtings: versleutelde-inhoud-lees gebruik slegs die leespoort, rekord-uitsending gebruik slegs die skryfpoort; terwyl een kant op die netwerk wag, kan die ander kant nog steeds stuur. Elke helfte verskaf `is_ktls_offloaded`, `user_tls_size` en `alpn_protocol`. Die opgesplitste ALPN word deur 'n een-byte kas geantwoord; protokole anders as `h2` en `http/1.1` word slegs voor opsplitsing deur `TlsStream` gerapporteer.

Die onderstaande volledige uitvoerbare voorbeeld stem ooreen met `examples/tls_echo.rs`:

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
