[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

A capa TLS de hio. Controla directamente a máquina de estados sen búferes de [rustls](https://docs.rs/rustls), execútase sobre calquera fluxo `AsyncReadRent + AsyncWriteRent` e xa non mantén 16 KB de búferes de envío e recepción residentes por conexión.

Despois de ler o texto cifrado nun bloque do conxunto de búferes, rustls procésao no mesmo lugar; o texto simple descifrado escríbese directamente no búfer do chamador e o bloque devólvese ao conxunto en canto se esgota. As conexións inactivas mantidas abertas non ocupan ningún bloque de búfer e a máquina de estados en espazo de usuario ocupa uns 1,2 KB.

Ao activar a característica `ktls` en Linux, en canto remata a negociación entréganlle as claves de envío e recepción ao kernel: a protección dos rexistros pasa ao socket, a memoria TLS en espazo de usuario redúcese a 0 e os emisores sen copia como `send_file` poden actuar directamente sobre conexións xa cifradas.

## Características principais

- Máquina de estados sen búferes: a conexión só conserva o estado de rustls e a táboa de claves, sen búferes duplos de rexistros que poidan crecer.
- Ocupación cero en inactividade: a ventá de texto cifrado (`rx_buf`) e o texto simple temporal (`PlainBuf`) son dous bloques independentes que se solicitan segundo sexa necesario; cada un devólvese inmediatamente a `BufPool` cando se baleira ou queda inactivo e `live_block_cnt` volve a 0; a ventá de texto cifrado medra segundo sexa necesario a partir de 4 KB.
- Lectura e escritura en fluxo por rexistros: cada operación procesa un rexistro, os búferes grandes divídense automaticamente e o texto simple restante dos búferes pequenos gárdase temporalmente ata a seguinte lectura.
- Semipeche limpo: na ruta en espazo de usuario, `shutdown` envía primeiro `close_notify` e despois pecha a dirección de escritura subxacente; cando o extremo remoto pecha, a lectura devolve 0 e, se hai truncamento, informa de `UnexpectedEof`.
- Descarga no kernel: coa característica `ktls`, detéctase automaticamente o módulo `tls` do kernel e cámbiase a este cando remata a negociación e non quedan datos residuais; se o kernel non o admite, a conexión permanece en espazo de usuario de xeito transparente.
- Controlador transparente: `TlsStream` reenvía `AsDriverSock`, polo que `hio_fs::send_file` pode escribir directamente nun fluxo TLS.
- Negociación de ALPN: `alpn_protocol` devolve o protocolo de aplicación seleccionado na negociación; `h2` e `http/1.1` gárdanse nunha marca dun byte e aínda se poden ler despois da descarga no kernel.
- División en dúplex completo: `into_split_with` divide a conexión en mitades de lectura e escritura mediante o closure fornecido polo chamador; ambos os lados comparten o mesmo estado TLS, cada dirección ten unha porta dun só núcleo e a lectura e a escritura poden avanzar ao mesmo tempo.

## Semántica despois da descarga no kernel

Unha vez que a protección dos rexistros pasa ao kernel, o espazo de usuario xa non analiza ningún rexistro TLS, o que produce tres diferenzas:

- Se o transporte non admite as mensaxes de control `TLS_GET_RECORD_TYPE` (`recvmsg` cmsg), os rexistros de control posteriores á negociación (como `NewSessionTicket` e `close_notify` de TLS 1.3) farán que a lectura do kernel falle con `EIO`, en lugar de devolverse como texto simple. Se o servidor está descargado no kernel e o extremo remoto le cun `recv`/`read` normal, débese configurar `send_tls13_tickets = 0`.
- O kernel non pode enviar `close_notify` por iniciativa propia, polo que `shutdown` despois da descarga só realiza un semipeche de TCP.
- O estado de KeyUpdate e a caché de tickets de sesión libéranse xunto coa máquina de estados en espazo de usuario e xa non se manteñen despois da descarga.

## Estrutura dos módulos

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` e o controlador da máquina de estados.
- `src/ktls.rs`: conversión en Rust puro das claves de tráfico a `KtlsKey` e detección do protocolo de capa superior `tls` do kernel de Linux.
- `src/error.rs`: `TlsError` e o mapeado a `io::Error`.
- `examples/tls_echo.rs`: demostración completa da negociación, o eco e o peche.

## Uso

O cliente usa `TlsConnector::connect` e o servidor usa `TlsAcceptor::accept`. Ámbolos dous aceptan calquera fluxo que implemente `TlsIo` e poden compartir o mesmo `BufPool`.

Para activar a descarga no kernel, primeiro hai que activar a extracción de claves e despois habilitar a característica `ktls` na compilación para Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Despois de configurar `alpn_protocols` na configuración de rustls, pódese consultar o resultado da negociación en canto esta remata:

```rust
let proto = tls.alpn_protocol();
```

## División da lectura e a escritura

Unha vez rematada a negociación, pódese dividir `TlsStream` en dúas mitades para que a lectura e a escritura avancen de forma independente:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` só acepta un `FnOnce(S) -> (R, W)`, polo que a capa TLS non depende dun tipo de socket concreto e serve calquera closure que poida dividir o transporte.

As dúas mitades comparten o estado TLS e as portas dun só núcleo das dúas direccións: a lectura de texto cifrado só ocupa a porta de lectura e o envío de rexistros só ocupa a de escritura, polo que unha metade pode seguir enviando mentres a outra espera pola rede. Cada metade ofrece `is_ktls_offloaded`, `user_tls_size` e `alpn_protocol`. Despois da división, a consulta de ALPN respóndese desde unha caché dun byte; os protocolos distintos de `h2` e `http/1.1` só os informa `TlsStream` antes da división.

O seguinte exemplo completo e executable corresponde a `examples/tls_echo.rs`:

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
