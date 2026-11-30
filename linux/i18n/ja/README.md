# hio_linux

hio ランタイムの Linux バックエンドであり、`io_uring` の完成型イベントループと `epoll` のレディ型イベントループを同時に提供する。シングルコアの実行ループに対して、トポロジー検出、スレッド間ウェイクアップ、固定ファイルスロット、TCP、カーネル TLS、UDP バッチ処理とセグメント集約、Unix ドメインソケット、ファイル非同期原語を供給する。

1つのリリース物が実行環境に応じてバックエンドを自動選択する：新しいカーネルでは `io_uring` を使用し、古いカーネルや制約のあるコンテナでは `epoll` にフォールバックする。2つのループは同一のパブリック型を共有し、`LinuxDriver` および各ハンドルはコンパイル時バックエンドの列挙型であり、プロトコル層は実際の実装を意識する必要がない。

完成型カーネル要求は、戻値の前にバッファとディスクリプタ状態を保持し続け、通常のシステムスレッドはいずれのリングにも属さない。`hio_linux` はリングインスタンス、インフライトスロット、バッファプールを単一ワーカーコアに固定し、スレッド間で共有されるのはウェイクアップハンドル `LinuxWake` のみである。ウェイクアップは共有アトミック清醒フラグを優先し、同一プロセスのワーカーコアはメッセージリング経由で完了イベントを直接配信できる。

## 主な特徴

- デュアルバックエンドの自動適応：`LinuxBackend` は自動、`io_uring` 強制、`epoll` 強制の 3 種を区別する。自動モードでは、検出結論をプロセスレベルの三態キャッシュ（未知、利用可能、利用不可能）に保存する。未知の場合はまず `io_uring_disabled` を確認してから実際にリングを作成し、成功すれば利用可能、能力拒否であれば利用不可能と記録する。利用可能な場合は直接リングを作成し、実行時に無効化された場合は利用不可能に変更する。利用不可能な場合は直接 `epoll` にフォールバックする。一時的なリソース不足はフォールバックのみで、キャッシュは変更しない。
- 失敗時の即時フォールバック：`io_uring_setup` が `ENOSYS`、`EPERM`、`EACCES`、`EINVAL` を返した場合は永久的に利用不可能と記録し `epoll` に切り替える。`io_uring_disabled=2` のシステムでは検出しない。一時的な不足を除くその他のエラーはそのまま上位に伝播し、キャッシュしない。
- ハンドルのバックエンド間即时报错：`epoll` ループのソケットやファイルを `io_uring` ドライバーに渡すと `InvalidInput` を返し、そのループに属さないディスクリプタには触れない。
- ゼロラップカーネルインターフェース：SQE、CQE、共有リングヘッダはカーネル ABI に従いバイト単位でマッピングし、コンパイル期のサイズとオフセットのアサーションで検証する。サードパーティのラップライブラリを経由しない。
- 段階的機能ネゴシエーション：リング初期化時はカーネルバージョンのサポート度に応じて `EINVAL` フラグをフォールバックし、オペコード探索とリングディスクリプタ登録はいずれもベストエフォートで有効化し、未対応時は汎用パスにフォールバックする。
- ハイブリッド・クロスコアウェイクアップ：`LinuxWake` はアワイクフラグ、`eventfd`、ターゲットリングディスクリプタを保持する。ターゲットコアがスリープ中でなければシステムコールは発火せず、ワークコア間は `IORING_OP_MSG_RING` によるゼロハンドル投递を優先し、通常のスレッドは `eventfd` にフォールバックする。
- 非同期キャンセルとオーファン回収：`OpFuture` が in-flight 状態で破棄されると、バッファの所有権をスロットコンテキストに移譲し非同期キャンセルをキューイングする。カーネルの遅延返却後にバッファ、バッファリング借出ブロック、または新規受信ディスクリプタを解放する。
- 1回のサブミット待機：ウェイクアップポーリングとステージ済みのサブミットは同じ `submit_and_wait(1, ...)` でカーネルに渡され、待機ラウンドではサブミットのためにシステムコールを追加で1回実行する必要がありません。
- 一時バッファの再利用：短いパスでのオープンと小規模なスキャッター／ギャザーはドライバー内の `ScratchPool` を共有し、パスバッファと `iovec` テーブルを各ラウンドで再利用します。アイドル時には保持上限に応じて回収を抑制します。
- 1回のスロット検索：完了イベントでは、1回の `get_checked_mut` で世代の検証とスロットの取得を同時に行い、解放済みまたは古くなった完了はテーブルを再検索せずにそのまま破棄します。
- 同期破棄：`LinuxFile` と `LinuxSock` は単一スレッド用の `Rc<OwnedFd>` を共有し、実行中の各操作がそのクローンを保持します。`Drop` はデフォルトの `file_drop` / `sock_drop` を通じて呼び出しスレッド上でキャンセルセーフに解放し、タスクをキューに入れません。
- 条件付きアイドル回収：`has_dirty_reclaim` は、slab に回収可能なページが存在する場合、回収フックが登録されている場合、またはスクラッチバッファが保持上限を超えた場合にのみ真に設定されます。そのため、アイドルループは空転することなく無期限にブロックできます。
- 直交的特性スライス：`uring`、`poll` および `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` はそれぞれ独立したゲート付きコンパイルを行う。非 Linux ターゲットでは空ライブラリとしてコンパイルされ、上位ワークスペースでのクロスプラットフォームチェックの完了を確実に行わせる。
- ハードウェアと環境の検出：`tune` モジュールは `topology/core_type` と `cpu_capacity` を読み取って Perf/Eff コアを区別する（ファイルが欠落または値が未知の場合はすべて Perf とみなす）。このプロセスの cgroup v2 の `cpu.max`（または v1 の `cpu,cpuacct` マウント配下の `cpu.cfs_quota_us`）の祖先チェーンに沿って CPU クォータを判定し、ACPI プラットフォーム段階またはバッテリー状態からローパワーモードを判定する。`profile_env` は結果を `ProfileEnv` に組み立てる。`probe_eff_cpu_li` は同一検出内で能效コアリストを返し、`confine_eff_cpu` はブロッキングワーカーをその集合に制限し、`bind_local_numa` は許可された最初のコアの NUMA ノードに対して `MPOL_PREFERRED` を設定する。トポロジーを既に保持する呼び出し元は `bind_local_numa_node` を使ってノードを直接指定する。カーネルがサポートしていない、権限不足、ノード範囲外の場合は `false` を返して失敗しない。
- 共有 Linux 原語：トポロジー、時計、シグナルエンジン、バッチディレクトリ走査、プロセス派生、共有メモリ、ファイル監視、カーネル TLS は [hio_linux_sys](https://docs.rs/hio_linux_sys) で集中実装されており、本 crate は契約のバインディングと再エクスポートのみを行う。

## 機能ゲート

| 特性名 | 関連して有効化 | 追加能力 |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| 既定特性 | `uring`、`poll` | デュアルバックエンド選択可能 |
| `uring` | なし | `io_uring` 完成型ループ、生リングオペコード `op_code` |
| `poll` | `hio_epoll` | `epoll` レディ型ループ |
| `net` | なし | 両バックエンド共有の `UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf`；`io_uring` 固定ファイルスロットテーブル |
| `tcp` | `net` | `TcpDriver`；`io_uring` バッファリング経由の受信（`ENOBUFS` 再補填を含む）と `SEND_ZC`、`epoll` レディ駆動の送受信 |
| `ktls` | なし | `SOL_TLS` / `TCP_ULP` 鍵インストール；`tcp` と同時有効時に `LinuxSock` が `AsKtlsFd` を実装 |
| `udp` | `net` | `UdpDriver`、64 パケット一括送受信と非ブロッキングバースト高速パス；`io_uring` に GSO/GRO セグメント集約 |
| `uds` | `net` | `UdsDriver` 実装、`AF_UNIX` パスと抽象ソケットの非同期接続・送受信 |
| `fs` | なし | `LinuxFile`、`FsDriver` 固定位置読み書き、`O_DIRECT`、`fsync`/`fdatasync`、事前割り当てとディレクトリ管理 |
| `signal` | なし | `SignalDriver`、`LinuxSignal`；両バックエンド共有の `sigaction` ハンドラとウェイクアップディスクリプタスロット |
| `shm` | なし | `ShmDriver` と `LinuxShm` |
| `proc` | なし | `ProcSpawnDriver`、`proc_spawn` と `proc_kill` |
| `tty` | なし | `TtyDriver` と `LinuxRawGuard` |
| `watch` | なし | `WatchDriver`、ディレクトリ監視、プロセス終了待機と生ディスクリプタ待機 |

最低でも `uring` か `poll` のいずれかが必要であり、欠如すると Linux ターゲットのコンパイルが失敗する。`fs` と `tcp` を同時に有効にした場合、`LinuxDriver` は `SendFileDriver` を追加実装する：`io_uring` はパイププールの `splice` を使用し、`epoll` は `sendfile` を使用する。

## ファイル構成

本 crate はバックエンド選択とポータブルハンドル層のみを保持し、2つのイベントループの実装は各バックエンド crate にある。

- `src/lib.rs`：モジュール構成、機能ゲート、crate ルートの公開エクスポート。
- `src/tune.rs`：P/E コアタイプと能效コアリスト、cgroup CPU クォータ、ローパワー状態、NUMA ロカルバインディングの検出。
- `src/select/mod.rs`：`LinuxBackend` 選択、ワンショット検出、`LinuxDriver` / `LinuxWake` / `LinuxPlatform` および各ハンドル列挙型の契約フォワード。
- `src/select/net.rs`：両バックエンド共有の `UnboundSock`、`LinuxSock`、`LinuxBufPool`、`LinuxManagedBuf`、および `LinuxSock` の `AsKtlsFd` キーインストール。
- `src/select/tcp.rs`、`udp.rs`、`uds.rs`、`fs.rs`、`ext.rs`、`mount.rs`：各ドライバー契約を現在バックエンドに応じて `io_uring` または `epoll` にフォワードする。
- トポロジー、時計、シグナルエンジン、バッチディレクトリ走査、プロセス派生、共有メモリ、ファイル監視、カーネル TLS は hio_linux_sys で実装されており、crate ルートでは `LinuxTopo`、`LinuxClock`、`mono_now_ns`、`LinuxSignal`、`LinuxShm`、`LinuxDirWatch` および kTLS インターフェースの再エクスポートのみを行う。
- `io_uring` 完成型実装（カーネル ABI、リング、キャンセル、ウェイクアップ、ソケット、バッファリング、ファイル原語）は [hio_uring](https://docs.rs/hio_uring) にある。
- `epoll` レディ型実装は [hio_epoll](https://docs.rs/hio_epoll) にある。
- `examples/wake_cancel.rs`：スレッド間ウェイクアップ、非同期ヌル操作、タイムアウトバッファ返却のデモ。

## 使用法とインターフェース

以下は `examples/wake_cancel.rs` に対応する完全実行可能例：

```rust
//! 単一 Linux イベントループ上の混合ウェイクアップ、非同期 NOP、タイムアウトバッファ返却。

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

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// 実行デモ。
  pub fn run() -> io::Result<()> {
    // 生 NOP とタイムアウトスロットは完成型バックエンドにのみ存在する。
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // 通常のシステムスレッドはリングを保持しないため、イベントカウントの上昇のみ可能。
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // 非同期 NOP は同一ループ経由で完了する。
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // タイムアウトはバッファを保持し、期限切れ後にそのまま返却する。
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

### バックエンド選択

- `LinuxBackend::Auto` は既定で自動検出：環境変数 `HIO_LINUX_BACKEND` が最優先、次に `/proc/sys/kernel/io_uring_disabled` を読み取り、最後に 1 回の実際的な `io_uring_setup` で検証する。正常に作成されたリングはそのまま使用し、追加の検出リングは作成しない。
- `HIO_LINUX_BACKEND` は `auto`、`uring`、`io_uring`、`epoll`、`poll` を受理し、その他の値は `InvalidInput` を返す。
- `LinuxDriver::with_backend` でバックエンドを明示的に強制できる。コンパイルに含まれないバックエンドを要求した場合、`Unsupported` を返す。
- `LinuxDriver::backend` は実際に使用している `IoUring` または `Epoll` を返す。
- `LinuxPlatform::new_driver` は `LinuxDriver::new` と同等で、自動モードを使用する。

### 基礎ドライバーとクロスコアウェイクアップ

- `LinuxPlatform` は `Platform` を実装し、`new_driver` 経由で現在のスレッドにバインドした `Rc<LinuxDriver>` とスレッド間渡込可能な `LinuxWake` を生成する。
- `LinuxDriver` は `IoDriver`（`submit_wait`、`flush_submit`、`reclaim_idle`、`has_dirty_reclaim`、`local_wake`）を実装し、`nop`、`timeout_with_buf`、`submit_nop`、`submit_poll_in`、`take_slot_res` および状態観測メソッド（`setup_flag`、`feat_flag`、`supports_op`、`ring_registered`、`no_iowait`、`live_slot_cnt`、`live_page_cnt`、`msg_wake_cnt`、`event_wake_cnt`）を提供する。`epoll` バックエンドには生リングスロットがないため、これらの観測メソッドはゼロまたは `false` を返し、送信メソッドは `Unsupported` を返す。
- `LinuxWake` は `RemoteWake` を実装し、`wake` は通常のスレッド向け、`wake_from_core` は呼び出しスレッドがドライバーを保持し両端とも `io_uring` である場合にメッセージリング経由の直接配信を優先し、それ以外では `eventfd` にフォールバックする。
- `op_code` は内部プローブが使用する `io_uring` オペコード定数を公開する。

### トポロジー検出とクロック

- `LinuxTopo` は `Topology` を実装し、システム CPU、NUMA ノード、SMT グループ、cpuset/cgroup 制限を読み取り、コアアフィニティバインドを提供する。
- `LinuxClock` は `Clock` を実装し、`mono_now_ns` が単調ナノ秒タイムスタンプを返す。
- `platform::IS_NATIVE` は現在のビルドが Linux プラットフォーム向けかどうかを示す。

### 汎用ソケットと固定ファイルテーブル

`net` 機能を有効化する必要がある。

- `UnboundSock` は特定のイベントループに未バインドの基底ソケットディスクリプタをカプセル化する（`AsRawFd` と `AsFd` を実装、`domain` / `sock_type` でプロトコルファミリーとタイプを確認）、`sock_adopt` によってターゲットコアに移行可能。
- `LinuxSock` は `io_uring` または `epoll` のバリアントで構成され、`raw_fd`、`domain`、`sock_type`、`detach_fd` を提供する。`io_uring` バリアントには固定ファイルスロットインデックス `fixed_idx` が追加され、所有権の破棄時にスロットの注销とディスクリプタのクローズが自動的に行われる。
- `LinuxBufPool` と `LinuxManagedBuf` はページアレーナ管理の受信バッファを提供し、`buf_cap`、`buf_len`、`live_buf_cnt`、`live_arena_cnt`、`mapped_byte_cnt` を観測する。`io_uring` バリアントには `pbuf_active`、`enobuf_cnt`、直接 `alloc` が追加され、`epoll` バリアントはカーネルバイトヒント経由で必要時にリザーブする。
- `LinuxDriver` の両バックエンドとも `NetDriver`（`sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`、デフォルトの `sock_drop`）を実装する。固定ファイルテーブルの観測（`fixed_fd_cap`、`fixed_fd_live_cnt`、`fixed_fd_active`）は `epoll` ではゼロを返す。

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

- `fs` 特性を有効化すると `LinuxFile`（`raw_fd` と `AsRawFd`）がエクスポートされ、`LinuxDriver` は `FsDriver` を実装する。`Cap::direct_io` が真の場合、`file_open`、`file_read_at`、`file_write_at`、`file_sync`（`io_uring` では `SyncMode::Data` と `SyncMode::Barrier` が `IORING_FSYNC_DATASYNC` を通じ、`epoll` では対応して `fdatasync`、`SyncMode::Full` が `fsync` を通じる）、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、デフォルトの `file_drop`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir` が利用可能になる。
- `fs` と `tcp` を同時に有効にした場合、`LinuxDriver` は `SendFileDriver::send_file_raw` を実装する：`io_uring` はコア内ペアパイプをキャッシュし `splice` 経由でファイル区間をストリームソケットへ非同期転送、`epoll` は `sendfile(2)` で同様のゼロコピー送信を行う。
- `io_uring` は固定バッファをサポートする：`register_buf_li` は `IoSliceRaw` リストで `IORING_REGISTER_BUFFERS` を登録し、`file_read_fixed_at` と `file_write_fixed_at` はスロットインデックスで `READ_FIXED` / `WRITE_FIXED` を実行し、各転送時のページロック开销を省く。`unregister_buf_li` で注销し、ドライバーの破棄時はリングクローズ前に自動的に注销する。
- `register_buf_li` は `unsafe` メソッドである：登録期間中、バッファのアドレスと長さが有効でなければならない。解放または再割り当ては不可。`epoll` バックエンドには固定バッファテーブルがないため、登録は `Unsupported` を返し、注销は空操作である。

### 非 Linux クロスビルド

非 Linux ターゲットではドライバー、ネットワーク、ファイル型をエクスポートせず、crate 本体は空であり、上位ワークスペースが macOS、Windows などの環境でクロスプラットフォームコンパイルとチェックを完了できることを保証する。
