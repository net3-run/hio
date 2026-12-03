[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

TLS vrstva v hio. Přímý ovladač bezbufrové strojiny [rustls](https://docs.rs/rustls), běžící nad libovolným tokem `AsyncReadRent + AsyncWriteRent`, bez trvalých 16 kB odesílacích a přijímacích buferů pro každé připojení.

Šifrované údaje se přečtou do bloku z bufrového poolu a zpracují se rustls in place; dešifrovaný plain text se zapisuje přímo do bufru volajícího. Jakmile je blok spotřebován, vrací se okamžitě do poolu. Nečinné keepalive připojení nezabírají žádné bufrové bloky; uživatelská strojina zabírá přibližně 1,2 kB.

V Linuxu s povolenou funkcí `ktls` se po dokončení handshaku odesílací a přijímací klíče předají jáдру: ochrana záznamů přesouvá do soketu, paměť uživatelského TLS klesne na 0 a zero-copy mechanismy jako `send_file` mohou pracovat přímo s zašifrovaným připojením.

## Klíčové vlastnosti

- Bezbufrová strojina: připojení uchovává pouze stav rustls a klíčovou tabulku, bez expandovatelného dvojbuferu záznamů.
- Nulová obsluha při nečinnosti: šifrované okno (`rx_buf`) a dočasné plain text (`PlainBuf`) jsou dva nezávislé bloky alokované na vyžádání; jakmile se vyprázdní nebo se stávají nečinnými, vrací se okamžitě do `BufPool` a `live_block_cnt` klesne na 0. Šifrované okno roste od 4 kB na vyžádání.
- Přenos na úrovni záznamu: každý čtení či zápis zpracuje jeden záznam; velké buffery se automaticky rozsekují a zbytek plain text z malého bufferu se dočasně uloží pro příští čtení.
- Čisté polozavření: `shutdown` v uživatelské cestě nejprve pošle `close_notify` a teprve poté uzavře zápisový směr na nižší úrovni; po uzavření druhou stranou čtení vrátí 0, u oříznutí vrhá `UnexpectedEof`.
- Offload do jádra: s funkcí `ktls` se automaticky detekuje jádrový modul `tls`; po dokončení handshaku a za předpokladu, že nezbývají data, přepne se do jádra. Pokud jádro offload nepodporuje, zůstává se plynule v uživatelském prostoru.
- Passesthrough ovladače: `TlsStream` forwarduje `AsDriverSock`, takže `hio_fs::send_file` může zapisovat přímo na TLS stream.
- ALPN vyjednávání: `alpn_protocol` vrací aplikací protokol vybraný při handshaku; `h2` a `http/1.1` se ukládají jako jednobajtový znak, čitelný i po offloadu do jádra.
- Plně duplexní rozdělení: `into_split_with` rozděluje připojení na čtení a zápis podle closure poskytnuté volajícím; obě poloviny sdílí jeden TLS stav, každý směr má vlastní jednojádrový zámek, čtení a zápis mohou pokročit současně.

## Semantika po offloadu do jádra

Po přenesení ochrany záznamů do jádra uživatelský prostor nepřekládá žádné TLS záznamy; z toho plynou tři rozdíly:

- Pokud transport nepodporuje kontrolní zprávu `TLS_GET_RECORD_TYPE` (cmsg v `recvmsg`), kontrolní záznamy po handshaku (např. TLS 1.3 `NewSessionTicket`, `close_notify`) způsobí selhání čtení jádrem s chybou `EIO` místo vracení jako plain text. Server po offloadu musí nastavit `send_tls13_tickets = 0`, pokud druhá strana čte pomocí běžného `recv`/`read`.
- Jádro nemůže aktivně odeslat `close_notify`; `shutdown` po offloadu provede pouze TCP polozavření.
- KeyUpdate a cache session ticketů se uvolňují spolu s uživatelskou strojinou; po offloadu se již neudržují.

## Struktura modulů

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` a ovládání strojiny.
- `src/ktls.rs`: čistě Rust konverze datových klíčů do `KtlsKey` a detekce vyššíúrovně protokolu `tls` v Linux jádru.
- `src/error.rs`: `TlsError` a mapping do `io::Error`.
- `examples/tls_echo.rs`: kompletní ukázka handshaku, echo a uzavření.

## Použití

Klient používá `TlsConnector::connect`, server `TlsAcceptor::accept`. Oba přijímají libovolný tok implementující `TlsIo` a mohou sdílet stejný `BufPool`.

Pro offload do jádra nejprve povolte extrakci klíčů, poté aktivujte funkcionalitu `ktls` v Linux buildu:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Po nastavení `alpn_protocols` v konfiguraci rustls lze po dokončení handshaku nahlásit vyjednaný výsledek:

```rust
let proto = tls.alpn_protocol();
```

## Rozdělení čtení a zápisu

Po dokončení handshaku lze `TlsStream` rozdělit na dvě poloviny, aby čtení a zápis pokročily samostatně:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` přijímá pouze `FnOnce(S) -> (R, W)`, takže TLS vrstva nezávisí na konkrétním typu soketu; použit lze libovolný closure, který umí rozdělit transport.

Obě poloviny sdílí TLS stav a jednojádrový zámek pro obě směry: čtení šifrovaných dat obsahuje pouze čtený zámek, odesílání záznamů pouze zápisový zámek, takže i když jedna strana čeká na síť, druhá může stále odesílat. Každá polovina poskytuje `is_ktls_offloaded`, `user_tls_size` a `alpn_protocol`. Po rozdělení ALPN odpovídá jednobajtová cache; protokoly jiné než `h2` a `http/1.1` se hlásí pouze před rozdělením prostřednictvím `TlsStream`.

Následující kompletní spustitelný příklad odpovídá `examples/tls_echo.rs`:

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
