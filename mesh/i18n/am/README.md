[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

የhio የራንታይም መካከል-ኮር ግክፊት ንጽፍ፣ ለማካፈያ-ማህደር ባለ-ብዙ-ኮር እና ለስፌተኛ-ተቋሰጥ የራንታይም ገንባታ የተነደፈ። ለእያንዳንዱ ኮር ጥንድ አንድ አቅጣጫዊ SPSC መንገድ ይይዛል፤ ለእያንዳንዱ ኮር ውጫዊ ላኪዎች በተናጸል መጻጻት የሚችሉ አጽንዕጣ ይይዛል፤ እና በሶስተ-ሁኔታ ንብርት-ጠርዝ የኮሮችን መንቀጥቀጥ ይተቃለላል።

በመንገዶቹና በአጽንዕጣዎቹ ላይ ሁለት ውጫዊ ሥርዓቶች ይሰጣሉ፤ `SockDispatcher` በማዳጎጃ ጎን ያገኙ ያልተከፈቱ ሶኬቶችን በክፈት በኮሮቹ ይተንከባባላል፤ `SpawnHub` በኮር አጽንዕጣ ይገነባል እና ከ worker ና client ይነጠባባቃል፣ `SpawnClient::spawn_on` `!Send` ፊውቸርን ወደ የተመደበ ኮር ይላካል። ሁለቱም መንገዶች ባህሪን ብቻ ይሸላሉ፣ የተግባር ሁኔታ አያካፈሉም።

## ዋና ንቁ ነጥቦች

- በድግ ይከፈላል የሚለው አቅጣጫዊ SPSC ማትሬክስ፤ `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` የሆኑ `CachePad<LazySpscRing<T>>` መጀመሪያዎችን ብቻ ይከፈላል፣ የስፋት ወንበሮች ደረጃ በመጀመሪያው ጊዜ ብቻ ነው የሚከፈሉት። ያልተገክከሉ አቅጣጫዊ ጥንዶችና ያልተጠቀሙ ላይና-ገጽ-ወረቀቶች የስፋት ማህደር አይወስዱም። `CachePad` በ x86_64 እና aarch64 ላይ በ128 ባይት ይስስ፣ ተጠላገፉ አቅጣጫዊ ጥንዶች የካሹ ሥድስት አያመክሩም። ማትሬክሱ `!Sync` ሲሆን፣ `split` በኮር ብቸኛውን `CoreEndpoint` ይቆጣል፤ መገባዳግቡ `Send` ሆነ ግን `!Sync` አይደለም፣ ለእያንዳንዱ ወረቀት አንድ ላኪ ስፌተኛ እና አንድ ጣታዊ ስፌተኛ ብቻ እንደሆነ ያረጋግጣል።
- የሚገባበት MPSC አጽንዕጣ፤ `MpscInbox<T>` ለእያንዳንዱ ዋጋ አንድ `#[repr(C)]` ማሳጠጥ ይከፈላል፣ የማገናኛ ነጥቡ በሜዳ-ዜሮ ላይ ስለሆነ፣ አንድ ጊዜ መግባት አንድ ማሳጠጥ ክፈሊት እና አንድ ያለመጠባበቅ `swap` ብቻ ይፈጥራል። መግባት በመጀመሪያ የሚጠብቀውን ቁጥር ያሳድጋል ከዚያም ማገናኘቱን ያወጣል፣ የንብርት-ጠርዝ መገመገም እያገናኘ ባላለውን ንጥሚጣ አይተንቀርም፤ የጣታዎች ወገን `try_pop` `PopRes::Busy` ከተገናዘበ በመጨረሻ ይጠቀማል፣ አቅጣጫ ሳይሰጥ ነው። ላኪው በ `MpscPush<'_, T>` ያጽፋል፣ አጽንዕጣው ራሱ `!Sync` ሲቆይ፣ የአንድ-ጣታዊ ሁኔታ ይጠበቃል።
- ሶስተ-ሁኔታ ንብርት-ጠርዝ መንቀጥቀጥ፤ `CoreWakeGate<R>` በ `CORE_RUNNING`፣ `CORE_SLEEPING`፣ `CORE_NOTIFIED` ሶስት ሁኔታዎች ሁለቱን ወገኖች ይተቃለላል። ላኪው ምልክቱን በመጀመሪያ ያወጣል፣ `light_barrier` ከተጠበቀ በኋላ ሁኔታውን ያነብ; `CORE_SLEEPING -> CORE_NOTIFIED` ይህ ድፍ-ጠርዝ ብቻ `RemoteWake` ለኩነት ይጠራል። ጣታዊው `prepare_sleep` በመጀመሪያ ወደ ንብርት-ሁኔታ ይገባል፣ `heavy_barrier` ያደርጋል፣ ከዚያም ሰንጠረዡን ዳግም ይገመግማል፣ በእጅጉ ኢ ሥራ ከሌለ ይቀጥላል፤ ከተቀጠፈ በኋላ `finish_sleep` ይጠራል። `WakeMatrix<R>` ለእያንዳንዱ ኮር የተለየ የካሹ-ስድስት-ተሳመረ ዶራ ይጠብቃል፤ በ `new` በራሱ ሁኔታ ሊገነባ ይችላል፣ ወይስ በ `new_with_state` የገኛውን `CoreState` ሊያካፍል ይችላል።
- ርቀት-ገኛ `!Send` ፊውቸር፤ `SpawnClient::spawn_on` ሁኔታዎች `F: AsyncFnOnce() -> T + Send + 'static` እና `T: Send + 'static` ናቸው፣ የኩላል-አከባቢ እና ፍጸታ በስፌተኞች መካከል ያስፈልጋሉ፣ ኩላሉ በዕቅባት-ኮር ውስጥ የሚገነባው ፊውቸር `!Send` ሊሆን ይችላል፣ `Rc`፣ `Cell`፣ `RefCell` ሊያስቀምጥ ይችላል። ዕቅባት-ኮሩ ስፌተኛው ወደ `CoreContext` ከገባ በኋላ ኩላሉን ያካሂዳል፣ እና በ `try_spawn_local` ፊውቸሩን ያስጀምራል፤ ፓኒክ ይጠገዳል እና ወደ `MeshError::TaskPanicked` ይቀየራል። ውጤቱ በ `RemoteJoinHandle<T>` ይመለሳል፣ ይህ እጅ-ተቀባይ ለአንድ-ዋጋ አቶሚክ ስፋት ላይ የተመሰረተ ሲሆን፣ በመጀመሪያው ኮር፣ በኛይ-ኮር ወይስ በውጫዊ ገኛ ውስጥ መጠበቅ ይችላል፤ እጅ-ተቀባዩን ማፍረስ መጠበቅን ብቻ ይታገላል፣ ተግባሩን አያጠፋም።
- የሶኬት ማከፋፈሊያ፤ `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` የኮር ቁጥር፣ የወረቀት አቅም፣ የመንቀጥቀጥ ማትሬክስ እና የመምረጫ መርህ ይጣፋል፣ `split` ለእያንዳንዱ ኮር አንድ `SockCorePort`፣ የተካፈለ `Arc<CoreLoadTable>` እና `Arc<WakeMatrix<R>>` ይሰጣል። `CoreLoadTable` ለእያንዳንዱ ኮር የተሳመረ የካሹ-ስድስት `AtomicU32` ነው፤ `SelectPolicy::PowerOfTwo` ሁለት የመፈጸሚያ-ግለፀታ ማንበብ ብቻ ያደርጋል እና በቋሚ ጊዜ ዕቅጥ ጠቆም ይምረጣል፣ `RoundRobin` የፖርት ተለዋዋጭ አዶ ይጠቀማል፣ `LeastLoaded` መስመራዊ ማፈልግ ያደርጋል። ለእያንዳንዱ ማከፋፈሊያ በመጀመሪያ `OwnedConnGuard::acquire` ዕቅባት-ክፈት ስፋት ይይዛል፣ ወረቀቱ ሙሉ ከሆነ፣ ሲጠፋ ወይስ ሲዝጋ ከማሳጠጡ መበቃቀል ለራሱ ይመለሳል። ዕቅባት-ኮሩ በ `try_recv_from` ወይስ `drain_inbox` `AdoptedSock<S>` ያገኛል፣ ሶኬቱ ሕያው ከሆነ የክፈት ቁጥር ይጠበቃል፣ ባላይኑ ከተፈታ ኮሩን ቁጥር አንድ ያቅንጥባል፣ ሌላ ግንኙነት ከሌለ ወደ ዜሮ ይመለሳል።

## የሞዱል አቀማመጥ

- `src/lib.rs`፡ የሞዱል ገልጻይ፣ የክሬት መሠረት-ዳገም ማውጣት፣ የክሬት-ደረጃ ሰነድ እና የጠጠር-ጎህ lint ግዴታዎች።
- `src/error.rs`፡ `MeshError` የተፈጨ-ክፍል ማዕዘሞች እና `Result<T>` ስም-ተኪ።
- `src/spsc.rs`፡ `MeshSpscMatrix` እና ለእያንዳንዱ ኮር መገባዳግብ `CoreEndpoint`።
- `src/mpsc.rs`፡ `MpscInbox` እና የላኪ እጅ-ተቀባይ `MpscPush`።
- `src/wake.rs`፡ `CoreWakeGate` ሶስተ-ሁኔታ ጠርዝ እና `WakeMatrix`።
- `src/spawn.rs`፡ `SpawnHub`፣ `SpawnClient`፣ `SpawnWorker`፣ `RemoteJoinHandle` እና አንድ-ዋጋ መመለሻ ስፋት።
- `src/dispatch.rs`፡ `SockDispatcher`፣ `SockCorePort`፣ `SockDispatchSplit`፣ `SockEnvelope`፣ `AdoptedSock`፣ `CoreLoadTable`፣ `OwnedConnGuard`፣ `CoreSelector` እና `SelectPolicy`።
- `examples/spawn_dispatch.rs`፡ ርቀት-ገኛ `!Send` ፊውቸርና በኮር-መሠረት የሶኬት ማከፋፈሊያ ሙሉ ውስጣዊ ማሳያ።

## የመጠቀም ምሳሌ

ከታች ያለው ሙሉ ሊሰራ የሚችል ምሳሌ ለ `examples/spawn_dispatch.rs` ይመሳሰላል፦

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

## የቅርጽ ንግግር

መካከል-ኮር ግክፊት ሁለት ታዋቂ ዘዴዎች አሉት፡ አንድ አጠቃላይ ሰንጠረዥ ማካፈል፣ ወይም ለእያንዳንዱ ኮር ጥንድ የተለየ መንገድ መገንባት። የተካፈለ ሰንጠረዥ አጠቃላይ ተስማሚነት ይፈልጋል፤ ኮሮች ከጨበጠ ግፊት ይቀስቅሳል፤ የተለየ መንገዶች ግፊቱን በሁለት ኮሮች መካከል ያገዙ፣ ግን `core_cnt²` የወረቀት ስፋቶች ማህደር ከእርቅ ያለው ግክፊት በርካታ ጊዜ ከመብዛት ይሆናል። `hio_mesh` የተለየ መንገዶችን ያለ-ጨዋ ባህሪ ይጠብቃል፣ በተጻጸፈም የስፋት ክፈሊትን ወደ መጀመሪያ-ጊዜ ጻፊያ ያሳድጋል፡ ቋሚ-ክፈሊት `core_cnt²` የወረቀት-መጀመሪያዎች እና `core_cnt` የመንቀጥቀጥ ዶሮች ብቻ ናቸው፣ ትክክለኛ-ክፈሊት በንቁ አቅጣጫዊ ጥንዶች ጋር ይጨምራል። ነፍገ-ኮር ጥንዶች የስፋት ማህደር አያከፍሉም፣ የካሹ-ስድስት ግፊትም አይፈጥሩም።

የንብርት-ጠርዝ ማረዳዳት ለሁለቱም ወገኖች የክፈሊት ስር-ተመጣጣኝነት ተደርጎባል። ላኪው በእያንዳንዱ ምልክት ላይ አንድ ጊዜ `light_barrier` እና አንድ ሁኔታ-ማንበብ ብቻ ያደርጋል፤ በሥራ ላይ ወይም ነገግቱ ካለ ዕቅጥ ሲስተም-ማጭበርበር አይፈጥርም፤ ጣታዊው በእያንዳንዱ ጠባቅ ያለበት ጊዜ አንድ ጊዜ `heavy_barrier` ብቻ ያደርጋል፣ እና ወደ ንብርት-ሁኔታ ከገባ በኋላ ሰንጠረዡን ዳግም-ማገመገም በሌቀው መንቀጥቀጥ-ጊዜ ይጣፋል። `CORE_SLEEPING -> CORE_NOTIFIED` በእግሉ ካለፈው ምልክት ብቻ ኋላ-ገጽ መንቀጥቀጥ ይጠራል፣ ስለዚህ ከፍተኛ-ሽንፍት መንገድ በተጠቃሚ-ሁኔታ ይቀጥላል፣ ነፍገ-መንገድ ሙሉ ጊዜ ብቻ የኩነት ክፈሊት ይከፍላል። ዶሮች በኮር ላይ በራሱ የተሳመረ የካሹ-ስድስት ይሞላሉ፣ አንድ ላኪ ነገግቶ አቅጣጫዊ ኮሮችን የንብርት ሁኔታ አይደምስስም።

የሶኬት ቦታ-ምረጫ ሁለተኛ-ጊዜ ጫካ-ምርጫ ይጠቀማል፡ በእያንዳንዱ ጊዜ ሁለት ኮሮችን የመፈጸሚያ-ግለፀታ ቁጥሮችን ብቻ ተነባ ለቆቅ ሊሆን ያለባን ይምረጣል፣ አጠቃላይ ጨዋ አያስፈልግም፣ ሁሉንም ኮሮች የአቶሚክ ለምድርም አያስፈልግም። `CoreLoadTable` ቁጥሪዎች እያንዳንዱ በራሱ ይጠበቃል፣ የምርጫ ውጤት ቦታ-ምክረ-ቃይ ብቻ ሲሆን ምክንያት-ነጥብ አይደለም፤ ትክክለኛነት `OwnedConnGuard` ያረጋግጣል፣ ወረቀት-ጤመነት፣ መጠፋት እና መዝጋት በማሳጠጥ ከተፈረሰ በትክክል አንድ ጊዜ ባህሪ ይመልሳል። የምረጫ ሁኔታ ከፖርቱ ጋር በኮሩ ይቀመጣል፣ `PowerOfTwo` እና `RoundRobin` ቋሚ-ጊዜ ናቸው፣ `LeastLoaded` መስመራዊ ማፈልግ ነው።
