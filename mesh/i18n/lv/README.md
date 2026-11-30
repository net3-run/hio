[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio izpildes laika starpkodolu komunikācijas slānis, paredzēts kopīgās atmiņas daudzkodolu un pavedienam saistītajiem izpildes laikiem. Tas katram kodolu pārim uztur orientētu kanālu ar vienu ražotāju un vienu patērētāju (SPSC), katram kodolam uztur ienākošo kastīti, uz kuru ārējie ražotāji var konkurenti rakstīt, un trīs stāvokļu miega robežas koordinē starpkodolu pamodināšanu.

Virsmi kanāliem un ienākošajām kastītēm ir divi apakšsistemi: `SockDispatcher` izkliedē no uzklaushanas puses saņemtos neizlietotos soketus pa kodoliem pēc slodzes; `SpawnHub` izveido ienākošās kastītes katram kodolam un sadala tās `worker` un `client` komponentēs, `SpawnClient::spawn_on` nosūta `!Send` nākotni izpildei norādītajā kodolā. Abi ceļi pārnēsā tikai īpašumu un nesadaļo uzdevuma stāvokli.

## Galvenās īpašības

- Slānīga alokācija orientētajam SPSC matricai: `MeshSpscMatrix::new(core_cnt, ring_cap)` alokē tikai `core_cnt²` galvenes `CachePad<LazySpscRing<T>>`, slotu masīvs tiek alokēts tikai pie pirmā rakstīšanas. Orientētie pāri bez komunikācijas un nenoizmantotā diagonāle neaiziešot slotu atmiņu. `CachePad` platformās x86_64 un aarch64 ir izlīdzināts pēc 128 bajtu, tāpēc blakus esošie orientētie pāri nesabojā viens otra kešrinda. Matrica ir `!Sync`; `split` katram kodolam izdala unikālu `CoreEndpoint`; gala punkts ir `Send`, bet `!Sync`, garantējot, ka katram gredzenam ir tikai viens ražotāja pavediens un viens patērētāja pavediens.
- Invazīvā MPSC ienākošā kaste: `MpscInbox<T>` katram vērtībai piešķir vienu `#[repr(C)]` aploksīti, saites mezgls atrodas nūļajā laukā, tāpēc vienā ierindas ievadīšanā notiek tikai viena iesaiņošanas alokācija un viena bezgaidīšanas `swap`. Ievadīšana vispirms palielina gaidāmo skaitītāju, tad publicē saiti; miega robežas pārskaitīšana nezaudēs elementu, kas tiek pievienots; patērētāja pusē `try_pop`, saskaroties ar `PopRes::Busy`, izmanto atsitienu, nevis tukšgaitā. Ražotāji raksta caur `MpscPush<'_, T>`, ienākošā kaste pati paliek `!Sync`, un viena patērētāja ierobežojums tiek ievērots.
- Trīs stāvokļu miega robežas pamodināšana: `CoreWakeGate<R>` ar stāvokļiem `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` koordinē abas puses. Ražotājs vispirms publicē ziņu, izpilda `light_barrier`, tad izlasa stāvokli; tikai šauro robežu no `CORE_SLEEPING` uz `CORE_NOTIFIED` izsauk `RemoteWake`, ienākot kodolā. Patērētājs `prepare_sleep` vispirms ieiet miega stāvoklī, izpilda `heavy_barrier`, tad pārskaita rindu; tikai ja patiešām nav darba, ir atļauts suspendēt; pēc suspendēšanas atgriešanas izsauc `finish_sleep`. `WakeMatrix<R>` katram kodolam saglabā neatkarīgu, keša rindiņai izlīdzinātu vārtu, ko var izveidot neatkarīgi ar `new` vai dalīt ar izpildītāja `CoreState`, izmantojot `new_with_state`.
- Tāla darbība `!Send` nākotnei: `SpawnClient::spawn_on` ierobežojums ir `F: AsyncFnOnce() -> T + Send + 'static` un `T: Send + 'static`; aizvērtās vides un izejas ir jāpārnēsā starp pavedieniem, nākotne, kas konstruēta mērķa kodolā, var būt `!Send` un turēt `Rc`, `Cell`, `RefCell`. Mērķa kodols izpilda aizvērtu, kad pavediens ieiet `CoreContext`, un ar `try_spawn_local` nosaka nākotni; `panic` tiek notverts un pārvērts par `MeshError::TaskPanicked`. Rezultāts tiek atgriezts caur `RemoteJoinHandle<T>`, šis uzturētājs balstās uz vienas vērtības atomāru slotu un to var gaidīt gan sākotnējā, gan trešajā kodolā, gan ārējā izpildītājā; uzturētāja noraidīšana tikai atbrīvo gaidīšanu, nenotver uzdevumu.
- Soketu izplatīšana: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksē kodolu skaitu, gredzena kapacitāti, pamodināšanas matricu un izvēles politiku; `split` sniedz katram kodolam vienu `SockCorePort`, kopīgo `Arc<CoreLoadTable>` un `Arc<WakeMatrix<R>>`. `CoreLoadTable` katram kodolam saglabā vienu, keša rindiņai izlīdzinātu `AtomicU32`; `SelectPolicy::PowerOfTwo` veic tikai divas atslāgtas lasīšanas un izvēlas mērķi konstantā laikā, `RoundRobin` izmanto porta privāto kursoru, `LeastLoaded` veic lineāro skenēšanu. Katra izplatīšana vispirms ar `OwnedConnGuard::acquire` aizņem mērķa slodzes slotu; ja gredzens ir pilns, atcelts vai aizvērts, noraidīšana ar aploksītes destruciju automātiski atceļ. Mērķa kodols ar `try_recv_from` vai `drain_inbox` iegūst `AdoptedSock<S>`; soketa dzīves laikā slodzes skaitītājs tiek saglabāts, kad sargs tiek atbrīvots, tā kodola skaitītājs tiek samazināts par vienu un bez citām savienotnēm kļūst par nulli.

## Moduļu struktūra

- `src/lib.rs`: moduļu deklarācijas, crate saknes pāreksporti, crate līmeņa dokumentācija un globālās lint noteikumi.
- `src/error.rs`: `MeshError` kļūdu zari un `Result<T>` pseudonīms.
- `src/spsc.rs`: `MeshSpscMatrix` un katra kodola gala punkts `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` un ražotāja uzturētājs `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` trīs stāvokļu robežas un `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` un vienas vērtības atgriešanas sloti.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` un `SelectPolicy`.
- `examples/spawn_dispatch.rs`: pilns demonstrējums par tāla darbība `!Send` nākotnei un soketu izkliedi pa kodoliem.

## Lietošanas piemēri

Šeit ir pilns izpildāms piemērs, kas atbilst `examples/spawn_dispatch.rs`:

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

## Dizaina pamatojums

Starpkodolu komunikācijā ir divas bieži izmantotās pieejas: kopīgs globāls ronds vai neatkarīgi kanāli katram kodolu pārim. Globāls ronds prasa globālu sinhronizāciju, un, jo vairāk kodolu, jo smagāka konkurence; neatkarīgi kanāli ierobežo konkurenci līdz vienam kodolu pārim, bet `core_cnt²` gredzenu slotu atmiņa var pārsniegt faktisko komunikācijas apjomu. `hio_mesh` saglabā neatkarīgo kanālu bezslēguma īpašumu, vienlaikus atliekot slotu alokāciju līdz pirmajam rakstam: fiksētās izmaksas ir tikai `core_cnt²` gredzenu galviņas un `core_cnt` pamodināšanas vārti, bet faktiskās izmaksas aug kopā ar aktīvajiem orientētajiem pāriem. Neaktīvi kodolu pāri neaiziešot slotu atmiņu un nerada keša rindiņu konkurenci.

Miega robežas dizains ir vērsts uz abu pušu izmaksu asimetriju. Ražotājs katrā ziņā izpilda tikai vienu `light_barrier` un vienu stāvokļa lasīšanu; darbināmi vai jau paziņoti mērķi neatrisina sistēmas izsaukumus. Patērētājs katrā suspendēšanā izpilda tikai vienu `heavy_barrier` un, pārliekošot rindu pēc miega stāvokļa ienāšanas, aizsargā pret zudušo pamodināšanas logu. Tikai ziņas, kas faktiski pārsniedz `CORE_SLEEPING -> CORE_NOTIFIED`, izsauc aizmugurējo pamodināšanu, tāpēc augstransporta ceļš paliek lietotāja telpā, bet brīvais ceļš samaksā kodola izmaksas. Vārti katram kodolam ir neatkarīgi aizpildīti keša rindiņās, un viena ražotāja paziņojums neizbīd blakus esošo kodolu miega stāvokli.

Soketu novietošana izmanto otras pakāpes nejaušu izvēli: katru reizi lasa tikai divu kodolu atslāgtos skaitītājus un izvēlas vieglāko, bez globālās slēgas un bez visiem kodoliem atomārais snapšots. `CoreLoadTable` skaitītāji ir neatkarīgi, un izvēles rezultāts ir tikai novietošanas padoms, nevis sinhronizācijas punkts; patiesā korektība tiek garantēta ar `OwnedConnGuard` – gredzena pilnība, atcelšana un aizvēršana visas reizes precīzi atceļ vienu aizņemtu slotu aploksītes destrucijas laikā. Selektora stāvoklis paliek portā šajā kodolā, `PowerOfTwo` un `RoundRobin` ir konstantā laika, `LeastLoaded` ir lineāra skenēšana.
