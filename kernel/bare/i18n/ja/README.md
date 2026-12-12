# hio_bare

hio の bare metal および unikernel バックエンド。ボードレベルコードが提供する `BarePlatHook` を用いて OS コールを置き換える：モノトニッククロック、`sevl`/`wfe` による短待機、`wfi` による長時間スリープ、コア間割り込み、およびブロックデバイスと NIC の完了リング 2 本。ボリューム列挙、マウント監視、共有メモリ、タスク分離、コンソール、シグナルといったドメイン能力は、プラグイン可能なドメインフックを介して接続され、すべてのデバイスを一つのインターフェースに押し込む必要はない。

ドライバは `core` と `alloc` のみ依存し、`target_os = "none"` で直接コンパイル可能。コミットは引き続きループスレッドが管理する：ランタイムがコミットキューからディスクリプタを取得してデバイスをプログラムし、デバイス完了後にフックの完了リングへ `BareDoneItem` を書き戻す。フックはアロケーションなし・非ブロッキングロックの割り込み側操作のみ行う。ドメインフックはオーナーコア上で同期的に実行され、板レベルロックの短期保持は可能だが、ブロッキングやスリープは禁止。

## 主な特徴

- 2 本のサブミットリングと 2 本の完了リング：ブロックデバイスとネットワークリクエストをそれぞれキューイングし、板レベルコードがキューからディスクリプタを取得、割り込み側がスロットキーで完了を書き戻す。
- 必要に応じたスロットテーブル拡張：ドライバ起動時にスロットを予留せず、容量は最初の書き込みでページ単位成長し `sq_cap` 上限まで拡大、スロットアドレスはディスクリプタのライフタイム全体で安定を保つ。
- 世代番号による再利用防止：スロット解放時に世代番号をインクリメントし、タスクキャンセル後の遅延完了は世代番号不一致により旧完了として計上され、再利用スロットにヒットしない。
- ゼロロスウェイクアップ：ウェイク世代番号と完了カウントを1つの `AtomicU64` に詰め込み、単一の CAS で通知をクレームして世代を進める；スリープ前に同一クリティカルセクションで検証し、短い待機には `sevl`/`wfe`、長い待機には `wfi` とコア間割り込みを使う。
- 直交的特性：`fs`、`net`、`watch`、`shm`、`proc`、`tty`、`signal` はそれぞれ独立；デフォルトで全オフ、`aarch64-unknown-none` と `x86_64-unknown-none` で任意に組み合わせてコンパイル可能。
- プラガブルなドメインフック：`BareBlkVolumeHook`、`BareShmHook`、`BareProcHook`、`BareConsoleHook`、`BareSignalHook` は `BareDriver::set_*_hook` を介してマウントされる；フックがない場合、対応する機能は `Unsupported` を返し、`cap()` もそれに伴って該当機能を無効化する。
- ハンドルの所有権検証：マウント監視とシグナル監視のハンドルはオーナー識別子を持ち、別ドライバに渡すと `InvalidInput` を返し、関係ないスロットを誤操作しない。
- 標準ライブラリ非依存：ドライバ内部のエラーは手書きの `Display` 実装を持ち `hio_trait::IoError` に変換し、デバイスの元のステータスコードを保持；ドメインフックは `IoResult` を直接返し、公開インターフェースは内部エラー列挙型を露出しない。

## フィーチャーゲート

| フィーチャー名 | 連動有効化 | 追加される機能 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| デフォルト空 | なし | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`、`BareFile`、`FsBulkDirDriver` と `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm` | なし | `ShmDriver`、`BareShmRegion`、`BareShmHook` とアラインメント定数 |
| `proc` | なし | `ProcSpawnDriver`、`BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`、`BareRawGuard`、`BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`、`BareSignal`、`BareSignalHook` |

`hio_slab` は回収可能なスロットテーブルを必要とするスライスでのみ導入される；`shm` と `proc` は完全にドメインフックが担い、この依存関係を引き込まない。

## ファイル構成

| ファイル                     | 内容                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | モジュールエクスポートと公開インターフェース。                                                 |
| `src/hook.rs`            | `BarePlatHook`、`BareDoneItem` と移植可能な `BareNullHook`。           |
| `src/driver/` | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、記述子キューとオンデマンドで成長するスロットテーブル。 |
| `src/future.rs`          | 完了を待つ操作タスク：状態、固定長結果、読み込みバッファと書き込みバッファ。                 |
| `src/error.rs`           | 内部エラー分類と完了状態のデコード。                                         |
| `src/event_queue.rs`     | マウント、ディレクトリ、コンソールで共用するイベントキュー。                                   |
| `src/op.rs`              | ディスクリプタ操作コード、オプションビットと完了フラグビット。                                   |
| `src/fs.rs`              | `FsDriver` 実装と `BareFile`。                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` 実装：バディレクトリとボリューム情報。                           |
| `src/net.rs`             | `NetDriver` 実装、`BareSock`、`BareUnboundSock` と `BareBufPool`。    |
| `src/watch.rs`           | `WatchDriver` 実装、`BareDirWatch` とディレクトリイベントキュー。                  |
| `src/mount.rs`           | `MountWatchDriver` 実装、`BareMountWatch` とホットスワップイベントキュー。         |
| `src/shm.rs`             | `ShmDriver` 実装と `BareShmRegion`。                                 |
| `src/proc.rs`            | `ProcSpawnDriver` 実装と終了状態照会。                               |
| `src/tty.rs`             | `TtyDriver` 実装、`BareRawGuard` とコンソールイベントキュー。                  |
| `src/signal.rs`          | `SignalDriver` 実装、`BareSignal` と割り込みビットマップ配信。                   |
| `tests/bare_sim.rs`      | 決定論的シミュレーション：完了注入、コア間割り込み、タイムアウトとキャンセル。                         |
| `tests/bare_ext_sim.rs`  | ドメインフックシミュレーション：ボリューム列挙、マウント、共有ページ、タスク、コンソールとシグナル。             |

## 使用方法とインターフェース

板レベルコードが先にフックを実装し、ドライバをループスレッドに渡す：

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// 板レベルフックの骨格：各メソッドが対応するハードウェアを読み取ったり操作したりする。
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // 板レベルタイマーを読み取る
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // sev をトリガ
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ウェイクアップ世代番号を再検証してから wfi または hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // コア間割り込みをトリガ
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 処理待ちのブロック完了を out_li へ移動
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // 処理待ちのネットワーク完了を out_li へ移動
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // ループスレッドはまず一時ディスクリプタをフラッシュし、それらでデバイスをプログラムしてから完了またはコア間ウェイクアップを待つ。
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] でブロックデバイスをプログラム。
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` は `Arc<dyn BarePlatHook>` を受け取り、板レベルコードは同一フックのハンドルを割り込み注入用に保持でき、ループスレッドは `Rc<BareDriver>` を引き続き保持する。

### ドライバ

- `new` / `new_on`：`DriverCfg` に従ってドライバとウェイクアップハンドルを作成、論理プロセッサはデフォルトでゼロ。
- `with_shared_hook`：共有フックでドライバを作成、板レベル側が割り込み入口を保持しやすくする。
- `now_ns`：板レベルモノトニッククロックを読み取り、同時に `Clock` を満たす。
- `flush_submit`：一時ディスクリプタを取得可能なコミットキューへ移動；`submit_all` が false の場合 1 回最大 32 件まで。
- `drain_blk_submit_li` / `drain_net_submit_li`：デバイスカテゴリ別にディスクリプタを取得、書き込み件数を返す。
- `submit_wait`：先にコミットし、次に 2 本の完了リングをドレイン；完了なしでタイムアウト時は短待機または `wfi` に入り、コア間割り込みでウェイクアップされるとゼロを返す。
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`：処理中スロット、陳腐化した完了、キャンセル後に完了によって解放される孤児、ステージングされた記述子、取得待ち記述子のカウント。
- `local_wake`：このループを指す `BareWake` を返す。
- `BareQueue` はブロックデバイスとネットワークのサブミッションキューを区別する；`slot_leak_cnt` はドライバ破棄時にまだ返却されていないスロットを報告し、ボードレベルテストがリークを検査できるようにする。

### プラットフォームとトポロジー

- `BarePlatform<H>` は `Platform` を実装：`probe_topo` がシングルコア `BareTopo` を返し、`new_driver` が `H::default()` でフックを構築；ランタイム引数が必要な板は直接 `BareDriver::new_on` を使用。
- `BareTopo::new`（および `Default`）は単一コア同種性能トポロジを構築し、`with_cpu_li` はボード固有のプロセッサテーブルを受け付ける；`pin_current` は現在のコアを記録し、`pin_verify` は記録を照合する。
- `BareWake` は `RemoteWake` を実装：`wake` がウェイクアップ世代番号をインクリメントしてコア間割り込みをトリガ、`wake_from_core` がソースコアがオーナーコアの場合 `sev` に切替。

### ファイルシステム

`fs` を有効化すると `FsDriver` を実装、ハンドル型は `BareFile`、`Cap::direct_io` が true。

- 開く、読み込み、書き込み、同期、長さ調整、事前割り当て、アクセスヒントとクローズはすべてブロックコミットキューを経由し、バッファとパスは完了までタスクが保持。
- `file_stat` と `fs_stat` はデバイスが書き戻す `FileStat` をスロット結果バッファからコピー；結果バッファは固定 128 バイト。
- `fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename` と `fs_sync_dir` は状態のみ書き戻す。
- `fs_read_dir` は `Unsupported` を返す：ディレクトリエントリは可変長ファイル名を持ち、固定長ディスクリプタ ABI では表現不能、板が独自のレコード形式を必要とする。

### ネットワーク

`net` を有効化すると `NetDriver` を実装。

- `sock_open` がソケット番号を割り当ててネットワークコミットキューに制御ディスクリプタを投递、オプションビットは `op` モジュール参照；`sock_adopt` が未バインドハンドルをループ所有の `BareSock` に変換。
- `buf_pool_new` が `BareBufPool` を返し、チャンク数とチャンクサイズを記録；チャンク数またはチャンクサイズがゼロの場合は拒否。`ManagedBuf` は `Vec<u8>`。
- `sock_close` はネットワーク完了リングを経由し、完了後にハンドルを返却。

### 監視

`watch` を有効化すると `WatchDriver` を実装。

- `dir_watch_open` がパスとフィルタビットを保存、空フィルタを拒否；板がループスレッドでディレクトリ変更を取得後に `inject_dir_event` を呼び、ドライバがイベントをラッチして対応タスクをウェイクアップ。
- 監視ハンドルのデストラクタで自身のイベントと待機者をクリアし、明示的な `dir_watch_close` なしでも残留しない。
- `dir_watch_next` がその監視の全イベントを一括取得；タスクキャンセル時は待機者のみクリア、イベントは残留しない。
- `dir_watch_close` は幂等、クローズ後のイベントは破棄、以降の待機は `Closed` を返す。
- `proc_wait_exit` と `raw_fd_wait` はネットワーク完了リングを通り、それぞれ終了ステータスと準備完了フラグをデコードする；生の記述子監視ハンドルは `BareRawHandle` である。`proc` を同時に有効化しフックを設定している場合、`proc_wait_exit` はまず `BareProcHook::wait_exit` に問い合わせ、フックが `Unsupported` を返したときは完了リングにフォールバックする。

### ドメインフック

ドメインフックはすべて `&'static dyn` 形式でドライバ内に保存され、`set_*_hook` で設定される。未設定のフックは対応する呼び出しに `Unsupported` を返させ、`IoDriver::cap()` は対応するビットをクリアする；`CAP` 定数は依然としてコンパイル時フィーチャーを反映する。`BareNullHook` はプラットフォームフックのすべて空の実装であり、テストおよびまだハードウェアに接続していないボードレベルの起動に使用される。

- `BareBlkVolumeHook`（`fs`/`watch`）：`read_dir_bulk` と `volume_info` が `FsBulkDirDriver` を支え；`mount_list` がマウント監視の初期スナップショットを提供。ディレクトリエントリは板レベルリードオンリ・ボリューム層が直接生成し、ブロックディスクリプタを介さない。
- `MountWatchDriver`（`watch`）：`mount_watch_open` の初回オープンでフックからスナップショットをシード；板が `inject_mount_event` でホットスワップを上報し、ドライバがスナップショットを更新して待機タスクをウェイクアップ。単一監視のバックログが 8 件を超えると 1 件の `Overflow` に折り畳み、呼び出し側は `mount_list` を再読み取りすべき。ハンドルはオーナー識別子を持ち、別ドライバに渡すと `InvalidInput`。
- `BareShmHook`（`shm`）：`shm_alloc` は予約済み物理ページプールから直接マップのベースアドレスと物理ハンドルを返す；ドライバはアラインメントと長さを検証し、`BareShmRegion` の破棄時に `shm_free` を介してクォータを返却する。デフォルトのアラインメントは 4 KiB（`BARE_SHM_ALIGN`）、`shm_create_aligned` は 16 KiB（`BARE_SHM_ALIGN_MAX`）までサポートする；`shm_from_raw` は `shm_adopt` を介して移転済みの領域を引き継ぎ、デフォルトでは `Unsupported` を返す。
- `BareProcHook`（`proc`）：`spawn` が pid と標準ストリームパイプハンドルを返し、`signal` が `ProcSignal` を投递、`wait_exit` が `ProcExitStatus` を報告；`proc_wait_status` が終了状態照会を公開。
- `BareConsoleHook`（`tty`）：`info` は `TtyInfo` を返し、`set_raw` は切り替え前の生の状態を返す；`BareRawGuard` は破棄時にその状態を正確に復元し、安全にネストできる。ボードは `inject_tty_event` でキー押下、中断キー、またはウィンドウサイズ変更を通知し、`tty_next_event` は待機中のタスクを起床させる；1回のイベント上限は `BARE_TTY_EVENT_MAX`、イベント型は `BareTtyEvent` / `BareTtyEventKind` である。
- `BareSignalHook`（`signal`）：割り込みハンドラはアトミックビットマップのセットのみを行い、`take_pending` がループコア上でドレイン；ドライバが各シグナルをリクエストした監視にラッチしてタスクをウェイクアップし、重複シグナルは統合。`inject_signal`/`inject_signal_set` がループスレッドから直接投递可能。監視ハンドルも同様に所有権を検証し、外部ハンドルは `InvalidInput`。

## ディスクリプタ ABI

`BareSubmitItem` は `#[repr(C)]` の 12 フィールドディスクリプタ（`_pad` 明示パディングフィールド含む）、`slot_key` がゼロの場合は制御のみで完了回収しない。`op` モジュールが安定操作コードを提供：

- ファイル操作 1〜16、ネットワーク操作 32 と 33、監視操作 48 と 49。
- `flag` がオープンオプション、同期レベル、アクセスヒントまたはレディ方向を保持；`handle` がファイル、ソケット、監視またはプロセスハンドル；`off` と `arg0`、`arg1` がオフセットと追加スカラーを保持；`addr` と `len` が入力を記述、`out_addr` と `out_len` が固定長出力を記述。

`BareDoneItem` は `#[repr(C)]` の 16 バイトレコード：`slot_key` がスロットを参照、`res` がバイト数・ハンドル・負の状態、`flag` がレディまたは終了フラグ。負の状態は `IoError` にマップし、生コードを保持。

