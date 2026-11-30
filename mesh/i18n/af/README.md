[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Die kruiskern-kommunikasielag van die hio-uitvoertyd, ontwerp vir gedeelde-gheugtevele-kern- en draad-gebonden uitvoertyes. Dit handhaaf vir elke kernpaar 'n gerigte enkel-produksieur-enkel-konsumpsieur-kanaal, handhaaf vir elke kern 'n inkassie waardeur eksterne produksieurs gelyktydig skryf, en koördineer kruiskern-wekkings met 'n drie-toestandsluidrand.

Dit bied twee substelsels bo die kanale en inkassies: `SockDispatcher` verdeel ongeboande sokkels wat op die luisterkant ontvang word volgens laas na die kerne; `SpawnHub` stel inkassies per kern op en verdeel dit in werker en kliënt, en `SpawnClient::spawn_on` verstuur 'n `!Send`-toekoms na 'n gespesifiseerde kern vir uitvoering. Beide pade oordra slegs eienaarskap en deel nie taaktoestand nie.

## Kernkenmerke

- Versuimlingsgedeelde gerigte SPSC-matriks: `MeshSpscMatrix::new(core_cnt, ring_cap)` toeken slegs `core_cnt²` `CachePad<LazySpscRing<T>>`-koppe; die sleuteltegels word slegs by die eerste skrywing toegewen. Gerigte pare wat nie kommunikeer nie en ongebruikte diagonalë beslaan geen sleuteltelem geheue nie. `CachePad` word op x86_64 en aarch64 in 128-byt lynge uitgelyn, sodat aangrensende gerigte pare nie om gheugte-lyne veg nie. Die matriks is `!Sync`; `split` skeur per kern 'n unieke `CoreEndpoint` uit; die eindpunte is `Send` maar `!Sync`, wat verseker dat elke ring slegs een produksieur-draad en een konsumpsieur-draad het.
- Invassies MPSC-inkassie: `MpscInbox<T>` toeken vir elke waarde 'n `#[repr(C)]`-hulpend; die skakelknelpunt is in veld nul, dus is daar slegs een verpakkingstoeken en een waglose `swap` per inry. Inry verhoog eers die wagtegetal en publiseer dan die skakel, sodat die herkontrole op die luidrand die element wat geskakel word nie mis nie; die konsumpsiekant se `try_pop` gebruik aftrek by `PopRes::Busy` en draai nie in lus nie. Die produksieur skryf deur `MpscPush<'_, T>`; die inkassie bly self `!Sync`, en die enkel-konsumpsieurbeperking hou stand.
- Drie-toestandsluidrand-wekking: `CoreWakeGate<R>` koördineer beide kante met die drie toestande `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Die produksieur publiseer eers die boodskap, voer `light_barrier` uit en lees dan die toestand; slegs die smalle `CORE_SLEEPING -> CORE_NOTIFIED`-rand roep `RemoteWake` aan om die kern in te kom. Die konsumpsieur `prepare_sleep` tree eers in die luidtoestand, voer `heavy_barrier` uit, herbeoordeel dan die ry; slegs as werkliklik geen werk is nie word skorsing toegelaat; na skorsing se terugkeer word `finish_sleep` aangeroep. `WakeMatrix<R>` bewaar vir elke kern 'n onafhanklike, gheugte-lyngelynde poort; dit kan met `new` onafhanklik opgestel word of met `new_with_state` die uitvoertyd se `CoreState` deel.
- Verre-uitvoering van `!Send`-toekoms: `SpawnClient::span_on` se beperkings is `F: AsyncFnOnce() -> T + Send + 'static` en `T: Send + 'static`; die sluitomgewing en uitset moet oor draads oordra, maar die toekoms wat binne die teiken-kern opgebou word kan `!Send` wees en kan `Rc`, `Cell`, `RefCell` hou. Die teiken-kern voer die sluiting uit nadat die draad `CoreContext` binnegaan en skeduleer die toekoms met `try_spawn_local`; 'n paniek word gevang en omgeskakel na `MeshError::TaskPanicked`. Die resultaat word via `RemoteJoinHandle<T>` teruggegee; die handvat is op 'n enkelwaard-atomiese sleutelgeel gebaseer en kan in die oorspronklike kern, 'n derde kern of 'n eksterne uitvoertyd afgewag word; die handvat gooi los slegs die wag op, die taak word nie gekanselleer nie.
- Sokkel-verdeling: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` vasgestel die kerngetal, ringkapasiteit, wekkingsmatriks en keusestrategie; `split` gee per kern 'n `SockCorePort`, 'n gedeelde `Arc<CoreLoadTable>` en 'n `Arc<WakeMatrix<R>>`. `CoreLoadTable` bied per kern 'n gheugte-lyngelynde `AtomicU32`; `SelectPolicy::PowerOfTwo` doen slegs twee ontspanne lees en kies binne konstante tyd die teiken, `RoundRobin` gebruik 'n poort-privaat wyser, `LeastLoaded` doen 'n lineêre deurkrag. Elke verdeling word eers deur `OwnedConnGuard::acquire` die teiken-laassleutel beset; as die ring vol is, gekanselleer of gesluit word, word dit outomaties teruggedra by die hulpend se ontbinding. Die teiken-kern verkry `AdoptedSock<S>` deur `try_recv_from` of `drain_inbox`; tydens die sokkel se lewensduur bly die laasgetal gehandhaaf; na die wag se vrystelling word daardie kern se getal met een verminder, en na nul teruggebring as geen ander skakel bestaan nie.

## Modulestruktuur

- `src/lib.rs`: moduleverklarings, crate-wortel-heruitvoere, crate-vlak-dokumentasie en globale lint-beperkings.
- `src/error.rs`: `MeshError` se verskeie misluk-aksies en die `Result<T>`-alias.
- `src/spsc.rs`: `MeshSpscMatrix` en die per-kern eindpunt `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` en die produksieur-handvat `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` se drie-toestandsrand en `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` en die enkelwaarde-terugvoersleutelgeel.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` en `SelectPolicy`.
- `examples/spawn_dispatch.rs`: volledige demonstrasie van verre-uitvoering van `!Send`-toekoms en per-kern sokkelverdeling.

## Gebruiksforspieel

Die volgende volledig loopbare voorbeeld het ooreen met `examples/spawn_dispatch.rs`:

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

## Ontwerp-agtergrond

Kruiskern-kommunikasie het twee algemene benaderings: 'n globale ry gedeel, of onafhanklike kanale vir elke kernpaar opgestel. 'n Gedeelde ry vereis globale sinkronisasie; hoe meer kerne, hoe swaarder die omstrede. Onafhanklike kanale beperk die omstrede tot tussen een kernpaar, maar die slot-geheue vir `core_cnt²` ringe kan ver bo die werklike kommunikasievolume wees. `hio_mesh` behou die sluitelose aard van onafhanklike kanale terwyl dit die slot-toekenning uitstel tot die eerste skrywing: die vasligte koste is slegs `core_cnt²` ringkoppe en `core_cnt` wekkingspoorte; die werklike koste groei saam met die aktiewe gerigte pare. Vrye kernpare toeken nog nie slotte nie en veroorsaak ook nie gheugte-lynoomstrede nie.

Die luidrand-ontwerp is gerig op die koste-asimmetrie aan beide kante. Die produksieur voer per boodskap slegs een `light_barrier` en een toestandlees uit; 'n teiken wat hardloop of reeds kennisgewe is, aktiveer geen stelselaanrope nie; die konsumpsieur voer per skorsing slegs een `heavy_barrier` uit en sluit met die ry-herbeoordeeling na inluiding die verlore-wekkingvenster. Slegs die boodskap wat werklik `CORE_SLEEPING -> CORE_NOTIFIED` oorskry, roep die agterkant-wekking aan; die hoë-dwelspoed-pad bly dus in gebruikersstate, en die vrye-pad betaal slegs die kernkoste. Die poorte word per kern as onafhanklike gheugte-lyne gevul, sodat een produksieur se kennisgewing nie die aangrensende kern se luidtoestand vervaal nie.

Sokkel-plasing gebruik 'n sekondêre ewekansige keuse: elke keer word slegs twee kerne se ontspanne tellers gelees en die ligter een gekies; geen globale sleutel word benodig nie, en ook geen atomaire momentopname van alle kerne nie. `CoreLoadTable` se tellers is elkeen onafhanklik; die keuse-uitslag is slegs 'n plaasingswenk en nie 'n sinkronisasiepunt nie; werklike korrektheid word deur `OwnedConnGuard` verseker, en ringvol, kansellasie en sluiting rol presies een besetting terug by die konvul se ontbinding. Die selektor se toestand bly saam met die poort op die plaaslike kern; `PowerOfTwo` en `RoundRobin` is konstante tyd, `LeastLoaded` is 'n lineêre deursoek.
