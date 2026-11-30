[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

قاتی پەیوەندی ناوچاکڕۆیی لە ڕەتەمی hio، بۆ ڕەتەمی چەند ڕۆژی بە بیرگەی هاوبەش و ڕەتەمی پەیوەست-سەر-هێڵ. بۆ هەر جووتێک ڕۆژ تێکلی کانیکی ڕووخۆیی بەرهەمهێنەر-یان-وەرگر یەکی تایبەت دەپارێزێت، بۆ هەر ڕۆژێک سندوقی وەرگرتنێک دەپارێزێت کە بەرهەمهێنەرە دەرەکییەکان دەست بەدوای یەکتر بنووسن، و بە لێشاو-دۆخ-سێ-تایبەت ڕێکخستنی بەئاگاگەنان ناوچاکڕۆیی دەکرێتەوە.

لەسەر کانال و سندوقی وەرگرتن، دوو سیستەمی ژێرەوە پێشکەش دەکات: `SockDispatcher` سوکێتی بێبەست کە لە لای گێڕانەوە وەردێنرێت بەپێی بار بۆ هەر ڕۆژێک بڵاو دەکاتەوە؛ `SpawnHub` بەپێی ڕۆژ سندوقی وەرگرتن دروست دەکات و جیا دەکاتەوە بۆ worker و client، `SpawnClient::spawn_on` فێیەری `!Send` بۆ ڕۆژێکی دیاریکراو دەنێرێت بۆ جێبەجێکردن. هەردوو ڕێڕەو تەنها مڵکییەتی دەگوازرنەوە، دۆخی کار لەگەڵ یەکتر بەهەژار ناکەن.

## تایبەتمەندییە سەرەکییەکان

- ماتریسی SPSC ڕووخۆیی بە دابەشی هەژار-کەوتنەوە: `MeshSpscMatrix::new(core_cnt, ring_cap)` تەنها `core_cnt²` سەرەتای `CachePad<LazySpscRing<T>>` دابەش دەکات، ڕیزەکانی خانەکان تەنها لە یەکەم نووسیندا دابەش دەکرێن. جووتە ڕووخۆییەکانی بێپەیوەندی و ڕووکارە بەکارنەهێڵراوەکان خانە نابۆرن. `CachePad` لە x86_64 و aarch64 بە 128 بایت ڕیزەپێک دەکاتەوە، جووتە ڕووخۆییەکانی هاوسەنگ لەنێوان یەکتر ڕەقیشت ناکەن. ماتریس `!Sync`، `split` بۆ ڕۆژ `CoreEndpoint` تێکڵێکی تایبەت دەکاتەوە؛ کۆتایی `Send` کە `!Sync`، دڵنیایی دەکاتەوە هەر ڕینگێک تەنها بەرهەمهێنەرێکی یەکەم و وەرگرێکی یەکەم هەیە.
- سندوقی وەرگرتنی MPSC تێکەڵاوی: `MpscInbox<T>` بۆ هەر بەشێک پاکێجێکی `#[repr(C)]` دابەش دەکات، گرێی پەیوەندی لە خانەی سفردان، بۆیە یەک جار وەرگرتن تەنها یەک دابەشی پاکێج و یەک `swap` بێ چاوەڕوانیدان. وەرگرتن سەرەتا ژمارەی چاوەڕوانکراو زیاد دەکات و دواتر پەیوەندی بڵاو دەکاتەوە، پشکنینەوەی لێشاو-دۆخ بەشێکی پەیوەندیکراو لەدەست نادات؛ `try_pop` لە لای وەرگر کاتێک `PopRes::Busy` دەبینێت لاواو دەبێتەوە، بە بەتاڵی کار ناکات. بەرهەمهێنەر بە `MpscPush<'_, T>` نووسین دەکات، خۆی سندوقی وەرگرتن `!Sync` دەمێنێتەوە، سنووری وەرگری یەکی تایبەت جێبەجێ دەکرێت.
- بەئاگاگەنانی لێشاو-دۆخ-سێ-تایبەت: `CoreWakeGate<R>` بە سێ دۆخی `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_NOTIFIED` هەردوو لای ڕێک دەخاتەوە. بەرهەمهێنەر سەرەتا پەیام بڵاو دەکاتەوە، دوای جێبەجێکردنی `light_barrier` دۆخ دەخوێنێتەوە؛ تەنها لێشاو-دۆخە تەنگی `CORE_SLEEPING -> CORE_NOTIFIED` هۆی بانگکردنی `RemoteWake` بۆ چوونە ناو کەرناڵ دەبێت. وەرگر `prepare_sleep` سەرەتا دەچێتە دۆخی خەو، `heavy_barrier` جێبەجێ دەکات، و دواتر ڕیزەکە دەپشکێنێتەوە، تەنها کاتێک ڕاستەقینە کار نییە ڕێگە بە هەڵگرتن دەدرێت؛ دوای گەڕانەوە لە هەڵگرتن `finish_sleep` بانگ دەکات. `WakeMatrix<R>` بۆ هەر ڕۆژێک دەرگایەکی ڕیزەپێکی بیرگەی سەربەخۆ دەپارێزێت، دەکرێت بە `new` بە تەنیا دروست بکرێت، یان بە `new_with_state` دۆخی `CoreState` ڕێکخەری بەهەژار بکرێت.
- جێبەجێکردنی دوورەدووری فێیەری `!Send`: سنووری `SpawnClient::spawn_on` ئەوەیە `F: AsyncFnOnce() -> T + Send + 'static` و `T: Send + 'static`، ژینگەی کلاوس و دەرئەنجام پێویستە بە هێڵی تری دەگوازێتەوە، فێیەری کە لە کلاوسدا لەناو ڕۆژی ئامانجدا دروست دەکرێت دەتوانێت `!Send` بێت، دەتوانێت `Rc`، `Cell`، `RefCell` بەخۆ بگرێت. ڕۆژی ئامانج دوای چوونی هێڵ بۆ ناو `CoreContext` کلاوسی جێبەجێ دەکات و بە `try_spawn_local` فێیەری ڕێک دەخاتەوە؛ panic دەگیرێت و گۆڕدراو بۆ `MeshError::TaskPanicked`. دەرئەنجام بە `RemoteJoinHandle<T>` دەگەڕێتەوە، ئەم هێڵەسەرەوەیە لەسەر خانەیەکی ئاتۆمیی بەشی-یەک داسەپێردراوە، دەکرێت لە ڕۆژی سەرەکی، ڕۆژی سێیەم، یان ڕێکخەری دەرەکی چاوەڕوان بکرێت؛ تەقینەوەی هێڵەسەرەوە تەنها چاوەڕوانی هەڵدەڕژێنێت، کارەکە ناکاتێت.
- بڵاوکردنەوەی سوکێت: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` ژمارەی ڕۆژەکان، قەبارەی ڕینگ، ماتریسی بەئاگاگەنان و سیسکەی هەڵبژاردن دیاری دەکات، `split` بۆ هەر ڕۆژێک `SockCorePort` یەک، `Arc<CoreLoadTable>` و `Arc<WakeMatrix<R>>` هاوبەشی پێشکەش دەکات. `CoreLoadTable` بۆ هەر ڕۆژێک `AtomicU32` یەکی ڕیزەپێکی بیرگەیە؛ `SelectPolicy::PowerOfTwo` تەنها دوو خوێندنەوەی بێشار دەکات و لە ماوەیەکی جێگیر ئامانج هەڵدەژێنێتەوە، `RoundRobin` کۆرسۆری تایبەتی پۆرت بەکاردەهێنێت، `LeastLoaded` گەڕانی ڕەشەیی. هەر بڵاوکردنەوەیەک سەرەتا `OwnedConnGuard::acquire` خانەی باری ئامانج دەگرێت، کاتێک ڕینگ پڕ بوو، هەڵوەشاندنەوە یان داخستن، لەگەڵ جیابوونەوەی پاکێج بە تەواوی گەڕانەوە. ڕۆژی ئامانج بە `try_recv_from` یان `drain_inbox` `AdoptedSock<S>` وەردەگرێت، لەماوەی ژیانی سوکێت ژمارەدەری بار دەمێنێتەوە، دوای ئازادکردنی سەربەخۆ ژمارەی ئەو ڕۆجە یەک کەمتر دەکات، کاتێک پەیوەندی تر نییە سفر دەبێتەوە.

## پێکهاتەی مۆدیوڵ

- `src/lib.rs`: ئاگاداری مۆدیوڵ، گەڕانەوەی سەرەتای crate، بەڵگەنامەی ئاستی crate و سنووری lint سەربەخۆ.
- `src/error.rs`: شاخەکانی ناکامی `MeshError` و ناوی ترسەکەی `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` و کۆتایی ڕۆژی تایبەت `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` و هێڵەسەرەوەی بەرهەمهێنەر `MpscPush`.
- `src/wake.rs`: لێشاو-دۆخ-سێ-تایبەت `CoreWakeGate` و `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`، `SpawnClient`، `SpawnWorker`، `RemoteJoinHandle` و خانەی گەڕانەوەی بەشی-یەک.
- `src/dispatch.rs`: `SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` و `SelectPolicy`.
- `examples/spawn_dispatch.rs`: نیشاندەری تەواوی جێبەجێکردنی دوورەدووری فێیەری `!Send` و بڵاوکردنەوەی سوکێت بەپێی ڕۆژ.

## نموونەی بەکارهێنان

نموونەی تەواو و جێبەجێ-کراوی خوارەوە لەگەڵ `examples/spawn_dispatch.rs` دەگونجێت:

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

## پشتبانی دیزاین

دوو ڕێگا بۆ پەیوەندی ناوچاکڕۆیی هەیە: هاوبەشتنی ڕیزێکی سەربەخۆ، یان دروستکردنی کانالە جیاواز بۆ هەر جووتێک ڕۆژ. ڕیزی هاوبەش پێویستە ڕیزبەندی سەربەخۆ بکات، چوونکە ڕۆژەکان زۆرن ڕەقیشت زۆرتر دەبێت؛ کانالە جیاوازەکان ڕەقیشتی لەنێوان جووتێک ڕۆژدا دادەخەن، بەڵام بیرگەی خانەی `core_cnt²` ڕینگ دەتوانێت زۆر زیاتر بێ لە پەیوەندی ڕاستەقینە. `hio_mesh` تایبەتمەندی بێقوفڵی کانالە جیاوازەکان دەپارێزێت، لەوانەیە دابەشی خانەکان بۆ یەکەم نووسین هەڵدەڕژێت: بڕی جێگیر تەنها `core_cnt²` سەرەتای ڕینگ و `core_cnt` دەرگای بەئاگاگەنانن، بڕی ڕاستەقینە لەگەڵ جووتە ڕووخۆییە چالاکەکاندا گەشە دەکات. جووتە ڕۆژەکانی بێکار نهێ ڕێو نییە خانە دابەش دەکەن، ڕەقیشتی ڕیزی بیرگەش نییە.

دیزاینی لێشاو-دۆخ بۆ ئەوەیە کە بڕی هەردوو لای هاوسەنگ نییە. بەرهەمهێنەر لەسەر هەر پەیامێک تەنها یەک جار `light_barrier` جێبەجێ دەکات و یەک جار دۆخ دەخوێنێتەوە، ئامانجی لە کاردا یان هەواڵدراو هێواشی سیستەم بەڵام ناکات؛ وەرگر لە هەر هەڵگرتنێکدا تەنها یەک جار `heavy_barrier` جێبەجێ دەکات، و بە پشکنینەوەی ڕیزەکە دوای چوونە دۆخی خەو جەوانی بەئاگاگەنانی لەدەستچوو دادەخات. تەنها پەیامەکانی ڕاستەقینە لە `CORE_SLEEPING -> CORE_NOTIFIED` هۆی بانگکردنی بەرهەمهێنەری ڕاستگۆی بۆ چوونە ناو کەرناڵ دەبن، بۆیە ڕێڕەوی گەشەکردنی زۆر لەژووری بەکارهێنەراندا دەمێنێتەوە، ڕێڕەوی بێکارە کەرناڵ بەدەستهێنان. دەرگاکان بە ڕۆژەکانی سەربەخۆ ڕیزەپێکی بیرگە دەدرێن، هەواڵی یەک بەرهەمهێنەر دۆخی خەوی ڕۆژی هاوسەنگ ناکات.

ڕێکخستنی سوکێت هەڵبژاردنی دووجارەکی هەژار بەکاردەهێنێت: هەر جارە تەنها ژمارەدەری بێشاری دوو ڕۆژ دەخوێنێتەوە و کەمترەکەی هەڵدەژێنێتەوە، قوفڵی سەربەخۆ نییە، ڕووناسی ئاتۆمیی هەموو ڕۆژەکانش نییە. ژمارەدەرەکانی `CoreLoadTable` سەربەخۆن، ئەنجامی هەڵبژاردن تەنها ئاماژەی ڕێکخستنە نەک خاڵی ڕیزبەندی؛ ڕاستی ڕاستەقینە لەلایەن `OwnedConnGuard` دەستپێدراوە، ڕینگی پڕ، هەڵوەشاندنەوە و داخستن هەموو لەکاتی جیابوونەوەی پاکێجدا ڕەقەف گەڕانەوەیەکی دروست دەکەن. دۆخی هەڵبژێرەر لەگەڵ پۆرتدا لەسەر ڕۆژی سەرەکی دەمێنێتەوە، `PowerOfTwo` و `RoundRobin` ماوەی جێگیرن، `LeastLoaded` گەڕانی ڕەشەیی.
