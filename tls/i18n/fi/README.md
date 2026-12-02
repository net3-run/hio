[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio:n TLS-kerros. Se ajaa suoraan [rustls](https://docs.rs/rustls):n puhvelitonta tilakoneen millä tahansa `AsyncReadRent + AsyncWriteRent`-virtauksella, eikä enää varaa pysyvää 16 kt:n lähetys- ja vastaanotopuhvellia yhteyttä kohden.

Kun salattu data luetaan puhvellipoolin lohkoon, se annetaan siirtäen rustls:n käsittelyyn; salauksen purkama avainteksti kirjoitetaan suoraan kutsujan puhveliin. Lohko palautetaan pooliin heti, kun se on täynnä. Tyhjällä olevat keep-alive-yhteydet eivät vie yhtään puhvelilohkoa; käyttötason tilakone on noin 1,2 kt.

Linuxissa, kun `ktls`-ominaisuus on käytössä, heti kun käpistely on valmis, lähetys- ja vastaanotusräydät luovutetaan ytimelle: tallennussuojaus siirretään sokkeliin, käyttötason TLS-muisti laskee nollaan, ja nollakopiointilähteet kuten `send_file` voivat toimia suoraan salatussa yhteydessä.

## Keskeiset ominaisuudet

- Puhveliton tilakone: yhteys säilyttää ainoastaan rustls:n tilan ja räydätaulun – skaalautuvaa tallennusdubluupuhevelliä ei ole.
- Nollakustannus tyhjällä: salattu ikkuna (`rx_buf`) ja väliaikainen avainteksti (`PlainBuf`) ovat kaksi erillistä tarpeen mukaan varattavaa lohkoa. Kumpi tahansa palautetaan heti `BufPool`-pooliin, kun se on tyhjennetty tai tyhjillään, jolloin `live_block_cnt` palaa nollaan; salattu ikkuna kasvaa tarpeen mukaan 4 kt:stä alkaen.
- Tallennetasoiset virratut luku- ja kirjoitusoperaatiot: yksittäinen luku tai kirjoitus käsittelee yhden tallennuksen, suuria puhvelleja jaetaan automaattisesti, ja pienten puhvellien jäljellä oleva avainteksti siirretään seuraavaan lukuun.
- Puhtaat puolikasulkemiset: käyttötason polun `shutdown` lähettää ensin `close_notify`:n ja sulkee sitten perustason kirjoitussuunnan; kun vastapuoli sulkee yhteyden, luku palauttaa 0, ja katkeama palauttaa virheen `UnexpectedEof`.
- Ytimen offload: `ktls`-ominaisuus tunnistaa automaattisesti ytimen `tls`-moduulin. Kun käpistely on valmis eikä jäljellä ole dataa, yhdeys kytketään ytimeen; jos ydin ei tue, pysytään käyttötasolla sujuvasti.
- Läpäysajaustaja: `TlsStream` siirtää `AsDriverSock`:n eteenpäin, joten `hio_fs::send_file` voi kirjoittaa suoraan TLS-virtaukselle.
- ALPN-neuvottelu: `alpn_protocol` palauttaa käpistyksessä valitun sovellusprotokollan; `h2` ja `http/1.1` tallennetaan yhden byteen merkkiin, joka on luettavissa myös ytimen offloadin jälkeen.
- Täyden duplexin jako: `into_split_with` jakaa yhteyden luku- ja kirjoituspuoliksi kutsujan antaman sulkusarkkeen avulla; molemmat puolet jakavat saman TLS-tilan, ja kummassakin suunnassa on yksiydyslukko, jotta luku ja kirjoitus voivat etennä samanaikaisesti.

## Semantiikka ytimen offloadin jälkeen

Kun tallennussuojaus on luovutettu ytimelle, käyttötaso ei enää jäsennä TLS-tallennuksia, minkä vuoksi syntyy kolme eroa:

- Jos siirto ei tue `TLS_GET_RECORD_TYPE`-ohjausviestiä (`recvmsg` cmsg), käpistyksen jälkeiset ohjaustallennukset (kuten TLS 1.3:n `NewSessionTicket` tai `close_notify`) aiheuttavat ytimen lukemisen epäonnistumisen `EIO`-virheellä, eikä niitä palauteta avaintekstinä. Jos offloadatun palvelimen vastapuoli lukee tavallisella `recv`/`read`-operaatiolla, aseta `send_tls13_tickets = 0`.
- Ydin ei voi aktiivisesti lähettää `close_notify`:ä; offloadatun `shutdown`:n tekemä toiminta on yksinomaan TCP-puolisulke.
- KeyUpdate ja istuntolippujen välimuisti vapautuvat käyttötason tilakoneen kanssa; offloadin jälkeen niitä ei enää ylläpidetä.

## Moduulirakenne

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ja tilakoneen ajaustaja.
- `src/ktls.rs`: Liikennräydien muunnos `KtlsKey`:ksi puhtaalla Rustilla sekä Linux-ytimen `tls`-ylätason protokollan tunnistus.
- `src/error.rs`: `TlsError` ja sen kartoitus `io::Error`:ksi.
- `examples/tls_echo.rs`: Käpistyksen, toiston ja sulkemisen kokonaisvaltainen esittely.

## Käyttö

Asiakas käyttää `TlsConnector::connect`:tä, palvelin `TlsAcceptor::accept`:iä. Molemmat hyväksyvät millä tahansa `TlsIo`:n toteuttavan virtauksen ja voivat jakaa saman `BufPool`-instanssin.

Ytimen offloadin käyttöönottoon ota ensin räydänoito käyttöön, ja sitten ota `ktls`-ominaisuus käyttöön Linux-kompilaatiossa:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Kun `alpn_protocols` on määritetty rustls:n asetukseen, neuvottelutulosta voidaan kysyä heti, kun käpistely on valmis:

```rust
let proto = tls.alpn_protocol();
```

## Lukemisen ja kirjoituksen jako

Käpistyksen jälkeen `TlsStream` voi jakaa kahden puoliksi, jotta luku ja kirjoitus voivat etennä toisistaan riippumatta:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` hyväksyy vain yhden `FnOnce(S) -> (R, W)`-sulkusarkkeen, joten TLS-kerros ei riipu tietystä sokkelityypistä – mikä tahansa siirron jakava sulkusarkki käy.

Molemmat puolet jakavat TLS-tilan sekä molempien suuntien yksiydyslukot: salatun datan lukeminen vie vain lukulukon, tallennusten lähettäminen vain kirjoituslukon, ja toinen puoli voi edelleen lähettää, vaikka toinen odottaa verkkoa. Kumpikin puoli tarjoaa menetelmät `is_ktls_offloaded`, `user_tls_size` ja `alpn_protocol`. Jokaista ALPN:ia vastaa yhden byteen välimuisti; muut protokollat kuin `h2` ja `http/1.1` raportoidaan vain `TlsStream`:n kautta ennen jakoa.

Seuraava täysin suoritettava esimerkki vastaa tiedostoa `examples/tls_echo.rs`:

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
