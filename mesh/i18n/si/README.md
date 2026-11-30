[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime හි cross-core communication layer, shared-memory multi-core සහ thread-bound runtime වලට අයත්. එය core pair එකකට directed single-producer single-consumer channel එකක් maintain කරයි, external producers concurrently write කරන්න ලැබෙන core inbox එකක් maintain කරයි, සහ three-state sleep edge coordination මගින් cross-core wakeups සම්බන්ධීකරණය කරයි.

channel සහ inbox වලට ඔබ්බට subsystem දෙකක් offer කරනවා: `SockDispatcher` listener side එකේදී ලැබෙන unbound socket වල load එකට අනුව core වලට distribute කරනවා; `SpawnHub` core-wise inbox establish කරලා worker සහ client වලට split කරනවා, `SpawnClient::spawn_on` `!Send` future එකක් designated core එකකට submit කරනවා. path දෙකම ownership transfer පමණක් කරනවා, task state share කරන්නේ නැහැ.

## Core Features

- Lazy-allocated directed SPSC matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` `CachePad<LazySpscRing<T>>` headers පමණක් allocate කරනවා, slot arrays first write එකේදී allocate වෙනවා. Uncommunicated directed pairs සහ unused diagonals slot memory නොයෙන්නේ. `CachePad` x86_64 සහ aarch64 වල 128-byte alignment එකක් maintain කරනවා, adjacent directed pairs cache line contention කරන්නේ නැහැ. Matrix එක `!Sync` වෙනවා, `split` core එකකට unique `CoreEndpoint` එකක් cut out කරනවා; endpoint එක `Send` නමුත් `!Sync`, ring එකකට producer thread එකක් සහ consumer thread එකක් පමණක් තිබෙන බලගත වෙනවා.
- Intrusive MPSC inbox: `MpscInbox<T>` value එකකට `#[repr(C)]` envelope එකක් allocate කරනවා, link node එක field zero එකේ තියෙනවා, ඒ නිසා enqueue එකකට boxing allocation එකක් සහ wait-free `swap` එකක් පමණක් තියෙනවා. Enqueue first pending count increment කරලා link publish කරනවා, sleep edge recheck එක linking වෙන elements miss කරන්නේ නැහැ; consumer `try_pop` `PopRes::Busy` මුල්ලදී backoff භාවිතා කරනවා, spin කරන්නේ නැහැ. Producers `MpscPush<'_, T>` වලින් write කරනවා, inbox itself `!Sync` බව maintain කරනවා, single-consumer constraint එක valid බව තියෙනවා.
- Three-state sleep edge wakeup: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` state තුනකින් දෙපාර්ශ්ව coordination කරනවා. Producer first message publish කරලා `light_barrier` execute කරලා state read කරනවා; `CORE_SLEEPING -> CORE_NOTIFIED` narrow edge එකේදී පමණක් `RemoteWake` call කරලා kernel enter කරනවා. Consumer `prepare_sleep` first sleep state enter කරනවා, `heavy_barrier` execute කරනවා, ඉතිරි queue recheck කරනවා, truly no work තිබෙන විට suspend allow කරනවා; suspend return වුණාම `finish_sleep` call කරනවා. `WakeMatrix<R>` core එකකට independent cache-line-aligned gate එකක් save කරනවා, `new` වලින් independent state build කරන්න හැකියි, `new_with_state` වලින් executor `CoreState` share කරන්න හැකියි.
- Remote `!Send` future execution: `SpawnClient::spawn_on` constraints `F: AsyncFnOnce() -> T + Send + 'static` සහ `T: Send + 'static` වෙනවා, closure environment සහ output cross-thread අවශ්‍යයි, closure target core එකේදී construct වෙන future `!Send` විය හැකියි, `Rc`, `Cell`, `RefCell` hold කරන්න හැකියි. Target core thread `CoreContext` enter වුණාට පස්සේ closure execute කරනවා, `try_spawn_local` වලින් future schedule කරනවා; panic capture කරලා `MeshError::TaskPanicked` වලට convert කරනවා. Result `RemoteJoinHandle<T>` වලින් return වෙනවා, handle එක single-value atomic slot එකක් base වෙනවා, original core, third core, හෝ external executor වල await කරන්න හැකියි; handle drop කිරීම wait release පමණක් කරනවා, task cancel කරන්නේ නැහැ.
- Socket dispatch: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` core count, ring capacity, wake matrix, සහ selection policy fix කරනවා, `split` core එකකට `SockCorePort` එකක්, shared `Arc<CoreLoadTable>` සහ `Arc<WakeMatrix<R>>` provide කරනවා. `CoreLoadTable` core එකකට cache-line-aligned `AtomicU32` එකක්; `SelectPolicy::PowerOfTwo` relaxed read දෙකක් පමණක් execute කරලා constant time එකේ target select කරනවා, `RoundRobin` port-private cursor භාවිතා කරනවා, `LeastLoaded` linear scan කරනවා. Dispatch එකකට `OwnedConnGuard::acquire` target load slot occupy කරනවා, ring full, cancel, හෝ close විට envelope drop එකේදී automatically rollback වෙනවා. Target core `try_recv_from` හෝ `drain_inbox` වලින් `AdoptedSock<S>` obtain කරනවා, socket alive period load count maintain වෙනවා, guard release වුණාට පස්සේ core එකේ count එක 1කින් decrement වෙනවා, other connections නැත්නම් zero වෙනවා.

## Module Structure

- `src/lib.rs`: module declarations, crate root re-exports, crate-level docs සහ global lint constraints.
- `src/error.rs`: `MeshError` failure branches සහ `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` සහ core-wise endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` සහ producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` three-state edges සහ `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` සහ single-value return slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` සහ `SelectPolicy`.
- `examples/spawn_dispatch.rs`: remote `!Send` future execution සහ core-wise socket dispatch complete demo.

## Usage Example

පහත complete runnable example එක `examples/spawn_dispatch.rs` ට correspond වෙනවා:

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

## Design Background

Cross-core communication එකට approach දෙකක් common වෙනවා: global queue එකක් share කරන්න, හෝ core pair එකකට independent channel establish කරන්න. Shared queue එකට global synchronization අවශ්‍යයි, core වැඩි වුණාම contention වැඩි වෙනවා; independent channels contention එක core pair එකකට limit කරනවා, නමුත් `core_cnt²` rings වල slot memory actual communication volume වලට වඩා ඉතා ඉහළ විය හැකියි. `hio_mesh` independent channels වල lock-free nature retain කරනවා, slot allocation first write එකට defer කරනවා: fixed cost `core_cnt²` ring headers සහ `core_cnt` wake gates පමණක්, actual cost active directed pairs වලට අනුව grow වෙනවා. Idle core pairs slots allocate කරන්නේ නැහැ, cache line contention generate කරන්නේ නැහැ.

Sleep edge design දෙපාර්ශ්ව cost asymmetry එකට target කරනවා. Producer message එකකට `light_barrier` එකක් සහ state read එකක් execute කරනවා, running හෝ notified target system call trigger කරන්නේ නැහැ; consumer suspend එකකට `heavy_barrier` එකක් execute කරනවා, sleep state enter වුණාට පස්සේ queue recheck lost wakeup window එක seal කරනවා. `CORE_SLEEPING -> CORE_NOTIFIED` edge එකේ across වෙන messages පමණක් backend wake call කරනවා, ඒ නිසා high-throughput path user space වල remain කරනවා, idle path kernel cost pay කරනවා. Gates core-wise independent cache lines fill කරනවා, producer එකකේ notification adjacent core sleep state invalidate කරන්නේ නැහැ.

Socket placement quadratic random selection භාවිතා කරනවා: time එකකට core දෙකක relaxed counts read කරලා lighter one select කරනවා, global lock අවශ්‍ය නැහැ, all cores atomic snapshot අවශ්‍ය නැහැ. `CoreLoadTable` counters independent, selection result placement hint පමණක්, synchronization point නැහැ; true correctness `OwnedConnGuard` guarantee කරනවා, ring full, cancel, close envelope drop එකේදී occupancy එක precise rollback කරනවා. Selector state port එකෙන් local core එකේ remain කරනවා, `PowerOfTwo` සහ `RoundRobin` constant time, `LeastLoaded` linear scan.
