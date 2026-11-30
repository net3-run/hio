[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

hio ランタイムの Linux バックエンド。`io_uring` の生カーネルインターフェースを直接使用し、シングルコア実行ループに対してトポロジー検出、ハイブリッドウェイクアップ、固定ファイルスロット、TCP、カーネル TLS、UDP バッチ処理とセグメント集約、Unix ドメインソケット、およびファイル非同期原語を提供する。

完了型カーネルリクエストは返却前にバッファとディスクリプタ状態を保持し続け、通常の OS スレッドはどのリングにも所属しない。`hio_linux` はリングインスタンス、in-flight スロット、バッファプールのすべてを単一ワークコアに固定し、スレッド間で共有するのはウェイクアップハンドル `LinuxWake` のみ。ウェイクアップは共有アトミック・アワイクフラグを優先し、同一プロセス内のワークコアからはメッセージリング経由で完了イベントを直接投递できる。

## 主な特徴

- ゼロラップカーネルインターフェース：SQE、CQE、共有リングヘッダはカーネル ABI に従いバイト単位でマッピングし、コンパイル期のサイズとオフセットのアサーションで検証する。サードパーティのラップライブラリを経由しない。
- 段階的機能ネゴシエーション：リング初期化時はカーネルバージョンのサポート度に応じて `EINVAL` フラグをフォールバックし、オペコード探索とリングディスクリプタ登録はいずれもベストエフォートで有効化し、未対応時は汎用パスにフォールバックする。
- ハイブリッド・クロスコアウェイクアップ：`LinuxWake` はアワイクフラグ、`eventfd`、ターゲットリングディスクリプタを保持する。ターゲットコアがスリープ中でなければシステムコールは発火せず、ワークコア間は `IORING_OP_MSG_RING` によるゼロハンドル投递を優先し、通常のスレッドは `eventfd` にフォールバックする。
- 非同期キャンセルとオーファン回収：`OpFuture` が in-flight 状態で破棄されると、バッファの所有権をスロットコンテキストに移譲し非同期キャンセルをキューイングする。カーネルの遅延返却後にバッファ、バッファリング借出ブロック、または新規受信ディスクリプタを解放する。
- 1回のサブミット待機：ウェイクアップポーリングとステージ済みのサブミットは同じ `submit_and_wait(1, ...)` でカーネルに渡され、待機ラウンドではサブミットのためにシステムコールを追加で1回実行する必要がありません。
- 一時バッファの再利用：短いパスでのオープンと小規模なスキャッター／ギャザーはドライバー内の `ScratchPool` を共有し、パスバッファと `iovec` テーブルを各ラウンドで再利用します。アイドル時には保持上限に応じて回収を抑制します。
- 1回のスロット検索：完了イベントでは、1回の `get_checked_mut` で世代の検証とスロットの取得を同時に行い、解放済みまたは古くなった完了はテーブルを再検索せずにそのまま破棄します。
- 同期破棄：`LinuxFile` と `LinuxSock` は単一スレッド用の `Rc<OwnedFd>` を共有し、実行中の各操作がそのクローンを保持します。`Drop` はデフォルトの `file_drop` / `sock_drop` を通じて呼び出しスレッド上でキャンセルセーフに解放し、タスクをキューに入れません。
- 条件付きアイドル回収：`has_dirty_reclaim` は、slab に回収可能なページが存在する場合、回収フックが登録されている場合、またはスクラッチバッファが保持上限を超えた場合にのみ真に設定されます。そのため、アイドルループは空転することなく無期限にブロックできます。
- 直交的機能スライス：`net`、`tcp`、`udp`、`uds`、`fs`、`ktls` はそれぞれ独立にコンパイルゲートされる。非 Linux ターゲットでも正常にコンパイル可能であり、`LinuxError` のみをエクスポートする。

## 機能ゲート

| 機能名           | 連動有効化                       | 追加機能                                                                                            |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| デフォルト空機能 | なし                             | `LinuxPlatform`、`LinuxDriver`、`LinuxWake`、`LinuxTopo`、`LinuxClock`、`LinuxError`                |
| `net`            | なし                             | スパース固定ファイルスロットテーブル、`UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf` |
| `tcp`            | `net`                            | `TcpDriver` 実装、バッファリング受信（`ENOBUFS` 再補含）と `SEND_ZC` ゼロコピー書きフォールバック   |
| `ktls`           | なし（`tcp` と同時有効化が必要） | `SOL_TLS` / `TCP_ULP` 鍵インストールと `AsKtlsFd`                                                   |
| `udp`            | `net`                            | `UdpDriver` 実装、64 パケットバッチ収送、GSO/GRO セグメント集約、非ブロックバースト高速パス         |
| `uds`            | `net`                            | `UdsDriver` 実装、`AF_UNIX` パスと抽象ソケットの非同期接続・収送                                    |
| `fs`             | なし                             | `LinuxFile`、`FsDriver` 定点読み書き、`O_DIRECT`、`fsync`/`fdatasync`、事前確保とディレクトリ管理   |

`fs` と `tcp` を同時に有効化すると、`LinuxDriver` は `SendFileDriver` を追加実装し、パイププールの `splice` を介してファイルからソケットへのゼロコピー転送を行う。

## ファイル構成

- `src/lib.rs`：モジュール構成、機能ゲート、crate ルートの公開エクスポート。
- `src/error.rs`：`LinuxError` と `io::Error` への変換。
- `src/topo.rs`：`LinuxTopo` トポロジー解析（cgroup/cpuset クォータ準拠）と `LinuxClock`。
- `src/uring/abi.rs`：`io_uring` カーネル構造体、定数、`op_code` とシステムコールラッパ。
- `src/uring/ring.rs`：リングメモリマッピング、送信・完了カーソル進行。
- `src/uring/mod.rs`：`LinuxPlatform` と `LinuxDriver` イベントループ実装。
- `src/wake.rs`：アトミックアワイクフラグ、`eventfd`、メッセージリングウェイクアップ実装 `LinuxWake`。
- `src/cancel.rs`：`UringOp`、`OpFuture` キャンセル回収状態機械とタイムアウト原語。
- `src/net.rs`：スパース固定ファイルスロット、`LinuxSock`、`UnboundSock`、`LinuxBufPool` と `NetDriver`。
- `src/bufring.rs`：カーネル登録バッファリング `PbufRing` とスロット回収。
- `src/tcp.rs`：`TcpDriver`、ベクトル収送と `MSG_FASTOPEN` 接続。
- `src/tcp_zc.rs`：マネージド受信、バッファリング `ENOBUFS` 自己修復、`SEND_ZC` ゼロコピー送信。
- `src/ktls.rs`：`SOL_TLS` 鍵構造体と `install_ktls_key`。
- `src/udp.rs`：`UdpDriver`、GSO/GRO コントロールメッセージの符号化/復号、未対応カーネルの自動フォールバック。
- `src/uds.rs`：`UdsDriver` とオーファン接続受信ディスクリプタ回収。
- `src/fs.rs`：`LinuxFile` と `FsDriver` の全非同期ファイル・ディレクトリ・同期原語。
- `src/splice.rs`：パイププールの管理と `SendFileDriver`。
- `examples/wake_cancel.rs`：スレッド間ウェイクアップ、非同期ヌル操作、タイムアウトバッファ返却のデモ。

## 使用法とインターフェース

以下は `examples/wake_cancel.rs` に対応する完全実行可能例：

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### 基礎ドライバーとクロスコアウェイクアップ

- `LinuxPlatform` は `Platform` を実装し、`new_driver` 経由で現在のスレッドにバインドした `Rc<LinuxDriver>` とスレッド間渡込可能な `LinuxWake` を生成する。
- `LinuxDriver` は `IoDriver`（`submit_wait`、`flush_submit`、`reclaim_idle`、`has_dirty_reclaim`、`local_wake`）を実装し、`nop`、`timeout_with_buf`、`submit_nop`、`submit_poll_in`、`take_slot_res` に加え、状態を観測するメソッド（`setup_flag`、`feat_flag`、`supports_op`、`ring_registered`、`no_iowait`、`live_slot_cnt`、`live_page_cnt`、`msg_wake_cnt`、`event_wake_cnt`）を提供します。
- `LinuxWake` は `RemoteWake` を実装する。`wake` は通常スレッド向け、`wake_from_core` は呼び出しスレッドがドライバーを保持している場合にメッセージリングによる直接投递を優先する。
- `op_code` は内部プローブが使用する `io_uring` オペコード定数を公開する。

### トポロジー検出とクロック

- `LinuxTopo` は `Topology` を実装し、システム CPU、NUMA ノード、SMT グループ、cpuset/cgroup 制限を読み取り、コアアフィニティバインドを提供する。
- `LinuxClock` は `Clock` を実装し、`mono_now_ns` が単調ナノ秒タイムスタンプを返す。
- `platform::IS_NATIVE` は現在のビルドが Linux プラットフォーム向けかどうかを示す。

### 汎用ソケットと固定ファイルテーブル

`net` 機能を有効化する必要がある。

- `UnboundSock` は特定の `io_uring` リングにバインドされていない底层ソケットディスクリプタをカプセル化する（`AsRawFd` と `AsFd` を実装し、`domain` / `sock_type` でプロトコルファミリーと型を確認可能）。`sock_adopt` 経由でターゲットコアへ移行できる。
- `LinuxSock` は任意の固定ファイルスロットインデックスを保持し（`fixed_idx`、`raw_fd`、`detach_fd`、`domain`、`sock_type`）、所有権の破棄時にスロットを自動解除登録してディスクリプタを閉じる。
- `LinuxBufPool` と `LinuxManagedBuf` はページアリーナ管理による受信バッファを提供し、カーネルバッファリング登録に対応する（`pbuf_active`、`enobuf_cnt`、`alloc`、`live_buf_cnt`、`live_arena_cnt`、`mapped_byte_cnt`、`buf_cap`、`buf_len`）。
- `LinuxDriver` は `NetDriver`（`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、デフォルトの `sock_drop`）を実装し、固定ファイルテーブルの観測・ポーリング用インターフェイス（`fixed_fd_cap`、`fixed_fd_live_cnt`、`fixed_fd_active`、`submit_poll_sock`）を提供します。

### TCP 転送とカーネル暗号化

- `tcp` 機能を有効化すると、`LinuxDriver` は `TcpDriver` を実装し、`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`（TFO 接続対応）、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec`、`tcp_shutdown` をカバーする。
- `tcp` と `ktls` を同時に有効化すると、`install_ktls_key`、`SOL_TLS`、`TCP_ULP`、`TLS_TX`/`TLS_RX`、`TLS_1_2_VERSION`/`TLS_1_3_VERSION`、`TLS_CIPHER_*` 定数と `TlsCryptoInfo` 系列構造体をエクスポートし、`LinuxSock` は `AsKtlsFd` を介してカーネルへの送受信鍵注入をサポートする。

### UDP バッチ処理とセグメント集約

`udp` 機能を有効化する必要がある。

- `LinuxDriver` は `UdpDriver` を実装し、同期設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`）、非同期シングルパケット・バッチ収送（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）、非ブロック高速パス（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）を含む。
- バッチ上限は 64 データグラム、GSO 単パケット負載上限はプロトコルファミリー別で IPv4 65507 バイト / ネイティブ IPv6 65487 バイトに収束する（`gso_max_seg` プローブ失敗またはダウングレード後は 1 を返す）。カーネルが `UDP_SEGMENT` を未対応または超過エラーを返す場合は、自動分割または `sendmmsg` パスへの切替で送信する。

### Unix ドメインソケット

`uds` 機能を有効化する必要がある。

- `LinuxDriver` は `UdsDriver` を実装し、`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send`、`uds_shutdown` を提供し、パスおよび抽象名前空間ソケットに対応する。

### ファイル操作とゼロコピー送信

- `fs` フィーチャーを有効にすると、`LinuxFile`（`raw_fd` と `AsRawFd`）をエクスポートし、`LinuxDriver` は `FsDriver` を実装して、`direct_supported` プローブ、`file_open`、`file_read_at`、`file_write_at`、`file_sync`（`SyncMode::Data` と `SyncMode::Barrier` は `IORING_FSYNC_DATASYNC` を使用）、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、デフォルトの `file_drop`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir` を提供します。
- `fs` と `tcp` を同時に有効化すると、`LinuxDriver` は `SendFileDriver::send_file_raw` を実装し、コア内ペアパイプをキャッシュして `splice` でファイル領域をストリームソケットへ非同期転送する。

### 非 Linux クロスビルド

非 Linux ターゲットではドライバー、ネットワーク、ファイル型をエクスポートせず、`LinuxError` と `From<LinuxError> for io::Error` のみを保持する。上位ワークスペースが macOS、Windows 等の環境でクロスプラットフォームビルドと型検査を完了できることを保証する。
