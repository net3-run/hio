# hio_mesh

ជានិរតីទំនាក់ទំនងរវាង core នៅក្នុង hio runtime ដែលរចនាសម្រាប់ shared-memory ច្រើន core និង thread-bound runtime។ វាបង្កើត channel ទិសតែមួយ single-producer single-consumer មួយសម្រាប់គ្រប់គូ core រក្សា inbox ដែល external producer អាច concurrent write បានសម្រាប់គ្រប់ core ហើយប្រើ sleep edge ដើម្បី coordinate cross-core wake-up។

លើ channel និង inbox ផ្តល់ subsystem បី៖ `SockDispatcher` បែងចែក unbound socket ដែលទទួលបាននៅ listen side ទៅគ្រប់ core តាម load ។ `SpawnHub` បង្កើត inbox តាម core ហើយបំបែកជា worker និង client ។ `SpawnClient::spawn_on` ដឹកជញ្ជូន `!Send` future ទៅ core កំណត់ដើម្បី execute ។ `Sharded<T>` រក្សា `!Send` service instance មួយនៅ dedicated thread សម្រាប់គ្រប់ core ហើយផ្តល់ cross-core invocation entry ។ ផ្លូវទាំងនេះគ្រាន់តែ transfer ownership មិន share task state ទេ។

## លក្ខណៈសំខាន់

- ម៉ាទ្រីស SPSC មានទិសដៅដែល lazy allocation៖ `MeshSpscMatrix::new(core_cnt, ring_cap)` ចែកចាយតែ header `core_cnt²` ទៅ `CachePad<LazySpscRing<T>>` ស្ថានទី (slot) array នឹងចែកចាយនៅពេលសរសេរដំបូងប៉ុណ្ណោះ។ គូដែលមានទិសដៅដែលមិនទាន់មានទំនាក់ទំនង និង diagonal ដែលមិនប្រើមិនចេញ slot memory ទេ។ `CachePad` align 128 bytes លើ x86_64 និង aarch64 គូដែលមានទិសដៅជិតគ្នាមិន contention cache line ទៅគ្នាទេ។ ម៉ាទ្រីសជា `!Sync`, `split` កាត់យក `CoreEndpoint` តែមួយតាម core; បញ្ចុរ `Send` ក្នុងពេល `!Sync` ធានាថា ring មួយមាន producer thread តែមួយ និង consumer thread តែមួយ។
- Segmented unboxed MPSC inbox៖ `MpscInbox<T>` រក្សាតម្លៃផ្ទាល់តាមរយៈ `hio_queue::MpscSeg<T>` មិន allocate មុន enqueue ដំបូង លំហូរថេរ reuse ជា block 64 槽 និងរក្សា spare block 2 បន្ទាប មិន box ជ្រុង message ទៀតទេ។ enqueue ធ្វើ `pending_cnt.fetch_add(1, Release)` មុនសរសេរតម្លៃ ។ sleep edge recheck នឹងមិនបំពាន element ដែលកំពុង publish ទេ។ `try_pop` បន្ទាប់ពី pop ធ្វើ `fetch_sub(1, AcqRel)` ពេលប្រទះ placeholder ដែលមិនទាន់ publish ត្រូវ back off មិន busy-spin ។ `trim_spare` អាច return spare block ។ producer សរសេរតាមរយៈ `MpscPush<'_, T>` ។ inbox ខ្លួនឯងរក្សា `!Sync` ។ single-consumer constraint លក់ឥរិយាបថ។
- Sleep-edge wake-up៖ `CoreWakeGate<R>` coordinate រវាង 2 ផ្នែកដោយប្រើ state 4 គឺ `CORE_RUNNING` `CORE_SLEEPING` `CORE_PENDING` `CORE_NOTIFIED` ។ state machine reuse `hio_queue::SleepGate` ។ close តាម Dekker edge តែមួយជាមួយ executor និង hio component ផ្សេង។ producer ដំបូង publish message ។ បន្ទាប់ពី `light_barrier` ទើយ read state ។ តែ edge រាវ `CORE_SLEEPING -> CORE_PENDING` ទើប invoke `RemoteWake` ចូល kernel ។ backend accept ទើយ set `CORE_NOTIFIED` ។ producer ដែល hit `CORE_PENDING` ត្រូវ wait ព្រោះ claim នេះត្រូវ settle មុន មិនមែន treat claim ដែលមិនទាន់ deliver ថាជា notified ទេ។ wake-up បរាជ័យ edge ត្រូវ roll back ទៅ `CORE_SLEEPING` ។ producer បន្ទាប់ (ឬ caller retry) នឹង initiate wake-up ម្តងទៀត។ consumer `prepare_sleep` ដំបូង enter sleep state (operational នេះ auto-flush process-wide write buffer) ។ បន្ទាប់ recheck queue ។ តែពិតជា idle ទើប allow suspend ។ បន្ទាប់ពី suspend return ឲ្យ `finish_sleep` ។ `WakeMatrix<R>` រក្សា cache-line-aligned gate ដាច់ដោយឡែកសម្រាប់គ្រប់ core ។ អាច build state ដាច់ដោយឡែកតាម `new` ឬ share executor របស់ `CoreState` តាម `new_with_state` ។
- Remote execute `!Send` future៖ constraint របស់ `SpawnClient::spawn_on` គឺ `F: AsyncFnOnce() -> T + Send + 'static` និង `T: Send + 'static` ។ closure environment និង output ត្រូវ cross-thread ។ future ដែល closure build នៅ target core អាចជា `!Send` អាច hold `Rc` `Cell` `RefCell` ។ target core execute closure បន្ទាប់ពី thread enter `CoreContext` ។ schedule future តាមរយៈ `try_spawn_local` ។ panic ត្រូវ catch និង convert ជា `MeshError::TaskPanicked` ។ result ត្រូវ return តាមរយៈ `RemoteJoinHandle<T>` ។ handle នេះ base នៅលើ `hio_queue::Oneshot` lock-free single-value channel ។ target core publish result ដោយ lock-free ។ អាច wait នៅ original core ទី 3 core ឬ external executor ។ drop handle គ្រាន់តែ release wait មិន cancel task ទេ។
- Symmetric sharded container៖ `Sharded<T>` construct `!Send` service instance មួយនៅ dedicated thread សម្រាប់គ្រប់ core ។ `invoke_on` / `invoke_on_all` / `map_reduce` cross-core invoke ហើយ aggregate result ។ `stop` ដំបូង drain task ទាំងអស់ បន្ទាប់មក reclaim មួយៗ។ `invoke_on` ផ្តល់ wake-up តែម្តង៖ បន្ទាប់ពី task enqueue ។ root waker របស់ shard ខ្លួនឯង simultaneously mark target Future និង wake loop ។ shard loop និង stop signal រួម lock-free wake slot តែមួយ ។ ពេល replace រួម waker ចាស់ គ្រាន់តែ link រួម box ចាស់ ទៅ retire linked list ។ wait រហូតដល់ slot destruct ទើយ release ។ `start_with_arg` 接受 per-core argument ។ `start_with_enter` បន្ទាប់ពី establish driver  install enter guard ដែល live ជាមួយ worker thread រហូតដល់ exit ។ cover `init` និង invoke ទាំងអស់។ `start_with_enter_tick` ឲ្យ shard executor ប្រើ caller runtime របស់ caller ជា timer tick ។
- Socket dispatch៖ `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` 固定 core count ។ ring capacity ។ wake matrix ។ ការជ្រើស policy ។ `split` ផ្តល់ `SockCorePort` មួយសម្រាប់គ្រប់ core ។ shared `Arc<CoreLoadTable>` ។ ហើយ `Arc<WakeMatrix<R>>` ។ `CoreLoadTable` គឺ cache-line-aligned `AtomicU32` មួយសម្រាប់គ្រប់ core ។ `SelectPolicy::PowerOfTwo` គ្រាន់តែ 2 relaxed reads ហើយ select target នៅ constant time ។ `RoundRobin` ប្រើ port-private cursor ។ `LeastLoaded` linear scan ។ random source គឺ `fastrand::Rng` ។ seed ឲ្យដោយ caller ។ ព្រួត dispatch រាល់ដង `OwnedConnGuard::acquire` ដំបូង ប្រើ target load slot ។ ពេល ring full ឬ cancel ឬ close ត្រូវ auto-rollback នៅពេល envelope destruct ។ target core ទទួល `AdoptedSock<S>` តាម `try_recv_from` ឬ `drain_inbox` ។ ពេល socket alive ។ load counter ត្រូវ hold ។ guard release ។ counter នៃ core នោះត្រូវ subtract 1 ។ មិនមាន connection ផ្សេងទៀត ត្រូវ zero ។

## ការរៀបចំ file

- `src/lib.rs`: ការប្រកាស module, re-export ពី root នៃ crate, ឯកសារកម្រិត crate និង lint constraint សរុប។
- `src/error.rs`: ផ្នែក failure នីមួយៗរបស់ `MeshError` និង alias របស់ `Result<T>`។
- `src/spsc.rs`: `MeshSpscMatrix` និង `CoreEndpoint` សម្រាប់គ្រប់ core។
- `src/mpsc.rs`: `MpscInbox` និង producer handle `MpscPush`។
- `src/wake.rs`៖ `CoreWakeGate` 4-state edge និង `WakeMatrix` ។
- `src/spawn.rs`៖ `SpawnHub` ។ `SpawnClient` ។ `SpawnWorker` ។ និង `RemoteJoinHandle` ដែល base នៅលើ `hio_queue::Oneshot` ។
- `src/sharded.rs`៖ `Sharded<T>` symmetric sharded container ។ 2-phase startup ។ និង enter guard របស់ lifecycle ។
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` និង `SelectPolicy`។
- `examples/spawn_dispatch.rs`: ការបង្ហាញពេញលេញនៃ execute `!Send` future ពីចម្បាត់ និង socket dispatch តាម core។

## ការប្រើ និង interface

ឧទាហរណ៍ពេញលេញដែលអាច execute បានខាងក្រោមត្រូវនឹង `examples/spawn_dispatch.rs`៖

```rust
//! ដំណើរការ `!Send` future នៅ worker core ហើយ dispatch socket រវាង core នីមួយៗនៅ mesh ។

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

/// ទទួល worker core ដែល spawn ពី remote ។
const SPAWN_CORE: usize = 0;

/// ចំនួន socket ដែលផ្តល់ទៅ dispatcher ។
const CONN_CNT: usize = 16;

/// ចំនួន core ដែល dispatcher cover ។
const CORE_CNT: usize = 3;

/// អតិថិជន ring៖ អាច accommodate socket រាល់ផ្នែក មិន rollback ព្រោះ queue full ទេ។
const RING_CAP: usize = CONN_CNT;

/// ថវិកា job និង task ដែល worker thread ដំណើរការក្នុង រាវ 1 ។
const BUDGET: usize = 32;

/// Simulate linear socket៖ មិន `Copy` ដូច្នេះពេល dispatch ត្រូវ move ដូច real descriptor ។
struct MockUnboundSock {
  /// Unique identifier ជំនួស file descriptor ។
  fd_id: usize,
}

/// Peer address ដែល deterministic ពី socket identifier ។
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle ដែល support ដោយ unbounded channel ។
///
/// ការ wake-up ដែល emit នៅរវាង sleep recheck និង suspend នឹង remain នៅក្នុង queue ដូច្នេះ
/// worker thread នឹងមិន block នៅលើ notification ដែលបាន happen រួចហើយទេ។
#[derive(Clone)]
struct ParkWake {
  /// ដំណើរការ worker thread ដែល suspended រួចហើយ។
  tx: Sender<()>,
}

impl ParkWake {
  /// Create receiver ដែល worker thread hold រួមទាំង handle ដែលត្រូវគ្នា។
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Create handle សម្រាប់ core ដែលមិន suspend ឡើយ។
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

/// Local task waker ដើម្បី release waiting thread ពី suspend ។
struct ThreadWake {
  /// Thread ដែល block នៅ `block_on` ។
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

/// Drive `fut` រហូតដល់ complete នៅ caller thread ។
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

/// Drain spawned job និង local task សម្រាប់ core តែមួយ រហូតដល់ `stop` ត្រូវ set ។
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ដំបូង execute queued job បន្ទាប់ recheck inbox និង local queue ក្រោម full barrier នៃ sleep gate
    // ហើយទើយ allow suspend ។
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

/// ដំណើរការ `!Send` future នៅ `SPAWN_CORE` ហើយ wait result ។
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
    // 2 `Rc<Cell>` local variable ធ្វើឲ្យ future នេះជា `!Send` ទាំងពីរត្រូវ create និង use តែនៅ
    // worker core មិនមែននៅ caller thread ទេ។
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Release suspended worker thread ឲ្យ loop របស់វា observe stop flag ។
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatch simulate socket ដោយ power-of-two random selection ហើយ check load release ។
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

  // Core 0 ជា acceptor៖ រាល់ socket ត្រូវ select ដោយ power-of-two random
  // policy ហើយ move តាម directed ring នៃ target core ។
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // រាល់ port drain socket ដែលផ្ញើទៅ core របស់ខ្លួន ។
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

  // Drop adopted socket release រាល់ guard ហើយ load table ត្រូវ zero ។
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

ការទំនាក់ទំនងរវាង core មានវិធីឆ្លងរាល់ 2 របៀប៖ share global queue តែមួយ ឬ build ឯករាជ្យ channel សម្រាប់គ្រប់គូ core ។ global queue ត្រូវ global synchronization ។ ច្រើន core ច្រើន ការ contend ធ្ងាប់ជាង ។ ឯករាជ្យ channel កំណត់ contention ក្នុង 1 គូ core ប៉ុន្តែ slot memory នៃ `core_cnt²` ring អាច over-provision ជាង actual communication volume បាន។ `hio_mesh` រក្សា lock-free របស់ឯករាជ្យ channel ម៉ាស៊ីន ព្រមទាំង defer slot allocation ដល់ first write ។ fixed cost គ្រាន់តែ `core_cnt²` ring header និង `core_cnt` wake gate ។ actual cost កើនតាម active directed pairs ។ idle core pair មិន allocate slot ទេ ហើយមិន produce cache line contention ទេ។

sleep-edge រចនាសម្រាប់ cost asymmetry រវាង 2 ផ្នែក ។ producer នៅ រាល់ message តែ 1 `light_barrier` និង 1 state read ប៉ុណ្ណោះ។ target `CORE_RUNNING` ឬ `CORE_NOTIFIED` មិន trigger system call ទេ។ consumer នៅ រាល់ suspend តែ 1 `heavy_barrier` ប៉ុណ្ណោះ ហើយ recheck queue បន្ទាប់ពី enter sleep state ដើម្បី close lost-wake window ។ តែ producer ដែល claim ពី `CORE_SLEEPING` ទៅ `CORE_PENDING` ទើប invoke backend wake ។ backend accept ទើយ publish `CORE_NOTIFIED` ។ fail ទើយ roll back ទៅ `CORE_SLEEPING` ។ notification ពី producer បន្ទាប់ នឹង re-initiate wake-up នេះ ។ producer ដែល hit `CORE_PENDING` in-flight claim ត្រូវ wait រហូតដល់ settle ទើយ decide ដូច្នេះមិនមាន edge "claimed but never delivered" ដែលត្រូវ treat ជា notified ទេ។ gate មួយមួយ ត្រូវ fill cache line ដាច់ដោយឡែក per core ។ notification ពី producer មួយ មិន invalidate sleep state នៃ adjacent core ទេ។

Socket placement ប្រើ secondary random selection: រាល់ពេល read relaxed count របស់ core ត្រឹមពីរ ហើយជ្រើសនោះដែលស្រាលជាង មិនតម្រូវ global lock ទេ ក៏មិនតម្រូវ atomic snapshot នៃគ្រប់ core ទេ។ Counter នៃ `CoreLoadTable` រាល់គុណដាច់ដោយឡែក លទ្ធផលនៃការជ្រើសគ្រាន់ជា placement hint មិនមែន synchronization point ទេ; correctness ពិតប្រាកដត្រូវបានធានាដោយ `OwnedConnGuard` ring full, cancel និង close នឹង precise rollback ការ occupy ម្តងនៅពេល envelope destruct។ Selector state រក្សាពោះ port នៅ core ដើម `PowerOfTwo` និង `RoundRobin` ជា constant time `LeastLoaded` ជា linear scan។
