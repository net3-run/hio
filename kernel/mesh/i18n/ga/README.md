# hio_mesh

Ciseal cumarsáide idir-chiorbhal rith an hio, atá dírithe ar rithtí ilchiorbhal chumhna-roinnte agus sreanga ceangailte. Coinníonn cainéal treochtaithe un-gházaí un-úsáideoir d'gach páir chiorbhal, coinníonn bosca folaith do gach ciorbhal ina nscríobhann gázaí seachtracha go comhlíneach, agus úsáideann imeall chodla chun tógáil idir-chiorbhal a choomhchruinniú.

Tairgtear trí fhiseicheán ar an gcainéal agus ar an mbosca folaith: scaipíonn `SockDispatcher` na soicéid neamhcheangailte a fhaightear ar an taobh éisteachta chuig na ciorbhail de réir luchtú; cruthaíonn `SpawnHub` boscaí folaith de réir chiorbhal agus iad á mbraiceadh amach ina n-oibreoir agus i ngléas, seolann `SpawnClient::spawn_on` eile `!Send` chuig ciorbhal ar leith chun a chur i gcrích; coinníonn `Sharded<T>` sampla `!Send` seirbhíse ar shreang ar leith do gach ciorbhal, agus tairgtear bunsrá do ghlaigh idir-chiorbhal. Ní tharaingeann na cosáin seo ach ámhainn, ní roinnear staid tasc.

## Príomhghnéithe

- Matraigh SPSC dhírithe le dáileadh mallmhéadú: ní dháileann `MeshSpscMatrix::new(core_cnt, ring_cap)` ach `core_cnt²` ceann `CachePad<LazySpscRing<T>>`, agus ní dháileann na heilimintí arna n-uasmhéadú ná nuair a scríobhtar ar dtús. Ní ghlacann péirí treostaithe neamhchumarsáite ná an taise diagonálach neamhúsáideach cuimhne eilimintí. Cothromaitheann `CachePad` 128 bheart ar x86_64 agus ar aarch64, ní roinneoidh péirí treostaithe in aice a chéile comhpháirt ar líne chumhachta. `!Sync` an mhatraigh, agus éaglaíonn `split` `CoreEndpoint` uathúil de réir nuaic; is `Send` na n-easpaintí ach `!Sync`, a chinneann gurb é tairgeoir amháin agus úsáideoir amháin a bhaineann le gach fáinne.
- Bosca folaith ghearrchaighneach gan chiste MPSC: sábhalaíonn `MpscInbox<T>` luachanna go díreach le `hio_queue::MpscSeg<T>`, gan aon dháileadh roimh an gcéad chur i gcuairt, déantar athúsáid ar bhlocanna 64 sloat don sruth cobhsaí agus coinníonn dhá bhloc cnaosacha, gan chiste a chur ar ghabhált aonair. Déanann an chur i gcuairt `pending_cnt.fetch_add(1, Release)` ar dtús ansin an luach a scríobh, ní dhúnmhaidh an athsheiceáil imeall chodla eilimint atá á fhoilsiú; tar éh `try_pop` a bhaint amach, `fetch_sub(1, AcqRel)`, nuair a aimsítear eilimint aonaithe gan a bheith foilseáilte, téann siar in ionad a bheith ag cearnaigh, is féidir le `trim_spare` blocanna cnaosacha a thabhairt ar ais. Scríobhann an t-gházaí le `MpscPush<'_, T>`, fanann an bosca folaith féin mar `!Sync`, agus tá an srianta un-úsáideoir i bhfeidhm.
- Tógáil imeall chodla: coomhchruinníonn `CoreWakeGate<R>` na stáit cheithre `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` ar an dá thaobh, athúsáideann an meicníom stáit `hio_queue::SleepGate`, agus tugann imeall Dekker comhchos ar an drúdraí agus ar chomhpháirteanna hio eile. Foilsíonn an t-gházaí an teachtaireacht ar dtús, deireann `light_barrier` ansin an stáit a léamh; ní ghlaochonn ach an imeall tearc `CORE_SLEEPING -> CORE_PENDING` `RemoteWake` isteach sa chód, nuair a ghlacann an cúlchuid, sainítear `CORE_NOTIFIED`. Gabhfaidh an t-gházaí a bhuaileann `CORE_PENDING` ar an ath-aithníocht seo a shocrú, ní mheasfaidh sé ath-aithníocht neamhsheolta mar thógáil déanta; má theipeann ar an tógáil, athshealófar an t-imeall ar `CORE_SLEEPING`, tosóidh gázaí eile (nó athiarracht an ghlaochóir) an tógáil arís. Dulfaidh an t-úsáideoir `prepare_sleep` isteach sa stát chodla ar dtús (an gníomh seo a athnuaíonn scáthán scríobh an phróisis go hiomlán), ansin an chuid iarrachta a athsheiceáil, ní cheadófar suanú mura bhfuil saothar ann de fhírinne; tar éh filleadh ón suanú, ghlaochfaidh `finish_sleep`. Coinníonn `WakeMatrix<R>` gáta aonchlaonta aonair do gach ciorbhal, is féidir é a chruthú go neamhspleách le `new`, nó le `new_with_state` chun `CoreState` an drúdraithe a roinnt.
- Seoladh eile `!Send` go fada: is é srianta `SpawnClient::spawn_on` ná `F: AsyncFnOnce() -> T + Send + 'static` agus `T: Send + 'static`, caithfidh comhshuaigh an dhnú agus an aschur tras-sreang a bheith ann, is féidir leis an eile a chruthaítear laistigh den chiorbhal spriocach a bheith `!Send`, is féidir `Rc`, `Cell`, `RefCell` a choinneáil. Feidhmseoidh an ciorbhal spriocach an dhnú tar éh don tsreang dul isteach i `CoreContext` agus seolfaidh sé an eile le `try_spawn_local`; ghabhtar panic agus tiontaítear i `MeshError::TaskPanicked`. Tugtar an toradh ar ais le `RemoteJoinHandle<T>`, bunaithe ar `hio_queue::Oneshot` cainéal aonluach gan ghlais, ní chuirfidh an ciorbhal spriocach aon ghlais nuair a fhoilseoidh sé an toradh, is féidir fanacht ar an gcéad chiorbhal, ar chiorbhal tríú nó i ndrúdraí seachtrach; má dhíolainn an láimhsé, níl ann ach an fanacht a scaoileadh, ní chuirtear an tasc ar ceal.
- Coimeádín scairthe siméadrach: tógann `Sharded<T>` sampla `!Send` seirbhíse ar shreang ar leith do gach ciorbhal, glaochfaidh `invoke_on` / `invoke_on_all` / `map_reduce` idir-chiorbhal agus cuimsíonn sé na torthaí, deir `stop` na tascanna go hiomlán ar dtús ansin gach ceann a thuasú. Ní ghlaochfaidh `invoke_on` ach tógáil amháin: nuair a chuirtear an tasc isteach, marcálann an t-athraitheach fhréamh an scáthán féin an Future spriocach ag an am céanna agus tógáil an luath; roinneann an luath scáthán agus comhartha stop an slot tógála gan ghlais céanna, nuair a athraítear an t-athraitheach seancha, níl ann ach an bosca sean a chur ar an slíne caidim, fanann sé go dtí go ndíscaoileann an slot ansin a scaoileadh. Glacann `start_with_arg` paraiméadair ar gach ciorbhal, cuireann `start_with_enter` cosantóir isteach a shíneann leis an tsreang oibre go dtí an egtartha tar éh don drúdraí a bhunú, forghníomhaíonn `init` agus gach glaoch; ligeann `start_with_enter_tick` don luath scáthán an tréimhsíocht an rith an ghlaochóir a úsáid.
- Scaipth na soicéad: sainíonn `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` líon na gciorbhal, toille an cearca, meátrach tógála agus beart roghnach, tugann `split` `SockCorePort` amháin do gach ciorbhal, `Arc<CoreLoadTable>` comhroinnte agus `Arc<WakeMatrix<R>>`. Tá `AtomicU32` aonchlaonta i líne chasca do gach ciorbhal i `CoreLoadTable`; ní dhéanann `SelectPolicy::PowerOfTwo` ach dhá léamh éasca agus roghnaíonn sé an sprioc ar am tairisigh, úsáideann `RoundRobin` tascóg phríobháideach an phoirt, scanann `LeastLoaded` go líneach; `fastrand::Rng` mar fhoinse randamaí, tairgfidh an ghlaochóir an síol. Ar gach scaipeadh, ghabhfaidh `OwnedConnGuard::acquire` an slot luchtú sprioc ar dtús, nuair a bhíonn an cearc lán, cealaithe nó dúntha, athshealófar é go huathoimhneach leis an ábhar a bhaint amach. Tugann an ciorbhal spriocach `AdoptedSock<S>` trí `try_recv_from` nó `drain_inbox`, coinnítear an luacháil luchtú sa mhéid a mhaireann an soicéad, nuair a scaoiltear an cosantóir, laghdófar an luacháil don chiorbhal sin aon aonad, nialaíonn sé nuair nach bhfuil naisc eile ann.

## Curnach comhaid

- `src/lib.rs`: dearbhú modúlacha, ath-earraíodh fráin chrate, doiciméadú céim crate agus srian lint ginearálta.
- `src/error.rs`: na haighreachtaí teipthe `MeshError` agus ailias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` agus easpint gach nuaic `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` agus teip tairgeoira `MpscPush`.
- `src/wake.rs`: gáta stáit cheithre `CoreWakeGate` agus `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` agus `RemoteJoinHandle` bunaithe ar `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` coimeádín scairthe siméadrach, tús dhá chéime agus saolré an chosantóra isteach.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` agus `SelectPolicy`.
- `examples/spawn_dispatch.rs`: taispeáint iomlán ar rith `!Send` eile i gcearnach agus ar scaip seoscaí de réir nuaic.

## Úsáid agus eanga

Tugtar an sampla iomlán oibrítheach a leanas a bhaineann le `examples/spawn_dispatch.rs`:

```rust
// ! Rith eile `!Send` ar chiorbhal oibre, agus scaip soicéid idir ciorbhal an mesh.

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

/// Glacann ciorbhal oibre a sheolaíodh go fada.
const SPAWN_CORE: usize = 0;

/// Líon na soicéad a chuirtear faoi ghá an scaipthóra.
const CONN_CNT: usize = 16;

/// Líon ciorbhal a chuireann an scaipthóir faoi ghlac.
const CORE_CNT: usize = 3;

/// Toille an cearca: is féidir gach soicéad scaipthe a ábhaileachtú, gan athsheoladh de bharr cearc lán.
const RING_CAP: usize = CONN_CNT;

/// Buiséad oibreacha agus tascanna a chuidíonn an tsreang oibre gach cuairt.
const BUDGET: usize = 32;

/// Soicéad líneach samhlaithe: ní `Copy` é, mar sin bogann sé mar dhíscríbheann fhíor agus á scaipeadh.
struct MockUnboundSock {
  /// Aitheantas uathúil in áite díscríbheanna comhaid.
  fd_id: usize,
}

/// Seoladh céannach an taobh eile a bhaintear as aitheantas an soicéad.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Láimhsé tógála tacaíte le cainéal neamhshraithe.
///
/// Tógáil a chuirtear amach idir athsheiceáil chodla agus suanú fanann sa chuid iarrachta, mar sin
/// ní chlaontaíonn an tsreang oibre ar thógáil atá tar éis tarlú.
#[derive(Clone)]
struct ParkWake {
  /// Togann sreang oibre atá ceadaíte.
  tx: Sender<()>,
}

impl ParkWake {
  /// Cruthaíonn an taobh faighte atá coinnithe ag an tsreang oibre agus a láimhsé comhfhreagrach.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Cruthaíonn láimhsé do chiorbhal nach gceadaítear riamh.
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

/// Tógair tascanna áitiúla chun sreanga fanachta a scaoileadh.
struct ThreadWake {
  /// Sreang atá claonta i `block_on`.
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

/// Drivaíonn `fut` ar an tsreang ghlaochóir go dtí críochnú.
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

/// Fágann ciorbhal amháin na hoibreacha sprioca agus tascanna áitiúla folamh, go dtí go mbíonn `stop` sainithe.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // Rithfidh `run_step` na hoibreacha ar feabhas ar dtús, ansin faoi bhann iomlán an gáta chodla
    // athsheiceálfar an bosca folaith agus an chuid iarrachta áitiúil, agus ansin cheadófar suanú.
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

/// Rith eile `!Send` ar `SPAWN_CORE` agus fan ar an toradh.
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
    // Dá bhreann `Rc<Cell>` áitiúil a dhéann an eile seo `!Send`; níl siad ach
    // á gcruthú agus i n-úsáid ar an ciorbhal oibre, riamh ar an tsreang ghlaochóir.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Scaoileann an tsreang oibre ceadaíte, ligfidh a luath a fheiceáil an comhartha stop.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Scaipeann soicéid samhlaithe de réir rogha randamaí dheachúil, agus seiceáil scaoileadh luchtú.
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

  // Ciorbhal 0 a ghlacann mar ghabhóir: gach soicéad a roghnaítear ag
  // pholasaí randamach dheachúil, agus a aistrítear trí chearca treochtach an chiorbhal sprioc.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Folmhaíonn gach port na soicéid a seoltar chuige féin.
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

  // Díolainn na soicéid glactha, scaoiltear gach cosantóir, agus nialaíonn an tábla luchtú.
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

## Cúlra dearaithe

Dá ghnáthmód chun cumarsáid idir-chiorbhal a dhéanamh: cuideach aonair ghloine, nó cainéal ar leith a bhunú do gach páir chiorbhal. Teastaíonn comhchruinneacht ghloine ón gcuideach aonair, agus de réir mar a mhéadaíonn líon na gciorbhal, méadaíonn an t-istréad; teasaíonn cainéal ar leith an t-istréad idir páir chiorbhal amháin, ach b'fhéidir go bhfuil cuimhe sloatanna `core_cnt²` cearca níos mó ná an méid cumarsáide i ndáirí. Coinníonn `hio_mesh` dúil gan ghlais choinneáil channaí ar leith, ach ligann sé dáileadh sloatanna a chur ar an gcéad scríobh: costas seasta níos lú ná ceannlár `core_cnt²` cearca agus gátaí tógála `core_cnt`, costas praiticiúil a fhás de réir péirí treo a bhíonn gníomhach. Ní dháilíonn péir chiorbhal fola ag baint sloatanna ná ag déanamh t-istréada líne casca.

Dhealadh an imeall chodla chun neamhchothromú costas idir an dá thaobh a chur in áireamh. Déanann an t-gházaí `light_barrier` aonair agus léamh stáite amháin ar gach teachtaireacht, ní thugann ciorbhal spriocach `CORE_RUNNING` nó `CORE_NOTIFIED` glaoch córais ar bith; ní dhéanann an t-úsáideoir ach `heavy_barrier` aonair ar gach suanú, agus úsáideann athsheiceáil an chuir iarrachta tar éh dul isteach sa stát chodla chun fuinneog chadhnach tógála a dhúnaimh. Ní ghlaochonn ach an t-gházaí a ath-aithníonn ó `CORE_SLEEPING` go `CORE_PENDING` an tógáil chúlchúil, ní fhoilseódar `CORE_NOTIFIED` ach nuair a ghlacann an cúlchuid; má theipeann, athshealófar ar `CORE_SLEEPING`, agus tosóidh tógáil gázaí eile arís. Gabhfaidh gázaí a bhuaileann ath-aithníocht `CORE_PENDING` ar bhealach a shocrú sula gcuimhnítear, mar sin ní tharlódh imeall "ath-aithinithe ach riamh seolta" a mheastar mar thógáil déanta. Línítear gáta ar leith do gach ciorbhal i líne chasca aonair, ní dhéanfaidh tógáil gázaí amháin staid chodla ciorbhal comharsanach neamhghníomhach.

Úsáideann suíomhú seoscaí rogha randamach céadúil: ar gach am, léann sé ríomhairí coibhneasta dá nuaic amháin agus roghnaíonn an ceann is mó caol, gan ríoghló glóbalach agus gan snas athraitheach gach nuaic. Tá ríomhairí `CoreLoadTable` neamhspleách ar a chéile, is taca suímh amháin é toradh na rogha ní pointe comhshíneadha; is é `OwnedConnGuard` a chinneann an ceartúlacht fíor, agus athshocraíonn fáinne lán, cealaí agus dún an glacadh amháin go cruinn nuair a dhíláthann an seanchairt. Fanann staid an roghóra leis an bport ar an nuaic láithreach, `PowerOfTwo` agus `RoundRobin` in am tairiseach, `LeastLoaded` in scanadh líneach.
