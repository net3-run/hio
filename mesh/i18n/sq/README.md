[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Shtresa e komunikimit midis bërthavave të runtime-it hio, e përcaktuar për runtime-e me memorim të përbashkët multi-bërthavë dhe me lidhje tela. Për çdo çift bërthavash mbahet një kanal i drejtuar SPSC (prodhues i vetëm–konsumues i vetëm), për çdo bërthavë mbahet një kuti hyrjeje ku prodhues të jashtëm mund të shkruajnë konkrualisht, dhe skaja gjumi me tre gjendje përdoren për të harmonizuar zgjimin midis bërthavave.

Mbi kanale dhe kutitë hyrjeje ofrohen dy nënsisteme: `SockDispatcher` shpërndan soketët e palidhur të marrë në anën e dëgjimit te bërthavat sipas ngarkesës; `SpawnHub` ndërtëon kuti hyrjeje sipas bërthavave dhe i ndan në worker e client, `SpawnClient::spawn_on` dërgon future me `!Send` te bërthava e caktuar për ekzekutim. Të dy rrugët kalojnë vetëm pronësi, nuk ndajnë gjendje detyre.

## Veçoritë kryesore

- Matricë e drejtuar SPSC me ndarje të vonuar (lazy): `MeshSpscMatrix::new(core_cnt, ring_cap)` ndan vetëm `core_cnt²` koka `CachePad<LazySpscRing<T>>`, rrjedha e vendeve ndahet vetëm në shkruarjen e parë. Çiftet e drejtuar pa komunikim dhe diagonalja e përdorur nuk zënë memorim të vendeve. `CachePad` renditet në 128 bajta në x86_64 dhe aarch64, çiftet e drejtuar fqinjë nuk luftojnë për rreshta keshi. Matrica është `!Sync`, `split` nxjerr një `CoreEndpoint` të vetëm sipas bërthavës; skajet janë `Send` por `!Sync`, duke garantuar që çdo unazë ka vetëm një tel prodhues dhe një tel konsumues.
- Kuti hyrjeje MPSC intruzive: `MpscInbox<T>` i ndan një `#[repr(C)]` kopertinë çdo vlerë, nyja e lidhjes ndodhet në fushën zero, prandaj çdo futje në radhë përfshin vetëm një ndarje mbyllëse dhe një `swap` pa pritje. Futja rrit fillimisht numruesin e pritshme pastaj publikon lidhjen, rirendja e skajës së gjumit nuk e humb elementin që po lidhet; ana konsumuese `try_pop` kur takon `PopRes::Busy` përdor backoff, nuk rrotullon bosh. Prodhuësit shkruajnë përmes `MpscPush<'_, T>`, kutia hyrjeje vetë mbetet `!Sync`, kufizimi i konsumuesit të vetëm mbetet i vlefshëm.
- Zgjim me skaj gjumi me tre gjendje: `CoreWakeGate<R>` harmonizon të dyja anët me tre gjendjet `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Prodhuësi publikon mesazhin fillimisht, ekzekuton `light_barrier` pastaj lexon gjendjen; vetëm skaja e ngushtë `CORE_SLEEPING -> CORE_NOTIFIED` thirr `RemoteWake` për të hyrë në bërthavën e sistemit. Konsumuesi `prepare_sleep` hyrë gjendjen e gjumit fillimisht, ekzekuton `heavy_barrier`, pastaj rirendon radhën, vetëm kur vërtet nuk ka punë lejohet të pezullohet; pas rikthimit nga pezullimi thirret `finish_sleep`. `WakeMatrix<R>` ruaj një portë të pavarur me rresht keshi të përgjatës për çdo bërthavë, mund të ndërtohet pavarësisht me `new` ose të ndajë `CoreState` të ekzekutorit me `new_with_state`.
- Ekzekutim i largët i future me `!Send`: kufizimet e `SpawnClient::spawn_on` janë `F: AsyncFnOnce() -> T + Send + 'static` dhe `T: Send + 'static`, mjedhi i mbyllur dhe dalja duhet të kalojnë tela, future i ndërtuar brenda bërthavës së objektivit nga mbyllja mund të jetë `!Send`, mund të mbajë `Rc`, `Cell`, `RefCell`. Bërthava e objektivit ekzekuton mbylljen pasi tel hyrë në `CoreContext`, dhe programon future me `try_spawn_local`; panic kapet dhe konvertohet në `MeshError::TaskPanicked`. Rezultati kthehet përmes `RemoteJoinHandle<T>`, ky gjoks bazohet në vend atomik me vlerë të vetme, mund të presë te bërthava origjinale, bërthavë e tretë ose ekzekutor i jashtëm; hedhja e gjoksit pezullon vetëm pritjen, nuk anulon detyrën.
- Shpërndarje soketësh: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fikson numrin e bërthavave, kapacitetin e unazës, matricën e zgjimit dhe politikën e zgjedhjes, `split` jep një `SockCorePort` për çdo bërthavë, `Arc<CoreLoadTable>` të përbashkët dhe `Arc<WakeMatrix<R>>`. `CoreLoadTable` ka një `AtomicU32` me rresht keshi të përgjatës për çdo bërthavë; `SelectPolicy::PowerOfTwo` bën vetëm dy lexime të relaksuara dhe zgjedh objektivin në kohë konstante, `RoundRobin` përdor kursore private të portit, `LeastLoaded` skanon linearisht. Çdo shpërndarje fillimisht zë vendin e ngarkesës së objektivit përmes `OwnedConnGuard::acquire`, kur unaza plotësohet, anulohet ose mbyllet, kthimi ndodh automatikisht me anulimin e kopertinës. Bërthava e objektivit merr `AdoptedSock<S>` përmes `try_recv_from` ose `drain_inbox`, numëruesi i ngarkesës mbetet gjatë kohës së jetës së soketit, kur gjashtë lihet numërimi i asaj bërthave zvogëlohet me një, kthehet në zero kur nuk ka asnjë lidhje tjetër.

## Struktura e moduleve

- `src/lib.rs`: shpalljet e moduleve, rimjetësimi në rrënjën e crate, dokumenti i nivelit të crate dhe kufizimet globale të lint.
- `src/error.rs`: degët e dështimit të `MeshError` dhe alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` dhe skajet `CoreEndpoint` për çdo bërthavë.
- `src/mpsc.rs`: `MpscInbox` dhe gjoksi i prodhuësit `MpscPush`.
- `src/wake.rs`: skaja me tre gjendje `CoreWakeGate` dhe `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` dhe vendi i rikthimit me vlerë të vetme.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` dhe `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstrim i plotë i ekzekutimit të largët të future me `!Send` dhe shpërndarjes së soketëve sipas bërthavës.

## Shembull përdorimi

Shembulli i mëposhtëm i plotë i ekzekutueshëm korrespondon me `examples/spawn_dispatch.rs`:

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

## Konteksti i dizajnit

Komunikimi midis bërthavave ka dy qasje të zakonshme: ndarja e një radhe globale ose ndërtimi i kanaleve të pavarura për çdo çift bërthavash. Radha e përbashkët kërkon sinkronizim global, sa më shumë bërthava aq më e rëndë lufta; kanalat e pavarur e kufizojnë luftën mes një çifti bërthavash, por memorimi i vendeve për `core_cnt²` unaza mund të tejkalojë vlerësorimisht trafikun e vërtetë të komunikimit. `hio_mesh` ruaj natyrën pa kilit të kanaleve të pavarura dhe e shtjellë ndarjen e vendeve te shkruarja e parë: kostoja fikse është vetëm `core_cnt²` koka unazash dhe `core_cnt` porta zgjimi, kostoja reale rritet me çiftet e drejtuar aktive. Çiftet bërthavash bosh as nuk ndajnë vende, as nuk krijojnë luftë rreshtash keshi.

Dizajni i skajës së gjumit adreson asimetrinë e kostove te të dyja anët. Prodhuësi për çdo mesazh ekzekuton vetëm një `light_barrier` dhe një lexim gjendjeje, objektiv në veprim ose tashmë njoftuar nuk shkakton thirrje sistemi; konsumuesi për çdo pezullim ekzekuton vetëm një `heavy_barrier`, dhe rirendja e radhës pas hyrjes në gjendje gjumi e mbyll dritaren e humbjes së njoftimit. Vetëm mesazhi që vërtet kalon `CORE_SLEEPING -> CORE_NOTIFIED` thirr zgjimin pasazier, prandaj rruga me rrjedhje të lartë mbetet në gjendje përdoruesi, rruga bosh paguan vetëm koston e bërthavës së sistemit. Portat plotësojnë rreshta keshi të pavarur sipas bërthavës, njoftimi i një prodhuësi nuk e invalidon gjendjen e gjumit të bërthavës fqinje.

Vendosja e soketëve përdor zgjedhje të rastësishme të shkallës së dytë: çdo herë lexohen vetëm dy numërues të relaksuar bërthavash dhe zgjedhet ai më i lehtë, nuk kërkon kilit global, as fotografi atomike të të gjitha bërthavave. Numëruesit e `CoreLoadTable` janë të pavarur, rezultati i zgjedhjes është vetëm udhëzues vendosjeje dhe jo pikë sinkronizimi; saktësia e vërtetë garantohet nga `OwnedConnGuard`, unaza e mbushur, anulimi dhe mbyllja kthejnë saktësisht një zënie me anulimin e kopertinës. Gjendja e zgjedhësit qëndron te bërthava lokale me portin, `PowerOfTwo` dhe `RoundRobin` janë në kohë konstante, `LeastLoaded` është skanim linear.
