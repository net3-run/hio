[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

A hio TLS-rétege. Közvetlenül hajtja a [rustls](https://docs.rs/rustls) puffertelen állapotgépét, bármilyen `AsyncReadRent + AsyncWriteRent` áram felett fut, és nem tart többé 16 KB-os küldő- és fogadó puffert egyetlen kapcsolathoz sem.

A titkosított adat egy puffertömbbe kerül beolvasva, majd ott helyben továbbítja a rustls feldolgozásra; a kicsomagolt síkszöveg közvetlenül a hívó puffereibe íródik, a tömb pedig azonnal visszaadja a puffertömlőbe. A tétlen tartandó (idle keepalive) kapcsolat nem foglal egyetlen puffertömböt sem, a felhasználói térbeli állapotgép kb. 1,2 KB-os.

Linuxon a `ktls` funkció bekapcsolása után a kezfogás befejezésével a küldő- és fogadó kulcsok azonnal a magtömbbe kerülnek: a rekordvédelem a szoketbe vándorol, a felhasználói térbeli TLS-memória 0-ra csökken, a `send_file` és más nulla másolású (zero-copy) küldők közvetlenül a titkosított kapcsolaton működnek.

## Fő jellemzők

- Puffertelen állapotgép: a kapcsolat csak a rustls állapotát és a kulcs táblázatát őrzi, nincs bővíthető rekordduplapuffer.
- Tétlen állapotban nulla foglaltság: a titkosított ablak (`rx_buf`) és a síkszöveg ideiglenes tárolója (`PlainBuf`) két független, igény szerinti tömb; mindegyik kiürüléskor vagy tétlen állapotban azonnal visszaadja a `BufPool`-nak, a `live_block_cnt` 0-ra csökken. A titkosított ablak 4 KB-tól igény szerint bővül.
- Rekordszintű folyamatos (streaming) olvasás/írás: egy olvasás vagy írás egy rekordot dolgoz fel; a nagy pufferek automatikusan feldarabolnak, a kis pufferben maradt síkszöveg a következő olvasásba kerül át.
- Tiszta félzár: a felhasználói térbeli útvonal `shutdown`-ja először `close_notify`-t küld, majd bezárja az alréteg írási irányát; a társ zárása után az olvasás 0-át adja vissza, levágódás esetén `UnexpectedEof` hibát jelez.
- Magtömbi offload: a `ktls` funkció automatikusan felismeri a magtömb `tls` modulját; a kezfogás befejezése és maradék adat hiánya esetén átkapcsol a magtömbre, ha a magtömb nem támogatja, zökkenőmentesen a felhasználói térben marad.
- Átlátszó hajtómű: a `TlsStream` továbbadja a `AsDriverSock`-ot, a `hio_fs::send_file` közvetlenül írodható a TLS-áramra.
- ALPN-tárgyalás: a `alpn_protocol` a kezfogás során kiválasztott alkalmazási protokolt adja vissza; az `h2` és az `http/1.1` egy bájtos jelölőbe kerül, a magtömbi offload után is olvasható.
- Teljes duplex felosztás: a `into_split_with` a hívó által megadott bezáróval osztja ketté a kapcsolatot olvasási és író felekre; mindkét oldalt ugyanaz a TLS-állapot szolgálja, minden irányban egy-egy spinlock működik, így az olvasás és az írás párhuzamosan haladhat.

## A magtömbi offload utáni jelentéstartalom

Miután a rekordvédelem a magtömbbe vándorolt, a felhasználói tér többé nem elemzi a TLS-rekordokat, ami három eltérést eredményez:

- Ha az alréteg nem támogatja a `TLS_GET_RECORD_TYPE` vezérlőüzenetet (`recvmsg` cmsg), a kezfogást követő vezérlőrekorrdok (pl. TLS 1.3 `NewSessionTicket`, `close_notify`) miatt a magtömbi olvasás `EIO` hibával leáll, nem pedig síkszövegként tér vissza. Offload után, ha a társ sima `recv`/`read`-del olvas, a kiszolgáló oldalon a `send_tls13_tickets = 0` beállítása szükséges.
- A magtömb nem küldheti aktívan a `close_notify`-t; az offload utáni `shutdown` csak TCP-félzárát hajt végre.
- A KeyUpdate és a szekciójegy-cache (session ticket cache) a felhasználói térbeli állapotgéppel együtt felszabadul; offload után már nem tartják karban.

## Modulszerkezet

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` és az állapotgép-vezérlő.
- `src/ktls.rs`: a forgalmi kulcsok `KtlsKey`-be való tiszta Rust konverzió, valamint a Linux magtömb `tls` felső rétegi protokoll-felismerése.
- `src/error.rs`: `TlsError` és az `io::Error`-ba való leképezés.
- `examples/tls_echo.rs`: teljes demonstráció: kezfogás, visszhang (echo) és bezárás.

## Használat

A kliens a `TlsConnector::connect`-et, a kiszolgáló a `TlsAcceptor::accept`-et használja. Mindkettő bármilyen `TlsIo`-t implementáló áramot elfogad, és megoszthatják ugyanazt a `BufPool`-t.

A magtömbi offload engedélyezéséhez először nyissa meg a kulcskiemelést, majd Linux build-ben kapcsolja be a `ktls` funkciót:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Ha a rustls konfigurációban beállítja a `alpn_protocols`-t, a kezfogás befejezése után lekérdezhető a tárgyalási eredmény:

```rust
let proto = tls.alpn_protocol();
```

## Olvasás-írás felosztása

A kezfogás befejezése után a `TlsStream` kettéosztható, így az olvasás és az írás külön-külön haladhat:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

A `into_split_with` egyetlen `FnOnce(S) -> (R, W)`-t fogad el, ezért a TLS-réteg nem függ konkrét szokettípusoktól; bármelyik bezáró, amely fel tudja osztani az alréteget, megfelelő.

Mindkét fél megosztja a TLS-állapotot és mindkét irány spinlockját: a titkosított adat olvasása csak az olvasási lockot foglalja, a rekordok küldése csak az író lockot; ha az egyik vég a hálózaton vár, a másik továbbra is küldhet. Minden fél biztosítja a `is_ktls_offloaded`-t, a `user_tls_size`-t és a `alpn_protocol`-t. A felosztás utáni ALPN-t egy bájtos cache adja; az `h2` és az `http/1.1`-en kívüli protokollokat csak a felosztás előtt a `TlsStream` jelenti.

Az alábbi teljes, futtatható példa a `examples/tls_echo.rs`-hoz tartozik:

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
