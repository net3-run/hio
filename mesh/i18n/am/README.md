# hio_mesh

የhio ምስጋሽ በኮሮች መካከል ያለው የመገናኘት ሥርዓጥ፣ ለጋዊ አኳሎ ብዙ-ኮር እና ዘር-ገዢ ምስጋሽ ጉዳዮችን ያገለግላል። ለእያንዳንዱ ኮር ጥምስሌት አንድ አቅጣጫዊ አንድ-አስተዋጽኦ አንድ-ተቀባይ መስመር ይጠብቃል፣ ለእያንዳንዱ ኮር ውጫዊ አስተዋጽኦች በባህሪ ገብተው ሊጻወቱ የሚችሉ ግቤት ይጠብቃል፣ እንዲሁም በቆይና ጫማ የኮር-ቁልፍ ንጋቶችን ያስተካክላል።

በመስመር እና ግቤት በላይ ሦስት ንዑስ ሥርዓቶችን ያቀርባል፦ `SockDispatcher` በማዳሎት ጫፍ የተቀበሉ ውጊ ያልቆሩ ውጊዎችን በክብር መጠን ወደ እያንዳንዱ ኮር ይለይባቸዋል፤ `SpawnHub` ከኮር ጋር ግቤት ይፍጠራል እና ወደ worker እና client ይከፋፈላል፣ `SpawnClient::spawn_on` `!Send` future ወደ ተመርጠ ኮር ለስራ ይላካል፤ `Sharded<T>` ለእያንዳንዱ ኮር በተለየ ዘር ላይ የ`!Send` አገልግሎት ጊዜ ይይዛል፣ እና በኮሮች መካከል የማጥቃት ገቢ ሁኔታ ይሰጣል። እነዚህ መስመሮች ሁሉ ባለቤትነት ብቻ ያለጣሉ፣ ተልእክት ሁኔታ አያካፍሉም።

## ዋና ንቁ ነጥቦች

- በድግ ይከፈላል የሚለው አቅጣጫዊ SPSC ማትሬክስ፤ `MeshSpscMatrix::new(core_cnt, ring_cap)` `core_cnt²` የሆኑ `CachePad<LazySpscRing<T>>` መጀመሪያዎችን ብቻ ይከፈላል፣ የስፋት ወንበሮች ደረጃ በመጀመሪያው ጊዜ ብቻ ነው የሚከፈሉት። ያልተገክከሉ አቅጣጫዊ ጥንዶችና ያልተጠቀሙ ላይና-ገጽ-ወረቀቶች የስፋት ማህደር አይወስዱም። `CachePad` በ x86_64 እና aarch64 ላይ በ128 ባይት ይስስ፣ ተጠላገፉ አቅጣጫዊ ጥንዶች የካሹ ሥድስት አያመክሩም። ማትሬክሱ `!Sync` ሲሆን፣ `split` በኮር ብቸኛውን `CoreEndpoint` ይቆጣል፤ መገባዳግቡ `Send` ሆነ ግን `!Sync` አይደለም፣ ለእያንዳንዱ ወረቀት አንድ ላኪ ስፌተኛ እና አንድ ጣታዊ ስፌተኛ ብቻ እንደሆነ ያረጋግጣል።
- የተከፋፈለ ብዶ-ሳጥን MPSC ግቤት፦ `MpscInbox<T>` ዋጋዎችን በቀጥታ በ`hio_queue::MpscSeg<T>` ይጠብቃል፣ በመጀመሪያ ገቢያ ወቅት አኳሎ አይዘጋጅም፣ ጥብቅ ፍሰት በ64 ሞቀ-ገጽ ቁርጥሞች ይገዳባል እና ሁለት ዝግጁ ቁርጥሞችን ይጠብቃል፣ ለእያንዳንዱ መልእክት ሳጥን ማለት አልበቃም። ገቢያ ጥቅል `pending_cnt.fetch_add(1, Release)` ወዲያውኑ ዋጋውን ይጻፋል፣ የቆይና ጫማ እንደገና ፍልጠት የበጎት ዘገት ለመታፈን አይጠፋም፤ `try_pop` ከወጣ በኋላ `fetch_sub(1, AcqRel)` ይጥቀማል፣ ቦታ ያለው ነገር ግን ጥቅል ያልተገኘ ዘገት ሲገጠም ይቀስማል ነገር ግን ባዶ ጊዜ አይወድቅም፣ `trim_spare` ዝግጁ ቁርጥሞችን መመለስ ይችላል። አስተዋጽኦ በ`MpscPush<'_, T>` ይጻፋል፣ ግቤቱ ራሱ `!Sync` ይቆያል፣ አንድ-ተቀባይ ገደብ ይሟላል።
- የቆይና ጫማ ንጋት：`CoreWakeGate<R>` በ`CORE_RUNNING`、`CORE_SLEEPING`、`CORE_PENDING`、`CORE_NOTIFIED` አራት ሁኔታዎች ሁለቱንም ወገኖች ያስተካክላል，ሁኔታ ማሽን `hio_queue::SleepGate` ይጠቀማል，ከአገልጋይ እና ካልተባበሩ hio ክፍሎች ጋር ተመሳሳይ Dekker ጫማ ይዘጋል。አስተዋጽኦ መልእክቱን በመጀመሪያ ይላካል，`light_barrier` ከተካሄደ በኋላ ሁኔታውን ይነቃል；`CORE_SLEEPING -> CORE_PENDING` ይህ ቸጋጋፊ ጫማ ብቻ `RemoteWake` ይጠይቃል ወደ ማዕከል ለመግባት，ኋላ ሰሪ ሲቀበል ወደ `CORE_NOTIFIED` ይለካል。በ`CORE_PENDING` ላይ ያገጠመ አስተዋጽኦ ይህ ግባብ እስኪያወቅ ድረስ ይጠብቃል，ወደ ግብ ማድረስ የሌላ ግባብን ክፍት እንዳይቆይ ያደርጋል；ንጋት ከጨረረ ጫማውን ወደ `CORE_SLEEPING` ይመልሳል，ቀጣይ አስተዋጽኦ（ወይም ጠቃሚ እንደገና ፈተነ）ንጋቱን እንደገና ይጀምራል。ተቀባይ `prepare_sleep` በመጀመሪያ ወደ ቆይና ሁኔታ ይገባል（ይህ ተግባር ሙሉ ልማዊ ጽሕፈት ማጠቃሎድን በራሱ ይሳባል），ከዚያ ሰንሰፊያውን እንደገና ይፈልጋል，በእርግጥ ስራ ከሌለ ብቻ መቆየት ይፈቀዳል；መቆየት ከተመለሰ በኋላ `finish_sleep` ይጠበቃል。`WakeMatrix<R>` ለእያንዳንዱ ኮር የተለየ የማስታወሻ መስመር ውጥ ያላ ክፍት ይጠብቃል，በ`new` በራሱ ሁኔታ ማቋቋም ይቻላል，በ`new_with_state` ደህና ከአገልጋይ `CoreState` መካፈል ይቻላል。
- በሩቅ ስራ `!Send` future፦ የ`SpawnClient::spawn_on` ገደብ `F: AsyncFnOnce() -> T + Send + 'static` እና `T: Send + 'static` ነው፣ የቅጽበት አካባቢ እና ውጤት በዘሮች መካከል ማለፍ ያስፈልጋቸዋል፣ ቅጽበቱ በግብ ኮር ውስጥ ይገነባል future `!Send` ሊሆን ይችላል፣ `Rc`፣ `Cell`፣ `RefCell` መያዝ ይችላል። ግብ ኮር ዘሩ ወደ `CoreContext` ሲገባ ቅጽበቱን ያሥራል፣ እና `try_spawn_local` በመጠቀም future ይደርዳሉ፤ panic ይታወቃል እና ወደ `MeshError::TaskPanicked` ይቀየራል። ውጤት በ`RemoteJoinHandle<T>` ይመለሳል፣ ይህ ቁልፍ በ`hio_queue::Oneshot` ብዶ-ቁልፍ አንድ-ካፋሪ መስመር ላይ ይመሰረታል፣ ግብ ኮር ውጤቱን ሲለክ ቁልፍ አይተካም፣ በመጀመሪያው ኮር፣ ሦስተኛ ኮር ወይም ውጫዊ አገልጋይ ውስጥ ጠብቆ መጠባበቅ ይቻላል፤ ቁልፉን ማስወገድ ጥቃትን ብቻ ያወሳል፣ ተልእክቱን አይቀርፅም።
- ገጽ-ከገጽ የተከፋፈለ ውቅያ፦ `Sharded<T>` ለእያንዳንዱ ኮር በተለየ ዘር ላይ የ`!Send` አገልግሎት ጊዜ ይገነባል፣ `invoke_on` / `invoke_on_all` / `map_reduce` በኮሮች መካከል ይጠበቃሉ እና ውጤቶችን ይሰብስባሉ፣ `stop` በመጀመሪያ ተልእክቶችን ያቀላቅላል ከዚያም በአንድ-አንድ ይመልሳል። `invoke_on` አንድ ጊዜ ንጋት ብቻ ይላካል፦ ተልእክቱ ከገባ በኋላ በክፍሉ ራሱ መሰረታዊ ንጋተኛ በተመሳሳይ ጊዜ ግብ Futureን ይገልጻል እና ዙሩን ያነሳሳል፤ ክፍሉ ዙር እና የመቀረፅ ምልክት ተመሳሳይ ብዶ-ቁልፍ የንጋት ቦታ ይካፈላሉ፣ ጥብቅ ንጋተኛን ሲተካ ጥብቁን ወደ ማረገፊያ ሰንሰፊያ ይጠርከታል፣ ቦታው ከፈረረ በኋላ ብቻ ይለቀቃል። `start_with_arg` ከኮር ጋር ገብተኛዎችን ይቀበላል፣ `start_with_enter` ከአነቃቂ ማዋቀር በኋላ ከሥራ ዘር ጋር እስኪወድቅ ድረስ የሚያለፍ ገቢያ ጠብቃ ያስገባል፣ `init` እና ሁሉንም ጥቃቶችን ይሸፍናል፤ `start_with_enter_tick` ክፍሉ አገልጋይ ከጠቃሚ ምስጋሽ ጊዜ ገዢ የጊዜታ መለኪያ ይተኛል።
- የውጊ መከፋፈል：`SockDispatcher::new(core_cnt, ring_cap, wake, policy)` የኮር ቁጥር、የሉብስ አቅም、የንጋት ምድር እና የምርጫ ፖሊሲን ያገዳል，`split` ለእያንዳንዱ ኮር አንድ `SockCorePort`、የተጋራ `Arc<CoreLoadTable>` 与 `Arc<WakeMatrix<R>>` ይሰጣል。`CoreLoadTable` ለእያንዳንዱ ኮር የማስታወሻ መስመር ውጥ ያላ `AtomicU32` ነው；`SelectPolicy::PowerOfTwo` ሁለት ጥብቅ ንቁርፎቶችን ብቻ ያካሂዳል እና በቋሚ ጊዜ ግብ ይመርጣል，`RoundRobin` የፖርት ግላዊ አቅጣጭ ይጠቀማል，`LeastLoaded` ቀጭን ምርመራ ያካሂዳል；የጋሻ መንገድ `fastrand::Rng` ነው，ፍተሻው ከጠቃሚ ይመጣል。በእያንዳንዱ መከፋፈል በመጀመሪያ `OwnedConnGuard::acquire` ግብ የክብር ቦታ ይጠጋል，ሉብስ ሲሟል、ሲቀርፅ ወይም ሲዘጋ ከጋጫ መፍረት ጋር በራሱ ይመለሳል。ግብ ኮር በ`try_recv_from` ወይም `drain_inbox` ወደ `AdoptedSock<S>` ይገኛል，ውጊው በሕይወት ወቅት የክብር ቁጥር ይቆያል，ጠብቃው ሲለቀቅ የዚያን ኮር ቁጥር አንድ ይቀንሳል，ሌላ ገጽ ከሌለ ወደ ዜሮ ይመለሳል。

## የፋይል አቀማመጥ

- `src/lib.rs`፡ የሞዱል ገልጻይ፣ የክሬት መሠረት-ዳገም ማውጣት፣ የክሬት-ደረጃ ሰነድ እና የጠጠር-ጎህ lint ግዴታዎች።
- `src/error.rs`፡ `MeshError` የተፈጨ-ክፍል ማዕዘሞች እና `Result<T>` ስም-ተኪ።
- `src/spsc.rs`፡ `MeshSpscMatrix` እና ለእያንዳንዱ ኮር መገባዳግብ `CoreEndpoint`።
- `src/mpsc.rs`፡ `MpscInbox` እና የላኪ እጅ-ተቀባይ `MpscPush`።
- `src/wake.rs`：የ`CoreWakeGate` አራት-ሁኔታ ጫማ 与 `WakeMatrix`。
- `src/spawn.rs`：`SpawnHub`、`SpawnClient`、`SpawnWorker` እና በ`hio_queue::Oneshot` ላይ የተመሰረተው `RemoteJoinHandle`。
- `src/sharded.rs`፦ የ`Sharded<T>` ገጽ-ከገጽ የተከፋፈለ ውቅያ፣ ሁለት-ደረጃ መነሻ እና ገቢያ ጠብቃ የመጀመሪያ-መጨረሻ ዑደት።
- `src/dispatch.rs`፡ `SockDispatcher`፣ `SockCorePort`፣ `SockDispatchSplit`፣ `SockEnvelope`፣ `AdoptedSock`፣ `CoreLoadTable`፣ `OwnedConnGuard`፣ `CoreSelector` እና `SelectPolicy`።
- `examples/spawn_dispatch.rs`፡ ርቀት-ገኛ `!Send` ፊውቸርና በኮር-መሠረት የሶኬት ማከፋፈሊያ ሙሉ ውስጣዊ ማሳያ።

## መጠቀም እና ገቢያ

ከታች ያለው ሙሉ ሊሰራ የሚችል ምሳሌ ለ `examples/spawn_dispatch.rs` ይመሳሰላል፦

```rust
//! በሥራ ኮር ላይ `!Send` future በመስራት፣ በmesh ኮሮች መካከል ውጊዎችን መከፋፈል።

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

/// በሩቅ የተፈጠረ ሥራ ኮር መቀበል።
const SPAWN_CORE: usize = 0;

/// ለመካፈያ አገዢ የሚሸጋገሩ ውጊዎች ቁጥር።
const CONN_CNT: usize = 16;

/// መካፈያ አገዢ የሚሸፍኑ ኮሮች ቁጥር።
const CORE_CNT: usize = 3;

/// ሉብስ አቅም፡ እያንዳንዱ የተከፋፈለ ውጊ ይገባል፣ በሰንሰፊያ መሟጦት ምክንያት ግዙፍ አይደሰቅም።
const RING_CAP: usize = CONN_CNT;

/// በእያንዳንዱ ዙር ሥራ ዘር የሚያደብር ተግባር እና ተልእክት ገደብ።
const BUDGET: usize = 32;

/// ሊንያር ውጊ መጋቢያ፡ `Copy` አይደለም፣ ስለዚህ በመከፋፈል ጊዜ እንደ እውነተኛ መግለጫ ይንቀሳቀሳል።
struct MockUnboundSock {
  /// የፋይል መግለጫን የሚተካ አንግል መለያ።
  fd_id: usize,
}

/// ከውጊ መለያ የተገኘ ግድስ ያለው የተባበረ ወላቂ ድረሰት።
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// በገደብ-አልባት መስመር የሚደገፍ የንጋት ቁልፍ።
///
/// በቆይና እንደገና ፍልጠት እና በሰንሰፊያ መካከል የሚላክ ንጋት በሰንሰፊያ ውስጥ ይቀራል፣ ስለዚህ
/// ሥራ ዘር በአስቀድሞ የተፈጸመ ክፍት ላይ አይጠጋም።
#[derive(Clone)]
struct ParkWake {
  /// የተሰንሰፈ ሥራ ዘርን ማስቀመጥ።
  tx: Sender<()>,
}

impl ParkWake {
  /// ሥራ ዘር የሚይዘውን የመቀበያ ጫፍ እና ተፈጥሯን ቁልፍ ማፍጠር።
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ከመቆየት ገና አይጠቀምም ኮር ለቁልፍ ማፍጠር።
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

/// የጠጣ ዘር ሰንሰፊያን የሚደምስስ አገልጋይ ተልእክት ንጋተኛ።
struct ThreadWake {
  /// በ `block_on` ውስጥ የተጠጋ ዘር።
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

/// በሚጠራ ዘር ላይ `fut` እስኪጠና ድረስ ማነሳሳት።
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

/// ለአንድ ኮር የተፈጠሩ ተግባራትን እና አገልጋይ ተልእክቶችን ለ `stop` እስኪቀረፅ ድረስ መቀላቀል።
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ባላይ ተግባራትን በመጀመሪያ ያሥራል፣ ከዚያም በቆይና ቆዳ ሙሉ ቅንጅት ውስጥ
    // ግቤትን እና አገልጋይ ሰንሰፊያን እንደገና ይፈልጋል፣ ከዚያ ብቻ መቆየት ይፈቀዳል።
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

/// በ `SPAWN_CORE` ላይ `!Send` future ማሥራት እና ውጤትን ጠብቀን መጠባበቅ።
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
    // ሁለት `Rc<Cell>` አጎባቢያ ተለዋዋጮች በዚህን future ወደ `!Send` ያደርጋሉ፤ ሁለቱም በጭደት
    // ሥራ ኮር ላይ ብቻ ይፈጠራሉ እና ይጠቀሙ፣ በጭደት በሚጠራ ዘር ላይ አይደለም።
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // ቆየው ሥራ ዘርን ለቅ፣ ዙሩ በመቆረት ምልክቱን እንዲያያዝ።
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// በቀለል-ሁለተኛ ርጋና ምርጫ ውጊዎችን በመከፋፈል፣ የክብር መፍትሔ ማረጋገጥ።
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

  // ኮር 0 ጋቢዚ ይሆናል፡ እያንዳንዱ ውጊ በቀለል-ሁለተኛ
  // ፖሊሲ ይመረጣል፣ እና በግብ ኮር አቅጣጫዊ ሉብስ ይንቀሳቀሳል።
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // እያንዳንዱ ፖርት በራሱ ኮር ወደ ግሩብ የሚላኩ ውጊዎችን ያቀላቅላል።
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

  // የተቀበሉ ውጊዎችን ማስወገድ ሁሉንም ጠብቃዎች ይለቀቃል፣ እና የክብር ሰገር ወደ ዜሮ ይመልሳል።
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

በኮሮች መካከል የመገናኘት ሥርዓጥ ሁለት ጋራ መንገዶች አሉ፦ አንድ ጋዊ ሰንሰፊያ ማካፈል፣ ወይም ለእያንዳንዱ ኮር ጥምስሌት የተለየ መስመር መፍጠር። ጋዊ ሰንሰፊያ ጋዊ ቅላጥ ያስፈልገዋል፣ ኮሮች ሲበዙ ውድረት ይጨምራል፤ የተለየ መስመር ውድረትን በሁሰተኛ ኮር መካከል ይገደባል፣ ነገር ግን `core_cnt²` ሉብሶች የሞቀ አኳሎ ግብብ በእውነተኛ የመገናኘት መጠን ከላይ ሊሆን ይችላል። `hio_mesh` የተለየ መስመር ብዶ-ቁልፍ ባህሪን ይቆጥራል፣ በተጣራ ወቅት ግን የሞቀ አኳሎ ክፍፋትን እስከ ጀምሩ ጽሕፈት ድረስ ይግዛል፦ ጥቅላ ብድረት `core_cnt²` ሉብስ ጫፎች እና `core_cnt` ንጋት ቆዳዎች ብቻ ነው፣ እውነተኛው ብድረት ከጋባች አቅጣጫዊ ጥምስሌቶች ጋር ይጨምራል። ክፍት ኮር ጥምስሌቶች ሞቀ አኳሎ አያከፍፍሉም፣ የማስታወሻ መስመር ውድረትም አያመጡም።

የቆይና ጫማ ንድ ሁለቱንም ወገኖች ብድረት አይነታማነት ያገጃል። አስተዋጽኦ ከእያንዳንዱ ማረግ ጋር አንድ ጊዜ `light_barrier` እና አንድ ጊዜ ሁኔታ ንቁርፎት ያከናወናል፣ `CORE_RUNNING` ወይም `CORE_NOTIFIED` ግብ ስርዓት ጥሪ አያነሳም፤ ተቀባይ ከእያንዳንዱ ሰንሰፊያ ጋር አንድ ጊዜ `heavy_barrier` ብቻ ያከናወናል፣ እና በቆይና ሁኔታ ወደ መግባቱ ከዛ የሰንሰፊያ እንደገና ፍልጠትን በመጠቀም የሚጠፋ ንጋት መስተጓጩን ይዘጋል። ከ `CORE_SLEEPING` ወደ `CORE_PENDING` ያገኘ አስተዋጽኦ ብቻ የኋላ ሰሪ ንጋት ይጠይቃል፣ ኋላ ሰሪ ሲቀበል ወደ `CORE_NOTIFIED` ይለካል፤ ውጣት ከተፈጠረ ወደ `CORE_SLEEPING` ይመልሳል፣ ቀጣይ አስተዋጽኦዎች ክፍት በሚገቡበት ብዛት ንጋቱን እንደገና ይጀምራሉ። በ `CORE_PENDING` ውስጥ ያለውን ክፍት የጎተመ አስተዋጽኦ ይጠብቃል እስኪያወቅ ድረስ፣ ስለዚህ «ግባብ ማግኘት ነገር ግን ገና ወደ ግብ ማድረስ የሌላ» ወደ ማወቅ እንዳይቆየ የጫማ ድንጋይ አይመጣም። ቆዳዎች ከኮር በገደፍ ማስታወሻ መስመርን ይሙማሉ፣ አንድ አስተዋጽኦ ክፍት አጎሪን አክሩ ኮር ቆይና ሁኔታ እንዳይቀልል አያደርግም።

የሶኬት ቦታ-ምረጫ ሁለተኛ-ጊዜ ጫካ-ምርጫ ይጠቀማል፡ በእያንዳንዱ ጊዜ ሁለት ኮሮችን የመፈጸሚያ-ግለፀታ ቁጥሮችን ብቻ ተነባ ለቆቅ ሊሆን ያለባን ይምረጣል፣ አጠቃላይ ጨዋ አያስፈልግም፣ ሁሉንም ኮሮች የአቶሚክ ለምድርም አያስፈልግም። `CoreLoadTable` ቁጥሪዎች እያንዳንዱ በራሱ ይጠበቃል፣ የምርጫ ውጤት ቦታ-ምክረ-ቃይ ብቻ ሲሆን ምክንያት-ነጥብ አይደለም፤ ትክክለኛነት `OwnedConnGuard` ያረጋግጣል፣ ወረቀት-ጤመነት፣ መጠፋት እና መዝጋት በማሳጠጥ ከተፈረሰ በትክክል አንድ ጊዜ ባህሪ ይመልሳል። የምረጫ ሁኔታ ከፖርቱ ጋር በኮሩ ይቀመጣል፣ `PowerOfTwo` እና `RoundRobin` ቋሚ-ጊዜ ናቸው፣ `LeastLoaded` መስመራዊ ማፈልግ ነው።
