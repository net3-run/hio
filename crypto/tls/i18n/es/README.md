[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

El nivel TLS de hio. Impulsa directamente la máquina de estados sin búfer de [rustls](https://docs.rs/rustls), ejecutándose sobre cualquier flujo `AsyncReadRent + AsyncWriteRent`, y ya no mantiene de forma permanente 16 KB de búfer de transmisión y recepción por conexión.

Después de leer el texto cifrado en un bloque del pool de búferes, se entrega in situ a rustls para su procesamiento; el texto claro descifrado se escribe directamente en el búfer del llamante. Cuando el bloque se agota, se devuelve de inmediato al pool. Las conexiones de keepalive en estado inactivo no ocupan ningún bloque de búfer, y la máquina de estados en el espacio de usuario ocupa aproximadamente 1,2 KB.

Cuando se activa la característica `ktls` en Linux, una vez que se completa el handshake, las claves de transmisión y recepción se entregan al kernel: la protección de registros se traslada al socket, la memoria TLS en el espacio de usuario se reduce a 0, y los transmisores sin copia como `send_file` pueden actuar directamente sobre conexiones ya cifradas.

## Características principales

- Máquina de estados sin búfer: la conexión solo conserva el estado y la tabla de claves de rustls, sin búfer doble de registros que pueda crecer.
- Consumo cero en estado inactivo: la ventana de texto cifrado (`rx_buf`) y el búfer temporal de texto claro (`PlainBuf`) son dos bloques independientes que se solicitan según necesidad; cada uno, al vaciarse o quedar inactivo, se devuelve de inmediato a `BufPool`, y `live_block_cnt` vuelve a 0. La ventana de texto cifrado crece según necesidad desde 4 KB.
- Lectura y escritura de flujo a nivel de registro: cada operación de lectura o escritura procesa un registro; los búferes grandes se dividen automáticamente, y el texto claro residual de los búferes pequeños se almacena temporalmente para la siguiente lectura.
- Cierre parcial limpio: `shutdown` en la ruta del espacio de usuario envía primero `close_notify` y luego cierra la dirección de escritura subyacente; después de que el otro extremo cierra, la lectura devuelve 0, y si hay truncamiento, se reporta `UnexpectedEof`.
- Desplazamiento al kernel: con la característica `ktls`, se detecta automáticamente el módulo `tls` del kernel; cuando el handshake se completa y no hay datos residuales, se cambia al kernel. Si el kernel no lo admite, se permanece de forma transparente en el espacio de usuario.
- Controlador de paso directo: `TlsStream` reenvía `AsDriverSock`, y `hio_fs::send_file` puede escribir directamente sobre un flujo TLS.
- Negociación ALPN: `alpn_protocol` devuelve el protocolo de aplicación seleccionado durante el handshake; `h2` y `http/1.1` se almacenan en una marca de un byte, que aún puede leerse después del desplazamiento al kernel.
- División de duplex completo: `into_split_with` divide la conexión en dos mitades de lectura y escritura según la función cerrada proporcionada por el llamador; ambas mitades comparten el mismo estado TLS, cada dirección tiene una puerta de un solo núcleo, y la lectura y la escritura pueden avanzar simultáneamente.

## Semántica después del desplazamiento al kernel

Después de transferir la protección de registros al kernel, el espacio de usuario ya no analiza ningún registro TLS, lo que produce tres diferencias:

- Si la transmisión no admite el mensaje de control `TLS_GET_RECORD_TYPE` (cmsg de `recvmsg`), los registros de control posteriores al handshake (como `NewSessionTicket` y `close_notify` de TLS 1.3) provocarán que las lecturas del kernel fallen con `EIO` en lugar de devolver texto claro. En un servidor desplazado al kernel, si el otro extremo realiza lecturas con `recv`/`read` estándar, se debe configurar `send_tls13_tickets = 0`.
- El kernel no puede emitir `close_notify` de forma activa; `shutdown` después del desplazamiento al kernel solo realiza un cierre parcial TCP.
- KeyUpdate y la caché de tickets de sesión se liberan junto con la máquina de estados del espacio de usuario, y ya no se mantienen después del desplazamiento al kernel.

## Estructura de módulos

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` y el controlador de la máquina de estados.
- `src/ktls.rs`: conversión en Rust puro de las claves de tráfico a `KtlsKey`, y detección del protocolo de capa superior de `tls` del kernel Linux.
- `src/error.rs`: `TlsError` y la asignación a `io::Error`.
- `examples/tls_echo.rs`: demostración completa del handshake, eco y cierre.

## Uso

El cliente usa `TlsConnector::connect`, y el servidor usa `TlsAcceptor::accept`. Ambos aceptan cualquier flujo que implemente `TlsIo` y pueden compartir el mismo `BufPool`.

Para activar el desplazamiento al kernel, primero se activa la extracción de claves y luego se habilita la característica `ktls` en la compilación Linux:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

Después de configurar `alpn_protocols` en la configuración de rustls, una vez que termina el handshake, se puede consultar el resultado de la negociación:

```rust
let proto = tls.alpn_protocol();
```

## Dividir la lectura y la escritura

Después de que se completa el handshake, se puede dividir `TlsStream` en dos mitades para que la lectura y la escritura avancen por separado:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` solo acepta una `FnOnce(S) -> (R, W)`, por lo que la capa TLS no depende de un tipo de socket concreto; cualquier función cerrada capaz de dividir la transmisión es válida.

Ambas mitades comparten el estado TLS y las puertas de un solo núcleo de ambas direcciones: leer texto cifrado solo ocupa la puerta de lectura, y enviar registros solo ocupa la puerta de escritura, por lo que cuando un extremo espera a la red, el otro aún puede enviar. Cada mitad ofrece `is_ktls_offloaded`, `user_tls_size` y `alpn_protocol`. La ALPN después de la división se responde con una caché de un byte; los protocolos distintos de `h2` y `http/1.1` solo los reporta `TlsStream` antes de la división.

El siguiente ejemplo completo y ejecutable corresponde a `examples/tls_echo.rs`:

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
