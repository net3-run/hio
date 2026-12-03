[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Die TLS-Schicht von hio. Sie treibt die pufferlose Zustandsmaschine von [rustls](https://docs.rs/rustls) direkt an, läuft auf einem beliebigen `AsyncReadRent + AsyncWriteRent`-Stream und verzichtet auf einen dauerhaft zugewiesenen 16-KB-Ein-/Ausgabepuffer pro Verbindung.

Nachdem Ciphertext in einen Pufferpool-Block eingelesen wurde, wird er am Ort an rustls zur Verarbeitung übergeben; der entschlüsselte Klartext wird direkt in den Puffer des Aufrufenden geschrieben. Ist ein Block erschöpft, wird er sofort an den Pool zurückgegeben. Idle-Keep-Alive-Verbindungen belegen keine Pufferblöcke, die Userland-Zustandsmaschine hat einen Footprint von etwa 1,2 KB.

Auf Linux werden nach Aktivierung des `ktls`-Features Sende- und Empfangsschlüssel unmittelbar nach dem Handshake an den Kernel übergeben: Der Record-Schutz wandert in den Socket, der TLS-Speicher im Userland sinkt auf 0, und Zero-Copy-Sender wie `send_file` können direkt auf die verschlüsselte Verbindung wirken.

## Kernmerkmale

- Pufferlose Zustandsmaschine: Die Verbindung hält nur den rustls-Zustand und die Key-Tabellen vor, ohne wachstumsfähiges Record-Doppelpuffer.
- Null-Auslastung im Leerlauf: Das Ciphertext-Fenster (`rx_buf`) und der Zwischenklartext-Puffer (`PlainBuf`) sind zwei unabhängige, on-demand angeforderte Blöcke, die bei Entleerung oder Leerlauf sofort an den `BufPool` zurückgegeben werden; `live_block_cnt` fällt auf 0 zurück. Das Ciphertext-Fenster wächst ab 4 KB bei Bedarf.
- Record-basierter Streaming-I/O: Ein Ein- oder Ausgabevorgang verarbeitet genau ein Record; große Puffer werden automatisch aufgespalten, Restklartext in kleinen Puffern wird bis zum nächsten Lesen zwischengespeichert.
- Sauberes Halb-Schließen: `shutdown` im User-Pfad sendet zuerst `close_notify` und schließt anschließend die unterliegende Schreibrichtung; nach dem Schließen durch die Gegenpartei liefert ein Lesevorgang 0, bei Trunkierung wird `UnexpectedEof` gemeldet.
- Kernel-Offloading: Bei aktiviertem `ktls`-Feature wird das Kernel-`tls`-Modul automatisch erkannt; nach erfolgreichem Handshake ohne Restdaten wird auf den Kernel umgeschaltet. Unterstützt der Kernel es nicht, bleibt nahtlos im Userland.
- Durchgereichter Treiber: `TlsStream` leitet `AsDriverSock` weiter, `hio_fs::send_file` kann direkt auf den TLS-Stream schreiben.
- ALPN-Verhandlung: `alpn_protocol` liefert das im Handshake gewählte Anwendungprotokoll; `h2` und `http/1.1` werden als ein-Byte-Flag gespeichert und bleiben auch nach Kernel-Offloading lesbar.
- Voll-Duplex-Splitting: `into_split_with` teilt die Verbindung anhand einer vom Aufrufer bereitgestellten Closure in Lese- und Schreifläche auf; beide Seiten teilen denselben TLS-Zustand, jede Richtung besitzt einen exklusiven Sperr-Handgriff – Lesen und Schreiben können parallel voranschreiten.

## Semantik nach dem Kernel-Offloading

Sobald der Record-Schutz an den Kernel übergeben wurde, analysiert das Userland keine TLS-Records mehr. Daraus ergeben sich drei Unterschiede:

- Unterstützt der Transport keine `TLS_GET_RECORD_TYPE`-Control-Nachricht (`recvmsg`-Cmsg), scheitern Kernel-Leseoperationen nach dem Handshake bei Kontroll-Records (z. B. TLS-1.3-`NewSessionTicket`, `close_notify`) mit `EIO`, statt sie als Klartext zurückzuliefern. Ein offgeladener Server, bei dem die Gegenpartei mit regulärem `recv`/`read` liest, sollte `send_tls13_tickets = 0` setzen.
- Der Kernel kann `close_notify` nicht aktiv senden; `shutdown` nach dem Offloading führt lediglich einen TCP-Halb-Schluß durch.
- `KeyUpdate` und Session-Ticket-Cache werden mit der Userland-Zustandsmaschine freigegeben und nach dem Offloading nicht mehr gepflegt.

## Modulstruktur

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` sowie die Zustandsmaschinen-Ansteuerung.
- `src/ktls.rs`: Rein in Rust implementierte Umwandlung von Traffic-Keys in `KtlsKey` sowie Erkennung des TLS-Transportprotokolls im Linux-Kernel.
- `src/error.rs`: `TlsError` und die Abbildung auf `io::Error`.
- `examples/tls_echo.rs`: Vollständige Demo für Handshake, Echo und Schließen.

## Verwendung

Der Client nutzt `TlsConnector::connect`, der Server `TlsAcceptor::accept`. Beide akzeptieren beliebige Streams, die `TlsIo` implementieren, und können denselben `BufPool` teilen.

Um Kernel-Offloading zu aktivieren, zuerst die Key-Extraktion einschalten, dann im Linux-Build das `ktls`-Feature aktivieren:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Nachdem `alpn_protocols` in der rustls-Konfiguration gesetzt wurde, kann das Verhandlungsergebnis nach dem Handshake abgefragt werden:

```rust
let proto = tls.alpn_protocol();
```

## Lesen und Schreiben aufteilen

Nach dem Handshake kann `TlsStream` in zwei Hälften aufgeteilt werden, sodass Lesen und Schreiben unabhängig voranschreiten:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` akzeptiert lediglich eine `FnOnce(S) -> (R, W)`-Closure, weshalb die TLS-Schicht nicht von einer konkreten Socket-Typ abhängt – jede Closure, die den Transport aufteilen kann, ist geeignet.

Beide Hälften teilen den TLS-Zustand und die exklusiven Sperren für beide Richtungen: Das Einlesen von Ciphertext belegt nur die Lesesperre, das Senden von Records nur die Schreisperre – wenn eine Seite auf das Netz wartet, kann die andere weiterhin senden. Jede Hälfte stellt `is_ktls_offloaded`, `user_tls_size` und `alpn_protocol` bereit. Nach dem Splitting beantwortet ein ein-Byte-Cache die ALPN-Abfrage; Protokolle außer `h2` und `http/1.1` werden nur vor dem Splitting von `TlsStream` gemeldet.

Das folgende vollständig ausführende Beispiel entspricht `examples/tls_echo.rs`:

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
