# hio_mesh

Tebeqeya ragihandina nav-navokî ya demxaneya hio, ji bo pircarokên bîra hevpar û demxaneya girêdayî têlan. Ew ji bo her cotek navokan kanaleke arastekirî ya yek-hilberîner-yek-xerîkar diparêze, ji bo her navokê qutiyeke têketinê ya ku hilberînerên derveyî dikarin bi hevdemî tê de binivîsin diparêze, û bi qiraxa xewê hişyarkirina nav-navokî hevrêz dike.

Li ser kanalan û qutiyên têketinê sê bingehavên pergalî peyda dike: `SockDispatcher` soketên negirêdayî yên ku aliyê guhdarîkirinê wergirtiye li gor ar barkêşiyê li navokan belav dike; `SpawnHub` li gorî navokan qutiyên têketinê ava dike û wan di navbera worker û client de parçe dike, `SpawnClient::spawn_on` pêşeroja `!Send` dişîne navoka diyarkirî ji bo pêkanînê; `Sharded<T>` ji bo her navokê li ser têleke taybet yek nimûneya xizmetguzariya `!Send` digire û dergeha gazîkirina nav-navokî pêşkêş dike. Ev rêgeh tenê xwedanîtiyê derbas dikin, rewşa peywiran bi hevpar nakin.

## Taybetmendiyên sereke

- Matriksa SPSC ya yekreşî ya xwezê-destnîşankirî: `MeshSpscMatrix::new(core_cnt, ring_cap)` tenê `core_cnt²` serekan `CachePad<LazySpscRing<T>>` destnîşan dike, rêza cihan tenê dema nivîsana yekem destnîşan dibe. Cotên yekreşî yên ne-wehêşandî û şûnîyên ne-bikaranî cihê bîranînê nagirin. `CachePad` li ser x86_64 û aarch64 li gorî 128 bayt rêz dibe, cotên yekreşî yên nêzîk hev ji rêza kachê re raket nakin. Matriks `!Sync` e, `split` ji bo her coreê `CoreEndpoint`ekê yekta vedike; dawiyê rêyê `Send` e lê `!Sync` e, û garantî dike ku her heringe tenê yek threada hêberê û yek threada xwendarê hebe.
- Qutiya têketinê ya MPSC ya bê-sindoq û perçekirî: `MpscInbox<T>` rasterast nirxan bi `hio_queue::MpscSeg<T>` diparêze, beriya yekem rêzkirinê cîh veqetîne, herika aram bi blokên 64 xelekî ji nû ve bikar tîne û du blokên rezerv diparêze, ji bo her peyamê sindoqê bikar nayne. Berî rêzkirinê `pending_cnt.fetch_add(1, Release)` paşê nirxê dinivîse, lêhûrbûna ji nû ve ya qiraxa xewê hêmanên ku têne weşandin winda nake; `try_pop` piştî derxistinê `fetch_sub(1, AcqRel)` dike, dema rastê hêmaneke cî girtî lê neweşandî tê re, li şûna vala dizîvire; `trim_spare` dikare blokên rezerv vegerîne. Hilberîner bi `MpscPush<'_, T>` dinivîsin, qutî bi xwe `!Sync` dimîne, me rcbenda yek-xerîkar pêk tê.
- Hişyarkirina qiraxa xewê: `CoreWakeGate<R>` bi çar rejîmên `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` her du aliyan hevrêz dike, makîneya rejîmê `hio_queue::SleepGate` ji nû ve bikar tîne, û bi cîbicîker û pêkhateyên din ên hio re heman qiraxa Dekker digire. Hilberîner pêşî peyamê weşan dike, piştî pêkanîna `light_barrier` rejîmê dixwîne; tenê ev qiraxa teng a `CORE_SLEEPING -> CORE_PENDING` `RemoteWake` gazî dike da ku bikeve nav kernel, piştî qebûla paşve `CORE_NOTIFIED` tê danîn. Hilberînerê ku rastî `CORE_PENDING` tê li benda qerara vê destnîşanê disekine, daxwaza negotî wek agahdarkirî nayê hesibandin; heke hişyarkirin têk çû qirax tê vegerandin `CORE_SLEEPING`, hilberînerê paşê (an jî bangehê dîsa diceribîne) wê ji nû ve hişyarkirinê dest pê dike. Xerîkar `prepare_sleep` pêşî dikeve rewşa xewê (ev erk bi xwe nûvekirina tampona nivîsê ya tevahiya prosesê tîne), paşê rêzê ji nû ve saxt dike, tenê dema bi rastî kar tune destûrê rawestanê dide; piştî vegera rawestanê `finish_sleep` gazî dike. `WakeMatrix<R>` ji bo her navokê dergeheke serbixwe ya hevrêzkirî bi xeta kaşê diparêze, dikare bi `new` rewşa serbixwe ava bike, an jî bi `new_with_state` `CoreState` ya cîbicîker parve bike.
- Pêkanîna dûr a pêşeroja `!Send`: kendûra `SpawnClient::spawn_on` `F: AsyncFnOnce() -> T + Send + 'static` û `T: Send + 'static` ye, jîngeha closure û encam divê di nav têlan de derbas bibin, pêşeroja ku closure di navoka armanc de ava dike dikare `!Send` be, dikare `Rc`, `Cell`, `RefCell` di destên xwe de bigire. Navoka armanc piştî ku têl dikeve `CoreContext` closure bicîh tîne û bi `try_spawn_local` pêşerojê bi rê ve dibe; panic tê girtin û tê guhastin bo `MeshError::TaskPanicked`. Encam bi `RemoteJoinHandle<T>` tê vegerandin, ev destpêk li ser kanala yek-nirxê ya bê-kilit a `hio_queue::Oneshot` e, navoka armanc dema encamê weşan dike kilîkê datîne, dikare li navoka eslî, navoka sêyem an di pêkanînerê derveyî de bisekine; avêtina destpêkê tenê sekinînê radike, kar betal nake.
- Konteynera perçekirina simetrîk: `Sharded<T>` ji bo her navokê li ser têleke taybet yek nimûneya xizmetguzariya `!Send` çêdike, `invoke_on` / `invoke_on_all` / `map_reduce` gazîkirina nav-navokî dikin û encaman berhev dikin, `stop` pêşî peywiran vedike paşê yeko yeko wan vedigerîne. `invoke_on` tenê carekê hişyarkirinê dişîne: piştî ku peywir dikeve rêzê, dîzîya xwe ya hişyarkirinê ya kokê hem pêşeroja armanc nîşan dike hem jî xelekê hişyar dike; xeleka perçekirinê û sînyala sekinînê heman çala hişyarkirinê ya bê-kilit parve dikin, dema guheztina hişyarkirinê ya kevnar tenê qutiya kevnar dikeuxe lîsteya teqawidiyê, û li benda hilweşîna çalê dimîne paşê berde. `start_with_arg` pîvanên her navokê werdigire, `start_with_enter` piştî avakirina ajotinê parêzvaneke têketinê saz dike ku bi têla kar re dijî û heta derkeve dimîne, hem `init` hem jî hemû gazîkirin digire; `start_with_enter_tick` pêkanînerê perçekirinê wekî pîvana wextê ya demxaneya bangeh tê dihêle.
- Belavkirina soketan: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` hejmara navokan, kapasîteya xelekê, matrixa hişyarkirinê û polîtîkaya hilbijartinê sabît dike, `split` ji bo her navokê yek `SockCorePort`, `Arc<CoreLoadTable>` ya hevpar û `Arc<WakeMatrix<R>>` dide. `CoreLoadTable` ji bo her navokê yek `AtomicU32` ya bi xeta kaşê hevrêzkirî ye; `SelectPolicy::PowerOfTwo` tenê du xwendinên sist dike û di demeke sabît de armancê hildibijêre, `RoundRobin` nîşaneka taybet a portê bikar tîne, `LeastLoaded` lêgerîna xêzkî dike; çavkaniya rasthatî `fastrand::Rng` e, çewder bi bangeh tê dayîn. Ji bo her belavkirinê pêşî `OwnedConnGuard::acquire` çala barkêşiya armanc dagir dike, dema xelek tijî bibe, were betalkirin an girtin, bi hilweşîna zerfê re bixweber vedigere. Navoka armanc bi `try_recv_from` an `drain_inbox` `AdoptedSock<S>` digire, heya soket bijî hejmara barkêşiyê dimîne, piştî berdana parêzgehê hejmara wî navokê yek kêm dike, dema pêwendiyên din tune bibe sifir.

## Sazkirina pelan

- `src/lib.rs`: daxwazên modulan, derxistin-dubareya kokê crateê, belgekirina asta crateê û sînorkirinên lint-a giştî.
- `src/error.rs`: her şûbeke mecbûrê `MeshError` û navguyînê `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` û dawiyê rêyê ya her coreê `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` û destxweşa hêberê `MpscPush`.
- `src/wake.rs`: qiraxa çar-rejîm a `CoreWakeGate` û `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` û `RemoteJoinHandle` a li ser bingehê `hio_queue::Oneshot`.
- `src/sharded.rs`: konteynera perçekirina simetrîk `Sharded<T>`, destpêkirina du-qonaxî û jiyana parêzgeha têketinê.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` û `SelectPolicy`.
- `examples/spawn_dispatch.rs`: nîşandana tevahî ya serkirina futurên `!Send` yên dûr û belavkirina soketan li gorî corean.

## Bikaranîn û navrû

Mînakê jêrîn yê tevahî û pêkanîn-dibê li `examples/spawn_dispatch.rs` tê veqetandin:

```rust
//! Di navoka kar de pêşeroja `!Send` bimeşîne, û soketan di nav navokên mesh de belav bike.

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

/// Navoka kar a ku wedestê dûr werdigire.
const SPAWN_CORE: usize = 0;

/// Hejmara soketan ku ji belavker re têne dayîn.
const CONN_CNT: usize = 16;

/// Hejmara navokên ku belavker dihewîne.
const CORE_CNT: usize = 3;

/// Kapasîteya xelekê: her soketek belavkirî dikare were hilanîn, ji ber dagirtina rêzê venagere.
const RING_CAP: usize = CONN_CNT;

/// Budceya kar û peywiran ji bo her dora têla kar.
const BUDGET: usize = 32;

/// Soketa xêzkî ya simulasyonê: ne `Copy` ye, ji ber vê yekê dema belavkirinê wek danasînera rastîn tê guhastin.
struct MockUnboundSock {
  /// Nasnameya yekta ya ku cihê danasînera pelê digire.
  fd_id: usize,
}

/// Navnîşana beramber a diyarkirî ya ku ji nasnameya soketê hatiye dîtin.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Destpêka hişyarkirinê ya ku bi kanala bêsînor ve tê piştgirîkirin.
///
/// Hişyarkirina ku di navbera ji nû ve lêhûrbûna xewê û rawestanê de tê berdan di rêzê de dimîne, ji ber vê yekê
/// têla kar li ser agahdariya ku berê çêbûye asteng nabe.
#[derive(Clone)]
struct ParkWake {
  /// Têla kar a rawestî hişyar dike.
  tx: Sender<()>,
}

impl ParkWake {
  /// Dawiya wergirtinê ya ku têla kar dihêle û destpêka têkildar çêdike.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Ji bo navokên ku qet ranewestin destpêkan çêdike.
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

/// Hişyarkerê peywira herêmî ya ku rawestana têla bendewar radike.
struct ThreadWake {
  /// Têla ku di `block_on` de asteng maye.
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

/// `fut` li ser têla bangan heta temamê bibe meşîne.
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

/// Ji bo navokekê karên dervberber û peywirên herêmî vala dike, heta `stop` were danîn.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` pêşî karên di rêzê de bimeşîne, paşê di bin mankera tevahî ya dergehê xewê de
    // qutiya têketinê û rêza herêmî ji nû ve lêbihûre, paşê tenê destûrê rawestanê bide.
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

/// Li ser `SPAWN_CORE` pêşeroja `!Send` bimeşîne û li benda encamê bisekine.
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
    // Du guherbarên herêmî yên `Rc<Cell>` dikin ku ev pêşeroj `!Send` be; herdsal jî tenê li
    // navoka kar tên afirandin û bikaranîn, qet ne li têla bangan.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Têla kar a rawestî berde da ku xeleka wê nîşana sekinînê bibîne.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Bi hilbijartina tesadufî ya ducarî soketên simulasyonê belav dike, û berdana barkêşiyê kontrol dike.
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

  // Navoka 0 wek wergir tevdigere: her soket bi ducarî ya tesadufî
  // stratejî hat hilbijartin, û bi xeleka arastekirî ya navoka armanc ve diçe.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Her port soketên ku ji bo navoka xwe têne şandin vala dike.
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

  // Soketên hatine wergirtin avêtin hemû parêzgehan serbest berdid e, û tabloya barkêşiyê tîne sifirê.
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

## Paşxaneya sêwirandinê

Ji bo ragihandina nav-navokî du awayên gelemperî hene: parvekirina yek rêza gerdûnî, an jî avakirina kanalên serbixwe ji bo her cotek navokan. Rêza parvekirî hevdengkirineke gerdûnî pêwîst dike, çiqas navok zêde bibin nakokî girtir dibe; kanalên serbixwe nakokiyê di nav cotek navokan de sînordar dikin, lê bîra xanî ya `core_cnt²` xelekan dibe ku zêdetirî qebareya ragihandina rastîn be. `hio_mesh` nermahiyên bê-kilit ên kanalên serbixwe diparêze, di heman demê de veqetandina xaniyan dixîne beriya nivîsîna yekem: lêçûna sabit tenê `core_cnt²` serîyên xelekê û `core_cnt` dergehên hişyarkirinê ne, lêçûna rastîn bi cotên çalak ên arastekirî re mezin dibe. Cotekên navokên vala ne cîh veqetînin û ne jî pêşbazîya xeta kaşê çêdikin.

Sêwirana qiraxa xewê li hember nelihevhatina lêçûna her du aliyan tê. Hilberîner li ser her peyamê tenê carekê `light_barrier` û carekê xwendina rejîmê pêk tîne, armancên `CORE_RUNNING` an `CORE_NOTIFIED` gazîkirina pergalê naçêlînin; xerîkar her cara rawestanê tenê carekê `heavy_barrier` pêk tîne, û bi ji nû ve saxtina rêzê piştî ketina rewşa xewê pencereya hişyarkirina windabûyî digire. Tenê hilberînerê ku ji `CORE_SLEEPING` derbasî `CORE_PENDING` dibe aliyê paşve gazî dike ku hişyar bike, piştî qebûla paşve `CORE_NOTIFIED` tê weşandin; dema têk çû, vedigere `CORE_SLEEPING`, agahdariya hilberînerên paşê vê hişyarkirinê ji nû ve dide dest pê kirin. Hilberînerê ku rastî danûstendina berdest a `CORE_PENDING` tê li benda qerara wê disekine, ji ber vê yekê qiraxa "hatiye hesibandin lê qet nehatiye gihandin" wek agahdarkirî nayê dîtin. Dergeh li gorî navokê serbixwe xeta kaşê tije dike, agahdariya yek hilberîner rewşa xewê ya navokên cîran betal nake.

Danîna soketan hilbijartina du-carî ya rasthatinî bikar tîne: her carî tenê hejmarên rawestî yên du corean dixwîne û yê sivûtir dihilbijêre, girtina navxweyî hewce nake, wêneya atomî ya hemû corean jî hewce nake. Hejmarên `CoreLoadTable` serbixwe ne, encama hilbijartinê tenê nîşandana danînê ye ne xala hevkirinîyê; rastîya rastîn ji alî `OwnedConnGuard` ve garantî tê, heringeya tije, betalkirin û girtin hemû dema tunebûna perçeyê yek dagirkirinê bi rastî bagerînin. Rewşa hilbijêrê bi perçeyê li ser vê coreê dimîne, `PowerOfTwo` û `RoundRobin` dema sabît in, `LeastLoaded` lêgerîna xêzikî ye.
