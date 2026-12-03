[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS-lag hio. Það keyrir beint biðminnislausa stöðuvél [rustls](https://docs.rs/rustls) ofan á hvaða `AsyncReadRent + AsyncWriteRent`-straum sem er og þarf ekki lengur fast 16 KB sendingar- og móttökubiðminni fyrir hverja tengingu.

Dulritaður texti er lesinn í blokk úr biðminnisbanka og afhentur rustls á staðnum til vinnslu; afkóðaði hreini textinn er skrifaður beint í biðminni kallandans. Blokk er skilað í bankann strax og henni er lokið. Aðgerðalausar keep-alive-tengingar halda engum biðminnisblokkum og stöðuvélin í notandarrými er um það bil 1,2 KB.

Þegar `ktls`-eiginleikinn er virkjaður á Linux eru sendingar- og móttökulyklar afhentir kjarnanum um leið og handabandi er lokið: færsluvörn færist inn í sökkulinn, minnisnotkun TLS í notandarrými verður 0 og núllafritsendingar eins og `send_file` geta virkað beint á dulritaðar tengingar.

## Helstu eiginleikar

- Biðminnislaus stöðuvél: tengingin heldur aðeins stöðu rustls og lyklatöflu, án tvöfalds færslubiðminnis sem getur stækkað.
- Engin minnisnotkun í hvíld: gluggi dulritaðs texta (`rx_buf`) og tímabundið geymdur hreinn texti (`PlainBuf`) eru tvær óháðar blokkir sem úthlutað er eftir þörfum. Hvorri um sig er skilað strax til `BufPool` þegar hún hefur verið tæmd eða er aðgerðalaus, og `live_block_cnt` fer aftur í 0. Gluggi dulritaðs texta byrjar á 4 KB og stækkar eftir þörfum.
- Streymandi les og skrif á færslustigi: hver les- eða skrifaðgerð vinnur eina færslu, stór biðminni eru sjálfkrafa skipt upp og ef biðminnið er lítið er afgangur hreins texta geymdur til næstu lesaðgerðar.
- Hrein hálf-lokun: `shutdown` á notandarrýmisleiðinni sendir fyrst `close_notify` og lokar síðan skrifstefnu undirliggjandi tengingar. Þegar hinn endinn lokar skilar lesaðgerð 0, en stytting veldur `UnexpectedEof`-villu.
- Aflögun á kjarna: með `ktls`-eiginleikanum er sjálfkrafa leitað að `tls`-einingu kjarnans og skipt yfir í kjarna þegar handabandi er lokið og engin afgangsgögn eru til. Ef kjarninn styður þetta ekki er haldið áfram í notandarrými án truflunar.
- Gagnsærr rekill: `TlsStream` sendir `AsDriverSock` áfram, svo `hio_fs::send_file` getur skrifað beint á TLS-straum.
- ALPN-samningaviðræður: `alpn_protocol` skilar forritasamskiptareglunni sem valin var í handabandinu. `h2` og `http/1.1` eru geymd sem eins bæta merki sem enn er hægt að lesa eftir aflögun á kjarna.
- Full-duplex-skipting: `into_split_with` skiptir tengingunni í les- og skrifhelminga með lokun sem kallandinn tilgreinir. Báðir hlutar deila sömu TLS-stöðu, með einu einkjarnahliði fyrir hvora stefnu, svo les og skrif geta haldið áfram samtímis.

## Hegðun eftir aflögun á kjarna

Þegar færsluvörn hefur verið færð til kjarna þáttar notandarrýmið ekki lengur neinar TLS-færslur, sem veldur þremur munum á hegðuninni:

- Ef flutningurinn styður ekki `TLS_GET_RECORD_TYPE`-stýriskilaboð (`recvmsg` cmsg) valda stýrifyrslur sem berast eftir handaband, svo sem TLS 1.3 `NewSessionTicket` og `close_notify`, því að lesaðgerðir kjarnans mistakast með `EIO` í stað þess að skila þeim sem hreinum texta. Eftir aflögun ætti þjónninn að stilla `send_tls13_tickets = 0` ef hinn endinn les með hefðbundnum `recv`/`read`.
- Kjarninn getur ekki sent `close_notify` af sjálfsdáðum, svo `shutdown` eftir aflögun framkvæmir aðeins TCP-hálf-lokun.
- KeyUpdate og skyndiminni fyrir setumiða eru gefin upp ásamt stöðuvélinni í notandarrými og ekki lengur haldið uppi á þeim eftir aflögun.

## Skipan eininga

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` og rekill stöðuvélarinnar.
- `src/ktls.rs`: hrein Rust-umbreyting flutningslykla yfir í `KtlsKey` og greining á `tls`-ofanlagsreglu Linux-kjarnans.
- `src/error.rs`: `TlsError` og vörpun yfir í `io::Error`.
- `examples/tls_echo.rs`: heildstætt sýnidæmi sem sýnir handaband, endurómun og lokun.

## Notkun

Biðlarinn notar `TlsConnector::connect` og þjónninn `TlsAcceptor::accept`. Báðir taka við hvaða straumi sem er sem útfærir `TlsIo` og geta deilt sama `BufPool`.

Til að virkja aflögun á kjarna skal fyrst virkja lyklaultdrátt og síðan `ktls`-eiginleikann í Linux-byggingunni:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Þegar `alpn_protocols` hefur verið stillt í rustls-stillingunum er hægt að spyrja um niðurstöðu samningaviðræðnanna um leið og handabandi er lokið:

```rust
let proto = tls.alpn_protocol();
```

## Skipting lesturs og skrifunar

Eftir handaband er hægt að skipta `TlsStream` í tvo hluta svo les og skrif geti hvort fyrir sig haldið áfram:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tekur aðeins við einni `FnOnce(S) -> (R, W)`, þannig að TLS-lagið er ekki háð tiltekinni sökkulgerð og hægt er að nota hvaða lokun sem er sem getur skipt flutningnum upp.

Helmingarnir deila TLS-stöðu og einkjarnahliðum fyrir báðar stefnur: les dulritaðs texta nýtir aðeins leshliðið, sending færslna nýtir aðeins skrifhliðið og annar endinn getur enn sent á meðan hinn bíður nets. Hvor helmingur býður upp á `is_ktls_offloaded`, `user_tls_size` og `alpn_protocol`. Eftir skiptingu er ALPN svarað úr eins bæta skyndiminni, en aðrar samskiptareglur en `h2` og `http/1.1` eru aðeins tilkynntar af `TlsStream` fyrir skiptingu.

Hér á eftir er heildstætt keyranlegt dæmi sem samsvarar `examples/tls_echo.rs`:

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
