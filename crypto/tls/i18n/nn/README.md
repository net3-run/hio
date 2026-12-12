[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS-laget i hio. Det driv direkte den ubufferte tilstandsautomaten i [rustls](https://docs.rs/rustls), køyrer over vilkårlege `AsyncReadRent + AsyncWriteRent`-straumar, og brukar ikkje lenger faste 16 KB sende- og mottaksbufferar per tilkopling.

Kryptotekst lesst inn i ein bufferpoollk og handsamast deretter på staden av rustls; den dekoderte klarteksten skrivast direkte til kallararen si buffer. Når blokken er brukt opp, handsast han straks tilbake i polet. Inaktive keep-alive-koplingar brukar ingen bufferblokk i det heile, og brukarrom-tilstandsautomaten er om lag 1,2 KB.

Når `ktls`-eigenskapen er slått på i Linux, handsast sende- og mottaksnøklene over til kjernen så snart handslaget er ferdig: rekkjebeskyttinga flyttast inn i socketen, brukarrom-TLS-minne senkast til 0, og nullkopier-sendarar som `send_file` kan brukast direkte på den krypterte tilkoplinga.

## Kjerneeigenskapar

- Ubuffert tilstandsautomat: tilkoplinga held berre rustls-tilstanden og nøkkeltabellen, utan vekslande rekkjedobbelbuffer.
- Nullbruk ved inaktivitet: kryptotekstvinda (`rx_buf`) og mellombuds klartekst (`PlainBuf`) er to uavhengige blokkar som hentarast etter behov; når kvar er tom eller inaktiv, handsast han straks tilbake til `BufPool`, og `live_block_cnt` går tilbake til 0. Kryptotekstvinda vekse frå 4 KB etter behov.
- Rekkjebasert strømande lesing og skrive: kvar lesing eller skrive handterer éin rekkje, store bufferar delast opp automatisk, og resten av klartekst i små bufferar vert lagra til neste lesing.
- Renske halvstenging: brukarroms-soga i `shutdown` sender fyrst `close_notify` før han stengjer den underliggjande skrive-retninga; etter at motparten har stengd, gjev lesing 0 tilbake, og avsnitt gjev `UnexpectedEof`.
- Kjerneoffload: under `ktls`-eigenskapen vert kjernens `tls`-modul automatisk oppdaga, og ved fullført handslag utan restdata vert det bytta over til kjernen; om kjernen ikkje støttar det, held det smertefritt på i brukarrom.
- Videresending av drivar: `TlsStream` videresender `AsDriverSock`, og `hio_fs::send_file` kan skrive direkte på TLS-strøymen.
- ALPN-forhandling: `alpn_protocol` gjev tilbake den valde applikasjonsprotokollen frå handslaget; `h2` og `http/1.1` lagrast som eitt byttemerk og kan lesast sjålv etter kjerneoffload.
- Full duplex-splitt: `into_split_with` deler tilkoplinga i lesing- og skrive-halvdelar basert på closure kallararen gjev; begge halvdelar delar same TLS-tilstand, kvar retning får éin enkelskjermlås, og lesing og skrive kan framover samstundes.

## Semantikk etter kjerneoffload

Etter at rekkjebeskyttinga er overleidd til kjernen, handterer brukarrom ikkje lenger noka TLS-rekkje; dette gjev tre skilnader:

- Om transporten ikkje støttar `TLS_GET_RECORD_TYPE`-kontrollmeldingar (`recvmsg` cmsg), vil kontrollrekkjurar etter handslag (til dømes TLS 1.3 `NewSessionTicket`, `close_notify`) føre til at kjernens lesing sviktar med `EIO` i staden for å gje dei tilbake som klartekst. Ein offlasta tenar der motparten les med vanleg `recv`/`read` bør setje `send_tls13_tickets = 0`.
- Kjernen kan ikkje aktivt sende `close_notify`; offloada `shutdown` gjer berre TCP-halvstenging.
- KeyUpdate og sesjonstickets frigjerast saman med brukarrom-tilstandsautomaten og ved like ikkje lenger vedlikeheldst.

## Modulstruktur

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` og tilstandsautomat-driv.
- `src/ktls.rs`: rein Rust-omsetjing av trafikk-nøklar til `KtlsKey`, og oppdaging av Linux-kjernens `tls`-overlay-protkoll.
- `src/error.rs`: `TlsError` og omsetjing til `io::Error`.
- `examples/tls_echo.rs`: full demonstrasjon av handslag, ekkø og stenging.

## Bruk

Klienten brukar `TlsConnector::connect`, tenaren brukar `TlsAcceptor::accept`. Begge tek imot vilkårlege straumar som implementerer `TlsIo`, og kan dele same `BufPool`.

For å slå på kjerneoffload, slå fyrst på nøkkeluttrekk, og deretter aktivér `ktls`-eigenskapen i Linux-bygginga:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Etter å ha sett `alpn_protocols` i rustls-konfigurasjonen, kan ein hente forhandlingsresultatet ved handslag:

```rust
let proto = tls.alpn_protocol();
```

## Deling av lesing og skrive

Etter fullført handslag kan `TlsStream` delast i to halvdelar, slik at lesing og skrive kan gå kvar for seg:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tek berre éin `FnOnce(S) -> (R, W)`, slik at TLS-laget ikkje er avhengig av spesifikke socket-typer; kva som helst closure som kan dele transporten vil gjere.

Begge halvdelar deler TLS-tilstand og enkelskjermlåsar i begge retningar: lesing av kryptotekst okkuperer berre leselåsen, sending av rekkjer okkuperer berre skrivelåsen, og medan éin ende ventar på nettet kan den andre enda framleis sende. Kvar halvdel gjev `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`. ALPN etter splitt svarast med eitt bytte cache; protkollar utanom `h2` og `http/1.1` rapporterst berre av `TlsStream` før splitt.

Følgjande fullt køyrbart døme svarer til `examples/tls_echo.rs`:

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
