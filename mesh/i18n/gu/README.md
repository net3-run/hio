[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio રનટાઇમનો ક્રોસ-કોર કોમ્યુનિકેશન સ્તર, જે શેરેડ મેમરી મલ્ટિકોર અને થ્રેડ-બાઇન્ડેડ રનટાઇમ માટે છે. તે દરેક કોરની જોડી માટે એક દિશાગત single-producer single-consumer ચેનલ જાળવે છે, દરેક કોર માટે એક એવું ઇનબોક્સ જાળવે છે જેમાં બહારના પ્રોડ્યુસરો સમાનાંતરે લખી શકે, અને ત્રિ-અવસ્થા સ્લીપ-એજ દ્વારા ક્રોસ-કોર વેકઅપને ટ્યુન કરે છે.

ચેનલ અને ઇનબોક્સ પર બે સબસિસ્ટમ પ્રદાન કરે છે: `SockDispatcher` લિસનિંગ પાસે પ્રાપ્ત થયેલા બિન-બાઇન્ડેડ સોકેટ્સને લોડ પ્રમાણે વિવિધ કોર પર વિખેરે છે; `SpawnHub` કોર-પ્રમાણે ઇનબોક્સ બનાવે છે અને worker અને client માં વહેંચે છે, `SpawnClient::spawn_on` `!Send` future ને નિર્દિષ્ટ કોર પર ચલાવવા માટે મોકલે છે. બંને પાસાં માત્ર ownership સ્વિચ કરે છે, task state શેર કરતી નથી.

## મુખ્ય લક્ષણો

- લેઝી-ઓલોકેશનવાળો દિશાગત SPSC મેટ્રિક્સ: `MeshSpscMatrix::new(core_cnt, ring_cap)` માત્ર `core_cnt²` `CachePad<LazySpscRing<T>>` હેડરો અલોકેટ કરે છે, સ્લોટ એરે પ્રથમ લેખન સાથે અલોકેટ થાય છે. કોમ્યુનિકેશન ન કરતા directional pairs અને વાપરવામાં ન આવતી diagonal ડિગનલ્સ સ્લોટ મેમરી વાપરતી નથી. `CachePad` x86_64 અને aarch64 પર 128 બાઇટ અલાઇન્ડ છે, આસપાસના directional pairs એકબીજાની cache line માટે રાઈફ કરતા નથી. મેટ્રિક્સ `!Sync` છે, `split` દરેક કોર માટે એકમાત્ર `CoreEndpoint` કાઢે છે; એન્ડપોઇન્ટ `Send` હોઈને `!Sync` છે, જે ખાતરી કરે છે કે દરેક રિંગ પર માત્ર એક producer થ્રેડ અને એક consumer થ્રેડ છે.
- intrusive MPSC ઇનબોક્સ: `MpscInbox<T>` દરેક મૂલ્ય માટે એક `#[repr(C)]` એનવલોપ અલોકેટ કરે છે, લિંક નોડ ફીલ્ડ ઝેરો પર છે, તેથી એક enqueue માં માત્ર એક boxing allocation અને એક wait-free `swap` થાય છે. enqueue પહેલા pending count વધારે છે અને પછી link release કરે છે, સ્લીપ-એજ રી-ચેક લિંકિંગમાં હોયેલું ઘટક ચૂકવાતું નથી; consumer પાસે `try_pop` `PopRes::Busy` મળવા પર backoff વાપરે છે, spin કરતું નથી. Producer `MpscPush<'_, T>` દ્વારા લખે છે, ઇનબોક્સ પોતે `!Sync` રહે છે, single-consumer constraint જળવાય છે.
- ત્રિ-અવસ્થા સ્લીપ-એજ વેકઅપ: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ત્રણ અવસ્થાઓથી બંને પાસાંને ટ્યુન કરે છે. Producer પહેલા message release કરે છે, `light_barrier` ચલાવ્યા પછી state વાંચે છે; માત્ર `CORE_SLEEPING -> CORE_NOTIFIED` આ સાંકડો edge પર `RemoteWake` ઓપરેટિંગ સિસ્ટમમાં કોલ કરે છે. Consumer `prepare_sleep` પહેલા સ્લીપ સ્ટેટમાં દાખલ થાય છે, `heavy_barrier` ચલાવે છે, પછી queue રી-ચેક કરે છે, ખરેખરે કામ ન હોય તો માત્ર suspend મંજૂર છે; suspend પાછા આવ્યા પછી `finish_sleep` કોલ કરે છે. `WakeMatrix<R>` દરેક કોર માટે એક અલગ cache-line-aligned gate જાળવે છે, `new` વડે સ્વતંત્ર સ્ટેટ બનાવી શકાય, અથવા `new_with_state` વડે executor ના `CoreState` ને શેર કરી શકાય.
- remote પર `!Send` future ચલાવવું: `SpawnClient::spawn_on` ની constraints `F: AsyncFnOnce() -> T + Send + 'static` અને `T: Send + 'static` છે, closure environment અને output થ્રેડ-ક્રોસ કરવામાં આવે છે, target કોરમાં બનાવવામાં આવતું future `!Send` હોઈ શકે છે, `Rc`, `Cell`, `RefCell` ધરાવી શકે છે. Target કોર thread `CoreContext` માં દાખલ થયા પછી closure ચલાવે છે અને `try_spawn_local` વડે future schedule કરે છે; panic capture થઈને `MeshError::TaskPanicked` માં convert થાય છે. પરિણામ `RemoteJoinHandle<T>` દ્વારા પરત આવે છે, જે single-value atomic slot પર આધારિત છે, original core, third core, અથવા external executor માં await કરી શકાય છે; handle drop કરવાથી માત્ર await release થાય છે, task cancel થતું નથી.
- સોકેટ ડિસ્પેચ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` core count, ring capacity, wake matrix, અને selection policy fixed કરે છે, `split` દરેક કોર માટે એક `SockCorePort`, shared `Arc<CoreLoadTable>` અને `Arc<WakeMatrix<R>>` આપે છે. `CoreLoadTable` દરેક કોર માટે એક cache-line-aligned `AtomicU32` છે; `SelectPolicy::PowerOfTwo` માત્ર બે relaxed reads કરે છે અને constant time માં target pick કરે છે, `RoundRobin` port-private cursor વાપરે છે, `LeastLoaded` linear scan કરે છે. દરેક dispatch માં પહેલા `OwnedConnGuard::acquire` target load slot occupy કરે છે, ring full, cancel અથવા close પર envelope drop સાથે આપોઆપ rollback થાય છે. Target core `try_recv_from` અથવા `drain_inbox` દ્વારા `AdoptedSock<S>` મેળવે છે, socket લાઇવ હોવા દરમિયાન load count જળવાય છે, guard release થયા પછી એ core ની count ઘટાડવામાં આવે છે, બીજા કોઈ connection ન હોય ત્યારે zero પર પાછી આવે છે.

## મોડ્યુલ રચના

- `src/lib.rs`: module declarations, crate root re-exports, crate-level documentation અને global lint constraints.
- `src/error.rs`: `MeshError` ના failure branches અને `Result<T>` alias.
- `src/spsc.rs`: `MeshSpscMatrix` અને દરેક-કોર endpoint `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` અને producer handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` ત્રિ-અવસ્થા edge અને `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` અને single-value return slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` અને `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future ની remote execution અને કોર-બાય-કોર socket dispatch નું પૂર્ણ demo.

## ઉપયોગના ઉદાહરણ

નીચેનું પૂર્ણ runnable ઉદાહરણ `examples/spawn_dispatch.rs` નું છે:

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

## ડિઝાઇન પ્રસંગ

ક્રોસ-કોર કોમ્યુનિકેશન માટે બે સામાન્ય પદ્ધતિઓ છે: એક global queue શેર કરવો, અથવા દરેક કોરની જોડી માટે અલગ ચેનલ બનાવવી. Global queue ને global synchronization જોઈએ છે, core વધીએ તો contention વધે છે; અલગ ચેનલ contention ને એક જોડી કોર વચ્ચે સીમિત કરે છે, પરંતુ `core_cnt²` ring ની slot memory વાસ્તવિક communication volume કરતાં ઘણી વધારે હોઈ શકે છે. `hio_mesh` અલગ ચેનલોના lock-free ગુણ ધરાવે છે, પરંતુ slot allocation ને પ્રથમ લેખન સુધી પાછું ઠેલે છે: fixed cost માત્ર `core_cnt²` ring headers અને `core_cnt` wake gates છે, વાસ્તવિક cost active directional pairs સાથે વધે છે. Idle core pairs slots allocate કરતી નથી, cache line contention પણ ઊજાતી નથી.

સ્લીપ-એજ ડિઝાઇન બંને પાસાંના cost asymmetry પર છે. Producer દરેક message પર માત્ર એક `light_barrier` અને એક state read ચલાવે છે, running અથવા already-notified target પર system call ઉત્પન્ન થતી નથી; consumer દરેક suspend પર માત્ર એક `heavy_barrier` ચલાવે છે, અને sleep state માં દાખલ થયા પછી queue re-check થી lost-wakeup windowને ઢાંકે છે. માત્ર ખરેખરે `CORE_SLEEPING -> CORE_NOTIFIED` edge પાર કરતી message backend wake કોલ કરે છે, તેથી high-throughput path user-space માં રહે છે, idle path kernel cost ભારે છે. Gate દરેક core પર અલગ cache line fill કરે છે, એક producer ની notification આસપાસના core ના sleep state ને invalidate કરતી નથી.

સોકેટ placement quadratic random selection વાપરે છે: દરેક વારે માત્ર બે core ની relaxed count વાંચીને હળવું પસંદ કરવામાં આવે છે, global lock જોઈતું નથી, નાબાહંકુ core ની atomic snapshot પણ જોઈતી નથી. `CoreLoadTable` ના counters સ્વતંત્ર છે, selection પરિણામ માત્ર placement hint છે synchronization point નહીં; સચોટતા `OwnedConnGuard` દ્વારા ખાતરી કરવામાં આવે છે, ring full, cancel અને close બધી envelope drop પર એક વાર precise rollback થાય છે. Selector state port સાથે આ core પર રહે છે, `PowerOfTwo` અને `RoundRobin` constant time છે, `LeastLoaded` linear scan છે.
