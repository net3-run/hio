[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Capa de TLS de hio. Conduïx directament el màquinari d'estat sense tamponeig de [rustls](https://docs.rs/rustls), funcionant sobre qualsevol flux `AsyncReadRent + AsyncWriteRent`, sense mantenir tamponeigs permanents de 16 KB d'enviament i rebuda per connexió.

Un cop la xifra s'ha carregat en un bloc del pool de tamponeigs, es passa a rustls in situ per al seu tractament; el text en clar desxifrat s'escriu directament al tamponeig de l'invocant; el bloc es retorna al pool immediatament un cop agotat. Les connexions de manteniment en oci no ocupen cap bloc de tamponatge, i el màquinari d'estat en espai d'usuari és d'uns 1,2 KB.

Amb el trets `ktls` activat a Linux, un cop s'ha completat el compliment de mans, les claus d'enviament i rebuda es lliuren al nucli: la protecció de registres es trasllada al socket, la memòria TLS en espai d'usuari baixa a 0, i emissors de còpia zero com `send_file` poden actuar directament sobre la connexió ja xifrada.

## Característiques principals

- Màquinari d'estat sense tamponeig: la connexió només conserva l'estat de rustls i la taula de claus, sense doble tamponeig de registres expandible.
- Ocupació zero en oci: la finestra de xifra (`rx_buf`) i el text en clar provisional (`PlainBuf`) són dos blocs independents sol·licitats sota demanda; un cop buidats o en oci, es retornen immediatament a `BufPool` i `live_block_cnt` torna a 0; la finestra de xifra creix sota demanda a partir de 4 KB.
- Lectura i escriptura en stream a nivell de registre: cada lectura o escriptura processa un registre; els tamponeigs grans es divideixen automàticament, i el text en clar residual dels tamponeigs petits es guarda provisionalment per a la propera lectura.
- Tancament a mig camí net: el `shutdown` de la via en espai d'usuari primer envia `close_notify` i després tanca la direcció d'escriptura subjacent; quan la part contrària tanca, la lectura retorna 0, i en cas de truncament es genera `UnexpectedEof`.
- Desplaçament al nucli: amb el trets `ktls` s'explora automàticament el mòdul `tls` del nucli; un cop el compliment de mans està complet i no hi ha dades residu, es commuta al nucli; si el nucli no ho suporta, es queda sense problemes en espai d'usuari.
- Conductor de pas transparent: `TlsStream` reenvia `AsDriverSock`, i `hio_fs::send_file` pot escriure directament sobre el flux TLS.
- Negociació ALPN: `alpn_protocol` retorna el protocol d'aplicació seleccionat durant el compliment de mans; `h2` i `http/1.1` es desen en una marca d'un byte, llegible encara després del desplaçament al nucli.
- Divisió en dúplex complet: `into_split_with` divideix la connexió en dues meitats de lectura i escriptura segons el tancament proporcionat pel convocant; ambdós costats comparteixen el mateix estat TLS, amb un pany mononucli per direcció, de manera que lectura i escriptura poden avançar simultàniament.

## Semàntica després del desplaçament al nucli

Un cop la protecció de registres es lliura al nucli, l'espai d'usuari ja no analitza cap registre TLS, cosa que genera tres diferències:

- Si el transport no suporta el missatge de control `TLS_GET_RECORD_TYPE` (cmsg de `recvmsg`), els registres de control post-compliment de mans (com `NewSessionTicket` de TLS 1.3, `close_notify`) faran que la lectura del nucli falli amb `EIO` en lloc de retornar-los com a text en clar. Un servidor desplaçat al nucli, si la part contrària llegeix amb `recv`/`read` ordinaris, hauria d'establar `send_tls13_tickets = 0`.
- El nucli no pot emetre proactivament `close_notify`; el `shutdown` desplaçat al nucli només realitza un tancament a mig camí de TCP.
- La actualització de claus (KeyUpdate) i la memòria cau de bitllets de sessió s'alliberen amb el màquinari d'estat en espai d'usuari; després del desplaçament al nucli ja no es mantenen.

## Estructura de mòduls

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` i el conductor del màquinari d'estat.
- `src/ktls.rs`: conversió en Rust pur de les claus de trànsit a `KtlsKey`, i exploració del protocol superior `tls` del nucli de Linux.
- `src/error.rs`: `TlsError` i la seva correspondència a `io::Error`.
- `examples/tls_echo.rs`: demostració completa del compliment de mans, l'eco i el tancament.

## Ús

El client usa `TlsConnector::connect` i el servidor usa `TlsAcceptor::accept`. Ambdós accepten qualsevol flux que implementi `TlsIo` i poden compartir el mateix `BufPool`.

Per activar el desplaçament al nucli, primer s'habilita l'extracció de claus i després s'activa el trets `ktls` en la compilació per a Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Un cop establerts els `alpn_protocols` a la configuració de rustls, es pot consultar el resultat de la negociació al final del compliment de mans:

```rust
let proto = tls.alpn_protocol();
```

## Divisió de lectura i escriptura

Un cop completat el compliment de mans, es pot dividir `TlsStream` en dues meitats perquè la lectura i l'escriptura avancin cadascuna per separat:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` només accepta un `FnOnce(S) -> (R, W)`, de manera que la capa TLS no depèn d'un tipus de socket concret; qualsevol tancament que pugui dividir el transport és vàlid.

Les dues meitats comparteixen l'estat TLS i els panys mononuclis de les dues direccions: llegir xifra ocupa només el pany de lectura, emetre un registre ocupa només el pany d'escriptura, i mentre un extrem espera la xarxa, l'altre encara pot emetre. Cada meitat ofereix `is_ktls_offloaded`, `user_tls_size` i `alpn_protocol`. L'ALPN després de la divisió es respon amb una memòria cau d'un byte; els protocols diferents de `h2` i `http/1.1` només els informa `TlsStream` abans de la divisió.

El següent exemple complet i executable correspon a `examples/tls_echo.rs`:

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
