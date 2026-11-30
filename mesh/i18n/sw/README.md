[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Tabaka la mawasiliano kati ya kiini la runtime ya hio, limelengwa kwa runtime za kumbukumbu-pamoja nyingi-kiini na za mihimili-iliyokamata. Linaloongoza njia kuelekezwa ya mtengenezi-mmoja mteja-mmoja kwa kila jozi ya kiini, linaloongoza sanduku la kupokea kwa kila kiini ambapo watoa wa nje wanaweza kuandika kwa pamoja, na linatumia mizinga ya kulala ya hali tatu kufuta ustawi kati ya kiini.

Juu ya njia na sanduku za kupokea, mifumo mbili ya ndani inatoa: `SockDispatcher` inasambaza vizindulizo visivyoingizwa vilivyopokelewa upande wa kusikiliza kwa viini kulingana na mzigo; `SpawnHub` inajenga sanduku la kupokea kwa kila kiini na kugawanya kuwa mtuza na mteja, `SpawnClient::spawn_on` inaleta `!Send` future kwa kiini kilichowekwa kutumwa. Nzile zote mbili zinahamisha uwekezaji pekee, hazishiriki hali ya kazi.

## Sifa za msingi

- Matriki ya kielekezo ya SPSC inayogawiwa kwa maelekezo: `MeshSpscMatrix::new(core_cnt, ring_cap)` inagawa tu vichwa vya `core_cnt²` vya `CachePad<LazySpscRing<T>>`, mizunguko ya nafasi inagawiwa tu kwaandikisho la kwanza. Jozi za kielekezo zisizozungumza na mstari mshali usiutumiki hazichukui kumbukumbu ya nafasi. `CachePad` ina usawazisho wa baibu 128 kwa x86_64 na aarch64, jozi za kielekezo zinazosikubaliana hazidangani mstari wa kumbukumbu. Matriki ni `!Sync`, `split` inavuta `CoreEndpoint` ya kipekee kwa kila kiini; ncha ni `Send` lakini `!Sync`, inahakikisha kila mzunguko una mtengenezi mmoja na mteja mmoja.
- Sanduku la kupokea la MPSC la kuingiza ndani: `MpscInbox<T>` inagawa envleupe ya `#[repr(C)]` kwa kila thamani, nyumba ya kuunganisha iko katika uwanja sifuri, hivyo kila kuweka mstari kuna mgawi mmoja wa kisanduku na kubadilisha moja ya `swap` bila kukutana. Kuweka mstari kwanza inaongeza hesabu ya yaliyosubiri kisha inachukulia muunganisho, kugusa tena mkingo wa kulala hakukubainishi elementi zinazounganishwa; mteja wa `try_pop` hutumia kugeuka wakati wa kukutana na `PopRes::Busy`, haijilisi. Watoa huandika kupitia `MpscPush<'_, T>`, sanduku la kupokea lisifanye `!Sync`, kikomo cha mteja-mmoja kinatimika.
- Ustawi wa mkingo wa kulala wa hali tatu: `CoreWakeGate<R>` inamuhudumia pande zote mbili kwa hali tatu `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Mtengenezi kwanza anachukulia ujumbe, anatenda `light_barrier` kisha anasoma hali; mkingo mdogo wa `CORE_SLEEPING -> CORE_NOTIFIED` tu anaita `RemoteWake` kuingia ndani ya kernel. Mteja wa `prepare_sleep` kwanza anaingia hali ya kulala, anatenda `heavy_barrier`, kisha anagusa tena mfululuo, tu kwa kukosa kazi anaruhusu kuamua; baada ya kurudi anaita `finish_sleep`. `WakeMatrix<R>` inashikilia mkingo mmoja mstari-wa-kumbukumbu kwa kila kiini, inaweza kujenga hali kwa `new`, au kushiriki `CoreState` ya mtumaji wa `new_with_state`.
- Utumaji wa mbere wa `!Send` future: kikomo cha `SpawnClient::spawn_on` ni `F: AsyncFnOnce() -> T + Send + 'static` na `T: Send + 'static`, mazingira ya ufunguo na matokeo havitaka kupitia mihimili, future iliyoundwa ndani ya kiini cha lengo inaweza kuwa `!Send`, inaweza kushikilia `Rc`, `Cell`, `RefCell`. Kiini cha lengo huendesha ufunguo baada ya mhimili kuingia `CoreContext`, na husada future kwa `try_spawn_local`; panic inachukuliwa na kubadilishwa kuwa `MeshError::TaskPanicked`. Matokeo harudishwa kupitia `RemoteJoinHandle<T>`, hiki chanya ni kiini cha atomiki ya thamani-moja, inaweza kusubiri kwenye kiini cha asili, kiini cha tatu, au mtumaji wa nje; kuzuia chanya huzuia usubiri pekee, haitakata kazi.
- Usambazaji wa kizindulizo: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` inakakamata idadi ya viini, uwezo wa mzunguko, matriki ya ustawi na sera ya kuchagua, `split` inatoa `SockCorePort` moja kwa kila kiini, `Arc<CoreLoadTable>` iliyoshirikiwa na `Arc<WakeMatrix<R>>`. `CoreLoadTable` ni `AtomicU32` moja mstari-wa-kumbukumbu kwa kila kiini; `SelectPolicy::PowerOfTwo` hufanya tu mikisimo miwili ya kupumzika na kuchagua lengo kwa muda wa kizidisho, `RoundRobin` hutumia kiwaumi cha ndani cha kiini hiki, `LeastLoaded` hufanya kuzungusha mstari. Kila usambazaji kwanza unashikilia nafasi ya mzigo ya lengo kupitia `OwnedConnGuard::acquire`, mzunguko umejaa, ukatauzi au ukuruzi, unarudi kwenye envleupe kutoroka. Kiini cha lengo kinapokea `AdoptedSock<S>` kupitia `try_recv_from` au `drain_inbox`, kizindulizo hai kinabaki hesabu ya mzigo, chanya kinarudi inapunguza hesabu ya kiini hicho kwa moja, inarudisha sifuri wakati hakuna muunganisho mwingine.

## Muundo wa moduli

- `src/lib.rs`: maagizo ya moduli, matokeo ya rasmi ya mzizi wa crate, maelezo ya kiwango cha crate na vikwazo vya kielekeo za kijamii.
- `src/error.rs`: tawi za kushindwa za `MeshError` na jina la `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` na ncha ya kila kiini `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` na chanya cha mtengenezi `MpscPush`.
- `src/wake.rs`: mkingo wa hali tatu wa `CoreWakeGate` na `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` na nafasi ya kurudi ya thamani-moja.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` na `SelectPolicy`.
- `examples/spawn_dispatch.rs`: maonyesho kamili ya kutumwa mbere wa `!Send` future na usambazaji wa kizindulizo kwa kila kiini.

## Mifano ya matumizi

Mfano kamili unaotendeka unaofuata unalingana na `examples/spawn_dispatch.rs`:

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

## Mazingira ya muundo

Mawasiliano kati ya kiini yana njia mbili za kawaida: kushiriki kizunguko kimoja cha jumla, au kujenga njia za kujitegemea kwa kila jozi ya kiini. Kizunguko cha jumla kinahitaji usawazisho wa jumla, viini vingi zaidi ni mshikwano mkubwa zaidi; njia za kujitegemea zinakwamata mshikwano katika jozi moja ya viini, lakini kumbukumbu ya nafasi za mizunguko `core_cnt²` inaweza kuzaidi mawasiliano ya kweli. `hio_mesh` inahifadhi hali isiyo na nguzo ya njia za kujitegemea, wakati inasogoa uwagizi wa nafasi hadi kuandikisho la kwanza: gharama ya kukamata ni tu vichwa vya mizunguko `core_cnt²` na mizinga ya ustawi `core_cnt`, gharama halisi inakua na jozi za kielekezo zinazofanya kazi. Jozi za kiini zisizofanya kazi hazigawi nafasi wala hazisababishi mshikwano wa mistari ya kumbukumbu.

Muundo wa mkingo wa kulala unalenga gharama isiyolingana pande zote. Mtengenezi kwa kila ujumbe hufanya tu `light_barrier` moja na kusoma hali moja, lengo linachofanya au limeloniwa halisababhi kwaumri wa mfumo; mteja kila kuamua hufanya tu `heavy_barrier` moja, na kutumia kugusa tena mfululuo baada ya hali ya kulala kufunga sanduku la ustawi uliosahaulika. Ujumbe anao kuelekea kweli `CORE_SLEEPING -> CORE_NOTIFIED` ni huo unaita mtayarishaji wa ushawishi wa kugandisha, hivyo njia ya kasi-njema inabaki katika hali ya mtumiaji, njia ya utumwa hushindwa gharama ya kernel. Mizinga inajaa mistari ya kumbukumbu ya kujitegemea kwa kila kiini, taarifa ya mtengenezi mmoja haiswali hali ya kulala ya kiini kinachokoani.

Uwekaji wa kizindulizo unatumia uchaguzi wa nasibu wa pili: kila wakati inasoma tu hesabu mbili za viini vinavipumzika na kuchagua nyepesi zaidi, hakuhitaji nguzo ya jumla, wala haitaki picha ya atomiki ya viini vyote. Hesabu za `CoreLoadTable` zote ziko huru, matokeo ya uchaguzi ni tawuni tu ya uwekaji si point ya usawazisho; usahihi halisi unahakikishwa na `OwnedConnGuard`, mzunguko umejaa, ukatauzi na ukuruzi zote zinarudi mahali pamoja moja wakati wa kutoroka envleupe. Hali ya mchaguzi inabaki na kila kiini cha mstari mwingine hiki, `PowerOfTwo` na `RoundRobin` ni muda wa kizidisho, `LeastLoaded` ni kuzungusha mstari.
