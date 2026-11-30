[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS sloj hio-a. Direkčno upravlja neubuferskim automatom stanja [rustls](https://docs.rs/rustls), radi na bilo kojoj `AsyncReadRent + AsyncWriteRent` struji i više ne zadržava rezidentne 16 KB primaoposlatne bufere po vezi.

Cifrovani podaci se učitavaju u blok iz bazena bufera, a zatim se in-place predaju rustls-u za obradu; dešifrovani otvoreni tekst se izravno upisuje u bufer pozvajućeg. Blok se čim se potroši odmah vraća u bazen. Neaktivna vezanja za održavanje veze ne zauzimaju ni jedan blok bufera; korisnički automat stanja zauzima oko 1,2 KB.

Nakon uključivanja značajke `ktls` na Linuxu, čim se rukovanje završi, ključevi za primanje i poslanje predaju se jezgri: zaštita zapisa prelazi u utičnicu, korisnički TLS memorijski potrošnji pada na 0, a slonaši s nultim kopiranjem poput `send_file` mogu izravno djelovati na već enkriptirane veze.

## Glavne značajke

- Neubuferski automat stanja: veza zadržava samo stanje i tablicu ključeva rustls-a, bez rastezljivog dvostrukog zapisa u bufferu.
- Nulta zauzetost u mirovanju: prozor cifrovanog teksta (`rx_buf`) i privremeni otvoreni tekst (`PlainBuf`) su dva nezavisna bloka po zahtjevu; svaki se odmah vraća u `BufPool` kad se isprazni ili kad je neaktivan, `live_block_cnt` se vraća na 0; prozor cifrovanog teksta raste po zahtjevu od 4 KB.
- Streamovski čitanje i pisanje na razini zapisa: jedna operacija čitanja ili pisanja obrađuje jedan zapis, veliki bufferi se automatski dijele, a ostaci otvorenog teksta iz manjeg buffera privremeno se spremaju za sljedeće čitanje.
- Čisto poluzatvaranje: `shutdown` na korisničkoj putanji prvo šalje `close_notify`, zatim zatvara donji sloj za pisanje; nakon što druga strana zatvori, čitanje vraća 0, a presjek rezultira u `UnexpectedEof`.
- Prijenos u jezgru: značajka `ktls` automatski detektira jezgrin `tls` modul; nakon završetka rukovanja i uz odsutnost ostataka podataka, sustav se prebacuje na jezgru; ako jezgra ne podržava, bez prijelaza ostaje na korisničkoj razini.
- Probijajući vozač: `TlsStream` forwardira `AsDriverSock`, a `hio_fs::send_file` može izravno pisati na TLS struji.
- ALPN pregovaranje: `alpn_protocol` vraća aplikacijski protokol odabran tijekom rukovanja; `h2` i `http/1.1` spremaju se kao jednoznakovna oznaka, čitljiva i nakon prijenosa u jezgru.
- Pun duplex razdvajanje: `into_split_with` pomoću zatvarača koje pozvatelj osigura dijeli vezu na čitani i pisani dio, obje strane dijele isti TLS status, svaki smjer ima jednu jednobrojnu kocku, čitanje i pisanje mogu napredovati istodobno.

## Semantika nakon prijenosa u jezgru

Nakon što zaštita zapisa prijeđe u jezgru, korisnička razina više ne dekodira nijedan TLS zapis, čime nastaju tri razlike:

- Ako prijenos ne podržava upravljačke poruke `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg), upravljački zapisi nakon rukovanja (npr. TLS 1.3 `NewSessionTicket`, `close_notify`) uzrokovat će da jezgreno čitanje ne uspije s `EIO`, a ne da se vrate kao otvoreni tekst. Server nakon prijenosa, ako klijent čita običnim `recv`/`read`, treba postaviti `send_tls13_tickets = 0`.
- Jezgra ne može proaktivno emitirati `close_notify`; `shutdown` nakon prijenosa obavlja samo TCP poluzatvaranje.
- KeyUpdate i keš sesija biljeta oslobađaju se zajedno s korisničkim automatom stanja; nakon prijenosa više se ne održavaju.

## Struktura modula

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` te vođenje automata stanja.
- `src/ktls.rs`: čista Rust konverzija prometnih ključeva u `KtlsKey` te detekcija Linux jezgornog gornjeg sloja protokola `tls`.
- `src/error.rs`: `TlsError` te preslikavanje na `io::Error`.
- `examples/tls_echo.rs`: potpuna demonstracija rukovanja, eha i zatvaranja.

## Upotreba

Klijent koristi `TlsConnector::connect`, server koristi `TlsAcceptor::accept`. Oba primaju bilo koju struju koja implementira `TlsIo` i mogu dijeliti isti `BufPool`.

Za uključivanje prijenosa u jezgru, prvo omogući izdvajanje ključeva, zatim u Linux izgradnji uključi značajku `ktls`:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Nakon postavljanja `alpn_protocols` u rustls konfiguraciji, nakon završetka rukovanja može se upitati o rezultatima pregovaranja:

```rust
let proto = tls.alpn_protocol();
```

## Razdvajanje čitanja i pisanja

Nakon rukovanja `TlsStream` se može podijeliti na dva dijela, omogućujući da čitanje i pisanje napreduju zasebno:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` prihvaća samo jedan `FnOnce(S) -> (R, W)`, stoga TLS sloj ne ovisi o konkretnom tipu utičnice; bilo koji zatvarač koji može podijeliti prijenos je prihvatljiv.

Oba dijela dijele TLS stanje i jednobrojne kocke za oba smjera: čitanje cifrovanog teksta zauzima samo čitačku kocku, slanje zapisa zauzima samo pisačku kocku; dok jedna strana čeka mrežu, druga može i dalje slati. Svaki dio osigurava `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`. ALPN nakon razdvajanja odgovara jednoznakovni keš; protokoli osim `h2` i `http/1.1` izvijestavaju se isključivo preko `TlsStream` prije razdvajanja.

Sljedeći potpuno pokretan primjerak odgovara `examples/tls_echo.rs`:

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
