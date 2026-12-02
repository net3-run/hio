# hio_mesh

Shtresa e komunikimit ndërmjet bërthamave e runtime-it hio, e orientuar për shumëbërthamë me memorie të përbashkët dhe runtime të lidhur me thread-e. Ajo mban për çdo çift bërthamash një kanal të drejtuar një-producent/një-konsumator, për çdo bërthamë një inbox ku producentët e jashtëm mund të shkruajnë njëkohësisht, dhe koordinon zgjimin ndërmjet bërthamave me skajin e gjumit.

Mbi kanalet dhe inbox-et ofrohen tre nënsisteme: `SockDispatcher` shpërndan sipas ngarkesës socket-at e palidhur që merren nga ana e dëgjimit nëpër bërthama; `SpawnHub` ngre një inbox për çdo bërthamë dhe e ndan në worker dhe client, ndërsa `SpawnClient::spawn_on` dërgon future `!Send` për ekzekutim në bërthamën e caktuar; `Sharded<T>` mban për çdo bërthamë një instancë shërbimi `!Send` në thread-in e vet të dedikuar dhe ofron pika hyrëse për thirrje ndërmjet bërthamave. Këto rrugë vetëm transferojnë pronësinë, nuk ndajnë gjendjen e detyrave.

## Veçoritë kryesore

- Matricë e drejtuar SPSC me ndarje të vonuar (lazy): `MeshSpscMatrix::new(core_cnt, ring_cap)` ndan vetëm `core_cnt²` koka `CachePad<LazySpscRing<T>>`, rrjedha e vendeve ndahet vetëm në shkruarjen e parë. Çiftet e drejtuar pa komunikim dhe diagonalja e përdorur nuk zënë memorim të vendeve. `CachePad` renditet në 128 bajta në x86_64 dhe aarch64, çiftet e drejtuar fqinjë nuk luftojnë për rreshta keshi. Matrica është `!Sync`, `split` nxjerr një `CoreEndpoint` të vetëm sipas bërthavës; skajet janë `Send` por `!Sync`, duke garantuar që çdo unazë ka vetëm një tel prodhues dhe një tel konsumues.
- Inbox MPSC i segmentuar dhe pa boxim: `MpscInbox<T>` ruan drejtpërdrejt vlerat me `hio_queue::MpscSeg<T>`, nuk alokon para futjes së parë në radhë, trafiku i qëndrueshëm ripërdor blloqe me 64 slot-e dhe mban dy blloqe rezervë, dhe nuk bën më boxim për çdo mesazh. Futja në radhë fillimisht bën `pending_cnt.fetch_add(1, Release)` dhe pastaj shkruan vlerën; rikontrolli në skajin e gjumit nuk i humbet elementët që po publikohen; pas marrjes `try_pop` bën `fetch_sub(1, AcqRel)`, kur ndeshet me elementë që kanë zënë vend por nuk janë publikuar bën backoff në vend të rrotullimit të kotë, dhe `trim_spare` mund t'i kthejë blloqet rezervë. Producenti shkruan përmes `MpscPush<'_, T>`, vetë inbox-i mbetet `!Sync` dhe kufizimi i një konsumatori të vetëm qëndron.
- Zgjimi në skajin e gjumit: `CoreWakeGate<R>` koordinon të dyja palët me katër gjendjet `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING` dhe `CORE_NOTIFIED`; makina e gjendjeve ripërdor `hio_queue::SleepGate` dhe mbyll të njëjtin skaj Dekker me ekzekutuesin dhe komponentët e tjerë të hio. Producenti fillimisht publikon mesazhin, ekzekuton `light_barrier` dhe pastaj lexon gjendjen; vetëm skaji i ngushtë `CORE_SLEEPING -> CORE_PENDING` thërret `RemoteWake` për të hyrë në kernel, dhe vetëm pasi backend-i e pranon vendoset `CORE_NOTIFIED`. Producenti që përplaset me `CORE_PENDING` pret të përfundojë kjo marrje përsipër dhe nuk e trajton një marrje përsipër të padërguar si të njoftuar; nëse zgjimi dështon, skaji kthehet në `CORE_SLEEPING` dhe producenti i radhës (ose thirrësi që provon përsëri) do ta nisë përsëri zgjimin. Konsumatori `prepare_sleep` fillimisht kalon në gjendjen e gjumit (ky veprim sjell vetë një flush të buffer-ave të shkrimit për gjithë procesin), pastaj rikontrollon radhën dhe lejohet të pezullohet vetëm kur vërtet nuk ka punë; pasi kthehet nga pezullimi thërret `finish_sleep`. `WakeMatrix<R>` ruan për çdo bërthamë një portë të pavarur të rreshtuar me rresht cache; mund të ndërtohet gjendja veçmas me `new`, ose mund të ndahet `CoreState` e ekzekutuesit me `new_with_state`.
- Ekzekutimi në distancë i future `!Send`: kufizimet e `SpawnClient::spawn_on` janë `F: AsyncFnOnce() -> T + Send + 'static` dhe `T: Send + 'static`; mjedisi i closure dhe dalja duhet të kalojnë nëpër thread-e, ndërsa future që closure ndërton brenda bërthamës objektiv mund të jetë `!Send` dhe mund të mbajë `Rc`, `Cell` ose `RefCell`. Bërthama objektiv ekzekuton closure pasi thread-i hyn në `CoreContext` dhe e planifikon future me `try_spawn_local`; paniku kapet dhe shndërrohet në `MeshError::TaskPanicked`. Rezultati kthehet përmes `RemoteJoinHandle<T>`, i cili bazohet në kanalin njëvlerësh pa lock `hio_queue::Oneshot`; bërthama objektiv publikon rezultatin pa lock dhe mund të pritet në bërthamën origjinale, në një bërthamë të tretë ose në një ekzekutues të jashtëm; hedhja poshtë e handle-it thjesht heq pritjen, nuk e anulon detyrën.
- Kontejneri simetrik i fragmentuar: `Sharded<T>` ndërton për çdo bërthamë, në thread-in e vet të dedikuar, një instancë shërbimi `!Send`; `invoke_on` / `invoke_on_all` / `map_reduce` bëjnë thirrje ndërmjet bërthamave dhe mbledhin rezultatet, ndërsa `stop` fillimisht zbraz detyrat dhe pastaj i rikuperon një nga një. `invoke_on` dërgon vetëm një zgjim: pasi detyra futet në radhë, waker-i rrënjësor i vetë fragmentit shënon njëkohësisht Future-in objektiv dhe zgjon ciklin; cikli i fragmentit dhe sinjali i ndalimit ndajnë të njëjtin slot zgjimi pa lock, dhe gjatë zëvendësimit të waker-it të vjetër vetëm box-i i vjetër var në listën e pensionimit dhe lëshohet kur shkatërrohet slot-i. `start_with_arg` pranon argument për çdo bërthamë, `start_with_enter` pasi ndërtohet driver-i instalon një rojë hyrjeje që jeton me thread-in punues deri në dalje dhe mbulon `init` dhe të gjitha thirrjet; `start_with_enter_tick` bën që ekzekutuesi i fragmentit të përdorë tick-un e kohëmatësit të runtime-it të thirrësit.
- Shpërndarja e socket-ave: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` fikson numrin e bërthamave, kapacitetin e unazës, matricën e zgjimit dhe politikën e zgjedhjes; `split` jep për çdo bërthamë një `SockCorePort`, `Arc<CoreLoadTable>` të përbashkët dhe `Arc<WakeMatrix<R>>`. `CoreLoadTable` mban për çdo bërthamë një `AtomicU32` të rreshtuar me rresht cache; `SelectPolicy::PowerOfTwo` bën vetëm dy lexime të relaksuara dhe e zgjedh objektivin në kohë konstante, `RoundRobin` përdor një kursor privat të portës, `LeastLoaded` skanon në mënyrë lineare; burimi i rastësisë është `fastrand::Rng`, dhe fara jepet nga thirrësi. Çdo shpërndarje fillimisht zë slot-in e ngarkesës objektiv me `OwnedConnGuard::acquire`; kur unaza mbushet, anulohet ose mbyllet, kthehet automatikisht në gjendje të mëparshme me shkatërrimin e zarfës. Bërthama objektiv merr `AdoptedSock<S>` përmes `try_recv_from` ose `drain_inbox`; numri i ngarkesës mbahet sa kohë socket-i është i gjallë, dhe pas lëshimit të guard-it zvogëlohet me një për atë bërthamë, duke u bërë zero kur nuk ka lidhje të tjera.

## Paraqitja e skedarëve

- `src/lib.rs`: shpalljet e moduleve, rimjetësimi në rrënjën e crate, dokumenti i nivelit të crate dhe kufizimet globale të lint.
- `src/error.rs`: degët e dështimit të `MeshError` dhe alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` dhe skajet `CoreEndpoint` për çdo bërthavë.
- `src/mpsc.rs`: `MpscInbox` dhe gjoksi i prodhuësit `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` me skaj katër-gjendjesh dhe `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` dhe `RemoteJoinHandle` i bazuar në `hio_queue::Oneshot`.
- `src/sharded.rs`: kontejneri i fragmentuar simetrik `Sharded<T>`, nisja në dy faza dhe cikli i jetës i rojës së hyrjes.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` dhe `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstrim i plotë i ekzekutimit të largët të future me `!Send` dhe shpërndarjes së soketëve sipas bërthavës.

## Përdorimi dhe ndërfaqja

Shembulli i mëposhtëm i plotë i ekzekutueshëm korrespondon me `examples/spawn_dispatch.rs`:

```rust
//! Ekzekuton future `!Send` në bërthamën punuese dhe shpërndan socket-e ndërmjet bërthamave të mesh-it.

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

/// Bërthama punuese që pranon detyra të krijuara në distancë.
const SPAWN_CORE: usize = 0;

/// Numri i socket-ave që i jepen shpërndarësit.
const CONN_CNT: usize = 16;

/// Numri i bërthamave që mbulon shpërndarësi.
const CORE_CNT: usize = 3;

/// Kapaciteti i unazës: mban çdo socket të shpërndarë, pa u kthyer mbrapsht kur radha mbushet.
const RING_CAP: usize = CONN_CNT;

/// Buxheti i punëve dhe detyrave që thread-i punues përpunon në çdo raund.
const BUDGET: usize = 32;

/// Simulon një socket linear: nuk është `Copy`, prandaj gjatë shpërndarjes lëviz si një descriptor i vërtetë.
struct MockUnboundSock {
  /// Identifikues unik që zë vendin e file descriptor-it.
  fd_id: usize,
}

/// Adresë deterministike e palës tjetër, e nxjerrë nga identifikuesi i socket-it.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Handle zgjimi i mbështetur nga një kanal pa kufi.
///
/// Një zgjim i emetuar midis rikontrollit të gjumit dhe pezullimit mbetet në radhë, prandaj
/// thread-i punues nuk bllokohet në një njoftim që tashmë ka ndodhur.
#[derive(Clone)]
struct ParkWake {
  /// Zgjon thread-in punues të pezulluar.
  tx: Sender<()>,
}

impl ParkWake {
  /// Krijon anën marrëse që mbahet nga thread-i punues dhe handle-in përkatës.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Krijon një handle për bërthamat që nuk pezullohen kurrë.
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

/// Waker-i i detyrës lokale që e lëshon thread-in në pritje nga pezullimi.
struct ThreadWake {
  /// Thread-i i bllokuar në `block_on`.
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

/// Drejton `fut` në thread-in thirrës deri në përfundim.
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

/// Zbraz punët e krijuara dhe detyrat lokale për një bërthamë të vetme, derisa `stop` të vendoset.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` fillimisht ekzekuton punët në radhë, pastaj nën barrierën e plotë të portës së gjumit
    // rikontrollon inbox-in dhe radhët lokale, dhe vetëm atëherë lejon pezullimin.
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

/// Ekzekuton një future `!Send` në `SPAWN_CORE` dhe pret rezultatin.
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
    // Dy variabla lokale të tipit `Rc<Cell>` e bëjnë këtë future `!Send`; të dy krijohen dhe përdoren vetëm
    // në bërthamën punuese, kurrë në thread-in thirrës.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Lëshon thread-in punues të pezulluar, që cikli i tij të vërejë flamurin e ndalimit.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Shpërndan socket-e të simuluara me zgjedhje rastësore të tipit power-of-two dhe kontrollon lëshimin e ngarkesës.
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

  // Bërthama 0 vepron si pranues: çdo socket zgjidhet nga politika
  // rastësore power-of-two dhe lëviz përmes unazës së drejtuar të bërthamës objektiv.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Çdo port zbraz socket-et e dërguara për bërthamën e vet.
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

  // Hedhja poshtë e socket-ave të pranuar lëshon të gjithë guard-ët dhe e kthen tabelën e ngarkesës në zero.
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

## Konteksti i dizajnit

Komunikimi ndërmjet bërthamave ka dy qasje të zakonshme: të ndahet një radhë globale ose të ndërtohen kanale të veçanta për çdo çift bërthamash. Radha e përbashkët kërkon sinkronizim global dhe, sa më shumë bërthama, aq më i rëndë bëhet kontensioni; kanalet e veçanta e kufizojnë kontensionin në një çift bërthamash, por memoria për slot-et e `core_cnt²` unazave mund ta tejkalojë shumë trafikun aktual të komunikimit. `hio_mesh` ruan natyrën pa lock të kanaleve të veçanta dhe njëkohësisht e shtyn alokimin e slot-eve deri në shkrimin e parë: kostoja fikse është vetëm `core_cnt²` koka unazash dhe `core_cnt` porta zgjimi, ndërsa kostoja reale rritet me çiftet aktive të drejtuara. Çiftet e bërthamave boshe as alokojnë slot-e, as shkaktojnë kontension në rreshtat e cache.

Dizajni i skajit të gjumit merr parasysh asimetrinë e kostos në të dyja palët. Producenti kryen vetëm një `light_barrier` dhe një lexim gjendjeje për çdo mesazh; objektivat `CORE_RUNNING` ose `CORE_NOTIFIED` nuk shkaktojnë thirrje sistemi. Konsumatori kryen vetëm një `heavy_barrier` për çdo pezullim dhe e mbyll dritaren e zgjimeve të humbura duke rikontrolluar radhën pasi ka hyrë në gjendjen e gjumit. Vetëm producenti që kalon nga `CORE_SLEEPING` në `CORE_PENDING` thërret zgjimin e backend-it; vetëm pasi backend-i e pranon publikohet `CORE_NOTIFIED`. Nëse dështon, kthehet në `CORE_SLEEPING` dhe njoftimi i producentit pasues e nis përsëri këtë zgjim. Producenti që përplaset me një marrje përsipër në rrjedhë të `CORE_PENDING` pret që ajo të përfundojë dhe pastaj vendos, prandaj nuk shfaqet një skaj i tipit "e marrë përsipër, por nuk është dërguar kurrë" që trajtohet si i njoftuar. Porta për secilën bërthamë zë veçmas rreshta cache të plotë (me padding), kështu që njoftimi i një producenti nuk e bën të pavlefshme gjendjen e gjumit të bërthamave fqinje.

Vendosja e soketëve përdor zgjedhje të rastësishme të shkallës së dytë: çdo herë lexohen vetëm dy numërues të relaksuar bërthavash dhe zgjedhet ai më i lehtë, nuk kërkon kilit global, as fotografi atomike të të gjitha bërthavave. Numëruesit e `CoreLoadTable` janë të pavarur, rezultati i zgjedhjes është vetëm udhëzues vendosjeje dhe jo pikë sinkronizimi; saktësia e vërtetë garantohet nga `OwnedConnGuard`, unaza e mbushur, anulimi dhe mbyllja kthejnë saktësisht një zënie me anulimin e kopertinës. Gjendja e zgjedhësit qëndron te bërthava lokale me portin, `PowerOfTwo` dhe `RoundRobin` janë në kohë konstante, `LeastLoaded` është skanim linear.
