[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Medijadrová komunikačná vrstva hio runtime, určená pre viacjadré prostredia so zdieľanou pamäťou a thread-bound runtime. Pre každý dvojicu jadier udržiava orientovaný SPSC kanál, pre každé jadro udržiava príjmovú schránku, do ktorej môžu externí producenti zapisovať končne, a trojstavým spacím okrajom koordinuje medziadrové budenie.

Nad kanálmi a príjmovými schránkami poskytuje dva subsystémy: `SockDispatcher` rozkladá nezviazané sokety prijaté na strane počúvania podľa záťaže do jednotlivých jadier; `SpawnHub` pre každé jadro vytvorí príjmovú schránku a rozdelí ju na worker a client, `SpawnClient::spawn_on` odošle `!Send` future na vykonanie do zadaného jadra. Obe cesty prenášajú len vlastníctvo, nesdielejú stav úloh.

## Hlavné vlastnosti

- Lenivo alokovaná orientovaná SPSC matica: `MeshSpscMatrix::new(core_cnt, ring_cap)` alokuje len `core_cnt²` hlavičiek `CachePad<LazySpscRing<T>>`, pole slotov sa alokuje až pri prvom zapise. Nekomunikujúce orientované dvojice a nepoužívané diagonály nezaberajú pamäť pre sloty. `CachePad` je zarovnaný na 128 bajtov na x86_64 aj aarch64, susedné orientované dvojice sa navzájom nesúťažia o cache riadky. Matica je `!Sync`, `split` vykrájavia pre každé jadro jedinečný `CoreEndpoint`; konečný bod je `Send` ale `!Sync`, čo zaisťuje, že každý prsteň má práve jedno producentské a jedno spotrebiteľské vlákno.
- Intruzívna MPSC príjmová schránka: `MpscInbox<T>` pre každú hodnotu alokuje `#[repr(C)]` obal, v ktorom sa linkový uzol nachádza v poli nula, takže jedno zaradenie do fronty znamená len jednu alokáciu obalu a jedno bez čakania `swap`. Zaradenie najprv inkrementuje počet čakajúcich a až potom publikuje odkaz; znovuskúmanie pri spacom okraji nevynechá prvky v procese linkovania. Spotrebiteľská `try_pop` pri stretnutí s `PopRes::Busy` používa backoff namiesto prázdnej rotácie. Producenti zapisujú cez `MpscPush<'_, T>`, samotná schránka zostáva `!Sync`, obmedzenie jedného spotrebiteľa platí.
- Budenie trojstavým spacím okrajom: `CoreWakeGate<R>` koordinuje obe strany pomocou troch stavov `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Producent najprv publikuje správu, potom vykoná `light_barrier` a prečíta stav; len úzky okraj `CORE_SLEEPING -> CORE_NOTIFIED` zavolá `RemoteWake` do jadra. Spotrebitel `prepare_sleep` najprv prejde do spacieho stavu, vykoná `heavy_barrier` a potom znova skontroluje frontu; zavesenie je povolené len ak naozaj nie je žiadna práca; po návrate zo zavesenia sa zavolá `finish_sleep`. `WakeMatrix<R>` pre každé jadro udržiava samostatnú cache-riadkom zarovnanú bránu; stav sa môže vytvoriť nezávisle cez `new` alebo zdieľať s `CoreState` execútera cez `new_with_state`.
- Vzdialené vykonanie `!Send` futures: obmedzenia `SpawnClient::spawn_on` sú `F: AsyncFnOnce() -> T + Send + 'static` a `T: Send + 'static`; prostredie uzáveru a výstup musia prechádzať medzi vláknami, future vytvorené uzáverom v cieľovom jadre môže byť `!Send` a môže držať `Rc`, `Cell`, `RefCell`. Cieľové jadro vykoná uzáver po vstupe vlákna do `CoreContext` a future sa naplánuje cez `try_spawn_local`; panic sa zachytí a previedie na `MeshError::TaskPanicked`. Výsledok sa vráti cez `RemoteJoinHandle<T>`, tento handle je založený na jednohodnotovom atómovom sloti, na ňom sa dá čakať v pôvodnom jadre, v treťom jadre alebo vo vonkajšom execúteri; zahođenie handle len ukončí čakanie, nezruší úlohu.
- Distribúcia soketov: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixuje počet jadier, kapacitu prstenca, maticu bdenia a výberovú stratégiu; `split` vráti pre každé jadro jeden `SockCorePort`, zdieľaný `Arc<CoreLoadTable>` a `Arc<WakeMatrix<R>>`. `CoreLoadTable` obsahuje pre každé jadro jeden cache-riadkom zarovnaný `AtomicU32`; `SelectPolicy::PowerOfTwo` vykoná len dve uvoľnené čítania a za konštantný čas vyberie cieľ, `RoundRobin` používa súkromný kurzor portu, `LeastLoaded` robí lineárne skenovanie. Pri každej distribúcii najprv `OwnedConnGuard::acquire` obsadí cieľový záťažový slot; pri plnom prstenci, zrušení alebo zavretí sa obsadenie automaticky odváži spolu s deštrukciou obalu. Cieľové jadro získa `AdoptedSock<S>` cez `try_recv_from` alebo `drain_inbox`; počas životnosti soketu zostáva záťažový počet nezávislý, po uvoľnení guardu sa počet pre toto jadro zníži o jedno a pri absencii iných spojení sa vynuluje.

## Štruktúra modulov

- `src/lib.rs`: deklarácie modulov, re-exports na koreni crate, dokumentácia na úrovni crate a globálne obmedzenia lint.
- `src/error.rs`: jednotlivé chybové vetvy `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a konečný bod pre každé jadro `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a produktorský handle `MpscPush`.
- `src/wake.rs`: trojstavé okraje `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` a jednohodnotový slot na vrátenie.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompletná ukázka vzdialeného vykonania `!Send` futures a distribúcie soketov podľa jadier.

## Príklad použitia

Nasledujúci kompletný spustiteľný príklad zodpovedá `examples/spawn_dispatch.rs`:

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

## Dôvody dizajnu

Medijadrová komunikácia má dva bežné prístupy: zdieľanie jednej globálnej fronty alebo vytvorenie nezávislých kanálov pre každý dvojicu jadier. Zdieľaná fronta vyžaduje globálnu synchronizáciu; čím viac jadier, tým väčšia súťaž. Nezávislé kanály obmedzia súťaž na jeden pár jadier, ale pamäť pre sloty `core_cnt²` prstencov môže ďaleko prevyšovať skutočný objem komunikácie. `hio_mesh` si zachováva bezzámkové vlastnosti nezávislých kanálov a súčasne odkladá alokáciu slotov až po prvý zápis: fixný náklad je len `core_cnt²` hlavičiek prstencov a `core_cnt` brán bdenia, skutočný náklad rastie s počtom aktívnych orientovaných dvojíc. Neaktívne dvojice jadier nealokujú sloty a neprodukovú súťaž o cache riadky.

Dizajn spacieho okraja rieši asymetriu nákladov na oboch stranách. Producent pre každú správu vykoná len jeden `light_barrier` a jedno čítanie stavu; cieľ v bežiacom stave alebo už notifikovaný nepoužíva systémové volanie. Spotrebitel pri každom zavesení vykoná len jeden `heavy_barrier` a znovuskúmaním fronty po prejdení do spacieho stavu uzavrie okno pre stratené budenie. Len skutočne prekročený okraj `CORE_SLEEPING -> CORE_NOTIFIED` zavolá backend budenie, takže vysokoprotonová cesta zostáva v userspace, len idle cesta platí jadro. Brány sú zarovnané do samostatných cache riadkov per jadro, notifikácia jedného producenta nezneplatní spací stav susedných jadier.

Umiestnenie soketov používa kvadratický náhodný výber: pri každom kroku sa prečítajú len uvoľnené počítadlá dvoch jadier a vyberie sa ľahší, bez globálnej zámky aj bez atómovej snímky všetkých jadier. Počítadlá `CoreLoadTable` sú navzájom nezávislé, výsledok výberu je len usmernenie na umiestnenie, nie synchronizačný bod; skutočnú správnosť zaisťuje `OwnedConnGuard`, plný prsteň, zrušenie aj zavretie sa presne odvážia jednou obsadením pri deštrukcii obalu. Stav selektora zostáva s portom v danom jadre, `PowerOfTwo` a `RoundRobin` sú konštantného času, `LeastLoaded` robí lineárne skenovanie.
