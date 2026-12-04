[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio의 TLS 계층입니다. [rustls](https://docs.rs/rustls)의 비버퍼 상태 머신을 직접 구동하며, 임의의 `AsyncReadRent + AsyncWriteRent` 스트림 위에서 작동하여 각 연결마다 상시 16 KB 수신/전송 버퍼를 점유하지 않습니다.

암호문은 버퍼 풀 블록에 읽혀진 후 그 위치에서 바로 rustls에 전달되어 처리되며, 복호화된 평문은 호출자의 버퍼에 직접 쓰입니다. 블록이 소진되면 즉시 풀로 반환됩니다. 유휴 유지 연결은 어떤 버퍼 블록도 점유하지 않으며, 사용자 공간 상태 머신은 약 1.2 KB입니다.

Linux에서 `ktls` 기능을 활성화하면 핸드셰이크 완료 즉시 송수신 키를 커널에 이관합니다: 기록 보호가 소켓으로 이동하고, 사용자 공간 TLS 메모리는 0으로 줄며, `send_file` 등 제로카피 송신기가 암호화된 연결에 직접 적용됩니다.

## 핵심 특징

- 비버퍼 상태 머신: 연결은 rustls의 상태와 키 테이블만 유지하며, 확장 가능한 기록 이중 버퍼가 없습니다.
- 유휴 제로 점유: 암호문 창(`rx_buf`)과 임시 평문(`PlainBuf`)은 두 개의 독립적 온디맨드 할당 블록으로, 각자 비워지거나 유휴 상태가 되면 즉시 `BufPool`에 반환되어 `live_block_cnt`가 0으로 복귀합니다. 암호문 창은 4 KB에서 시작해 필요에 따라 확장됩니다.
- 기록 수준 스트리밍 읽기/쓰기: 읽기/쓰기 1회마다 기록 1개를 처리하며, 큰 버퍼는 자동 분할되고, 작은 버퍼의 잔여 평문은 다음 읽기까지 임시 보관됩니다.
- 정확한 반폐쇄: 사용자 공간 경로에서 `shutdown`은 `close_notify`를 먼저 전송한 후 하위 쓰기 방향을 닫습니다. 상대방이 닫으면 읽기는 0을 반환하고, 중간에 끊기면 `UnexpectedEof`가 보고됩니다.
- 커널 오프로드: `ktls` 기능에서 커널 `tls` 모듈을 자동으로 감지하며, 핸드셰이크 완료 및 잔여 데이터가 없을 때 커널로 전환합니다. 커널이 지원하지 않으면 사용자 공간에 그대로 유지됩니다.
- 투과 드라이버: `TlsStream`은 `AsDriverSock`를 전달하며, `hio_fs::send_file`이 TLS 스트림에 직접 쓸 수 있습니다.
- ALPN 협상: `alpn_protocol`은 핸드셰이크에서 선택된 애플리케이션 프로토콜을 반환합니다. `h2`와 `http/1.1`은 1바이트 마크로 저장되어 커널 오프로드 후에도 읽을 수 있습니다.
- 전이중 분리: `into_split_with`은 호출자가 제공하는 클로저에 따라 연결을 읽기/쓰기 두 부분으로 분리하며, 양쪽이 동일한 TLS 상태를 공유하고 각 방향에 단일 코어 스핀 락 하나씩 있어 읽기와 쓰기가 동시에 진행될 수 있습니다.

## 커널 오프로드 이후 의미

기록 보호를 커널에 이관한 후, 사용자 공간에서는 더 이상 TLS 기록을 파싱하지 않으며, 이로 인해 세 가지 차이가 발생합니다:

- 전이 `TLS_GET_RECORD_TYPE` 제어 메시지(`recvmsg` cmsg)를 지원하지 않으면, 핸드셰이크 이후의 제어 기록(예: TLS 1.3 `NewSessionTicket`, `close_notify`)은 커널 읽기가 `EIO`로 실패하게 되며 평문으로 반환되지 않습니다. 오프로드된 서버에서 상대방이 일반 `recv`/`read`로 읽는 경우 `send_tls13_tickets = 0`을 설정해야 합니다.
- 커널은 능동적으로 `close_notify`를 보낼 수 없으며, 오프로드 후의 `shutdown`은 TCP 반폐쇄만 수행합니다.
- KeyUpdate와 세션 티켓 캐시는 사용자 공간 상태 머신과 함께 해제되며, 오프로드 후 더 이상 유지되지 않습니다.

## 모듈 구조

- `src/stream.rs`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` 및 상태 머신 드라이버.
- `src/ktls.rs`: 트래픽 키에서 `KtlsKey`로의 순수 Rust 변환 및 Linux 커널 `tls` 상위 계층 프로토콜 탐지.
- `src/error.rs`: `TlsError`와 `io::Error`로의 매핑.
- `examples/tls_echo.rs`: 핸드셰이크, 에코 및 종료를 완전하게 시연합니다.

## 사용

클라이언트는 `TlsConnector::connect`, 서버는 `TlsAcceptor::accept`를 사용합니다. 양쪽 모두 `TlsIo`를 구현한 임의의 스트림을 수신하며, 동일한 `BufPool`을 공유할 수 있습니다.

커널 오프로드를 활성화하려면 먼저 키 추출을 켠 후 Linux 빌드에서 `ktls` 기능을 활성화합니다:

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls 설정에서 `alpn_protocols`를 설정한 후, 핸드셰이크 완료 시 협상 결과를 조회할 수 있습니다:

```rust
let proto = tls.alpn_protocol();
```

## 읽기/쓰기 분리

핸드셰이크 완료 후 `TlsStream`을 두 부분으로 분리하여 읽기와 쓰기가 각각 독립적으로 진행되게 할 수 있습니다:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with`은 단일 `FnOnce(S) -> (R, W)`만 수신하므로, TLS 계층은 구체적인 소켓 타입에 의존하지 않으며, 전송을 분리할 수 있는 임의의 클로저를 사용할 수 있습니다.

두 부분은 TLS 상태와 양방향의 단일 코어 스핀 락을 공유합니다: 암호문 읽기는 읽기 락만 점유하고, 기록 전송은 쓰기 락만 점유하며, 한쪽이 네트워크를 기다리는 동안 다른 쪽은 여전히 전송할 수 있습니다. 각 부분은 `is_ktls_offloaded`, `user_tls_size`, `alpn_protocol`을 제공합니다. 분리 후 ALPN은 1바이트 캐시로 응답하며, `h2`와 `http/1.1` 외의 프로토콜은 분리 전에만 `TlsStream`이 보고합니다.

다음 완전한 실행 가능 예제는 `examples/tls_echo.rs`에 해당합니다:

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
