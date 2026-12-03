# hio_epoll

hio ランタイムの Linux 向けのレディ駆動型バックエンド。単一の `epoll` ファイルディスクリプタでシングルコアのイベントループを実行し、スレッド間ウェイクアップ、トポロジーとクロック、ソケットのレディ管理、TCP、UDP、Unix ドメインソケット、ファイル操作、シグナル監視、および `sendfile` 送信をサポートする。

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) は本 crate を直接利用でき、また自動モードにおいてカーネルが `io_uring` をサポートしない場合（例：5.1 未満）やコンテナの権限が制限されている場合に本 crate へフォールバックする。両者は同一の公開タイプと [hio_trait](https://docs.rs/hio_trait) によるドライバー契約を共有しており、上位プロトコルは実際のバックエンドを認識する必要がない。

`epoll` は通常のファイルを駆動できないため、ディスク関連の呼び出しは必要に応じて起動される共有ディスクプールのスレッドに委譲し、完了イベントはウェイクアップに伴いイベントループに戻る。

## コア機能

- 単一ディスクリプタのイベントループ：`epoll_create1` でループを作成し、`epoll_pwait2` でナノ秒タイムアウトによりレディを収穫（旧カーネルではミリ秒に切り上げた `epoll_wait` にフォールバック）、1 ラウンド最大 128 イベント、アイドル回収後に 32 スロットを保持。
- 端縁トリガー：ソケットのアドプテーション時に `EPOLLIN | EPOLLET | EPOLLRDHUP` の読み取り興味を一度だけ登録し、読み取り側の端縁は実際の状態遷移のみを報告する。`HIO_EPOLL_ET=0` でループ構築時にレベルトリガーへフォールバック可能。`EPOLLOUT` は常にレベルトリガーであり、書き込み側が滞留している場合のみ装備し、ほぼ常に真になる書き込み可能状態によりループがスリープできないことを防ぐ。各ソケットについてカーネルに登録された興味パターンを記録し、パターンが変更された場合のみ `EPOLL_CTL_MOD` を発行する。変更が失敗した場合はキャッシュされたレディビットをクリアし、エラーを次のウェイトに委譲し、決してレディとして扱わない。
- 読み取り側のレディキャッシュによるゲート制御：1 回の読み取りがバッファ容量より短かった場合、ソケットが排空済みであることを示すため、直ちに `RD_READY` / `RD_ASSUMED` をクリアし、次の受信は `epoll_pwait2` で停止する。ウィンドウ全体を読み取り尽くした場合はキャッシュビットを保持し、端縁トリガーのカーネルは同一の読み取り可能状態について再報告しないため、キャッシュビットにより次の受信がカーネルに直接進み、永続的に滞留しない。ゼロバイトの結果（対側の半閉止）でもキャッシュビットを保持し、後続の読み取りは引き続き 0 を直接返す。モジュールのドキュメントにはこの「`EAGAIN` まで排空するか、フルウィンドウを保持する」という不変条件が明記されている。
- レディキャッシュと世代検証：ハンドルラッパーは共有エンジンの [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` をラップし、直接 `Rc<SockReady>` を保持する。ホットパスではキャッシュビットを読み取り、ドライバーを借用せずテーブルも参照しない。`SockReadyTable` は各スロットで `ReadyKey` の世代を検証し、遅延したカーネルイベントは解放済みまたは再利用されたスロットにヒットしない。
- 半閉止と期限切れエラーの隔離：`EPOLLRDHUP` は `RD_EOF` として記録され、対側が書き込み側を閉じたことを示すのみで、書き込みウェイトをウェイクアップしない。`WouldBlock` に遭遇した場合はキャッシュビットと期限切れの `RD_ERR` をクリアし、依然として存在するエラーは次の `EPOLLERR` で報告される。
- シグナル非発生：`send` パスは一貫して `MSG_NOSIGNAL` を付帯し、対側のリセットはエラーとして返され、`SIGPIPE` は発生しない。
- ソケットのバジープール：`DriverCfg.net_busy_poll_us` がゼロでない場合、アドプテーションされたソケット（`sock_from_std_tcp` / `sock_from_std_udp` を含む）に `SO_BUSY_POLL` を一度に設定し、呼び出しスレッドが現在所在するコアに対して `SO_INCOMING_CPU` を設定し、ネットワークスタックが当該ソケットの受信ソフト割り込みを同一コアに保持させる。カーネルがサポートしないかいずれかのオプションが拒否された場合は既定の割り込みパスを維持し、アドプテーションは依然として成功する。
- スレッド間ウェイクアップ：`EpollWake` は `eventfd` と共有 `AwakeFlag` で構成される。目標ループが実行中の場合はフラグを立てるのみで、目標がスリープ直前にのみカウンタに書き込む。ループ閉止後のウェイクアップは空操作となる。
- クリーンラウンドのゼロ借用：シグナルのアーム状態は `EpollDriver` にキャッシュされ、監視がない場合、ラウンド全体でシグナル状態の借用をスキップする。4 つのスレッドローカル遅延解放キューは先に空判定を行い、空ラウンドでは弱参照のダウングレードもキューの借用もしない。
- 世代スロットテーブルの再利用：ディレクトリ / プロセス / 生ディスクリプタの監視とマウント監視のスロットは [hio_slab](https://docs.rs/hio_slab) の `GenSlab` が管理し、インデックスと世代で O(1) で特定する。遅延したカーネルイベントは解放済みまたは再利用されたスロットにヒットしない。
- 共有基盤の再利用：[hio_posix](https://docs.rs/hio_posix) がファイルスレッドプールとソケットヘルパーを提供し、[hio_linux_sys](https://docs.rs/hio_linux_sys) がトポロジー、クロック、シグナルエンジン、一括ディレクトリスキャン、プロセス派生、共有メモリ、ファイル監視、生ディスクリプタポーリングを提供する。両 Linux バックエンドは同一の実装を共有する。
- カーネル内ゼロコピー：`fs` と `tcp` を同時に有効にすると `SendFileDriver` を実装し、`libc::sendfile` 経由でファイル領域をストリーミングソケットに転送する。1 回最大 1 MiB、送信バッファが満杯になった場合は書き込み可能レディで停止して再開する。
- 同期デストラクタ：`EpollSock` の `Drop` は呼び出しスレッドで安全に興味の登録を解除し、スロットを返還し、ディスクリプタを閉じ、滞留タスクをウェイクアップする。`EpollFile` は `Rc<OwnedFd>` でディスクリプタを共有し、インフライト操作中はそれぞれクローンを持ち、最後の保有者が閉じる。上位は既定の `sock_drop` / `file_drop` でハンドルを直接破棄し、解放はタスクをディスパッチしない。
- 直交特性スライス：`net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` はそれぞれゲート制御されており、必要に応じて対応するプリミティブを引入する；非 Linux ターゲットでもコンパイル可能。

## 特性ゲート

| 特性名     | 連動有効化 | 追加機能                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| 既定の空特性 | なし       | `EpollPlatform`、`EpollDriver`、`EpollWake`                                                   |
| `net`      | `hio_posix/net`、`hio_reactor/net`、`hio_buf` | `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、ソケットのレディ状態と `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`、`hio_posix/tcp`、`hio_reactor/tcp` | `TcpDriver` 実装、ベクトル送受信、適応サイズクラスに基づくブロックレンタルの管理受信バッファ                                  |
| `udp`      | `net`、`hio_posix/udp`、`hio_reactor/udp` | `UdpDriver` 実装、64 パケット一括送受信、ECN 送受信およびセグメント化送信                                          |
| `uds`      | `net`、`hio_posix/uds`、`hio_reactor/uds` | `UdsDriver` 実装、パスおよび抽象名前空間ソケット                                                 |
| `fs`       | `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` | `EpollFile`、`FsDriver`、`FsExtDriver`、共有 [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) エンジン                              |
| `ktls`     | `hio_linux_sys/ktls` | `tcp` と同時に有効化すると `EpollSock` が `AsKtlsFd` を実装：`ktls_supported` がプロブ結果を報告、`install_ktls` が `install_ktls_stream` 経由で送受信鍵をインストール |
| `signal`   | `hio_posix/signal`、`hio_linux_sys/signal` | `SignalDriver`、シグナルハンドルは hio_linux_sys の `LinuxSignal`                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` と `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`、`proc_spawn` と `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` と `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`、ディレクトリ監視、プロセス終了待機、生ディスクリプタ待機、マウントテーブル監視 `EpollMountWatch`            |

`fs` と `tcp` を同時に有効にすると、`EpollDriver` は `SendFileDriver` も追加で実装する。

## ファイル構成

- `src/lib.rs`：モジュール組織、特性ゲートと crate ルートの公開エクスポート。
- `src/epoll/`：`EpollPlatform`、`EpollDriver`、`epoll` イベントループ、共有レディ状態 `ReactorInner`、補助ドレインと `hio_slab::DeferQueue` 遅延キュー（書き込み関心の変更、ソケット/リスナー解放）。
- `src/wake.rs`：`eventfd` と `AwakeFlag` から成る `EpollWake`。
- `src/net.rs`：`UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、`ReactorHost` 実装、`NetDriver` / `NetStdDriver` による共有エンジンへのフォワード、および読み取り側レディキャッシュゲート制御（`note_stream_read`）。
- `src/tcp.rs`：`TcpDriver` フォワードと `StreamVecHost` の `MSG_NOSIGNAL` 付きスキャター送信。
- `src/udp.rs`：`UdpDriver` フォワードと `UdpBatchHost` のパケットごとのフォールバック。
- `src/uds.rs`：`UdsDriver` フォワード；パスと抽象名前空間は共有エンジンがエンコード。
- `src/fs.rs`：不透明 `EpollFile` ハンドル、`FsBlockHost` バインドと `FsDriver` フォワード；汎用操作は `hio_fsblock::op` が提供する。
- `src/fs_ext.rs`：`FsExtDriver`、分散集約読み書き、範囲ロック、シンボリックリンクとタイムスタンプ。
- `src/fs_bulk.rs`：hio_linux_sys の一括ディレクトリスキャンとボリューム情報照会をディスクプールで実行する。
- `src/signal.rs`：`SignalDriver`、hio_linux_sys のプロセスレベルシグナルレジストリを接続。
- `src/watch.rs`：`WatchDriver` と `GenSlab` ベースのトークンスロットテーブル；ディレクトリ、プロセス終了と生ディスクリプタの待機。
- `src/mount.rs`：マウントテーブル監視 `EpollMountWatch` と `GenSlab` ベースの待機スロットテーブル。
- `src/proc.rs`：`ProcSpawnDriver`、hio_linux_sys のプロセス派生実装をバインド。
- `src/shm.rs`：`ShmDriver` と `EpollShm`。
- `src/splice.rs`：`SendFileDriver`、`libc::sendfile` によるファイル領域の転送。
- `src/net_ext.rs`：`NetExtDriver` のソケットチューニングとネイティブハンドルエクスポート。
- `src/uds_pass.rs`：複数ディスクリプタのパススルー、`MAX_PASS_FD` と送受信ヘルパーは共有エンジンから。
- `src/tty.rs`：ターミナルの生モードとサイズ読み書き。
- `tests/unit/`：`net.rs`、`mount.rs`、`watch.rs` と `epoll.rs` がレディゲート制御、スロットテーブル、遅延キューをカバー；統合テストは `tests/` ルートディレクトリに配置。
- トポロジーとクロックは hio_linux_sys が提供し、本 crate は再エクスポートしない。

## 使用とインターフェース

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // 他のスレッドでは EpollWake をクローンして wake を呼び出せる。
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### 基本ドライバーとスレッド間ウェイクアップ

- `EpollPlatform` は `Platform` を実装：`probe_topo` は hio_linux_sys の `LinuxTopo` を返し、`new_driver` は現在のスレッドにバインドされた `Rc<EpollDriver>` とスレッド間でクローン可能な `EpollWake` を作成する。`EpollDriver::new` はプライベートであり、構築は常にこの入口経由。
- `EpollDriver` は `IoDriver` を実装：`flush_submit`（レディモデルには送信キューがないため、本ラウンドでロックされたシグナル送信数を返す）、`submit_wait`、`reclaim_idle`、`has_dirty_reclaim`、`raw_poll_handle`（`epoll` ディスクリプタを返す）、`local_wake`。
- `EpollDriver::cfg()` は構築時の `DriverCfg` を返す。`register_aux_drain` は弱参照の補助排空フックを登録する。`fs` を有効にすると、`fs_pool_started` と `fs_pool` がそれぞれ本ループのディスクプールの報告と起動を行う。
- `EpollWake` は `RemoteWake` を実装し、`wake` は任意のスレッドから呼び出せる。ハンドルは `new_driver` が生成し、クローンは同一の `eventfd` を共有する。ループ閉止後の呼び出しは空操作となる。
- `hio_posix::aux::AuxDrain::drain` は本ラウンドで処理したエントリ数を返す。`submit_wait` はスリープ前に 1 回、返却後に 1 回、登録済みソースを排空し、コアスレッドがプッシュしたエントリはタイマーを待たない。

### トポロジーとクロック

- hio_linux_sys の `LinuxTopo` は `Topology` を実装し、使用可能な論理 CPU を読み取り、`pin_current`、`pin_verify` によるコアピンニングを提供する。
- hio_linux_sys の `LinuxClock` は `Clock` を実装し、`now_ns` はモノトニッククロックを読み取り、`mono_now_ns` は同一クロックのナノ秒タイムスタンプを返す。
- `platform::IS_NATIVE` は現在のビルドが Linux プラットフォーム向けかどうかを示す。

### ソケットとバッファ

`net` 特性の有効化が必要。

- `UnboundSock` は特定のループに属さないディスクリプタをラップし、`AsRawFd` と `AsFd` を実装する。`domain`、`sock_type` でプロトコルファミリーとタイプを照査でき、値として目標コアへ移行可能。
- `EpollSock` はループにアドプテーションされたソケットであり、`raw_fd`、`domain`、`sock_type` と `AsRawFd` を提供する。この型はスレッド間移動不可。閉止後 `raw_fd` は `-1` を返す。
- `EpollBufPool` と `EpollManagedBuf` は [hio_buf](https://docs.rs/hio_buf) における `ManagedBufPool` と `ManagedBuf` の型別名であり、他のバックエンドと同一実装を共有する。
- `EpollDriver` は `NetDriver` を実装：`sock_open`、`sock_adopt`、`buf_pool_new`、`sock_close` と既定の `sock_drop`。加えて `NetStdDriver` を実装し、`sock_from_std_tcp` と `sock_from_std_udp` を提供する。
- 新規ディスクリプタは全て非ブロッキングと `FD_CLOEXEC` に設定し、`SockCfg` に基づきアドレス再利用、送受信バッファ、`IPV6_V6ONLY` などのオプションを適用する。

### TCP とファイル送信

`tcp` 特性の有効化が必要。

- `EpollDriver` は `TcpDriver` を実装：`tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec`、`tcp_shutdown`。
- `tcp_connect_with` は通常の接続確立後に最初のパケットを送信する。非同期接続は書き込み可能レディをシグナルとし、`SO_ERROR` で成功と拒否を区別する。
- `tcp_recv_managed` はカーネルが投入した読み取りレディのみを受け入れ、ソケットごとに 3 ビットの適応サイズクラス（K1/K2/K4/K16/K64、初期 K4）でプールブロックを租用する：ブロック容量を読み取り尽くすと 1 段階上げ、連続した短い読み取り後は 1 段階下げ、`EAGAIN` では段階を保持する。ホットパスでは `FIONREAD` を呼び出さず、`MSG_PEEK` による陳腐端縁の再確認も不要。`FIONREAD` は `NetExtDriver::sock_fionread` の公開能力照会インターフェースのみとして残す。
- ベクター受信は `readv`、ベクター送信は `MSG_NOSIGNAL` 付き `sendmsg` を使用し、16 個以下の `iovec` はスタックに配置、超過時はヒープへ移動し `UIO_MAXIOV` に制限される。`tcp_send_zc` は `epoll` 上にはゼロコピーパスがなく、`tcp_send` と同一である。
- `fs` と `tcp` を同時に有効にすると、`SendFileDriver::send_file_raw` は `sendfile` でファイル領域を転送する。オフセットが `i64` の表現範囲を超えた場合はエラーを返し、長さは残りの表現可能区間で切り捨てられる。ゼロ長の要求は即座に返す。
- `ktls` を有効化後、`EpollSock` の `AsKtlsFd` 実装は `ktls_supported` によって `probe_kernel_tls` のキャッシュ結果を報告し、`install_ktls` は `install_ktls_stream` 経由で非ストリーミングハンドルを拒否した上で送受信鍵をインストールする；当該機能を無効の場合、`AsKtlsFd` は空実装となり、能力ビットは偽。

### UDP 転送

`udp` 特性の有効化が必要。

- `EpollDriver` は `UdpDriver` を実装：同期設定 `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`；非同期送受信 `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`；非ブロッキング高速パス `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`。
- 1 バッチの上限は 64 データグラム。バッチ送受信は `recvmmsg`、`sendmmsg` で 1 回にバッチ全体を完了させることを優先し、カーネルが未実装の場合はパケットごとの `recvmsg`、`sendmsg` にフォールバックする。
- `set_gro` は `UDP_GRO` を設定する。`gso_max_seg` は一度の試行設定で `UDP_SEGMENT` のサポートを探査し、アドレスファミリーごとにペイロード上限を返す（IPv4 65507、IPv6 65487）。探査失敗またはリセット失敗時は 1 を返す。`udp_send_gso` は最大 64 セグメントを `UDP_SEGMENT` 付き `sendmsg` に統合する。
- 接続済みソケットの宛先アドレスはアドプテーションと `udp_connect` がキャッシュした対側で検証し、バッチ送信ではバッチごとに `getpeername` を呼び出さない。宛先アドレスが一致しない場合は `EISCONN` で拒否する。

### Unix ドメインソケット

`uds` 特性の有効化が必要。

- `EpollDriver` は `UdsDriver` を実装：`uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send`、`uds_shutdown`。ファイルシステムパスと先頭バイトが NUL の抽象名をサポートする。
- `uds_bind` が `EADDRINUSE` に遭遇した場合はまずパスを探査する。依然としてソケットファイルであり、接続拒否された陈旧エントリのみを削除して再試行し、活動中のリスナーと通常ファイルはそのまま維持する。

### ファイル操作

`fs` 特性の有効化が必要。

- `EpollFile` は `raw_fd`、`AsRawFd` と `Debug` を提供する。閉止後 `raw_fd` は `-1` を返す。
- `EpollDriver` は `FsDriver` を実装：`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、既定の `file_drop`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。
- `file_open` は `O_DIRECT` とキャッシュ無効のヒントをサポートする。位置付き読み書きは `pread` と `pwrite` を使用し、共有ファイルカーソルを移動しない。`file_sync` の `SyncMode::Data` と `Barrier` は `fdatasync`、`Full` は `fsync` を経る。
- `EpollDriver` は `FsExtDriver` を実装：`file_from_raw`、`file_readv_at`、`file_writev_at`、`file_try_lock_range`、`file_unlock_range`、`fs_read_link`、`fs_symlink`、`fs_hard_link`、`fs_set_time`。

### シグナル

`signal` 特性の有効化が必要。

- `EpollDriver` は `SignalDriver` を実装。`Cap::signal` は `POSIX_SUPPORTED`。`signal_open`、`signal_next`、`signal_close` を提供する。シグナルハンドルは `hio_linux_sys::signal::LinuxSignal` であり、`io_uring` バックエンドと同一のプロセスレベルシグナルレジストリとハンドラーを共有する。
- アーム状態はドライバーにキャッシュされ、`signal_open` で真に設定し、`signal_close` とループ閉止時に実際の状態で更新する。監視のないラウンドではシグナル状態を借用しない。

### クロスプラットフォームビルド

非 Linux ターゲットでは crate 本体が空であり、ドライバー、ネットワーク、ファイル、シグナルのいずれの型も存在しない。上位ワークスペースは macOS、Windows などの環境でクロスプラットフォームコンパイルとチェックを完了できる。
