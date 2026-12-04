# hio_mesh

Ang cross-core communication layer ng hio runtime, nakatuon sa shared-memory multi-core at thread-bound na runtimes. Inilaan nito ang isang directed single-producer single-consumer channel para sa bawat pares ng core, inilaan ang isang inbox para sa bawat core na maaaring magsulat nang sabay-sabay ng mga external producer, at ginagamit ang sleep edges upang i-coordinate ang cross-core na pagkabangon.

Sa itaas ng mga channel at inbox, nag-aalok ng tatlong subsystem: ang `SockDispatcher` ay nag-i-distribute ng mga unbound socket na natanggap sa listening side patungo sa bawat core ayon sa load; ang `SpawnHub` ay nagbuo ng inbox bawat core at hinahati sa worker at client, ang `SpawnClient::spawn_on` ay nagpapadala ng `!Send` future patungo sa tinukoy na core upang gagawin; ang `Sharded<T>` ay nagpapanatili ng isang `!Send` service instance sa dedikadong thread para sa bawat core, at nagbibigay ng cross-core call entry point. Lahat ng mga pathway na ito ay nagpapasa lamang ng ownership, hindi nahahati ang task state.

## Mga Pangunahing Tampok

- Directed SPSC matrix na may lazy allocation: ang `MeshSpscMatrix::new(core_cnt, ring_cap)` ay naglalaan lamang ng `core_cnt²` na mga `CachePad<LazySpscRing<T>>` na header, ang array ng slot ay ilalaan lamang sa unang pagsusulat. Ang mga directed pair na hindi nakikipag-ugnayan at ang mga hindi ginagamit na diagonal ay hindi sumasakop sa memorya ng slot. Ang `CachePad` ay naka-align sa 128 byte sa x86_64 at aarch64, ang mga kalapit na directed pair ay hindi mag-uunahan sa mga cache line. Ang matrix ay `!Sync`, ang `split` ay naghahati ng natatanging `CoreEndpoint` bawat core; ang endpoint ay `Send` ngunit `!Sync`, na tinitiyak na ang bawat ring ay may isang producer thread at isang consumer thread lamang.
- Segmented na unboxed MPSC inbox: ang `MpscInbox<T>` ay direktang iniimbak ang mga value gamit ang `hio_queue::MpscSeg<T>`, walang allocation bago ang unang enqueue, ang stable na traffic ay inuulit ang 64-slot blocks at pinangalagaan ang dalawang spare blocks, hindi na ginagawa ang boxing ng bawat message. Ang enqueue ay muna ang `pending_cnt.fetch_add(1, Release)` bago isulat ang value, ang re-check ng sleep edge ay hindi mawawala ang mga element na ipinopubliko; ang `try_pop` pagkatapos kunin ay `fetch_sub(1, AcqRel)`, kapag nakasumpak sa occupied pero hindi pa published na element ay magpapaabang (backoff) sa halip na mag-spin, ang `trim_spare` ay maaaring ibalik ang spare blocks. Ang mga producer ay nagsusulat gamit ang `MpscPush<'_, T>`, ang inbox mismo ay mananatiling `!Sync`, at nananatili ang single-consumer constraint.
- Pagkabangon gamit ang sleep edge: ang `CoreWakeGate<R>` ay nag-co-coordinate ng magkabilang panig gamit ang apat na estado: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; ang state machine ay inuulit gamit ang `hio_queue::SleepGate`, pinupupasan ang parehong Dekker edge ng executor at ibang hio component. Ang producer ay muna ang ipapabalot ang message, ginagawa ang `light_barrier` bago magbasa ng estado; lamang ang malapit na edge mula `CORE_SLEEPING -> CORE_PENDING` ang tumatawag sa `RemoteWake` upang pumasok sa kernel, pagkatanggap ng backend ay itinatak sa `CORE_NOTIFIED`. Ang producer na dumating sa `CORE_PENDING` ay maghihintay na tumaas ang claim, hindi gagawing notified ang hindi pa delibredong claim; pagkabigo ng pagkabangon ay ibinabalik ang edge sa `CORE_SLEEPING`, ang susunod na producer (o retry ng caller) ay mag-uulit ng pagkabangon. Ang `prepare_sleep` ng consumer ay muna pumasok sa sleep state (ang operasyong ito ay may buong-process na write buffer flush), bago re-check ang queue, lamang kung tunay na walang trabaho ay payagan ang suspend; pagkatapos ang suspend na bumalik, tumawag sa `finish_sleep`. Ang `WakeMatrix<R>` ay may isang independent na cache-line-aligned gate bawat core, maaaring mag-build gamit ang `new`, o mag-share ng `CoreState` ng executor gamit ang `new_with_state`.
- Remote na pag-execute ng `!Send` future: ang constraint ng `SpawnClient::spawn_on` ay `F: AsyncFnOnce() -> T + Send + 'static` at `T: Send + 'static`; ang closure environment at output ay kailangang makapag-cross ng thread, ang future na binubuo ng closure sa loob ng target core ay maaaring `!Send`, maaaring maghawak ng `Rc`, `Cell`, `RefCell`. Ang target core ay nag-e-execute ng closure pagkatapos pumasok ang thread sa `CoreContext`, at ginagamit ang `try_spawn_local` upang i-schedule ang future; ang panic ay naaagapan at kinakalip sa `MeshError::TaskPanicked`. Ang result ay naibubalik gamit ang `RemoteJoinHandle<T>`, ang handle na ito ay batay sa `hio_queue::Oneshot` na lock-free single-value channel; ang target core ay nagpapabalot ng result nang walang lock, maaaring hintayin sa orihinal na core, ikatlong core, o external executor; ang pagpapalag ng handle ay nagpapalaya lamang ng wait, hindi nag-cancel ng task.
- Symmetric na sharded container: ang `Sharded<T>` ay nagbuo ng `!Send` service instance sa dedikadong thread para sa bawat core; ang `invoke_on` / `invoke_on_all` / `map_reduce` ay cross-core na tawag at pagsasama ng mga result; ang `stop` ay muna ang pag-drain ng mga task bago isa-isa na ibalik. Ang `invoke_on` ay isang beses lamang ang pagpapadala ng wake: pagkatapos ang task ay enqueued, ang sariling root waker ng shard ay sabay na pinang-mumark ang target na Future at ginalaw ang loop; ang shard loop at stop signal ay may iisang lock-free wakeup slot; kapag pinapalit ang lumang waker ay nakaka-attach lang ang lumang box sa retirement linked list, pinapalayas pagkatapos na madrop ang slot. Ang `start_with_arg` ay tumatanggap ng bawat-core parameter; ang `start_with_enter` ay nag-i-install ng entry guard na nabubuhay kasama ang worker thread mula sa pagtatag ng driver hanggang pag-alis, sumasaklaw sa `init` at lahat ng tawag; ang `start_with_enter_tick` ay nagpapayag na sundan ng shard executor ang timer tick ng runtime ng caller.
- Socket dispatch: ang `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ay nagtatakda ng core count, ring capacity, wakeup matrix at selection policy; ang `split` ay nagbibigay ng isang `SockCorePort` bawat core, shared na `Arc<CoreLoadTable>` at `Arc<WakeMatrix<R>>`. Ang `CoreLoadTable` ay may isang cache-line-aligned na `AtomicU32` bawat core; ang `SelectPolicy::PowerOfTwo` ay dalawang relaxed reads lamang at pinipili ang target sa constant time; ang `RoundRobin` ay gumagamit ng port-private cursor; ang `LeastLoaded` ay linear scan; ang random source ay `fastrand::Rng`, ang seed ay ibinigay ng caller. Sa bawat dispatch, muna ang `OwnedConnGuard::acquire` ang tumatanong ng target load slot; kapag puno ang ring, cancelled, o closed ay awtomatikong naa-rollback kasama ang pag-drop ng envelope. Ang target core ay nakakakuha ng `AdoptedSock<S>` gamit ang `try_recv_from` o `drain_inbox`; habang nabubuhay ang socket ay nananatili ang load count; pagkatapos na relansahan ng guard ay bumaba ng isang ang count ng core, bumubalik sa zero kapag wala na ibang connection.

## File layout

- `src/lib.rs`: mga deklarasyon ng module, mga crate root re-export, crate-level na dokumentasyon, at mga global lint constraint.
- `src/error.rs`: ang mga failure branch ng `MeshError` at ang `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` at ang `CoreEndpoint` bawat core.
- `src/mpsc.rs`: `MpscInbox` at ang producer handle na `MpscPush`.
- `src/wake.rs`: Apat-estado na edge ng `CoreWakeGate` at `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` at ang `RemoteJoinHandle` na batay sa `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` symmetric na sharded container, two-phase na pagsisimula at entry guard lifecycle.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector`, at `SelectPolicy`.
- `examples/spawn_dispatch.rs`: isang buong demo ng remote execution ng `!Send` future at distribusyon ng socket bawat core.

## Paggamit at interface

Ang sumusunod na buong gumaganang halimbawa ay tumutugma sa `examples/spawn_dispatch.rs`:

```rust
//! I-execute ang `!Send` future sa isang working core, at i-distribute ang mga socket sa bawat core ng mesh.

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

/// Tanggapin ang remote na na-derive na working core.
const SPAWN_CORE: usize = 0;

/// Bilang ng sockets na ipinapaabot sa dispatcher.
const CONN_CNT: usize = 16;

/// Bilang ng core na saklaw ng dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: ang bawat na-dispatch na socket ay ma-akomod, walang rollback dahil sa queue full.
const RING_CAP: usize = CONN_CNT;

/// Budget ng jobs at tasks na tinatanggap ng worker thread bawat round.
const BUDGET: usize = 32;

/// Simula ng linear na socket: hindi `Copy`, kaya sa pag-dispatch ay ginagalaw tulad ng tunay na descriptor.
struct MockUnboundSock {
  /// Unique identifier na kapalit ng file descriptor.
  fd_id: usize,
}

/// Deterministic na peer address na galing sa socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wakeup handle na supported ng unbounded channel.
///
/// Ang wakeup na naipadala sa pagitan ng sleep re-check at suspend ay mananatili sa queue, kaya
/// hindi mag-block ang worker thread sa na-occurring na notification.
#[derive(Clone)]
struct ParkWake {
  /// Galawin ang naka-suspend na worker thread.
  tx: Sender<()>,
}

impl ParkWake {
  /// Mag-create ng receiving end at corresponding handle na hawak ng worker thread.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Mag-create ng handle para sa core na laging hindi naka-suspend.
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

/// Local task waker na nagpapalaya ng naka-suspend na wait thread.
struct ThreadWake {
  /// Thread na naka-block sa `block_on`.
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

/// I-drive ang `fut` sa calling thread hanggang kumpleto.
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

/// Drain ang spawned jobs at local tasks para sa isang core, hanggang sa `stop` ay na-set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // Ang `run_step` ay muna ang queued jobs, bago sa full barrier ng sleep gate
    // re-check ang inbox at local queue, bago payuhan ang suspend.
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

/// I-execute ang `!Send` future sa `SPAWN_CORE` at hintaying ang result.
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
    // Dalawang `Rc<Cell>` local variable ang ginagawa ang future na `!Send`; pareho ay sa
    // working core lamang ang paggawa at paggamit, hindi sa calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Palayas ang naka-suspend na worker thread, upang makita ng loop nito ang stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// I-distribute ang simulated na sockets gamit ang power-of-two random selection, at i-check ang load release.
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

  // Core 0 ang acceptor: bawat socket ay pinili ng power-of-two
  // policy, at idinadala sa target core gamit ang directed ring.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Bawat port ay nag-drain ng mga socket na diretso sa sarili nitong core.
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

  // Pag-drop ng adopted na socket, palayas ang lahat ng guards, at i-zero ang load table.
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

May dalawang karaniwang paraan ng cross-core na communication: pagbahagi ng isang global queue, o pagtatayo ng independent na channel para sa bawat pares ng core. Ang shared queue ay nangangailangan ng global synchronization; mas maraming core ay mas mabigat ang contention. Ang independent na channel ay pinipigilan ang contention sa pagitan ng isang pares ng core, ngunit ang slot memory ng `core_cnt²` na rings ay maaaring lumampas sa actual na communication volume. Ang `hio_mesh` ay pinapanatili ang lock-free na katangian ng independent na channel, samantalang pinag-aaaral ang slot allocation hanggang sa unang write: ang fixed cost ay `core_cnt²` na ring heads at `core_cnt` na wakeup gates lamang; ang actual na cost ay lumalago kasama ang mga active na directed pairs. Ang mga idle na core pairs ay walang slot allocation, walang cache-line contention.

Ang disenyo ng sleep edge ay nakatuon sa asymmetric na cost sa magkabilang panig. Ang producer ay isang beses lamang ang `light_barrier` at isang state read bawat message; ang `CORE_RUNNING` o `CORE_NOTIFIED` na target ay hindi nag-trigger ng system call. Ang consumer ay isang beses lamang ang `heavy_barrier` bawat suspend, at ginagamit ang queue re-check pagkatapos pumasok sa sleep state upang isara ang lost wakeup window. Lamang ang producer na nag-claim mula `CORE_SLEEPING` tungo sa `CORE_PENDING` ang tumatawag ng backend wakeup; pagkatanggap ng backend ay ipinapalay ang `CORE_NOTIFIED`; pagkabigo ay ibinabalik sa `CORE_SLEEPING`, ang mga susunod na producer notification ay mag-uulit ng pagkabangon. Ang producer na dumating sa in-flight na `CORE_PENDING` claim ay maghihintay na tumaas bago magdesisyon, kaya walang edge na "naka-claim pero hindi pa delibred" na kinakaita ng notified. Ang gates ay may independent na cache-line padding bawat core; ang notification ng isang producer ay hindi nag-invalidate ng sleep state ng katabing core.

Ang paglalagay ng socket ay gumagamit ng quadratic random selection: sa bawat pagkakataon, dalawang core lamang ang binabasa ang relaxed count at pinipili ang mas magaan, hindi nangangailangan ng global lock, at hindi rin nangangailangan ng atomic snapshot ng lahat ng core. Ang mga counter ng `CoreLoadTable` ay hiwalay sa isa't isa, ang resulta ng pagpili ay isang placement hint lamang at hindi isang synchronization point; ang tunay na kawastuhan ay sinisiguro ng `OwnedConnGuard`, ang puno, na-cancel, at na-close na ring ay lahat ay eksaktong nagro-rollback ng isang occupancy sa panahon ng destruction ng envelope. Ang estado ng selector ay nananatili sa lokal na core kasama ng port, ang `PowerOfTwo` at `RoundRobin` ay nasa constant time, at ang `LeastLoaded` ay isang linear scan.
