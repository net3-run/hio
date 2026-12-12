[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS sloj za hio. Direktno pokreće nebuferisanu mašinu stanja biblioteke [rustls](https://docs.rs/rustls), radi iznad svakog `AsyncReadRent + AsyncWriteRent` toka i više ne zadržava stalno rezervisani 16 KB primaoca i emitera po vezi.

Šifrtекst se čita u blok buferskog bazena i na licu mesta se preda rustls-u za obradu; dešifrovani običan tekst se direktno upisuje u bufer pozivaoca; čim se blok iscrpi, odmah se vraća u bazen. Praza keep-alive veza ne zauzima nijedan blok bufera; mašina stanja u korisničkom prostoru iznosi oko 1,2 KB.

Nakon uključivanja `ktls` karakteristike na Linuxu, čim se handshake završi, ključevi za slanje i primanje se prebacuju jezgru: zaštita TLS zapisa se premešta u soket, memorija TLS-a u korisničkom prostoru pada na 0, a slalacije bez kopiranja poput `send_file` mogu direktno da rade na šifrovanoj vezi.

## Osnovne karakteristike

- Nebuferisana mašina stanja: veza zadržava samo stanje i tabelu ključeva rustls-a, bez rastaćeg dvostrukog bufera zapisa.
- Nula zauzimanja u praznom hodu: prozor šifrtекsta (`rx_buf`) i privremeni običan tekst (`PlainBuf`) su dva nezavisna bloka koji se dodeljuju po potrebi; kada se isprazne ili budu slobodni, odmah se vraćaju u `BufPool`, a `live_block_cnt` se vraća na 0; prozor šifrtекsta raste po potrebi od 4 KB.
- Strimovski čitanje i pisanje na nivou zapisa: svaka operacija čitanja/pisanja obrađuje jedan zapis, veliki buferi se automatski seku, a preostali običan tekst iz malih bufera se privremeno čuva za sledeće čitanje.
- Čisto polu-zatvaranje: `shutdown` u korisničkom prostoru prvo šalje `close_notify`, zatim zatvara donji sloj u smeru pisanja; nakon što strana zatvori, čitanje vraća 0, a prekid vraća `UnexpectedEof`。
- Prenos na jezgro: pod `ktls` karakteristikom automatski se detektuje `tls` modul u jezgru; kad se handshake završi i nema preostalih podataka, prelazi se na jezgro; ako jezgro ne podržava, ostaje u korisničkom prostoru bez prekida.
- Prozirni pogon: `TlsStream` prosleđuje `AsDriverSock`, a `hio_fs::send_file` može direktno da piše na TLS tok.
- ALPN pregovaranje: `alpn_protocol` vraća aplikacioni protokol izabran tokom handshakа; `h2` i `http/1.1` se čuvaju u jednojbajtnoj oznaci, dostupnoj i nakon prenosa na jezgro.
- Pun duplex podela: `into_split_with` deli vezu na čitalačku i pisačku polovinu prema closure-u koji pozivaoc dostavi; obe strane dele isto TLS stanje, sa jednobrojnom bravom po smeru, pa čitanje i pisanje mogu istovremeno da napreduju.

## Semantika nakon prenosa na jezgro

Nakon što se zaštita zapisa preda jezgru, korisnički prostor ne dekoduje nijedan TLS zapis, zbog čega nastaju tri razlike:

- Ako transport ne podržava `TLS_GET_RECORD_TYPE` kontrolne poruke (`recvmsg` cmsg), kontrolni zapisi nakon handshakа (npr. TLS 1.3 `NewSessionTicket`, `close_notify`) uzrokovali će da čitanje jezgra ne uspe sa `EIO`, umesto da ih vrati kao običan tekst. Nakon prenosa na jezgro, ako strana čita običnim `recv`/`read`, treba postaviti `send_tls13_tickets = 0`.
- Jezgro ne može aktivno da pošalje `close_notify`; `shutdown` nakon prenosa radi samo TCP polu-zatvaranje.
- KeyUpdate i keš sestijskih kartica se oslobađaju zajedno sa mašinom stanja u korisničkom prostoru; nakon prenosa na jezgro više se ne održavaju.

## Struktura modula

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` i pogon mašine stanja.
- `src/ktls.rs`: čista Rust konverzija saobraćajnih ključeva u `KtlsKey`, kao i detekcija `tls` protokola gornjeg sloja u Linux jezgru.
- `src/error.rs`: `TlsError` i mapiranje na `io::Error`.
- `examples/tls_echo.rs`: kompletna demonstracija handshakа, eha i zatvaranja.

## Korišćenje

Klijent koristi `TlsConnector::connect`, a server `TlsAcceptor::accept`. Oba prihvataju bilo koji tok koji implementira `TlsIo` i mogu deliti isti `BufPool`.

Da bi se uključio prenos na jezgro, prvo uključite ekstrakciju ključeva, zatim u Linux build-u uključite `ktls` karakteristiku:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Nakon postavljanja `alpn_protocols` u rustls konfiguraciji, nakon handshakа možete upitati rezultat pregovora:

```rust
let proto = tls.alpn_protocol();
```

## Podela čitanja/pisanja

Nakon završavanja handshakа, `TlsStream` se može podeliti na dve polovine, da čitanje i pisanje napreduju svako zasebno:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` prihvata samo jedan `FnOnce(S) -> (R, W)`, pa TLS sloj ne zavisi od konkretnog tipa soketa – bilo koji closure koji može podeliti transport funkcioniše.

Dve polovine dele TLS stanje i jednobrojne brave po oba smera: čitanje šifrtекsta zauzima samo čitalačku bravu, slanje zapisa zauzima samo pisačku bravu, pa dok jedna strana čeka mrežu, druga može i dalje da šalje. Svaka polovina pruža `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`. ALPN nakon podelе se odgovara iz jednojbajtne keš memorije; protokoli osim `h2` i `http/1.1` izveštavaju se samo pre podelе, putem `TlsStream`.

Sledeći kompletan pokretni primer odgovara `examples/tls_echo.rs`:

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
