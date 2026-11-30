[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

hio ランタイムの macOS バックエンド。`kqueue` の `kevent64` インターフェースを直接ベースに実装し、シングルコア実行ループへトポロジーと QoS 管理、スレッド間ウェイクアップ、ソケットレディキャッシュ、TCP、UDP、Unix ドメインソケット、およびオプション起動のファイルプールを提供する。

macOS には `eventfd` が存在せず、ソケットへの非同期サブミットもできない。`hio_mac` は `kqueue` デスクリプタ 1 つでループを保持し、サブミット・ハーベスト・ウェイクアップをすべて同一路経に収束させる。通常のファイルは `kqueue` で駆動できないため、オプション起動のファイルプールスレッドに委ねる。

## 核心的特徴

- 単一記述子イベントループ：サブミット・ハーベスト・ウェイクアップは `kqueue` を一つ共用する。変更は 128 件単位でバッチ送られ、`EV_ERROR` の受領を確認する。イベントバッチ上限も同様に 128。
- エッジトリガ方式のレディ通知：初回のアドプト時に `EVFILT_READ` と `EVFILT_WRITE`（`EV_CLEAR`）を一時保持し、次回の `submit_wait` で一括して登録をサブミットする。ステート定着後の収発では変更のサブミットは行わない。各ソケットは `Rc<SockReady>` シングルコアキャッシュに直接接続し、ホットパスはロックなし。
- スレッド間ウェイクアップ：`MacWake` は共有ウェイクフラグと登録済みの `EVFILT_USER` を保持する。対象ループが実行中の場合はフラグのみを変更し、対象がスリープ中またはスリープ直前の場合のみ `NOTE_TRIGGER` でカーネルに入る。
- QoS プレースメント：`MacTopo` は `hw.perflevel*` からパフォーマンスコアとエフィシェンシーコアを解析し、プレースメント時に `pthread` の QoS クラスを設定するとともに、Mach キャッシュアフィニティのヒントを付与する。
- オプションのディスクプール：`FsPool` は初回ファイル操作時に起動する。ワークスレッドは `QOS_CLASS_USER_INITIATED` で性能コアに駐留し、同期バーストによるクロスカセットウェイクアップ遅延を回避する。コアとワークスレッドは 128 バイトアライメントの SPSC リング 2 本で通信し、リングスロットは 1 キャッシュライン以内に制約する（`FsOp` ≤ 48 バイト、`SubJob` と `DoneJob` ≤ 64 バイト）。遊休の `OpenPath` と `IovSet` はプールのボックスに戻して再利用する。
- 同期デストラクション：`MacFile` と `MacSock` の `Drop` は、デフォルトの `file_drop` / `sock_drop` を経由して呼び出しスレッド上でディスクリプタとレディ登録を直接解放する。タスクの割り当てを行わず、ループの稼働にも依存しない。
- 直交特徴スライス：`net`、`tcp`、`udp`、`uds`、`fs` はそれぞれ独立にゲートコントロールされ、必要に応じて対応するプリミティブを導入する。

## 特徴ゲートコントロール

| 特性名     | 同時に有効化 | 追加される機能                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| デフォルト（空） | なし | `MacPlatform`、`MacDriver`、`MacWake`、`MacTopo`、`MacClock`、`mono_now_ns`、`AuxDrain`、`MacError`  |
| `net`      | なし     | `UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、ソケットレディテーブル                                |
| `tcp`      | `net`    | `TcpDriver` の実装、`connectx` による接続確立、ベクトル送受信、`kevent64_s::data` のヒントに基づくマネージド受信                    |
| `udp`      | `net`    | `UdpDriver` の実装、64パケットのバッチ送受信、ECN 送受信、接続ソケットの宛先検証                                        |
| `uds`      | `net`    | `UdsDriver`、`UdsHandlePassDriver`（`SCM_RIGHTS` による複数ファイル記述子の原子転送）                                    |
| `fs`       | なし     | `MacFile`、`FsOp`、`FsPool`、非同期ファイル機能一式、`FsExtDriver`、`FsBulkDirDriver`（`getattrlistbulk`）    |
| `watch`    | なし     | `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/パイプ）と `MountWatchDriver`（`EVFILT_FS` + `getfsstat`） |
| `shm`      | なし     | `ShmDriver` と `MacShm`（`shm_open` + `mmap`）                                                       |
| `proc`     | なし     | `ProcSpawnDriver`（`posix_spawnp` ホワイトリスト継承、`Suspend`/`Resume`/`Kill`）                            |
| `tty`      | なし     | `TtyDriver` と `MacRawGuard`                                                                         |
| `signal`   | なし     | `SignalDriver` と `MacSignal`（`EVFILT_SIGNAL`）                                                     |

`fs` と `tcp` を同時に有効にすると、`MacDriver` は `SendFileDriver` を追加実装し、Darwin の `sendfile` でファイル区間をソケットに転送する。

## ファイル構成

- `src/lib.rs`：モジュール構成、特徴ゲートコントロール、および crate ルートでの公開エクスポート。
- `src/error.rs`：`MacError` と `io::Error` への変換。
- `src/topo.rs`：`MacTopo` のトポロジー解析と QoS プレースメント、`MacClock`、`mono_now_ns`。
- `src/wake.rs`：共有ウェイクフラグと `EVFILT_USER` によるウェイクアップ実装 `MacWake`。
- `src/kqueue.rs`：`MacPlatform`、`MacDriver`、`AuxDrain` と `kevent64` イベントループ。
- `src/net.rs`：`UnboundSock`、`MacSock`、`MacBufPool`、`MacManagedBuf`、ソケットアドレスエンコードとレディウェイト。
- `src/tcp.rs`：`TcpDriver`、`connectx` による接続確立、ベクター送受信、マネージド受信、`sendfile`。
- `src/udp.rs`：`UdpDriver`、`MsghdrX`、`recvmsg_x`/`sendmsg_x` バッチ処理とパケット単位のフォールバック。
- `src/uds.rs`：`UdsDriver`、Unix ドメインアドレスエンコードと陳腐化パスの回収。
- `src/fs_pool.rs`：`FsPool`、単一プロデューサ・単一コンシューマリング、`FsOp`、`FsFuture`、`FsOutcome`。
- `src/fs.rs`：`MacFile`、`FsDriver` と `SendFileDriver`。
- `examples/wake_cancel.rs`：スレッド間ウェイクアップ、Aux ドレイン、一時保持サブミット、アイドルリクレームのデモ。

## 使用法とインターフェース

以下は `examples/wake_cancel.rs` に対応する完全実行可能な例：

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### ベースドライバーとスレッド間ウェイクアップ

- `MacPlatform` は `Platform` を実装し、`probe_topo` が `MacTopo` を返す。`new_driver` は現在のスレッドにバインドされた `Rc<MacDriver>` とスレッド間渡しが可能な `MacWake` を生成する。`MacDriver::new` も同等に使用できる。
- `MacDriver` は `IoDriver` を実装し、`flush_submit`、`submit_wait`、`reclaim_idle`、`local_wake` を提供する。`submit_wait(None)` は完了・ウェイクアップ・シグナルのいずれかを待機し、`Some(d)` は待機時間を제한する。`i32::MAX` 秒を超えるタイムアウトは切り詰められる。
- `MacDriver` には `cfg`、`kq_fd`、`wake_event_cnt`、`pending_change_cnt`、`register_aux_drain` もある。`net` を有効にすると `ready_live_cnt`、`ready_seg_cnt` が、`fs` を有効にすると `fs_pool_started` と `fs_pool` が利用可能になる。
- `AuxDrain::drain` は今ラウンドで処理したエントリ数を返す。`submit_wait` はスリープ前と復帰後のそれぞれで登録済みソースを一度ずつドレインするため、コアスレッドがプッシュしたエントリはタイマーを待つ必要がなく、他スレッドがプッシュしたエントリはウェイクアップとともに届く。
- `MacWake` は `RemoteWake` を実装し、`wake` は任意のスレッドから呼び出せる。ハンドルがクローズされた後の呼び出しは空操作になる。対象ループが実行中は共有フラグのみを設定し、対象がアイドル状態のときのみ `EVFILT_USER` をトリガーする。

### トポロジー検出とクロック

- `MacTopo` は `Topology` を実装し、`hw.nperflevels` および `hw.perflevel{level}.logicalcpu`、`hw.perflevel{level}.physicalcpu` を読み取る。レベル 0 をパフォーマンスコア、その他をエフィシェンシーコアとして分類する。該当ツリーが欠けると `hw.logicalcpu`、`hw.ncpu`、`hw.physicalcpu` にフォールバックする。
- `pin_current` はコア種別に応じて `QOS_CLASS_USER_INTERACTIVE` または `QOS_CLASS_UTILITY` を設定し、`thread_affinity_policy` でキャッシュアフィニティラベルを書き込む。`pin_verify` はアフィニティポリシーを読み戻し、カーネルがクエリ非サポートの場合はスレッドの QoS ヒントに切り替える。
- `MacClock` は `Clock` を実装し、`now_ns` と `mono_now_ns` はともに `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` を読み取る。このクロックは commpage によって提供され、サンプリングはシステムコールに入らず、プロセスライフタイムにわたり単調性を保つ。
- `platform` モジュールは macOS ビルドでのみ存在し、`IS_NATIVE` は常に真。

### 汎用ソケットとバッファ

`net` 特徴の有効化が必要。

- `UnboundSock` は特定のループに未割当ての記述子をラップし、`AsRawFd` と `AsFd` を実装する。`domain`、`sock_type` でプロトコルファミリーとタイプを確認でき、コア間で値渡しで移行できる。
- `MacSock` はループに引き取られたソケットで、`raw_fd`、`domain`、`sock_type`、`AsRawFd` を提供する。スレッド間渡し不可。デストラクタ実行時にレディスロットを返却する。
- `MacBufPool` は `buf_cap`、`buf_len`、`live_block_cnt`、`total_arena_cnt`、`mapped_byte_cnt` を提供する。`MacManagedBuf` は `len`、`cap`、`is_empty`、`class`、`as_slice` を提供し、`Deref<[u8]>`、`AsRef<[u8]>`、`IoBuf`、`IoBufMut`、`SetLen` を実装する。
- `MacDriver` は `NetDriver` を実装し、`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、およびデフォルトの `sock_drop` を提供する。新規ディスクリプタは統一的に非ブロッキング・`FD_CLOEXEC`・`SO_NOSIGPIPE` を設定し、`SockCfg` に従ってアドレス再利用・`TCP_NODELAY`・送受バッファ・`IPV6_V6ONLY` を適用する。
- アドレスエンコードでは `sin_len` または `sin6_len` に書き込む。デコード時はまずアドレスファミリーと対応バリアントを覆うのに十分な長さであることを検証し、その上でフィールドを読み取る。

### TCP 転送とファイル転送

- `tcp` 特徴を有効にすると、`MacDriver` は `TcpDriver` を実装する：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec`、`tcp_shutdown`。
- `tcp_connect_with` は `connectx` を優先呼び出し、最初のパケットを SYN に載せて送出する。カーネルが当該呼び出しを拒否した場合は通常の `connect` ＋送信にフォールバックする。非同期接続確立完了後、`SO_ERROR` で成功と拒否を区別する。
- ベクター送受信は `readv` と `writev` を使用する。`iovec` が 16 個以内はスタックに置き、超過分はヒープに移し `IOV_MAX` に制限される。`tcp_send_zc` は Darwin にゼロコピーパスがなく、`tcp_send` と同一である。
- `tcp_recv_managed` はレディイベントが付帯するバイト数ヒントを読み、必要に応じて `FIONREAD` と `MSG_PEEK` 一回で裏付け取り、そのヒントに基づき最小サイズのプールブロックを借用する。ヒントが的外れの場合はプールブロックを返却して再スリープする。
- `fs` と `tcp` を同時に有効にすると、`MacDriver::send_file_fd` と `SendFileDriver::send_file_raw` が `sendfile` でファイル区間を転送する。カーネルは `EAGAIN` やシグナル割り込み時も進んだバイト数を返すため、ループはそれに応じてオフセットを進める。ゼロ長リクエストは呼び出し前に直接リターンする。

### UDP バッチ処理と ECN

`udp` 特徴の有効化が必要。

- `MacDriver` は `UdpDriver` を実装し、同期設定（`udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`）、非同期パケット単位の送受信とバッチ送受信（`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`）、非ブロッキング_fastパス（`try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`）を含む。
- バッチ上限はデータグラム 64 個。`recvmsg_x` と `sendmsg_x` は `dlsym(RTLD_DEFAULT, ...)` で初回使用時に解決しプロセス内でキャッシュする。シンボル欠如または `ENOSYS`、`ENOTSUP`、`EOPNOTSUPP` が返された場合はパケット単位で `recvmsg`・`sendmsg` にフォールバックする。デバッグビルドで `HIO_MAC_UDP_NO_MSG_X` を設定するとフォールバックパスを強制できる。
- `MsghdrX` は XNU の `struct msghdr_x` に基づき宣言され、コンパイル期アサーションで公開 `msghdr` の各フィールドオフセットおよび全体のサイズ・アラインメントをその構造に固定する。
- 受信側は `IP_RECVTOS` または `IPV6_RECVTCLASS` でパケットごとのトラフィッククラスを読み、下位 2 ビットを ECN コードポイントとして取得する。`set_tos_ecn` はそれぞれ `IP_TOS` と `IPV6_TCLASS` に書き込む。
- コネクテッドソケットのバッチ送信では、まず `getpeername` で対側を読み出しパケットごとに照合する。一致しない場合は `EISCONN` を報告し、`sendmsg_x` がコネクテッド_fastパスで宛先アドレスを黙って無視するのを防ぐ。
- `set_gro` はリクエストを受け付けるが結合は実行せず、`gso_max_seg` は 1 を返す。`udp_send_gso` は各セグメントを独立したデータグラムとしてバッチ呼び出しに渡す。

### Unix ドメインソケット

`uds` 特徴の有効化が必要。

- `MacDriver` は `UdsDriver` を実装し、`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send`、`uds_shutdown` を提供する。
- パスは空でないファイルシステムパスでなければならない。先頭バイトが NUL の抽象名は拒否され、内部 NUL や末尾 NUL 込みで `sun_path` に収まらない長さもエラーとする。エンコード時に `sun_len` を書き込み、アドレスファミリー・パス・末尾 NUL を覆う長さとする。
- `uds_bind` が `EADDRINUSE` に遭遇した場合は、まずデータグラムのプローブで該パスに接続を試みる。ソケットファイルのまま `ECONNREFUSED` を返す陳腐化エントリのみ削除して再試行し、アクティブなリスナー・通常ファイル・ディレクトリ・シンボリックリンクはそのまま残す。

### ファイル操作とディスクプール

`fs` 特徴の有効化が必要。

- `MacFile` は `raw_fd`、`AsRawFd`、`Debug` を提供する。記述子は `Rc<OwnedFd>` で保持され、実行中操作は自身のクローンを持つ。future をキャンセルしハンドルを破棄した後でも、最後の保持者がクローズする。
- `FsPool` は `MacDriver::fs_pool` でオンデマンド起動する。`submit` は `FsFuture` を返し、`submit_batch` は入力順序の `Vec<FsFuture<R>>` を返す。出力はいずれも `(FsOutcome, R)` である。`live_slot_cnt`、`in_flight_cnt`、`skipped_cancel_cnt`、`worker_qos` は観測用。
- `FsOp` は `nop`、`callback`、および呼び出し側が記述子とバッファの生存を保証する非安全コンストラクタ `read_at`、`write_at` を提供する。future が早期に破棄された場合はリングスロットのキャンセルフラグでショートカットし、破棄されたペイロードはスロット脇に停車させ、コアスレッドが完了イベントをドレインする際に解放する。
- コアスレッドとワーカースレッド間は 256 スロットの単一プロデューサ・単一コンシューマリング 2 本で、2 つのインデックスはそれぞれ 128 バイトキャッシュライン 1 本を占有する。ワーカースレッドのスリープ前とコアスレッドのノックベル前は `SeqCst` バリアを実行し、ARM64 でストアとロードの並べ替えによりウェイクアップが失われるのを防ぐ。ワーカースレッドは操作の panic を捕捉してエラー完了を publish し、リングスロットの恒久的な喪失を防ぐ。
- `MacDriver` は `FsDriver` を実装する：`direct_supported`、`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、デフォルトの `file_drop`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- Darwin には `O_DIRECT` がなく、`direct_supported` は真を返す。オープン時に `F_NOCACHE` で記述子の Unified バッファキャッシュを無効にし、このヒントを拒否するとオープンが失敗する。`no_cache` はキャッシュ無効にベストエフォートで対応する。通常の読み書きは `pread`・`pwrite` でワーカースレッドに委ね、1 回あたりの長さは `i32::MAX` 以内。`O_APPEND` ハンドルは `write` に切替える。XNU が `pwrite` でアペンドセマンティクスを失うためである。
- `file_sync` の `SyncMode::Data` と `SyncMode::Barrier` は `F_BARRIERFSYNC`、`SyncMode::Full` は `F_FULLFSYNC` を通す。ボリュームが対応コマンド非サポートの場合は `fsync` にフォールバックする。`fs_sync_dir` は `O_DIRECTORY` でディレクトリを開いてから `F_FULLFSYNC` を実行する。
- `file_alloc` は `F_PREALLOCATE` と `F_PEOFPOSMODE` でターゲット末尾まで予約し、まず連続性を要求、失敗したら連続性を外して再試行する。`file_advise` は `F_RDAHEAD` でシーケンシャルプリフェッチを切替し、`Advise::DontNeed` は即リターンする。

### macOS 以外へのクロスビルド

macOS 以外のターゲットでは、ドライバー・ネットワーク・ファイルモジュールをコンパイルせず、`MacError` と `From<MacError> for io::Error` のみエクスポートし、`platform` モジュールも存在しない。上位ワークスペースはこれにより Linux・Windows 等でクロスプラットフォームのコンパイルとチェックを完結できる。
