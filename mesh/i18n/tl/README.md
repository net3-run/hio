[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Ang layer ng komunikasyon sa pagitan ng mga core ng hio runtime, na nakatuon sa shared memory multi-core at thread-bound na runtime. Pinaninindigan nito ang isang directed single-producer single-consumer channel para sa bawat pares ng core, isang inbox para sa bawat core na maaaring sabay-sabay na sulatan ng isang external na producer, at pinagsasama-sama ang mga cross-core wakeup gamit ang isang three-state sleep edge.

Sa itaas ng mga channel at inbox, nagbibigay ito ng dalawang subsystem: ang `SockDispatcher` ay nagkakalat ng mga unbound socket na natanggap sa listening side sa bawat core batay sa load; ang `SpawnHub` ay nagtatag ng inbox bawat core at hinahati ito sa worker at client, ang `SpawnClient::spawn_on` ay nagpapadala ng `!Send` future sa isang partikular na core para isagawa. Ang parehong path ay naglilipat lamang ng ownership, at hindi nagbabahagi ng estado ng task.

## Mga Pangunahing Tampok

- Directed SPSC matrix na may lazy allocation: ang `MeshSpscMatrix::new(core_cnt, ring_cap)` ay naglalaan lamang ng `core_cnt²` na mga `CachePad<LazySpscRing<T>>` na header, ang array ng slot ay ilalaan lamang sa unang pagsusulat. Ang mga directed pair na hindi nakikipag-ugnayan at ang mga hindi ginagamit na diagonal ay hindi sumasakop sa memorya ng slot. Ang `CachePad` ay naka-align sa 128 byte sa x86_64 at aarch64, ang mga kalapit na directed pair ay hindi mag-uunahan sa mga cache line. Ang matrix ay `!Sync`, ang `split` ay naghahati ng natatanging `CoreEndpoint` bawat core; ang endpoint ay `Send` ngunit `!Sync`, na tinitiyak na ang bawat ring ay may isang producer thread at isang consumer thread lamang.
- Intrusive MPSC inbox: ang `MpscInbox<T>` ay naglalaan ng isang `#[repr(C)]` na envelope para sa bawat value, ang link na node ay nasa field na zero, kaya ang isang enqueue ay mayroon lamang isang boxed allocation at isang non-blocking `swap`. Ang enqueue ay unang nagdaragdag sa pending na count bago i-publish ang link, ang muling pagsusuri ng sleep edge ay hindi makakaligta ng mga elementong kasalukuyang nag-uugnay; ang `try_pop` sa consumer side ay gumagamit ng backoff kapag nakatagpo ng `PopRes::Busy`, at hindi nag-iikot nang walang ginagawa. Ang producer ay nagsusulat sa pamamagitan ng `MpscPush<'_, T>`, ang inbox mismo ay nananatiling `!Sync`, at ang constraint na iisang consumer ay nananatili.
- Three-state sleep edge wakeup: ang `CoreWakeGate<R>` ay nagko-coordinate sa dalawang panig gamit ang tatlong estado: `CORE_RUNNING`, `CORE_SLEEPING`, at `CORE_NOTIFIED`. Ang producer ay unang nagla-publish ng mensahe, nagsasagawa ng `light_barrier`, at pagkatapos ay nagbabasa ng estado; tanging ang manipis na edge na `CORE_SLEEPING -> CORE_NOTIFIED` ang nag-uudyok ng `RemoteWake` upang pumasok sa kernel. Ang consumer na `prepare_sleep` ay unang pumapasok sa sleeping state, nagsasagawa ng `heavy_barrier`, pagkatapos ay muling sinusuri ang queue, at tanging kapag tiyak na walang trabaho ay pinapayagang mag-suspend; pagkatapos ng pagbalik mula sa suspension, tinatawag ang `finish_sleep`. Ang `WakeMatrix<R>` ay nag-iimbak ng isang independiyenteng cache-line aligned na gate para sa bawat core, maaaring itatag ang estado nang hiwalay gamit ang `new`, o maaaring ibahagi ang `CoreState` ng executor gamit ang `new_with_state`.
- Pagsasagawa ng `!Send` future mula sa malayo: ang constraint ng `SpawnClient::spawn_on` ay `F: AsyncFnOnce() -> T + Send + 'static` at `T: Send + 'static`, ang kapaligiran at output ng closure ay kailangang dumaan sa mga thread, ang future na binuo ng closure sa loob ng target na core ay maaaring `!Send`, at maaaring mag-hold ng `Rc`, `Cell`, `RefCell`. Ang target na core ay nagsasagawa ng closure pagkatapos pumasok ang thread sa `CoreContext`, at nagso-schedule ng future gamit ang `try_spawn_local`; ang panic ay nahuli at ginagawang `MeshError::TaskPanicked`. Ang resulta ay ibabalik sa pamamagitan ng `RemoteJoinHandle<T>`, ang handle na ito ay nakabatay sa isang single-value atomic slot, maaaring hintayin sa orihinal na core, ikatlong core, o sa isang external na executor; ang pagtatapon ng handle ay nag-a-unblock lamang sa paghihintay, hindi nag-cancel sa task.
- Distribusyon ng socket: ang `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ay nagtatakda ng bilang ng core, kapasidad ng ring, wake matrix, at select policy, ang `split` ay nagbibigay ng isang `SockCorePort` bawat core, isang nakabahaging `Arc<CoreLoadTable>`, at `Arc<WakeMatrix<R>>`. Ang `CoreLoadTable` ay may isang cache-line aligned na `AtomicU32` bawat core; ang `SelectPolicy::PowerOfTwo` ay dalawang beses lamang nagsasagawa ng relaxed read at pumipili ng target sa loob ng constant time, ang `RoundRobin` ay gumagamit ng pribadong cursor ng port, ang `LeastLoaded` ay nagsasagawa ng linear scan. Ang bawat distribusyon ay unang sumasakop sa target na load slot sa pamamagitan ng `OwnedConnGuard::acquire`, kapag puno ang ring, na-cancel, o na-close, ito ay awtomatikong nagro-rollback kasama ng destruction ng envelope. Ang target na core ay nakakakuha ng `AdoptedSock<S>` sa pamamagitan ng `try_recv_from` o `drain_inbox`, ang load count ay nananatili habang buhay ang socket, pagkatapos mailabas ang guard, ang count ng core na iyon ay binabawasan ng isa, at nagiging zero kapag walang ibang connection.

## Istrakura ng Module

- `src/lib.rs`: mga deklarasyon ng module, mga crate root re-export, crate-level na dokumentasyon, at mga global lint constraint.
- `src/error.rs`: ang mga failure branch ng `MeshError` at ang `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` at ang `CoreEndpoint` bawat core.
- `src/mpsc.rs`: `MpscInbox` at ang producer handle na `MpscPush`.
- `src/wake.rs`: ang three-state edge ng `CoreWakeGate` at `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle`, at ang single-value return slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector`, at `SelectPolicy`.
- `examples/spawn_dispatch.rs`: isang buong demo ng remote execution ng `!Send` future at distribusyon ng socket bawat core.

## Mga Halimbawa ng Paggamit

Ang sumusunod na buong gumaganang halimbawa ay tumutugma sa `examples/spawn_dispatch.rs`:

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

## Background ng Disenyo

Mayroong dalawang karaniwang paraan sa komunikasyon sa pagitan ng mga core: ang pagbabahagi ng isang global queue, o ang pagtatag ng independiyenteng channel para sa bawat pares ng core. Ang shared queue ay nangangailangan ng global synchronization, at habang dumarami ang mga core, mas lumalakas ang contention; ang mga independiyenteng channel ay nililimitahan ang contention sa pagitan ng isang pares ng core, ngunit ang memorya ng slot para sa `core_cnt²` na mga ring ay maaaring mas malaki nang husto kaysa sa aktwal na dami ng komunikasyon. Pinapanatili ng `hio_mesh` ang lock-free na katangian ng mga independiyenteng channel, habang inililipat ang alokasyon ng slot sa unang pagsusulat: ang fixed cost ay binubuo lamang ng `core_cnt²` na mga ring header at `core_cnt` na mga wake gate, ang aktwal na gastos ay tumataas kasabay ng mga aktibong directed pair. Ang mga idle na pares ng core ay hindi naglalaan ng mga slot, at hindi rin nagdudulot ng cache line contention.

Ang disenyo ng sleep edge ay nakatuon sa asimetriya ng gastos sa pagitan ng dalawang panig. Ang producer ay nagsasagawa lamang ng isang `light_barrier` at isang pagbabasa ng estado sa bawat mensahe, ang mga tumatakbo o naabisuhan na target ay hindi nag-uudyok ng system call; ang consumer ay nagsasagawa lamang ng isang `heavy_barrier` sa bawat suspension, at ginagamit ang muling pagsusuri ng queue pagkatapos pumasok sa sleeping state upang takpan ang lost wakeup window. Tanging ang mga mensaheng tunay na dumaan sa `CORE_SLEEPING -> CORE_NOTIFIED` ang nag-uudyok ng backend wakeup, kaya ang high-throughput path ay nananatili sa user space, at ang idle path lamang ang nagbabayad ng kernel cost. Ang mga gate ay hiwalay na pinupunan ng cache line bawat core, ang abiso ng isang producer ay hindi magpapawalang-bisa sa sleeping state ng mga kalapit na core.

Ang paglalagay ng socket ay gumagamit ng quadratic random selection: sa bawat pagkakataon, dalawang core lamang ang binabasa ang relaxed count at pinipili ang mas magaan, hindi nangangailangan ng global lock, at hindi rin nangangailangan ng atomic snapshot ng lahat ng core. Ang mga counter ng `CoreLoadTable` ay hiwalay sa isa't isa, ang resulta ng pagpili ay isang placement hint lamang at hindi isang synchronization point; ang tunay na kawastuhan ay sinisiguro ng `OwnedConnGuard`, ang puno, na-cancel, at na-close na ring ay lahat ay eksaktong nagro-rollback ng isang occupancy sa panahon ng destruction ng envelope. Ang estado ng selector ay nananatili sa lokal na core kasama ng port, ang `PowerOfTwo` at `RoundRobin` ay nasa constant time, at ang `LeastLoaded` ay isang linear scan.
