# hio_mesh

چینی پەیوەندی نێوان-کۆری کاتی جێبەجێکردنی hio، بۆ ڕەنتیایمی فرە-کۆری بیرگەی هاوبەش و بەستراو بە تێرد. بۆ هەر جووتە کۆرێک چەناڵێکی ئاراستەداری یەک بەرهەمهێنەر-یەک بەکاربەر دەپارێزێت، بۆ هەر کۆرێک سندوقێکی وەرگرتن دەپارێزێت کە بەرهەمهێنەری دەرەکی دەتوانێت بە هاوکات لێی بنووسێت، و بە لێواری خەو هۆشیارکردنەوەی نێوان-کۆر ڕێک دەخات.

لە سەرووی چەناڵ و سندوقی وەرگرتنەوە سێ سیستەمی لاوەکی دابین دەکات: `SockDispatcher` سۆکێتە نەبەستراوەکانی لای گوێگرتنەوە وەرگیراو بەپێی بار دابەش دەکات بەسەر کۆرەکاندا؛ `SpawnHub` بۆ هەر کۆرێک سندوقی وەرگرتن دروست دەکات و دەیكاتە worker و client، `SpawnClient::spawn_on` future ی `!Send` دەنێرێتە کۆری دیاریکراو بۆ جێبەجێکردن؛ `Sharded<T>` بۆ هەر کۆرێک لەسەر تێردی تایبەت بە خۆی نموونەیەکی خزمەتگوزاری `!Send` دەپارێزێت و دەروازەی بانگکردنی نێوان-کۆر دابین دەکات. ئەم ڕێڕەوانە تەنها خاوەنداری دەگوازنەوە، دۆخی ئەرەستە هاوبەش ناکەن.

## تایبەتمەندییە سەرەکییەکان

- ماتریسی SPSC ڕووخۆیی بە دابەشی هەژار-کەوتنەوە: `MeshSpscMatrix::new(core_cnt, ring_cap)` تەنها `core_cnt²` سەرەتای `CachePad<LazySpscRing<T>>` دابەش دەکات، ڕیزەکانی خانەکان تەنها لە یەکەم نووسیندا دابەش دەکرێن. جووتە ڕووخۆییەکانی بێپەیوەندی و ڕووکارە بەکارنەهێڵراوەکان خانە نابۆرن. `CachePad` لە x86_64 و aarch64 بە 128 بایت ڕیزەپێک دەکاتەوە، جووتە ڕووخۆییەکانی هاوسەنگ لەنێوان یەکتر ڕەقیشت ناکەن. ماتریس `!Sync`، `split` بۆ ڕۆژ `CoreEndpoint` تێکڵێکی تایبەت دەکاتەوە؛ کۆتایی `Send` کە `!Sync`، دڵنیایی دەکاتەوە هەر ڕینگێک تەنها بەرهەمهێنەرێکی یەکەم و وەرگرێکی یەکەم هەیە.
- سندوقی وەرگرتنی MPSC ی پارچەپارچە و بێ-بۆکس: `MpscInbox<T>` بە ڕاستەوخۆیی بە `hio_queue::MpscSeg<T>` نرخەکان هەڵدەگرێت، پێش یەکەم ڕیزکردن هیچ دابەشکردنێک ناکات، لە هاتووچۆی جێگیردا بلۆکەکانی 64-چاڵی بەکار دەهێنێتەوە و دوو بلۆکی یەدەگ دەپارێزێت، و چیتر بۆ هەر پەیامێک بۆکس ناکات. لە ڕیزکردندا سەرەتا `pending_cnt.fetch_add(1, Release)` دەکات و پاشان نرخەکە دەنووسێت؛ پشکنینەوەی لێواری خەو ئەو ئامانگانە لەدەست نادات کە لە ئارادا بڵاو دەکرێنەوە؛ `try_pop` دوای وەرگرتن `fetch_sub(1, AcqRel)` جێبەجێ دەکات؛ کاتێک بە ئەندامێکی شوێنگیراوەی نەبڵاوکراوە بەرکەوت، دەکشێتەوە نەک بە خولانەوەی بێکار بەردەوام بێت؛ `trim_spare` دەتوانێت بلۆکە یەدەگەکان بگەڕێنێتەوە. بەرهەمهێنەر بە `MpscPush<'_, T>` دەنووسێت، سندوقی وەرگرتن خۆی `!Sync` دەمێنێتەوە، و سنووری یەک بەکاربەر جێبەجێ دەبێت.
- هۆشیارکردنەوەی لێواری خەو: `CoreWakeGate<R>` بە چوار دۆخی `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_PENDING` و `CORE_NOTIFIED` هەردوو لای ڕێک دەخات؛ دۆخە-مەکینەکە `hio_queue::SleepGate` بەکار دەهێنێتەوە و لەگەڵ جێبەجێکەر و ئامرازەکانی دیکەی hio هەمان لێواری Dekker دەداخێت. بەرهەمهێنەر سەرەتا پەیامەکە بڵاو دەکاتەوە، دوای جێبەجێکردنی `light_barrier` دۆخ دەخوێنێت؛ تەنها ئەم لێوارە تەسکە—`CORE_SLEEPING -> CORE_PENDING`—دەبێتە هۆی بانگکردنی `RemoteWake` بۆ چوونە ناو کرنل؛ تەنها دوای قبووڵکردنی بەکئێند `CORE_NOTIFIED` دادەنرێت. بەرهەمهێنەرێک کە بە `CORE_PENDING` بەرکەوێت چاوەڕوانی یەکلاییدرانی ئەم کلەیمە دەبێت، و کلەیمی نەگەیشتوو وەک هۆشیارکراو ناژمێرێت؛ ئەگەر هۆشیارکردنەوە شکست بخات، لێوارەکە دەگەڕێنێتەوە بۆ `CORE_SLEEPING`؛ بەرهەمهێنەری داهاتوو (یان دووبارە هەوڵدانەوەی بانگکەر) هۆشیارکردنەوەکە دووبارە دەست پێ دەکات. بەکاربەر `prepare_sleep` سەرەتا دەچێتە دۆخی خەو (ئەم کردارە خۆی فلاشکردنەوەی بافەری نووسینی هەموو پرۆسێس لەگەڵدایە)، پاشان ڕیزەکە دووبارە دەپشکنێت؛ تەنها ئەگەر بەڕاستی هیچ کارێک نەبێت ڕێگە بە هەڵواسین دەدرێت؛ دوای گەڕانەوە لە هەڵواسین `finish_sleep` بانگ دەکات. `WakeMatrix<R>` بۆ هەر کۆرێک دەروازەیەکی سەربەخۆی هاوتەریبکراو بە هێڵی کاش هەڵدەگرێت؛ دەتوانرێت بە `new` بە سەربەخۆیی دۆخ دروست بکرێت، یان بە `new_with_state` `CoreState`ی جێبەجێکەر هاوبەش بکرێتەوە.
- جێبەجێکردنی دوور future ی `!Send`: سنووری `SpawnClient::spawn_on` ئەمەیە `F: AsyncFnOnce() -> T + Send + 'static` و `T: Send + 'static`؛ ژینگەی داخراو و ئەنجامەکە پێویستە بە تێرد بگوازرێنەوە. future کە داخراو لە کۆری ئامانجدا دروستی دەکات دەتوانێت `!Send` بێت و `Rc`، `Cell`، `RefCell` هەڵبگرێت. کۆری ئامانج دوای ئەوەی تێردی چووە ناو `CoreContext` داخراو جێبەجێ دەکات و future بە `try_spawn_local` ڕێکخستن دەکات؛ panic دەگیرێت و دەگۆڕدرێت بۆ `MeshError::TaskPanicked`. ئەنجام لە ڕێگەی `RemoteJoinHandle<T>` دەگەڕێنرێتەوە، ئەم handle بەسەر کەناڵی یەک-بەهای بێ-قوفلی `hio_queue::Oneshot` دامەزراوە؛ کۆری ئامانج کاتێک ئەنجام بڵاو دەکاتەوە قفل ناکات، و دەتوانرێت لە کۆری سەرەکی، کۆری سێیەم یان جێبەجێکەرێکی دەرەوە چاوەڕوانی بکرێت؛ فڕێدانی handle تەنها چاوەڕوانی هەڵدەگرێت، ئەرەستە هەڵنادەگرێت.
- کۆنتەینەری پارچەپارچەی هاوتەواز: `Sharded<T>` بۆ هەر کۆرێک لەسەر تێردی تایبەت بە خۆی نموونەیەکی خزمەتگوزاری `!Send` دروست دەکات، `invoke_on` / `invoke_on_all` / `map_reduce` بانگکردنی نێوان-کۆر دەکەن و ئەنجامەکان کۆدەکەنەوە، `stop` سەرەتا کارەکان بەتاڵ دەکات پاشان یەک بە یەک کۆدەکاتەوە. `invoke_on` تەنها یەک جار هۆشیارکردنەوە دەنێرێت: دوای ڕیزکردنی ئەرەستە، هۆشیارکەرەوەی ڕەگی پارچەکە خۆی هاوکات Future ی ئامانج نیشان دەکات و خولەکە هۆشیار دەکاتەوە؛ خولی پارچە و ئیشارەی وەستان هەمان چاڵی هۆشیارکردنەوەی بێ-قوفل هاوبەش دەکەن؛ کاتێ هۆشیارکەرەوەی کۆن دەگۆڕدرێت تەنها سندوقە کۆنەکە هەڵدەواسرێت بە لیستی خانەنشینکردن، و کاتێ چاڵەکە لەناو دەچێت ئازاد دەکرێت. `start_with_arg` پارامەتری هەر کۆرێک وەردەگرێت، `start_with_enter` دوای دامەزراندنی درایڤەر گاردێکی چوونەژوورەوە دادەمەزرێنێت کە لەگەڵ تێردی کار تا دەرچوون دەژیێت و `init` و هەموو بانگکردنەکان دەگرێتەوە؛ `start_with_enter_tick` وادەکات جێبەجێکەری پارچە تیکەی کاتێری ڕەنتیایمی بانگکەر بەکاربهێنێت.
- دابەشکردنی سۆکێت: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ژمارەی کۆرەکان، توانای ئەڵقە، ماتریکسی هۆشیارکردنەوە و سیاسەتی هەڵبژاردن جێگیر دەکات؛ `split` بۆ هەر کۆرێک یەک `SockCorePort`، `Arc<CoreLoadTable>`ی هاوبەش و `Arc<WakeMatrix<R>>` دەدات. `CoreLoadTable` بۆ هەر کۆرێک یەک `AtomicU32`ی هاوتەریبکراو بە هێڵی کاش هەڵدەگرێت؛ `SelectPolicy::PowerOfTwo` تەنها دوو خوێندنەوەی شل دەکات و لە کاتی جێگیردا ئامانج هەڵدەبژێرێت، `RoundRobin` کرۆسەری تایبەت بە پۆرت بەکار دەهێنێت، `LeastLoaded` پشکنینی هێڵی دەکات؛ سەرچاوەی هەڕەمەکی `fastrand::Rng`ە و تۆو لەلایەن بانگکەرەوە دەدرێت. لە هەر دابەشکردنێکدا سەرەتا `OwnedConnGuard::acquire` چاڵی باری ئامانج داگیر دەکات؛ کاتێ ئەڵقە پڕ بێت، هەڵوەشێنرێت یان بخرێتەوە، لەگەڵ لەناوچوونی ئەنڤێلۆپ بە خۆکاری پاشگەز دەبێتەوە. کۆری ئامانج بە `try_recv_from` یان `drain_inbox` `AdoptedSock<S>` بەدەست دەهێنێت؛ لە ماوەی ژیانی سۆکێتدا ژماردنی بار دەمێنێتەوە، دوای ئازادکردنی گارد ژماردنی ئەو کۆرە بە یەک کەم دەکاتەوە، و کاتێ هیچ پەیوەندییەکی دیکە نەبێت دەگەڕێتەوە سفر.

## ڕێکخستنی فایل

- `src/lib.rs`: ئاگاداری مۆدیوڵ، گەڕانەوەی سەرەتای crate، بەڵگەنامەی ئاستی crate و سنووری lint سەربەخۆ.
- `src/error.rs`: شاخەکانی ناکامی `MeshError` و ناوی ترسەکەی `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` و کۆتایی ڕۆژی تایبەت `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` و هێڵەسەرەوەی بەرهەمهێنەر `MpscPush`.
- `src/wake.rs`: لێواری چوار-دۆخەی `CoreWakeGate` و `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`، `SpawnClient`، `SpawnWorker` و `RemoteJoinHandle`ی دامەزراو لەسەر `hio_queue::Oneshot`.
- `src/sharded.rs`: `Sharded<T>` کۆنتەینەری پارچەپارچەی هاوتەواز، دەستپێکردنی دوو-قۆناغی و سەردەمی ژیانی پارێزەری چوونەژوورەوە.
- `src/dispatch.rs`: `SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` و `SelectPolicy`.
- `examples/spawn_dispatch.rs`: نیشاندەری تەواوی جێبەجێکردنی دوورەدووری فێیەری `!Send` و بڵاوکردنەوەی سوکێت بەپێی ڕۆژ.

## بەکارهێنان و ڕووکار

نموونەی تەواو و جێبەجێ-کراوی خوارەوە لەگەڵ `examples/spawn_dispatch.rs` دەگونجێت:

```rust
//! future ی `!Send` لەسەر کۆری کار جێبەجێ دەکات، و سۆکێتەکان لە نێوان کۆرەکانی mesh دابەش دەکات.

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

/// کۆری کار کە دروستکردنی دوور وەردەگرێت.
const SPAWN_CORE: usize = 0;

/// ژمارەی ئەو سۆکێتانەی کە بە دابەشکەر دەدرێن.
const CONN_CNT: usize = 16;

/// ژمارەی کۆرەکانی داگیرکراو لەلایەن دابەشکەر.
const CORE_CNT: usize = 3;

/// توانای ئەڵقە: هەر سۆکێتێکی دابەشکراو جێگای دەبێتەوە، بەبێ ئەوەی بەهۆی پڕبوونی ڕیزەوە پاشگەز بکرێتەوە.
const RING_CAP: usize = CONN_CNT;

/// بودجەی کارەکان و ئەرەستەکان کە تێردی کار لە هەر خولێکدا جێبەجێی دەکات.
const BUDGET: usize = 32;

/// سۆکێتی هێڵی خەیاڵی: `Copy` نییە، بۆیە لە کاتی دابەشکردن وەک دیسکریپتەرێکی ڕاستەقینە دەگوازرێتەوە.
struct MockUnboundSock {
  /// ناسێنەری تاکە کە جێگای دیسکریپتەری فایل دەگرێتەوە.
  fd_id: usize,
}

/// ناونیشانی بەرامبەری جێگیر کە لە ناسێنەری سۆکێت دەرچووە.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// دەستگیرەی هۆشیارکردنەوە کە بە کەناڵێکی بێسنوور پشتگیریکراوە.
///
/// هۆشیارکردنەوەیەک کە لە نێوان پشکنینەوەی خەو و هەڵواسین دەردەچێت لە ڕیزەکەدا دەمێنێتەوە، بۆیە
/// تێردی کار لەسەر ئاگادارکردنەوەیەک کە ڕوویداوە بلۆک نابێت.
#[derive(Clone)]
struct ParkWake {
  /// تێردی کاری هەڵواسراو هۆشیار دەکاتەوە.
  tx: Sender<()>,
}

impl ParkWake {
  /// لای وەرگرتن و دەستگیرەی هاوتا کە تێردی کار هەڵی دەگرێت دروست دەکات.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// بۆ کۆرێک کە هەرگیز هەڵناوەسێت دەستگیرە دروست دەکات.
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

/// هۆشیارکەرەوەی ئەرەستەی ناوخۆیی کە هەڵواسینی تێردی چاوەڕوان هەڵدەوەشێنێتەوە.
struct ThreadWake {
  /// تێردێک کە لە `block_on` دا بلۆک کراوە.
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

/// `fut` لەسەر تێردی بانگهێشتکەر بەڕێوە دەبات تا تەواوبوون.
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

/// بۆ کۆرێکی تاک کارەکانی دروستکراو و ئەرەستەکانی ناوخۆیی بەتاڵ دەکات، تا `stop` داندرێت.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` سەرەتا کارەکانی ڕیزکراو جێبەجێ دەکات، پاشان لە ژێر بەربەستی تەواوی دەروازەی خەو
    // سندوقی وەرگرتن و ڕیزی ناوخۆیی دووبارە پشکنین دەکات، پاشان ڕێگە بە هەڵواسین دەدات.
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

/// future ی `!Send` لەسەر `SPAWN_CORE` جێبەجێ دەکات و چاوەڕوانی ئەنجام دەبێت.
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
    // دوو گۆڕاوەی خۆجێیی `Rc<Cell>` وا دەکەن ئەم future ببێتە `!Send`؛ هەردووکیان تەنها لە
    // کۆری کاردا دروست دەکرێن و بەکار دەهێنرێن، هەرگیز لە تێردی بانگهێشتکەردا نا.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // تێردی کاری هەڵواسراو ئازاد دەکات تا خولەکەی نیشانەی وەستان ببینێت.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// سۆکێتە خەیاڵییەکان بە هەڵبژاردنی هەڕەمەکی دوو-هەڵبژاردە دابەش دەکات و ئازادکردنی بار دەپشکنێت.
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

  // کۆری 0 وەک وەرگر کار دەکات: هەر سۆکێتێک بە هەڵبژاردنی هەڕەمەکی دوو-هەڵبژاردە
  // سیاسەت هەڵدەبژێردرێت و بە ئەڵقەی ئاراستەداری کۆری ئامانج دەجووڵێت.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // هەر پۆرتێک سۆکێتەکانی نێردراو بۆ کۆری خۆی بەتاڵ دەکات.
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

  // فڕێدانی سۆکێتە وەرگیراوەکان هەموو گاردەکان ئازاد دەکات و خشتەی بار دەگەڕێنێتەوە سفر.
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

## پشتبانی دیزاین

دوو شێوەی باو هەیە بۆ پەیوەندی نێوان-کۆر: هاوبەشکردنی ڕیزێکی گشتی، یان دروستکردنی چەناڵی سەربەخۆ بۆ هەر جووتە کۆرێک. ڕیزی هاوبەش پێویستی بە هاوکاتکردنی گشتی هەیە؛ هەرچەندە کۆر زیاد بێت، ڕکابەری قورستر دەبێت. چەناڵە سەربەخۆکان ڕکابەری دەکەن بە سنووردانان بە نێوان جووتێک کۆر، بەڵام بیرگەی چاڵەکانی `core_cnt²` ئەڵقە دەتوانێت زۆر لە حەجمی پەیوەندی کرداری ڕاستەقینە زیاتر بێت. `hio_mesh` تایبەتمەندی بێ-قوفلی چەناڵە سەربەخۆکان دەپارێزێت، لە هەمان کاتیشدا دابەشکردنی چاڵەکان دەخاتە دوای یەکەم نووسین: تێچووی جێگیر تەنها `core_cnt²` سەری ئەڵقە و `core_cnt` دەروازەی هۆشیارکردنەوەیە، تێچووی کرداری لەگەڵ گەشەی جووتە ئاراستەکراوە چالاکەکان زیاد دەکات. جووتە کۆرە بێکارەکان نە چاڵ دابەش دەکەن، نە ڕکابەری هێڵی کاش دروست دەکەن.

دیزاینی لێواری خەو ئاراستەی ناهاوسەنگی تێچووی هەردوو لایە. بەرهەمهێنەر لەسەر هەر پەیامێک تەنها یەک جار `light_barrier` و یەک جار خوێندنەوەی دۆخ جێبەجێ دەکات؛ ئامانجی `CORE_RUNNING` یان `CORE_NOTIFIED` بانگکردنی سیستەم ناکات. بەکاربەر لە هەر هەڵواسینێک تەنها یەک جار `heavy_barrier` جێبەجێ دەکات و بە پشکنینی دووبارەی ڕیزەکە دوای چوونە دۆخی خەو، کەلێنی هۆشیارکردنەوەی ونبوو دەداخێت. تەنها ئەو بەرهەمهێنەرەی کە لە `CORE_SLEEPING` کلەیم دەکات بۆ `CORE_PENDING` بانگکردنی بەکئێندی هۆشیارکردنەوە دەکات؛ تەنها دوای قبووڵکردنی بەکئێند `CORE_NOTIFIED` بڵاو دەکاتەوە. ئەگەر سەرکەوتوو نەبوو، لێوارەکە دەگەڕێنێتەوە بۆ `CORE_SLEEPING`، و ئاگادارکردنەوەی بەرهەمهێنەرانی دواتر ئەم هۆشیارکردنەوەیە دووبارە دەست پێ دەکاتەوە. بەرهەمهێنەرێک کە بە کلەیمی `CORE_PENDING` ی لە ڕێگادا بەرکەوتووە چاوەڕوان دەبێت یەکلایی ببێتەوە پاشان بڕیار دەدات، بۆیە لێوارێک کە «کلەیمکراوە بەڵام هەرگیز نەگەیشتووە» وەک هۆشیارکراو ناگیرێت. دەروازەکان بۆ هەر کۆرێک بە سەربەخۆیی لە هێڵی کاش جیادەکرێنەوە؛ ئاگادارکردنەوەی یەک بەرهەمهێنەر دۆخی خەوی کۆرە دراوسێکان پووچەڵ ناکات.

ڕێکخستنی سوکێت هەڵبژاردنی دووجارەکی هەژار بەکاردەهێنێت: هەر جارە تەنها ژمارەدەری بێشاری دوو ڕۆژ دەخوێنێتەوە و کەمترەکەی هەڵدەژێنێتەوە، قوفڵی سەربەخۆ نییە، ڕووناسی ئاتۆمیی هەموو ڕۆژەکانش نییە. ژمارەدەرەکانی `CoreLoadTable` سەربەخۆن، ئەنجامی هەڵبژاردن تەنها ئاماژەی ڕێکخستنە نەک خاڵی ڕیزبەندی؛ ڕاستی ڕاستەقینە لەلایەن `OwnedConnGuard` دەستپێدراوە، ڕینگی پڕ، هەڵوەشاندنەوە و داخستن هەموو لەکاتی جیابوونەوەی پاکێجدا ڕەقەف گەڕانەوەیەکی دروست دەکەن. دۆخی هەڵبژێرەر لەگەڵ پۆرتدا لەسەر ڕۆژی سەرەکی دەمێنێتەوە، `PowerOfTwo` و `RoundRobin` ماوەی جێگیرن، `LeastLoaded` گەڕانی ڕەشەیی.
