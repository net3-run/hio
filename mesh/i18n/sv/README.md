[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio-runtidets interkärn-kommunikationslager, avsett för delat minne i flerkärniga och trådbundna runtime-miljöer. Det underhåller en riktad enkel-producent-enkel-konsument-kanal per kärnpar, en inkorg per kärna som externa produktenter kan skriva till parallellt, samt koordinerar interkärnvakning via tre tillståndsbaserade sovkantor.

Över kanaler och inkorgar tillhandahålls två subsystem: `SockDispatcher` fördelar obundna socket som mottas på lyssnarsidan till respektive kärna utifrån belastning; `SpawnHub` skapar inkorgar per kärna och delar upp i worker och client, där `SpawnClient::spawn_on` skickar en `!Send`-future till en angiven kärna för exekvering. Båda vägarna överför endast äganderätt och delar inte uppgiftstillstånd.

## Huvudegenskaper

- Latent allokerad riktad SPSC-matris: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokerar endast `core_cnt²` stycken `CachePad<LazySpscRing<T>>`-rubriker; slotsarrayen allokeringar först vid första skrivning. Icke kommunicerande riktade par och oanvända diagonaler reserverar inget slotsminne. `CachePad` är justerad till 128 byte på x86_64 och aarch64, vilket förhindrar att grannpar konkurrerar om cache-rader. Matrisen är `!Sync`, `split` utdelar en unik `CoreEndpoint` per kärna; slutet är `Send` men `!Sync`, vilket garanterar att varje ring har exakt en producerartråd och en konsumenttråd.
- Intrusive MPSC-inkorg: `MpscInbox<T>` allokerar ett `#[repr(C)]`-kuvert per värde, där länknoden ligger i fält noll, så varje inköning kräver endast en paketeringsallokering och en väntefri `swap`. Inköning ökande väntande räknare först och publicerar sedan länken, så sovkants omtillställning missar inte element som länkas; konsumentsidans `try_pop` använder backoff vid `PopRes::Busy` utan att spinnat. Produktenter skriver via `MpscPush<'_, T>`, inkorgen hålls `!Sync`, vilket upprätthåller enkel-konsument-begränsningen.
- Tre-tillstånds sovkant-vakning: `CoreWakeGate<R>` koordinatorar båda sidorna med tillstånden `CORE_RUNNING`, `CORE_SLEEPING` och `CORE_NOTIFIED`. Produktenten publicerar först meddelandet, utför `light_barrier` och läser sedan tillståndet; endast den smala kanten `CORE_SLEEPING -> CORE_NOTIFIED` anropar `RemoteWake` för att gå in i kärnan. Konsumenten anropar `prepare_sleep`, går in i sömntillstånd, utför `heavy_barrier` och omtillställer sedan kön; suspendering är endast tillåten om det verkligen inte finns arbete. Vid återkomst från suspendering anropas `finish_sleep`. `WakeMatrix<R>` sparar en oberoende cache-radjusterad port per kärna, som kan skapas oberoende med `new` eller dela exekverarens `CoreState` med `new_with_state`.
- Fjärr-exekvering av `!Send`-futures: `SpawnClient::spawn_on` kräver `F: AsyncFnOnce() -> T + Send + 'static` och `T: Send + 'static`; stängningsmiljön och utdata måste gå över trådar, men stängningen som skapas i målkärnan får vara `!Send` och innehålla `Rc`, `Cell`, `RefCell`. Målkärnan utför stängningen när tråden går in i `CoreContext` och schemalägger futuren med `try_spawn_local`; panics fångas och konverteras till `MeshError::TaskPanicked`. Resultatet returneras via `RemoteJoinHandle<T>`, som baseras på en en-värdes atomar slots och kan väntas i ursprungskärnan, en tredje kärna eller en extern exekverare; bortkastning av handtaget avbryter endast väntan, inte uppgiften.
- Socket-fördelning: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fastställer kärnantalet, ringkapaciteten, vakningsmatrisen och valstrategin; `split` levererar en `SockCorePort` per kärna, en delad `Arc<CoreLoadTable>` och en `Arc<WakeMatrix<R>>`. `CoreLoadTable` innehåller en cache-radjusterad `AtomicU32` per kärna; `SelectPolicy::PowerOfTwo` utför bara två lösa läsningar och väljer målet på konstant tid, `RoundRobin` använder en portprivat pekar och `LeastLoaded` scannar linjärt. Vid varje fördelning besätter först `OwnedConnGuard::acquire` målets belastningslots, och vid full ring, avbrott eller stängning återsätts automatiskt vid kuvertets förstöring. Målkärnan tar emot `AdoptedSock<S>` via `try_recv_from` eller `drain_inbox`; belastningsräknaren behålls medan socketen är aktiv, och guarden sänker kärnans räknare med en vid släpp, nollställd vid frånvaro av andra anslutningar.

## Modulstruktur

- `src/lib.rs`: moduldeklarationer, crate-rotomexporter, crate-dokumentation och globala lint-begränsningar.
- `src/error.rs`: `MeshError`-felgrenar och `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` och kärnslutet `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` och produktentens handtag `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` tre-tillstånds sovkant och `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` och en-värdes retur-slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` och `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Komplett demonstration av fjrr-exekvering av `!Send`-futures och per-kärna socket-fördelning.

## Användningsexempel

Följande fullt körbart exempel motsvarar `examples/spawn_dispatch.rs`:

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

## Designbakgrund

Interkärn-kommunikation har två vanliga ansatser: dela en global kö, eller bygga oberoende kanaler per kärnpar. Delad kö kräver global synkronisering, och ju fler kärnor desto högre är konkurrensen; oberoende kanaler begränsar konkurrensen till ett kärnpar, men slotsminnet för `core_cnt²` ringar kan med lätthet överstiga den faktiska kommunikationsvolymen. `hio_mesh` bevarar oberoende kanalers låsfria egenskap och förskjuter samtidigt slots-allokering till första skrivning: den fasta kostnaden är endast `core_cnt²` ringrubriker och `core_cnt` vakningportar, medan den faktiska kostnaden växer med antalet aktiva riktade par. Inaktiva kärnpar allokerar inga slots och orsakar ingen cache-radkonkurrens.

Sovkantsdesignen riktas mot att båda sidornas kostnader är asymmetriska. Produktenten utför en `light_barrier` och ett tillståndsläsning per meddelande; aktiva eller redan notifierade mål utlöser inget systemsamtal. Konsumenten utför en `heavy_barrier` per suspendering och täcker läckfönstret för försvunnen vakning genom att omtillställa kön efter inträde i sömntillstånd. Endast meddelanden som faktiskt korsar `CORE_SLEEPING -> CORE_NOTIFIED` anropar bakändes vakning, så hög genomströmning behålls i användarläget och endast idle-vägen betalar kärnkostnaden. Portarna fylls oberoende per cache-rad per kärna, så en produktentens notifikation invalidarar inte grannkärnans sömntillstånd.

Socket-placering använder sekundärt slumpval: varje läsning hämtar endast två kärnors lösa räknare och väljer den lättare, utan global lås eller atomar snapshot för alla kärnor. `CoreLoadTable`-räknarna är oberoende var för sig; valresultatet är en placeringssamtycke snarare än en synkronisationpunkt. Faktisk korrektets säkerställs av `OwnedConnGuard`, och full ring, avbrott samt stängning återsätts exakt en besättning vid kuvertets förstöring. Selektorns tillstånd stannar i porten på kärnan; `PowerOfTwo` och `RoundRobin` är konstant tid, medan `LeastLoaded` är linjär skanning.
