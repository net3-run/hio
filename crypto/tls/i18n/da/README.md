[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio's TLS-lag. Det driver rustls' ubufferede statmaskine direkte, kører på vilkårlige `AsyncReadRent + AsyncWriteRent`-strømme og undlader en permanent 16 KB send-/modtagebuffer pr. forbindelse.

Kryptoteksten læses ind i en bufferpuljeblok og overdrages derefter på stedet til rustls; den afkodede klartekst skrives direkte i kalders buffer; blokken afleveres straks til puljen, når den er forbrugt. Inaktive keep-alive-forbindelser besætter ingen bufferblokke; statmaskinen i brugertilstand er ca. 1,2 KB.

På Linux, når `ktls`-funktionsmuligheden er aktiveret, overdrages sende-/modtagnøglerne til kernellet, så snart håndtrykket er fuldført: optegnelsesskytten flyttes til socketen, TLS-hukommelsen i brugertilstand falder til 0, og nul-kopi-sendere som `send_file` kan virke direkte på den krypterede forbindelse.

## Kerneegenskaber

- Ubufferede statmaskine: Forbindelsen opbevarer kun rustls' tilstand og nøgletal, uden en udvidelig dobbeltbuffer for optegnelser.
- Null besættelse i inaktiv tilstand: Kryptotekstvinduet (`rx_buf`) og midlertidig klartekst (`PlainBuf`) er to uafhængige, efter behov reserverede blokke, som hver især afleveres til `BufPool` straks ved udledning eller inaktivitet; `live_block_cnt` går tilbage til 0; kryptotekstvinduet vokser efter behov fra 4 KB.
- Strømmende læsning/skrivning på optegnelsesniveau: Én læse-/skriveoperation håndterer én optegnelse; store buffere opdeles automatisk, og resterende klartekst fra små buffere opbevares til næste læsning.
- Rens halvslutning: `shutdown` på brugertilstandsstien sender først `close_notify` og lukker derefter den underliggende skriveretning; efter den anden side slutter, returnerer læsning 0, mens afbrydelse giver `UnexpectedEof`.
- Kernel-offload: Under `ktls`-funktionsmuligheden detekteres kernellets `tls`-modul automatisk; når håndtrykket er fuldført og der er ingen resterende data, skiftes til kernellet; understøttes det ikke af kernellet, forbliver man sømløst i brugertilstand.
- Gennemførende driver: `TlsStream` videresender `AsDriverSock`, så `hio_fs::send_file` kan skrive direkte på TLS-strømmen.
- ALPN-forhandling: `alpn_protocol` returnerer den i håndtrykket valgte applikationsprotokol; `h2` og `http/1.1` gemmes som en byte-markør, der kan læses efter kernel-offload.
- Full-duplex opdeling: `into_split_with` opdeler forbindelsen i en læse- og en skrivehalvdel baseret på den af kalderen leverede lukket funktion; begge sider deler samme TLS-tilstand med en enkelt-spærre pr. retning, så læsning og skrivning kan fremskridt samtidig.

## Semantik efter kernel-offload

Når optegnelsesskytten er overdraget til kernellet, fortolker brugertilstanden længere ingen TLS-optegnelser, hvilket giver tre forskelle:

- Hvis transporten ikke understøtter `TLS_GET_RECORD_TYPE`-kontrolbeskeder (`recvmsg` cmsg), vil kontrol-optegnelser efter håndtrykket (f.eks. TLS 1.3 `NewSessionTicket`, `close_notify`) medføre, at kernellets læsning fejler med `EIO` i stedet for at returneres som klartekst. Serveren efter offload bør sætte `send_tls13_tickets = 0`, hvis den anden side læser med almindelig `recv`/`read`.
- Kernellet kan ikke aktivt udsende `close_notify`; `shutdown` efter offload udfører kun TCP-halvslutning.
- KeyUpdate- og session-billet-cachen frigives sammen med brugertilstandens statmaskine og vedligeholdes ikke længere efter offload.

## Modulstruktur

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` og statmaskinedriver.
- `src/ktls.rs`: Rent Rust-baseret konvertering af traffic-nøgler til `KtlsKey` samt detektion af Linux-kernellets `tls`-overliggende protokol.
- `src/error.rs`: `TlsError` og mapping til `io::Error`.
- `examples/tls_echo.rs`: Fuldstændig demonstration af håndtryk, echo og lukning.

## Brug

Klienten bruger `TlsConnector::connect`, serveren bruger `TlsAcceptor::accept`. Begge modtager vilkårlige strømme, der implementerer `TlsIo`, og kan dele samme `BufPool`.

For at aktivere kernel-offload skal nøgleudtræk først slås til, og derefter skal `ktls`-funktionsmuligheden aktiveres i Linux-bygget:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Efter at have indstillet `alpn_protocols` i rustls-konfigurationen kan forhandlingsresultatet slås op, når håndtrykket er afsluttet:

```rust
let proto = tls.alpn_protocol();
```

## Opdele læsning og skrivning

Efter håndtrykket er fuldført kan `TlsStream` opdeles i to halvdele, så læsning og skrivning kan fremskridt hver for sig:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` modtager kun én `FnOnce(S) -> (R, W)`, så TLS-laget ikke afhænger af en specifik sockettype – enhver lukket funktion, der kan opdele transporten, kan bruges.

Halvdelene deler TLS-tilstanden og de to retningers enkelt-spærre: læsning af kryptotekst besætter kun læse-spærren, afsendelse af optegnelser besætter kun skrive-spærren, så den ene ende stadig kan sende, mens den anden venter på netværket. Hver halvdel tilbyder `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`. ALPN efter opdeling besvares af en byte-cache; protokoller ud over `h2` og `http/1.1` rapporteres kun af `TlsStream` før opdeling.

Følgende fulde kørbare eksempel svarer til `examples/tls_echo.rs`:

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
