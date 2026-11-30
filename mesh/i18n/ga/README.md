[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Scann cumarsáide idir-nuaic iomláin rúnta hio, dírithe ar iompráil chumhna roinnte il-nuaic agus iompráil snáithíne-cheangailte. Coinníonn sé canáil dhírithe tairgeoir-amháin-úsáideoir-amháin do gach péire nuaic, inbhosca do gach nuaic inar féidir le táirgeoir seachtrach scríobh go comhghabhúnach, agus triobh-stata ghealaigh droma chomhordanú deirthe idir-nuaic.

Ar an gcanáil agus ar an inbhosca, cuirtear dhá fhoshistéim in áitiúil: scarann `SockDispatcher` seosca neamhcheangailte a ghlacann an taobh amlach amach ar na nuaic de réir uillinn; thagann `SpawnHub` inbhosca de réir nuaic agus éaglaíonn sé i meacánach agus i gcliaint, agus seolann `SpawnClient::spawn_on` `!Send` eile i bhfeidhm ar an nuaic shonrach. Ní iompraíonn an dá chosán ach úinéireacht, ní roinneann siad staid tasc.

## Príomhghnéithe

- Matraigh SPSC dhírithe le dáileadh mallmhéadú: ní dháileann `MeshSpscMatrix::new(core_cnt, ring_cap)` ach `core_cnt²` ceann `CachePad<LazySpscRing<T>>`, agus ní dháileann na heilimintí arna n-uasmhéadú ná nuair a scríobhtar ar dtús. Ní ghlacann péirí treostaithe neamhchumarsáite ná an taise diagonálach neamhúsáideach cuimhne eilimintí. Cothromaitheann `CachePad` 128 bheart ar x86_64 agus ar aarch64, ní roinneoidh péirí treostaithe in aice a chéile comhpháirt ar líne chumhachta. `!Sync` an mhatraigh, agus éaglaíonn `split` `CoreEndpoint` uathúil de réir nuaic; is `Send` na n-easpaintí ach `!Sync`, a chinneann gurb é tairgeoir amháin agus úsáideoir amháin a bhaineann le gach fáinne.
- Inbhosca MPSC ionramhaithe: dháilíonn `MpscInbox<T>` seanchairt `#[repr(C)]` do gach luach, agus tasc nod sa réimse nialas, mar sin níl ach dáileadh ceannach amháin agus aon `swap` gan fanacht ag each cur-isteach. Aistrítear an ríomhaire ardeolaí roimh an gceangal a scaoileadh, ní chaillfidh athchomhnaigh an ghealaigh droma eilimint atá á ceangal faoi láthair; nuair a théann `try_pop` ar an taobh úsáideora ar `PopRes::Busy`, úsáideann sé cúluithe, ní fhilleann sé in aice. Sreabhann tairgeoirí trí `MpscPush<'_, T>`, fanann an t-inbhosca féin `!Sync`, agus coinnítear an srian úsáideora amháin.
- Gealach trí-stata droma: comhordaíonn `CoreWakeGate<R>` leis na trí stát `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Scaoileann an tairgeoir an teachtaireacht ar dtús, ríomhann `light_barrier`, ansin léimh staid; ní thagann `RemoteWake` isteach sa chroí ach ar an ngéag an-éagrann `CORE_SLEEPING -> CORE_NOTIFIED` amháin. Téann an t-úsáideoir `prepare_sleep` isteach sa staid droma ar dtús, ríomhann `heavy_barrier`, athchomhnaigh an caitheamh, ní cheadaítear caomhnú ach nuair nach bhfuil obair fíor ann; nuair a fhilleann an caomhnú, glaochtar `finish_sleep`. Coinníonn `WakeMatrix<R>` gát aonair cothromaithe le líne chumhachta do gach nuaic, is féidir é a thógáil go neamhspleách le `new`, nó staid iompraithe a roinnt le `new_with_state` ó `CoreState` an iompraitheora.
- Rith `!Send` eile i gcearnach: is iad srianta `SpawnClient::spawn_on` ná `F: AsyncFnOnce() -> T + Send + 'static` agus `T: Send + 'static`, ní mór don timpeallacht chlois agus don aschur tras-shnáithe, is féidir leis an eile a bhfuil an clois ag tógáil ar an nuaic sprioc `!Send`, in ann `Rc`, `Cell`, `RefCell` a choinneáil. Ríomhann an nuaic sprioc an clois i ndiaidh don tsnáithe dul isteach i `CoreContext`, agus cuireann sé an eile i gclár le `try_spawn_local`; gafaítear panics agus ailíonn `MeshError::TaskPanicked` é. Filleann an toradh trí `RemoteJoinHandle<T>`, an teip bunaithe ar sheoltan athraitheach amháin, in ann fanacht ar an nuaic bhunaidh, ar thú nuaic, nó i n-íompraitheoir seachtrach; nuair a chaithtear an teip, scaoileann sé an fanacht ach ní chealaíonn sé an tasc.
- Scaip seoscaí: socraíonn `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` líon nuaic, toilleadh fáinne, gát deirthe agus polasca rogha; tugann `split` `SockCorePort` do gach nuaic, `Arc<CoreLoadTable>` comhroinnte agus `Arc<WakeMatrix<R>>`. Tá `CoreLoadTable` ina `AtomicU32` cothromaithe le líne chumhachta do gach nuaic; ní dhéanann `SelectPolicy::PowerOfTwo` ach dhá léamh coibhneasta agus roghnaíonn sprioc i am tairiseach, úsáideann `RoundRobin` cuairteoir príobháideach an phorta, déanann `LeastLoaded` scanadh líneach. Ar gach scaip, glacann `OwnedConnGuard::acquire` an seoltan uillinne ar an sprioc ar dtús; nuair a bhíonn an fáinne lán, cealaítear nó dúntar, athshocraíonn sé go huathoibríoch de réir dhíláthachta an tseancheirt. Glacann an nuaic sprioc `AdoptedSock<S>` trí `try_recv_from` nó `drain_inbox`; de réir mar a bhíonn an seosca beo, coinnítear an ríomhaire uillinne, agus nuair a scaoileann an chosainn, laghdaítear ríomhaire an nuaic sin aon uair, agus má theip ar gach nasc eile, fillean sé go nialas.

## Struchtúr modúlacha

- `src/lib.rs`: dearbhú modúlacha, ath-earraíodh fráin chrate, doiciméadú céim crate agus srian lint ginearálta.
- `src/error.rs`: na haighreachtaí teipthe `MeshError` agus ailias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` agus easpint gach nuaic `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` agus teip tairgeoira `MpscPush`.
- `src/wake.rs`: triobh-stata `CoreWakeGate` agus `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` agus seoltan fillte amháin.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` agus `SelectPolicy`.
- `examples/spawn_dispatch.rs`: taispeáint iomlán ar rith `!Send` eile i gcearnach agus ar scaip seoscaí de réir nuaic.

## Samplaí úsáide

Tugtar an sampla iomlán oibrítheach a leanas a bhaineann le `examples/spawn_dispatch.rs`:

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

## Cúlra dearaithe

Dhá chosán ghnáthaí do cheantú idir-nuaic: aon chaitheamh glóbalach roinnte, nó canáil uathúil do gach péire nuaic. Teastaíonn comhshíneadh glóbalach ón gcaitheamh roinnte, agus déanann nuaic níos mó an cur isteach níos trom; cuireann canálacha neamhspleácha an cur isteach srianach idir péir nuaic amháin, ach b'fhéidir go mbeadh cuimhne eilimintí `core_cnt²` fáinne níos mó ná an méid cumarsáide fíor. Coinníonn `hio_mesh` an t-airí neamhluathach de chanálacha neamhspleácha, agus é ag mallmhú an dáileadh eilimintí go dtí an chéad sgríobh: is í an chostas tairiseach `core_cnt²` ceann fáinne agus `core_cnt` gát deirthe amháin, agus fásann an costas fíor de réir péirí treostaithe gníomhaí. Ní dháileann péirí nuaic folmaí eilimintí, ná déanann siad cur isteach ar líne chumhachta.

Dearadh an ghealach droma chun costais neamhshiméadracha ar an dá thaobh a chosaint. Ríomhann an tairgeoir `light_barrier` amháin agus léamh staid amháin ar gach teachtaireacht, ní thugann nuaic ag rith nó ar deiris syscall; ríomhann an t-úsáideoir `heavy_barrier` amháin ar gach caomhnú, agus athchomhnaigh an caitheamh i ndiaidh dul isteach sa staid droma chun an fuinneog deirthe chaillte a chosaint. Ní ghlaoítear deireach cúilínne ach ar an teachtaireacht a sháraíonn `CORE_SLEEPING -> CORE_NOTIFIED` go deimhneach, mar sin fanann an cosán ard-srutha sa spás úsáideora, agus is é an cosán sealadach a shíoltann costas an chroí. Líonann gát nuaic le líne chumhachta neamhspleách, ní mhalairteoidh deireach ó thairgeoir staid droma nuaic in aice.

Úsáideann suíomhú seoscaí rogha randamach céadúil: ar gach am, léann sé ríomhairí coibhneasta dá nuaic amháin agus roghnaíonn an ceann is mó caol, gan ríoghló glóbalach agus gan snas athraitheach gach nuaic. Tá ríomhairí `CoreLoadTable` neamhspleách ar a chéile, is taca suímh amháin é toradh na rogha ní pointe comhshíneadha; is é `OwnedConnGuard` a chinneann an ceartúlacht fíor, agus athshocraíonn fáinne lán, cealaí agus dún an glacadh amháin go cruinn nuair a dhíláthann an seanchairt. Fanann staid an roghóra leis an bport ar an nuaic láithreach, `PowerOfTwo` agus `RoundRobin` in am tairiseach, `LeastLoaded` in scanadh líneach.
