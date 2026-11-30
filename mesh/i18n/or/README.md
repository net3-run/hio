[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio ରଣଟାଇମ୍‌ର ପର-କୋର୍ ସଂଚାର ସ୍ତର, ଅଭିସ୍ଥୀତ-ସ୍ମୃତି ବହୁ-କୋର୍ ଓ ଥ୍ରେଡ୍-ବନ୍ଧନ ରଣଟାଇମ୍ ପାଇଁ। ଏହା ପ୍ରତ୍ୟେକ କୋର୍ ଯୁଗଳ ପାଇଁ ଏକ ଦିଗ୍ମୁଖୀକୃତ ଏକ-ଉତ୍ପାଦକ-ଏକ-ଉପଭୋକ୍ତା ଚ୍ୟାନେଲ୍ ରଖେ, ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଏକ ଇନ୍‌ବକ୍ସ ରଖେ ଯେଉଁଥିକୁ ବାହ୍ୟ ଉତ୍ପାଦକ ସମସ୍ମୟରେ ଲେଖିପାରନ୍ତି, ଏବଂ ତ୍ରି-ଅବସ୍ଥା ନିଦ୍-କକ୍ଷ ମାଧ୍ୟମରେ ପର-କୋର୍ ଜାଗ୍ରତକୁ ସମନ୍ୱୟ କରେ।

ଚ୍ୟାନେଲ୍ ଓ ଇନ୍‌ବକ୍ସ ଉପରେ ଦୁଇଟି ସବ-ସିଷ୍ଟମ୍ ପ୍ରଦାନ କରେ: `SockDispatcher` ଶ୍ରୋତାକର୍ତ୍ତା ପାର୍ଶ୍ୱରେ ପ୍ରାପ୍ତ ଅବନ୍ଧିତ ସକେଟ୍‌କୁ ଭାର ଅନୁସାରେ ବିଭିନ୍ନ କୋର୍‌ରେ ବିତରଣ କରେ; `SpawnHub` କୋର୍-ଆଧାରିତ ଇନ୍‌ବକ୍ସ ସୃଷ୍ଟି କରି worker ଓ client ରେ ବିଭାଜିତ କରେ, `SpawnClient::spawn_on` ନିର୍ଦ୍ଦିଷ୍ଟ କୋର୍‌ରେ `!Send` future କୁ ନିର୍ବାହ ପାଇଁ ପଠାଏ। ଦୁଇଟି ପଥ କେବଳ ଅଧିକାର ସ୍ଥାନାନ୍ତର କରେ, ଟାସ୍କ ଅବସ୍ଥା ଅଭିସ୍ଥାପନ କରେ ନାହିଁ।

## ମୂଳ ବୈଶିଷ୍ଟ୍ୟ

- ନିସ୍ୱଳ-ଆଲୋକେସନ୍ ଦିଗ୍ମୁଖୀକୃତ SPSC ମାଟ୍ରିକ୍ସ: `MeshSpscMatrix::new(core_cnt, ring_cap)` କେବଳ `core_cnt²` ଟି `CachePad<LazySpscRing<T>>` ହେଡର ଆଲୋକେଟ୍ କରେ, ସ୍ଲଟ୍ ଆରେ ପ୍ରଥମ ଲେଖା ସମୟରେ ହିଁ ଆଲୋକେଟ୍ ହୁଏ। ସଂଚାର-ରାହଯାଉନଥିବା ଦିଗ୍ମୁଖୀକୃତ ଯୁଗଳ ଓ ଅବ୍ୟବହୃତ କର୍ଣ୍ଣ ରେଖା ସ୍ଲଟ୍ ମେମୋରୀ ଦଖଳ କରେ ନାହିଁ। `CachePad` x86_64 ଓ aarch64 ରେ 128 ବାଇଟ୍-ସମାନ୍ତର ଅବସ୍ଥାରେ ଅଛି, ପାଡ଼ାସୀ ଦିଗ୍ମୁଖୀକୃତ ଯୁଗଳ ପରସ୍ପର ସହ କ୍ୟାଶ୍ ଲାଇନ୍ ପାଇଁ ପ୍ରତିଯୋଗିତା କରେ ନାହିଁ। ମାଟ୍ରିକ୍ସଟି `!Sync`, `split` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଅନନ୍ୟ `CoreEndpoint` ବାହାର କରେ; ଏଣ୍ଡପଏଣ୍ଟଟି `Send` କିନ୍ତୁ `!Sync`, ଯାହା ନିଶ୍ଚିତ କରେ ଯେ ପ୍ରତ୍ୟେକ ରିଙ୍ଗରେ କେବଳ ଗୋଟିଏ ଉତ୍ପାଦକ ଥ୍ରେଡ୍ ଓ ଗୋଟିଏ ଉପଭୋକ୍ତା ଥ୍ରେଡ୍ ଅଛି।
- ଅନ୍ତର୍କୋଷୀୟ MPSC ଇନ୍‌ବକ୍ସ: `MpscInbox<T>` ପ୍ରତ୍ୟେକ ମୂଲ୍ୟ ପାଇଁ ଏକ `#[repr(C)]` ଏନଭେଲପ୍ ଆଲୋକେଟ୍ କରେ, ଲିଙ୍କ୍‌ଡ୍ ନୋଡ୍ କ୍ଷେତ୍ର-ଶୂନରେ ଅବସ୍ଥିତ, ତେଣୁ ଗୋଟିଏ ଏନକୁଇରେ କେବଳ ଗୋଟିଏ ବକ୍ସିଂ ଆଲୋକେସନ୍ ଓ ଗୋଟିଏ ପ୍ରତିଷ୍ଠା-ମୁକ୍ତ `swap`। ଏନକୁଇ ପ୍ରଥମେ ପେଣ୍ଡିଂ ଗଣନା ବୃଦ୍ଧି କରେ ତା'ପରେ ଲିଙ୍କ୍ ପ୍ରକାଶ କରେ, ନିଦ୍-କକ୍ଷର ପୁନଃ-ପରୀକ୍ଷା ଲିଙ୍କ୍ ହେଉଥିବା ଉପାଦାନକୁ ଚୁଠାଏ ନାହିଁ; ଉପଭୋକ୍ତା ପାର୍ଶ୍ୱର `try_pop` `PopRes::Busy` ଭେଟିବାବେଳେ ବାକ୍ଓଫ୍ ବ୍ୟବହାର କରେ, ସ୍ପିନ୍ କରେ ନାହିଁ। ଉତ୍ପାଦକ `MpscPush<'_, T>` ମାଧ୍ୟମରେ ଲେଖେ, ଇନ୍‌ବକ୍ସ ନିଜେ `!Sync` ରହେ, ଏକ-ଉପଭୋକ୍ତା ସଂକଳ୍ପ ପାଳିତ ହୁଏ।
- ତ୍ରି-ଅବସ୍ଥା ନିଦ୍-କକ୍ଷ ଜାଗ୍ରତ: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` ତିନି ଅବସ୍ଥାରେ ଦୁଇ ପାର୍ଶ୍ୱକୁ ସମନ୍ୱୟ କରେ। ଉତ୍ପାଦକ ପ୍ରଥମେ ସନ୍ଦେଶ ପ୍ରକାଶ କରେ, `light_barrier` ଚଲାଇ ପରେ ଅବସ୍ଥା ପଢ଼େ; କେବଳ `CORE_SLEEPING -> CORE_NOTIFIED` ଏହି ସଂକ୍ଷିପ୍ତ କକ୍ଷରେ ହିଁ `RemoteWake` କୁ କର୍ଣ୍ଣେଲ୍‌କୁ ପ୍ରବେଶ କରାଇଯାଏ। ଉପଭୋକ୍ତା `prepare_sleep` ପ୍ରଥମେ ନିଦ୍-ଅବସ୍ଥାରେ ପ୍ରବେଶ କରେ, `heavy_barrier` ଚଲାଏ, ତା'ପରେ କ୍ୟୁ ପୁନଃ-ପରୀକ୍ଷା କରେ, କେବଳ ପ୍ରକୃତରେ କାମ ନ ଥିଲେ ସସ୍ପେନ୍ଡ୍ କରାଯାଏ; ସସ୍ପେନ୍ଡ୍ ଫେରିବା ପରେ `finish_sleep` କଲ୍ ହୁଏ। `WakeMatrix<R>` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଏକ ସ୍ୱାଧୀନ କ୍ୟାଶ୍-ଲାଇନ୍-ସମାନ୍ତର ଗେଟ୍ ରଖେ, `new` ଦ୍ୱାରା ସ୍ୱାଧୀନ ଭାବେ ଅବସ୍ଥା ସୃଷ୍ଟି କରାଯାଇପାରେ, କିମ୍ବା `new_with_state` ଦ୍ୱାରା ଏକ୍ସେକ୍ୟୁଟରର `CoreState` ଅଭିସ୍ଥାପନ କରାଯାଇପାରେ।
- ଦୂର-ସ୍ଥାନରୁ `!Send` future ନିର୍ବାହ: `SpawnClient::spawn_on` ର ସଂକଳ୍ପ `F: AsyncFnOnce() -> T + Send + 'static` ଓ `T: Send + 'static`, କଲୋଜର ପରିବେଶ ଓ ଆଉଟପୁଟ୍ ପର-ଥ୍ରେଡ୍ ହେବା ଆବଶ୍ୟକ, କଲୋଜର ଲକ୍ଷ୍ୟ କୋର୍ ଭିତରେ ସୃଷ୍ଟିକରଣ କରାଯାଇଥିବା future `!Send` ହୋଇପାରେ, `Rc`, `Cell`, `RefCell` ରଖିପାରେ। ଲକ୍ଷ୍ୟ କୋର୍ ଥ୍ରେଡ୍ `CoreContext` ଭିତରକୁ ପ୍ରବେଶ କରିବା ପରେ କଲୋଜର ନିର୍ବାହ କରେ, ଓ `try_spawn_local` ଦ୍ୱାରା future ସ୍ଚେଜୁଲ୍ କରେ; panic ଧରାଯାଏ ଓ `MeshError::TaskPanicked` ରେ ପରିଣତ ହୁଏ। ଫଳାଫଳ `RemoteJoinHandle<T>` ମାଧ୍ୟମରେ ଫେରେ, ଏହି ହ୍ୟାଣ୍ଡଲ୍ ଏକ-ମୂଲ୍ୟ ଆଟମିକ୍ ସ୍ଲଟ୍ ଉପରେ ଆଧାରିତ, ମୂଳ କୋର୍, ତୃତୀୟ କୋର୍ କିମ୍ବା ବାହ୍ୟ ଏକ୍ସେକ୍ୟୁଟରରେ ଅପେକ୍ଷା କରାଯାଇପାରେ; ହ୍ୟାଣ୍ଡଲ୍ ଟସିଦିଆଲେ କେବଳ ଅପେକ୍ଷା ଭାଙ୍ଗେ, ଟାସ୍କ ବତିଲ୍ ହୁଏ ନାହିଁ।
- ସକେଟ୍ ଡିସ୍ପାଟ୍ଚ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` କୋର୍ ସଂଖ୍ୟା, ରିଙ୍ଗ କ୍ଷମତା, ଜାଗ୍ରତ ମାଟ୍ରିକ୍ସ ଓ ଚୟନ ଶାସ୍ତ୍ର ନିର୍ଦ୍ଧାରିତ କରେ, `split` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଗୋଟିଏ `SockCorePort`, ଅଭିସ୍ଥାପିତ `Arc<CoreLoadTable>` ଓ `Arc<WakeMatrix<R>>` ଦେଏ। `CoreLoadTable` ପ୍ରତ୍ୟେକ କୋର୍ ପାଇଁ ଗୋଟିଏ କ୍ୟାଶ୍-ଲାଇନ୍-ସମାନ୍ତର `AtomicU32`; `SelectPolicy::PowerOfTwo` କେବଳ ଦୁଇଟି ରିଲାକ୍ସ୍ଡ୍ ପଢ଼ା କରେ ଓ ସ୍ଥିର ସମୟରେ ଲକ୍ଷ୍ୟ ବାଛିପାରେ, `RoundRobin` ପୋର୍ଟ-ଗୋପନୀୟ କର୍ସର ବ୍ୟବହାର କରେ, `LeastLoaded` ରେଖୀୟ ସ୍କାନ କରେ। ପ୍ରତ୍ୟେକ ଡିସ୍ପାଟ୍ଚରେ ପ୍ରଥମେ `OwnedConnGuard::acquire` ଦ୍ୱାରା ଲକ୍ଷ୍ୟ ଭାର ସ୍ଲଟ୍ ଦଖଳ କରେ, ରିଙ୍ଗ ପୂର୍ଣ୍ଣ, ବତିଲ୍ କିମ୍ବା ବନ୍ଦ ହେଲେ ଏନଭେଲପ୍ ବିନାଶ ସହ ସ୍ୱୟଂଚାଳିତ ଭାବେ ପୁଣିପାରିତ ହୁଏ। ଲକ୍ଷ୍ୟ କୋର୍ `try_recv_from` କିମ୍ବା `drain_inbox` ଦ୍ୱାରା `AdoptedSock<S>` ପ୍ରାପ୍ତ କରେ, ସକେଟ୍ ଜୀବନକାଳ ସମୟରେ ଭାର ଗଣନା ବଜାୟ ରହେ, ଗାର୍ଡ ଛାଡ଼ିବା ପରେ ସେହି କୋର୍‌ର ଗଣନା ଗୋଟିଏ କମେ, ଅନ୍ୟ କନେକ୍ସନ୍ ନଥିଲେ ଶୂନ ହୁଏ।

## ମୋଡ୍ୟୁଲ୍ ଗଠନ

- `src/lib.rs`: ମୋଡ୍ୟୁଲ୍ ଘୋଷଣା, କ୍ରେଟ୍ ମୂଳ ପୁନଃ-ରପୋର୍ଟ, କ୍ରେଟ୍-ସ୍ତରୀୟ ଡକ୍ୟୁମେଣ୍ଟେସନ୍ ଓ ସମସ୍ତ-ସ୍ତରୀୟ ଲିଣ୍ଟ ସଂକଳ୍ପ।
- `src/error.rs`: `MeshError` ର ପ୍ରତ୍ୟେକ ବିଫଳ ଶାଖା ଓ `Result<T>` ଅଲିଆସ୍।
- `src/spsc.rs`: `MeshSpscMatrix` ଓ ପ୍ରତ୍ୟେକ-କୋର୍ ଏଣ୍ଡପଏଣ୍ଟ `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` ଓ ଉତ୍ପାଦକ ହ୍ୟାଣ୍ଡଲ୍ `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` ତ୍ରି-ଅବସ୍ଥା କକ୍ଷ ଓ `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ଓ ଏକ-ମୂଲ୍ୟ ପ୍ରତ୍ୟାଗତ ସ୍ଲଟ୍।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ଓ `SelectPolicy`।
- `examples/spawn_dispatch.rs`: `!Send` future ର ଦୂର-ନିର୍ବାହ ଓ କୋର୍-ଆଧାରିତ ସକେଟ୍ ଡିସ୍ପାଟ୍ଚର ସମ୍ପୂର୍ଣ୍ଣ ଦେଖାଦେଖି।

## ବ୍ୟବହାର ଉଦାହରଣ

ନିମ୍ନରେ ଦିଆଯାଇଥିବା ସମ୍ପୂର୍ଣ୍ଣ ଚାଳନୀୟ ଉଦାହରଣ `examples/spawn_dispatch.rs` ସହ ସମ୍ବନ୍ଧିତ:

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

## ଡିଜାଇନ୍ ପୃଷ୍ଠଭୂମି

ପର-କୋର୍ ସଂଚାରରେ ଦୁଇଟି ପ୍ରଚଳିତ ପଦ୍ଧତି ଅଛି: ଗୋଟିଏ ସାର୍ବଜନୀନ କ୍ୟୁ ଅଭିସ୍ଥାପନ, କିମ୍ବା ପ୍ରତ୍ୟେକ କୋର୍ ଯୁଗଳ ପାଇଁ ସ୍ୱତନ୍ତ୍ର ଚ୍ୟାନେଲ୍ ସ୍ଥାପନ। ସାର୍ବଜନୀନ କ୍ୟୁ ପାଇଁ ସାର୍ବଜନୀନ ସମନ୍ୱୟ ଆବଶ୍ୟକ, କୋର୍ ଯେତେ ଅଧିକ ପ୍ରତିଦ୍ୱନ୍ଦ୍ୱିତା ସେତେ ଭାରୀ; ସ୍ୱତନ୍ତ୍ର ଚ୍ୟାନେଲ୍ ପ୍ରତିଦ୍ୱନ୍ଦ୍ୱିତାକୁ ଗୋଟିଏ କୋର୍ ଯୁଗଳ ମଧ୍ୟରେ ସୀମିତ କରେ, କିନ୍ତୁ `core_cnt²` ରିଙ୍ଗର ସ୍ଲଟ୍ ମେମୋରୀ ପ୍ରକୃତ ସଂଚାର ପରିମାଣକୁ ଦୂରାସ୍ଥ ଅତିକ୍ରମ କରିପାରେ। `hio_mesh` ସ୍ୱତନ୍ତ୍ର ଚ୍ୟାନେଲ୍‌ର ଲକ୍‌ମୁକ୍ତ ଗୁଣ ରଖେ, ସହ-ସମୟରେ ସ୍ଲଟ୍ ଆଲୋକେସନ୍ ପ୍ରଥମ ଲେଖା ପର୍ଯ୍ୟନ୍ତ ଭରସା କରେ: ନିର୍ଦ୍ଦିଷ୍ଟ ଖର୍ଚ୍ଚ କେବଳ `core_cnt²` ରିଙ୍ଗ ହେଡର ଓ `core_cnt` ଜାଗ୍ରତ ଗେଟ୍, ପ୍ରକୃତ ଖର୍ଚ୍ଚ ସକ୍ରିୟ ଦିଗ୍ମୁଖୀକୃତ ଯୁଗଳ ସହିତ ବୃଦ୍ଧି ପାଏ। ନିଷ୍କ୍ରିୟ କୋର୍ ଯୁଗଳ କି ସ୍ଲଟ୍ ଆଲୋକେଟ୍ କରେ ନାହିଁ, କି କ୍ୟାଶ୍-ଲାଇନ୍ ପ୍ରତିଦ୍ୱନ୍ଦ୍ୱିତା ସୃଷ୍ଟି କରେ ନାହିଁ।

ନିଦ୍-କକ୍ଷର ଡିଜାଇନ୍ ଦୁଇ ପାର୍ଶ୍ୱର ଅସମାନ ଖର୍ଚ୍ଚ ପାଇଁ ନିର୍ଦ୍ଦିଷ୍ଟ। ଉତ୍ପାଦକ ପ୍ରତ୍ୟେକ ସନ୍ଦେଶ ଉପରେ ଗୋଟିଏ `light_barrier` ଓ ଗୋଟିଏ ଅବସ୍ଥା ପଢ଼ା କରେ, ଚାଳନାତ୍ମକ କିମ୍ବା ପୂର୍ବରୁ ଜାଗ୍ରତ-କରାଯାଇଥିବା ଲକ୍ଷ୍ୟ ସିଷ୍ଟମ୍ କଲ୍ ସୃଷ୍ଟି କରେ ନାହିଁ; ଉପଭୋକ୍ତା ପ୍ରତ୍ୟେକ ସସ୍ପେନ୍ସରେ ଗୋଟିଏ `heavy_barrier` କରେ, ଓ ନିଦ୍-ଅବସ୍ଥା ପ୍ରବେଶ ପରେ କ୍ୟୁ ପୁନଃ-ପରୀକ୍ଷା ଦ୍ୱାରା ତାଲ୍-ଜାଗ୍ରତ ଓକିଲକୁ ବନ୍ଦ ରଖେ। କେବଳ `CORE_SLEEPING -> CORE_NOTIFIED` କକ୍ଷ ପାର୍ କରିଥିବା ସନ୍ଦେଶ ହିଁ ପଛ-ଅଞ୍ଚଳ ଜାଗ୍ରତ କଲ୍ କରେ, ତେଣୁ ଉଚ୍ଚ-ସ୍ରୋତ ପଥ ଉପଭୋକ୍ତା ଅବସ୍ଥାରେ ରହେ, ନିଷ୍କ୍ରିୟ ପଥ ହିଁ କର୍ଣ୍ଣେଲ୍ ଖର୍ଚ୍ଚ ବାହାଏ। ଗେଟ୍ କୋର୍-ଆଧାରିତ ଭାବେ ସ୍ୱାଧୀନ କ୍ୟାଶ୍ ଲାଇନ୍ ପୂରି, ଗୋଟିଏ ଉତ୍ପାଦକର ଜାଗ୍ରତ ପାଡ଼ାସୀ କୋର୍‌ର ନିଦ୍-ଅବସ୍ଥାକୁ ଅମାର୍ଜିତ କରିବ ନାହିଁ।

ସକେଟ୍ ସ୍ଥାନାନ୍ତର ଦ୍ୱି-ନମୁନା ଯାଦୂ ଚୟନ ବ୍ୟବହାର କରେ: ପ୍ରତ୍ୟେକ ସମୟରେ କେବଳ ଦୁଇଟି କୋର୍‌ର ରିଲାକ୍ସ୍ଡ୍ ଗଣନା ପଢ଼ା ହୁଏ ଓ ହାଲୁକାକୁ ବାଛିଯାଏ, ସାର୍ବଜନୀନ ଲକ୍ ଆବଶ୍ୟକ ନାହିଁ, ସମସ୍ତ କୋର୍‌ର ଆଟମିକ୍ ସ୍ନାପଷଟ୍ ମଧ୍ୟ ଆବଶ୍ୟକ ନାହିଁ। `CoreLoadTable` ର ଗଣକ ଗୋଟିଏ ଅପରାଗୋଟିଏ ସ୍ୱାଧୀନ, ଚୟନ ଫଳାଫଳ କେବଳ ସ୍ଥାନାନ୍ତର ପରାମର୍ଶ ନୁହେଁ ସମନ୍ୱୟ ବିନ୍ଦୁ ନୁହେଁ; ପ୍ରକୃତ ସଠିକତା `OwnedConnGuard` ଦ୍ୱାରା ନିଶ୍ଚିତ, ରିଙ୍ଗ ପୂର୍ଣ୍ଣ, ବତିଲ୍ ଓ ବନ୍ଦ — ତିନି ଅବସ୍ଥାରେ ମଧ୍ୟ ଏନଭେଲପ୍ ବିନାଶ ସମୟରେ ସଠିକ୍ ଭାବେ ଗୋଟିଏ ଦଖଳ ପୁଣିପାରିତ ହୁଏ। ଚୟନକାରୀ ଅବସ୍ଥା ପୋର୍ଟ ସହିତ ସେହି କୋରେ ରହେ, `PowerOfTwo` ଓ `RoundRobin` ସ୍ଥିର ସମୟରେ, `LeastLoaded` ରେଖୀୟ ସ୍କାନ୍ରେ।
