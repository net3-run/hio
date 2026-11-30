[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

La interkerna komunikadnivelo de la hio-runtimo, celanta interdividad-memorian multkernan kaj fadeno-ligitan runtimon. Ĝi mantenas por ĉiu kerna paro direktitan unu-producentan unu-konsumantan kanalon, por ĉiu kerno enbotelon en kiu eksteraj produktantoj povas konkure skribi, kaj uzas tri-statan dorman randon por koordoni interkernan vekiĝon.

Supre de la kanaloj kaj enboteloj ĝi provizas du subsistemojn: `SockDispatcher` disdividas la nebinditajn soĉetojn, ricevitaĵojn de la aŭskultanta flanko, laŭ ŝarĝo al diversaj kernoj; `SpawnHub` kreas enbotelojn per kerno kaj dividas ilin en laborantojn kaj klienton, kaj `SpawnClient::spawn_on` liveras `!Send` future-on al specifita kerno por ekzesti. Ambaŭ vojoj transdonas nur posedon, ne komumas taskostaton.

## Kernaj trajtoj

- Laze alokita direktita SPSC-matro: `MeshSpscMatrix::new(core_cnt, ring_cap)` allokas nur `core_cnt²` kapojn de tipo `CachePad<LazySpscRing<T>>`; la slotaro allokas sin nur ĉe la unua skribo. Nedirektitaj paroj sen komunikado kaj nenuzita diagonalo ne okupas slotmemoron. `CachePad` estas 128-bajta alineita sur x86_64 kaj aarch64; najbaraj direktitaj paroj ne reciproke konkuras por kachlinioj. La matro estas `!Sync`; `split` eldonas unikan `CoreEndpoint`-on per kerno; la pinto estas `Send` sed `!Sync`, garantante ke ĉiu ringo havas nur unu produktantan fadeno kaj unu konsumantan fadeno.
- Invazia MPSC-enbotelo: `MpscInbox<T>` allokas por ĉiu valoro unu `#[repr(C)]` enverŝilon, la ligan nodon situantan en kampo nul, do unu enmeto postulas nur unu enverŝilan alokon kaj unu sen-akiran `swap`. Enmeto unue plibonigas la atendan nombrilon kaj poste publikigas la ligon; la reeksplorado de la dorma rando ne forpas ligantan elementon; la konsumanta `try_pop` uzas retroiron ĉe `PopRes::Busy`, ne tukspinas. Produktantoj skribas tra `MpscPush<'_, T>`; la enbotelo mem restas `!Sync`, kaj la unu-konsumanta limo restas valita.
- Tristata dormranda vekado: `CoreWakeGate<R>` kunordigas la du flankojn per la tri statoj `CORE_RUNNING`, `CORE_SLEEPING` kaj `CORE_NOTIFIED`. La produktanto unue publikigas la mesaĝon kaj, post plenumo de `light_barrier`, legas la staton; nur tiu mallarĝa transiro `CORE_SLEEPING -> CORE_NOTIFIED` alvokas `RemoteWake` por eniri la kernon. La konsumanto, en `prepare_sleep`, unue eniras la dorman staton, plenumas `heavy_barrier` kaj poste reekzamenas la vicon; ĝi permesas suspendiĝon nur se vere ne estas laboro, kaj post reveno el suspendiĝo alvokas `finish_sleep`. `WakeMatrix<R>` konservas por ĉiu kerno apartan kaŝlinio-alĝustigitan pordegon; ĝi povas krei staton memstare per `new` aŭ kunhavi la `CoreState` de la plenumilo per `new_with_state`.
- Distanca ekzesto de `!Send` future-oj: la kondicoj de `SpawnClient::spawn_on` estas `F: AsyncFnOnce() -> T + Send + 'static` kaj `T: Send + 'static`; la fermaĵa medio kaj eliro bezonas transiri fadenojn, sed la future, kiu la fermaĵo konstruas en la celta kerno, povas esti `!Send` kaj teni `Rc`, `Cell`, `RefCell`. La celta kerno post kiam la fadeno eniras `CoreContext` ekzestigas la fermaĵon kaj planas la future-on per `try_spawn_local`; paniko kaptoĵas kaj konvertiĝas al `MeshError::TaskPanicked`. La rezulto revenas per `RemoteJoinHandle<T>`; tiu manĝilo bazas sur unuvalora atoma slotaro, povas atendi en la originala kerno, tria kerno aŭ eksteran egzektilon; forigo de la manĝilo nur liberigas atendon, ne nuligas la taskon.
- Soĉeta dissendo: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fiksas la kernnombron, ringkapaciton, vekmatron kaj elektpolitikon; `split` donas por ĉiu keron unu `SockCorePort`-on, komunan `Arc<CoreLoadTable>`-on kaj `Arc<WakeMatrix<R>>`-on. `CoreLoadTable` havas por ĉiu keron unu kachlinio-aligitan `AtomicU32`-on; `SelectPolicy::PowerOfTwo` faras nur du molaĵajn legadojn kaj elektas celon en konstanta tempo; `RoundRobin` uzas pordan privatian kursoron; `LeastLoaded` faras linean esploron. Ĉiu dissendo unue okupas la celan ŝarĝsloton per `OwnedConnGuard::acquire`; ĉe ringplenaĵo, nuligo aŭ fermiĝo la rolo aŭtone retroiras kun la detruo de la enverŝilo. La celta kerno akiras `AdoptedSock<S>`-on per `try_recv_from` aŭ `drain_inbox`; dum la soĉeto vivas, la ŝarĝnombrilo restas; post garda liberigo, la kerna nombrilo malpliiĝas unufoje; ĉe neniu alia konekto, ĝi revenas al nulo.

## Modula strukturo

- `src/lib.rs`: modulaj deklaroj, crate-radiaj reeksportoj, crate-nivela dokumentado kaj globalaj lint-limoj.
- `src/error.rs`: la fiaskbranĉoj de `MeshError` kaj la alinomo `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` kaj la por-kerna pinto `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` kaj la produktanta manĝilo `MpscPush`.
- `src/wake.rs`: la tri-stata rando de `CoreWakeGate` kaj `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` kaj la unuvalora revena slotaro.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` kaj `SelectPolicy`.
- `examples/spawn_dispatch.rs`: kompleta demonstrado de distanca ekzesto de `!Send` future-oj kaj per-kerna soĉeta dissendo.

## Ekzemplo de uzo

La sekva kompleta, elstarigebla ekzemplo korespondas al `examples/spawn_dispatch.rs`:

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

## Dezajna fono

Interkerna komunikado havas du oftajn aproĉojn: komuni globalan vicon aŭ krei independentan kanalon por ĉiu kerna paro. Globala vico postulas globalan sinkroniĝon, kaj pliaj kernoj signifas pli fortan konkuraĵon; independa kanalo limigas la konkuraĵon al unu kerna paro, sed la slotmemoro de `core_cnt²` ringoj povas longe superi la realan komunikan volumon. `hio_mesh` konservas la sen-lukan naturan de la independaj kanaloj, samtempe posteigas la slotalokadon ĝis la unua skribo: la fiksaj kostoj estas nur `core_cnt²` ringkapoj kaj `core_cnt` vekpordoj; la realaj kostoj kreskas kun la aktivaj direktitaj paroj. Malsezaj kernaj paroj nek allokas slotojn nek generas kachlinian konkuraĵon.

La dezajno de la dorma rando celas la nekvalitatan koston de la du flankoj. La produktanto por ĉiu mesaĝo efikas nur unu `light_barrier`-on kaj unu statan legadon; celloj en funkciado aŭ jam avizitaj ne triggeras sisteman alvokon; la konsumanto por ĉiu suspendo efikas nur unu `heavy_barrier`-on kaj per post-dorma vicre-eksplorado fermas la perditan vekiĝfenestron. Nur mesaĝoj vere transirantaj `CORE_SLEEPING -> CORE_NOTIFIED` alvokas la malantaŭan vekiĝon; do la alta-trafluxa vojo restas en uzantospaco, kaj nur la malseza vojo pagas kernalan prezon. La pordoj independente per kerno plenigas kachliniojn; avizo de unu produktanto ne invalidigas la dorman staton de najbaraj kernoj.

Soĉeta lokigo uzas duoblan hazardan elekton: ĉafoje oni legas nur la molaĵajn nombriĝojn de du kernoj kaj elektas la pli malpezan; ne bezonas globalan lokon nek atoman snapŝoton de ĉiuj kernoj. La nombriĝiloj de `CoreLoadTable` estas ĉiuj sendependaj; la elekta rezulto estas nur lokiga indiko, ne sinkroniga punkto; la vera korektajo garantiiĝas de `OwnedConnGuard` – ringplenaĵo, nuligo kaj fermiĝo ĉiuj precize retroiras unufoje okupadon ĉe la detruo de la enverŝilo. La elektora stato restas en la propra kerno kun la pordo; `PowerOfTwo` kaj `RoundRobin` estas de konstanta tempo, `LeastLoaded` faras linean esploron.
