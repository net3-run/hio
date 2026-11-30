[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Sloj međujedrične komunikacije za hio runtime, namijenjen višejedričnim sustavima s podijeljenom memorijom i runtimeu s nitima vezanima na jezgre. Za svaki par jezgri održava usmjereni kanal s jednim proizvođačem i jednim potrošačem (SPSC), za svaku jezgru održava sandučić u koji vanjski proizvođači mogu istovremeno zapisivati, te koristi trostupanjski rub spavanja za koordinaciju međujedričnog buđenja.

Iznad kanala i sandučića pruža dva podsustava: `SockDispatcher` distribuira nepovezane sokete primljene na poslužbenoj strani na jezgre prema opterećenju; `SpawnHub` po jezgri osniva sandučić i rastavlja ga na worker i client, a `SpawnClient::spawn_on` dostavlja `!Send` future za izvršenje na određenoj jezgri. Oba pravca prenose samo vlasništvo, a ne dijele stanje zadataka.

## Ključne značajke

- Lenjivo alocirana usmjerena SPSC matrica: `MeshSpscMatrix::new(core_cnt, ring_cap)` alocira samo `core_cnt²` glava `CachePad<LazySpscRing<T>>`, a nizove slota alocira tek pri prvom zapisu. Neaktivni usmjereni parovi i neiskorišteni dijagonali ne zauzimaju memoriju slota. `CachePad` na x86_64 i aarch64 poravna je na 128 bajtova, pa susjedni usmjereni parovi ne natječu se za redove keša. Matrica je `!Sync`, a `split` izdvaja jedinstveni `CoreEndpoint` po jezgri; krajnje točke su `Send`, ali `!Sync`, čime se osigurava da svaki prsten ima točno jednu nit proizvođača i jednu nit potrošača.
- Intruzivni MPSC sandučić: `MpscInbox<T>` za svaku vrijednost alocira `#[repr(C)]` omotnicu, pri čemu je čvor liste na polju nula, pa svako upisivanje zahtijeva samo jednu pakiranu alokaciju i jedan bebrzanski `swap`. Pri upisu prvo se poveća brojka čekanja, a zatim se objavi poveznicu; ponovna provjera na rubu spavanja neće propustiti element koji se povezuje. Potrošačka strana u `try_pop`-u na `PopRes::Busy` koristi backoff i ne radi prazne cikluse. Proizvođač zapisuje putem `MpscPush<'_, T>`, sam sandučić ostaje `!Sync`, i ograničenje jednog potrošača vrijedi.
- Trostupanjski rub spavanja za buđenje: `CoreWakeGate<R>` koordinira obje strane s tri stanja – `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Proizvođač prvo objavi poruku, izvrši `light_barrier`, a zatim pročitava stanje; samo uski rub `CORE_SLEEPING -> CORE_NOTIFIED` poziva `RemoteWake` za ulazak u jezgru. Potrošač u `prepare_sleep` prvo ulazi u stanje spavanja, izvrši `heavy_barrier`, zatim ponovno provjeri red; samo ako zaista nema posla dopušteno je obustaviti se, a nakon povratka iz obustave pozove se `finish_sleep`. `WakeMatrix<R>` za svaku jezgru čuva zasebni keš-redom poravnati prug; može se samostalno stvoriti pomoću `new` ili podijeliti `CoreState` izvršitelja pomoću `new_with_state`.
- Udaljeno izvršavanje `!Send` future-a: ograničenja `SpawnClient::spawn_on` su `F: AsyncFnOnce() -> T + Send + 'static` i `T: Send + 'static`; okolina zatvaranja i izlaz moraju biti prenosi između nitova, dok future konstruiran unutar ciljne jezgre može biti `!Send` i držati `Rc`, `Cell`, `RefCell`. Ciljna jezgra izvršava zatvor nakon ulaska niti u `CoreContext` i future raspoređuje pomoću `try_spawn_local`; panic se hvata i pretvara u `MeshError::TaskPanicked`. Rezultat se vraća putem `RemoteJoinHandle<T>`, koji se temelji na jednovrijednosnom atomskom slotu i može se čekatati na izvornoj jezgri, na trećoj jezgri ili u vanjskom izvršitelju; odbacivanje ručke samo prekidaju čekanju, a ne zadatak.
- Distribucija soketa: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksira broj jezgri, kapacitet prstena, matricu buđenja i politiku odabira; `split` daje svaki jezgri `SockCorePort`, zajednički `Arc<CoreLoadTable>` i `Arc<WakeMatrix<R>>`. `CoreLoadTable` po jezgri ima keš-redom poravnati `AtomicU32`; `SelectPolicy::PowerOfTwo` vrši dva opuštena očitavanja i bira cilj u konstantnom vremenu, `RoundRobin` koristi privatni kursor porta, a `LeastLoaded` linijski pregled. Svaka distribucija prvo zauzme ciljno opterećenje slotom putem `OwnedConnGuard::acquire`; pri prepunjenom prstenu, opozivu ili zatvaranju zauimanje se automatski opoziva uz raspad omotnice. Ciljna jezgra putem `try_recv_from` ili `drain_inbox` dobiva `AdoptedSock<S>`; dok je soket živ, brojnik opterećenja ostaje, a kada se čuvanje oslobodi, taj brojnik se smanji za jedan; kada nema drugih veza, pada na nulu.

## Struktura modula

- `src/lib.rs`: deklaracije modula, korijen crate-a ponovno izvoz, crate-dokumentacija i globalna lint ograničenja.
- `src/error.rs`: granice neuspjeha `MeshError`-a i pseudonim `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` i po-jezgre krajnje točke `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` i rukometnačka proizvođača `MpscPush`.
- `src/wake.rs`: trostupanjski rub spavanja `CoreWakeGate`-a i `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` i jednovrijednosni povratni slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` i `SelectPolicy`.
- `examples/spawn_dispatch.rs`: potpuni demo udaljenog izvršavanja `!Send` future-a i distribucije soketa po jezgri.

## Primjer korištenja

Sljedeći potpuni pokretljiv primjer odgovara `examples/spawn_dispatch.rs`:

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

## Kontekst dizajna

Međujedrična komunikacija ima dva uobičajena pristupa: dijeliti jedan globalni red ili uspostaviti neovisne kanale za svaki par jezgri. Globalni red zahtijeva globalnu sinkronizaciju – što je više jezgri, to je jače natjecanje; neovisni kanali ograničavaju natjecanje na jedan par, ali memorija slotova za `core_cnt²` prstena može daleko premašiti stvarnu količinu prometa. `hio_mesh` zadržava bezbrzansku prirodu neovisnih kanala, a istovremeno odgađa alocaciju slotova na prvi zapis: fiksni trošak iznosi samo `core_cnt²` glava prstena i `core_cnt` prugova buđenja, a stvarni trošak raste s brojem aktivnih usmjerenih parova. Neaktivni parovi jezgri niti alociraju slotove niti stvaraju natjecanje redova keša.

Dizajn ruba spavanja ciljano je prilagođen asimetriji troškova na obje strane. Proizvođač po poruci izvrši samo jedan `light_barrier` i jedno očitavanje stanja; ciljna jezgra u radu ili već obaviještena ne pokreće sustavski poziv; potrošač pri svakoj obustavi izvrši jedan `heavy_barrier` i zatvor prozora izgubljenog buđenja zatvara ponovnom provjerom reda nakon ulaska u stanje spavanja. Samo poruke koje zaista pređu rub `CORE_SLEEPING -> CORE_NOTIFIED` pozivaju pozadinsko buđenje, pa visokopropusna putanja ostaje u korisničkom prostoru, a put spavanja tek plaća trošak jezgre. Prugovi su po jezgri neovisno popunjeni na razini redova keša, pa obavijest jednog proizvođača ne poništava stanje spavanja susjedne jezgre.

Plasiranje soketa koristi kvadratni slučajan odabir: svaki put se očituju samo opušteni brojači dviju jezgri i bira lakša, bez globalne brave i bez atomske fotografske snimke svih jezgri. Brojači u `CoreLoadTable` su neovisni; rezultat odabira je samo smjernica za plasiranje, a ne točka sinkronizacije. Stvarnu točnost jamči `OwnedConnGuard` – prepunjeni prsten, opoziv i zatvaranje svi točno opozivaju jedno zauimanje pri raspadu omotnice. Stanje odabirača ostaje s portom na lokalnoj jezgri; `PowerOfTwo` i `RoundRobin` su konstantnog vremena, a `LeastLoaded` linijski pregled.
