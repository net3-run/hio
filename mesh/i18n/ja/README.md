[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio ランタイムのクロスコア通信レイヤー。共有メモリ型マルチコアおよびスレッドバウンドランタイム向けに設計されている。各コアペアに対し有向 SPSC（単一生産者単一消費者）チャネルを一本維持し、各コアに対し外部生産者が並行書き込み可能なインボックスを一つ維持し、三状態スリープエッジによってクロスコアウェイクを協調制御する。

チャネルとインボックスの上に二つのサブシステムを提供する：`SockDispatcher` はリスニング側で受け取った未バインドソケットを負荷に応じて各コアに分散する。`SpawnHub` はコアごとにインボックスを構築し worker と client に分割し、`SpawnClient::spawn_on` は `!Send` future を指定コアに投递して実行する。両経路とも所有権のみを移動し、タスク状態を共有しない。

## コア機能

- 遅延アロケーションの有向 SPSC メートリクス：`MeshSpscMatrix::new(core_cnt, ring_cap)` は `core_cnt²` 個の `CachePad<LazySpscRing<T>>` ヘッダのみをアロケートし、スロット配列は初回書き込み時に初めてアロケートされる。通信が発生しない方向性ペアおよび未使用の対角要素はスロットメモリを占有しない。`CachePad` は x86_64 と aarch64 で 128 バイトアラインメントされ、隣接する方向性ペア間はキャッシュラインを競合しない。メートリクスは `!Sync` であり、`split` によりコアごとに固有の `CoreEndpoint` を切り出す。エンドポイントは `Send` かつ `!Sync` であり、各リングに生産者スレッドと消費者スレッドが各一つであることを保証する。
- インベーシブ MPSC インボックス：`MpscInbox<T>` は各値に対し `#[repr(C)]` エンベロープを一つアロケートし、リンクリングノードはフィールド 0 に配置されるため、入队時は boxing アロケーションが 1 回、待機なし `swap` が 1 回のみである。入队時はまず未処理カウンタを増加させ、その後リンクを公開する。スリープエッジの再チェックではリンク中の要素を見落とさない。消費側の `try_pop` が `PopRes::Busy` を返した場合はバックオフを使用し、空回りしない。生産者は `MpscPush<'_, T>` を介して書き込み、インボックス自体は `!Sync` のままであり、単一消費者制約が成立する。
- 三状態スリープエッジウェイク：`CoreWakeGate<R>` は `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_NOTIFIED` の三状態によって両側を協調制御する。生産者はまずメッセージを公開し、`light_barrier` を実行した後状態を読み取る。`CORE_SLEEPING -> CORE_NOTIFIED` のこの狭いエッジのみで `RemoteWake` を呼び出してカーネル空間に入る。消費者は `prepare_sleep` で先にスリープ状態に入り、`heavy_barrier` を実行し、その後キューを再チェックし、実際にワークがない場合のみサスペンドを許可する。サスペンドからの復帰後、`finish_sleep` を呼び出す。`WakeMatrix<R>` は各コアにキャッシュラインアラインメントされた独立ゲートを保持し、`new` で独立に初期化できるほか、`new_with_state` でエグゼキュータの `CoreState` を共有して使用也可以する。
- リモート実行 `!Send` future：`SpawnClient::spawn_on` の制約は `F: AsyncFnOnce() -> T + Send + 'static` および `T: Send + 'static` であり、クロージャ環境と出力がスレッド間をまたぐ必要があり、目標コア内で構築される future は `!Send` でよく、`Rc`、`Cell`、`RefCell` を保持できる。目標コアはスレッドが `CoreContext` に進入した後にクロージャを実行し、`try_spawn_local` で future をスケジューリングする。panic はキャプチャされ `MeshError::TaskPanicked` に変換される。結果は `RemoteJoinHandle<T>` を経由して返され、このハンドルは単一値アトミックスロットを基盤とし、元のコア、第三のコア、または外部エグゼキュータで待機可能である。ハンドルを破棄しても待機のみが解除され、タスクはキャンセルされない。
- ソケット分散：`SockDispatcher::new(core_cnt, ring_cap, wake, policy)` でコア数、リング容量、ウェイクメートリクス、選択ポリシーを固定する。`split` により各コアに `SockCorePort` を一つ、共有の `Arc<CoreLoadTable>` と `Arc<WakeMatrix<R>>` を生成する。`CoreLoadTable` は各コアにキャッシュラインアラインメントされた `AtomicU32` を一つ保持する。`SelectPolicy::PowerOfTwo` は 2 回のリラックス読み取りのみを行い定数時間で目標を選ぶ。`RoundRobin` はポート固有のカーソルを使用し、`LeastLoaded` は線形スキャンする。各分散時にまず `OwnedConnGuard::acquire` で目標負荷スロットを占有し、リング満杯、キャンセル、またはクローズ時はエンベロープのデストラクトで自動的にロールバックされる。目標コアは `try_recv_from` または `drain_inbox` で `AdoptedSock<S>` を取得し、ソケットの生存期間中負荷カウンタは維持され、ガード解放時に該コアのカウンタを 1 減じ、他の接続がない場合は 0 に戻る。

## モジュール構成

- `src/lib.rs`：モジュール宣言、crate ルートの再エクスポート、crate レベルドキュメントとグローバル lint 制約。
- `src/error.rs`：`MeshError` の各失敗分岐と `Result<T>` の型 alias。
- `src/spsc.rs`：`MeshSpscMatrix` と各コアエンドポイント `CoreEndpoint`。
- `src/mpsc.rs`：`MpscInbox` と生産者ハンドル `MpscPush`。
- `src/wake.rs`：`CoreWakeGate` の三状態エッジと `WakeMatrix`。
- `src/spawn.rs`：`SpawnHub`、`SpawnClient`、`SpawnWorker`、`RemoteJoinHandle` と単一値リターンスロット。
- `src/dispatch.rs`：`SockDispatcher`、`SockCorePort`、`SockDispatchSplit`、`SockEnvelope`、`AdoptedSock`、`CoreLoadTable`、`OwnedConnGuard`、`CoreSelector` と `SelectPolicy`。
- `examples/spawn_dispatch.rs`：リモート実行 `!Send` future とコア別ソケット分散の完全デモ。

## 使用例

以下は `examples/spawn_dispatch.rs` に該当する完全実行可能な例である：

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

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

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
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

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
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

/// Drives `fut` on the calling thread until it completes.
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

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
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

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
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
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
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

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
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

  // Dropping the adopted sockets releases every guard and zeroes the table.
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

クロスコア通信には二つの一般的なアプローチがある：グローバルキューを一つ共有するか、各コアペアに独立チャネルを構築するか。共有キューはグローバル同期を要し、コア数が多くなるほど競合が激しくなる。独立チャネルは競合を一対のコア間に限定できるが、`core_cnt²` 本のリングのスロットメモリが実際の通信量をはるかに超える可能性がある。`hio_mesh` は独立チャネルのロックフリー性質を保持しつつ、スロットアロケーションを初回書き込みまで遅延する：固定コストは `core_cnt²` 個のリングヘッダと `core_cnt` 個のウェイクゲートのみであり、実際のコストはアクティブな方向性ペアに応じて増加する。アイドルのコアペアはスロットをアロケートせず、キャッシュライン競合も生じない。

スリープエッジの設計は両側のコスト非対称性に対応している。生産者は各メッセージにつき `light_barrier` を一回、状態読み取りを一回のみ実行し、実行中または通知済みの目标是システムコールをトリガーしない。消費者は各サスペンドにつき `heavy_barrier` を一回実行し、スリープ状態に入ってからのキュー再チェックでウェイク喪失ウィンドウを封じる。`CORE_SLEEPING -> CORE_NOTIFIED` を実際に跨いだメッセージのみがバックエンドウェイクを呼び出すため、高スループットパスはユーザー空間に留まり、アイドルパスのみがカーネルコストを負担する。ゲートはコアごとにキャッシュラインを独立占有し、一つの生産者の通知が隣接コアのスリープ状態を無効化しない。

ソケット配置は二回ランダム選択を採用する：各回で二つのコアのリラックスカウンタを読み取り、軽い方を選ぶ。グローバルロックも全コアのアトミックスナップショットも不要。`CoreLoadTable` のカウンタは各自独立であり、選択結果は配置ヒントに過ぎず同期ポイントではない。真の正しさは `OwnedConnGuard` が保証し、リング満杯、キャンセル、クローズはすべてエンベロープのデストラクト時に正確に一度の占有をロールバックする。セレクタ状態はポートとともに本コアに留まり、`PowerOfTwo` と `RoundRobin` は定数時間、`LeastLoaded` は線形スキャンである。
