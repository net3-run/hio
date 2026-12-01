[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio TLS-kiht. See juhib otse [rustls](https://docs.rs/rustls) puhvrideta olekumasinat, mis töötab suvalise `AsyncReadRent + AsyncWriteRent` voo peal, nii et iga ühenduse jaoks ei pea enam püsivalt eraldatama 16 KB suuruseid saatmis- ja vastuvõtupuhvreid.

Šifritekst loetakse puhvripulgi plokki ja antakse kohapeal rustlsile töötlemiseks; dekrüpteeritud lihttekst kirjutatakse otse väljakutsuja puhvrisse. Niipea kui plokk on ära kasutatud, tagastatakse see kohe pulgisse. Jõudeolekus olevad keep-alive-ühendused ei hõlma ühtegi puhvriplokki ja kasutajaruumi olekumasina suurus on umbes 1,2 KB.

Kui Linuxis on lubatud funktsioon `ktls`, antakse saatmise ja vastuvõtu võtmed kohe pärast käepigistuse lõppu tuumale: kirjete kaitse viiakse soklisse, kasutajaruumi TLS-i mälukasutus langeb nullini ja nullkoopiat kasutavad saatjad nagu `send_file` saavad töötada otse krüpteeritud ühendustel.

## Põhiomadused

- Puhvrideta olekumasin: ühendus säilitab ainult rustlsi oleku ja võtmetabeli, kasvavat topeltpuhvrit kirjete jaoks pole.
- Nullkasutus jõudeolekus: šifriteksti aken (`rx_buf`) ja ajutiselt hoitav lihttekst (`PlainBuf`) on kaks eraldi vajaduspõhiselt eraldatavat plokki. Kumbki tagastatakse tühjenemisel või jõudeolekusse jäämisel kohe `BufPool`-ile, `live_block_cnt` langeb tagasi nullini; šifriteksti aken hakkab 4 KB-st ja kasvab vajaduse järgi.
- Kirjetasandi vooglugemine ja -kirjutamine: ühe lugemis- või kirjutustoiminguga töödeldakse ühte kirjet, suured puhvrid jagatakse automaatselt ja väikeste puhvrite korral hoitakse lihtteksti jääk järgmise lugemiseni ajutiselt alles.
- Puhas poolsulgemine: kasutajaruumi teel saadab `shutdown` kõigepealt `close_notify` ja sulgeb seejärel alusvoo kirjutamissuuna; pärast partneri sulgemist tagastab lugemine 0 ja andmete kärpimise korral antakse viga `UnexpectedEof`.
- Tuumale delegeerimine: funktsiooni `ktls` korral tuvastatakse automaatselt tuuma `tls`-mooduli olemasolu; kui käepigistus on lõppenud ja järelejäänud andmeid pole, lülitutakse tuumale. Kui tuum seda ei toeta, jäädakse sujuvalt kasutajaruumi.
- Läbipaistev draiver: `TlsStream` edastab liidese `AsDriverSock` ja `hio_fs::send_file` saab kirjutada otse TLS-voogu.
- ALPN-i läbirääkimised: `alpn_protocol` tagastab käepigistuses valitud rakendusprotokolli; `h2` ja `http/1.1` salvestatakse ühebaidises märgendis ning neid saab lugeda ka pärast tuumale delegeerimist.
- Täisdupleks poolitamine: `into_split_with` jagab ühenduse väljakutsuja antud sulguri abil lugemis- ja kirjutamispooleteks. Mõlemad pooled jagavad sama TLS-i olekut, igal suunal on oma ühetuumaline värav ning lugemine ja kirjutamine saavad edeneda samaaegselt.

## Semantika pärast tuumale delegeerimist

Kui kirjete kaitse on antud tuumale, ei töötle kasutajaruum enam ühtegi TLS-i kirjet, millest tuleneb kolm erinevust:

- Kui ülekandekiht ei toeta `TLS_GET_RECORD_TYPE` kontrollsõnumit (`recvmsg` cmsg), põhjustavad käepigistusejärgsed kontrollkirjed (nt TLS 1.3 `NewSessionTicket` ja `close_notify`) tuuma lugemistoimingu ebaõnnestumise veaga `EIO`, selle asemel et need lihttekstina tagastada. Kui delegeeritud serveri partner kasutab lugemiseks tavalisi `recv`- ja `read`-kutseid, tuleks seada `send_tls13_tickets = 0`.
- Tuum ei saa ise `close_notify`-d saata, seega teeb pärast delegeerimist `shutdown` ainult TCP poolsulgemise.
- `KeyUpdate`-i olek ja seansipiletite vahemälu vabastatakse koos kasutajaruumi olekumasinaga ning pärast delegeerimist neid enam ei hallata.

## Mooduli struktuur

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ja olekumasina draiver.
- `src/ktls.rs`: liiklusvõtmete teisendamine `KtlsKey`-ks puhtas Rustis ning Linuxi tuuma `tls` ülemise kihi protokolli tuvastamine.
- `src/error.rs`: `TlsError` ja selle vastendamine `io::Error`-iga.
- `examples/tls_echo.rs`: täielik käepigistust, kaja ja sulgemist demonstreeriv näide.

## Kasutamine

Klient kasutab `TlsConnector::connect`-i ja server `TlsAcceptor::accept`-i. Mõlemad aktsepteerivad suvalist voogu, mis rakendab `TlsIo`-d, ja võivad jagada sama `BufPool`-i.

Tuumale delegeerimise lubamiseks luba kõigepealt võtmete eraldamine ja seejärel luba Linuxi ehituses funktsioon `ktls`:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Pärast `alpn_protocols` määramist rustlsi konfiguratsioonis saab kohe pärast käepigistuse lõppu pärida läbirääkimiste tulemust:

```rust
let proto = tls.alpn_protocol();
```

## Lugemise ja kirjutamise poolitamine

Pärast käepigistuse lõppu saab `TlsStream`-i jagada kaheks pooeks, et lugemine ja kirjutamine saaksid edeneda eraldi:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` võtab vastu ainult ühe `FnOnce(S) -> (R, W)`, mistõttu TLS-kiht ei sõltu konkreetsest soklitüübist ja sobib iga sulgur, mis suudab ülekande poolitada.

Mõlemad pooled jagavad TLS-i olekut ja mõlema suuna ühetuumalisi väravasid: šifriteksti lugemine hõivab ainult lugemisvärava, kirjete saatmine ainult kirjutusvärava ja kui üks pool ootab võrku, saab teine siiski saata. Mõlemal poolel on `is_ktls_offloaded`, `user_tls_size` ja `alpn_protocol`. Pärast poolitamist vastatakse ALPN-i päringutele ühebaidisest vahemälust; muid protokolle peale `h2` ja `http/1.1` teatab ainult `TlsStream` enne poolitamist.

Allpool olev täielikult käivitatav näide vastab failile `examples/tls_echo.rs`:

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
