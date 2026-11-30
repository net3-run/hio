[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio 的 TLS 層。它直接驅動 [rustls](https://docs.rs/rustls) 的無緩衝狀態機，跑在任意 `AsyncReadRent + AsyncWriteRent` 串流之上，不再為每條連接常駐 16 KB 收發緩衝。

密文讀入一個緩衝池塊後原地交給 rustls 處理，解密的明文直接寫入呼叫者的緩衝；塊一旦用盡立刻歸還池中。閒置保活連接不佔任何緩衝塊，使用者態狀態機約 1.2 KB。

在 Linux 上開啟 `ktls` 特性後，握手一完成就把收發金鑰交給核心：記錄保護移入 socket，使用者態 TLS 記憶體降為 0，`send_file` 等零拷貝發送器可以直接作用於已加密的連接。

## 核心特點

- 無緩衝狀態機：連接只保留 rustls 的狀態與金鑰表，沒有可增長的記錄雙緩衝。
- 閒置零佔用：密文視窗（`rx_buf`）與暫存明文（`PlainBuf`）是兩個獨立的按需申請塊，各自排空或閒置時立即歸還 `BufPool`，`live_block_cnt` 回到 0；密文視窗從 4 KB 起按需增長。
- 記錄級串流讀寫：一次讀寫處理一條記錄，大緩衝自動切分，小緩衝的殘餘明文暫存到下一次讀取。
- 乾淨的半關閉：使用者態路徑的 `shutdown` 先發送 `close_notify` 再關閉底層寫方向；對端關閉後讀取回傳 0，截斷則報 `UnexpectedEof`。
- 核心卸載：`ktls` 特性下自動偵測核心 `tls` 模組，握手完成且無殘餘資料時切換到核心；核心不支援則無縫留在使用者態。
- 透傳驅動：`TlsStream` 轉發 `AsDriverSock`，`hio_fs::send_file` 可以直接寫在 TLS 串流上。
- ALPN 協商：`alpn_protocol` 回傳握手選定的應用協定；`h2` 與 `http/1.1` 存入一字節標記，核心卸載後仍可讀取。
- 全雙工拆分：`into_split_with` 按呼叫方提供的閉包把連接分成讀寫兩半，兩側共享同一份 TLS 狀態，每個方向一把單核門，讀與寫可以同時推進。

## 核心卸載後的語義

記錄保護交給核心後，使用者態不再解析任何 TLS 記錄，由此產生三處差異：

- 若傳輸不支援 `TLS_GET_RECORD_TYPE` 控制訊息（`recvmsg` cmsg），握手後的控制記錄（如 TLS 1.3 `NewSessionTicket`、`close_notify`）會讓核心讀取以 `EIO` 失敗，而不是作為明文回傳。卸載後的伺服器端若對端用普通 `recv`/`read` 讀取，應設定 `send_tls13_tickets = 0`。
- 核心無法主動發出 `close_notify`，卸載後的 `shutdown` 只做 TCP 半關閉。
- KeyUpdate 與工作階段票證快取隨使用者態狀態機一併釋放，卸載後不再維護。

## 模組結構

- `src/stream.rs`：`TlsConnector`、`TlsAcceptor`、`TlsStream`、`TlsReadHalf`、`TlsWriteHalf`、`TlsIo`、`SecretExtract` 與狀態機驅動。
- `src/ktls.rs`：流量金鑰到 `KtlsKey` 的純 Rust 轉換，以及 Linux 核心 `tls` 上層協定偵測。
- `src/error.rs`：`TlsError` 與到 `io::Error` 的對應。
- `examples/tls_echo.rs`：完整示範握手、回顯與關閉。

## 使用

客戶端用 `TlsConnector::connect`，伺服器端用 `TlsAcceptor::accept`。兩者皆接收任意實現 `TlsIo` 的串流，並可共享同一個 `BufPool`。

要啟用核心卸載，先開啟金鑰擷取，再在 Linux 建構中啟用 `ktls` 特性：

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

在 rustls 組態中設定 `alpn_protocols` 後，握手結束即可查詢協商結果：

```rust
let proto = tls.alpn_protocol();
```

## 拆分讀寫

握手完成後可以把 `TlsStream` 拆成兩半，讓讀與寫各自推進：

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` 只接收一個 `FnOnce(S) -> (R, W)`，因此 TLS 層不依賴具體 socket 類型，任何能拆分傳輸的閉包都可以。

兩半共享 TLS 狀態與兩個方向的單核門：讀取密文只佔用讀門，發送記錄只佔用寫門，一端等待網路時另一端仍能發送。每半都提供 `is_ktls_offloaded`、`user_tls_size` 與 `alpn_protocol`。拆分後的 ALPN 由一字節快取回答，`h2`、`http/1.1` 之外的協定只在拆分前由 `TlsStream` 報告。

以下完整可執行範例對應 `examples/tls_echo.rs`：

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
