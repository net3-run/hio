[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mock

hio の決定論的カオスバックエンド。単一コアイベントループ向けに、再現可能なフォールトインジェクション、純メモリファイルシステムとネットワーク、手動進捗クロックを提供する。完成型操作の提交、完了、キャンセル、回収を同一のテストループに集約し、ゼロコピー、バッファ借用、ページ回収の各パスを実カーネルなしで反復検証できる。

## コア特徴

- 単一コアのフォールトインジェクション：全操作が同一スレッドのドライブ上でキューイングされ、シードに基づき乱序完了、短縮転送、管理バッファ枯渇、遅延完了を注入する。
- ページスロットテーブル：`PagedSlab` は 4KB ページに 64 個のインフライトスロットを保持する。全空ページは指数移動平均水位により、周期回収または手動回収時に解放される。回収により `gen_floor` が上昇し、遅れた完了は再利用スロットにヒットしない。
- 2 段階ゼロコピー：`tcp_send_zc` はまず `MORE` を伴う完了を受信し、バッファは依然としてカーネルが保持する。その後 `NOTIF` がタスクを起動し、同一チャンクを返却する。タスクが破棄された場合、`ManuallyDrop` トークンがスロット内に所有権を残し、通知到着時に解放する。
- 純メモリバックエンド：`MockFs` はディレクトリツリーとファイル内容を保持し、`MockNet` はバイトリングでストリームエンドポイントを接続する。データグラムはバッチ送受信、セグメントオフロード、明示的輻雑通知ビットをサポートする。
- メモリ状態シグナル注入：`SignalState` はスロット自由リストで `MockSignal` の監視を管理し、`inject_signal` と `inject_signal_err` はシグナルビットマップに従ってラッチして配信と障害を注入する。連続した `await` 間でもイベントを失わず、システムコールおよび原子命令は不要。
- 手動クロック：`MockClock` は OS の時刻を読み取らず、テストループがステップごとに進める。各ステップで固定 1ms 前進。
- シード再現可能：同一の `ChaosCfg` シードは同一のフォールトシーケンスを生成し、カウンターとスロットページ変化を逐次比較できる。

## ファイルレイアウト

| ファイル                 | 内容                                                                                         |
| ------------------------ | ----------------------------------------------------------------------------- |
| `src/lib.rs`             | モジュールエクスポート。パブリックインターフェースはすべてパッケージルートからインポート。   |
| `src/chaos.rs`           | `ChaosCfg`、`ChaosStat`、`MOCK_ENOBUFS_MSG`、`is_enobufs` と乱数ストリーム。                 |
| `src/clock.rs`           | `MockClock` と 1ms ごとのナノ秒定数。                                                        |
| `src/wake.rs`            | `MockWake`、スレッドローカルウェイク登録とドライブ番号。                                     |
| `src/signal.rs`          | `SignalState`、`MockSignal` およびシグナルスロットの自由リスト。              |
| `src/topo.rs`            | `MockTopo` と固定の 12 プロセッサレイアウト。                                                |
| `src/fs.rs`              | `MockFs` の純メモリディレクトリツリーと `MockFile` ハンドル。                                |
| `src/net.rs`             | `MockNet`、`MockBufPool`、`MockManagedBuf`、`MockSock` と `MockUnboundSock`。                |
| `src/driver.rs`          | `MockDriver`、`MockPlatform`、操作キューと各種非同期タスク。                                 |
| `examples/mock_chaos.rs` | 完全デモ：トポロジー、ゼロコピー、キャンセル、ファイル、借用バッファ、ページ回収とクロック。 |

## 使用とインターフェース

```rust
//! Drives the deterministic chaos backend on one thread: probes the simulated
//! topology, sends with the two-stage zero-copy path, cancels a future while
//! the kernel still owns its buffer, streams a mock file onto a mock socket,
//! rents managed receive buffers and shrinks the 4KB slot pages.

use std::{
  future::Future,
  path::Path,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_mock::{ChaosCfg, MockClock, MockDriver, MockPlatform, MockTopo, is_enobufs};
use hio_trait::{
  Clock, CoreKind, DriverCfg, FsDriver, IoDriver, NetDriver, OpenOpt, Placement, Platform,
  SendFileDriver, TcpDriver, Topology,
};

/// Seed of the reproducible fault stream.
const SEED: u64 = 0x5eed_cafe;
/// Payload of the zero-copy demonstration.
const ZC_TEXT: &[u8] = b"zero-copy payload";
/// Payload written to the mock file.
const FILE_TEXT: &[u8] = b"streamed from the mock file system";
/// Payload sent to the managed receive.
const MANAGED_TEXT: &[u8] = b"managed receive";
/// Nanoseconds in one simulated millisecond.
const NS_PER_MS: u64 = 1_000_000;
/// Slots submitted in the page-shrink demonstration, above two 4KB pages.
const BURST_CNT: usize = 130;

/// Polls `fut` between loop steps until it completes.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.tick();
  }
}

/// Prints the 12-CPU, two-node topology and one core placement.
fn show_topo() {
  let topo = MockPlatform::probe_topo().expect("probe mock topology");
  let cpu_li = topo.allowed_cpu_li();
  let mut numa_li = Vec::new();
  for cpu in cpu_li {
    if !numa_li.contains(&cpu.numa) {
      numa_li.push(cpu.numa);
    }
  }
  let perf_cnt = cpu_li
    .iter()
    .filter(|cpu| cpu.kind == CoreKind::Perf)
    .count();
  let eff_cnt = cpu_li.len() - perf_cnt;
  let core_li = topo.select_core_li(4, Placement::PerfCoreFirst);
  let id_li: Vec<u16> = core_li.iter().map(|cpu| cpu.id).collect();

  MockTopo::reset_pin();
  let head = core_li.first().expect("one selected core");
  MockTopo::pin_current(head).expect("pin selected core");
  assert!(MockTopo::pin_verify(head.id));

  println!(
    "topo: {} CPU, {} NUMA node, {} perf, {} eff",
    cpu_li.len(),
    numa_li.len(),
    perf_cnt,
    eff_cnt,
  );
  println!("placement: {id_li:?}, pinned to CPU {}", head.id);
}

/// Runs the two-stage zero-copy send and returns the same buffer.
fn show_zero_copy(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("zero-copy pair");
  let payload = ZC_TEXT.to_vec();
  let want = payload.len();
  let more_before = driver.chaos_stat().zc_more_cnt;

  let mut fut = pin!(driver.tcp_send_zc(&tx, payload));
  let mut cx = Context::from_waker(Waker::noop());
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // First stage: the kernel posts `MORE` and keeps the buffer.
  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert!(fut.as_mut().poll(&mut cx).is_pending());

  // Second stage: `NOTIF` wakes the future and hands the same buffer back.
  let mut spin = 0;
  let (res, back) = loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      break out;
    }
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  };
  let sent = res.expect("zero-copy send");
  assert!(sent <= want);
  assert_eq!(back.len(), want);
  assert_eq!(&back[..sent], &ZC_TEXT[..sent]);

  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; want]));
  let got_len = res.expect("zero-copy receive");
  assert!(got_len <= sent);
  assert_eq!(&got[..got_len], &ZC_TEXT[..got_len]);
  println!("zero-copy: MORE then NOTIF, sent len {sent}, received len {got_len}");
}

/// Drops a zero-copy future while the kernel still owns its buffer.
fn show_cancel(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("cancel pair");
  let more_before = driver.chaos_stat().zc_more_cnt;
  let notif_before = driver.chaos_stat().zc_notif_cnt;
  let cancel_before = driver.chaos_stat().cancel_cnt;

  {
    let mut fut = pin!(driver.tcp_send_zc(&tx, b"orphan".to_vec()));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    assert_eq!(driver.live_slot_cnt(), 1);
  }

  // The future is gone, yet the slot still owns the buffer.
  assert_eq!(driver.chaos_stat().cancel_cnt, cancel_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let _ = driver.tick();
  assert_eq!(driver.chaos_stat().zc_more_cnt, more_before + 1);
  assert_eq!(driver.live_slot_cnt(), 1);

  let mut spin = 0;
  while driver.chaos_stat().zc_notif_cnt == notif_before {
    assert!(spin < 16, "zero-copy notification never arrived");
    let _ = driver.tick();
    spin += 1;
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  println!("cancel: the orphaned buffer is released only after NOTIF");
}

/// Writes a mock file, reserves space and streams it onto a mock socket.
fn show_file(driver: &MockDriver) {
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  let file = block_on(driver, driver.file_open(Path::new("/mock.bin"), opt)).expect("open file");
  let (res, _buf) = block_on(driver, driver.file_write_at(&file, FILE_TEXT.to_vec(), 0));
  let written = res.expect("write file");
  assert!(written <= FILE_TEXT.len());
  block_on(driver, driver.file_alloc(&file, 0, 4096)).expect("reserve file space");
  let stat = block_on(driver, driver.file_stat(&file)).expect("stat file");
  assert!(stat.is_file);
  assert!(!stat.is_dir);
  assert_eq!(stat.size, written as u64);

  let (tx, rx) = driver.tcp_pair().expect("send-file pair");
  let sent = block_on(driver, driver.send_file_raw(&file, &tx, 0, stat.size)).expect("send file");
  assert!(sent <= stat.size);
  let (res, got) = block_on(driver, driver.tcp_recv(&rx, vec![0u8; FILE_TEXT.len()]));
  let got_len = res.expect("receive file stream");
  assert!(got_len <= sent as usize);
  assert_eq!(&got[..got_len], &FILE_TEXT[..got_len]);
  block_on(driver, driver.file_close(file)).expect("close file");
  println!(
    "file: wrote {written}, stat size {}, sent {sent}, received {got_len}",
    stat.size,
  );
}

/// Rents managed receive buffers and tolerates the injected exhaustion.
fn show_managed(driver: &MockDriver) {
  let (tx, rx) = driver.tcp_pair().expect("managed pair");
  let pool = driver.buf_pool_new(2, 64).expect("managed pool");
  let (res, _buf) = block_on(driver, driver.tcp_send(&tx, MANAGED_TEXT.to_vec()));
  let sent = res.expect("managed send");
  assert!(sent <= MANAGED_TEXT.len());

  let mut rented_len = None;
  for _ in 0..8 {
    match block_on(driver, driver.tcp_recv_managed(&rx, &pool)) {
      Ok(buf) => {
        rented_len = Some(buf.as_slice().len());
        println!(
          "managed: len {} in a {} byte chunk, {} chunk free",
          buf.as_slice().len(),
          buf.cap(),
          pool.free_cnt(),
        );
        break;
      }
      Err(err) if is_enobufs(&err) => {
        println!("managed: injected ENOBUFS, retrying after one tick");
        let _ = driver.tick();
      }
      Err(err) => panic!("managed receive failed: {err}"),
    }
  }
  match rented_len {
    Some(len) => assert!(len <= sent),
    None => println!("managed: every attempt hit the injected ENOBUFS"),
  }
}

/// Fills several slot pages, then returns the idle pages to the allocator.
fn show_slab(driver: &MockDriver) {
  let (tx, _rx) = driver.tcp_pair().expect("slab pair");
  let mut fut_li = Vec::new();
  for _ in 0..BURST_CNT {
    fut_li.push(Box::pin(driver.tcp_send(&tx, b"page".to_vec())));
  }
  let page_before = driver.live_page_cnt();
  assert!(page_before >= 3);
  let _ = driver.tick();
  for fut in &mut fut_li {
    let mut cx = Context::from_waker(Waker::noop());
    assert!(fut.as_mut().poll(&mut cx).is_ready());
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);

  let floor_before = driver.slab_gen_floor();
  let reclaim_before = driver.reclaim_idle_cnt();
  driver.advance_clock(Duration::from_secs(1));
  for _ in 0..4 {
    driver.reclaim_idle();
  }
  // Let the late completions of the recycled pages arrive and be discarded.
  for _ in 0..4 {
    let _ = driver.tick();
  }
  let floor_after = driver.slab_gen_floor();
  let reclaim_after = driver.reclaim_idle_cnt();
  println!(
    "slab: {} page before, {} page after, {} page reclaimed, floor {floor_before} -> {floor_after}",
    page_before,
    driver.live_page_cnt(),
    reclaim_after - reclaim_before,
  );
  println!(
    "stale: {} injected, {} ignored",
    driver.chaos_stat().stale_cqe_injected_cnt,
    driver.chaos_stat().stale_cqe_ignored_cnt,
  );
  assert!(driver.live_page_cnt() < page_before);
}

/// Reads both clocks and advances the driver time by hand.
fn show_clock(driver: &MockDriver) {
  let mut clock = MockClock::new();
  clock.advance(Duration::from_millis(1));
  assert_eq!(Clock::now_ns(&clock), NS_PER_MS);
  assert_eq!(clock.tick_cnt(), 0);

  let before = Clock::now_ns(driver);
  driver.advance_clock(Duration::from_millis(5));
  let after = Clock::now_ns(driver);
  assert_eq!(after, before + 5 * NS_PER_MS);
  println!(
    "clock: MockClock {} ns, driver {} ns -> {} ns",
    Clock::now_ns(&clock),
    before,
    after,
  );
}

/// Prints the counters collected by the chaos engine.
fn print_summary(driver: &MockDriver) {
  let stat = driver.chaos_stat();
  println!(
    "chaos seed {SEED}: submit {}, complete {}, reorder {}, short {}, enobufs {}",
    stat.submit_cnt, stat.complete_cnt, stat.reorder_cnt, stat.short_io_cnt, stat.enobufs_cnt,
  );
  println!(
    "zc_more {}, zc_notif {}, cancel {}, orphan_drop {}, stale_inject {}, stale_ignore {}, reclaim {}",
    stat.zc_more_cnt,
    stat.zc_notif_cnt,
    stat.cancel_cnt,
    stat.orphan_drop_cnt,
    stat.stale_cqe_injected_cnt,
    stat.stale_cqe_ignored_cnt,
    stat.reclaim_page_cnt,
  );
  println!(
    "live slot {}, live page {}",
    driver.live_slot_cnt(),
    driver.live_page_cnt(),
  );
}

fn main() {
  show_topo();

  let chaos = ChaosCfg::new(SEED)
    .with_zc_notif_delay_max(2)
    .with_stale_cqe_pct(30)
    .with_enobufs_pct(25)
    .with_short_io_pct(15)
    .with_short_max_len(8)
    .with_reorder_pct(20)
    .with_reclaim_every_tick(8);
  let (driver, _wake) = MockDriver::with_chaos(&DriverCfg::new(), chaos).expect("chaos driver");

  show_zero_copy(&driver);
  show_cancel(&driver);
  show_file(&driver);
  show_managed(&driver);
  show_slab(&driver);
  show_clock(&driver);
  print_summary(&driver);
}
```

完全な実行可能デモは [examples/mock_chaos.rs](../../examples/mock_chaos.rs) を参照。

## インターフェース

### ドライブとプラットフォーム

`MockPlatform` は `Platform` を実装：`probe_topo` は `MockTopo` を返し、`new_driver` はドライブとウェイクハンドルを返す。関連型 `Topo`、`Wake`、`Driver` はそれぞれ `MockTopo`、`MockWake`、`MockDriver`。

`MockDriver` はテストループ全体の状態を持ち、作成スレッドでのみ使用可能。

- `new` / `with_chaos`：`DriverCfg` で静穏ドライブを作成するか、明示的なカオス設定付きで作成。両方とも `Rc<Self>` と `MockWake` を返す。
- `tick`：ステージングキューをインフライトリストに移し 1 ステップ進め、このステップで完了した操作数を返す。
- `advance_clock` / `now_ns`：シミュレーション時間を手動進めたり読取ったりする。
- `chaos_stat`：カウンターのスナップショットを取得。
- `live_slot_cnt` / `live_page_cnt` / `slab_gen_floor` / `reclaim_idle_cnt`：インフライトスロット数、4KB ページ数、世代フロア、累計回収ページ数。
- `tcp_pair` / `uds_pair`：接続済みストリームエンドポイントの一対を作成。
- `set_direct_supported`：バッファレスオープンを受け入れるかどうかを選択。
- `take_wake_cnt` / `take_wake_record`：ローカルウェイク記録を読み取ってゼロクリア。後者はさらに所有スレッドで `wake_from_core` 経由で登録された直前のソースコアも返す。
- `Clock` を実装：`now_ns` はシミュレーションクロックに転送。
- `IoDriver` を実装：`flush_submit` はステージングキューを移動、`submit_wait` は 1 ステップ進め、`reclaim_idle` はアイドルページを即時回収、`local_wake` はこのループを指すウェイクハンドルを返す。
- さらに `NetDriver`、`TcpDriver`、`UdpDriver`、`UdsDriver`、`SendFileDriver`、`FsDriver` を実装し、ファイルとソケットリクエストを同一インフライトリストにキューイングする。

### カオス設定とカウンタ

`ChaosCfg` はフォールトラートを記述し、パーセンテージフィールドは `with_*` メソッド経由で設定時に 100 で切り捨てられる。

- `seed`：再現可能な乱数ストリームのシード。
- `reorder_pct`：完了乱序のパーセンテージ。
- `short_io_pct`：転送が短縮されるパーセンテージ。
- `short_max_len`：短転送の最大バイト数。
- `enobufs_pct`：管理バッファ割当て失敗のパーセンテージ。
- `zc_notif_delay_max`：ゼロコピー通知前の最大遅延ステップ数。
- `stale_cqe_pct`：遅延完了を残すパーセンテージ。
- `reclaim_every_tick`：何ステップごとにアイドルページを回収するか。ゼロは無効。
- `new`：静穏設定、フォールトを注入しない。`Default` は `new(0)` と等価。
- `stress`：高強度設定。乱序 40%、短転送 35%、短転送上限 64 バイト、枯渇 15%、通知遅延 3 ステップ、遅延 30%、16 ステップ毎に回収。
- `with_reorder_pct` / `with_short_io_pct` / `with_short_max_len` / `with_enobufs_pct` / `with_zc_notif_delay_max` / `with_stale_cqe_pct` / `with_reclaim_every_tick`：対応するフィールドを個別にオーバーライド。

`ChaosStat` はカウンターを保持：`submit_cnt` 提交数、`complete_cnt` 完了数、`reorder_cnt` 乱序数、`short_io_cnt` 短転送数、`enobufs_cnt` 枯渇回数目（プール枯渇と注入枯渇の両方をカウント）、`zc_more_cnt` `MORE` を伴う初期完了数、`zc_notif_cnt` 通知完了数、`cancel_cnt` インフライトタスクの破棄数、`orphan_drop_cnt` 解放されたオーファンスロット数（完了時に解放されたオーファンスロットと破棄時に解放された未領収エンドポイントの両方をカウント）、`stale_cqe_injected_cnt` 注入された遅延完了数、`stale_cqe_ignored_cnt` 破棄された遅延完了数、`reclaim_page_cnt` 回収ページ数。

`MOCK_ENOBUFS_MSG` は枯渇注入時に伴うエラーメッセージ。`is_enobufs` はエラーがその注入かを判定し、条件は `OutOfMemory` かつメッセージに `ENOBUFS` を含むこと。

### トポロジー

`MockTopo` は 2 個の NUMA ノードをシミュレート。各ノードにパフォーマンスコア 2 個と省電力コア 2 個、各パフォーマンスコアに 2 個のハイパスレッド兄弟があり、合計 12 個の論理プロセッサ。

- `new` / `with_cpu_li` / `Default`：デフォルトレイアウトを構築するか、呼び出し側が指定したプロセッサリストで構築。
- `reset_pin`：現在のスレッドのピン記録をクリア。
- `Topology`：`probe` は固定レイアウトを返し、`allowed_cpu_li` はプロセッサリストを返す、`pin_current` は現在のプロセッサを記録、`pin_verify` は記録を照合。

### ウェイク

`MockWake` はスレッド間ウェイクハンドルで、`RemoteWake` を実装。

- `wake` / `wake_from_core`：所有スレッド上でカウントを累加。`wake_from_core` はソースコアも記録する。他スレッドでは両方とも `Thread::unpark` を呼ぶのみで、登録テーブルを書き換えない。
- ドライブ破棄後に到着したウェイクは登録エントリを再構築せず、スレッドローカル登録テーブルは滞留しない。
- `MockDriver::take_wake_record` はカウントと直前ソースコアを読み取ってゼロクリア。`take_wake_cnt` はカウントのみを返し、同様にこの記録をゼロクリアする。

### クロック

`MockClock` は OS 時刻を読まない単調クロック。

- `new`：ゼロ時刻で停止。
- `now_ns` / `tick_cnt`：現在のナノ秒数と実行済みステップ数。
- `advance` / `advance_ns`：時間区間またはナノ秒数で進め、飽和加算。
- `step_tick`：指定ナノ秒数進め、ステップ数を 1 加算。
- `Clock::now_ns`：同名の固有メソッドがあり、同一読み取り値に転送。

### ファイルシステム

`MockFs` は `FsDriver` 背後の純メモリ実装：ルートディレクトリは `/`、パスは `/` と `\` で分割し `.` と `..` を解消、各オープンファイルはハンドルに対応、ディレクトリ一覧は名称順。`MockFile` は番号付きハンドルで、`Debug` を実装。

- オープン時に `direct`、`create`、`create_new`、`truncate` をチェック。親パスはディレクトリであること、重複作成は `AlreadyExists` を返す。
- 読み書きはオープン時のモードで権限チェック。追記書き込みはファイル末尾に配置。書き込みはファイルをゼロ拡張。`file_alloc` は容量のみ予約。`file_set_len` は長さを調整。
- ディレクトリ操作は作成、再帰作成、ファイル削除、空ディレクトリ削除、名前変更、ディレクトリ sync、列挙をカバー。ルートディレクトリは削除・名前変更不可、名前変更でディレクトリを自身のサブツリー内に移動できない。
- パスが合法な UTF-8 でない、範囲がアドレス空間を超過、ディレクトリが空でないなどの場合に対応する `io::ErrorKind` にマッピング。

`FsDriver` の関連型 `File` は `MockFile`。メソッドには `direct_supported`、`file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、および `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`。

`SendFileDriver` の `send_file_raw` はシミュレーションファイルから指定範囲を読み、ストリームエンドポイントに書き込み、実際バイト数を返す。

### バフープールとソケット

`MockBufPool` は `NetDriver::buf_pool_new` で作成され、固定数のゼロ初期化チャンクを保持。

- `total_cap` / `buf_len` / `free_cnt`：チャンク総数、各チャンクのバイト数、現在アイドル数。
- チャンク取得失敗は `ENOBUFS` を報告し、注入枯渇も同一エラーに到達。
- `MockManagedBuf` は借用されたチャンク：`as_slice` は初期化済みプレフィックスを返し、`cap` はチャンク全体容量を返す。`Deref`、`AsRef`、`Debug`、`IoBuf`、`IoBufMut`、`SetLen` を実装。破棄時にチャンクをプールへ返却。

`MockSock` はドライブに登録されたソケットハンドル。`MockUnboundSock` はドライブがオープンしたがイベントループに未引き渡しのハンドル。`sock_adopt` はドライブと所有スレッドを検証し、外部ハンドルは `Unsupported` を報告。受入済み但未領収のハンドルは所有スレッド破棄時に登録され、ドライブが次のステップでエンドポイントを解放。

`NetDriver` のメソッドは `sock_open`、`sock_adopt`、`sock_from_std_tcp`、`sock_from_std_udp`、`buf_pool_new`、`sock_close`。標準ライブラリソケットから引き継ぐ 2 つのメソッドは `Unsupported` を返す。

`TcpDriver` は `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec`、`tcp_shutdown` をカバー。`tcp_connect_with` はまず接続してからバッファを送信。

`UdpDriver` は `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso` をカバーし、非ブロッキングの `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso` もある。デフォルトセグメントペイロードは 1472 バイト、データグラム一時ポートは 50000 から割当て。

`UdsDriver` は `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send`、`uds_shutdown` をカバー。パスリスニングテーブルにより同一パスのバインドは一度のみ、ローカルアドレスは未指定アドレスで表現。

### カオスシミュレーションの拡張

- `ExtChaosCfg` と `ExtChaosStat`：ディレクトリ監視オーバーフロー（`watch_overflow_pct`）、リオーダー（`watch_reorder_pct`）、バイトロック競合（`lock_conflict_pct`）、UDS ハンドルクォータ上限（`handle_quota_cap`）、制御メッセージ切り詰め（`cmsg_trunc_pct`）をそれぞれ注入。
- カバレッジ契約：`WatchDriver`、`MountWatchDriver`、`FsExtDriver`（inode、ハードリンク、ソフトリンク、範囲ロック、タイムスタンプおよびベクトル読み書き）、`FsBulkDirDriver`、`NetExtDriver`、`UdsHandlePassDriver`、`ShmDriver`、`ProcSpawnDriver`、`TtyDriver` すべてがシングルコア・システムコール不要を維持し、Miri の厳格チェックに適合。
