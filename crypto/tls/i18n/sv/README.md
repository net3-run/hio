[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS-lagret i hio. Det driver rustls obuffrade tillståndsmaskin direkt ovanpå godtyckliga `AsyncReadRent + AsyncWriteRent`-strömmar, utan att längre ha permanenta sänd- och mottagningsbuffertar på 16 kB per anslutning.

Kryptotext läses in i ett block från buffertpoolen och bearbetas på plats av rustls, medan den dekrypterade klartexten skrivs direkt till anroparens buffert. Blocket återlämnas till poolen så snart det är förbrukat. Vilande keep-alive-anslutningar använder inga buffertblock alls, och tillståndsmaskinen i användarläget upptar cirka 1,2 kB.

När funktionen `ktls` aktiveras i Linux överlämnas sänd- och mottagningsnycklarna till kärnan så snart handskakningen är klar: postskyddet flyttas till socketen, TLS-minnet i användarläget minskar till 0 och zero-copy-sändare som `send_file` kan arbeta direkt på den krypterade anslutningen.

## Kärnegenskaper

- Obuffrad tillståndsmaskin: anslutningen behåller endast rustls tillstånd och nyckelschema, utan någon dubbelbuffert för poster som kan växa.
- Noll buffertanvändning i vila: kryptotextfönstret (`rx_buf`) och den tillfälliga klartextbufferten (`PlainBuf`) är två oberoende block som allokeras vid behov. Vart och ett återlämnas omedelbart till `BufPool` när det töms eller blir inaktivt, varpå `live_block_cnt` återgår till 0; kryptotextfönstret börjar på 4 kB och växer efter behov.
- Strömmande läsning och skrivning på postnivå: varje läs- eller skrivoperation bearbetar en post, stora buffertar delas automatiskt upp och kvarvarande klartext i små buffertar sparas tillfälligt till nästa läsning.
- Ren halvstängning: på kodvägen i användarläget skickar `shutdown` först `close_notify` och stänger sedan den underliggande skrivriktningen. När motparten stänger returneras 0 vid läsning, medan trunkering ger `UnexpectedEof`.
- Kärnavlastning: med funktionen `ktls` identifieras kärnmodulen `tls` automatiskt. När handskakningen är klar och ingen restdata finns sker övergången till kärnan; om kärnan saknar stöd fortsätter anslutningen sömlöst i användarläget.
- Transparent drivrutinsåtkomst: `TlsStream` vidarebefordrar `AsDriverSock`, så `hio_fs::send_file` kan användas direkt på en TLS-ström.
- ALPN-förhandling: `alpn_protocol` returnerar det applikationsprotokoll som valdes under handskakningen; `h2` och `http/1.1` lagras som en enbytesmarkör som kan läsas även efter avlastning till kärnan.
- Uppdelning för full duplex: `into_split_with` delar via en closure från anroparen upp anslutningen i en läs- och en skrivhalva. Båda sidorna delar samma TLS-tillstånd, varje riktning har en egen enkelkärnig spärr och läsning och skrivning kan ske samtidigt.

## Semantik efter avlastning till kärnan

När postskyddet har överlämnats till kärnan tolkar användarläget inte längre några TLS-poster, vilket ger upphov till tre skillnader:

- Om transporten inte stöder kontrollmeddelandet `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg) får kontrollposter efter handskakningen, till exempel TLS 1.3 `NewSessionTicket` och `close_notify`, kärnläsningen att misslyckas med `EIO` i stället för att returneras som klartext. På en avlastad server bör `send_tls13_tickets = 0` anges om motparten läser med vanlig `recv`/`read`.
- Kärnan kan inte själv skicka `close_notify`, så `shutdown` efter avlastning utför endast en TCP-halvstängning.
- KeyUpdate och cachen för sessionsbiljetter frigörs tillsammans med tillståndsmaskinen i användarläget, och ingen av dem underhålls längre efter avlastningen.

## Modulstruktur

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` samt drivrutinen för tillståndsmaskinen.
- `src/ktls.rs`: konvertering i ren Rust från trafiknycklar till `KtlsKey`, samt identifiering av Linuxkärnans överliggande protokoll `tls`.
- `src/error.rs`: `TlsError` och mappningen till `io::Error`.
- `examples/tls_echo.rs`: en komplett demonstration av handskakning, eko och stängning.

## Användning

Klienter använder `TlsConnector::connect` och servrar `TlsAcceptor::accept`. Båda tar emot godtyckliga strömmar som implementerar `TlsIo` och kan dela på samma `BufPool`.

För att aktivera avlastning till kärnan aktiverar du först nyckelextrahering och sedan funktionen `ktls` i Linux-bygget:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

När `alpn_protocols` har angetts i rustls-konfigurationen kan du hämta resultatet av förhandlingen så snart handskakningen är klar:

```rust
let proto = tls.alpn_protocol();
```

## Uppdelning av läsning och skrivning

När handskakningen är klar kan `TlsStream` delas upp i två halvor så att läsning och skrivning kan fortskrida oberoende av varandra:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` tar endast emot en `FnOnce(S) -> (R, W)`, så TLS-lagret är inte beroende av någon specifik sockettyp; vilken closure som helst som kan dela upp transporten fungerar.

Halvorna delar TLS-tillståndet och de två riktningarnas enkelkärniga spärrar: läsning av kryptotext håller endast lässpärren och sändning av poster endast skrivspärren, så ena sidan kan fortsätta sända medan den andra väntar på nätverket. Varje halva tillhandahåller `is_ktls_offloaded`, `user_tls_size` och `alpn_protocol`. ALPN-förfrågningar efter uppdelningen besvaras via en cache på en byte; andra protokoll än `h2` och `http/1.1` rapporteras endast av `TlsStream` före uppdelningen.

Följande kompletta och körbara exempel motsvarar `examples/tls_echo.rs`:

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
