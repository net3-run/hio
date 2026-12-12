[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS plast v hio. Neposredno poganja stanje brez buferja knjižnice [rustls](https://docs.rs/rustls), ki deluje na poljubnem pretoku `AsyncReadRent + AsyncWriteRent` in več ne ohranja stalnih 16 KB oddajno-prejemnih buferjev na vsako povezavo.

Šifrirani podatki se preberejo v blok predpomnilniškega skladišča in se na licu mesta predajo rustls za obdelavo; razkodirani nesifrirani podatki se neposredno zapišejo v predpomnilnik klicatelja; blok se takoj vrne v skladišče, ko se izčrpa. Neaktivne ohranjajoče povezave ne uporabljajo nobenega bloka predpomnilnika, upraviteljsko stanje pa znaša približno 1,2 KB.

Ko na Linuxu omogočimo funkcijo `ktls`, se ob zaključku izmenjave roke oddajno-prejemni ključi predajo jedru: zaščita zapiskov se prenese v vtič, upraviteljski TLS spomin pade na 0, pošiljalci brez kopiranja, kot je `send_file`, pa lahko neposredno delujejo na šifrirani povezavi.

## Ključne lastnosti

- Stanje brez buferja: povezava ohranja samo stanje in tablo ključev rustls, brez rastočega dvojnega zapiskovskega buferja.
- Ničelna poraba v mirovanju: šifrirano okno (`rx_buf`) in začasni nesifrirani podatki (`PlainBuf`) sta dva neodvisna bloka, pridobljena po potrebi; ko se vsako izprazni ali je v mirovanju, se takoj vrne v `BufPool`, `live_block_cnt` pa se povrne na 0; šifrirano okno raste po potrebi od 4 KB navzgor.
- Pretokovno branje in pisanje na ravni zapiskov: vsako branje ali pisanje obdeluje en zapis, veliki buferji se samodejno delijo, preostali nesifrirani podatki iz majhnih buferjev pa se začasno shranijo do naslednjega branja.
- Čisto polovično zaprtje: `shutdown` v upraviteljski poti najprej pošlje `close_notify`, nato zapre spodnjo oddajno smer; po zaprtju na drugi strani branje vrne 0, prekinjen pa poroči `UnexpectedEof`.
- Prenos na jedro: pod funkcijo `ktls` se samodejno zazna jedrski modul `tls`; ob zaključku izmenjave roke in brez preostalih podatkov se preklopi na jedro, če jedra ne podpira pa se brez motenj ostane v upraviteljskem načinu.
- Neposredno posredovanje gonila: `TlsStream` posreduje `AsDriverSock`, `hio_fs::send_file` pa lahko neposredno piše na TLS pretok.
- ALPN dogovarjanje: `alpn_protocol` vrne aplikacijski protokol, izbran med izmenjavo roke; `h2` in `http/1.1` se shranita kot enobajtna oznaka in sta prebrana tudi po prenosu na jedro.
- Celodupleksna razdelitev: `into_split_with` po zaprti funkciji, ki jo zagotovi klicatelj, razdeli povezavo na bralno in pisalno polovico; obe strani delita isto TLS stanje, vsaka smer ima jedrski zaklep, branje in pisanje pa lahko napredujeta hkrati.

## Semantika po prenosu na jedro

Po predaji zaščite zapiskov jedru upraviteljski način ne razlaga več nobenega TLS zapiska, kar povzroča tri razlike:

- Če prenos ne podpira krmilnega sporočila `TLS_GET_RECORD_TYPE` (cmsg pri `recvmsg`), bodo krmilni zapiski po izmenjavi roke (npr. TLS 1.3 `NewSessionTicket`, `close_notify`) povzročili, da jedrsko branje neuspe s `EIO`, namesto da bi se vrnilo kot nesifrirani podatki. Strežnik po prenosu na jedro, kjer druga stran bere z navadnim `recv`/`read`, naj nastavi `send_tls13_tickets = 0`.
- Jedro ne more samostojno izдати `close_notify`; `shutdown` po prenosu opravi samo polovično zaprtje TCP.
- Posodobitev ključev (KeyUpdate) in predpomnilnik sejiških vstopnic se sprosta skupaj s upraviteljskim stanjem in se po prenosu na jedro ne vzdržuje več.

## Struktura modulov

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ter gonilo stanja.
- `src/ktls.rs`: čista Rust pretvorba prometovnih ključev v `KtlsKey` ter zaznavanje zgornjega protokola jedrskega modula `tls` na Linuxu.
- `src/error.rs`: `TlsError` in preslikava v `io::Error`.
- `examples/tls_echo.rs`: celotna ponazoritev izmenjave roke, odmeva in zapiranja.

## Uporaba

Stran odjemalca uporabi `TlsConnector::connect`, stran strežnika pa `TlsAcceptor::accept`. Oba sprejmata poljuben pretok, ki implementira `TlsIo`, in lahko delita isti `BufPool`.

Za omogočitev prenosu na jedro najprej omogočite izvoz ključev, nato pa v Linux gradnji omogočite funkcijo `ktls`:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Po nastavitvi `alpn_protocols` v konfiguraciji rustls lahko ob koncu izmenjave roke povprašate po rezultatu dogovarjanja:

```rust
let proto = tls.alpn_protocol();
```

## Razdelitev branja in pisanja

Po zaključku izmenjave roke lahko `TlsStream` razdelimo na polovici, da branje in pisanje napredujeta samostojno:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` sprejme le eno `FnOnce(S) -> (R, W)`, zato TLS plast ni odvisna od specifične vrste vtiča; ustreza katera koli zaprta funkcija, ki razdeli prenos.

Obe polovici delita TLS stanje in jedrska zaklepa za obe smeri: branje šifriranih podatkov zasede le bralni zaklep, oddajanje zapiskov le pisalni zaklep, zato lahko, ko ena konca čaka na omrežje, druga še vedno oddaja. Vsaka polovica ponuja `is_ktls_offloaded`, `user_tls_size` in `alpn_protocol`. ALPN po razdelitvi odgovori enobajtanski predpomnilnik; protokoli, ki niso `h2` ali `http/1.1`, se pred razdelitvijo poročajo le prek `TlsStream`.

Spodaj je celotna izvedljiva ponazoritev, ki ustreza `examples/tls_echo.rs`:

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
