[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Interkjernekommikasjonslag for hio-runtime, retta mot delt-minne-fleirkjerner og trådbundne runtime. For kvart kjernepar vedlikeheldt det ei riktig einprodusent-einforbrukar-kanal, for kvar kjerne ei innboks som eksterne produsentar kan skrive koncurrent i, og koordinerar vekking mellom kjernar med tredelte sovekantar.

To delsystem yttast over kanalar og innbokser: `SockDispatcher` fordeler ubundne sokkar mottatte på lyttesida ut til kjernene etter last; `SpawnHub` etablerer innbokser per kjerne og deler dei i worker og client, der `SpawnClient::spawn_on` leverer `!Send`-futurar til ei spesifikk kjerne for utføring. Begge vegane ber berre eigedomsrett og deler ikkje oppgåvesituasjon.

## Kjernetrekk

- Riktig SPSC-matrise med latent allokering: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokerer berre `core_cnt²` `CachePad<LazySpscRing<T>>`-hovud, medan posisjonsarrayen vert allokerert ved første skrive. Ubrukte riktige par og ubrukte diagonalar tek ikkje posisjonsminne. `CachePad` er 128-byte justert på x86_64 og aarch64, slik at nabopar ikkje konkurrerer om kasselinjer. Matrisa er `!Sync`, `split` deler ut einskilte `CoreEndpoint` per kjerne; endepunktet er `Send` men `!Sync`, noko som sikrar at kvar ring har berre eitt produsenttråd og eitt forbrukartråd.
- Intrusiv MPSC-innboks: `MpscInbox<T>` allokerer ein `#[repr(C)]`-konvolutt for kvar verdi, lenkeliggjet ligg i felt null, slik at kvar innføring krev berre éin pakningsallokering og éin låsfri `swap`. Innføring aukar først ventande teljar før den publiserer lenkjen, slik at omgjevinga av sovekanten ikkje mistar element i lenking. Forbrukars `try_pop` bruker backoff ved `PopRes::Busy`, ikkje tomloop. Produsent skriv via `MpscPush<'_, T>`, innboksa i seg sjølv er `!Sync`, ein-forbrukar-kravet held.
- Tredelt sovekant-vekking: `CoreWakeGate<R>` koordinerer begge sidene med dei tre tilstandane `CORE_RUNNING`, `CORE_SLEEPING` og `CORE_NOTIFIED`. Produsent publiserar først meldinga, utfører `light_barrier` og les deretter tilstanden; berre den smale `CORE_SLEEPING -> CORE_NOTIFIED`-kanten kallar `RemoteWake` inn i kjernen. Forbrukar går først i sovetalstand i `prepare_sleep`, utfører `heavy_barrier`, og sjekkar køa om, berre dersom det ikkje er noko å gjere hengje; etter hengjereturtur kallar ein `finish_sleep`. `WakeMatrix<R>` lagrar eitt einskildt kasselinjejustert port per kjerne, kan byggjast uavhengig med `new` eller dele utførarar `CoreState` med `new_with_state`.
- Fjernutføring av `!Send`-futurar: Restriksjonen til `SpawnClient::spawn_on` er `F: AsyncFnOnce() -> T + Send + 'static` og `T: Send + 'static`, lukkemiljø og utgang må over trådar, futuren konstruert i målkjernen kan vere `!Send` og halde `Rc`, `Cell`, `RefCell`. Målkjernen utfører lukkaen etter at tråden har gått inn i `CoreContext`, og planlegg futuren med `try_spawn_local`; panikk fangast og konverterast til `MeshError::TaskPanicked`. Resultatet returnerast via `RemoteJoinHandle<T>`, handtaket er basert på ei einsverdig atomar posisjon og kan ventast på i opphavskjernen, ein tredje kjerne eller ein ekster utførar; å kaste handtaket sløyter berre ventinga, ikkje oppgaven.
- Sokkfordeling: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fastleggjer kjernetal, ringkapasitet, vekkingmatrise og valstrategi; `split` gir eitt `SockCorePort` per kjerne, delt `Arc<CoreLoadTable>` og `Arc<WakeMatrix<R>>`. `CoreLoadTable` har eitt kasselinjejustert `AtomicU32` per kjerne; `SelectPolicy::PowerOfTwo` gjer berre to slappe lesingar og vel målet i konstant tid, `RoundRobin` brukar eitt privat peiker per port, `LeastLoaded` skannar lineært. Kvar fordeling startar med at `OwnedConnGuard::acquire` opnar målet sin lasteposisjon; ved full ring, avbrott eller stengje, tilbakefører konvolutt-deskonstruksjonen automatisk. Målkjernen mottar `AdoptedSock<S>` via `try_recv_from` eller `drain_inbox`; lasteteljaren blir halden medan sokken lever, vaktordet minkar denne kjernene med eitt etter frigjeving, og nullstiller når det ikkje er andre tilkoblingar.

## Modullag

- `src/lib.rs`: Modullag, crate-rot-omeksporteringar, crate-nivå dokumentasjon og globale lint-restriksjonar.
- `src/error.rs`: Dei ulike feilgrenene til `MeshError` og `Result<T>`-aliaset.
- `src/spsc.rs`: `MeshSpscMatrix` og kjerneendepunkt `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` og produsenthandtak `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` med tredelt kant og `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` og einsverdig returposisjon.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` og `SelectPolicy`.
- `examples/spawn_dispatch.rs`: Full demonstrasjon av fjernutføring av `!Send`-futurar og per-kjerne sokkfordeling.

## Bruksdøme

Følgjande fullt køyrbare døme samsvarar med `examples/spawn_dispatch.rs`:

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

## Bakgrunn i designet

To vanlege tilnærmingar til interkjernekommikasjon: dele eitt globalt kø, eller etablere einskilde kanalar for kvart kjernepar. Delt kø krev global samordning, fleir kjernar gjev meir konkurranse; einskilde kanalar avgrensar konkurransen til eit kjernepar, men posisjonsminnet for `core_cnt²` ringer kan vera langt over faktisk kommunikasjon. `hio_mesh` held låsfrie eigenskapane ved einskilde kanalar, samtidig som posisjonsallokering blir utsen til første skrive: faste kostnad er berre `core_cnt²` ringhovud og `core_cnt` vekkingport, faktisk kostnad aukar med aktive riktige par. Inaktive kjernepar allokerer ikkje posisjonar og skaper ikkje kasselinjekonkurranse.

Sovekant-designet adresserer asymmetriske kostnader på dei to sidene. Produsent gjer berre éin `light_barrier` og éin tilståndslesing per melding; køyrande eller allereie varslede mål gjev ikkje systemkall. Forbrukar gjer berre éin `heavy_barrier` per hengje, og omgjevinga av køa etter innføring i sovetalstand lukkar vindauget for mista vekking. Berre meldingar som faktisk kryssar `CORE_SLEEPING -> CORE_NOTIFIED`-kanten kallar backend-vekking, slik at høg-throughput-vegen held seg i brukarrom medan tomvegen påfører kernekostnad. Portane fyller einskilde kasselinjer per kjerne, eitt produsentvarsel gjer ikkje nabokjernen sin sovetalstand ugyldig.

Sokkplasering brukar kvadratisk tilfeldig val: kvar gong les ein berre to kjernar sine slappe tal og vel den letteste; ingen global lås, ingen atomar snapshots over alle kjernar. `CoreLoadTable` si teller er kvar for seg, valresultatet er berre ein plasseringshint, ikkje ein samordningspunkt; eigentleg korrektheit sikrast av `OwnedConnGuard`, full ring, avbrott og stengje tilbakefører nøyaktig éin opning ved konvolutt-deskonstruksjon. Selektor-tilstanden heldst i kjernen med porten, `PowerOfTwo` og `RoundRobin` er konstant tid, `LeastLoaded` er lineær skanning.
