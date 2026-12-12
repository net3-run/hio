[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

Stratul TLS al hio. Acesta conduce direct mașina de stări fără tampon a [rustls](https://docs.rs/rustls), funcționând pe oricare flux `AsyncReadRent + AsyncWriteRent`, fără a mai menține permanent un tampon de primire/trimitere de 16 KB pe conexiune.

Cifrul citit într-un bloc din piscina de tampon este procesat pe loc de rustls, iar textul în clar decodat este scris direct în tamponul apelantului; blocul este returnat imediat în piscă după ce este epuizat. Conexiunile idle de tip keep-alive nu ocupă niciun bloc de tampon, mașina de stări din spațiul utilizator alocând aproximativ 1,2 KB.

Pe Linux, cu caracteristica `ktls` activată, cheile de trimitere/primire sunt predate nucleului imediat ce handshaking-ul este finalizat: protecția înregistrărilor este transferată în soclu, memoria TLS din spațiul utilizator scade la 0, iar mecanismele de trimitere zero-copy precum `send_file` pot opera direct pe conexiunea criptată.

## Caracteristici principale

- Mașină de stări fără tampon: conexiunea păstrează doar starea și tabela de chei a rustls, fără un dublu tampon de înregistrări extensibil.
- Zero alocare la repaus: fereastra de cifr (`rx_buf`) și textul în clar intermediat (`PlainBuf`) sunt două blocuri alocate pe demand, fiecare fiind returnat în `BufPool` imediat ce este golit sau aflat la repaus, `live_block_cnt` revine la 0; fereastra de cifr crește de la 4 KB pe demand.
- Citire/scriere în flux la nivel de înregistrare: fiecare operație de citire/scriere procesează o înregistrare, tamponurile mari sunt divizate automat, resturile de text în clar din tamponurile mici sunt stocate intermediat până la următoarea citire.
- Închidere curată a jumătății: `shutdown` pe calea din spațiul utilizator trimite mai întâi `close_notify` și apoi închide direcția de scriere de nivel inferior; după închiderea de partea cealaltă, citirea returnează 0, iar o întrerupere raportează `UnexpectedEof`.
- Delegare în nucleu: sub caracteristica `ktls`, modulul `tls` din nucleu este detectat automat, comutarea în nucleu având loc la finalizarea handshaking-ului și în absența datelor reziduale; dacă nucleul nu este compatibil, rămâne transparent în spațiul utilizator.
- Forwardare a driverului: `TlsStream` forwardizează `AsDriverSock`, iar `hio_fs::send_file` poate scrie direct pe fluxul TLS.
- Negociere ALPN: `alpn_protocol` returnează protocolul de aplicație selectat la handshaking; `h2` și `http/1.1` sunt stocate într-un flag de un octet, lizibil și după delegarea în nucleu.
- Despărțire full-duplex: `into_split_with` divide conexiunea în jumătăți de citire/scriere conform closure-ului furnizat de apelant, ambele jumătăți partajând aceeași stare TLS, cu câte un lock unic per direcție, citirea și scrierea putând avansa simultan.

## Semantica după delegarea în nucleu

După ce protecția înregistrărilor este preluată de nucleu, spațiul utilizator nu mai analizează nicio înregistrare TLS, generând trei diferențe:

- Dacă transportul nu suportă mesajele de control `TLS_GET_RECORD_TYPE` (cmsg `recvmsg`), înregistrările de control post-handshaking (de exemplu `NewSessionTicket` din TLS 1.3, `close_notify`) vor face ca citirea din nucleu să eșueze cu `EIO`, în loc să fie returnate ca text în clar. După delegare, serverul trebuie să seteze `send_tls13_tickets = 0` dacă partenerul citește prin `recv`/`read` obișnuit.
- Nucleul nu poate emite proactiv `close_notify`; după delegare, `shutdown` execută doar o închidere parțială TCP.
- KeyUpdate și cache-ul de bilete de sesiune sunt eliberate odată cu mașina de stări din spațiul utilizator și nu mai sunt menținute după delegare.

## Structura modulului

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` și conducerea mașinii de stări.
- `src/ktls.rs`: conversie pur Rust a cheilor de flux în `KtlsKey`, precum și detectarea protocolului superior `tls` din nucleul Linux.
- `src/error.rs`: `TlsError` și mapezarea pe `io::Error`.
- `examples/tls_echo.rs`: demonstrație completă a handshaking-ului, ecoul și închiderii.

## Utilizare

Clientul folosește `TlsConnector::connect`, iar serverul `TlsAcceptor::accept`. Ambele acceptă orice flux care implementează `TlsIo` și pot partaja același `BufPool`.

Pentru a activa delegarea în nucleu, activați mai întâi extragerea cheilor, apoi activați caracteristica `ktls` în compilarea Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

După configurarea `alpn_protocols` în configurația rustls, rezultatul negociării poate fi interogat la finalizarea handshaking-ului:

```rust
let proto = tls.alpn_protocol();
```

## Despărțirea citirii/scrierii

După finalizarea handshaking-ului, `TlsStream` poate fi despărțit în două jumătăți, citirea și scrierea putând avansa independent:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` acceptă doar un `FnOnce(S) -> (R, W)`, astfel stratul TLS nu depinde de tipul specific de soclu, orice closure care poate despărți transportul fiind valid.

Cele două jumătăți partajă starea TLS și lock-urile unice pe ambele direcții: citirea cifrului ocupă doar lock-ul de citire, trimiterea înregistrării ocupă doar lock-ul de scriere, iar când un capăt așteaptă rețeaua, celălalt poate trimite. Fiecare jumătate oferă `is_ktls_offloaded`, `user_tls_size` și `alpn_protocol`. ALPN-ul post-despărțire este răspuns printr-un cache de un octet; protocoalele în afara `h2` și `http/1.1` sunt raportate doar de `TlsStream` înainte de despărțire.

Următorul exemplu complet și executabil corespunde lui `examples/tls_echo.rs`:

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
