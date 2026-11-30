[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Il livello TLS di hio. Pilota direttamente la macchina a stati senza buffer di [rustls](https://docs.rs/rustls), operando su qualsiasi stream `AsyncReadRent + AsyncWriteRent`, senza più mantenere un buffer permanente di 16 KB per ricezione e trasmissione su ciascuna connessione.

Il ciphertext, letto in un blocco del pool di buffer, viene elaborato in loco da rustls; il plaintext decriptato viene scritto direttamente nel buffer del chiamante; il blocco, una volta esaurito, viene restituito immediatamente al pool. Le connessioni keepalive inattive non occupano alcun blocco di buffer; la macchina a stati in user-space è di circa 1,2 KB.

Su Linux, con la feature `ktls` abilitata, al completamento della handshake le chiavi di ricezione e trasmissione vengono delegate al kernel: la protezione dei record viene spostata nel socket, la memoria TLS in user-space scende a 0 e i trasmettitori zero-copy come `send_file` possono operare direttamente sulla connessione cifrata.

## Caratteristiche principali

- Macchina a stati senza buffer: la connessione mantiene solo lo stato e la tabella delle chiavi di rustls, senza un doppio buffer di record espandibile.
- Zero occupazione inattiva: la finestra del ciphertext (`rx_buf`) e il plaintext temporaneo (`PlainBuf`) sono due blocchi indipendenti allocati on-demand; quando vengono svuotati o risultano inattivi, vengono restituiti immediatamente a `BufPool` e `live_block_cnt` torna a 0; la finestra del ciphertext cresce on-demand a partire da 4 KB.
- Lettura/scrittura in streaming a livello di record: ogni operazione di I/O elabora un singolo record; i buffer di grandi dimensioni vengono suddivisi automaticamente, il plaintext residuo dei buffer piccoli viene conservato per la successiva lettura.
- Chiusura pulita in modalità half-close: il percorso user-space di `shutdown` invia prima `close_notify` e poi chiude la direzione di scrittura sottostante; dopo la chiusura del lato remoto la lettura restituisce 0, in caso di troncamento viene segnalato `UnexpectedEof`.
- Offloading al kernel: con la feature `ktls` viene eseguita la rilevazione automatica del modulo `tls` del kernel; al completamento della handshake e in assenza di dati residui si passa al kernel; se il kernel non supporta la funzionalità, si resta in modo trasparente in user-space.
- Driver pass-through: `TlsStream` inoltra `AsDriverSock` e `hio_fs::send_file` può scrivere direttamente sullo stream TLS.
- Negoziazione ALPN: `alpn_protocol` restituisce il protocollo applicativo selezionato durante la handshake; `h2` e `http/1.1` vengono salvati in un flag di un byte, leggibile anche dopo l'offloading al kernel.
- Split full-duplex: `into_split_with` suddivide la connessione in metà di lettura e metà di scrittura secondo la closure fornita dal chiamante; entrambi i lati condividono lo stesso stato TLS, con un cancello mononucleo per direzione, consentendo a lettura e scrittura di procedere simultaneamente.

## Semantica dopo l'offloading al kernel

Una volta delegata al kernel la protezione dei record, il user-space non analizza più alcun record TLS; ne derivano tre differenze:

- Se il trasporto non supporta i messaggi di controllo `TLS_GET_RECORD_TYPE` (cmsg di `recvmsg`), i record di controllo post-handshake (ad es. `NewSessionTicket` di TLS 1.3, `close_notify`) faranno fallire la lettura del kernel con `EIO` anziché restituirli come plaintext. Un server offloaded il cui lato remoto legga con `recv`/`read` ordinari dovrebbe impostare `send_tls13_tickets = 0`.
- Il kernel non può emettere attivamente `close_notify`; il `shutdown` offloaded esegue solo una half-close TCP.
- KeyUpdate e la cache dei ticket di sessione vengono rilasciati insieme alla macchina a stati in user-space e non sono più mantenuti dopo l'offloading.

## Struttura dei moduli

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` e il driver della macchina a stati.
- `src/ktls.rs`: conversione in puro Rust delle chiavi di traffico in `KtlsKey`, nonché la rilevazione del protocollo superiore `tls` nel kernel Linux.
- `src/error.rs`: `TlsError` e la mappatura verso `io::Error`.
- `examples/tls_echo.rs`: dimostrazione completa di handshake, echo e chiusura.

## Utilizzo

Il client usa `TlsConnector::connect`, il server usa `TlsAcceptor::accept`. Entrambi accettano qualsiasi stream che implementi `TlsIo` e possono condividere lo stesso `BufPool`.

Per abilitare l'offloading al kernel, si attiva prima l'estrazione delle chiavi e poi si abilita la feature `ktls` nella build Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Dopo aver impostato `alpn_protocols` nella configurazione di rustls, al termine della handshake è possibile interrogare il risultato della negoziazione:

```rust
let proto = tls.alpn_protocol();
```

## Split della lettura e scrittura

Al termine della handshake è possibile suddividere `TlsStream` in due metà, consentendo a lettura e scrittura di procedere indipendentemente:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` accetta una sola `FnOnce(S) -> (R, W)`, per cui il livello TLS non dipende dal tipo di socket specifico; è sufficiente qualsiasi closure in grado di suddividere il trasporto.

Le due metà condividono lo stato TLS e i cancelli mononucleo bidirezionali: la lettura del ciphertext occupa solo il cancello di lettura, l'invio dei record solo il cancello di scrittura; quando un lato è in attesa della rete, l'altro può comunque trasmettere. Ogni metà espone `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`. Dopo lo split, l'ALPN viene risposto da una cache di un byte; i protocolli diversi da `h2` e `http/1.1` sono segnalati solo da `TlsStream` prima dello split.

Il seguente esempio completo ed eseguibile corrisponde a `examples/tls_echo.rs`:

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
