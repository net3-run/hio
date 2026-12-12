[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS vrstva hio. Priamo riadi stavový automat [rustls](https://docs.rs/rustls) bez vyrovnávacích pamätí, beží nad ľubovoľným prúdom `AsyncReadRent + AsyncWriteRent` a už nevyžaduje pre každé pripojenie trvalo vyhradené 16 kB vyrovnávacie pamäte na príjem a odosielanie.

Šifrovaný text sa po načítaní do bloku z fondu vyrovnávacích pamätí odovzdá rustls na spracovanie priamo na mieste a dešifrovaný otvorený text sa zapisuje priamo do vyrovnávacej pamäte volajúceho; blok sa po spotrebovaní okamžite vráti do fondu. Nečinné pripojenia udržiavané pri živosti neobsadzujú žiadne bloky vyrovnávacích pamätí a stavový automat v používateľskom priestore zaberá približne 1,2 kB.

Po povolení funkcie `ktls` v Linuxe sa hneď po dokončení handshaku odovzdajú kľúče na príjem a odosielanie jadru: ochrana záznamov sa presunie do socketu, pamäť TLS v používateľskom priestore klesne na 0 a odosielače s nulovým kopírovaním, ako `send_file`, môžu priamo pracovať na šifrovanom pripojení.

## Kľúčové vlastnosti

- Stavový automat bez vyrovnávacích pamätí: pripojenie uchováva iba stav a tabuľky kľúčov rustls, bez zdvojených vyrovnávacích pamätí záznamov, ktoré by mohli rásť.
- Nulové obsadenie pri nečinnosti: okno šifrovaného textu (`rx_buf`) a prechodne uložený otvorený text (`PlainBuf`) sú dva nezávislé bloky prideľované podľa potreby; po vyprázdnení alebo pri nečinnosti sa okamžite vrátia do `BufPool` a `live_block_cnt` sa vráti na 0. Okno šifrovaného textu začína na 4 kB a podľa potreby rastie.
- Streamované čítanie a zápis na úrovni záznamov: jedna operácia čítania alebo zápisu spracuje jeden záznam, veľká vyrovnávacia pamäť sa automaticky rozdelí a zvyšok otvoreného textu pri malej vyrovnávacej pamäti sa odloží do nasledujúceho čítania.
- Korektné polovičné zatvorenie: `shutdown` v používateľskej ceste najprv odošle `close_notify` a potom zatvorí podkladový smer zápisu; po zatvorení druhou stranou vráti čítanie 0 a pri useknutí nahlási `UnexpectedEof`.
- Presun spracovania do jadra: funkcia `ktls` automaticky zisťuje prítomnosť modulu jadra `tls` a po dokončení handshaku, ak nezostali žiadne zvyškové dáta, prepne spracovanie do jadra; ak ho jadro nepodporuje, plynulo zostane v používateľskom priestore.
- Transparentný ovládač: `TlsStream` preposiela `AsDriverSock`, takže `hio_fs::send_file` môže zapisovať priamo do prúdu TLS.
- Vyjednávanie ALPN: `alpn_protocol` vráti aplikačný protokol vybraný počas handshaku; `h2` a `http/1.1` sa uložia ako jednobajtový príznak a dajú sa čítať aj po presunutí spracovania do jadra.
- Rozdelenie plne duplexného spojenia: `into_split_with` rozdelí pripojenie pomocou uzáveru poskytnutého volajúcim na polovicu na čítanie a polovicu na zápis; obe strany zdieľajú rovnaký stav TLS, každý smer má jednu jednojádrovú bránu a čítanie aj zápis môžu prebiehať súčasne.

## Sémantika po presunutí spracovania do jadra

Keď je ochrana záznamov zverená jadru, používateľský priestor už nespracúva žiadne záznamy TLS, čo vedie k trom rozdielom:

- Ak prenos nepodporuje riadiacu správu `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg), riadiace záznamy po handshaku (napríklad TLS 1.3 `NewSessionTicket` alebo `close_notify`) spôsobia, že čítanie jadrom zlyhá s chybou `EIO`, namiesto aby sa vrátili ako otvorený text. Na serveri po presunutí spracovania do jadra, ktorého druhá strana číta pomocou bežného `recv`/`read`, treba nastaviť `send_tls13_tickets = 0`.
- Jadro nemôže samo odoslať `close_notify`, preto `shutdown` po presunutí spracovania do jadra vykoná iba polovičné zatvorenie TCP.
- KeyUpdate a medzipamäť lístkov relácie sa uvoľnia spolu so stavovým automatom v používateľskom priestore a po presunutí spracovania do jadra sa už neudržiavajú.

## Štruktúra modulov

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` a ovládač stavového automatu.
- `src/ktls.rs`: konverzia prenosových kľúčov na `KtlsKey` implementovaná výhradne v jazyku Rust a detekcia protokolu vyššej vrstvy `tls` jadra Linuxu.
- `src/error.rs`: `TlsError` a mapovanie na `io::Error`.
- `examples/tls_echo.rs`: úplná ukážka handshaku, ozveny a zatvorenia.

## Použitie

Klient používa `TlsConnector::connect` a server `TlsAcceptor::accept`. Obidve metódy prijímajú ľubovoľný prúd, ktorý implementuje `TlsIo`, a môžu zdieľať ten istý `BufPool`.

Ak chcete povoliť presun spracovania do jadra, najprv zapnite extrakciu kľúčov a potom v zostavení pre Linux povoľte funkciu `ktls`:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Po nastavení `alpn_protocols` v konfigurácii rustls možno ihneď po dokončení handshaku zistiť výsledok vyjednávania:

```rust
let proto = tls.alpn_protocol();
```

## Rozdelenie čítania a zápisu

Po dokončení handshaku možno `TlsStream` rozdeliť na dve polovice, aby čítanie a zápis postupovali nezávisle:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` prijíma iba jeden `FnOnce(S) -> (R, W)`, takže vrstva TLS nezávisí od konkrétneho typu socketu a možno použiť ľubovoľný uzáver, ktorý dokáže rozdeliť prenos.

Obe polovice zdieľajú stav TLS a jednojádrové brány pre oba smery: čítanie šifrovaného textu zaberá iba bránu na čítanie a odosielanie záznamov iba bránu na zápis, takže kým jedna strana čaká na sieť, druhá môže stále odosielať. Každá polovica poskytuje `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`. Po rozdelení sa ALPN získava z jednobajtovej medzipamäte; protokoly iné ako `h2` a `http/1.1` hlási pred rozdelením iba `TlsStream`.

Nasledujúci úplný spustiteľný príklad zodpovedá `examples/tls_echo.rs`:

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
