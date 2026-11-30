[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio రన్‌టైమ్‌లోని క్రాస్-కోర్ కమ్యూనికేషన్ స్థరం, షేర్డ్ మెమరీ మల్టీ-కోర్ మరియు థ్రెడ్-బౌండెడ్ రన్‌టైమ్‌లకు దిగ్‌బ్రహ్మణం. ప్రతి కోర్ జంటకు ఒక దిశాబద్ధం ఏక-ఉత్పాదకం-ఏక-వినియోగదారు ఛానెల్‌ను, ప్రతి కోర్‌కు బాహ్య ఉత్పాదకం సమాంతరంగా రాయగల ఇన్‌బాక్స్‌ను నిర్వహిస్తుంది, మరియు త్రి-స్థితి నిద్ర అంచు ద్వారా క్రాస్-కోర్ జాగృతిని సమన్వయం చేస్తుంది.

ఛానెల్‌లు మరియు ఇన్‌బాక్స్‌ల పైన రెండు ఉప-వ్యవస్థలు: `SockDispatcher` లిస్టెనింగ్ వైపు తీసుకున్న అబౌండెడ్ సాకెట్‌లను లోడ్ ఆధారంగా వివిధ కోర్లకు విభజిస్తుంది; `SpawnHub` కోర్‌లకు ఇన్‌బాక్స్‌లను సృష్టించి వాటిని worker మరియు clientగా విభజిస్తుంది, `SpawnClient::spawn_on` `!Send` future ని నిర్దిష్ట కోర్‌పై execute చేయడానికి డిలివర్ చేస్తుంది. రెండు మార్గాలు అధిక్షేపణను మాత్రమే బదిలీ చేస్తాయి, టాస్క్ స్థితిని షేర్ చేయవు.

## ప్రధాన లక్షణాలు

- లేజీగా అలొకేట్ చేయబడే దిశాబద్ధం SPSC మాత్రిక: `MeshSpscMatrix::new(core_cnt, ring_cap)` కేవలం `core_cnt²` `CachePad<LazySpscRing<T>>` హెడర్‌లను అలొకేట్ చేస్తుంది, స్లాట్ అరేలు మొదటి రాయుట వద్దే అలొకేట్ చేయబడతాయి. కమ్యూనికేట్ అనయిన దిగ్‌ధిశ జంటలు మరియు వినియోగించని నిరూపకోణాలు స్లాట్ మెమరీని అనుభవించవు. `CachePad` x86_64 మరియు aarch64 పైన 128 బైట్లకు సమలేఖనం చేయబడుతుంది, అనుచిత దిగ్‌ధిశ జంటలు cache line పై పోటీ చేయవు. మాత్రిక `!Sync`, `split` ప్రతి కోర్‌కు ఏకైక `CoreEndpoint` ని విభజిస్తుంది; ఎండ్‌పాయింట్లు `Send` కానీ `!Sync`, ప్రతి ring కి ఒక ఉత్పాదకం థ్రెడ్ మరియు ఒక వినియోగదారు థ్రెడ్ ఉండేలా హామీ ఇస్తుంది.
- ప్రవేశం MPSC ఇన్‌బాక్స్: `MpscInbox<T>` ప్రతి విలువకు ఒక `#[repr(C)]` ఎన్‌వలప్‌ను అలొకేట్ చేస్తుంది, లింక్ నోడ్ ఫీల్డ్ సున్నాలో ఉండటం వల్ల ఒక enqueue కేవలం ఒక boxing allocation మరియు ఒక wait-free `swap` మాత్రమే అవసరం. enqueue ముందుగా pending count ను పెంచి తర్వాత లింక్‌ను release చేస్తుంది, నిద్ర అంచు వద్ద re-check linking అయిన element ని మిస్ చేయదు; consumer వైపు `try_pop` `PopRes::Busy` ని కలుగలిగాడు eventuate, busy-wait చేయదు. ఉత్పాదకం `MpscPush<'_, T>` ద్వారా రాయడం చేస్తుంది, ఇన్‌బాక్స్ తాను `!Sync` గా ఉంటుంది, ఏక-వినియోగదారు ఆవశ్యకత నెలకొనబడుతుంది.
- త్రి-స్థితి నిద్ర అంచు జాగృతి: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` మూడు స్థితులతో రెండు వైపులను సమన్వయం చేస్తుంది. ఉత్పాదకం ముందుగా message ని release చేసి, `light_barrier` ని రన్ చేసి, స్థితిని చదువుతుంది; కేవలం `CORE_SLEEPING -> CORE_NOTIFIED` ఈ ఎండ్జ్ మాత్రమే `RemoteWake` ని call చేసి కర్నెల్‌లోకి వెళ్తుంది. consumer `prepare_sleep` ముందుగా sleeping స్థితికి చేరుకుంటుంది, `heavy_barrier` ని రన్ చేస్తుంది, తర్వాత క్యూను re-check చేస్తుంది, నిజంగా పని లేనప్పుడు మాత్రమే suspend అనుమతించబడుతుంది; suspend తర్వాత తిరిగి వచ్చినప్పుడు `finish_sleep` ని call చేస్తుంది. `WakeMatrix<R>` ప్రతి కోర్‌కు ఒక అమూల్యం cache-line-aligned gate ని నిలుపుతుంది, `new` ద్వారా స్వతంత్రంగా సృష్టించవచ్చు, లేదా `new_with_state` ద్వారా executor యొక్క `CoreState` ని షేర్ చేసుకోవచ్చు.
- రిమోట్‌గా `!Send` future ని execute చేయడం: `SpawnClient::spawn_on` యొక్క ఆవశ్యకతలు `F: AsyncFnOnce() -> T + Send + 'static` మరియు `T: Send + 'static`, closure environment మరియు output రంగులు cross-thread అవసరం, closure లక్ష్య కోర్ లోపల నిర్మించబడే future `!Send` అయి ఉండవచ్చు, `Rc`, `Cell`, `RefCell` ని పట్టుకోవచ్చు. లక్ష్య కోర్ థ్రెడ్ `CoreContext` లోకి నమోదైన తర్వాత closure ని execute చేసి, `try_spawn_local` ద్వారా future ని schedule చేస్తుంది; panic క్యాచ్ చేయబడి `MeshError::TaskPanicked` గా మార్చబడుతుంది. ఫలితం `RemoteJoinHandle<T>` గా తిరిగి వస్తుంది, ఈ handle ఏక-విలువ atomic slot పై ఆధారపడి ఉంటుంది, మూల కోర్‌లో, మూడవ కోర్‌లో, లేదా బాహ్య executor లో await చేయవచ్చు; handle ని drop చేయడం await ని మాత్రమే రద్దు చేస్తుంది, టాస్క్‌ను రద్దు చేయదు.
- సాకెట్ డిస్‌పాచింగ్: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` కోర్ సంఖ్యను, ring సామర్థ్యాన్ని, wake మాత్రికను మరియు ఎంపిక వ్యూహాన్ని నిర్దేశిస్తుంది, `split` ప్రతి కోర్‌కు ఒక `SockCorePort`, షేర్ చేయబడే `Arc<CoreLoadTable>` మరియు `Arc<WakeMatrix<R>>` ను అందిస్తుంది. `CoreLoadTable` ప్రతి కోర్‌కు ఒక cache-line-aligned `AtomicU32`; `SelectPolicy::PowerOfTwo` రెండు relaxed reads మాత్రమే చేసి constant time లో లక్ష్యం ఎంచుకుంటుంది, `RoundRobin` పోర్ట్‌కు అనుచితం cursor వాడుతుంది, `LeastLoaded` linear scan. ప్రతి డిస్‌పాచ్ ముందుగా `OwnedConnGuard::acquire` లక్ష్యం లోడ్ slot ని ఆక్రమిస్తుంది, ring నింపబడినప్పుడు, cancel లేదా close వద్ద ఎన్‌వలప్ drop తో స్వయంచాలకంగా rollback అవుతుంది. లక్ష్యం కోర్ `try_recv_from` లేదా `drain_inbox` ద్వారా `AdoptedSock<S>` ని పొందుతుంది, సాకెట్ జీవించేకాలంలో లోడ్ గణన నిలుస్తుంది, guard release తర్వాత ఆ కోర్ యొక్క గణన ఒకటి తగ్గుతుంది, ఇతర connections లేనప్పుడు సున్నాకు వస్తుంది.

## మోడ్యుల్ నిర్మాణం

- `src/lib.rs`: మోడ్యుల్ ప్రకటనలు, crate రూట్ re-export, crate-స్థాయి పత్రీకరణ మరియు global lint ఆవశ్యకతలు.
- `src/error.rs`: `MeshError` యొక్క విఫల సుగమాల మరియు `Result<T>` అలియాస్.
- `src/spsc.rs`: `MeshSpscMatrix` మరియు ప్రతి-కోర్ ఎండ్‌పాయింట్ `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` మరియు ఉత్పాదకం handle `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` త్రి-స్థితి అంచు మరియు `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` మరియు ఏక-విలువ వాపస్ slot.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` మరియు `SelectPolicy`.
- `examples/spawn_dispatch.rs`: రిమోట్‌గా `!Send` future ని execute చేయడం మరియు కోర్‌లకు సాకెట్‌లను డిస్‌పాచ్ చేయడం యొక్క సమగ్ర దర్శనం.

## ఉపయోగ ఉదాహరణ

కింది సమగ్రం అధిక్షేపన-కాగల ఉదాహరణ `examples/spawn_dispatch.rs` కి అనుగుణం:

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

## రూపకల్పన నేపథ్యం

క్రాస్-కోర్ కమ్యూనికేషన్‌కు రెండు సాధారణ పద్ధతులు ఉన్నాయి: ఒక వ్యాలమ్ క్యూను షేర్ చేయడం, లేదా ప్రతి కోర్ జంటకు ప్రత్యేక ఛానెల్‌ను సృష్టించడం. వ్యాలమ్ క్యూ వ్యాలమ్ సమన్వయం అవసరం, కోర్‌లు ఎక్కువైనప్పుడు పోటీ మరింత భారం; ప్రత్యేక ఛానెల్‌లు పోటీని ఒక కోర్ జంటకు పరిమితి చేస్తాయి, కానీ `core_cnt²` ring అరేల స్లాట్ మెమరీ నిజమైన కమ్యూనికేషన్ నికరం కంటే చాలా ఎక్కువ అయి ఉండవచ్చు. `hio_mesh` ప్రత్యేక ఛానెల్‌ల lock-free లక్షణాన్ని కాపాడుతూ, స్లాట్ అలొకేషన్‌ను మొదటి రాయుట వరకు వాయిదా వేస్తుంది: స్థిర ఖర్చు కేవలం `core_cnt²` ring హెడర్‌లు మరియు `core_cnt` wake గేట్‌లు, అసలు ఖర్చు active దిగ్‌ధిశ జంటలతో పెరుగుతుంది. ఆశ్వాస్ కోర్ జంటలు స్లాట్‌లను అలొకేట్ చేయవు, cache line పోటీని కూడా ఉత్పత్తి చేయవు.

నిద్ర అంచు రూపకల్పన రెండు వైపుల ఖర్చు అసమానతకు దిగ్‌బ్రహ్మణం. ఉత్పాదకం ప్రతి సందేశంపై ఒక `light_barrier` మరియు ఒక స్థితి చదువుట మాత్రమే రన్ చేస్తుంది, running లేదా already-notified లక్ష్యం system call ని తీసుకురాదు; consumer ప్రతి suspend వద్ద ఒక `heavy_barrier` మాత్రమే రన్ చేస్తుంది, మరియు sleeping స్థితికి నమోదైన తర్వాత క్యూ re-check lost-wakeup విండావును మూసివేస్తుంది. కేవలం `CORE_SLEEPING -> CORE_NOTIFIED` ని నిజంగా ఎగువబడే సందేశం మాత్రమే backend wake ని call చేస్తుంది, అందువల్ల high-throughput మార్గం user-space లో నిలుస్తుంది, idle మార్గం మాత్రమే కర్నెల్ ఖర్చును అనుభవిస్తుంది. గేట్‌లు కోర్‌లకు అనుచితంగా cache line లో నింపబడతాయి, ఒక ఉత్పాదకం యొక్క notification పక్కనే కోర్ యొక్క sleeping స్థితిని invalidate చేయదు.

సాకెట్ ప్లేస్‌మెంట్ రెండు-సెకండ్ random ఎంపికను వాడుతుంది: ప్రతిసారీ రెండు కోర్ల relaxed గణనలు మాత్రమే చదువుని తేలికైనవాని ఎంచుకుంటుంది, వ్యాలమ్ lock అవసరం లేదు, మరియు అన్ని కోర్ల atomic snapshot అవసరం లేదు. `CoreLoadTable` గణనలు ఒక్కొక్కటిగా స్వతంత్రం, ఎంపిక ఫలితం కేవలం placement hint మాత్రమే, సమన్వయం బిందువు కాదు; నిజమైన correctness `OwnedConnGuard` ద్వారా హామీ ఇవ్వబడుతుంది, ring నింపబడటం, cancel మరియు close ఎన్‌వలప్ drop వద్ద ఖచ్చితంగా ఒక ఆక్రమణను rollback చేస్తుంది. selector స్థితి పోర్ట్ తో ప్రతి కోర్‌లో ఉంటుంది, `PowerOfTwo` మరియు `RoundRobin` constant-time, `LeastLoaded` linear scan.
