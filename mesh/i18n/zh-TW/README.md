[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio 執行時的跨核心通信層，面向共享記憶體多核與執行緒綁定執行時。它為每對核心維護一條有向單生產者單消費者通道，為每個核心維護一個外部生產者可並行寫入的收件箱，並用三態睡眠邊沿協調跨核心喚醒。

在通道與收件箱之上提供兩個子系統：`SockDispatcher` 把監聽側收到的未綁定套接字按負載分散到各核心；`SpawnHub` 按核建立收件箱並拆分為 worker 與 client，`SpawnClient::spawn_on` 把 `!Send` future 投遞到指定核心執行。兩條路徑都只傳遞所有權，不共享任務狀態。

## 核心特點

- 惰性分配的有向 SPSC 矩陣：`MeshSpscMatrix::new(core_cnt, ring_cap)` 只分配 `core_cnt²` 個 `CachePad<LazySpscRing<T>>` 頭部，槽位陣列在首次寫入時才分配。未通信的定向對與未使用的對角線不佔槽位記憶體。`CachePad` 在 x86_64 與 aarch64 上按 128 位元組對齊，相鄰定向對不會互相爭用快取行。矩陣為 `!Sync`，`split` 按核切出唯一的 `CoreEndpoint`；端點 `Send` 而 `!Sync`，保證每條環只有一個生產者執行緒和一個消費者執行緒。
- 侵入式 MPSC 收件箱：`MpscInbox<T>` 為每個值分配一個 `#[repr(C)]` 信封，連結節點位於欄位零，因此一次入佇列只有一次裝箱分配和一次無等待 `swap`。入佇列先遞增待處理計數再發布連結，睡眠邊沿的重查不會漏掉正在連結的元素；消費端的 `try_pop` 遇到 `PopRes::Busy` 時使用退避，不空轉。生產者透過 `MpscPush<'_, T>` 寫入，收件箱本身保持 `!Sync`，單消費者約束成立。
- 三態睡眠邊沿喚醒：`CoreWakeGate<R>` 以 `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_NOTIFIED` 三個狀態協調兩側。生產者先發布訊息，執行 `light_barrier` 後讀取狀態；只有 `CORE_SLEEPING -> CORE_NOTIFIED` 這一窄邊沿才調用 `RemoteWake` 進入核心。消費者 `prepare_sleep` 先進入睡眠態，執行 `heavy_barrier`，再重查佇列，只有確實無工作才允許掛起；掛起返回後調用 `finish_sleep`。`WakeMatrix<R>` 為每個核心保存一條獨立的快取行對齊門，可用 `new` 獨立建態，也可用 `new_with_state` 共享執行器的 `CoreState`。
- 遠端執行 `!Send` future：`SpawnClient::spawn_on` 的約束是 `F: AsyncFnOnce() -> T + Send + 'static` 與 `T: Send + 'static`，閉包環境與輸出需要跨執行緒，閉包在目標核心內建構的 future 可以是 `!Send`，可持有 `Rc`、`Cell`、`RefCell`。目標核心在執行緒進入 `CoreContext` 後執行閉包，並用 `try_spawn_local` 調度 future；panic 被捕獲並轉換為 `MeshError::TaskPanicked`。結果經 `RemoteJoinHandle<T>` 回傳，該句柄基於單值原子槽位，可在原核心、第三核心或外部執行器中等待；丟棄句柄只解除等待，不取消任務。
- 套接字分發：`SockDispatcher::new(core_cnt, ring_cap, wake, policy)` 固定核心數、環容量、喚醒矩陣與選擇策略，`split` 給出每核一個 `SockCorePort`、共享的 `Arc<CoreLoadTable>` 與 `Arc<WakeMatrix<R>>`。`CoreLoadTable` 為每核一條快取行對齊的 `AtomicU32`；`SelectPolicy::PowerOfTwo` 只做兩次鬆散讀取並在常數時間內選出目標，`RoundRobin` 使用埠私有游標，`LeastLoaded` 線性掃描。每次分發先由 `OwnedConnGuard::acquire` 佔用目標負載槽，環滿、取消或關閉時隨信封析構自動回滾。目標核心透過 `try_recv_from` 或 `drain_inbox` 取得 `AdoptedSock<S>`，套接字存活期間負載計數保持，守衛釋放後將該核心計數減一，無其他連接時歸零。

## 模組結構

- `src/lib.rs`：模組宣告、crate 根重導出、crate 級文件與全域 lint 約束。
- `src/error.rs`：`MeshError` 的各失敗分支與 `Result<T>` 別名。
- `src/spsc.rs`：`MeshSpscMatrix` 與每核端點 `CoreEndpoint`。
- `src/mpsc.rs`：`MpscInbox` 與生產者句柄 `MpscPush`。
- `src/wake.rs`：`CoreWakeGate` 三態邊沿與 `WakeMatrix`。
- `src/spawn.rs`：`SpawnHub`、`SpawnClient`、`SpawnWorker`、`RemoteJoinHandle` 與單值回傳槽位。
- `src/dispatch.rs`：`SockDispatcher`、`SockCorePort`、`SockDispatchSplit`、`SockEnvelope`、`AdoptedSock`、`CoreLoadTable`、`OwnedConnGuard`、`CoreSelector` 與 `SelectPolicy`。
- `examples/spawn_dispatch.rs`：遠端執行 `!Send` future 與按核分發套接字的完整示範。

## 使用範例

以下完整可執行範例對應 `examples/spawn_dispatch.rs`：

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

## 設計背景

跨核心通信有兩種常見做法：共享一個全域佇列，或者為每對核心建立獨立通道。共享佇列需要全域同步，核心越多爭用越重；獨立通道把爭用限制在一對核心之間，但 `core_cnt²` 條環的槽位記憶體可能遠超實際通信量。`hio_mesh` 保留獨立通道的無鎖性質，同時把槽位分配推遲到首次寫入：固定成本只有 `core_cnt²` 個環頭部與 `core_cnt` 個喚醒門，實際成本隨活躍定向對增長。閒置核心對既不分配槽位，也不產生快取行爭用。

睡眠邊沿的設計針對兩側成本不對稱。生產者在每條訊息上只執行一次 `light_barrier` 與一次狀態讀取，執行中或已通知的目標不觸發系統呼叫；消費者每次掛起只執行一次 `heavy_barrier`，並用進入睡眠態後的佇列重查封住遺失喚醒窗口。只有真正跨過 `CORE_SLEEPING -> CORE_NOTIFIED` 的訊息才調用後端喚醒，因此高吞吐量路徑保持在用戶態，閒置路徑才付出核心代價。門按核心獨立填充快取行，一個生產者的通知不會使相鄰核心的睡眠狀態失效。

套接字放置採用二次隨機選擇：每次只讀取兩個核心的鬆散計數並選擇較輕者，不需要全域鎖，也不需要所有核心的原子快照。`CoreLoadTable` 的計數器各自獨立，選擇結果只是放置提示而非同步點；真正的正確性由 `OwnedConnGuard` 保證，環滿、取消與關閉都會在信封析構時精確回滾一次佔用。選擇器狀態隨埠留在本核，`PowerOfTwo` 與 `RoundRobin` 為常數時間，`LeastLoaded` 為線性掃描。
