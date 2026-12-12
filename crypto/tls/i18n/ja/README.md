[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_tls

hio の TLS レイヤ。[rustls](https://docs.rs/rustls) のバッファレス状態機械を直接駆動し、任意の `AsyncReadRent + AsyncWriteRent` ストリーム上で動作します。コネクションごとに 16 KB の送受信バッファを常駐させる必要がなくなりました。

暗号文がバッファプールの 1 ブロックに読み込まれると、その場で rustls に渡して処理します。復号された平文は呼び出し元のバッファに直接書き込まれ、ブロックが使い切られれば即座にプールへ返却されます。アイドル状態のキープアライブコネクションはバッファブロックを一切占有せず、ユーザーランドの状態機械は約 1.2 KB です。

Linux で `ktls` 機能を有効にすると、ハンドシェイク完了と同時に送受信鍵をカーネルに引き渡します。レコード保護がソケット側に移行し、ユーザーランドの TLS メモリは 0 に低下します。`send_file` などのゼロコピー送信器は、暗号化済みコネクションに直接作用できます。

## 主な特長

- バッファレス状態機械：コネクションは rustls の状態と鍵スケジュールのみを保持し、拡張可能なレコード用ダブルバッファを持ちません。
- アイドル時のゼロ占有：暗号文ウィンドウ（`rx_buf`）と一時退避用平文（`PlainBuf`）は、それぞれ独立したオンデマンド申請ブロックです。各々が排空されたりアイドルになったりすると即座に `BufPool` へ返却され、`live_block_cnt` は 0 に戻ります。暗号文ウィンドウは 4 KB を起点にオンデマンドで拡張されます。
- レコード単位のストリーミング読み書き：1 回の読み書きで 1 本のレコードを処理し、大きなバッファは自動で分割されます。小さなバッファに残った平文は次の読み取り用に一時退避されます。
- クリーンなハーフクローズ：ユーザーランド経路の `shutdown` はまず `close_notify` を送信し、それから下層の書き込み方向をクローズします。対側がクローズした後、読み取りは 0 を返し、切り詰められた場合は `UnexpectedEof` が報告されます。
- カーネルオフロード：`ktls` 機能ではカーネルの `tls` モジュールを自動検出し、ハンドシェイク完了かつ残余データがない状態でカーネルに移行します。カーネルがサポートしない場合は、シームレスにユーザーランドにとどまります。
- 透過ドライバー：`TlsStream` が `AsDriverSock` をフォワードし、`hio_fs::send_file` は TLS ストリーム上に直接書き込めます。
- ALPN 交渉：`alpn_protocol` はハンドシェイクで決定されたアプリケーションプロトコルを返します。`h2` と `http/1.1` は 1 バイトのマークとして保存され、カーネルオフロード後も読み取れます。
- フルダブル方向スプリット：`into_split_with` は呼び出し元が提供するクロージャに基づき、コネクションを読み・書きの半分に分割します。両側は同一の TLS 状態を共有し、各方向に 1 本のシングルクロックゲートを持ち、読み取りと書き込みを同時に進められます。

## カーネルオフロード後のセマンティクス

レコード保護がカーネルに引き渡された後、ユーザーランドでは TLS レコードの解析を一切行わないため、3 つの差異が生じます。

- トランスポートが `TLS_GET_RECORD_TYPE` コントロールメッセージ（`recvmsg` cmsg）をサポートしていない場合、ハンドシェイク後の制御レコード（TLS 1.3 の `NewSessionTicket`、`close_notify` など）は、平文として返される代わりにカーネルの読み取りが `EIO` で失敗します。オフロード後のサーバー側で、対側が通常の `recv`/`read` で読み取る場合は、`send_tls13_tickets = 0` を設定すべきです。
- カーネルは能動的に `close_notify` を送信できないため、オフロード後の `shutdown` は TCP ハーフクローズのみを行います。
- KeyUpdate とセッションチケットキャッシュはユーザーランドの状態機械とともに解放され、オフロード後は維持されません。

## モジュール構成

- `src/stream.rs`：`TlsConnector`、`TlsAcceptor`、`TlsStream`、`TlsReadHalf`、`TlsWriteHalf`、`TlsIo`、`SecretExtract` および状態機械のドライバー。
- `src/ktls.rs`：トラフィック鍵から `KtlsKey` への純 Rust 変換、および Linux カーネル `tls` 上位プロトコルの検出。
- `src/error.rs`：`TlsError` と `io::Error` へのマッピング。
- `examples/tls_echo.rs`：ハンドシェイク、エコー、クローズの完全デモ。

## 使用方法

クライアントは `TlsConnector::connect`、サーバーは `TlsAcceptor::accept` を使用します。いずれも `TlsIo` を実装する任意のストリームを受け取り、同じ `BufPool` を共有できます。

カーネルオフロードを有効にするには、まず鍵抽出をオンにし、Linux ビルドで `ktls` 機能を有効にします。

```rust
use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_store)
  .with_no_client_auth();
cfg.enable_secret_extraction();
```

rustls の設定で `alpn_protocols` を設定した後、ハンドシェイク終了時に交渉結果をクエリできます。

```rust
let proto = tls.alpn_protocol();
```

## 読み書きスプリット

ハンドシェイク完了後、`TlsStream` を読み・書きの 2 半に分割し、それぞれが独立に進行できます。

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` は `FnOnce(S) -> (R, W)` を 1 つのみ受け取るため、TLS レイヤは特定のソケット型に依存しません。トランスポートを分割できる任意のクロージャが利用可能です。

両半は TLS 状態と 2 方向のシングルクロックゲートを共有します。暗号文の読み取りは読みゲートを、レコード送信は書きゲートを占有するだけなので、片側がネットワークを待ってももう片側は送信できます。各半は `is_ktls_offloaded`、`user_tls_size`、`alpn_protocol` を提供します。スプリット後の ALPN は 1 バイトのキャッシュで応答し、`h2` や `http/1.1` 以外のプロトコルはスプリット前に `TlsStream` が報告するのみです。

以下は `examples/tls_echo.rs` に対応する完全な実行可能な例です。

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
