[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio TLS slānis. Tas tieši dzina [rustls](https://docs.rs/rustls) bezbufera stāvvilktāju, darbojas uz jebkuras `AsyncReadRent + AsyncWriteRent` plūsmas un vairs neatliek pastāvīgu 16 KB saņemšanas/sūtīšanas buferi katram savienojumam.

Šifrētie dati, ielasīti vienā bufera pulka blokā, uz vietas tiek nodoti rustls apstrādei, atšifrētie dati tieši rakstāmi izsaucēja buferā; tiklīdz bloks ir izmantots, tas tūlīt atgriežas pulkā. Bezdarbībā esošas glābšanas savienojumi neaizņem nekādu bufera pulka bloku; lietotāja režīma stāvvilktājs ir aptuveni 1.2 KB.

Linux vidē, ieslēdzot `ktls` īpašību, tiklīdz rokasspiediens ir pabeigts, saņemšanas/sūtīšanas atslēgas tiek nodotas kodolam: ierakstu aizsardzība pārnāk uz ligzdu, lietotāja režīma TLS atmiņa samazinās līdz 0, un `send_file` u. c. nulles kopijas sūtītāji var tieši darboties uz šifrētā savienojuma.

## Galvenās īpašības

- Bezbufera stāvvilktājs: savienojums saglabā tikai rustls stāvokli un atslēgu tabulu, bez pieaugoša ierakstu dubultbufera.
- Nulles aizslodze bezdarbībā: šifrēto datu logiņš (`rx_buf`) un pagaidu atšifrētie dati (`PlainBuf`) ir divi neatkarīgi pieprasījuma bloki, kas katrs, tiklīdz iztukšoti vai bezdarbojoši, tūlīt atgriežas `BufPool`; `live_block_cnt` atgriežas pie 0; šifrēto datu logiņš aug no 4 KB pēc pieprasījuma.
- Ierakstu līmeņa plūstoša lasīšana un rakstīšana: viena lasīšanas/rakstīšanas operācija apstrādā vienu ierakstu, lieli buferi tiek automātiski sadalīti, mazo bufferu atlikušie atšifrētie dati tiek pagaidu glabāti nākamajai lasīšanai.
- Tīra daļēja slēgšana: lietotāja režīma ceļa `shutdown` vispirms nosūta `close_notify`, pēc tam aizver apakšējā līmeņa rakstīšanas virzienu; pretendentu pusei aizverot, lasīšana atgriež 0, nogrieztos gadījumā tiek ziņots par `UnexpectedEof`.
- Pārnēsāšana uz kodolu: `ktls` īpašībā automātiski tiek izpētīts kodola `tls` modulis, rokasspiedienam pabeidzoties un nebūt paliekot datiem, pārslēdzas uz kodolu; ja kodols to neatbalsta, bezšuvju paliek lietotāja režīmā.
- Caurlaišanas vadītājs: `TlsStream` pārsūta `AsDriverSock`, `hio_fs::send_file` var tieši rakstīt uz TLS plūsmas.
- ALPN saruna: `alpn_protocol` atgriež rokasspiedienā izvēlēto lietojumprotokolu; `h2` un `http/1.1` tiek glabāti kā viena bīte marķieris, pēc kodola pārnēsāšanas joprojām izlasāmi.
- Pilnīgās dubultvirziena sadalīšana: `into_split_with` saskaņā ar izsaucēja sniegto slēdzes funkciju savienojumu sadala divās pusēs — lasīšanai un rakstīšanai, abas puses dalās ar vienu un to pašu TLS stāvokli, katram virzienam viena vienkodola durvis, lasīšana un rakstīšana var vienlaicīgi turpināties.

## Semantika pēc kodola pārnēsāšanas

Ierakstu aizsardzībai nododot kodolam, lietotāja režīmā vairs netiek analizēts neviens TLS ieraksts, kā rezultātā rodas trīs atšķirības:

- Ja pārsūtīšanas kanals neatbalsta `TLS_GET_RECORD_TYPE` vadības ziņojumu (`recvmsg` cmsg), vadības ieraksti pēc rokasspiediena (piem., TLS 1.3 `NewSessionTicket`, `close_notify`) padarīs kodola lasīšanu kļūdainu ar `EIO`, nevis atgriezinās kā atšifrēti dati. Pārnēsāta servera gadījumā, ja pretendentu puse lasa ar parastu `recv`/`read`, ir jāiestata `send_tls13_tickets = 0`.
- Kodols nespēj aktīvi nosūtīt `close_notify`, pārnēsāta `shutdown` veic tikai TCP daļēju slēgšanu.
- KeyUpdate un sesijas bilietes kešatmiņa tiek atbrīvota kopā ar lietotāja režīma stāvvilktāju, pēc pārnēsāšanas vairs netiek uzturēta.

## Moduļu struktūra

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` un stāvvilktāja vadība.
- `src/ktls.rs`: tīkla straumes atslēgu pārvēršana uz `KtlsKey` tīrā Rust, kā arī Linux kodola `tls` augstākā līmeņa protokola izpēte.
- `src/error.rs`: `TlsError` un tā kartēšana uz `io::Error`.
- `examples/tls_echo.rs`: pilna rokasspiediena, atspoguļošanas un slēgšanas demonstrācija.

## Lietošana

Klients izmanto `TlsConnector::connect`, serveris izmanto `TlsAcceptor::accept`. Abi pieņem jebkuru plūsmu, kas implementē `TlsIo`, un var dalīties ar vienu un to pašu `BufPool`.

Lai aktivizētu kodola pārnēsāšanu, vispirms jāieslēg atslēgu ekstrakcija, pēc tam Linux kompilācijā jāaktivizē `ktls` īpašība:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Pēc `alpn_protocols` iestatīšanas rustls konfigurācijā, rokasspiedienam beidzoties, var izprast sarunas rezultātu:

```rust
let proto = tls.alpn_protocol();
```

## Lasīšanas un rakstīšanas sadalīšana

Pēc rokasspiediena pabeigšanas `TlsStream` var sadalīt divās pusēs, lai lasīšana un rakstīšana varētu atsevišķi turpināties:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` pieņem tikai vienu `FnOnce(S) -> (R, W)`, tāpēc TLS slānis nav atkarīgs no konkrētas ligzdas tipa, jebkura slēdzes funkcija, kas spēj sadalīt pārsūtīšanas kanalu, ir piemērota.

Abas puses dalās ar TLS stāvokli un vienkodola durvju pāri divos virzienos: šifrēto datu lasīšana aizņem tikai lasīšanas durvis, ierakstu sūtīšana aizņem tikai rakstīšanas durvis, kamēr viena puse gaida tīkla, otra puse var turpināt sūtīt. Katra puse nodrošina `is_ktls_offloaded`, `user_tls_size` un `alpn_protocol`. Pēc sadalīšanas ALPN atbilst no viena bītes kešatmiņas, protokoli ārpus `h2` un `http/1.1` tiek ziņoti tikai pirms sadalīšanas no `TlsStream`.

Šeit ir pilns izpildāms piemērs, kas atbilst `examples/tls_echo.rs`:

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
