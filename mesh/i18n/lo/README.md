[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

ຊັ້ນການສື່ສານລະຫ່່າງ core ຂອງ hio runtime, ສຳລັບ shared-memory multi-core ແລະ thread-bound runtime. ມັນດຳເນີນຮູ້ບາດແຮນ single-producer single-consumer ທີ່ມີທິດທາງສຳລັບແຕ່ລະຄູ່ core, ດຳເນີນຮູ້ບາດ inbox ສຳລັບແຕ່ລະ core ທີ່ external producer ສາມາດຂຽນໄດ້ພ້ອມກັນ, ແລະ ໃຊ້ tri-state sleep edge ເພື່ອປະສານການຕະຕັງລະຫ່່າງ core.

ປະກອບ subsystem ການແບ່ງປັນ 2 ໝາຍໃສ່ channel ແລະ inbox: `SockDispatcher` ສະເໜີ socket ທີ່ຍັງບໍ່ bind ທີ່ຮັບໄດ້ຈາກພາກ listen ແບ່ງສະເໜີຕາມ load ໄປສູ່ແຕ່ລະ core; `SpawnHub` ສ້າງ inbox ຕາມ core ແລະ ແຍກອອກເປັນ worker ແລະ client, `SpawnClient::spawn_on` ສະເໜີ `!Send` future ໄປຫາ core ທີ່ກຳນົດໃຫ້ຜັນ. ແຮງທັງ 2 ຊ້າງ ແພ່ງສະເໜີ ownership ເທົ່ານັ້ນ, ບໍ່ແບ່ງປັນ task state.

## ຂໍ້ດີຫຼັກ

- Directed SPSC matrix ທີ່ assign ແບບ lazy: `MeshSpscMatrix::new(core_cnt, ring_cap)` ສ້າງສະໜາມແຕ່ພຽງ `core_cnt²` ເດັ່ງ `CachePad<LazySpscRing<T>>`, slot array ຈະຖືກ assign ເມື່ອຂຽນຄັ້ງທຳອິດ. Directed pair ທີ່ບໍ່ມີການສື່ສານ ແລະ diagonal ທີ່ບໍ່ໄດ້ໃຊ້ ບໍ່ຍຶດສະໜາມ slot. `CachePad` ທັງ x86_64 ແລະ aarch64 ທີ່ 128 ຍຸນຫຼາຍ, directed pair ທີ່ຕິດກັນບໍ່ຈະເກີດ cache line contention. Matrix ເປັນ `!Sync`, `split` ແຍກອອກ CoreEndpoint ທີ່ມີພຽງດຽວສຳລັບແຕ່ລະ core; endpoint ເປັນ `Send` ແຕ່ `!Sync`, ກຳນົດໃຫ້ແຕ່ລະ ring ມີພຽງ producer thread ດຽວ ແລະ consumer thread ດຽວ.
- Intrusive MPSC inbox: `MpscInbox<T>` ສ້າງ envelope ຕາມ `#[repr(C)]` ສຳລັບແຕ່ລະຄ່າ, linked node ຢູ່ທີ່ field zero, ດັ່ງນັ້ນ enqueue ທີ່ແຮ່ມີ boxing allocation ດຽວ ແລະ lock-free `swap` ດຽວ. Enqueue ຈະ increment pending count ກ່ອນ ແລ້ວ publish link, recheck ຂອງ sleep edge ຈະບໍ່ຂາດ element ທີ່ກຳລັງ link; consumer ດ້ານ `try_pop` ໄປຕົກກັບ `PopRes::Busy` ຈະໃຊ້ backoff, ບໍ່ໜັກ. Producer ຂຽນຜ່ານ `MpscPush<'_, T>`, inbox ລັບມັງ `!Sync`, ເງື່ອນໄຂ single-consumer ທັງສົມ.
- Tri-state sleep edge wakeup: `CoreWakeGate<R>` ນຳ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ເປັນສາມສະຖານະ ເພື່ອປະສານທັງ 2 ດ້ານ. Producer ຈະ publish ຄ່າກ່ອນ, ຕາຍ `light_barrier` ແລ້ວອ່ານສະຖານະ; ມີພຽງ `CORE_SLEEPING -> CORE_NOTIFIED` ເຄື່ອນໄຫວທີ່ແຄບ ຈຶ່ງກຳໄພໃຫ້ `RemoteWake` ເຂົ້າ kernel. Consumer ບ້ານ `prepare_sleep` ເຂົ້າສະຖານະ sleep ກ່ອນ, ຕາຍ `heavy_barrier`, ແລ້ວ recheck queue, ມີພຽງເມື່ອບໍ່ມີວຽກຈິງຈຶ່ງອະນຸຍາດ suspend; ຫຼັງ suspend ກັບຄືນ ຈະບ້ານ `finish_sleep`. `WakeMatrix<R>` ບັນທຶກ gate ທີ່ cache-line-aligned ເປັນເອກະລັກສຳລັບແຕ່ລະ core, ໃຊ້ `new` ເພື່ອສ້າງສະຖານະເອກະລາກ, ຫຼື `new_with_state` ເພື່ອ share `CoreState` ຂອງ executor.
- Remote execution ຂອງ `!Send` future: ເງື່ອນໄຂຂອງ `SpawnClient::spawn_on` ແມ່ນ `F: AsyncFnOnce() -> T + Send + 'static` ແລະ `T: Send + 'static`, ຊ່ວງ closure ແລະ output ຕ້ອງຜ່ານ thread, future ທີ່ closure ສ້າງໃນ target core ແມ່ນ `!Send` ໄດ້, ສາມາດຮັກສາ `Rc`, `Cell`, `RefCell`. Target core ຈະຜັນ closure ຫຼັງ thread ເຂົ້າ `CoreContext`, ແລະ ໃຊ້ `try_spawn_local` ເພື່ອ schedule future; panic ຖືກ catch ແລະ ປ່ຽນເປັນ `MeshError::TaskPanicked`. ຜົນລັບຜ່ານ `RemoteJoinHandle<T>` ກັບຄືນ, handle ນີ້ແນ່ນຍາດຽວ atomic slot, ສາມາດ wait ຢູ່ core ບ້ານ, core ດາວ, ຫຼື external executor; ທອນ handle ກໍ່ພຽງແຕ່ປ່ຽນ wait, ບໍ່ cancel task.
- Socket dispatch: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ກຳນົດຈຳນວນ core, ring capacity, wake matrix ແລະ selection policy, `split` ໃຫ້ແຕ່ລະ core ມີ `SockCorePort` ເອກະລັກ, ສູນແບ່ງປັນ `Arc<CoreLoadTable>` ແລະ `Arc<WakeMatrix<R>>`. `CoreLoadTable` ມີ cache-line-aligned `AtomicU32` ເປັນເອກະລັກສຳລັບແຕ່ລະ core; `SelectPolicy::PowerOfTwo` ອ່ານ 2 ຄັ້ງແບບ relaxed ແລະ ເລືອກ target ໃນ constant time, `RoundRobin` ໃຊ້ cursor ເປັນເອກະລັກຂອງ port, `LeastLoaded` ສະກັກ linear. ແຕ່ລະຄັ້ງ dispatch ຈະໃຊ້ `OwnedConnGuard::acquire` ລ່ອຍ target load slot ກ່ອນ, ເມື່ອ ring ພຽກ, cancel ຫຼື close ຈະ auto rollback ພ້ອມ envelope ທອນ. Target core ໃຊ້ `try_recv_from` ຫຼື `drain_inbox` ເພື່ອໄດ້ `AdoptedSock<S>`, load count ຖືກຮັກສາໄວ້ຕາມການຢູ່ກິດຂອງ socket, ເມື່ອ guard ຕອນ ຈະຫຼຸດ count ຂອງ core ດ້ານ 1, ຖ້າບໍ່ມີ connection ອື່ນ ຈະກັບສູນ 0.

## ໂຄງສ້າງ module

- `src/lib.rs`: ຄຳແຈ້ງ module, crate root re-exports, crate-level documentation ແລະ global lint constraints.
- `src/error.rs`: ແຕ່ລະ failure variant ຂອງ `MeshError` ແລະ `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` ແລະ per-core endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ແລະ producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` tri-state edges ແລະ `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ແລະ single-value return slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ແລະ `SelectPolicy`.
- `examples/spawn_dispatch.rs`: ຕົວຢ່າງຄົບຖ້ວນຂອງ remote execution `!Send` future ແລະ per-core socket dispatch.

## ຕົວຢ່າງການໃຊ້

ຕົວຢ່າງຄົບຖ້ວນທີ່ສາມາດ run ໄດ້ດັ່ງນີ້ ແທັງກັບ `examples/spawn_dispatch.rs`:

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

## ນຳພາກາລະບໍ່

ການສື່ສານລະຫ່່າງ core ມີ 2 ວິທີທີ່ໃຊ້ກັນລະ: ສູນແບ່ງປັນ global queue ດຽວ, ຫຼື ສ້າງ channel ເອກະລາກສຳລັບແຕ່ລະຄູ່ core. Shared queue ຕ້ອງການ global synchronization, core ຫຼາຍເທົ່າໃດ contention ກໍ່ໜັກເທົ່ານັ້ນ; independent channels ກຳນົດ contention ໃນກາງ core ທີ່ເປັນຄູ່, ແຕ່ `core_cnt²` ring slot memory ອາດຫຼາຍກວ່າການສື່ສານຈິງຫຼາຍ. `hio_mesh` ຮັກສາ lock-free property ຂອງ independent channels, ແລ້ວປ່ຽນ slot allocation ໄປຢູ່ເມື່ອຂຽນຄັ້ງທຳອິດ: fixed cost ມີພຽງ `core_cnt²` ring headers ແລະ `core_cnt` wake gates, actual cost ເຕີບຕາມ active directed pairs. Idle core pairs ບໍ່ສ້າງ slot ແລະ ບໍ່ເກີດ cache line contention.

ນຳພາ tri-state sleep edge ຕາຍ cost ທີ່ບໍ່ເທົ່າກັນທັງ 2 ດ້ານ. Producer ຕາຍ `light_barrier` ດຽວ ແລະ ອ່ານສະຖານະດຽວ ຕໍ່ແຕ່ລະຄ່າ, target ທີ່ກຳລັງ run ຫຼື ຖືກ notify ແລ້ວ ບໍ່ເກີດ system call; consumer ຕາຍ `heavy_barrier` ດຽວ ຕໍ່ແຕ່ລະ suspend, ແລະ queue recheck ຫຼັງເຂົ້າສະຖານະ sleep ເພື່ອປິດ lost wakeup window. ມີພຽງຄ່າທີ່ຜ່ານ `CORE_SLEEPING -> CORE_NOTIFIED` ຈິ່ງກຳໄພ backend wake, ດັ່ງນັ້ນ high-throughput path ຢູ່ໃນ userspace, ແລະ idle path ຊຳໃຈ kernel cost. Gate ຂຶ້ນກັບ cache line ເປັນເອກະລັກຕາມ core, notification ຈາກ producer ດຽວ ບໍ່ໃຫ້ core ຕິດກັນໂພຍ sleep state.

Socket placement ໃຊ້ secondary random selection: ແຕ່ລະຄັ້ງອ່ານແຕ່ relaxed count ຂອງ 2 core ແລະ ເລືອກອັນທີ່ເຊັດ, ບໍ່ຕ້ອງການ global lock, ບໍ່ຕ້ອງການ atomic snapshot ຂອງທຸກ core. `CoreLoadTable` counters ແຕ່ລະອັນເອກະລັກ, ຜົນການເລືອກແມ່ນ placement hint ແທ້ ບໍ່ແມ່ນ sync point; ຄວາມຖືກຕ້ອງຈິງ ຖືກກຳໄພໂດຍ `OwnedConnGuard`, ring ພຽກ, cancel ແລະ close ຈະ rollback ຄວາມໃຊ້ງານ 1 ຄັ້ງ ຢ່າງຖືກຕ້ອງ ເມື່ອ envelope ທອນ. Selector state ຢູ່ກັບ port ໃນ core ເຮົາ, `PowerOfTwo` ແລະ `RoundRobin` ເປັນ constant time, `LeastLoaded` ເປັນ linear scan.
