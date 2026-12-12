# hio_mesh

hio ৰাণ্টাইমৰ ক্ৰছ-কৰ কমিউনিকেচন লেয়াৰ, যি শেয়াৰ্ড মেমৰী মাল্টি-কৰ আৰু থ্ৰেড-বাইণ্ডেড ৰাণ্টাইমৰ বাবে। ই প্ৰতিটো কোৰ-যোৰৰ বাবে এটা দিশনিৰ্দেশিত এক-প্ৰ'ডিউছাৰ-এক-কনচিউমাৰ চেনেল ধৰি ৰাখে, প্ৰতিটো কোৰৰ বাবে একটা ইনবক্স ধৰি ৰাখে য'ত বাহ্যিক প্ৰ'ডিউছাৰবোৰে সমান্তৰালভাৱে লিখিব পাৰে, আৰু স্লিপ-এজৰে ক্ৰছ-কৰ ৱেকআপ সমন্বয় কৰে।

চেনেল আৰু ইনবক্সৰ ওপৰত তিনিটা সাব-চিষ্টেম প্ৰদান কৰা হয়: `SockDispatcher`-এ লিংকিং পক্ষত পোৱা অবায়ান্ডেড স'কেটবোৰ ল'ড অনুসৰি প্ৰতিটো কোৰত বিতৰণ কৰে; `SpawnHub`-এ কোৰ অনুসৰি ইনবক্স সৃষ্টি কৰি worker আৰু client-ত বিভাজন কৰে, `SpawnClient::spawn_on`-এ `!Send` future-টো নিৰ্দিষ্ট কোৰত পঠোৱাই চলাই দিয়ে; `Sharded<T>`-এ প্ৰতিটো কোৰৰ বাবে ধীৰ্ষ থ্ৰেডত এটা `!Send` চ'ৰ্বিছ ইণ্টাৰ্ছে চ ধৰি ৰাখে, আৰু ক্ৰছ-কৰ কলৰ প্ৰৱেশদ্বাৰ প্ৰদান কৰে। এই সকলো পথত মাত্ৰ মালিকান হস্তান্তৰ হয়, কামৰ অৱস্থা শেয়াৰ নহয়।

## মৌলিক বৈশিষ্ট্য

- Lazy allocation কৰা directed SPSC matrix: `MeshSpscMatrix::new(core_cnt, ring_cap)`-এ কেৱলৈ `core_cnt²` টা `CachePad<LazySpscRing<T>>` header allocation কৰে, slot array প্ৰথম লিখোঁটাৰ সময়তহে allocation কৰা হয়। অসংবাদিত directed pair আৰু অব্যৱহৃত diagonal-বোৰে slot memory অধিকাৰ নকৰে। `CachePad` x86_64 আৰু aarch64-ত 128 byte-ত align কৰা, আকাৰ পৰা directed pair-সমূহে cache line contention নকৰে। Matrix-টো `!Sync`, `split`-এ প্ৰতিটো core-ৰ বাবে unique `CoreEndpoint` আঁতৰায়; endpoint-বোৰ `Send` কিন্তু `!Sync`, যাৰ দ্বাৰা প্ৰতিটো ring-ত কেৱল এক producer thread আৰু এক consumer thread থাকে বুলি নিশ্চিতি দি।
- ছ'ক্‌লেছ MPSC ইনবক্স: `MpscInbox<T>`-এ `hio_queue::MpscSeg<T>`-ত প্ৰত্যক্ষভাৱে মান ৰাখে, প্ৰথম ইনকিউয়ৰ আগতে কোনো বণ্টন নকৰে, স্থিৰ প্ৰৱাহত 64-ছ'ট ব্লক পুনৰ্ব্যৱহাৰ কৰি দুটা সংৰক্ষিত ব্লক ৰাখি ৰাখে, আৰু প্ৰতিটো বাৰ্তাৰ বাবে আৰু বক্সিং নকৰে। ইনকিউয়ত প্ৰথমে `pending_cnt.fetch_add(1, Release)` কৰা হয় তাৰপিছত মান লিখা হয়, স্লিপ-এজৰ পুনঃপৰীক্ষাই প্ৰকাশ হৈ থকা মৌলক তলানি নকৰে; `try_pop` ওলোৱাৰ পিছত `fetch_sub(1, AcqRel)` কৰে, স্থান ধৰি ৰখা কিন্তু প্ৰকাশ নহা মৌল দেখা পালে বেকঅফ কৰে খালী ঘূৰণ নকৰে, `trim_spare`-এ সংৰক্ষিত ব্লক ঘূৰাই দিব পাৰে। প্ৰ'ডিউছাৰে `MpscPush<'_, T>`-ৰে লিখে, ইনবক্স নিজে `!Sync` ৰাখে, এক-কনচিউমাৰ সংকৰণ প্ৰতিষ্ঠিত।
- স্লিপ-এজ ৱেকআপ: `CoreWakeGate<R>`-এ `CORE_RUNNING`、`CORE_SLEEPING`、`CORE_PENDING`、`CORE_NOTIFIED` চাৰিটা অৱস্থাই দু পক্ষৰ সমন্বয় কৰে, ষ্টেট মেচিনে `hio_queue::SleepGate` পুনৰ্ব্যৱহাৰ কৰে, এক্সিকিউটৰ আৰু অন্যান্য hio উপাদানৰ সৈতে একেটাই Dekker এজ বন্ধ কৰে। প্ৰ'ডিউছাৰে প্ৰথমে বাৰ্তা প্ৰকাশ কৰে, `light_barrier` চলাই অৱস্থা পঢ়ে; মাত্ৰ `CORE_SLEEPING -> CORE_PENDING` এই সচল এজতে `RemoteWake` কল কৰি ক'ৰ্নেলে প্ৰৱেশ কৰে, ব্যাকএণ্ড গ্ৰহণ কৰাতকৈ `CORE_NOTIFIED` নিৰ্ধাৰিত কৰে। `CORE_PENDING`-ত পকা প্ৰ'ডিউছাৰে এই ক্লেইম সম্পূৰ্ণ হ'ললৈ অপেক্যা কৰে, নাপাওনী ক্লেইমক ন'টিফাইড বুলি গণি নকৰে; ৱেকআপ ব্যৰ্থ হ'লে এজ `CORE_SLEEPING`-ত ঘূৰাই দিয়ে, পৰৱৰ্তী প্ৰ'ডিউছাৰে (বা কলকাৰে ৰিট্ৰাই কৰি) ৱেকআপ পুনৰ আৰম্ভ কৰে। কনচিউমাৰে `prepare_sleep`-ত প্ৰথমে স্লিপ-স্টেটত প্ৰৱেশ কৰে (এই ক্ৰিয়াত সকলো-প্ৰচেছ ৰাইট বাফাৰ ফ্লাছ স্বয়ংক্ৰিয়), তাৰপিছত কিউৰ পুনঃপৰীক্ষা কৰে, বাৰকামে প্ৰকৃততে কাম নাই নহ'লে কেৱল তেতিয়াহে হেং কৰিব পাৰে; হেংৰ পিছত ঘূৰি আহিলে `finish_sleep` কল কৰে। `WakeMatrix<R>`-এ প্ৰতিটো কোৰৰ বাবে এটা স্বতন্ত্ৰ কেশ-লাইন-এলাইনেড গেট ৰাখে, `new`-এ স্বতন্ত্ৰ অৱস্থা সৃষ্টি কৰিব পাৰে, `new_with_state`-এ এক্সিকিউটৰৰ `CoreState` শেয়াৰ কৰিব পাৰে।
- দূৰৱৰ্তী `!Send` future চলোৱা: `SpawnClient::spawn_on`-ৰ সীমা `F: AsyncFnOnce() -> T + Send + 'static` আৰু `T: Send + 'static`, ক্লজাৰ এনৱাৰনমেণ্ট আৰু আউটপুটক থ্ৰেড-বছৰ বাৰ হ'ব লাগে, ক্লজাৰে নিশ্চিষ্ট কোৰত নিৰ্মাণ কৰা future-টো `!Send` হ'ব পাৰে, `Rc`, `Cell`, `RefCell` ধৰিব পাৰে। নিশ্চিষ্ট কোৰে থ্ৰেডে `CoreContext`-ত প্ৰৱেশ কৰাৰ পিছত ক্লজাৰ চলাই, `try_spawn_local`-এ future-টো স্কিউমাৰ কৰে; panic ধৰি `MeshError::TaskPanicked`-লৈ ৰূপান্তৰ কৰে। ফলাফল `RemoteJoinHandle<T>`-ৰে ঘূৰাই দিয়া হয়, এই হেণ্ডেল `hio_queue::Oneshot` লক-বছৰ এক-মান চেনেলৰ ওপৰত আধাৰিত, নিশ্চিষ্ট কোৰে ফলাফল প্ৰকাশ কৰাত লক নধৰে, মূল কোৰ, তৃতীয় কোৰ বা বাহ্যিক এক্সিকিউটৰত অপেক্যা কৰিব পাৰে; হেণ্ডেল নষ্ট কৰিলে কেৱল অপেক্যা মুক্ত হয়, টাৰ্কাবল বাতিল নহয়।
- প্ৰতিসাম্য শাৰ্ডেড কনটেনাৰ: `Sharded<T>`-এ প্ৰতিটো কোৰৰ বাবে ধীৰ্ষ থ্ৰেডত এটা `!Send` চ'ৰ্বিছ ইণ্টাৰ্ছে চ নিৰ্মাণ কৰে, `invoke_on` / `invoke_on_all` / `map_reduce` ক্ৰছ-কৰ কল কৰি ফলাফল সংগ্ৰহ কৰে, `stop`-এ প্ৰথমে টাৰ্কাবল খালী কৰি তাৰপিছত পৰিসৰাৱে পুনৰুদ্ধাৰ কৰে। `invoke_on`-এ মাত্ৰ এবাৰ ৱেকআপ পঠোৱায়: টাৰ্কাবল কিউত পোৱাৰ পিছত শাৰ্ডৰ নিজৰ ৰুট ৱেকাৰে নিশ্চিষ্ট Future টাইপ কৰি ল'প ৱেকআপ কৰে; শাৰ্ড ল'প আৰু ষ্টপ সংকেত একেটা লক-বছৰ ৱেকআপ চ্ল'ট ভাগ কৰে, পুরোনো ৱেকাৰ বদলোৱাত পৰি তেওঁ বক্সটো ৰিটাইৰেড লিষ্টত ৰাখি, চ্ল'ট ডিষ্টক্ট হ'লেহে মুক্ত কৰে। `start_with_arg`-এ কোৰ-অনুসৰি পৰামিত্ৰ গ্ৰহণ কৰে, `start_with_enter`-এ ড্ৰাইভ সৃষ্টিৰ পিছত এটা এণ্টাৰ গাৰ্ড স্থাপন কৰে যি কাম থ্ৰেডৰ জীৱনকাল জুৰি থাকে, `init` আৰু সকলো কলক পৰিপূৰ্ণ কৰে; `start_with_enter_tick`-এ শাৰ্ড এক্সিকিউটেৰক কলকাৰ ৰাণ্টাইমৰ টাইমাৰ টিক বন্ধ কৰি ৰাখে।
- স'কেট বিতৰণ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`-এ কোৰ সংখ্যা, ৰিং ক্ষমতা, ৱেক মেট্ৰিক্স আৰু নিৰ্বাচনী নীতি নিৰ্ধাৰিত কৰে, `split`-এ প্ৰতি কোৰত এটা `SockCorePort`, শেয়াৰ্ড `Arc<CoreLoadTable>` আৰু `Arc<WakeMatrix<R>>` প্ৰদান কৰে। `CoreLoadTable`-এ প্ৰতি কোৰৰ বাবে এটা কেশ-লাইন-এলাইনেড `AtomicU32` ৰাখে; `SelectPolicy::PowerOfTwo`-এ মাত্ৰ দুবাৰ ঢিলেঢালা পঢ়ণ কৰি স্থিৰ সময়েত নিশ্চিষ্ট বাছি লয়, `RoundRobin`-এ প'ৰ্ট-প্ৰাইৱেট কাৰ্ছৰ ব্যৱহাৰ কৰে, `LeastLoaded`-এ ৰৈখিক স্কেন কৰে; যাদৃচ্ছিক উৎস `fastrand::Rng`, বীজ কলকাৰে প্ৰদান কৰে। প্ৰতিটো বিতৰণত প্ৰথমে `OwnedConnGuard::acquire`-এ নিশ্চিষ্ট ল'ড চ্ল'ট দখল কৰে, ৰিং পূৰ্ণ, বাতিল বা বন্ধ হ'লে এনভেলপ ডিষ্টক্টৰে স্বয়ংক্ৰিয়ভাৱে ৰিবাউন্ড কৰে। নিশ্চিষ্ট কোৰে `try_recv_from` বা `drain_inbox`-ৰে `AdoptedSock<S>` লাভ কৰে, স'কেট জীৱিত থাকি থকাৰ সময়ত ল'ড গণনা অখণ্ড থাকে, গাৰ্ড মুক্ত কৰাতকৈ সেই কোৰৰ গণনা একেৰাহে কমায়, অন্যান্য সংযোগ নথকাকৈ শূন্যত সোমাে।

## ফাইল বিন্যাস

- `src/lib.rs`: module declaration, crate root re-export, crate-level doc আৰু global lint constraint।
- `src/error.rs`: `MeshError`-ৰ প্ৰতিটো failure branch আৰু `Result<T>` alias।
- `src/spsc.rs`: `MeshSpscMatrix` আৰু প্ৰতিটো core-ৰ endpoint `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` আৰু producer handle `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` চাৰি-অৱস্থা এজ আৰু `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`、`SpawnClient`、`SpawnWorker` আৰু `hio_queue::Oneshot`-ৰ ওপৰত আধাৰিত `RemoteJoinHandle`।
- `src/sharded.rs`: `Sharded<T>` প্ৰতিসাম্য শাৰ্ডেড কনটেনাৰ, দু-পৰ্যায় আৰম্ভণি আৰু এণ্টাৰ গাৰ্ড জীৱনচক্ৰ।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` আৰু `SelectPolicy`।
- `examples/spawn_dispatch.rs`: remote-ত `!Send` future প্ৰক্ৰিয়া আৰু core অনুসৰি socket dispatch-ৰ complete demo।

## ব্যৱহাৰ আৰু ইণ্টাৰফেচ

তলত দিয়া complete runnable example `examples/spawn_dispatch.rs`-ৰ সৈতে সংগতি ৰাখে:

```rust
//! কাম কোৰত `!Send` future চলাই, mesh-ৰ প্ৰতিটো কোৰৰ মাজত স'কেট বিতৰণ কৰা।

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

/// দূৰৱৰ্তী সৃষ্টি কৰা কাম কোৰ গ্ৰহণ কৰা।
const SPAWN_CORE: usize = 0;

/// বিতৰকক পঠোৱা স'কেটৰ সংখ্যা।
const CONN_CNT: usize = 16;

/// বিতৰকে পৰিভাৱিত কোৰৰ সংখ্যা।
const CORE_CNT: usize = 3;

/// ৰিং ক্ষমতা: প্ৰতিটো বিতৰিত স'কেট স্থান দিব পাৰে, কিউ পূৰ্ণতকৈ ৰিবাউন্ড নহয়।
const RING_CAP: usize = CONN_CNT;

/// প্ৰতি-ৰাউণ্ড কাম থ্ৰেডে প্ৰসাৰিত কাম আৰু টাৰ্কাবল বাজেট।
const BUDGET: usize = 32;

/// ৰৈখিক স'কেট অনুকৰণ: `Copy` নহয়, সেয়ে বিতৰণৰ সময়ত প্ৰকৃত ডেছ্কৰিপ্টৰৰ দৰে স্থানান্তৰিত হয়।
struct MockUnboundSock {
  /// ফাইল ডেছ্কৰিপ্টৰৰ সলগা একমাত্ৰ চন'হাৰ।
  fd_id: usize,
}

/// স'কেট চন'হাৰৰ পৰা নিৰ্ধাৰিত প্ৰতিপক্ষ ঠিকনা।
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// সীমা-বছৰ চেনেলে সম্ভাৱিত ৱেক হেণ্ডেল।
///
/// স্লিপ-পুনঃপৰীক্ষা আৰু হেংৰ মাজত পঠোৱা ৱেকআপ কিউত পৰি থাকে, সেয়ে
/// কাম থ্ৰেডে ইতিমধ্যে ঘটিয়া ন'টিফিকেচনত ব্লক নকৰে।
#[derive(Clone)]
struct ParkWake {
  /// হেং হৈ থকা কাম থ্ৰেডক ৱেকআপ কৰা।
  tx: Sender<()>,
}

impl ParkWake {
  /// কাম থ্ৰেডে ধৰি থকা ৰিচেভাৰ আৰু সমগামী হেণ্ডেল সৃষ্টি কৰা।
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// কতিপৰেও হেং নকৰা কোৰৰ বাবে হেণ্ডেল সৃষ্টি কৰা।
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

/// অপেক্যা থ্ৰেড হেংৰ পৰি মুক্ত কৰা ল'কাৰ টাৰ্কাব্ল ৱেকাৰ।
struct ThreadWake {
  /// `block_on`-ত ব্লক হৈ থকা থ্ৰেড।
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

/// কল থ্ৰেডত `fut` চলাই পৰিসমাপ্তলৈ ধাৱাই ৰাখি।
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

/// এটা কোৰৰ বাবে সৃষ্টি কৰা কাম আৰু ল'কাৰ টাৰ্কাবল খালী কৰে, `stop` নিৰ্ধাৰিত লগালৈ।
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step`-এ প্ৰথমে কিউত থকা কাম চলাই, তাৰপিছত স্লিপ-গেটৰ ফুল-বাৰিয়াৰত
    // ইনবক্স আৰু ল'কাৰ কিউৰ পুনঃপৰীক্ষা কৰে, তাৰপিছতহে হেংৰ অনুমতি দিয়ে।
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

/// `SPAWN_CORE`-ত `!Send` future চলাই ফলাফলৰ অপেক্যা কৰা।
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
    // দুটা `Rc<Cell>` ল'কাৰ ভ্যাপৰেই future-টো `!Send` কৰে; দুয়ো কাম
    // কোৰতহে সৃষ্টি আৰু ব্যৱহাৰ হয়, কল থ্ৰেডত কতিপৰেও নহয়।
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // হেং হৈ থকা কাম থ্ৰেড মুক্ত কৰি, ল'পে ষ্টপ ফ্লগ চিনাকি কৰিব পাৰক।
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// দ্বিতীয়-বাৰ যাদৃচ্ছিক নিৰ্বাচনে ৰৈখিক স'কেট বিতৰণ কৰি ল'ড মুক্তি পৰীক্ষা কৰা।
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

  // কোৰ 0 এক্সিাপ্টাৰ হিচাপে: প্ৰতিটো স'কেট দ্বিতীয়-বাৰ যাদৃচ্ছিক
  // নীতিৰে বাছি লোৱা হয়, আৰু নিশ্চিষ্ট কোৰৰ দিশনিৰ্দেশিত ৰিংৰে স্থানান্তৰিত হয়।
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // প্ৰতিটো প'ৰ্টে নিজৰ কোৰত পঠোৱা স'কেট খালী কৰে।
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

  // গ্ৰহ কৰা স'কেটবোৰ নষ্ট কৰি সকলো গাৰ্ড মুক্ত কৰে, আৰু ল'ড টেবুল শূন্যত সোমাে।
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

## নক্সা প্ৰেক্ষাপট

ক্ৰছ-কৰ কমিউনিকেচনৰ দুটা সাধাৰণ পদ্ধতি আছে: একটা গ্ল'বাৰ কিউ শেয়াৰ কৰা, অথবা প্ৰতিটো কোৰ-যোৰৰ বাবে স্বতন্ত্ৰ চেনেল গঢ়া। গ্ল'বাৰ কিউৰ বাবে গ্ল'বাৰ সিংক্ৰণিসেশ্বন প্ৰয়োজন, কোৰৰ সংখ্যা বঢ়িলে কনটেছন বঢ়ে; স্বতন্ত্ৰ চেনেলে কনটেছন দুটা কোৰৰ মাজত সীমিত কৰে, কিন্তু `core_cnt²` টা ৰিং-ৰ ছ'ট মেমৰিয়ে প্ৰকৃত কমিউনিকেচন পৰিমাণতকৈ বহুত বেছি হ'ব পাৰে। `hio_mesh`-এ স্বতন্ত্ৰ চেনেলৰ লক-বছৰ বৈশিষ্ট্য ৰাখি, ছ'ট বণ্টন প্ৰথম লিখনিৰ সময়লৈ পিছ কৰে: স্থিৰ খৰচ মাত্ৰ `core_cnt²` টা ৰিং-হেড আৰু `core_cnt` টা ৱেক গেট, প্ৰকৃত খৰচ সক্ৰিয় দিশনিৰ্দেশিত যোৰৰ সৈতে বৃদ্ধি পায়। নিষ্ক্ৰিয় কোৰ-যোৰে নতুনকৈ ছ'ট বণ্টন নকৰে, আৰু কেশ-লাইন কনটেছন সৃষ্টি নকৰে।

স্লিপ-এজৰ নক্সা দু পক্ষৰ খৰচৰ অসমতাই লক্ষ্য কৰি কৰা। প্ৰ'ডিউছাৰে প্ৰতিটো বাৰ্তাত মাত্ৰ এবাৰ `light_barrier` আৰু এবাৰ অৱস্থা পঢ়ণ কৰে, `CORE_RUNNING` বা `CORE_NOTIFIED` নিশ্চিষ্টত সিস্টেম কল ট্ৰিগাৰ নহয়; কনচিউমাৰে প্ৰতি হেংত মাত্ৰ এবাৰ `heavy_barrier` কৰে, আৰু স্লিপ-স্টেটত প্ৰৱেশৰ পিছত কিউ পুনঃপৰীক্ষাই ল'ষ্ট ৱেকআপ উইন্ড' বন্ধ কৰে। কেৱল `CORE_SLEEPING` ৰ পৰা `CORE_PENDING` ক্লেইম কৰা প্ৰ'ডিউছাৰেহে ব্যাকএণ্ড ৱেকআপ কল কৰে, ব্যাকএণ্ড গ্ৰহণ কৰাতকৈ `CORE_NOTIFIED` প্ৰকাশ কৰে; ব্যৰ্থ হ'লে `CORE_SLEEPING`-ত ঘূৰাই দিয়ে, পৰৱৰ্তী প্ৰ'ডিউছাৰৰ ন'টিফিকেচনে এই ৱেকআপ পুনৰ আৰম্ভ কৰে। `CORE_PENDING`-ত পকা প্ৰ'ডিউছাৰে প্ৰকৃততে সম্পূৰ্ণ নহা লৈ অপেক্যা কৰে, সেয়ে "ক্লেইম হৈছে কিন্তু কতিপৰেও পাবাৰ নোৱাৰিছিল" বুলি গণি ন'টিফাইড বুলি ধৰা এজ নহয়। গেট প্ৰতি কোৰত স্বতন্ত্ৰকৈ কেশ-লাইন পূৰণ কৰে, এটা প্ৰ'ডিউছাৰৰ ন'টিফিকেচনে আটমাজিক কোৰৰ স্লিপ-অৱস্থা অবৈধ কৰি নহে।

Socket placement-ত two-choice random selection ব্যৱহাৰ কৰা হয়: প্ৰতিটোবাৰত কেৱল দুটা core-ৰ relaxed count পঢ়ি তাতৈ কম-লগতাক বাছি লয়, global lockৰ প্ৰয়োজন নাই, আৰু সকলো core-ৰ atomic snapshotৰ প্ৰয়োজন নাই। `CoreLoadTable`-ৰ counter-বোৰ স্বতন্ত্ৰ, selection result কেৱল placement hint, synchronization point নহয়; আচল correctness `OwnedConnGuard`-ই নিশ্চুত কৰে, ring পূৰ্ণ, cancel, আৰু close-ত envelope drop-ৰে প্ৰতিটোবাৰত এক exact rollback হয়। Selector state port-ৰ সৈতে local core-ত থাকে, `PowerOfTwo` আৰু `RoundRobin` constant time, `LeastLoaded` linear scan।
