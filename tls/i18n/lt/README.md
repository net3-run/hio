[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio TLS sluoksnis. Jis tiesiogiai valdo [rustls](https://docs.rs/rustls) be buferio būsenos mašiną, veikia ant bet kurio `AsyncReadRent + AsyncWriteRent` srauto ir nebepriskiria nuolatinio 16 KB siuntimo bei gavimo buferio kiekvienam sujungimui.

Šifruoti duomenys, išskaityti į buferių baseino bloką, ten pat perduodami rustls apdorojimui, o iššifruotas atvirasis tekstas rašomas tiesiogiai į kviečiančiojo buferį; kai blokas išnaudotas, jis iškart grąžinamas į baseiną. Neaktyvūs išlaikymo sujungimai neužima jokio buferio bloko, naudotojo lygmens būsenos mašina užima apie 1,2 KB.

Įgijus `ktls` ypatybę Linux aplinkoje, pasibaigus rankų suderinimui, siuntimo ir gavimo raktai perduodami branduoliui: įrašų apsauga perkeliamas į ligklidę, naudotojo lygmens TLS atmintis sumažėja iki 0, o `send_file` ir kiti nula kopijavimo siuntikai gali tiesiogiai veikti šifruotą sujungimą.

## Pagrindinės savybės

- Be buferio būsenos mašina: sujungimas tik saugo rustls būseną ir raktų lentelę, nėra plečiamo įrašų dvigubo buferio.
- Nulinis užimtumui atpalaidavus: šifruotų duomenų langelis (`rx_buf`) ir laikinas atvirasis tekstas (`PlainBuf`) – du nepriklausomi, pagal poreikį priskiriami blokai; ištuštėjus ar atpalaidavus, jie iškart grąžinami į `BufPool`, `live_block_cnt` grįžta į 0; šifruotų duomenų langelis auga pagal poreikį nuo 4 KB.
- Įrašų lygmens srautinis skaitymas ir rašymas: vienas skaitymo ar rašymo veiksmas apdoroja vieną įrašą, dideli buferiai automatiškai skaidomi, mažo buferio likutinis atvirasis tekstas laikinai saugomas iki kito skaitymo.
- Švari pusinė uždarimas: naudotojo lygmens kelio `shutdown` pirmiausia siunčia `close_notify`, tada uždaro žemesnį rašymo kryptį; kitai pusei uždengus, skaitymas grąžina 0, nutraukus – praneša `UnexpectedEof`.
- Perkėlimas į branduolį: `ktls` ypatybeje automatiškai aptinkamas branduolio `tls` modulis, rankų suderinimas baigusios ir neturint likučio duomenų, perjungiamas į branduolį; branduolis nepalaiko – sklandžiai lieka naudotojo lygmens.
- Perduodantis variklis: `TlsStream` perduoda `AsDriverSock`, `hio_fs::send_file` gali tiesiogiai rašyti ant TLS srauto.
- ALPN derybos: `alpn_protocol` grąžina rankų suderinime pasirinktą programos protokolą; `h2` ir `http/1.1` saugomi vieno baito žymėje, net perkėlus į branduolį galima nuskaityti.
- Pilnai dvigubas padalijimas: `into_split_with` pagal kviečiančiojo pateiktą funkciją suskaido sujungimą į skaitymo ir rašymo pusę, abi dalys dalijasi ta pačia TLS būsena, kiekviena kryptis turi vieną sūknelį, skaitymas ir rašymas gali eiti vienu metu.

## Semantika perkėlus į branduolį

Įrašų apsaugai perduotai branduoliui, naudotojo lygmens nebeanalizuoja jokių TLS įrašų, todėl atsiranda trys skirtumai:

- Jei perdavimas nepalaiko `TLS_GET_RECORD_TYPE` valdymo žinučių (`recvmsg` cmsg), rankų suderinimas po valdymo įrašai (pvz., TLS 1.3 `NewSessionTicket`, `close_notify`) privers branduolio skaitymą nesėkmingai baigti su `EIO`, o ne grąžinti kaip atvirasis tekstas. Perkėlus į branduolį, jei kita pusė naudoja paprastą `recv`/`read` skaitymą, turėtų nustatyti `send_tls13_tickets = 0`.
- Branduolis negali aktyviai išsiųsti `close_notify`, perkėlus `shutdown` atlieka tik TCP pusinį uždarimą.
- KeyUpdate ir sesijos bilietų kešas paleidžiami kartu su naudotojo lygmens būsenos mašina, perkėlus nebetekomi.

## Modulių struktūra

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ir būsenos mašinos variklis.
- `src/ktls.rs`: srauto rakto į `KtlsKey` gryto Rust konversija ir Linux branduolio `tls` aukštojo lygmens protokoalo aptikimas.
- `src/error.rs`: `TlsError` ir `io::Error` atvaizdavimas.
- `examples/tls_echo.rs`: pilnas demonstracija rankų suderinimo, atvaizdavimo ir uždarimo.

## Naudojimas

Klientas naudoja `TlsConnector::connect`, serveris naudoja `TlsAcceptor::accept`. Abi priima bet kurį `TlsIo` įgyvendinantį srautą ir gali dalytis tuo pačiu `BufPool`.

Įjungti perkėlimą į branduolį, pirmiausia atidarykite rakto išgavimą, tada Linux surinkime įjunkite `ktls` ypatybę:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls konfigūracijoje nustatę `alpn_protocols`, rankų suderinimas baigus galima užklausyti derimo rezultatą:

```rust
let proto = tls.alpn_protocol();
```

## Skaitymo ir rašymo skaidymas

Rankų suderinimas baigus galima suskaidyti `TlsStream` į dvi puses, kad skaitymas ir rašymas eigtųsi atskirai:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` priima tik vieną `FnOnce(S) -> (R, W)`, todėl TLS sluoksnis nepriklauso nuo konkretaus ligklidės tipo, bet kuri skaidanti perdavimą funkcija tinka.

Abi pusės dalijasi TLS būsena ir dviejų krypčių sūkneliais: šifruotų duomenų skaitymas užima tik skaitymo sūknelį, įrašų siuntimas – tik rašymo sūknelį, vienos pusės laukiant tinklo kita gali tęsti siuntimą. Kiekviena pusė teikia `is_ktls_offloaded`, `user_tls_size` ir `alpn_protocol`. Skaidžios ALPN atsako vieno baito kešas, `h2` ir `http/1.1` išorės protokoliai skaidant atliekami tik per `TlsStream`.

Štai pilnas paleidžiamas pavyzdys, atitinkantis `examples/tls_echo.rs`:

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
