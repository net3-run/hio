[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Shtresa TLS e hio-s. Ajo drejton direkt makinën e gjendjes pa buferim të [rustls](https://docs.rs/rustls), e cila ekzekutohet mbi çdo rrjedhë `AsyncReadRent + AsyncWriteRent`, pa mbajtur më buferë 16 KB marrjeje/dërgimi për secilë lidhje.

Teksti i koduar lexohet në një bllok të pjatës së buferit dhe i dorëzohet në vend për t'u përpunuar nga rustls; teksti i zbuluar shkruhet direkt në buferin e thirrësit; blloku kthehet menjëherë në pjatë sapo të mbarohet. Lidhjet e papërdorura me ruajtje aktiviteti nuk zënë asnjë bllok buferi; makina e gjendjes në hapësirën e përdoruesit është rreth 1.2 KB.

Në Linux, me veçorinë `ktls` të aktivizuar, sapo të përfundojë dorëzimi, çelësat për marrje dhe dërgim i dorëzohen kernel-it: mbrojtja e regjistrimeve kalon në skoket, memoria TLS në hapësirën e përdoruesit bie në 0, dhe dërguesit pa kopjim si `send_file` mund të veprojnë direkt mbi lidhjen e koduar.

## Veçoritë kryesore

- Makinë gjendjeje pa buferim: lidhja ruan vetëm gjendjen dhe tabelën e çelësave të rustls, pa bufer dyfish të rritshëm të regjistrimeve.
- Zënie zerë kur është bosh: dritarja e koduar (`rx_buf`) dhe teksti i zbuluar në përkohje (`PlainBuf`) janë dy blloqe të pavarura të kërkuara sipas nevojes, secili kthehet menjëherë në `BufPool` sapo të zbrazet ose të jetë bosh, `live_block_cnt` rikthehet në 0; dritarja e koduar rritet sipas nevojes nga 4 KB.
- Lexim/shkrim me rrjedhje në nivel regjistrimi: një lexim/shkrim përpson një regjistrim, buferët e mëdhenj ndahen automatikisht, mbetja e tekstit të zbuluar nga buferë të vegjël ruhet për leximin tjetër.
- Mbyllje e pastër gjysmë: `shutdown` në rrugën e hapësirës së përdoruesit dërgon fillimisht `close_notify` pastaj mbyll drejtimin e shkruar nën; pas mbylljes nga ana tjetër, leximi kthen 0, ndërprerja raporton `UnexpectedEof`.
- Zgjidhje në kernel: me veçorinë `ktls`, automatikisht zbulon modulín `tls` të kernel-it, kalon në kernel sapo dorëzimi të përfundojë dhe të mos ketë të dhëna të mbetura; nëse kernel-i nuk e mbështet, rrah pa problem në hapësirën e përdoruesit.
- Drejtues me kalim: `TlsStream` përparëson `AsDriverSock`, `hio_fs::send_file` mund të shkruajë direkt mbi rrjedhjen TLS.
- Negociim ALPN: `alpn_protocol` kthen protokolin aplikativ të zgjedhur në dorëzim; `h2` dhe `http/1.1` ruhen në një shenjë një bajtesh, mund të lexohen edhe pas zgjidhjes në kernel.
- Ndarje me dyfisha rrjedhje: `into_split_with` e ndan lidhjen në gjysmë leximi dhe gjysmë shkruar me anë të funksionit që i ofron thirrësi, të dyja anët përdorin të njëjtën gjendje TLS, një portë një-bërës në secilën drejtim, leximi dhe shkrimi mund të avancojnë bashkëkohësisht.

## Sematike pas zgjidhjes në kernel

Pas dorëzimit të mbrojtjes së regjistrimeve te kernel-i, hapësira e përdoruesit nuk përpson më asnjë regjistrim TLS, nga e cila lindin tre dallime:

- Nëse transporti nuk e mbështet mesazhin e kontrolit `TLS_GET_RECORD_TYPE` (cmsg `recvmsg`), regjistrimet e kontrolit pas dorëzimit (si `NewSessionTicket` dhe `close_notify` të TLS 1.3) do të bëjnë leximin e kernel-it të dështojë me `EIO`, në vend që të kthehen si tekst i zbuluar. Në anën servere të zgjidhur në kernel, nëse ana tjetër lexon me `recv`/`read` të thjeshtë, duhet të caktohet `send_tls13_tickets = 0`.
- Kernel-i nuk mund të dërgojë në mënyrë të vetëdijshme `close_notify`, `shutdown` pas zgjidhjes bën vetëm mbyllje gjysmë TCP.
- KeyUpdate dhe rrjetja e biletave të seancës lirohen bashkë me makinën e gjendjes në hapësirën e përdoruesit, nuk ruhen më pas zgjidhjes.

## Struktura e moduleve

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` dhe drejtuesi i makinës së gjendjes.
- `src/ktls.rs`: konvertimi i pastër Rust nga çelësat e trafikut te `KtlsKey`, si dhe zbulimi i protokollit të shtresës së sipërme të `tls` në kernel-in Linux.
- `src/error.rs`: `TlsError` dhe hartimi te `io::Error`.
- `examples/tls_echo.rs`: shembull i plotë i dorëzimit, përgjigjes me zë dhe mbylljes.

## Përdorim

Klienti përdor `TlsConnector::connect`, serveri përdor `TlsAcceptor::accept`. Të dyja pranojnë çdo rrjedhë që zbaton `TlsIo` dhe mund të ndajnë të njëjtën `BufPool`.

Për të aktivizuar zgjidhjen në kernel, më parë hapni ekstraktimin e çelësave, pastaj aktivizojeni veçorinë `ktls` në ndërtimin Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Pas caktimit të `alpn_protocols` në konfigurimin e rustls, mund të kërkojeni rezultatit e negociimit pas dorëzimit:

```rust
let proto = tls.alpn_protocol();
```

## Ndarje leximi/shkrimi

Pas dorëzimit, `TlsStream` mund të ndahet në dy gjysma, duke lejuar leximin dhe shkrimin të avancojnë çdo të vetmi:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` pranon vetëm një `FnOnce(S) -> (R, W)`, prandaj shtresa TLS nuk varet nga llojet e skokave konkrete, çdo funksion që mund të ndajë transportin është i mjaftueshëm.

Të dy gjysmat ndajnë gjendjen TLS dhe portët një-bërës në të dy drejtimet: leximi i koduar zënë vetëm portën e leximit, dërgimi i regjistrimeve zënë vetëm portën e shkruar, kur një fund pret rrjetin fundi tjetër mund ende të dërgojë. Çdo gjysmë ofron `is_ktls_offloaded`, `user_tls_size` dhe `alpn_protocol`. ALPN-i pas ndarjes përgjigjet nga një kach një bajtesh, protokole të tjera veq `h2` dhe `http/1.1` raportohen vetëm nga `TlsStream` para ndarjes.

Shembulli i plotë ekzekues që më poshtë korrespondon me `examples/tls_echo.rs`:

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
