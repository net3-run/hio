[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Kjerneovergangskommunikasjonslaget i hio-runtimeen, designet for delte minneposter med flere kjerner og trådbundne kjørerunder. Det vedlikeholder en rettet enprodusent-enforbrukerkanal for hvert kjernepar, en mottakskasse per kjerne der eksterne produsenter kan skrive samtidige, og koordinerer kjerneovergangsvækking ved hjelp av en treetatssøvnrand.

Over kanaler og mottakskasser tilbys to undersystemer: `SockDispatcher` fordeler ubundne sokler mottatt på lyttesiden til kjernene etter last; `SpawnHub` etablerer mottakskasser per kjerne og deler dem opp i worker og client, der `SpawnClient::spawn_on` leverer en `!Send`-future til en spesifikk kjerne for utføring. Begge veiene overfører kun eierskap og deler ikke oppgavetilstand.

## Kjernefunksjoner

- Utsatt tildeling av rettet SPSC-matrise: `MeshSpscMatrix::new(core_cnt, ring_cap)` tildeler bare `core_cnt²` stikkord av type `CachePad<LazySpscRing<T>>`, mens plassen for innholdslisten først tildelles ved første skriving. Rettede par som ikke kommuniserer og ubrukte diagonalpunkter okkuperer ikke innholdsplasser. `CachePad` er 128 bytes justert på x86_64 og aarch64, slik at naborettede par ikke konkurrerer om cachelinjer. Matrisen er `!Sync`, og `split` kutter ut en unik `CoreEndpoint` per kjerne; endepunktet er `Send` men `!Sync`, noe som garanterer at hver ring bare har én produsenttråd og én forbrukertråd.
- Invasiv MPSC-mottakskasse: `MpscInbox<T>` tildeler en `#[repr(C)]`-konvolutt for hver verdi, der koblingsnoden ligger ved felt null, slik at hver innlevering kun krever én pakketildeling og én ventefri `swap`. Innlevering øker først den ubehandlede telleren før den publiserer koblingen, slik at omprøving av søvnranden ikke går glipp av elementer som er i ferd med å kobles. Forbrukerens `try_pop` bruker backoff ved `PopRes::Busy` i stedet for å spinkle. Produsenter skriver via `MpscPush<'_, T>`, mottakskassen forblir `!Sync`, og den enkelte forbruker-begrensningen opprettholdes.
- Treetatssøvnrand-vækking: `CoreWakeGate<R>` koordinerer begge sidene med tre tilstander: `CORE_RUNNING`, `CORE_SLEEPING` og `CORE_NOTIFIED`. Produsenten publiserer først meldingen, utfører en `light_barrier` og leser tilstanden; bare den smale randen fra `CORE_SLEEPING -> CORE_NOTIFIED` utløser `RemoteWake` inn i kjernen. Forbrukerens `prepare_sleep` går først inn i sovnetilstand, utfører en `heavy_barrier`, og omprøver køen – bare ved faktisk tom kø tillates å senke; ved returnering fra senking kalles `finish_sleep`. `WakeMatrix<R>` lagrer en uavhengig cachelinjjustert gate per kjerne, kan opprettes uavhengig med `new`, eller dele kjørerens `CoreState` med `new_with_state`.
- Fjernutføring av `!Send`-futures: begrensningen for `SpawnClient::spawn_on` er `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`; lukkens kontekst og utdata må overføres tverrgjennom tråder, men fremtiden som lukken bygger i målkjernen kan være `!Send` og inneholde `Rc`, `Cell` eller `RefCell`. Målkjernen utfører lukken når tråden går inn i `CoreContext`, og planlegger fremtiden med `try_spawn_local`; panics fanges og konverteres til `MeshError::TaskPanicked`. Resultatet returneres via `RemoteJoinHandle<T>`, en handle basert på en enverdig atomar plass, som kan ventes på i originalkjernen, en tredjekjerne eller en ekstern kjører; å kaste handelen avbryter bare vetingen, ikke oppgaven.
- Sokkeldistribusjon: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fikser antall kjerner, ringkapasitet, våkingsmatrise og valgpolicy; `split` gir en `SockCorePort` per kjerne, en delt `Arc<CoreLoadTable>` og en `Arc<WakeMatrix<R>>`. `CoreLoadTable` har en cachelinjjustert `AtomicU32` per kjerne; `SelectPolicy::PowerOfTwo` utfører bare to slappe lesninger og velger målet i konstant tid, `RoundRobin` bruker en portprivat peker, og `LeastLoaded` scanner lineært. Hver distribusjon begynner med at `OwnedConnGuard::acquire` reserverer målets lastplass; ved full ring, avbryting eller lukking tilbakestilles automatisk ved konvoluttets destruksjon. Målkjernen mottar `AdoptedSock<S>` via `try_recv_from` eller `drain_inbox`; lasttellingen holdes så lenge sokkelen er aktiv, og ved at vaktmannen frigis dekres telleren for kjernen med én, tilbake til null når ingen andre tilkoblinger finnes.

## Modullag

- `src/lib.rs`: modullerkåring, rot-omutgivelse for crate, crate-dokumentasjon og globale lint-begrensninger.
- `src/error.rs`: de ulike feilgrenene i `MeshError` og `Result<T>`-aliaset.
- `src/spsc.rs`: `MeshSpscMatrix` og per-kjerne-endepunktet `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og produsenthandelen `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` treetatssøvnrand og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` og enverdig returplass.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: komplett demonstrasjon av fjernutføring av `!Send`-futures og per-kjerne sokkeldistribusjon.

## Bruksekspler

Følgende komplette kjørbar eksempel tilsvarer `examples/spawn_dispatch.rs`:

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

## Designbakgrunn

Det finnes to vanlige tilnærminger til kjerneovergangskommunikasjon: dele en global kø, eller etablere uavhengige kanaler for hvert kjernepar. En delt kø krever global synkronisering, og jo flere kjerner, desto hardere er konkurransen; uavhengige kanaler begrenser konkurransen til ett kjernepar, men plassen for `core_cnt²` rings innholdslistene kan overstige faktisk trafikk betydelig. `hio_mesh` beholder den låsløse egenskapen ved uavhengige kanaler, men utsetter tildelingen av innholdsplasser til første skriving: den faste kostnaden er bare `core_cnt²` ringstikkord og `core_cnt` våkningsgater, mens den faktiske kostnaden vokser med antall aktive rettede par. Inaktive kjernepar tildeler ingen plassen og skaper ingen cachelinjekonkurranse.

Søvnranddesignet adresserer asymmetrisk kostnad på begge sider. Produsenten utfører bare én `light_barrier` og én tilstandslesning per melding; kjører eller allerede varslet mål utløser ingen systemkall. Forbrukeren utfører bare én `heavy_barrier` per senking, og omprøvingen av køen etter innføring i sovnetilstand lukker vinduet for tapt vekking. Bare meldinger som faktisk krysser fra `CORE_SLEEPING -> CORE_NOTIFIED` utløser bakgrunnsvekking, slik at høygjennomstrømningens vei forblir i brukersiden, mens den inaktive veien bærer kjernekostnaden. Gatene er fyllt per kjerne med uavhengige cachelinjer, slik at en produsents varsling ikke invaliderer nabokjernens sovnetilstand.

Sokkelplassering bruker tilfeldig valg på to steg: hver gang leser man bare to kjerneers slappe telling og velger den letteste, uten global lås eller atomar snapshot av alle kjerner. `CoreLoadTable`-tellerne er uavhengige per kjerne; valget er bare en plasseringshint, ikke et synkroniseringspunkt. Korrekt utøvelse sikres av `OwnedConnGuard`; full ring, avbryting og lukking tilbakemeldes nøyaktig én reservasjon ved konvoluttets destruksjon. Selectorens tilstand forblir på kjernen med porten; `PowerOfTwo` og `RoundRobin` er konstant tid, `LeastLoaded` er lineær scanning.
