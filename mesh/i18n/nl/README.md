[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

De cross-core communicatielaag van de hio runtime, bedoeld voor shared-memory multicore en thread-bound runtimes. Voor elk kernpaar onderhoudt het een gerichte single-producer single-consumer-kanaal, voor elke kern een inbox waarin externe producenten concurrent kunnen schrijven, en gebruikt het een driedelige slaaprand om cross-core wake-ups te coördineren.

Bovenop de kanalen en inboxes biedt het twee subsystemen: `SockDispatcher` verspreidt ongebonden sockets van de luisterzijde over de kernen op basis van belasting; `SpawnHub` maakt per kern een inbox aan en splitst die in worker en client, waarbij `SpawnClient::spawn_on` een `!Send`-future naar een gespecificeerde kern stuurt voor uitvoering. Beide paden passen alleen eigendom door en delen geen taakstatus.

## Belangrijkste kenmerken

- Lazy-gealloceerde gerichte SPSC-matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` alloceert slechts `core_cnt²` `CachePad<LazySpscRing<T>>`-koppen; de slot-arrays worden pas bij de eerste schrijf gealloceerd. Niet-communicerende gerichte paren en ongebruikte diagonalen verbruiken geen slotgeheugen. `CachePad` is op x86_64 en aarch64 uitgelijnd op 128 byte, zodat aangrenzende gerichte paren geen cachelines met elkaar in strijd krijgen. De matrix is `!Sync`; `split` snijdt per kern een unieke `CoreEndpoint` uit; het eindpunt is `Send` maar `!Sync`, waardoor elke ring exact één producentthread en één consumentthread heeft.
- Intrusive MPSC-inbox: `MpscInbox<T>` alloceert per waarde een `#[repr(C)]`-envel; de knooppuntlink bevindt zich bij veld nul, zodat een enqueue slechts één boxing-toewijzing en één lock-free `swap` vereist. Bij enqueue wordt eerst de onbeheerde teller verhoogd en daarna de link gepubliceerd, waardoor de heropvraging aan de slaaprand geen halverwege gelinkte elementen mist. `try_pop` aan de verbruikerskant gebruikt back-off bij `PopRes::Busy` en draait geen lege cycli. Producten schrijven via `MpscPush<'_, T>`; de inbox zelf blijft `!Sync`, waardoor de enkel-verbruikerbeperking gehandhaafd wordt.
- Driedelige slaaprand-wakeup: `CoreWakeGate<R>` coördineert beide zijden via de statussen `CORE_RUNNING`, `CORE_SLEEPING` en `CORE_NOTIFIED`. De producent publiceert eerst het bericht, voert een `light_barrier` uit en leest daarna de status; alleen de smalle overgang `CORE_SLEEPING -> CORE_NOTIFIED` roept `RemoteWake` aan om in de kernel te gaan. De consument `prepare_sleep` gaat eerst in de slaapstatus, voert een `heavy_barrier` uit en heropvraagt de wachtrij; alleen wanneer er werkelijk geen werk is, mag hij suspenden. Na terugkeer van de suspend wordt `finish_sleep` aangeroepen. `WakeMatrix<R>` bewaart per kern een onafhankelijke, cache-line-uitgelijnde poort; deze kan onafhankelijk via `new` worden aangemaakt of via `new_with_state` worden gedeeld met de `CoreState` van de executor.
- Op afstand executeren van `!Send`-futures: de bounds voor `SpawnClient::spawn_on` zijn `F: AsyncFnOnce() -> T + Send + 'static` en `T: Send + 'static`; de closure-omgeving en de output moeten cross-thread overgaan, maar de future die de closure op de doelenkern construeert mag `!Send` zijn en mag `Rc`, `Cell` of `RefCell` bevatten. De doelenkern voert de closure uit zodra de thread de `CoreContext` is binnengegaan, en plant de future met `try_spawn_local`; panics worden gevangen en omgezet in `MeshError::TaskPanicked`. Het resultaat wordt teruggegeven via `RemoteJoinHandle<T>`, een handle gebaseerd op een enkelwaardig atomair slot, die gewacht kan worden op de oorspronkelijke kern, een derde kern of een externe executor; het weggooien van de handle lost alleen de wacht op en annuleert de taak niet.
- Socket-dispatch: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fixeert het aantal kernen, de ringcapaciteit, de wakeupmatrix en de selectiestrategie; `split` levert per kern een `SockCorePort`, een gedeelde `Arc<CoreLoadTable>` en een `Arc<WakeMatrix<R>>`. `CoreLoadTable` bevat per kern een cache-line-uitgelijnde `AtomicU32`; `SelectPolicy::PowerOfTwo` voert slechts twee relaxed reads uit en kiest in constante tijd het doel, `RoundRobin` gebruikt een port-privé cursor en `LeastLoaded` scant lineair. Bij elke dispatch bezet `OwnedConnGuard::acquire` eerst het belasting-slot van het doel; bij een volle ring, annulering of sluiting wordt dit automatisch teruggeroefd bij de destructie van de envelop. De doelenkern ontvangt een `AdoptedSock<S>` via `try_recv_from` of `drain_inbox`; de belastingteller blijft actief zolang de socket leef, wordt bij het vrijgeven van de guard met één verlaagd en is nul wanneer er geen andere verbindingen zijn.

## Modulestructuur

- `src/lib.rs`: modulesverklaringen, her-exporten op crate-rootniveau, cratedocumentatie en globale lint-constraints.
- `src/error.rs`: de verschillende mislukkingstakken van `MeshError` en de `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` en de per-kern eindpunten `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` en de producenthandle `MpscPush`.
- `src/wake.rs`: de driedelige randen van `CoreWakeGate` en `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` en het enkelwaardige teruggevenslot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` en `SelectPolicy`.
- `examples/spawn_dispatch.rs`: volledige demonstratie van het op afstand executeren van `!Send`-futures en per-kern socket-dispatch.

## Gebruiksvoorbeeld

Het volgende volledig draaibare voorbeeld komt overeen met `examples/spawn_dispatch.rs`:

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

## Ontwerpachtgrond

Voor cross-core communicatie zijn er twee gangbare aanpakken: een gedeelde globale wachtrij, of afzonderlijke kanalen per kernpaar. Een gedeelde wachtrij vereist globale synchronisatie; hoe meer kernen, hoe zwaarder de contentie. Afzonderlijke kanalen beperken de contentie tot één kernpaar, maar de slotgeheugen van `core_cnt²` rings kan ver boven het daadwerkelijke communicatievolume liggen. `hio_mesh` behoudt de lock-free eigenschappen van afzonderlijke kanalen en stelt de slotallocatie uit tot de eerste schrijf: de vaste kosten bestaan alleen uit `core_cnt²` ringkoppen en `core_cnt` wake-up poorten, terwijl de daadwerkelijke kosten meegroeien met het aantal actieve gerichte paren. Inactieve kernparen alloceren geen slots en veroorzaken geen cache-line contentie.

Het slaaprandontwerp adresseert de asymmetrische kosten aan beide zijden. De producent voert per bericht slechts één `light_barrier` en één statuslezing uit; een lopend of al gemeld doel veroorzaakt geen systeemcall. De consument voert per suspend slechts één `heavy_barrier` uit en gebruikt de wachtrijheropvraging na het betreden van de slaapstatus om het verloren-wake-venster te sluiten. Alleen berichten die werkelijk `CORE_SLEEPING -> CORE_NOTIFIED` oversteken roepen de backend-wake aan; de high-throughput-pad blijft zo in user-space en alleen de idle-pad betaalt de kernel-kosten. Poorten vullen per kern een onafhankelijke cache-line, zodat een melding van een producent de slaapstatus van een buurkern niet invalideert.

Socket-placement gebruikt quadratic random choice: per keer worden slechts twee kernen relaxed gelezen en de lichtste gekozen — geen globale lock, geen atomair snapshot van alle kernen vereist. De tellers in `CoreLoadTable` zijn onafhankelijk van elkaar; het selectieresultaat is slechts een placementhint, geen synchronisatiepunt. De daadwerkelijke correctheid wordt gewaarborgd door `OwnedConnGuard`: een volle ring, annulering of sluiting rolt precies één bezetting terug bij de destructie van de envelop. De selectorstatus blijft met de port op de lokale kern; `PowerOfTwo` en `RoundRobin` zijn constantetijd, `LeastLoaded` is een lineaire scan.
