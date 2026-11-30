[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio runtime نىڭ يادرو ئاراسىدىكى مۇراجىئەت قاتلامى، ئورتاق ئېسلىكلىك كۆپ يادرو ۋە thread باغلىمى runtime ئۈچۈن. ھەر بىر يادرو جۈپى ئۈچۈن يۆنىۈشلۈك يەككە ھازىرلىغۇچى–يەككە سىغىدۇچى قانالىنى ساقلايدۇ، ھەر بىر يادرو ئۈچۈن سىرتقى ھازىرلىغۇچىلارنىڭ پاراللېل يازالايدىغان گىرەت قۇتىسىنى ساقلايدۇ، ھالقىمۇقەۋىيلىك ئويلاشتۇرۇشنى ئۈچ ھالەتلىك يۇتۇنۇش كەنتى بىلەن ماسلاشتۇرىدۇ.

قانال ۋە گىرەت قۇتىسى ئۈستىدە ئىككى ياستىم تارماق تەمىنلىنىدۇ: `SockDispatcher` تىنگلاش تەرەپتىن قوبۇل قىلىنغان باغلانمىغان socket لارنى يۈك تەقسىماتى بىلەن ھەر بىر يادروغا تارقىتىدۇ؛ `SpawnHub` يادرو بويىچە گىرەت قۇتىسى قۇرۇپ worker بىلەن client گە بۆلىدۇ، `SpawnClient::spawn_on` `!Send` future نى بەلگىلەنگەن يادروغا يۈزىلىدۇ. ئىككى يولمۇ پەقەت مالكانلىقنى ئۆتكۈزۈپ، ۋەزىپە ھالىتىنى ئورتاقلاشتۇرمايدۇ.

## يادرولىق ئالاھىدىلىكلەر

- كېچىككەن تەقسىماتلىق يۆنىۈشلۈك SPSC ماترىتسىسى: `MeshSpscMatrix::new(core_cnt, ring_cap)` پەقەت `core_cnt²` دانە `CachePad<LazySpscRing<T>>` بېشىنى تەقسىملىدۇ، ئورۇن مەجمۇىسى پەقەت بىرىنچى يېزىلىشتا تەقسىملىنىدۇ. ئالاقىلىشمىگەن يۆنىۈشلۈك جۈپلەر ۋە ئىشلىتىلمىگەن دىياگونال ئورۇن ئېسلىكى ئىگىلەپ تۇرماس. `CachePad` x86_64 بىلەن aarch64 تە 128 بایت تەڭشەش بويىچە تەڭپۇڭلاشتۇرۇلغان، يان-يانىدىكى يۆنىۈشلۈك جۈپلەر بىر-بىرى بىلەن cache line ئۈستىدە مۇنازىرىلىشپ كەتمەيدۇ. ماترىتس `!Sync`، `split` يادرو بويىچە ئۆزگىچە `CoreEndpoint` نى ئاجرىتىدۇ؛ endpoint `Send` بولۇپ `!Sync`، ھەر بىر ring نىڭ بىرلا ھازىرلىغۇچى thread ۋە بىرلا سىغىدۇچى thread بولۇشىغا كاپالەتلىك قىلىدۇ.
- قىستۇرۇلمىسى MPSC گىرەت قۇتىسى: `MpscInbox<T>` ھەر بىر قىممەت ئۈچۈن بىر `#[repr(C)]` ئېنۋېلۆپ تەقسىملىدۇ، بېرىلىم نۇقتىسى ئۆلچەم نۆلگە جايلاشقانلىقى بىلەن، بىر قېتىم قاتارغا توشۇش پەقەت بىر قېتىم ئېتىكلەش تەقسىماتى ۋە بىر قېتىم كۈتۈشسىز `swap` بولىدۇ. قاتارغا توشۇش مەبلەغ قىلىنغان ھېساڭنى ئالدىغا سۈرۈپ ئاندىن بېرىلىملىنىدۇ، يۇتۇنۇش كەنتىنىڭ قايتا تەكشۈرۈشى بېرىلىم تۈگىتىلگەن ئېلېمېنتنى قوغتۇپ قالمايدۇ؛ سىغىدۇچى تەرەپنىڭ `try_pop` `PopRes::Busy` كۆرگەندە backoff نى ئىشلىتىدۇ، بوش ئايلانمايدۇ. ھازىرلىغۇچى `MpscPush<'_, T>` ئارقىلىق يازىدۇ، گىرەت قۇتىسى ئۆزى `!Sync` قالىدۇ، يەككە سىغىدۇچى چەكلەمىسى كۈچلۈك قالىدۇ.
- ئۈچ ھالەتلىك يۇتۇنۇش كەنتى ئويلاشتۇرۇش: `CoreWakeGate<R>` `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_NOTIFIED` ئۈچ ھالەت بىلەن ئىككى تەرەپنى ماسلاشتۇرىدۇ. ھازىرلىغۇچى ئالدىن بۇلۇڭنى نەشرىيەلىپ، `light_barrier` نى ئىجرا قىلىپ ھالەتنى ئوقۇيدۇ؛ پەقەت `CORE_SLEEPING -> CORE_NOTIFIED` بۇ تار كەنتلا `RemoteWake` نى چاقىرىپ يادرو ئىچىگە كىرىدۇ. سىغىدۇچى `prepare_sleep` ئالدىن يۇتۇنۇش ھالىتىگە كىرىپ، `heavy_barrier` نى ئىجرا قىلىپ، قاتارنى قايتا تەكشۈرىدۇ، ھەقىقەتەن ۋەزىپە يوق كۈنىلا تۇتۇش رۇخسەت قىلىنىدۇ؛ تۇتۇشتىن قايتقاندا `finish_sleep` نى چاقىرىدۇ. `WakeMatrix<R>` ھەر بىر يادرو ئۈچۈن ئايرىم cache line تەڭپۇڭلاشتۇرۇلغان گىت ساقلايدۇ، `new` بىلەن ئايرىم ھالەت قۇرۇشقا بولىدۇ، `new_with_state` بىلەن runtime نىڭ `CoreState` سىنى ئورتاقلاشتۇرۇشقا بولىدۇ.
- يىراقتىن `!Send` future نى ئىجرا قىلىش: `SpawnClient::spawn_on` نىڭ چەكلىمىسى `F: AsyncFnOnce() -> T + Send + 'static` بىلەن `T: Send + 'static`، closure مۇھىتى ۋە نەتىجە thread ئاراسىدا ئۆتكۈزۈلىدۇ، closure نىڭ نىشان يادرو ئىچىدە قۇرۇلغان future `!Send` بولالايدۇ، `Rc`، `Cell`، `RefCell` تۇتالايدۇ. نىشان يادرو thread `CoreContext` كىرگەندىن كېيىن closure نى ئىجرا قىلىپ، `try_spawn_local` بىلەن future نى سىستېمىلىق قىلىدۇ؛ panic قوغتىلىپ `MeshError::TaskPanicked` غا ئايلاندۇرۇلىدۇ. نەتىجە `RemoteJoinHandle<T>` ئارقىلىق قايتۇرۇلىدۇ، بۇ سىگنال يەككە قىممەت atomik ئورۇنىغا ئاساسلانغان، ئەسلى يادرودا، ئۈچىنچى يادرودا ياكى سىرتقى runtime دا كۈتۈشكە بولىدۇ؛ سىگنالنى تاشلاش پەقەت كۈتۈشنى بېسىپ، ۋەزىپىنى بىكار قىلمايدۇ.
- Socket تارقىتىش: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` يادرو سانىنى، ring سىغىمىنى، ئويلاشتۇرۇش ماترىتسىسىنى ۋە تاللاش ستراتېگىيەسىنى بېكىتىدۇ، `split` ھەر بىر يادروغا بىر `SockCorePort`، ئورتاق `Arc<CoreLoadTable>` بىلەن `Arc<WakeMatrix<R>>` بېرىدۇ. `CoreLoadTable` ھەر بىر يادرو ئۈچۈن بىر cache line تەڭپۇڭلاشتۇرۇلغان `AtomicU32`؛ `SelectPolicy::PowerOfTwo` پەقەت ئىككى قېتىم پۈتۈنمەس ئوقۇش قىلىپ تۇراقلىق ۋاقىتتا نىشاننى تاللايدۇ، `RoundRobin` پورت مائۇت كۇرسورنى ئىشلىتىدۇ، `LeastLoaded` سىزىقلىق سىنخىم قىلىدۇ. ھەر قېتىم تارقىتىشتا ئالدىن `OwnedConnGuard::acquire` نىشان يۈك ئورنىنى زىيانلىدۇ، ring تولغاندا، بىكار قىلىنغاندا ياكى تاقالغاندا ئېنۋېلۆپ دېستىروكتسىسى بىلەن ئاپتوماتىك كەڭەيتىدۇ. نىشان يادرو `try_recv_from` ياكى `drain_inbox` ئارقىلىق `AdoptedSock<S>` غا ئېرىشىدۇ، socket ياشىغان ۋاقىتتا يۈك ھېساڭى ساقلانىدۇ، گارد بوسىلىپ كېتىلگەندىن كېيىن شۇ يادرو ھېساڭى بىرگە ئازايتىلىدۇ، باشقا ئالاقە يوق كۈنى نولغا قايتىدۇ.

## مودۇل قۇرۇلمىسى

- `src/lib.rs`：مودۇل ئېلان قىلىش، crate تۈپ قايتا-ئېلان قىلىش، crate دەرىجىلىك ھۆججەت ۋە گلوبال lint چەكلەش.
- `src/error.rs`：`MeshError` نىڭ ھەر بىر مەغلۇبىيەت تارمىقى ۋە `Result<T>` ئالماشتۇرغۇچىسى.
- `src/spsc.rs`：`MeshSpscMatrix` ۋە ھەر يادرو endpoint `CoreEndpoint`.
- `src/mpsc.rs`：`MpscInbox` ۋە ھازىرلىغۇچى سىگنال `MpscPush`.
- `src/wake.rs`：`CoreWakeGate` ئۈچ ھالەتلىك كەنت ۋە `WakeMatrix`.
- `src/spawn.rs`：`SpawnHub`، `SpawnClient`، `SpawnWorker`، `RemoteJoinHandle` ۋە يەككە قىممەت قايتۇرۇش ئورنى.
- `src/dispatch.rs`：`SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` ۋە `SelectPolicy`.
- `examples/spawn_dispatch.rs`：يىراقتىن `!Send` future نى ئىجرا قىلىش ۋە يادرو بويىچە socket تارقىتىشنىڭ تولۇق كۆرسىتىشى.

## ئىشلىتىش مىسالى

تۆۋەندىكى تولۇق ئىجرا قىلىنىدىغان مىسال `examples/spawn_dispatch.rs` غا تولۇق ماس:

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

## لايىھە تارىخى

يادرو ئاراسىدىكى مۇراجىئەتتە ئىككى كۆپ ئۇچرىلىدىغان ئۇسۇل بار: بىر گلوبال قاتارنى ئورتاقلىشىش، ياكى ھەر بىر يادرو جۈپى ئۈچۈن ئايرىم قانال قۇرۇش. ئورتاق قاتار گلوبال sinkرونلاشتۇرۇش تەلەپ قىلىدۇ، يادرو كۆپ بولغانسىرى مۇنازىرىلەش ئېغىرلىشىدۇ؛ ئايرىم قاناللار مۇنازىرىلىشنى بىر يادرو جۈپى ئارىسىغا چەكلەيدۇ، ئەمما `core_cnt²` دانە ring نىڭ ئورۇن ئېسلىكى ھەقىقىي مۇراجىئەت مىقدارىدىن ئېشىپ كېتىشى مۇمكىن. `hio_mesh` ئايرىم قانالنىڭ قۇلۇپسىز خۇسۇسىيىتىنى ساقلاپ، ئورۇن تەقسىماتىنى بىرىنچى يېزىلىشتىن كېيىنكە سۈرۈپ تۈگەتتى: بەلگىلەنگەن نەرخ پەقەت `core_cnt²` دانە ring بېشى ۋە `core_cnt` دانە ئويلاشتۇرۇش گىتى، ھەقىقىي نەرخ پائال يۆنىۈشلۈك جۈپلەر بىلەن ئېشىپ كېتىدۇ. بوشتا تۇرغان يادرو جۈپلىرى ھېچ ئورۇن تەقسىملىمەپ، cache line مۇنازىرىلىشمۇ پەيدا قىلمايدۇ.

يۇتۇنۇش كەنتىنىڭ لايىھىسى ئىككى تەرەپنىڭ نەخس تەڭپۇڭسىزلىقىغا قاراپ لايىھەلەنگەن. ھازىرلىغۇچى ھەر بىر بۇلۇڭ ئۈچۈن پەقەت بىر قېتىم `light_barrier` ۋە بىر قېتىم ھالەت ئوقۇشىنى ئىجرا قىلىدۇ، ئىجرا ھالىتىدە ياكى ئۇنىۋار قىلىنغان نىشان سىستېما قۇرۇلمىسىنى كۆتۈرمايدۇ؛ سىغىدۇچى ھەر قېتىم تۇتۇشتا پەقەت بىر قېتىم `heavy_barrier` نى ئىجرا قىلىپ، يۇتۇنۇش ھالىتىگە كىرگەندىن كېيىنكى قاتارنى قايتا تەكشۈرۈش بىلەن ئويلاشتۇرۇش يوقىلىش تېرمىنىنى تۇتۇۋالىدۇ. پەقەت ھەقىقەتەن `CORE_SLEEPING -> CORE_NOTIFIED` كەنتىنى ئۆتكەن بۇلۇڭلا backend ئويلاشتۇرۇشنى چاقىرىدۇ، شۇڭا يۇقىرى سىغىملىق يول user space تا قالماققا، بوش يول يادرو تەننەقىنى تۆلەيدۇ. گىت يادرو بويىچە ئايرىم cache line غا تولدۇرۇلغان، بىر ھازىرلىغۇچىنىڭ ئۇنىۋارى يان-يانىدىكى يادرونىڭ يۇتۇنۇش ھالىتىنى بۇزمايدۇ.

Socket جايلاشتۇرۇشتا ئىككىنچى دەرىجىلىك تاسادىپىي تاللاش ئىشلىتىلىدۇ: ھەر قېتىم پەقەت ئىككى يادرونىڭ پۈتۈنمەس ھېساڭىنى ئوقۇپ يېنىرىيەنسىزەن تاللايدۇ، گلوبال قۇلۇپ تەلەپ قىلمايدۇ، ھەممە يادرونىڭ atomik snapshot ىمۇ تەلەپ قىلمايدۇ. `CoreLoadTable` نىڭ ھېساڭلىرى ئۆز-ئارا مۇستەقىل، تاللاش نەتىجىسى پەقەت جايلاشتۇرۇش ئىشارىسى بولۇپ sinkرونلاشتۇرۇش نۇقتىسى ئەمەس؛ ھەقىقىي توغرىلىق `OwnedConnGuard` تەمىنلىيدۇ، ring تولغان، بىكار قىلىنغان ياكى تاقالغان ھامىسى ئېنۋېلۆپ دېستىروكتسىىدا ئېنىق بىر قېتىم زىياننى كەڭەيتىدۇ. selector ھالىتى پورت بىلەن شۇ يادرودا قالىدۇ، `PowerOfTwo` بىلەن `RoundRobin` تۇراقلىق ۋاقىت، `LeastLoaded` سىزىقلىق سىنخىم.
