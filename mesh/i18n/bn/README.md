[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio রানটাইমের ক্রস-কোর কমিউনিকেশন লেয়ার, শেয়ার্ড-মেমোরি মাল্টি-কোর ও থ্রেড-বাইন্ড রানটাইমের উদ্দেশ্যে। এটি প্রতিটি কোর-জুয়ের জন্য একটি ডাইরেকটেড সিঙ্গেল-প্রোডিউসার সিঙ্গেল-কনজিউমার চ্যানেল রক্ষা করে, প্রতিটি কোরের জন্য এক্সটার্নাল প্রোডিউসারের সমান্তরাল রাইট সমর্থিত ইনবক্স রক্ষা করে, এবং ত্রি-স্টেট স্লিপ ইজ দিয়ে ক্রস-কোর ওয়েকআপ সমন্বয় করে।

চ্যানেল ও ইনবক্সের উপর দুটি সাবসিস্টেম সরবরাহ করা হয়: `SockDispatcher` লিসেনিং সাইডে প্রাপ্ত আনবাইন্ডেড সকেটগুলোকে লোড অনুযায়ী বিভিন্ন কোরে বণ্টন করে; `SpawnHub` কোর-ভিত্তিক ইনবক্স তৈরি করে এবং সেগুলোকে worker ও client-এ বিভক্ত করে, `SpawnClient::spawn_on` `!Send` future-কে নির্দিষ্ট কোরে পাঠিয়ে চালায়। দুটি পথই শুধুমাত্র অ্যাকাউন্সিফার্সি (ownership) পরিবহন করে, টাস্ক স্টেট শেয়ার করে না।

## মূল বৈশিষ্ট্য

- লেজি-অ্যালোকেটেড ডাইরেকটেড SPSC ম্যাট্রিক্স: `MeshSpscMatrix::new(core_cnt, ring_cap)` শুধুমাত্র `core_cnt²` টি `CachePad<LazySpscRing<T>>` হেডার অ্যালোকেট করে, স্লট অ্যারে প্রথম রাইটের সময়ই অ্যালোকেট হয়। যোগাযোগহীন ডাইরেকটেড জু ও অব্যবহৃত ডায়াগোনাল স্লট মেমোরি দখল করে না। `CachePad` x86_64 ও aarch64-এ ১২৮ বাইট অ্যালাইনমেন্ট অনুসরণ করে, পাশাপাশি ডাইরেকটেড জু একে অপরের ক্যাশ লাইনে প্রতিযোগিতা করে না। ম্যাট্রিক্সটি `!Sync`, `split` কোর-ভিত্তিক ইউনিক `CoreEndpoint` খুব করে; এন্ডপয়েন্ট `Send` কিন্তু `!Sync`, যা প্রতিটি রিংয়ে একটিমাত্র প্রোডিউসার থ্রেড ও একটিমাত্র কনজিউমার থ্রেড নিশ্চিত করে।
- ইনট্রুসিভ MPSC ইনবক্স: `MpscInbox<T>` প্রতিটি ভ্যালুর জন্য একটি `#[repr(C)]` এনভেলপ অ্যালোকেট করে, লিঙ্ক নোড ফিল্ড শূন্যে অবস্থিত, তাই প্রতিটি এনকিউয়িংয়ে একটিমাত্র বক্সিং অ্যালোকেশন এবং একটিমাত্র ওয়েট-মুক্ত `swap` হয়। এনকিউ প্রথমে পেন্ডিং কাউন্ট বৃদ্ধি করে তারপর লিংক প্রকাশ করে, স্লিপ ইজের রি-চেক লিংকিং-এ থাকা এলিমেন্ট মিস করে না; কনজিউমার সাইডের `try_pop` `PopRes::Busy` দেখলে ব্যাকঅফ ব্যবহার করে, ইডিল-স্পিন করে না। প্রোডিউসার `MpscPush<'_, T>` দিয়ে রাইট করে, ইনবক্স নিজে `!Sync` থাকে, সিঙ্গেল-কনজিউমার বাধ্যতামূলকতা বহাল থাকে।
- ত্রি-স্টেট স্লিপ ইজ ওয়েকআপ: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` তিনটি স্টেট দিয়ে দুই পক্ষের সমন্বয় করে। প্রোডিউসার প্রথমে মেসেজ প্রকাশ করে, তারপর `light_barrier` চালু করে স্টেট পড়ে; শুধুমাত্র `CORE_SLEEPING -> CORE_NOTIFIED` এই সংকীর্ণ ইজই `RemoteWake` কল করে কার্নেলে প্রবেশ করে। কনজিউমার `prepare_sleep` প্রথমে স্লিপ স্টেটে প্রবেশ করে, `heavy_barrier` চালু করে, তারপর কিউয়ের রি-চেক করে, সত্যিই কোনো কাজ না থাকলেই সাসপেন্ড করার অনুমতি দেয়; সাসপেন্ড থেকে ফিরে `finish_sleep` কল করে। `WakeMatrix<R>` প্রতিটি কোরের জন্য একটি স্বাধীন ক্যাশ-লাইন-অ্যালাইনড গেট সংরক্ষণ করে, `new` দিয়ে স্বাধীন স্টেট তৈরি করা যায়, `new_with_state` দিয়ে এক্সিকিউটরের `CoreState` শেয়ার করা যায়।
- রিমোট `!Send` future চালা: `SpawnClient::spawn_on`-এর সীমাবদ্ধতা হলো `F: AsyncFnOnce() -> T + Send + 'static` ও `T: Send + 'static`, ক্লোজার এনভায়রনমেন্ট ও আউটপুটের ইন্টার-থ্রেড সংস্থান প্রয়োজন, ক্লোজারের ভিতরে লক্ষ্য কোরে তৈরি future `!Send` হতে পারে, যেমন `Rc`, `Cell`, `RefCell` ধরতে পারে। লক্ষ্য কোর থ্রেড `CoreContext`-এ প্রবেশের পর ক্লোজার চালায় এবং `try_spawn_local` দিয়ে future স্কিউল করে; panic ধরা পড়ে এবং `MeshError::TaskPanicked`-এ রূপান্তরিত হয়। ফলাফল `RemoteJoinHandle<T>`-এর মাধ্যমে ফেরত আসে, এই হ্যান্ডেল সিঙ্গেল-ভ্যালু অ্যাটমিক স্লট-ভিত্তিক, মূল কোরে, তৃতীয় কোরে বা এক্সটার্নাল এক্সিকিউটরে ওয়াইট করতে পারে; হ্যান্ডেল ডিসকার্ড করা শুধু ওয়েট রিলিজ করে, টাস্ক ক্যানসেল করে না।
- সকেট ডিসপ্যাচ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` কোর সংখ্যা, রিং ক্যাপাসিটি, ওয়েক ম্যাট্রিক্স ও সিলেকশন পলিসি স্থির করে, `split` প্রতিটি কোরের জন্য একটি `SockCorePort`, শেয়ার্ড `Arc<CoreLoadTable>` ও `Arc<WakeMatrix<R>>` প্রদান করে। `CoreLoadTable` প্রতিটি কোরের জন্য একটি ক্যাশ-লাইন-অ্যালাইনড `AtomicU32` রাখতে; `SelectPolicy::PowerOfTwo` শুধু দুইবার রিলাক্সড রিড করে এবং ধ্রুবক সময়ে লক্ষ্য বেছে নেয়, `RoundRobin` পোর্ট-প্রাইভেট কার্সর ব্যবহার করে, `LeastLoaded` লিনিয়ার স্ক্যান করে। প্রতিটি ডিসপ্যাচে `OwnedConnGuard::acquire` প্রথমে লক্ষ্য লোড স্লট দখল করে, রিং ফুল, ক্যানসেলেশন বা ক্লোজারের ক্ষেত্রে এনভেলপ ডিসপোজিশনের সময় স্বয়ংক্রিয় রোলব্যাক ঘটে। লক্ষ্য কোর `try_recv_from` বা `drain_inbox` দিয়ে `AdoptedSock<S>` প্রাপ্ত করে, সকেট জীবিত থাকাকালীন লোড কাউন্ট বহাল থাকে, গার্ড রিলিজ হলে সেই কোরের কাউন্ট এক কমে, অন্য কোনো সংযোগ না থাকলে শূন্য হয়।

## মডিউল কাঠামো

- `src/lib.rs`: মডিউল ডিক্লারেশন, crate রুট রি-এক্সপোর্ট, crate-লেভেল ডকুমেন্টেশন ও গ্লোবাল লিন্ট সীমাবদ্ধতা।
- `src/error.rs`: `MeshError`-এর বিভিন্ন ফেইল ব্রাঞ্চ ও `Result<T>` অ্যালিয়েস।
- `src/spsc.rs`: `MeshSpscMatrix` ও কোর-ভিত্তিক এন্ডপয়েন্ট `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` ও প্রোডিউসার হ্যান্ডেল `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` ত্রি-স্টেট ইজ ও `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ও সিঙ্গেল-ভ্যালু রিটার্ন স্লট।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ও `SelectPolicy`।
- `examples/spawn_dispatch.rs`: রিমোট `!Send` future চালা ও কোর-ভিত্তিক সকেট ডিসপ্যাচের সম্পূর্ণ ডেমো।

## ব্যবহারের উদাহরণ

নিম্নলিখিত সম্পূর্ণ চলনযোগ্য উদাহরণটি `examples/spawn_dispatch.rs`-এর সাথে সংগতিপূর্ণ:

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

## ডিজাইনের পটভূমি

ক্রস-কোর কমিউনিকেশনে দুটি সাধারণ পদ্ধতি আছে: একটি গ্লোবাল কিউ শেয়ার করা, অথবা প্রতিটি কোর-জুয়ের জন্য স্বাধীন চ্যানেল স্থাপন করা। গ্লোবাল কিউতে গ্লোবাল সিংক প্রয়োজন, কোর বাড়লে প্রতিযোগিতা বৃদ্ধি পায়; স্বাধীন চ্যানেলে প্রতিযোগিতা একটিমাত্র কোর-জুতে সীমিত থাকে, কিন্তু `core_cnt²` টি রিংয়ের স্লট মেমোরি প্রকৃত যোগাযোগের তুলনায় অনেক বেশি হতে পারে। `hio_mesh` স্বাধীন চ্যানেলের লক-মুক্ত ধর্ম বজায় রাখে, একই সাথে স্লট অ্যালোকেশন প্রথম রাইট পর্যন্ত স্থগিত রাখে: স্থির খরচ শুধুমাত্র `core_cnt²` টি রিং হেডার ও `core_cnt` টি ওয়েক গেট, প্রকৃত খরচ সক্রিয় ডাইরেকটেড জুর অনুযায়ী বৃদ্ধি পায়। নিষ্ক্রিয় কোর-জু স্লট অ্যালোকেটও করে না, ক্যাশ-লাইন প্রতিযোগিতাও তৈরি করে না।

স্লিপ ইজের ডিজাইন দুই পক্ষের খরচের অসমতা দূর করে। প্রোডিউসার প্রতিটি মেসেজে একবারই `light_barrier` ও স্টেট রিড চালায়, রানিং বা অ্যালরেডি-নোটিফায়েড লক্ষ্য কোনো সিস্টেম কল ট্রিগার করে না; কনজিউমার প্রতি সাসপেন্ডে একবারই `heavy_barrier` চালায়, এবং স্লিপ স্টেটে প্রবেশের পর কিউ রি-চেক দিয়ে লস্ট-ওয়েকআপ উইন্ডো বন্ধ করে। শুধুমাত্র `CORE_SLEEPING -> CORE_NOTIFIED` অতিক্রান্ত মেসেজই ব্যাকএন্ড ওয়েক কল করে, তাই হাই-থ্রুপুট পথ ইউজার-স্পেসে থাকে, আইডল পথই কার্নেল খরচ বহন করে। গেট কোর-ভিত্তিক স্বাধীন ক্যাশ লাইনে পূর্ণ হয়, একটি প্রোডিউসারের নোটিফিকেশন পাশের কোরের স্লিপ স্টেট ইনভ্যালিডেট করে না।

সকেট প্লেসমেন্টে সেকেন্ডারি র্যান্ডম সিলেকশন ব্যবহার করা হয়: প্রতিবার দুটি কোরের রিলাক্সড কাউন্ট পড়া হয় এবং হালকাটি বেছে নেওয়া হয়, গ্লোবাল লক প্রয়োজন হয় না, নাকি সকল কোরের অ্যাটমিক স্ন্যাপশটের প্রয়োজন হয়। `CoreLoadTable`-এর কাউন্টারগুলো স্বাধীনভাবে কাজ করে, সিলেকশন ফলাফল শুধুমাত্র প্লেসমেন্ট সাজেশন, সিংক পয়েন্ট নয়; প্রকৃত নির্ভরযোগ্যতা `OwnedConnGuard` নিশ্চিত করে, রিং ফুল, ক্যানসেলেশন ও ক্লোজার প্রতিটি এনভেলপ ডিসপোজিশনে একটি দখল সঠিকভাবে রোলব্যাক করে। সিলেক্টর স্টেট পোর্টের সাথে নিজ কোরে থাকে, `PowerOfTwo` ও `RoundRobin` ধ্রুবক সময়ে চলে, `LeastLoaded` লিনিয়ার স্ক্যান করে।
