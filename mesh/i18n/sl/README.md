[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Plast medjedrske komunikacije v hio runtimu, namenjena deljenemu pomnilniškemu večjedrnemu okolju in vezanju navojev na jedra. Za vsak par jedri vzdržuje usmerjen kanal enega proizvajalca in enega potrošnika, za vsako jedro pa nabiralnik, v katerega lahko zunanji proizvajalci sočasno pišejo; medjedrsko budenje usklajuje s trostanovnim spanim robom.

Znad kanala in nabiralnika ponuja dva podsistema: `SockDispatcher` sokete, preje s poslušalne strani in še nedodeljene, po obremenitvi razporedi med jedra; `SpawnHub` za vsako jedro ustvari nabiralnik in ga razčleni na delavca in stranka, pri čemer `SpawnClient::spawn_on` odda `!Send` future na določeno jedro za izvedbo. Obe poti prenašata izključno lastništvo in ne delita stanja nalog.

## Ključne lastnosti

- Leno dodeljena usmerjena matrika SPSC: `MeshSpscMatrix::new(core_cnt, ring_cap)` dodeli le `core_cnt²` glavic `CachePad<LazySpscRing<T>>`, nizi polj pa se dodelijo šele ob prvem zapisu. Usmerjeni pari, ki ne komunicirajo, in neuporabljene diagonalne police ne porabijo pomnilnika. `CachePad` je na x86_64 in aarch64 poravnan na 128 baitov, s čimer sosednji usmerjeni pari ne delijo iste predpomnilniške vrstice. Matrika je `!Sync`, `split` za vsako jedro izloči edinstveno `CoreEndpoint`; končni točki sta `Send`, a `!Sync`, kar zagotavlja, da ima vsak obroč natanko en navoj proizvajalca in en navoj potrošnika.
- Vstopni MPSC nabiralnik: `MpscInbox<T>` za vsako vrednost dodeli `#[repr(C)]` ovojko, v kateri je vozlišče povezave v polju nič, zato en sam vnos v nabiralnik pomeni le eno dodelitev zapakiranja in eno čakalno `swap`. Vnos najprej poveča odprto število, nato objavi povezavo, zato ponovna preverjanja pri spanem robu ne zamudi elementa v fazi povezovanja; potrošni `try_pop` ob `PopRes::Busy` uporabi odstopanje in ne vrte v praznem. Proizvajalci pišejo prek `MpscPush<'_, T>`, sam nabiralnik ostaja `!Sync`, omejitev enega potrošnika je ohranjena.
- Trostanovni spani rob za budenje: `CoreWakeGate<R>` usklaja obe strani s tremi stanji `CORE_RUNNING`, `CORE_SLEEPING` in `CORE_NOTIFIED`. Proizvajalec najprej objavi sporočilo, izvede `light_barrier` in prebere stanje; le ozki rob `CORE_SLEEPING -> CORE_NOTIFIED` sproži `RemoteWake` v jedrski prostor. Potrošnik z `prepare_sleep` najprej vstopi v spano stanje, izvede `heavy_barrier`, nato ponovno preveri vrsto – le dejanska odsotnost dela dovolí omar; po zbuditvi pokliče `finish_sleep`. `WakeMatrix<R>` za vsako jedro shranjuje ločeno, predpomnilniško poravnano vrato, ki ga je mogoče zgraditi samostojno z `new` ali pa z `new_with_state` deliti `CoreState` izvajalca.
- Oddaljena izvedba `!Send` future: omejitve za `SpawnClient::spawn_on` so `F: AsyncFnOnce() -> T + Send + 'static` in `T: Send + 'static`; okolje zapora in izhod morata prečkati navoje, a future, ki ga zapora zgradi znotraj ciljnega jedra, lahko ostane `!Send` in drži `Rc`, `Cell`, `RefCell`. Ciljno jedro izvede zapir, ko navoj vstopi v `CoreContext`, in z `try_spawn_local` razporedi future; panika je ujeta in pretvorjena v `MeshError::TaskPanicked`. Rezultat se vrne prek `RemoteJoinHandle<T>`, ta ročaj temelji na enovrsti atomski polji in lahko čaka na izvornem jedru, tretjem jedru ali zunanjem izvajalcu; zavrženje ročaja le sprosti čakanje, a naloge ne prekine.
- Razporejanje soketov: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` določi število jedri, kapaciteto obroča, matriko budenja in izbirno strategijo, `split` pa za vsako jedro izda `SockCorePort`, skupni `Arc<CoreLoadTable>` in `Arc<WakeMatrix<R>>`. `CoreLoadTable` za vsako jedro vsebuje predpomnilniško poravnan `AtomicU32`; `SelectPolicy::PowerOfTwo` izvede le dva popuščena branja in v konstantnem času izbere ciljno jedro, `RoundRobin` uporabi privatni kazalec porta, `LeastLoaded` pa linearno preiskovanje. Vsak razporej najprej s `OwnedConnGuard::acquire` zavzame ciljno obremenitveno polje; pri polnem obroču, preklicu ali zaprtju se z uničenjem ovojke samodejno povrne. Ciljno jedro s `try_recv_from` ali `drain_inbox` dobi `AdoptedSock<S>`, med življenjem soketa obremenitveni števnik ostane nespremenjen, ob sprostitvi varovanja se za to jedro zmanjša za eno, če pa ni drugih povezav, pa na nič.

## Struktura modulov

- `src/lib.rs`: deklaracije modulov, znova izvozi na korenu cratea, dokumentacija na ravni cratea in omejitve globalnih lintov.
- `src/error.rs`: posamične padeče veje `MeshError` in vzdevek `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` in končni točki `CoreEndpoint` za vsako jedro.
- `src/mpsc.rs`: `MpscInbox` in ročaj proizvajalca `MpscPush`.
- `src/wake.rs`: trostanovni rob `CoreWakeGate` in `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` in enovrsti povratni polje.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` in `SelectPolicy`.
- `examples/spawn_dispatch.rs`: popoln primer oddaljene izvedbe `!Send` future in razporejanja soketov po jedrih.

## Primeri uporabe

Naslednji popoln, zagnljiv primer ustreza `examples/spawn_dispatch.rs`:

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

## Ozadje oblikovanja

Medjedrska komunikacija pozna dva pogosta pristopa: deljenje enega globalnega razporešča ali zgraditev ločenega kanala za vsak par jedri. Globalno razporešče zahteva globalno sinhronizacijo, z več jedri se tekmovanje za predpomnilnik intenzivnejša; ločeni kanali omejo tekmovanje na par jedri, a pomnilnik za `core_cnt²` obroča lahko precej preseže dejanski volumen komunikacije. `hio_mesh` ohrani brezklešno lastnost ločenih kanalov, hkrati pa odloži dodelitev polj do prvega zapisa: fiksni strošek je le `core_cnt²` glavic obroča in `core_cnt` vrat budenja, dejanski strošek narašča s številom aktivnih usmerjenih parov. Neaktivni pari jedri ne dodelijo polj in ne povzročijo tekmovanja za predpomnilniške vrstice.

Oblikovanje spanega roba upošteva asimetrijo stroškov na obeh straneh. Proizvajalec na vsako sporočilo izvede le en `light_barrier` in eno branje stanja; ciljno jedro v delujočem ali že obveščenem stanju ne sproži jedrskega klica. Potrošnik pri vsakem odmoru izvede le en `heavy_barrier` in s ponovnim preverjanjem vrste po vstopu v spano stanje zapre okno za izgubljeno budenje. Le sporočila, ki dejansko prečkajo `CORE_SLEEPING -> CORE_NOTIFIED`, sprožijo oddaljeno budenje, zato visoko pretočna pot ostane v uporabniškem prostoru, le prosta pot plača jedrski strošek. Vrata za vsako jedro zapolni ločena predpomnilniška vrstica, obvestilo enega proizvajalca ne uniči spanega stanja sosednjega jedra.

Razporejanje soketov uporablja dvokratno naključno izbiro: vsakič prebere le popuščene števce dveh jedri in izbere lažje obremenjeno, brez globalnega ključa in brez atomskega posnetka vseh jedri. Števci v `CoreLoadTable` so med seboj neodvisni, rezultat izbire je le namig za namestitev, ne sinhronizacijska točka; pravo pravilnost zagotavlja `OwnedConnGuard`, pri polnem obroču, preklicu in zaprtju se ob uničenju ovojke natanko povrne ena zavzetost. Stanje izbiralca ostane s portom na lokalnem jedru, `PowerOfTwo` in `RoundRobin` sta konstantnega časa, `LeastLoaded` pa linearnega.
