# hio_mesh

Haen gyfathrebu rhwng-gro amod rhedeg hio, ar gyfer amodau rhedeg lluosg-chn storfledd rhannol a llinynnau rhwymeiddiedig. Ar gyfer pob pâr o gro mae'n cynnal sianel unrychiol un-gynhyrchydd-un-defnyddiwr; ar gyfer pob craidd mae'n cynnal mewnblên lle gall cynhyrchwyr allanol ysgrifennu'n gyfnewidol; ac mae'n defnyddio ymyl gwedd i gysoni gadael rhwng-gro.

Ar y chaniau a'r mewnblênau, mae'n darparu tair is-gyfluniad: mae `SockDispatcher` yn gwasgaru sôcietau heb eu cysylltu, a ganiatiodd yr ochr wrando, i bob craidd yn ôl llwyth; mae `SpawnHub` yn sefydlu mewnblênau yn ôl craidd ac yn eu rhannu i weithwyr a chlêient, mae `SpawnClient::spawn_on` yn cyrraedd `!Send` dyfodol at craidd benodol ar gyfer gweithrediad; mae `Sharded<T>` yn cadw un arsyllt o wasanaeth `!Send` ar llinyn benodol ar gyfer pob craidd, ac yn darparu pwynt mynediad i alwadau rhwng-gro. Nid ydy'r llwybrau hyn ond yn pasio dealltwriaeth; nid ydynt yn rhannu cyfluniad tasg.

## Pwnciau craidd

- Matrics SPSC cyfeiriadol â dosbarthiad oedi: `MeshSpscMatrix::new(core_cnt, ring_cap)` dim ond yn dosbarthu `core_cnt²` pennau `CachePad<LazySpscRing<T>>`, ac mae'r arae safleddau'n cael ei ddatblygu ar y gynta ysgrifeniad. Nid yw pâr cyfeiriedig heb gyfathëbu na'r diagoel heb ei ddefnyddio'n cymryd cofnod safleddau. Mae `CachePad` wedi'i alinio i 128 beit ar x86_64 a aarch64, felly nid yw pâr cyfeiriedig cyfagos yn gystadleuo am liniau cach. Mae'r matrics yn `!Sync`; mae `split` yn torri `CoreEndpoint` unigol ar gyfer pob craidd. Mae'r pennod yn `Send` ond `!Sync`, gan sicrhau bod un ffyn cynhyrchu a un ffyn ddefnyddio ar bob cylch.
- Mewnblên MPSC segmentaidd heb wrthlyfr: mae `MpscInbox<T>` yn cadw gwerthoedd yn uniongyrchol trwy `hio_queue::MpscSeg<T>`, heb ddosbarthu cyn y trosgludiad cyntaf; mae llif sefydlog yn ailddefnyddio blociau 64 llech gyda ddau bloc wrth gefn yn cael eu cadw, heb wrthlyfru pob neges. Mae cyrraedd yn gyntaf yn `pending_cnt.fetch_add(1, Release)` cyn ysgrifennu'r gwerth, fel nad yw ailchwilio ymyl gwedd yn heilio elfen sy'n cael ei cyhoeddi; mae `try_pop` yn `fetch_sub(1, AcqRel)` ar ôl tynnu, yn adgollwng yn hytrach na throi yn wag pan mae'n cwrwd â phleth llwythol heb ei gyhoeddi, ac mae `trim_spare` yn gallu dychwelyd blociau wrth gefn. Mae cynhyrchwyr yn ysgrifennu drwy `MpscPush<'_, T>`, mae'r mewnblên ei hun yn cadw `!Sync`, ac mae'r cyfyngiad un-defnyddiwr yn dal.
- Gadael ymyl gwedd: mae `CoreWakeGate<R>` yn cysoni'r ddwy ochr drwy bedwar cyfluniad: `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; mae'r peiriant cyfluniad yn ailddefnyddio `hio_queue::SleepGate`, gan achlos ymyl Dekker yr un fath â'r gweithredydd a chydrannau hio eraill. Mae cynhyrchwyr yn gyntaf yn cyhoeddi neges, yn gwirio'r cyfluniad ar ôl `light_barrier`; dim ond yr ymyl cul `CORE_SLEEPING -> CORE_PENDING` sy'n galw `RemoteWake` i fewn i'r cern, ac mae `CORE_NOTIFIED` yn cael ei osod ar ôl i'r cefndir gael ei dderbyn. Mae cynhyrchwyr sy'n cwrwd â `CORE_PENDING` yn aros am y hawliad hwnnw i sefydlu, heb drin hawliad heb ei gyrraedd fel cyfarwyddiad; os mae gadael yn methu, mae'r ymyl yn cael ei ddychwelyd i `CORE_SLEEPING`, ac mae'r cynhyrchydd nesaf (neu ailgymeriad gan y galwr) yn adgyrchu'r gadael. Mae defnyddiwr `prepare_sleep` yn cyntaf yn mynd i gyfluniad gwedd (mae'r gweithred hon yn cynnwys adnewyddu bwerfwr ysgrifennu proses lawn), yna yn ailgwirio'r ci, ac dim ond pan nad oes gwaith mewn gwirionedd y gellir cynnal; ar ôl dychwelyd o'r cynnal, mae `finish_sleep` yn cael ei alw. Mae `WakeMatrix<R>` yn cadw porth ar wahân ar gyfer pob craidd, wedi'i alinio â llinell bwerfwr, a gellir ei sefydlu'n annibynnol drwy `new`, neu rhannu `CoreState` y gweithredydd drwy `new_with_state`.
- Gweithredu `!Send` dyfodol ar bell: mae cyfyngiadau `SpawnClient::spawn_on` yn `F: AsyncFnOnce() -> T + Send + 'static` ac `T: Send + 'static`; mae'r amgylchedd clysty a'r allbwn yn rhaid eu pasio rhwng llinynnau, ac gall dyfodol a adeiladwyd o fewn y craidd targed gan y clysty fod yn `!Send`, gan dal `Rc`, `Cell`, `RefCell`. Ar ôl i'r llinyn gyrraedd `CoreContext`, mae'r craidd targed yn gweithredu'r clysty, ac yn defnyddio `try_spawn_local` i deilwraiddio'r dyfodol; mae panig yn cael ei gipio ac yn cael ei drosi i `MeshError::TaskPanicked`. Mae'r canlyniad yn cael ei ddychwelyd trwy `RemoteJoinHandle<T>`, a mae'r llawes hon yn seiliedig ar sianel un-gwerth heb lws trwy `hio_queue::Oneshot`; nid yw'r craidd targed yn lwsio pan fydd yn cyhoeddi'r canlyniad, ac gellir aros yn y craidd gwreiddiol, yn craidd trydydd, neu mewn gweithredydd allanol; nid yw gadael y llawes ond yn datgysylltu'r aros, heb ganslo'r tasg.
- Cynulliad ffiniant ar gyfer: mae `Sharded<T>` yn adeiladu un arsyllt o wasanaeth `!Send` ar llinyn benodol ar gyfer pob craidd; mae `invoke_on` / `invoke_on_all` / `map_reduce` yn galw rhwng-gro ac yn cydberthynu canlyniadau; mae `stop` yn caledu tasgau yn gyntaf yna'n ailgychwanegu pob un. Mae `invoke_on` dim ond yn anfon gadael unwaith: ar ôl i'r tasg gael ei chyllido, mae gwelyr gwreiddiol y ffiniant ei hun yn marcio'r Dyfodol targed a gadael y cylch ar yr un pryd; mae cylch y ffiniant a signal stop yn rhannu'r un slot gadael heb lws, ac ar droi gwelyr hen i'w newid, nid yw'r bocs hen ond yn cael ei osod ar y ddolen tynnu, ac yn aros hyd nes bod y llech yn cael ei ddadgollwng cyn ei rhyddhau. Mae `start_with_arg` yn derbyn paramedr pob craidd; mae `start_with_enter` yn gosod gwardd mynediad ar ôl i'r gyrru gael ei sefydlu sy'n byw gyda'r llinyn gwaith hyd at adael, gan gorchuddio `init` ac pob galw; mae `start_with_enter_tick` yn caniatáu i weithredydd y ffiniant dilyn clic amser y gweithredydd galw.
- Dosbarthu sôcietau: mae `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` yn sefydlu nifer y cro, gwerth y gylch, matrics gadael a stratedeg dewis; mae `split` yn rhoi un `SockCorePort` i bob craidd, `Arc<CoreLoadTable>` rhannol, ac `Arc<WakeMatrix<R>>` rhannol. Mae `CoreLoadTable` yn cynnal `AtomicU32` aliniwr llinell bwerfwr ar gyfer pob craidd; mae `SelectPolicy::PowerOfTwo` dim ond yn gwneud ddau ddarlleniad yn bryderlon ac yn dewis targed mewn amser cyson; mae `RoundRobin` yn defnyddio cyrsor preifat borthwr; mae `LeastLoaded` yn gweithgwyddo archwilio llinol; mae'r ffynhonnell arhap yn `fastrand::Rng`, â chig adolygiad a roi gan y galwr. Ar bob dosbarthiad, mae `OwnedConnGuard::acquire` yn gyntaf yn meddu slot llwyth y targed; pan fydd y gylch yn llawn, canslo neu gau, mae'r cebl yn cael ei ddadgollwng yn awtomatig. Mae'r craidd targed yn derbyn `AdoptedSock<S>` trwy `try_recv_from` neu `drain_inbox`; ar ystod bywyd y sôcet, mae'r cyfrif llwyth yn aros; ar ôl i'r gwarchodder gael ei ryddhau, mae cyfrif y craidd hwnnw yn gostwng un, ac yn niferu i sero pan nad oes cysylltiadau eraill.

## Trefn ffeiliau

- `src/lib.rs`: cyhoeddiadau modwlau, ail-ecseniadau safbwynt cronfa, dogfennaeth lefel cronfa a chydlynniant lint byd-eang.
- `src/error.rs`: gweithrediadau methiant `MeshError` a alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` a phennod craidd `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` a llwybr cynhyrchu `MpscPush`.
- `src/wake.rs`: ymyl pedwar-chyfluniad `CoreWakeGate` a `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` a `RemoteJoinHandle` a seiliodd ar `hio_queue::Oneshot`.
- `src/sharded.rs`: cynulliad ffiniant ar gyfer `Sharded<T>`, cychwyn dau gam a chlwyd bywyd gwardd mynediad.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` a `SelectPolicy`.
- `examples/spawn_dispatch.rs`: dangoswll llawn o weithredu `!Send` future ar y pellter a dosbarthu sietiau yn ôl craidd.

## Defnydd a rhyngwyneb

Mae'r enghraifft gyflawn a weithredol isod yn cyfateb i `examples/spawn_dispatch.rs`:

```rust
//! Gweithredu dyfodol `!Send` ar gro gwaith, a dosbarthu sôcietau rhwng cro mesh.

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

/// Derbyn craidd gwaith a enillwyd ar bell.
const SPAWN_CORE: usize = 0;

/// Nifer y sôcietau a roddir i'r dosbarthydd.
const CONN_CNT: usize = 16;

/// Nifer y cro a gorchuddir gan y dosbarthydd.
const CORE_CNT: usize = 3;

/// Gwerth y gylch: gall pob sôcet a ddosbarthir gael ei gwneud, heb ddadwediad oherwydd ci llawn.
const RING_CAP: usize = CONN_CNT;

/// Buddsoddiad gwaith a dasgau a brosesir gan y llinyn gwaith yn bob cylch.
const BUDGET: usize = 32;

/// Sôcet llinol simwlach: nid `Copy`, felly mae'n symud fel disgrifwyr go iawn wrth ddisbarthu.
struct MockUnboundSock {
  /// Nodyn unigol yn lle disgrifwyr ffeil.
  fd_id: usize,
}

/// Cyfeiriad pen-par gytuno sy'n deillio o nodyn y sôcet.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Llawes gadael a gynhwysir gan sianel di-rhain.
///
/// Bydd gadael a anfon rhwng ailchwilio gwedd a chynnal yn aros yn y ci, felly
/// nid yw'r llinyn gwaith yn aros ar hysbysiad sydd eisoes wedi digwydd.
#[derive(Clone)]
struct ParkWake {
  /// Gadael llinyn gwaith sydd eisoes wedi'i chynnal.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creu'r diwedd derbyn a'i lawes gyfatebol a dalir gan y llinyn gwaith.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creu lawes ar gyfer craidd nad yw byth yn cynnal.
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

/// Gwyddog gadael tasg leol i ddadgysylltu llinyn sy'n aros yn cael ei chynnal.
struct ThreadWake {
  /// Llinyn wedi'i achos yn `block_on`.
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

/// Gyrru `fut` ar y llinyn galw hyd at orffen.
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

/// Caledu gweithiau a dasgau lleol a enillwyd ar gyfer un craidd, hyd nes bod `stop` wedi'i osod.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // Mae `run_step` yn gyntaf yn gweithredu gweithiau wedi'u trefnu, yna yn ailchwilio
    // y mewnblên a'r ci lleol o dan rwstr lawn y porth gwedd, ac yna dim ond yna yn caniatáu cynnal.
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

/// Gweithredu dyfodol `!Send` ar `SPAWN_CORE` a chael aros at y canlyniad.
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
    // Mae dwy newidyn lleol `Rc<Cell>` yn gwneud y dyfodol hwn yn `!Send`; nid ydynt
    // yn cael eu creu na'u defnyddio ond ar gro gwaith, byth ar y llinyn galw.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Rhyddhau'r llinyn gwaith a gynhalir, gan ganiatáu i'w gylch weld baner stop.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dosbarthu sôcietau simwlach trwy ddewis arhap degsau, ac archwilio rhyddhau llwyth.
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

  // Mae craidd 0 yn gwasanaethu fel derbynydd: mae pob sôcet wedi'i ddewis gan
  // stratedeg arhap degsau, ac yn cael ei symud drwy gylch unrychiol y craidd targed.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Mae pob borthwr yn caledu sôcietau a anfonir at ei gro ei hun.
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

  // Mae gadael sôcietau a dderimwyd yn rhyddhau pob gwarchodder ac yn niferu'r tabl llwyth i sero.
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

## Cefndir dylunio

Mae dwy dull cyffredin o gyfathrebu rhwng-gro: rhannu ci cyffredinol unig, neu sefydlu sianel annibynnol ar gyfer pob pâr o gro. Mae ci rhannol yn gofyn am gysona cyffredinol, ac mae mwy o gro yn golygu mwy o gwrthdalo; mae sianell annibynnol yn cyfyngu gwrthdalo rhwng pâr o gro, ond efallai fod atgof llech `core_cnt²` o gilch yn llawer mwy na'r cyfathrebu go iawn. Mae `hio_mesh` yn cadw natur heb lws sianell annibynnol, tra'n oedi dosbarthu llech hyd at yr ysgrifennu cyntaf: mae cost sefydlog dim ond `core_cnt²` pen gylch a `core_cnt` porth gadael, ac mae'r cost go iawn yn cynyddu gyda phâr unrychiol gweithredol. Nid yw pâr cro gwag yn dosbarthu llech na'n creu gwrthdalo llinell bwerfwr.

Mae dyluniad ymyl gwedd wedi'i dargedu at anghydraddoldeb cost rhwng y ddwy ochr. Ar bob neges, nid yw cynhyrchwyr ond yn gweithredu `light_barrier` unwaith a darlleniad cyfluniad unwaith; nid yw targed `CORE_RUNNING` neu `CORE_NOTIFIED` yn achosi galw system; ar bob cynnal, nid yw defnyddiwr ond yn gweithredu `heavy_barrier` unwaith, gan ddefnyddio ailchwilio ci ar ôl myned i gyfluniad gwedd i gysuro'r ffenestr gadael collwg. Dim ond cynhyrchwyr sy'n hawlio o `CORE_SLEEPING` i `CORE_PENDING` sy'n galw gadael cefndir; dim ond ar ôl i'r cefndir gael ei dderbyn y caiff `CORE_NOTIFIED` ei gyhoeddi; os mae yn methu, mae'n dychwelyd i `CORE_SLEEPING`, a bydd hysbysoedd cynhyrchwyr nesaf yn adgyrchu'r gadael hwn. Mae cynhyrchwyr sy'n cwrwd â hawliad ar y ffordd `CORE_PENDING` yn aros amdano i sefydlu cyn penderfynu, fel na fydd ymyl «hawliedig ond byth wedi ei gyrraedd» yn cael ei drin fel cyfarwyddiad. Mae porthiadau'n llenwi llinellau bwerfwr yn annibynnol yn ôl craidd; nid yw hysbysiad gan gynhyrchydd yn gwneud cyfluniad gwedd craidd cyfagos yn annilysus.

Mae gosod sietiau yn defnyddio dewis hafaldrin ail-radd: ar bob tro, dim ond cyfrifon ymlusig dau craidd sy'n cael eu darlliw ac yn dewis y mwyaf ysgafn, heb loch byd-eang na pherthun atomig o bob craidd. Mae cyfrifwyr `CoreLoadTable` yn annibynnol, a canlyniad y dewis yw awgrym gosod yn unig, nid bwynt cydlyniad; mae'r cywirdeb go iawn yn cael ei gysylltu gan `OwnedConnGuard`, gan wneud cylch llawn, canslo a chau i bwrthdroi un cymryd yn union wrth i'r tawellfa ddaddeillio. Mae sefyllfa'r dewisydd yn aros gyda'r port ar y craidd lleol; mae `PowerOfTwo` a `RoundRobin` yn amser cyson, a `LeastLoaded` yn siarad llinol.
