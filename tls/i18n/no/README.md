[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS-laget i hio. Det driver direkte rustls' bufferfrie tilstandsautomat, kjører på vilkårlig `AsyncReadRent + AsyncWriteRent`-strøm, og allokerer ikke lenger 16 KB mottaks- og sendebuff per tilkobling.

Kryptert tekst leses inn i en blokk i buffepoolen og behandles på plass av rustls; den avkrypterte klarteksten skrives direkte til kallerens buffer. Når en blokk er brukt opp, tilbakestilles den umiddelbart til poolen. Inaktive keepalive-tilkoblinger okkuperer ingen buffeblokker, og tilstandsautomaten i brukernivå er omtrent 1,2 KB.

Når `ktls`-egenskapen er aktivert på Linux, overleveres sende- og mottaksnøkkler til kjernen umiddelbart etter håndtrykket: recordbeskyttelse flyttes inn i sokkelen, TLS-minne i brukernivå reduseres til 0, og nullkopie-sendere som `send_file` kan virke direkte på den krypterte tilkoblingen.

## Kjerneegenskaper

- Bufferfri tilstandsautomat: Tiloblingen beholder kun rustls-tilstand og nøkkeltabell, uten utvidbar record-dobbeltbuffer.
- Null okkupasjon når inaktiv: Det krypterte vinduet (`rx_buf`) og den midlertidige klarteksten (`PlainBuf`) er to uavhengige blokker som allokeres etter behov; hver av dem tilbakestilles umiddelbart til `BufPool` når den er tom eller inaktiv, og `live_block_cnt` går tilbake til 0. Det krypterte vinduet vokser fra 4 KB etter behov.
- Record-nivå streame lesing/skriving: Hver lete-/skriveoperasjon behandler én record; store buffere deles automatisk, og residual klarstekk i små buffere midlertidig lagres til neste lete.
- Renslig halvstenging: `shutdown` på brukernivå-veien sender først `close_notify` før den stenger den underliggende skriveretningen; når den andre parten stenger, returneres 0 ved lesing, og `UnexpectedEof` rapporteres ved avbrott.
- Kjernesoffload: `ktls`-egenskapen utfører automatisk deteksjon av kjernens `tls`-modul; når håndtrykket er fullført og det er ingen residual data, overleveres til kjernen. Hvis kjernen ikke støtter det, forblir det sømløst i brukernivå.
- Pass-through-driver: `TlsStream` videresender `AsDriverSock`, og `hio_fs::send_file` kan skrive direkte på TLS-strømmen.
- ALPN-forhandling: `alpn_protocol` returnerer den forhandlede applikasjonsprotokollen; `h2` og `http/1.1` lagres som et byte-merke og kan leses etter kjernesoffload.
- Full duplex-splitting: `into_split_with` deler tilkoblingen i lete- og skrivesidder basert på den kalbacken kalleren gir; begge sider deler samme TLS-tilstand, hver retning har en single-core-gate, og lesing og skriving kan fremme samtidig.

## Semantikk etter kjernesoffload

Når recordbeskyttelse overleveres til kjernen, tolker ikke lenger brukernivå noen TLS-records, noe som gir tre forskjeller:

- Hvis transporten ikke støtter `TLS_GET_RECORD_TYPE`-kontrollmeldinger (`recvmsg` cmsg), vil kontrollrecords etter håndtrykket (som TLS 1.3 `NewSessionTicket`, `close_notify`) få kjernens lesing til å feile med `EIO` i stedet for å returneres som klarstekk. Serverer etter soffload der den andre parten leser med vanlig `recv`/`read` skal sette `send_tls13_tickets = 0`.
- Kjernen kan ikke aktivt sende `close_notify`; `shutdown` etter soffload utfører kun TCP-halvstenging.
- KeyUpdate og sessjonsbillett-mellomlager frigis sammen med brukernivå-tilstandsautomaten og vedlikeholdes lenger ikke etter soffload.

## Modulsstruktur

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` og tilstandsautomat-driver.
- `src/ktls.rs`: Ren Rust-omvandling av trafikk-nøkler til `KtlsKey`, samt deteksjon av Linux-kjernens `tls` øverste protokoll.
- `src/error.rs`: `TlsError` og mapping til `io::Error`.
- `examples/tls_echo.rs`: Fullstendig demonstrasjon av håndtrykk, ekko og stenging.

## Bruk

Klienter bruker `TlsConnector::connect`, servere bruker `TlsAcceptor::accept`. Begge tar vilkårlig strøm som implementerer `TlsIo` og kan dele samme `BufPool`.

For å aktivere kjernesoffload, slå først på nøkkeltrekking, deretter aktivere `ktls`-egenskapen i Linux-bygget:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Etter å ha satt `alpn_protocols` i rustls-konfigurasjonen, kan forhandlingsresultatet hentes ut når håndtrykket er fullført:

```rust
let proto = tls.alpn_protocol();
```

## Split lete/skriving

Etter håndtrykket kan `TlsStream` splittes i to halver, slik at lesing og skriving kan fremme hver for seg:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tar kun én `FnOnce(S) -> (R, W)`, derfor er TLS-laget uavhengig av konkrete sokkeltyper, og enhver kalback som kan splitte transporten kan brukes.

Begge halver deler TLS-tilstand og single-core-gates i begge retninger: kryptert lesing bruker kun lete-gaten, record-sending bruker kun skriv-gaten, og når én side venter på nettverk kan den andre fortsatt sende. Hver halv tilbyr `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`. ALPN etter splitting besvares av ett byte-mellomlager; protokoller utenfor `h2` og `http/1.1` rapporteres kun av `TlsStream` før splitting.

Følgende fullt eksekverbart eksempel tilsvarer `examples/tls_echo.rs`:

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
