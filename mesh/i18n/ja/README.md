# hio_mesh

hio ランタイムのコア間通信レイヤー。共有メモリ型マルチコアおよびスレッドバインド型ランタイム向け。各コア pair について有向の単一生産者単一消費者チャネルを維持し、各コアについて外部生産者が並行書き込み可能な受信トレイを維持し、スリープエッジによりコア間ウェイクアップを調整する。

チャネルと受信トレイの上に三つのサブシステムを提供する：`SockDispatcher` はリステニング側で受信した未バインドソケットを負荷に応じて各コアに分散する；`SpawnHub` はコア単位で受信トレイを作成し worker と client に分割する、`SpawnClient::spawn_on` は `!Send` future を指定コアに配信して実行する；`Sharded<T>` は各コアで専用スレッド上に `!Send` サービスインスタンスを一つ保持し、コア間呼び出しの入口を提供する。これらのパスはすべて所有権のみを転送し、タスク状態を共有しない。

## コア機能

- 遅延アロケーションの有向 SPSC メートリクス：`MeshSpscMatrix::new(core_cnt, ring_cap)` は `core_cnt²` 個の `CachePad<LazySpscRing<T>>` ヘッダのみをアロケートし、スロット配列は初回書き込み時に初めてアロケートされる。通信が発生しない方向性ペアおよび未使用の対角要素はスロットメモリを占有しない。`CachePad` は x86_64 と aarch64 で 128 バイトアラインメントされ、隣接する方向性ペア間はキャッシュラインを競合しない。メートリクスは `!Sync` であり、`split` によりコアごとに固有の `CoreEndpoint` を切り出す。エンドポイントは `Send` かつ `!Sync` であり、各リングに生産者スレッドと消費者スレッドが各一つであることを保証する。
- セグメント型 box なし MPSC 受信トレイ：`MpscInbox<T>` は `hio_queue::MpscSeg<T>` で値を直接保持し、初回 enqueue 前にはアロケーションせず、安定トラフィックでは 64 スロットのブロック単位で再利用し予備ブロックを 2 ブロック保持、メッセージごとに boxing しない。enqueue 時はまず `pending_cnt.fetch_add(1, Release)` してから値を書き込み、スリープエッジの再チェックは公開中の要素を見逃さない；`try_pop` で取り出したら `fetch_sub(1, AcqRel)`、プレースホルダのみで未公開の要素に当たった場合は退避し空回転しない、`trim_spare` で予備ブロックを返却可能。生産者は `MpscPush<'_, T>` で書き込み、受信トレイ自体は `!Sync` を維持し、単一消費者の制約が成立する。
- スリープエッジウェイクアップ：`CoreWakeGate<R>` は `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_PENDING`、`CORE_NOTIFIED` の 4 状態により両側を調整し、状態機械は `hio_queue::SleepGate` を再利用し、エグゼキュータおよびその他の hio コンポーネントと同一の Dekker エッジを閉じる。生産者はまずメッセージを公開し、`light_barrier` を実行してから状態を読み取る；`CORE_SLEEPING -> CORE_PENDING` のこの狭いエッジでのみ `RemoteWake` を呼び出してカーネルに入り、バックエンドが受け入れた後に `CORE_NOTIFIED` を設定する。`CORE_PENDING` に当たった生産者はこの claim が確定するまで待機し、未達 claim を通知済みと誤認しない；ウェイクアップ失敗時はエッジを `CORE_SLEEPING` に戻し、次の生産者（または呼び出し側リトライ）が再ウェイクアップを发起する。消費者の `prepare_sleep` はまずスリープ状態に入る（この操作は全プロセス書き込みバッファフラッシュを内蔵）、その後キューを再チェックし、実際に作業がない場合のみサスペンドを許可；サスペンド復帰後は `finish_sleep` を呼び出す。`WakeMatrix<R>` は各コアに 1 行のキャッシュライン整列ゲートを保持し、`new` で独立に状態を作成でき、`new_with_state` でエグゼキュータの `CoreState` を共有可能。
- 遠隔実行 `!Send` future：`SpawnClient::spawn_on` の制約は `F: AsyncFnOnce() -> T + Send + 'static` および `T: Send + 'static`、クロージャ環境と出力がスレッドをまたぐ必要がある、クロージャがターゲットコア内で構築する future は `!Send` であり得、`Rc`、`Cell`、`RefCell` を保持可能。ターゲットコアはスレッドが `CoreContext` に入る際にクロージャを実行し、`try_spawn_local` で future をスケジュール；panic は捕捉され `MeshError::TaskPanicked` に変換。結果は `RemoteJoinHandle<T>` で返され、このハンドは `hio_queue::Oneshot` のロックなし単一値チャネルをベースとし、ターゲットコアが結果を公開する際にロックせず、元のコア、第 3 コア、または外部エグゼキュータで待機可能；ハンドの破棄は待機のみを解除し、タスクはキャンセルされない。
- 対称シャードコンテナ：`Sharded<T>` は各コアで専用スレッド上に `!Send` サービスインスタンスを一つ構築し、`invoke_on` / `invoke_on_all` / `map_reduce` でコア間呼び出しして結果を集約、`stop` はまずタスクを排空してから順次回収する。`invoke_on` はウェイクアップを一度のみ発行：タスクがキューに入ると、シャード自身のルートウェーカがターゲット future をマークすると同時にループをウェイクアップ；シャードループと停止シグナルは同一のロックなしウェイクアップスロットを共有し、旧ウェーカを差し替える際は旧 box をリタイアリングに接続するのみで、スロット破棄時に解放する。`start_with_arg` はコアごとの引数を受け取り、`start_with_enter` は駆動確立後、ワーカースレッドが終了するまで生存するエントリガードをインストールし、`init` と全呼び出しをカバー；`start_with_enter_tick` はシャードエグゼキュータに呼び出し側ランタイムのタイマーティックを引き継がせる。
- ソケットディスパッチ：`SockDispatcher::new(core_cnt, ring_cap, wake, policy)` はコア数、リング容量、ウェイクアップマトリクス、選択ポリシーを固定し、`split` で各コアに 1 つの `SockCorePort`、共有の `Arc<CoreLoadTable>` および `Arc<WakeMatrix<R>>` を返す。`CoreLoadTable` は各コアにキャッシュライン整列の `AtomicU32` を 1 つ；`SelectPolicy::PowerOfTwo` は 2 回のレクスリードのみで定数時間にターゲットを選択、`RoundRobin` はポート固有のカーソルを使用、`LeastLoaded` は線形スキャン；乱数源は `fastrand::Rng`、シードは呼び出し側が指定。各ディスパッチはまず `OwnedConnGuard::acquire` でターゲット負荷スロットを占有し、リング満杯、キャンセル、またはクローズ時はエンベロープ破棄に伴い自動ロールバック。ターゲットコアは `try_recv_from` または `drain_inbox` で `AdoptedSock<S>` を取得し、ソケット生存中は負荷カウントが保持され、ガード解放後は当該コアのカウントを 1 減らし、他の接続がなければゼロに戻る。

## ファイル構成

- `src/lib.rs`：モジュール宣言、crate ルートの再エクスポート、crate レベルドキュメントとグローバル lint 制約。
- `src/error.rs`：`MeshError` の各失敗分岐と `Result<T>` の型 alias。
- `src/spsc.rs`：`MeshSpscMatrix` と各コアエンドポイント `CoreEndpoint`。
- `src/mpsc.rs`：`MpscInbox` と生産者ハンドル `MpscPush`。
- `src/wake.rs`：`CoreWakeGate` の 4 状態エッジと `WakeMatrix`。
- `src/spawn.rs`：`SpawnHub`、`SpawnClient`、`SpawnWorker` および `hio_queue::Oneshot` ベースの `RemoteJoinHandle`。
- `src/sharded.rs`：`Sharded<T>` 対称シャードコンテナ、二段階起動とエントリガードのライフサイクル。
- `src/dispatch.rs`：`SockDispatcher`、`SockCorePort`、`SockDispatchSplit`、`SockEnvelope`、`AdoptedSock`、`CoreLoadTable`、`OwnedConnGuard`、`CoreSelector` と `SelectPolicy`。
- `examples/spawn_dispatch.rs`：リモート実行 `!Send` future とコア別ソケット分散の完全デモ。

## 使用とインターフェース

以下は `examples/spawn_dispatch.rs` に該当する完全実行可能な例である：

```rust
//! ワークコア上で `!Send` future を実行し、mesh の各コア間でソケットをディスパッチ。

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// 遠隔から派生されたワークコアを受け取る。
const SPAWN_CORE: usize = 0;

/// ディスパッチャに渡すソケット数。
const CONN_CNT: usize = 16;

/// ディスパッチャがカバーするコア数。
const CORE_CNT: usize = 3;

/// リング容量：ディスパッチされるソケットすべてを収容でき、キュー満杯でロールバックしない。
const RING_CAP: usize = CONN_CNT;

/// ワーカースレッドが 1 ラウンドで処理するジョブとタスクの予算。
const BUDGET: usize = 32;

/// リニアソケットのシミュレーション：`Copy` 非対応、したがってディスパッチ時に実記述子同様に移動される。
struct MockUnboundSock {
  /// ファイル記述子の代替となる一意 ID。
  fd_id: usize,
}

/// ソケット ID から派生される決定的なピアアドレス。
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// 無界チャネルで裏打ちされるウェイクアップハンドル。
///
/// スリープ再チェックとサスペンドの間に発行されたウェイクアップはキューに残るため、
/// ワーカースレッドは既に発生した通知でブロックしない。
#[derive(Clone)]
struct ParkWake {
  /// サスペンド済みのワーカースレッドをウェイクアップ。
  tx: Sender<()>,
}

impl ParkWake {
  /// ワーカースレッドが保持する受信側と対応ハンドルを作成。
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// 決してサスペンドしないコア用のハンドルを作成。
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// 待機スレッドのサスペンドを解除するローカルタスクウェーカ。
struct ThreadWake {
  /// `block_on` でブロックしているスレッド。
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// 呼び出しスレッド上で `fut` を完了まで駆動。
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// 単一コアの派生ジョブとローカルタスクを `stop` が設定されるまで排空。
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` はまずキューのジョブを実行し、スリープゲートの全バリアの下で
    // 受信トレイとローカルキューを再チェックし、その後にのみサスペンドを許可する。
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// `SPAWN_CORE` 上で `!Send` future を実行し結果を待機。
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // 2 つの `Rc<Cell>` ローカル変数によりこの future が `!Send` となる；両者とも
    // ワークコア上でのみ作成・使用され、呼び出しスレッドでは決して使われない。
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // サスペンド中のワーカースレッドを解放し、ループが停止フラグを観測する。
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// 2 回乱数選択でシミュレーションソケットをディスパッチし、負荷解放を確認。
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // コア 0 がアクセプタ：各ソケットは 2 回乱数
  // ポリシーで選択され、ターゲットコアの向環経由で移動される。
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // 各ポートは自コア宛のソケットを排空。
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // 受け入れたソケットを破棄して全ガードを解放し、負荷表をゼロ化。
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## デザイン背景

コア間通信には 2 つの一般的な手法がある：グローバルキューを 1 つ共有するか、各コア pair に独立チャネルを設ける。共有キューはグローバル同期が必要で、コアが増えるほど競合が増大；独立チャネルは競合を 1 つのコア pair に限定するが、`core_cnt²` 本のリングのスロットメモリは実際の通信量をはるかに超える可能性がある。`hio_mesh` は独立チャネルのロックなし性質を維持しつつ、スロットアロケーションを初回書き込みまで遅延する：固定コストは `core_cnt²` 個のリングヘッダと `core_cnt` 個のウェイクアップゲートののみで、実際コストはアクティブな有向 pair に比例して増加する。アイドルなコア pair はスロットもアロケートせず、キャッシュライン競合も生じない。

スリープエッジの設計は両側のコスト非対称に対応している。生産者はメッセージごとに `light_barrier` と状態読み取りを各 1 回のみ実行し、`CORE_RUNNING` または `CORE_NOTIFIED` のターゲットではシステムコールを発行しない；消費者は各サスペンド時に `heavy_barrier` を 1 回のみ実行し、スリープ状態移行後のキュー再チェックでウェイクアップ喪失ウィンドウを封じる。`CORE_SLEEPING` から `CORE_PENDING` への claim に成功した生産者のみバックエンドウェイクアップを呼び出し、バックエンドが受理した後に `CORE_NOTIFIED` を公開；失敗時は `CORE_SLEEPING` に退け、後続生産者の通知がこのウェイクアップを再開する。`CORE_PENDING` の進行中 claim に当たった生産者は確定を待って判断する、それにより「claim 済みだが一度も送达されていない」が通知済みと誤認されるエッジは生じない。ゲートはコアごとに独立したキャッシュラインに配置され、1 つの生産者の通知で隣接コアのスリープ状態がインバリデイトされることはない。

ソケット配置は二回ランダム選択を採用する：各回で二つのコアのリラックスカウンタを読み取り、軽い方を選ぶ。グローバルロックも全コアのアトミックスナップショットも不要。`CoreLoadTable` のカウンタは各自独立であり、選択結果は配置ヒントに過ぎず同期ポイントではない。真の正しさは `OwnedConnGuard` が保証し、リング満杯、キャンセル、クローズはすべてエンベロープのデストラクト時に正確に一度の占有をロールバックする。セレクタ状態はポートとともに本コアに留まり、`PowerOfTwo` と `RoundRobin` は定数時間、`LeastLoaded` は線形スキャンである。
