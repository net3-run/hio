[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

ជាន់ស្រទាប់ទំនាក់ទំនងរវាង core របស់ hio runtime ដែលមានទិសដៅទៅ shared memory multi-core និង thread-bound runtime។ វាថែរក្សា channel SPSC មានទិសដៅមួយសម្រាប់គ្រប់គូ core ថែរក្សា inbox ដែល producer ខាងក្រៅអាចសរសេរបានក្នុងពេលដូចគ្នា (concurrently) សម្រាប់គ្រប់ core ហើយប្រើ 3-state sleep edge ដើម្បីសម្របសម្រួលការ wake រវាង core។

លើមូលដ្ឋាន channel និង inbox ផ្តល់ subsystem ពីរ៖ `SockDispatcher` ចែកចាយ socket ដែលមិនទាន់ bind ដែលទទួលពី listening side ទៅ core ផ្សេងៗតាម load គ្រប់ core; `SpawnHub` បង្កើត inbox តាម core រួច split ទៅ worker និង client, `SpawnClient::spawn_on` ដាក់ `!Send` future ទៅ core ដែលកំណត់ដើម្បីអនុវត្ត។ ផ្លូវទាំងពីរព្យួរតែ ownership មិន shared task state ទេ។

## លក្ខណៈសំខាន់

- ម៉ាទ្រីស SPSC មានទិសដៅដែល lazy allocation៖ `MeshSpscMatrix::new(core_cnt, ring_cap)` ចែកចាយតែ header `core_cnt²` ទៅ `CachePad<LazySpscRing<T>>` ស្ថានទី (slot) array នឹងចែកចាយនៅពេលសរសេរដំបូងប៉ុណ្ណោះ។ គូដែលមានទិសដៅដែលមិនទាន់មានទំនាក់ទំនង និង diagonal ដែលមិនប្រើមិនចេញ slot memory ទេ។ `CachePad` align 128 bytes លើ x86_64 និង aarch64 គូដែលមានទិសដៅជិតគ្នាមិន contention cache line ទៅគ្នាទេ។ ម៉ាទ្រីសជា `!Sync`, `split` កាត់យក `CoreEndpoint` តែមួយតាម core; បញ្ចុរ `Send` ក្នុងពេល `!Sync` ធានាថា ring មួយមាន producer thread តែមួយ និង consumer thread តែមួយ។
- Inbox MPSC intrusive៖ `MpscInbox<T>` ចែកចាយ envelope មួយ `#[repr(C)]` សម្រាប់ value មួយ ខ្សែ (linked node) ស្ថិតនៅ field zero ដូច្នេះ enqueue ម្តងមាន boxing allocation ម្តង និង lock-free `swap` ម្តងប៉ុណ្ណោះ។ Enqueue បង្កើន pending count មុនរួច publish link ការ re-check តាម sleep edge មិនរំលង element ដែលកំពុង link ទេ; `try_pop` ខាង consumer ប្រើ backoff ពេលជួប `PopRes::Busy` មិន busy-spin ទេ។ Producer សរសេរតាម `MpscPush<'_, T>` inbox ខ្លួនឯងរក្សា `!Sync` រក្សា constraint ពណ៌ consumer តែមួយ។
- Wake តាម sleep edge បី state៖ `CoreWakeGate<R>` សម្របសម្រួលពាក់ព័ន្ធទាំងពីរដោយ state បី `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`។ Producer publish message មុន រួច execute `light_barrier` បន្ទាប់មក read state; តែនឹងនរ edge `CORE_SLEEPING -> CORE_NOTIFIED` ទើប call `RemoteWake` ចូល kernel។ Consumer `prepare_sleep` ចូល sleep state មុន execute `heavy_barrier` រួច re-check queue តែពេលពិតជាគ្មានការងារទេទើប permit suspend; ពេល suspend ត្រឡប់មក ហៅ `finish_sleep`។ `WakeMatrix<R>` រក្សា cache line aligned gate ដាច់ដោយឡែកមួយសម្រាប់គ្រប់ core អាចប្រើ `new` ដើម្បីបង្កើត state ដាច់ដោយឡែក ឬ `new_with_state` ដើម្បី share `CoreState` របស់ executor។
- Execute `!Send` future ពីចម្បាត់៖ កំណត់ (constraint) នៃ `SpawnClient::spawn_on` គឺ `F: AsyncFnOnce() -> T + Send + 'static` និង `T: Send + 'static` ក្នុងមើន (closure environment) និង output ត្រូវ cross thread future ដែល closure កសាងនៅក្នុង target core អាចជា `!Send` អាច hold `Rc`, `Cell`, `RefCell`។ Target core execute closure ពេល thread ចូល `CoreContext` រួច schedule future ដោយ `try_spawn_local`; panic ត្រូវ catch និង convert ទៅ `MeshError::TaskPanicked`។ Result ត្រឡប់តាម `RemoteJoinHandle<T>` handle រូបនេះ base លើ single-value atomic slot អាច wait នៅ original core ឬ third core ឬ external executor; drop handle គ្រាន់តែ unblock wait មិន cancel task ទេ។
- Socket dispatch៖ `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` កំណត់ចំនួន core, ring capacity, wake matrix និង selection policy ថេរ `split` ផ្តល់ `SockCorePort` មួយសម្រាប់គ្រប់ core, shared `Arc<CoreLoadTable>` និង `Arc<WakeMatrix<R>>`។ `CoreLoadTable` ជា cache line aligned `AtomicU32` មួយសម្រាប់គ្រប់ core; `SelectPolicy::PowerOfTwo` ធ្វើ relaxed read ត្រឹមពីរ ហើយជ្រើស target ក្នុង constant time, `RoundRobin` ប្រើ port-private cursor, `LeastLoaded` ធ្វើ linear scan។ រាល់ដំបុក (dispatch) `OwnedConnGuard::acquire` acquire target load slot មុន ពេល ring full, cancel ឬ close នឹង auto-rollback ពេល envelope destruct។ Target core ទទួល `AdoptedSock<S>` តាម `try_recv_from` ឬ `drain_inbox` ពេល socket រស់ load count រក្សាទុក ពេល guard release បន្ថយ count នៃ core នោះមួយ គ្មាន connection ផ្សេងទៀតទេនឹងសូន្យ។

## រចនាសានកម្ម module

- `src/lib.rs`: ការប្រកាស module, re-export ពី root នៃ crate, ឯកសារកម្រិត crate និង lint constraint សរុប។
- `src/error.rs`: ផ្នែក failure នីមួយៗរបស់ `MeshError` និង alias របស់ `Result<T>`។
- `src/spsc.rs`: `MeshSpscMatrix` និង `CoreEndpoint` សម្រាប់គ្រប់ core។
- `src/mpsc.rs`: `MpscInbox` និង producer handle `MpscPush`។
- `src/wake.rs`: 3-state edge របស់ `CoreWakeGate` និង `WakeMatrix`។
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` និង single-value return slot។
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` និង `SelectPolicy`។
- `examples/spawn_dispatch.rs`: ការបង្ហាញពេញលេញនៃ execute `!Send` future ពីចម្បាត់ និង socket dispatch តាម core។

## ឧទាហរណ៍ការប្រើ

ឧទាហរណ៍ពេញលេញដែលអាច execute បានខាងក្រោមត្រូវនឹង `examples/spawn_dispatch.rs`៖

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

## បរិបទនៃការរចនា

ទំនាក់ទំនងរវាង core មានវិធីធម្មតាពីរ៖ share global queue មួយ ឬបង្កើត channel ដាច់ដោយឡែកសម្រាប់គ្រប់គូ core។ Shared queue តម្រូវ global synchronization ប្រើ core ច្រើនទេ contention កាន់តែធ្ង់; channel ដាច់ដោយឡែក limitation contention គ្រាន់តែរវាងគូ core មួយ ប៉ុន្តែ slot memory នៃ `core_cnt²` rings អាចលើសពីទំនាក់ទំនងជាក់ស្តែងខ្លាំង។ `hio_mesh` រក្សា lock-free nature នៃ channel ដាច់ដោយឡែក មកកម្រាល slot allocation ទៅពេលសរសេរដំបូង: fixed cost មានតែ ring header `core_cnt²` និង wake gate `core_cnt` actual cost កើនឡើងតាម active directed pairs។ គូ core ប្រហប់ (idle) ទាំងមិន allocate slot ទាំងមិន produce cache line contention ទេ។

ការរចនា sleep edge គឺឆ្លើយតបនឹង asymmetric cost រវាងផ្នែកទាំងពីរ។ Producer ក្នុង message មួយ execute `light_barrier` ម្តង និង state read ម្តងប៉ុណ្ណោះ target កំពុង run ឬបាន notify មិន trigger system call ទេ; consumer រាល់ suspend execute `heavy_barrier` ម្តងប៉ុណ្ណោះ ហើយប្រើ queue re-check បន្ទាប់ពីចូល sleep state ដើម្បីបិទ lost wakeup window។ តែ message ដែលពិតជាខិតជាន់ `CORE_SLEEPING -> CORE_NOTIFIED` ទើប call backend wake ដូច្នេះ high-throughput path រក្សានៅ user space តែ idle path ទើប trả kernel cost។ Gate រក្សា cache line ដាច់ដោយឡែកតាម core ការ notify របស់ producer មួយមិន invalidate sleep state នៃ core ជិតគ្នាទេ។

Socket placement ប្រើ secondary random selection: រាល់ពេល read relaxed count របស់ core ត្រឹមពីរ ហើយជ្រើសនោះដែលស្រាលជាង មិនតម្រូវ global lock ទេ ក៏មិនតម្រូវ atomic snapshot នៃគ្រប់ core ទេ។ Counter នៃ `CoreLoadTable` រាល់គុណដាច់ដោយឡែក លទ្ធផលនៃការជ្រើសគ្រាន់ជា placement hint មិនមែន synchronization point ទេ; correctness ពិតប្រាកដត្រូវបានធានាដោយ `OwnedConnGuard` ring full, cancel និង close នឹង precise rollback ការ occupy ម្តងនៅពេល envelope destruct។ Selector state រក្សាពោះ port នៅ core ដើម `PowerOfTwo` និង `RoundRobin` ជា constant time `LeastLoaded` ជា linear scan។
