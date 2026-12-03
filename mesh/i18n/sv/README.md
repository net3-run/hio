# hio_mesh

Cross-core communication layer for the hio runtime, targeting shared-memory multicore and thread-bound runtimes. It maintains a directed single-producer single-consumer channel for each core pair, an inbox per core that external producers can write to concurrently, and uses sleep edges to coordinate cross-core wakeups.

Three subsystems are provided on top of channels and inboxes: `SockDispatcher` distributes unbound sockets received on the listening side across cores by load; `SpawnHub` establishes per-core inboxes and splits them into worker and client, `SpawnClient::spawn_on` delivers a `!Send` future to a specified core for execution; `Sharded<T>` holds a `!Send` service instance on a dedicated thread for each core and provides cross-core invocation entry points. All these paths transfer ownership only and do not share task state.

## Huvudegenskaper

- Latent allokerad riktad SPSC-matris: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokerar endast `core_cnt²` stycken `CachePad<LazySpscRing<T>>`-rubriker; slotsarrayen allokeringar först vid första skrivning. Icke kommunicerande riktade par och oanvända diagonaler reserverar inget slotsminne. `CachePad` är justerad till 128 byte på x86_64 och aarch64, vilket förhindrar att grannpar konkurrerar om cache-rader. Matrisen är `!Sync`, `split` utdelar en unik `CoreEndpoint` per kärna; slutet är `Send` men `!Sync`, vilket garanterar att varje ring har exakt en producerartråd och en konsumenttråd.
- Segmented boxless MPSC inbox: `MpscInbox<T>` stores values directly via `hio_queue::MpscSeg<T>`, no allocation before the first enqueue; stable traffic reuses 64-slot blocks and keeps two spare blocks, eliminating per-message boxing. Enqueue first performs `pending_cnt.fetch_add(1, Release)` before writing the value, so the sleep-edge recheck will not miss an element being published; `try_pop` performs `fetch_sub(1, AcqRel)` after popping, backs off instead of spinning when encountering an occupied but unpublished slot, and `trim_spare` can return spare blocks. Producers write through `MpscPush<'_, T>`; the inbox itself remains `!Sync`, upholding the single-consumer constraint.
- Sleep-edge wakeup: `CoreWakeGate<R>` coordinates both sides with four states: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, and `CORE_NOTIFIED`; the state machine reuses `hio_queue::SleepGate`, closing the same Dekker edge with the executor and other hio components. The producer publishes the message first, then performs a `light_barrier` before reading the state; only the narrow edge `CORE_SLEEPING -> CORE_PENDING` triggers a `RemoteWake` call into the kernel, and `CORE_NOTIFIED` is set only after the backend acknowledges. A producer that encounters `CORE_PENDING` waits for that claim to settle and does not treat an undelivered claim as notified; if the wakeup fails, the edge reverts to `CORE_SLEEPING` and the next producer (or a caller retry) reissues the wakeup. The consumer's `prepare_sleep` first enters the sleeping state (which includes a process-wide write-buffer flush), then rechecks the queue; it is allowed to suspend only when there is genuinely no work; after the suspend returns, it calls `finish_sleep`. `WakeMatrix<R>` stores one independently cache-line-aligned gate per core; state can be created independently via `new`, or shared with the executor's `CoreState` via `new_with_state`.
- Remote execution of `!Send` futures: the bounds on `SpawnClient::spawn_on` are `F: AsyncFnOnce() -> T + Send + 'static` and `T: Send + 'static`; the closure environment and output must cross threads, while the future constructed inside the closure on the target core may be `!Send` and can hold `Rc`, `Cell`, or `RefCell`. The target core executes the closure after the thread enters `CoreContext` and schedules the future via `try_spawn_local`; panics are caught and converted to `MeshError::TaskPanicked`. The result is returned through a `RemoteJoinHandle<T>`, backed by the `hio_queue::Oneshot` lock-free single-value channel; the target core publishes the result without locking, and the handle can be awaited on the originating core, a third core, or an external executor; dropping the handle only releases the wait but does not cancel the task.
- Symmetric sharded container: `Sharded<T>` constructs a `!Send` service instance on a dedicated thread for each core; `invoke_on` / `invoke_on_all` / `map_reduce` perform cross-core invocations and aggregate results; `stop` drains tasks first, then reclaims each instance. `invoke_on` issues a single wakeup: after the task is enqueued, the shard's own root wake-up marker simultaneously marks the target Future and wakes the loop; the shard loop and the stop signal share the same lock-free wakeup slot, and when replacing an old marker only the old box is linked onto the retirement list to be freed when the slot is dropped. `start_with_arg` accepts per-core arguments; `start_with_enter` installs an enter guard after driver setup that lives until the worker thread exits, covering `init` and all subsequent invocations; `start_with_enter_tick` lets the shard executor reuse the caller's runtime timer tick.
- Socket dispatch: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixes the core count, ring capacity, wake matrix, and selection policy; `split` yields one `SockCorePort` per core, a shared `Arc<CoreLoadTable>`, and an `Arc<WakeMatrix<R>>`. `CoreLoadTable` holds one cache-line-aligned `AtomicU32` per core; `SelectPolicy::PowerOfTwo` performs only two relaxed reads and selects the target in constant time, `RoundRobin` uses a port-private cursor, and `LeastLoaded` does a linear scan; the random source is `fastrand::Rng` with the seed supplied by the caller. Each dispatch first claims the target load slot via `OwnedConnGuard::acquire`; on ring-full, cancellation, or close, the claim is automatically rolled back when the envelope is dropped. The target core retrieves an `AdoptedSock<S>` through `try_recv_from` or `drain_inbox`; the load count is held for the lifetime of the socket, and when the guard is released the core's count is decremented, returning to zero when no other connections remain.

## File layout

- `src/lib.rs`: moduldeklarationer, crate-rotomexporter, crate-dokumentation och globala lint-begränsningar.
- `src/error.rs`: `MeshError`-felgrenar och `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` och kärnslutet `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` och produktentens handtag `MpscPush`.
- `src/wake.rs`: four-state edge of `CoreWakeGate` and `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, and `RemoteJoinHandle` backed by `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` symmetric sharded container, two-phase startup, and enter-guard lifecycle.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` och `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Komplett demonstration av fjrr-exekvering av `!Send`-futures och per-kärna socket-fördelning.

## Usage and interface

Följande fullt körbart exempel motsvarar `examples/spawn_dispatch.rs`:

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

/// A worker core that receives remotely spawned work.
const SPAWN_CORE: usize = 0;

/// Number of sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Number of cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: large enough to hold every dispatched socket without rolling back on queue-full.
const RING_CAP: usize = CONN_CNT;

/// Budget of jobs and tasks per worker-thread round.
const BUDGET: usize = 32;

/// Simulated linear socket: not `Copy`, so it is moved like a real descriptor on dispatch.
struct MockUnboundSock {
  /// A unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// A wakeup handle backed by an unbounded channel.
///
/// Wakeups issued between the sleep recheck and the suspend remain in the queue, so
/// the worker thread will not block on a notification that has already occurred.
#[derive(Clone)]
struct ParkWake {
  /// Wake a suspended worker thread.
  tx: Sender<()>,
}

impl ParkWake {
  /// Create the receiver held by the worker thread and the corresponding handle.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Create a handle for a core that never suspends.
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

/// Local task wakeup marker that releases a waiting thread from suspension.
struct ThreadWake {
  /// A thread blocked in `block_on`.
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

/// Drive `fut` on the calling thread until completion.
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

/// Drain spawned jobs and local tasks for a single core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` first runs queued jobs, then under the sleep gate's full barrier
    // rechecks the inbox and local queue before allowing suspension.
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

/// Run a `!Send` future on `SPAWN_CORE` and await the result.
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
    // Two `Rc<Cell>` local variables make this future `!Send`; both are only
    // created and used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Release the suspended worker thread so its loop observes the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatch simulated sockets via power-of-two random selection and verify load release.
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

  // Core 0 acts as the acceptor: each socket is selected by the power-of-two
  // policy and moved through the target core's directed ring.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Each port drains sockets destined for its own core.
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

  // Dropping the accepted sockets releases all guards and zeroes the load table.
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

## Designbakgrund

Cross-core communication has two common approaches: sharing a single global queue, or establishing a dedicated channel for each core pair. A shared queue requires global synchronization, and contention grows with the number of cores; a dedicated channel confines contention to a single pair but the slot memory for `core_cnt²` rings can far exceed actual traffic. `hio_mesh` preserves the lock-free property of dedicated channels while deferring slot allocation to the first write: the fixed cost is only `core_cnt²` ring heads and `core_cnt` wake gates, and the variable cost grows with active directed pairs. Idle core pairs allocate no slots and generate no cache-line contention.

The sleep-edge design accounts for the asymmetric cost on the two sides. The producer performs only one `light_barrier` and one state read per message; a target in `CORE_RUNNING` or `CORE_NOTIFIED` triggers no system call. The consumer performs one `heavy_barrier` per suspend and closes the lost-wakeup window with a queue recheck after entering the sleeping state. Only a producer that claims `CORE_SLEEPING` into `CORE_PENDING` invokes the backend wakeup, and `CORE_NOTIFIED` is published only after the backend acknowledges; on failure the edge reverts to `CORE_SLEEPING` and a subsequent producer's notification reissues the wakeup. A producer that encounters an in-flight `CORE_PENDING` claim waits for it to settle before deciding, so the edge "claimed but never delivered" is never misread as notified. Gates are allocated on separate cache lines per core, so one producer's notification does not invalidate a neighbouring core's sleeping state.

Socket-placering använder sekundärt slumpval: varje läsning hämtar endast två kärnors lösa räknare och väljer den lättare, utan global lås eller atomar snapshot för alla kärnor. `CoreLoadTable`-räknarna är oberoende var för sig; valresultatet är en placeringssamtycke snarare än en synkronisationpunkt. Faktisk korrektets säkerställs av `OwnedConnGuard`, och full ring, avbrott samt stängning återsätts exakt en besättning vid kuvertets förstöring. Selektorns tillstånd stannar i porten på kärnan; `PowerOfTwo` och `RoundRobin` är konstant tid, medan `LeastLoaded` är linjär skanning.
