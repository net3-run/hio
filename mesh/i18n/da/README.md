[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio-runtime' s tværkerne-kommunikationslag, beregnet til shared-memory-multicore- og trådbundne runtime. Det opretholder en retningsbestemt SPSC-kanal for hver kernetop, en indbakke for hver kerne, som eksterne producenter kan skrive til koncurrent, og bruger en tre-tilstands søvnkant til at koordinere opvågning på tværs af kerner.

Bygger to subsystemer på kanaler og indbakker: `SockDispatcher` fordeler ubundne sockets, der modtages på lyttesiden, til kernerne efter belastning; `SpawnHub` opretter indbakker pr. kerne og splittes til worker og client, `SpawnClient::spawn_on` sender en `!Send` future til den angivne kerne for eksekvering. Begge stier overfører kun ejerskab og deler ikke opgavestatus.

## Kernefunktioner

- Lazy allokeret retningsbestemt SPSC-matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokere kun `core_cnt²` `CachePad<LazySpscRing<T>>`-hoveder; slot-arrays allokere først ved første skrivning. Direkterede par, der ikke kommunikerer, og ubrugte diagonalpar optager ikke slot-hukommelse. `CachePad` er 128 byte-justeret på både x86_64 og aarch64, så nabopar ikke konkurrerer om cache-linjer. Matrixen er `!Sync`, `split` udskærer en unik `CoreEndpoint` pr. kerne; endepunktet er `Send` men `!Sync`, hvilket sikrer at hver ring kun har én producerende tråd og én forbrugertråd.
- Intrusiv MPSC-indbakke: `MpscInbox<T>` allokere en `#[repr(C)]`-konvolut til hver værdi, hvor link-noden befinder sig i felt nul, så én indbakning kræver kun én boxing-allokering og én venterfri `swap`. Indbakning forøger først den afventende tæller og publicerer derefter linket; genkontrollen af søvnkanten overser ikke elementer, der netop links. Forbrugersiden `try_pop` bruger backoff ved `PopRes::Busy` i stedet for at spinde. Producenter skriver via `MpscPush<'_, T>`, indbakken selv forbliver `!Sync`, og den enkeltforbruger-begrænsning gælder.
- Tre-tilstands søvnkantopvågning: `CoreWakeGate<R>` koordinerer begge sider med de tre tilstande `CORE_RUNNING`, `CORE_SLEEPING` og `CORE_NOTIFIED`. Producenten publicerer først besked, udfører derefter `light_barrier` og læser tilstanden; kun den smalle kant `CORE_SLEEPING -> CORE_NOTIFIED` kalder `RemoteWake` ind i kernen. Forbrugerens `prepare_sleep` går først i sovende tilstand, udfører `heavy_barrier` og genkontrollerer køen; pause tillades kun, hvis der virkelig intet arbejde er. Efter pause returnerer, kalder man `finish_sleep`. `WakeMatrix<R>` gemmer en uafhængig cache-linje-justeret gate pr. kerne, som kan oprettes uafhængigt med `new` eller dele eksekutorerens `CoreState` via `new_with_state`.
- Fjernudførelse af `!Send` futures: `SpawnClient::spawn_on` har begrænsningen `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`; lukningens miljø og output skal overstige tråde, men den future, som lukningen konstruerer på målkernen, kan være `!Send` og indeholde `Rc`, `Cell`, `RefCell`. Målkernen udfører lukningen efter at tråden er trædt ind i `CoreContext`, og scheduler future via `try_spawn_local`; panics fanges og konverteres til `MeshError::TaskPanicked`. Resultatet returneres via `RemoteJoinHandle<T>`, en håndtag baseret på en enkeltværdi atomar slot, som kan afventes i den oprindelige kerne, en tredje kerne eller en eksterne eksekutor; at kassere håndtaget ophæver kun afventingen, ikke opgaven.
- Socket-distribution: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fastlægger kerneantal, ringkapacitet, vågnematrix og valgestrategi; `split` giver én `SockCorePort` pr. kerne samt delte `Arc<CoreLoadTable>` og `Arc<WakeMatrix<R>>`. `CoreLoadTable` er én cache-linje-justeret `AtomicU32` pr. kerne; `SelectPolicy::PowerOfTwo` udfører kun to slappe læsninger og vælger målet i konstant tid, `RoundRobin` bruger en portprivat cursor, og `LeastLoaded` scanner lineært. Hver distribution begynder med at `OwnedConnGuard::acquire` reserverer målbelasteslotet; ved ringfuld, afbrydelse eller lukning ruller konvoluttets destruktion automatisk reservationen tilbage. Målkernen får `AdoptedSock<S>` via `try_recv_from` eller `drain_inbox`; belaste-tællingen holdes, mens socketen er i live, og efter at vagten frigives, reduceres kernens tæller med én og nulstilles, hvis der ingen andre forbindelser er.

## Modulstruktur

- `src/lib.rs`: moduldeklaringer, crate-rod re-eksport, crate-niveau dokumentation og globale lint-begrænsninger.
- `src/error.rs`: de forskellige fejlgrenene for `MeshError` og `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` og pr. kerne endepunkt `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og producenterhåndtag `MpscPush`.
- `src/wake.rs`: `CoreWakeGate`'s tre-tilstandskant og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` og enkeltværdi return-slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: fuldstændig demonstration af fjernudførelse af `!Send` futures og pr. kerne socket-distribution.

## Brugs eksempler

Følgende fuldt kørbart eksempel svarer til `examples/spawn_dispatch.rs`:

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

## Designbaggrund

Tværkerne-kommunikation har to almindelige tilgange: at dele en global kø eller at oprette uafhængige kanaler for hver kernetop. En global kø kræver global synkronisering, og jo flere kerner, jo sværere bliver konkurrencen; uafhængige kanaler begrænser konkurrencen til et par kerner, men slot-hukommelsen for `core_cnt²` ringe kan overstige den faktiske kommunikationsmængde betydeligt. `hio_mesh` bevarer de låsfri egenskaber hos uafhængige kanaler, mens den udskyder slot-allokeringen til første skrivning: den faste omkostning er kun `core_cnt²` ring-hoveder og `core_cnt` vågneporte, mens den faktiske omkostning vokser med de aktive direkterede par. Inaktive kernetoppar allokere hverken slots eller forårsager cache-linje-konkurrence.

Søvnkantens design adresserer den asymmetriske omkostning på de to sider. Producenten udfører kun én `light_barrier` og ét tilstandslag pr. besked; et mål, der er i gang eller allerede notiferet, udløser ikke systemkald. Forbrugeren udfører kun én `heavy_barrier` pr. pause og lukker vinduet for mistet opvågning ved at genkontrollere køen efter at være gået i sovende tilstand. Kun beskeder, der faktisk krydser `CORE_SLEEPING -> CORE_NOTIFIED`, kalder backend-oplevelsen, så højgennemstrømningstierne forbliver i brugertyper, og det er kun de inaktive tider, der betaler kernetid. Porten er uafhængigt cache-linje-justeret pr. kerne, så én producents notifikation ikke invaliderer en nabokerners sovende tilstand.

Socket-placering bruger et power-of-two-valg: hver gang læses kun to kernes slappede tællere, og den lettere vælges – uden global lås og uden atomære snapshots af alle kerner. `CoreLoadTable`'s tællere er hver især uafhængige; valgresultatet er kun en placeringshint, ikke et synkronisationspunkt; den egentlige korrektheit garanteres af `OwnedConnGuard`, som sikrer at ringfuld, afbrydelse og lukning ruller præcis én reservation tilbage ved konvoluttets destruktion. Selector-tilstanden forbliver på den lokale kerne sammen med porten; `PowerOfTwo` og `RoundRobin` kører i konstant tid, `LeastLoaded` scanner lineært.
