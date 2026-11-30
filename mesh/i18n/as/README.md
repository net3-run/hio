[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime-ৰ cross-core communication স্তৰ, shared-memory multi-core আৰু thread-bound runtime-ৰ বাবে। ই প্ৰতিটো core যোৰৰ বাবে এখন directed single-producer-single-consumer channel ৰক্ষা কৰে, প্ৰতিটো core-ৰ বাবে এক external producer-সমূহে concurrent লিখিব পৰা inbox ৰক্ষা কৰে, আৰু tri-state sleep edge-ৰে cross-core wakeup coordination কৰে।

channel আৰু inbox-ৰ ওপৰত দুটা subsystem প্ৰদান কৰে: `SockDispatcher`-এ listening side-ত উপলব্ধ unbound socket-সমূহক load অনুসৰি প্ৰতিটো core-ত বিলি কৰে; `SpawnHub`-এ প্ৰতিটো core-ত inbox গঠন কৰি worker আৰু client-ত বিভক্ত কৰে, `SpawnClient::spawn_on`-এ `!Send` future-ক নিৰ্দিষ্ট core-ত প্ৰক্ৰিয়া কৰিবলৈ প্ৰেৰণ কৰে। দুয়োটা path-ই কেৱল ownership স্থানান্তৰ কৰে, task state শ্ৰেণী নকৰে।

## মৌলিক বৈশিষ্ট্য

- Lazy allocation কৰা directed SPSC matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)`-এ কেৱলৈ `core_cnt²` টা `CachePad<LazySpscRing<T>>` header allocation কৰে, slot array প্ৰথম লিখোঁটাৰ সময়তহে allocation কৰা হয়। অসংবাদিত directed pair আৰু অব্যৱহৃত diagonal-বোৰে slot memory অধিকাৰ নকৰে। `CachePad` x86_64 আৰু aarch64-ত 128 byte-ত align কৰা, আকাৰ পৰা directed pair-সমূহে cache line contention নকৰে। Matrix-টো `!Sync`, `split`-এ প্ৰতিটো core-ৰ বাবে unique `CoreEndpoint` আঁতৰায়; endpoint-বোৰ `Send` কিন্তু `!Sync`, যাৰ দ্বাৰা প্ৰতিটো ring-ত কেৱল এক producer thread আৰু এক consumer thread থাকে বুলি নিশ্চিতি দি।
- Intrusive MPSC inbox: `MpscInbox<T>`-এ প্ৰতিটো value-ৰ বাবে এটা `#[repr(C)]` envelope allocation কৰে, link node field zero-ত থাকে, সেয়েগৈ এক enqueue-ত কেৱল এক boxing allocation আৰু এক wait-free `swap` হয়। Enqueue-ত প্ৰথমে pending count বৃদ্ধি কৰি পিছত link publish কৰা হয়, sleep edge-ৰ recheck-ই link-অধীন element অশাৰ্ট নকৰে; consumer-পক্ষৰ `try_pop`-ই `PopRes::Busy` পালে backoff ব্যৱহাৰ কৰে, idle spin নকৰে। Producer-ই `MpscPush<'_, T>`-ৰে লিখে, inbox-খিনেই `!Sync` বুলি থাকে, single-consumer constraint পূৰণ হয়।
- Tri-state sleep edge wake-up: `CoreWakeGate<R>`-এ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` তিনিটা state-ৰে দুয়োপাৰাৰ coordination কৰে। Producer-ই প্ৰথমে message publish কৰে, `light_barrier` চলাই state পঢ়ে; কেৱল `CORE_SLEEPING -> CORE_NOTIFIED` এই সংকীৰ্ণ edge-তহে `RemoteWake` call কৰি kernel-ত প্ৰবেশ কৰা হয়। Consumer-ই `prepare_sleep`-ত প্ৰথমে sleep state-ত প্ৰৱেশ কৰে, `heavy_barrier` চলাই, পিছত queue recheck কৰে, আচলত কাম নাথাকিলহে suspend অনুমোদিত; suspend ৰ পিছত `finish_sleep` call কৰা হয়। `WakeMatrix<R>`-এ প্ৰতিটো core-ৰ বাবে এটা স্বতন্ত্ৰ cache-line-aligned gate ৰাখে, `new`-ৰে স্বতন্ত্ৰ state গঠন কৰিব পৰা যায়, `new_with_state`-ৰে executor-ৰ `CoreState` শ্ৰেণী কৰিব পাৰি।
- Remote-ত `!Send` future প্ৰক্ৰিয়া: `SpawnClient::spawn_on`-ৰ constraint হ'ল `F: AsyncFnOnce() -> T + Send + 'static` আৰু `T: Send + 'static`, closure environment আৰু output-ক cross-thread কৰিবলৈ hova লাগে, closure-ই target core-ত গঠন কৰা future-টো `!Send` হ'ব পাৰে, `Rc`, `Cell`, `RefCell` ধৰি ৰাখিব পাৰে। Target core-ই thread-ই `CoreContext`-ত প্ৰৱেশ কৰাৰ পিছত closure প্ৰক্ৰিয়া কৰে, আৰু `try_spawn_local`-ৰে future schedule কৰে; panic ধৰি লি `MeshError::TaskPanicked`-ত ৰূপান্তৰিত কৰা হয়। Result `RemoteJoinHandle<T>`-ৰে উলিয়ায়, এই handle single-value atomic slot-ত ভিত্তি কৰি, original core, তৃতীয় core, বা external executor-ত wait কৰিব পাৰি; handle drop কৰিলে কেৱল wait মুক্ত হয়, task cancel নহয়।
- Socket dispatch: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`-এ core সংখ্যা, ring ক্ষমতা, wake matrix আৰু selection policy নিৰ্ধাৰিত কৰে, `split`-এ প্ৰতিটো core-ৰ বাবে এটা `SockCorePort`, shared `Arc<CoreLoadTable>` আৰু `Arc<WakeMatrix<R>>` দিয়ে। `CoreLoadTable`-ত প্ৰতিটো core-ৰ বাবে এটা cache-line-aligned `AtomicU32` থাকে; `SelectPolicy::PowerOfTwo`-এ কেৱল দুটা relaxed read কৰি constant time-ত target বাছি লয়, `RoundRobin`-ই port-private cursor ব্যৱহাৰ কৰে, `LeastLoaded`-ই linear scan কৰে। প্ৰতিটো dispatch-ত প্ৰথমে `OwnedConnGuard::acquire`-এ target load slot reserve কৰে, ring পূৰ্ণ, cancel, বা close-ত envelope drop-ৰে automatic rollback হয়। Target core-ই `try_recv_from` বা `drain_inbox`-ৰে `AdoptedSock<S>` লয়, socket ৰাজ্জি থাকিলে load count ৰাখা হয়, guard release কৰিলে সেই core-ৰ count ১ কমি, অন্যান্য connection নাথাকিলে zero হয়।

## Module গঠন

- `src/lib.rs`: module declaration, crate root re-export, crate-level doc আৰু global lint constraint।
- `src/error.rs`: `MeshError`-ৰ প্ৰতিটো failure branch আৰু `Result<T>` alias।
- `src/spsc.rs`: `MeshSpscMatrix` আৰু প্ৰতিটো core-ৰ endpoint `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` আৰু producer handle `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` tri-state edge আৰু `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` আৰু single-value return slot।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` আৰু `SelectPolicy`।
- `examples/spawn_dispatch.rs`: remote-ত `!Send` future প্ৰক্ৰিয়া আৰু core অনুসৰি socket dispatch-ৰ complete demo।

## ব্যৱহাৰ উদাহৰণ

তলত দিয়া complete runnable example `examples/spawn_dispatch.rs`-ৰ সৈতে সংগতি ৰাখে:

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

## নক্সা প্ৰেক্ষাপট

Cross-core communication-ত দুটা সাধাৰণ approach আছে: একটো global queue ভাগ কৰা, বা প্ৰতিটো core যোৰৰ বাবে স্বতন্ত্ৰ channel গঠন কৰা। Global queue-লৈ global synchronization লাগে, core যিমানেই বেছি, contention তেমনেই গভীৰ; স্বতন্ত্ৰ channel-ই contention এটা core যোৰলৈ সীমিত কৰে, কিন্তু `core_cnt²` টা ring-ৰ slot memory আচলৰ communication volume-তকৈ বহুত বেছি হ'ব পাৰে। `hio_mesh`-এ স্বতন্ত্ৰ channel-ৰ lock-free ধৰ্ম ৰাখে, একেৰেপৰা slot allocation প্ৰথম লিখোঁটালৈ defer কৰে: fixed cost কেৱল `core_cnt²` টা ring header আৰু `core_cnt` টা wake gate, আচল cost active directed pair-সহে বাঢ়ে। Idle core যোৰে slot allocation নকৰে, cache line contention সম নকৰে।

Sleep edge-ৰ নক্সা দুয়োপাৰাৰ cost asymmetric-ৰ বাবে। Producer-ই প্ৰতিটো message-ত কেৱল এটা `light_barrier` আৰু এক state read কৰে, running বা already-notified target-ত syscall trigger নহয়; consumer-ই প্ৰতিটো suspend-ত কেৱল এটা `heavy_barrier` কৰে, আৰু sleep state-ত প্ৰৱেশ কৰাৰ পিছত queue recheck-এ lost wake-up window বন্ধ কৰি ৰাখে। কেৱল `CORE_SLEEPING -> CORE_NOTIFIED` পালে message-হে backend wake-up call কৰে, সেয়েগৈ high-throughput path user-space-ত থাকে, idle path-হে kernel cost বহে। Gate-বোৰে core অনুসৰি স্বতন্ত্ৰ cache line ভৰে, এক producer-ৰ notification-ই অকাৰ পৰা core-ৰ sleep state invalidate নকৰে।

Socket placement-ত two-choice random selection ব্যৱহাৰ কৰা হয়: প্ৰতিটোবাৰত কেৱল দুটা core-ৰ relaxed count পঢ়ি তাতৈ কম-লগতাক বাছি লয়, global lockৰ প্ৰয়োজন নাই, আৰু সকলো core-ৰ atomic snapshotৰ প্ৰয়োজন নাই। `CoreLoadTable`-ৰ counter-বোৰ স্বতন্ত্ৰ, selection result কেৱল placement hint, synchronization point নহয়; আচল correctness `OwnedConnGuard`-ই নিশ্চুত কৰে, ring পূৰ্ণ, cancel, আৰু close-ত envelope drop-ৰে প্ৰতিটোবাৰত এক exact rollback হয়। Selector state port-ৰ সৈতে local core-ত থাকে, `PowerOfTwo` আৰু `RoundRobin` constant time, `LeastLoaded` linear scan।
