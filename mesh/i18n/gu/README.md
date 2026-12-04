# hio_mesh

hio રનટાઇમનો ક્રોસ-કોર સંચાર સ્તર, શેર્ડ મેમરી મલ્ટિકોર અને થ્‍રેડ-બાઉન્ડ રનટાઇમ માટે. તે દરેક કોર જોડી માટે એક દિશાબદ્ધ સિંગલ-પ્રોડ્યુસર સિંગલ-કન્સ્યુમર ચેનલ જાળવે છે, દરેક કોર માટે એક એક્સ્ટર્નલ પ્રોડ્યુસરો સમાંતર લખી શકે તેવું ઇનબોક્સ જાળવે છે, અને સ્લીપ એજ દ્વારા ક્રોસ-કોર વેકઆપ્સ નિયંત્રિત કરે છે.

ચેનલ અને ઇનબોક્સની ઉપર ત્રણ સબસિસ્ટમ પૂરી પાડે છે: `SockDispatcher` લિસનર પાસે મળેલા અસંધાનિત સોકેટ્સને લોડ મુજબ દરેક કોર પર વિતરિત કરે છે; `SpawnHub` કોર પ્રમાણે ઇનબોક્સ ઊભા કરે છે અને તેને worker અને client માં વહેંચે છે, `SpawnClient::spawn_on` `!Send` future ને નિર્દિષ્ટ કોર પર ચલાવા માટે મોકલે છે; `Sharded<T>` દરેક કોર માટે અનુકૂલ થ્‍રેડ પર એક `!Send` સર્વિસ ઇન્સ્ટન્સ રાખે છે અને ક્રોસ-કોર કૉલની એન્ટ્રી પૂરી પાડે છે. આ બધા પાથ માત્ર અધિકૃત્ય પસંદ કરે છે, ટાસ્ક સ્ટેટ શેર કરતા નથી.

## મુખ્ય લક્ષણો

- લેઝી-ઓલોકેશનવાળો દિશાગત SPSC મેટ્રિક્સ: `MeshSpscMatrix::new(core_cnt, ring_cap)` માત્ર `core_cnt²` `CachePad<LazySpscRing<T>>` હેડરો અલોકેટ કરે છે, સ્લોટ એરે પ્રથમ લેખન સાથે અલોકેટ થાય છે. કોમ્યુનિકેશન ન કરતા directional pairs અને વાપરવામાં ન આવતી diagonal ડિગનલ્સ સ્લોટ મેમરી વાપરતી નથી. `CachePad` x86_64 અને aarch64 પર 128 બાઇટ અલાઇન્ડ છે, આસપાસના directional pairs એકબીજાની cache line માટે રાઈફ કરતા નથી. મેટ્રિક્સ `!Sync` છે, `split` દરેક કોર માટે એકમાત્ર `CoreEndpoint` કાઢે છે; એન્ડપોઇન્ટ `Send` હોઈને `!Sync` છે, જે ખાતરી કરે છે કે દરેક રિંગ પર માત્ર એક producer થ્રેડ અને એક consumer થ્રેડ છે.
- સેગ્મેન્ટેડ બોક્સ-મુક્ત MPSC ઇનબોક્સ: `MpscInbox<T>` મૂલ્યો `hio_queue::MpscSeg<T>` દ્વારા સીધાં સાચવે છે, પ્રથમ એનક્વિય પહેલાં યાદશક્તિ અલોકેશન થતું નથી, સ્થિર ટ્રાફિક 64-સ્લૉટ બ્લૉક્સ પુનઃવિનોદિત કરે છે અને બે સ્પારે બ્લૉક રાખે છે, હવે દરેક સંદેશ માટે બોક્સિંગ કરતું નથી. એનક્વિય પહેલાં `pending_cnt.fetch_add(1, Release)` કરે છે પછી મૂલ્ય લખે છે, સ્લીપ એજનું ફરી-પરિકષણ પ્રકાશિત થતાં ઘટકો ચૂકતું નથી; `try_pop` કાઢ્યા પછી `fetch_sub(1, AcqRel)` કરે છે, ભરાયેલ પણ પ્રકાશિત ન થયેલ ઘટક મળતાં બેકઓફ કરે છે ભીન્વિંકિયો નહીં, `trim_spare` સ્પારે બ્લૉક પરત કરી શકે છે. પ્રોડ્યુસરો `MpscPush<'_, T>` દ્વારા લખે છે, ઇનબોક્સ પોતે `!Sync` રહે છે, સિંગલ-કન્સ્યુમર પ્રતિબંધ સ્થાપિત છે.
- સ્લીપ એજ વેકઆપ: `CoreWakeGate<R>` ચાર અવસ્થાઓ `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` દ્વારા બંને પાસાંને નિયંત્રિત કરે છે, સ્ટેટ મશિન `hio_queue::SleepGate` પુનઃવિનોદિત કરે છે, એક્સિક્યુટર અને અન્ય hio કોમ્પોનન્ટ્સ સાથે એક જ ડેકર એજ બંધ કરે છે. પ્રોડ્યુસર પહેલાં સંદેશ પ્રકાશિત કરે છે, `light_barrier` ચલાવ્યા પછી અવસ્થા વાંચે છે; માત્ર `CORE_SLEEPING -> CORE_PENDING` એ નાનો એજ જ `RemoteWake` ને કર્નલમાં કૉલ કરે છે, બેકએન્ડ સ્વીકાર્યા પછી `CORE_NOTIFIED` સેટ કરે છે. `CORE_PENDING` પર અથડાયેલ પ્રોડ્યુસર આ ક્લેઇમની સ્થિરતાની રાહ જુએ છે, પરિપૂર્ણ ન થયેલ ક્લેઇમને સૂચિત માનતું નથી; વેકઆપ નિષ્ફળ થતાં એજ `CORE_SLEEPING` પરત થાય, આગામી પ્રોડ્યુસર (અથવા કૉલર રિટ્રાય) ફરીથી વેકઆપ શરૂ કરે. કન્સ્યુમર `prepare_sleep` પહેલાં સ્લીપ અવસ્થામાં પ્રવેશે છે (આ કાર્ય પૂરા પ્રોસેસ લેખ બફર ફ્લશ સાથે આવે છે), પછી ક્વયુ ફરી-પરિકષણ કરે છે, ખરેખર કાર્ય ન હોય ત્યારે જ સસ્પેન્સન મંજૂર; સસ્પેન્સન પછી પાછાં આવ્યાં બાદ `finish_sleep` કૉલ કરે છે. `WakeMatrix<R>` દરેક કોર માટે એક અનુકૂલ કૅશ-લાઇન-અલિયેન્ડ ગેટ સાચવે છે, `new` દ્વારા સ્વતંત્ર રીતે સ્ટેટ બનાવી શકાય, અથવા `new_with_state` દ્વારા એક્સિક્યુટરનું `CoreState` શેર કરી શકાય.
- ડિસ્ટન્ટ એક્ઝિક્યુશન `!Send` ફ્યુચર: `SpawnClient::spawn_on` નો પ્રતિબંધ `F: AsyncFnOnce() -> T + Send + 'static` અને `T: Send + 'static` છે, ક્લોઝર પર્યાવરણ અને આઉટપુટ ઇન્ટર-થ્‍રેડ જોઈએ છે, લક્ષ કોરમાં ઊભાં કરેલ ફ્યુચર `!Send` હોઈ શકે, `Rc`, `Cell`, `RefCell` ધરી શકે. લક્ષ કોર થ્‍રેડ `CoreContext` માં પ્રવેશ્યા પછી ક્લોઝર ચલાવે છે અને `try_spawn_local` વડે ફ્યુચર સ્કેજ્યુલ કરે છે; પેનિક પકડાય છે અને `MeshError::TaskPanicked` માં રૂપાંતરિત થાય છે. પરિણામ `RemoteJoinHandle<T>` દ્વારા પરત થાય છે, આ હેન્ડલ `hio_queue::Oneshot` લૉક-ફ્રી સિંગલ-વેલ્યુ ચેનલ પર આધારિત છે, લક્ષ કોર પરિણામ લૉક વગર પ્રકાશિત કરે છે, મૂળ કોર, ત્રીજા કોર, અથવા બાહ્ય એક્સિક્યુટરમાં રાહ જોઈ શકાય; હેન્ડલ ફેંકવો માત્ર રાહ છૂટકે છે, ટાસ્ક રદ નથી.
- સમમિતિક શેર્ડ કન્ટેનર: `Sharded<T>` દરેક કોર માટે અનુકૂલ થ્‍રેડ પર એક `!Send` સર્વિસ ઇન્સ્ટન્સ બનાવે છે, `invoke_on` / `invoke_on_all` / `map_reduce` ક્રોસ-કોર કૉલ કરે છે અને પરિણામો સંગ્રહિત કરે છે, `stop` પહેલાં ટાસ્કો ખાલી કરે છે પછી એકેએક પુનઃપ્રાપિત કરે છે. `invoke_on` માત્ર એક વાર વેક કરે છે: ટાસ્ક એનક્વિય થયા પછી શેર્ડનો પોતો રૂટ વેકર ટાર્ગેટ ફ્યુચર ચોક્કસ કરે છે અને લૂપ વેક કરે છે; શેર્ડ લૂપ અને સ્ટોપ સિગ્નલ એક જ લૉક-ફ્રી વેક સ્લૉટ શેર કરે છે, જૂનાં વેકર અદલાઈ જૂનાં બોક્સને રિટાયરમેન્ટ લિંકેડ લિસ્ટમાં રાખે છે, સ્લૉટનું ડિસ્પોઝિશન રાહ જોઈને મુક્ત કરે છે. `start_with_arg` કોર-પ્રતિ પરિમાણો લે છે, `start_with_enter` ડ્રાઇવર સ્થાપિત થયા પછી વર્કર થ્‍રેડ સાથે નિષ્ક્રિયા સુધી જીવંત રહે તેવો એન્ટર ગાર્ડ સ્થાપિત કરે છે, `init` અને બધી કૉલ્સને આવરી લે છે; `start_with_enter_tick` શેર્ડ એક્સિક્યુટરને કૉલરનાં રનટાઇમ ટાઇમર ટિક અપનાવવા દે છે.
- સોકેટ વિતરણ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` કોર સંખ્યા, રિંગ કૅપાસિટી, વેક મેટ્રિક્સ અને પસંદગી સિદ્ધાંત ચોક્કસ કરે છે, `split` દરેક કોરને એક `SockCorePort`, શેર કરેલ `Arc<CoreLoadTable>` અને `Arc<WakeMatrix<R>>` આપે છે. `CoreLoadTable` દરેક કોર માટે એક કૅશ-લાઇન-અલિયેન્ડ `AtomicU32` ધરાવે છે; `SelectPolicy::PowerOfTwo` માત્ર બે રિલેક્સ્ડ રિડ્સ કરે છે અને સ્થિર સમયમાં લક્ષ પસંદ કરે છે, `RoundRobin` પોર્ટ-પ્રાઇવેટ કર્સર વાપરે છે, `LeastLoaded` રેખીય સ્કેન કરે છે; રેન્ડમ સ્રોત `fastrand::Rng` છે, સીડ કૉલર દ્વારા આપવામાં આવે છે. દરેક વિતરણ પહેલાં `OwnedConnGuard::acquire` દ્વારા લક્ષ લોડ સ્લૉટ રોકવામાં આવે છે, રિંગ પૂરું, કેન્સેલ, અથવા ક્લોઝ થવા પર એન્વલોપના ડિસ્ટ્રક્શન સાથે આપોઆપ રોલબેક થાય છે. લક્ષ કોર `try_recv_from` અથવા `drain_inbox` દ્વારા `AdoptedSock<S>` પ્રાપ્ત કરે છે, સોકેટ જીવંત દરમિયાન લોડ ગણતરી જળવાય છે, ગાર્ડ મુક્તિ પછી તે કોરની ગણતરી એક ઘટાડવામાં આવે છે, અન્ય કોઈ કનેક્શન ન હોય ત્યારે શૂન્ય થાય છે.

## ફાઇલ લેઆઉટ

- `src/lib.rs`: module declarations, crate root re-exports, crate-level documentation અને global lint constraints.
- `src/error.rs`: `MeshError` ના failure branches અને `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` અને દરેક-કોર endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` અને producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` ચાર-અવસ્થા એજ અને `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` અને `hio_queue::Oneshot` પર આધારિત `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` સમમિતિક શેર્ડ કન્ટેનર, દ્વિ-ક્રિયાકાળ સ્ટાર્ટઅપ અને એન્ટર ગાર્ડ લાઈફસિકલ.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` અને `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future ની remote execution અને કોર-બાય-કોર socket dispatch નું પૂર્ણ demo.

## ઉપયોગ અને ઇન્ટરફેસ

નીચેનું પૂર્ણ runnable ઉદાહરણ `examples/spawn_dispatch.rs` નું છે:

```rust
//! વર્ક કોર પર `!Send` ફ્યુચર ચલાવો, અને મેશના કોરો વચ્ચે સોકેટો વિતરિત કરો.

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

/// ડિસ્ટન્ટ ડેરિવ્ડ વર્ક કોર સ્વીકારો.
const SPAWN_CORE: usize = 0;

/// ડિસ્પેચરને સોપવાના સોકેટોની સંખ્યા.
const CONN_CNT: usize = 16;

/// ડિસ્પેચર કવર કરતાં કોરોની સંખ્યા.
const CORE_CNT: usize = 3;

/// રિંગ કૅપાસિટી: દરેક વિતરિત સોકેટ સમાવી શકાય, ક્યુ ફૂલથી રોલબેક થતું નથી.
const RING_CAP: usize = CONN_CNT;

/// દરેક વર્ક થ્‍રેડ રાઉન્ડમાં પ્રોસેસ કરવાનાં જોબ અને ટાસ્ક બજેટ.
const BUDGET: usize = 32;

/// લિનિયર સોકેટ સિમ્યુલેશન: `Copy` નથી, તેથી વિતરણ દરમિયાન સાચાં ડિસ્ક્રિપ્ટર જેવું મૂવ થાય છે.
struct MockUnboundSock {
  /// ફાઇલ ડિસ્ક્રિપ્ટરની બદલેનો એકદૌત્વ ઓળખ.
  fd_id: usize,
}

/// સોકેટ ઓળખથી ડેરિવ્ડ ડિટર્મિનિસ્ટિક પીઅર એડ્રેસ.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// અબાઉન્ડેડ ચેનલ દ્વારા સમર્થિત વેક હેન્ડલ.
///
/// સ્લીપ ફરી-પરિકષણ અને સસ્પેન્સિયન વચ્ચે નીકળેલ વેકઆપ ક્વયુમાં રહે છે, તેથી
/// વર્ક થ્‍રેડ પહેલેથી થયેલ નોટિફિકેશન પર બ્લોક થતું નથી.
#[derive(Clone)]
struct ParkWake {
  /// સસ્પેન્ડેડ વર્ક થ્‍રેડનું વેકઆપ.
  tx: Sender<()>,
}

impl ParkWake {
  /// વર્ક થ્‍રેડ જે રાખે તે રિસીવર એન્ડ અને તેનું હેન્ડલ બનાવો.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ક્યારેય સસ્પેન્ડ ન થતો કોર માટે હેન્ડલ બનાવો.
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

/// રાહ જોતાં થ્‍રેડનું સસ્પેન્સિયન મૂકવાનું લોકલ ટાસ્ક વેકર.
struct ThreadWake {
  /// `block_on` માં બ્લોકેડ થયેલ થ્‍રેડ.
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

/// કૉલિંગ થ્‍રેડ પર `fut` ને પૂર્ણ થાય ત્યાં સુધી ડ્રાઇવ કરો.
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

/// એકલા કોર માટે ડિસ્ટન્ટ જોબ અને લોકલ ટાસ્કો ખાલી કરો, `stop` સેટ થાય ત્યાં સુધી.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` પહેલાં ક્યુમાં રહેલાં જોબો ચલાવે છે, પછી સ્લીપ ગેટનાં ફૂલ બારિયર હેઠળ
    // ઇનબોક્સ અને લોકલ ક્યુ ફરી-પરિકષણ કરે છે, પછી જ સસ્પેન્સિયન મંજૂર કરે છે.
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

/// `SPAWN_CORE` પર `!Send` ફ્યુચર ચલાવો અને પરિણામની રાહ જુઓ.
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
    // બે `Rc<Cell>` લોકલ વેરિએબલ્સ આ ફ્યુચરને `!Send` બનાવે છે; બંને માત્ર
    // વર્ક કોર પર સર્જાય છે અને વપરાય છે, ક્યારેય કૉલિંગ થ્‍રેડ પર નહીં.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // સસ્પેન્ડેડ વર્ક થ્‍રેડને મુક્ત કરો, જેથી તેનું લૂપ સ્ટોપ ફ્લેગ જોઈ શકે.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// ટૂ-રેન્ડમ સેલેક્શન દ્વારા સિમ્યુલેટેડ સોકેટો વિતરિત કરો, અને લોડ રિલીઝ ચકાસો.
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

  // કોર 0 એકસેપ્ટર તરીકે કાર્ય કરે છે: દરેક સોકેટ ટૂ-રેન્ડમ
  // પોલિસીથી પસંદ થાય છે, અને લક્ષ કોરની દિશાબદ્ધ રિંગ દ્વારા ખસેડાય છે.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // દરેક પોર્ટ પોતાનાં કોરને મોકલવાનાં સોકેટો ખાલી કરે છે.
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

  // સ્વીકૃત સોકેટો ફેંકવાથી બધાં ગાર્ડ્સ મુક્ત થાય છે, અને લોડ ટેબલ શૂન્ય થાય છે.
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

## ડિઝાઇન પ્રસંગ

ક્રોસ-કોર સંચારમાં બે સામાન્ય પદ્ધતિઓ છે: એક ગ્લોબલ ક્યુ શેર કરવી, અથવા દરેક કોર જોડી માટે સ્વતંત્ર ચેનલ ઊભી કરવી. ગ્લોબલ ક્યુ માટે ગ્લોબલ સિંક્રોનિઝેશન જોઈએ, કોરો વધુ હોય ત્યારે કંટેન્શન વધુ; સ્વતંત્ર ચેનલો કંટેન્શનને એક જ કોર જોડી સુધી સીમિત કરે છે, પણ `core_cnt²` રિંગોનાં સ્લૉટ મેમરી વાસ્તવિક કૉમ્યુનિકેશન કરતાં ઘણું વધુ હોઈ શકે. `hio_mesh` સ્વતંત્ર ચેનલોનો લૉક-ફ્રી ગુણધર્મ જાળવે છે, એસલાઈ યાદશક્તિ અલોકેશનને પ્રથમ લેખ સુધી પછીથી કરે છે: ફિક્સ્ડ કોસ્ટ માત્ર `core_cnt²` રિંગ હેડ્સ અને `core_cnt` વેક ગેટ્સ છે, વાસ્તવિક કોસ્ટ સક્રિય ડાયરેક્ટેડ જોડીઓ સાથે વધે છે. આઇડલ કોર જોડીઓ કોઈ સ્લૉટ અલોકેટ નથી કરતી, કોઈ કૅશ-લાઇન કંટેન્શન ઉભું નથી કરતી.

સ્લીપ એજ ડિઝાઇન બંને પાસાંની ખર્ચ-અસમાનતા તરફ આધારિત છે. પ્રોડ્યુસર દરેક સંદેશ પર માત્ર એક `light_barrier` અને એક સ્ટેટ રિડ કરે છે, `CORE_RUNNING` અથવા `CORE_NOTIFIED` લક્ષ સિસ્ટમ કૉલ ઉભું નથી કરતું; કન્સ્યુમર દરેક સસ્પેન્સન પર માત્ર એક `heavy_barrier` કરે છે, અને સ્લીપ સ્ટેટમાં પ્રવેશ પછી ક્વયુ ફરી-પરિકષણથી લોસ્ટ વેકઆપ વિન્ડો બંધ કરે છે. માત્ર `CORE_SLEEPING` થી `CORE_PENDING` ક્લેઇમ કરેલ પ્રોડ્યુસર જ બેકએન્ડ વેકઆપ કૉલ કરે છે, બેકએન્ડ સ્વીકાર્યા પછી `CORE_NOTIFIED` પ્રકાશિત કરે છે; નિષ્ફળતા પર `CORE_SLEEPING` પરત, પછીનાં પ્રોડ્યુસરોનું નોટિફિકેશન આ વેકઆપ ફરીથી શરૂ કરે છે. `CORE_PENDING` ઇન-ફ્લાઈટ ક્લેઇમ પર અથડાયેલ પ્રોડ્યુસર તેની સ્થિરતાની રાહ જુએ છે, તેથી "ક્લેઇમ કરાયું પરિપૂર્ણ ન થયું" એવો એજ "સૂચિત" માનવાનું નથી. ગેટ્સ કોર-પ્રતિ અલગ કૅશ-લાઇનમાં ભરાય છે, એક પ્રોડ્યુસરનું નોટિફિકેશન પડોશી કોરની સ્લીપ સ્ટેટને ઇન્વેલિડેટ નથી કરતું.

સોકેટ placement quadratic random selection વાપરે છે: દરેક વારે માત્ર બે core ની relaxed count વાંચીને હળવું પસંદ કરવામાં આવે છે, global lock જોઈતું નથી, નાબાહંકુ core ની atomic snapshot પણ જોઈતી નથી. `CoreLoadTable` ના counters સ્વતંત્ર છે, selection પરિણામ માત્ર placement hint છે synchronization point નહીં; સચોટતા `OwnedConnGuard` દ્વારા ખાતરી કરવામાં આવે છે, ring full, cancel અને close બધી envelope drop પર એક વાર precise rollback થાય છે. Selector state port સાથે આ core પર રહે છે, `PowerOfTwo` અને `RoundRobin` constant time છે, `LeastLoaded` linear scan છે.
