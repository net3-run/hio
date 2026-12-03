# hio_mesh

hio রাউন্টটাইমের ক্রস-কোর কমিউনিকেশন লেয়ার, শেয়ার্ড মেমোরি মাল্টি-কোর ও থ্রেড-বাউন্ডেড রাউন্টটাইমের জন্য। এটি প্রতিটি কোর-জোড়ের জন্য একটি ডাইরেক্টেড সিঙ্গেল-প্রোড্যুসার সিঙ্গেল-কনজিউমার চ্যানেল রক্ষা করে, প্রতিটি কোরের জন্য একটি ইনবক্স রক্ষা করে যাতে বহিঃপ্রোড্যুসাররা সমান্তরালে লিখতে পারে, এবং স্লিপ এজ দিয়ে ক্রস-কোর ওয়েকআপ সমন্বয় করে।

চ্যানেল ও ইনবক্সের উপরে তিনটি সাব-সিস্টেম প্রদান করে: `SockDispatcher` লিস্নিং সাইডে প্রাপ্ত আনবাউন্ডেড সকেটকে লোড অনুসারে বিভিন্ন কোরে বিতরণ করে; `SpawnHub` কোর অনুসারে ইনবক্স তৈরি করে এবং worker ও client-এ বিভাজন করে, `SpawnClient::spawn_on` `!Send` future-কে নির্দিষ্ট কোরে প্রেরণ করে নির্বাহের জন্য; `Sharded<T>` প্রতিটি কোরের জন্য নিবেদিত থ্রেডে একটি `!Send` সার্ভিস ইনস্ট্যান্স ধারণ করে এবং ক্রস-কোর ইনভোকেশন এন্ট্রি প্রদান করে। এই পথগুলি শুধুমাত্র মালিকানা হস্তান্তর করে, টাস্ক স্টেট শেয়ার করে না।

## মূল বৈশিষ্ট্য

- লেজি-অ্যালোকেটেড ডাইরেকটেড SPSC ম্যাট্রিক্স: `MeshSpscMatrix::new(core_cnt, ring_cap)` শুধুমাত্র `core_cnt²` টি `CachePad<LazySpscRing<T>>` হেডার অ্যালোকেট করে, স্লট অ্যারে প্রথম রাইটের সময়ই অ্যালোকেট হয়। যোগাযোগহীন ডাইরেকটেড জু ও অব্যবহৃত ডায়াগোনাল স্লট মেমোরি দখল করে না। `CachePad` x86_64 ও aarch64-এ ১২৮ বাইট অ্যালাইনমেন্ট অনুসরণ করে, পাশাপাশি ডাইরেকটেড জু একে অপরের ক্যাশ লাইনে প্রতিযোগিতা করে না। ম্যাট্রিক্সটি `!Sync`, `split` কোর-ভিত্তিক ইউনিক `CoreEndpoint` খুব করে; এন্ডপয়েন্ট `Send` কিন্তু `!Sync`, যা প্রতিটি রিংয়ে একটিমাত্র প্রোডিউসার থ্রেড ও একটিমাত্র কনজিউমার থ্রেড নিশ্চিত করে।
- সেগমেন্টেড বক্সলেস MPSC ইনবক্স: `MpscInbox<T>` সরাসরি `hio_queue::MpscSeg<T>` দিয়ে মান সংরক্ষণ করে, প্রথম এনকিউয়ের আগে কোনো বরাদ্দ হয় না, স্থির ট্র্যাফিক ৬৪ স্লট ব্লকে পুনর্ব্যবহৃত হয় এবং দুটি রিজার্ভ ব্লক রাখা থাকে, আর প্রতিটি মেসেজের জন্য বক্সিং করা হয় না। এনকিউয়ে প্রথমে `pending_cnt.fetch_add(1, Release)` চলে তারপর মান লেখা হয়, স্লিপ এজের রি-চেক প্রকাশিত এলিমেন্ট মিস করবে না; `try_pop` বের করার পর `fetch_sub(1, AcqRel)`, প্লেসহোল্ড করা কিন্তু প্রকাশিত নয় এমন এলিমেন্ট পেলে ব্যাকঅফ করে স্পিন করে না, `trim_spare` দিয়ে রিজার্ভ ব্লক ফেরানো যায়। প্রোড্যুসার `MpscPush<'_, T>` দিয়ে লেখে, ইনবক্স নিজে `!Sync` থেকে যায়, সিঙ্গেল-কনজিউমার সংকুলন বজায় থাকে।
- স্লিপ এজ ওয়েকআপ: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` — এই চারটি স্টেট দিয়ে উভয় পক্ষ সমন্বয় করে, স্টেট মেশিন `hio_queue::SleepGate` পুনর্ব্যবহার করে, এক্সিকিউটর ও অন্যান্য hio কম্পোনেন্টের সাথে একই Dekker এজ বন্ধ করে। প্রোড্যুসার প্রথমে মেসেজ প্রকাশ করে, `light_barrier` চালানোর পর স্টেট পড়ে; শুধুমাত্র `CORE_SLEEPING -> CORE_PENDING` এই সংকীর্ণ এজ `RemoteWake` কল করে কার্নেলে প্রবেশ করে, ব্যাকএন্ড গ্রহণের পর `CORE_NOTIFIED` সেট করে। `CORE_PENDING`-এ ধাক্কা খাওয়া প্রোড্যুসার এই ক্লেইম সেটল হওয়া পর্যন্ত অপেক্ষা করে, ডেলিভার হওয়া ক্লেইমকে নোটিফাইড হিসেবে ধরে না নেয়; ওয়েকআপ ব্যর্থ হলে এজটি `CORE_SLEEPING`-এ ফিরিয়ে দেয়, পরবর্তী প্রোড্যুসার (অথবা কলারের রিট্রাই) আবার ওয়েকআপ শুরু করবে। কনজিউমার `prepare_sleep` প্রথমে স্লিপ স্টেটে প্রবেশ করে (এই অপারেশনটি নিজেই প্রসেস-ওয়াইড রাইট বাফার ফ্লাশ করে), তারপর কিউতে রি-চেক করে, সত্যিই কোনো কাজ না থাকলে তবেই সাস্পেন্ড অনুমোদিত; সাস্পেন্ড থেকে ফিরে `finish_sleep` কল করে। `WakeMatrix<R>` প্রতিটি কোরের জন্য একটি স্বাধীন ক্যাশ-লাইন অ্যালাইনড গেট সংরক্ষণ করে, `new` দিয়ে স্বাধীন স্টেট তৈরি করা যায়, `new_with_state` দিয়ে এক্সিকিউটরের `CoreState` শেয়ার করা যায়।
- রিমোট এক্সিকিউশনে `!Send` future: `SpawnClient::spawn_on`-এর সংকুলন হলো `F: AsyncFnOnce() -> T + Send + 'static` ও `T: Send + 'static`, ক্লোজার পরিবেশ ও আউটপুটের জন্য ক্রস-থ্রেড প্রয়োজন, লক্ষ্য কোরে ক্লোজার দ্বারা নির্মিত future `!Send` হতে পারে, `Rc`, `Cell`, `RefCell` ধারণ করতে পারে। লক্ষ্য কোর থ্রেড `CoreContext`-এ প্রবেশের পর ক্লোজার এক্সিকিউট করে এবং `try_spawn_local` দিয়ে future স্কেজুল করে; panic ধরা পড়ে এবং `MeshError::TaskPanicked`-এ রূপান্তরিত হয়। ফলাফল `RemoteJoinHandle<T>`-এর মাধ্যমে ফেরত দেওয়া হয়, এই হ্যান্ডেল `hio_queue::Oneshot` লকলেস সিঙ্গেল-ভ্যালু চ্যানেলের উপর ভিত্তি করে, লক্ষ্য কোর ফলাফল প্রকাশ করার সময় কোনো লক হয় না, মূল কোরে, তৃতীয় কোরে বা বাইরের এক্সিকিউটরে অপেক্ষা করা যায়; হ্যান্ডেল ড্রপ করলে শুধুমাত্র অপেক্ষা শেষ হয়, টাস্ক বাতিল হয় না।
- সিমেট্রিক শার্ডেড কনটেইনার: `Sharded<T>` প্রতিটি কোরের জন্য নিবেদিত থ্রেডে একটি `!Send` সার্ভিস ইনস্ট্যান্স তৈরি করে, `invoke_on` / `invoke_on_all` / `map_reduce` ক্রস-কোর কল করে এবং ফলাফল সম্মিলিত করে, `stop` প্রথমে টাস্ক ড্রেন করে তারপর ধাপে ধাপে রিকোভার করে। `invoke_on` শুধু একবার ওয়েকআপ পাঠায়: টাস্ক কিউতে এনকিউয়ের পর শার্ডের নিজের রুট ওয়াকয়ার লক্ষ্য Future চিহ্নিত করে এবং লুপকে জাগ্রত করে; শার্ড লুপ ও স্টপ সিগন্যাল একই লকলেস ওয়েকআপ স্লট ভাগ করে, পুরনো ওয়াকয়ার প্রতিস্থাপনের সময় শুধু পুরনো বক্সটি রিটায়ার্ড লিঙ্কেড লিস্টে ঝুলিয়ে দেওয়া হয়, স্লট ডেসট্রাক্ট হওয়া পর্যন্ত মুক্ত হয় না। `start_with_arg` কোর-প্রতি প্যারামিটার গ্রহণ করে, `start_with_enter` ড্রাইভার স্থাপনের পর একটি এন্টার গার্ড ইনস্টল করে যা কর্মরত থ্রেডের সাথে অবসর পর্যন্ত টিকে থাকে, `init` ও সব কল কভার করে; `start_with_enter_tick` শার্ডেড এক্সিকিউটরকে কলার রাউন্টটাইমের টাইমার টিক ব্যবহার করতে দেয়।
- সকেট ডিসপ্যাচ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` কোর সংখ্যা, রিং ক্যাপাসিটি, ওয়েক ম্যাট্রিক্স ও সিলেকশন পলিসি নির্ধারণ করে, `split` প্রতিটি কোরের জন্য একটি `SockCorePort`, শেয়ারড `Arc<CoreLoadTable>` ও `Arc<WakeMatrix<R>>` প্রদান করে। `CoreLoadTable`-এ প্রতিটি কোরের জন্য একটি ক্যাশ-লাইন অ্যালাইনড `AtomicU32`; `SelectPolicy::PowerOfTwo` মাত্র দুটি রিল্যাক্সড রিড করে এবং কনস্ট্যান্ট সময়ে লক্ষ্য নির্বাচন করে, `RoundRobin` পোর্ট-প্রাইভেট কার্সর ব্যবহার করে, `LeastLoaded` লিনিয়ার স্ক্যান করে; র‍্যান্ডম সোর্স `fastrand::Rng`, সিড কলার প্রদান করে। প্রতিটি ডিসপ্যাচে প্রথমে `OwnedConnGuard::acquire` লক্ষ্য লোড স্লট দখল করে, রিং পূর্ণ, ক্যানসেল বা ক্লোজড হলে এনভেলপ ডেসট্রাকশনের সাথে স্বয়ংক্রিয় রোলব্যাক হয়। লক্ষ্য কোর `try_recv_from` বা `drain_inbox` দিয়ে `AdoptedSock<S>` পায়, সকেট সক্রিয় থাকাকালীন লোড কাউন্ট বজায় থাকে, গার্ড মুক্ত হলে সেই কোরের কাউন্ট এক কমানো হয়, অন্য কোনো কানেকশন না থাকলে শূন্যে যায়।

## ফাইল লেআউট

- `src/lib.rs`: মডিউল ডিক্লারেশন, crate রুট রি-এক্সপোর্ট, crate-লেভেল ডকুমেন্টেশন ও গ্লোবাল লিন্ট সীমাবদ্ধতা।
- `src/error.rs`: `MeshError`-এর বিভিন্ন ফেইল ব্রাঞ্চ ও `Result<T>` অ্যালিয়েস।
- `src/spsc.rs`: `MeshSpscMatrix` ও কোর-ভিত্তিক এন্ডপয়েন্ট `CoreEndpoint`।
- `src/mpsc.rs`: `MpscInbox` ও প্রোডিউসার হ্যান্ডেল `MpscPush`।
- `src/wake.rs`: `CoreWakeGate` চার-স্টেট এজ ও `WakeMatrix`।
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` এবং `hio_queue::Oneshot`-ভিত্তিক `RemoteJoinHandle`।
- `src/sharded.rs`: `Sharded<T>` সিমেট্রিক শার্ডেড কনটেইনার, টু-ফেজ স্টার্টআপ ও এন্টার গার্ড লাইফসাইকেল।
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ও `SelectPolicy`।
- `examples/spawn_dispatch.rs`: রিমোট `!Send` future চালা ও কোর-ভিত্তিক সকেট ডিসপ্যাচের সম্পূর্ণ ডেমো।

## ব্যবহার ও ইন্টারফেস

নিম্নলিখিত সম্পূর্ণ চলনযোগ্য উদাহরণটি `examples/spawn_dispatch.rs`-এর সাথে সংগতিপূর্ণ:

```rust
//! কর্মরত কোরে `!Send` future চালায় এবং মেশের কোরগুলোর মধ্যে সকেট ডিসপ্যাচ করে।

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

/// রিমোট-স্পোর্ন করা কর্মকোর গ্রহণ করে।
const SPAWN_CORE: usize = 0;

/// ডিসপ্যাচারে দেওয়া সকেট সংখ্যা।
const CONN_CNT: usize = 16;

/// ডিসপ্যাচার কভার করা কোর সংখ্যা।
const CORE_CNT: usize = 3;

/// রিং ক্যাপাসিটি: প্রতিটি ডিসপ্যাচ করা সকেট ধরতে পারে, কিউ পূর্ণ হয়ে রোলব্যাক হবে না।
const RING_CAP: usize = CONN_CNT;

/// প্রতি রাউন্ডে কর্মরত থ্রেড প্রক্রিয়াজাতকৃত জব ও টাস্ক বাজেট।
const BUDGET: usize = 32;

/// লিনিয়ার সকেট সিমুলেশন: `Copy` নয়, তাই ডিসপ্যাচের সময় সত্যিকারের ডেসক্রিপ্টরের মতো মুভ হয়।
struct MockUnboundSock {
  /// ফাইল ডেসক্রিপ্টরের পরিবর্তে ইউনিক আইডি।
  fd_id: usize,
}

/// সকেট আইডি থেকে পাওয়া ডিটারমিনিস্টিক পিয়ার অ্যাড্রেস।
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// আনবাউন্ডেড চ্যানেল-সমর্থিত ওয়াক হ্যান্ডেল।
///
/// স্লিপ রি-চেক ও সাস্পেন্ডের মাঝে পাঠানো ওয়েক কিউতে বাকি থাকে, তাই
/// কর্মরত থ্রেড ইতিমধ্যে ঘটে যাওয়া নোটিফিকেশনে ব্লক হবে না।
#[derive(Clone)]
struct ParkWake {
  /// সাস্পেন্ড করা কর্মরত থ্রেডকে জাগ্রত করে।
  tx: Sender<()>,
}

impl ParkWake {
  /// কর্মরত থ্রেড ধন্য রিসিভার ও সংশ্লিষ্ট হ্যান্ডেল তৈরি করে।
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// কখনও সাস্পেন্ড না করা কোরের জন্য হ্যান্ডেল তৈরি করে।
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

/// অপেক্ষমাণ থ্রেড সাস্পেন্ড থেকে মুক্ত করার লোকাল টাস্ক ওয়াকয়ার।
struct ThreadWake {
  /// `block_on`-এ ব্লক করা থ্রেড।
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

/// কলার থ্রেডে `fut` পূর্ণাঙ্গ করা পর্যন্ত ড্রাইভ করে।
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

/// একটি কোরের জন্য স্পোর্ন করা জব ও লোকাল টাস্ক ড্রেন করে, `stop` সেট হওয়া পর্যন্ত।
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` প্রথমে কিউ করা জব চালায়, তারপর স্লিপ গেটের ফুল ব্যারিয়ারের নিচে
    // ইনবক্স ও লোকাল কিউতে রি-চেক করে, তারপর তবেই সাস্পেন্ড অনুমোদিত।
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

/// `SPAWN_CORE`-এ `!Send` future চালায় এবং ফলাফলের অপেক্ষা করে।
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
    // দুটি `Rc<Cell>` লোকাল ভ্যারিয়েবল এই future-কে `!Send` করে; উভয়ই শুধু
    // কর্মরত কোরে তৈরি ও ব্যবহৃত হয়, কখনও কলার থ্রেডে নয়।
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // সাস্পেন্ড করা কর্মরত থ্রেড মুক্ত করে, যাতে লুপ স্টপ ফ্ল্যাগ দেখতে পায়।
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// পওয়ার-অফ-টু র‍্যান্ডম সিলেকশনে সিমুলেটেড সকেট ডিসপ্যাচ করে এবং লোড রিলিজ যাচাই করে।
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

  // কোর 0 এক্সিউপ্টার হিসেবে কাজ করে: প্রতিটি সকেট পওয়ার-অফ-টু
  // পলিসিতে নির্বাচিত, এবং লক্ষ্য কোরের ডাইরেক্টেড রিং দিয়ে মুভ হয়।
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // প্রতিটি পোর্ট নিজের কোরের উদ্দেশ্যে পাঠানো সকেট ড্রেন করে।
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

  // গ্রহণ করা সকেট ড্রপ করলে সব গার্ড মুক্ত হয় এবং লোড টেবিল শূন্যে যায়।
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

ক্রস-কোর কমিউনিকেশনে দুটি সাধারণ পদ্ধতি আছে: একটি গ্লোবাল কিউ শেয়ার করা, অথবা প্রতিটি কোর-জোড়ের জন্য স্বাধীন চ্যানেল তৈরি করা। শেয়ার্ড কিউর জন্য গ্লোবাল সিংক্রোনাইজেশন প্রয়োজন, কোর যত বেশি তত বেশি কনটেসন; স্বাধীন চ্যানেল কনটেসন একটি কোর-জোড়ের মধ্যে সীমাবদ্ধ করে, কিন্তু `core_cnt²` রিং-এর স্লট মেমরি প্রকৃত কমিউনিকেশন ভলিউমের চেয়ে অনেক বেশি হতে পারে। `hio_mesh` স্বাধীন চ্যানেলের লকলেস প্রকৃতি ধরে রাখে, একই সাথে স্লট বরাদ্দ প্রথম রাইট পর্যন্ত বিলম্ব করে: ফিক্সড কস্ট শুধু `core_cnt²` রিং হেড ও `core_cnt` ওয়েক গেট, প্রকৃত কস্ট সক্রিয় ডাইরেক্টেড জোড়ের সাথে বাড়ে। আইডল কোর-জোড় স্লট বরাদ্দ করে না এবং ক্যাশ-লাইন কনটেসন তৈরি করে না।

স্লিপ এজ নকশাটি উভয় পক্ষের কস্টের অসমতা লক্ষ্য করে। প্রোড্যুসার প্রতিটি মেসেজে মাত্র একটি `light_barrier` এবং একটি স্টেট রিড চালায়, `CORE_RUNNING` বা `CORE_NOTIFIED` লক্ষ্যে সিস্টেম কল ট্রিগার হয় না; কনজিউমার প্রতিটি সাস্পেন্ডে মাত্র একটি `heavy_barrier` চালায়, এবং স্লিপ স্টেটে প্রবেশের পর কিউ রি-চেক দিয়ে লস্ট ওয়েকআপ উইন্ডো বন্ধ করে। `CORE_SLEEPING` থেকে `CORE_PENDING`-এ ক্লেইম করা প্রোড্যুসারটাই ব্যাকএন্ড ওয়েকআপ কল করে, ব্যাকএন্ড গ্রহণের পরেই `CORE_NOTIFIED` প্রকাশ হয়; ব্যর্থ হলে `CORE_SLEEPING`-এ ফিরে যায়, পরবর্তী প্রোড্যুসারের নোটিফিকেশন আবার ওয়েকআপ শুরু করবে। `CORE_PENDING` ইন-ফ্লাইট ক্লেইমে ধাক্কা খাওয়া প্রোড্যুসার সেটল হওয়া পর্যন্ত অপেক্ষা করে তারপর সিদ্ধান্ত নেয়, তাই "ক্লেইম করা কিন্তু কখনও ডেলিভার হয়নি" এমন এজ নোটিফাইড হিসেবে ধরা হয় না। গেট কোর অনুযায়ী স্বাধীনভাবে ক্যাশ লাইন পূর্ণ করে, একটি প্রোড্যুসারের নোটিফিকেশন পাশের কোরের স্লিপ স্টেটকে ইনভ্যালিডেট করে না।

সকেট প্লেসমেন্টে সেকেন্ডারি র্যান্ডম সিলেকশন ব্যবহার করা হয়: প্রতিবার দুটি কোরের রিলাক্সড কাউন্ট পড়া হয় এবং হালকাটি বেছে নেওয়া হয়, গ্লোবাল লক প্রয়োজন হয় না, নাকি সকল কোরের অ্যাটমিক স্ন্যাপশটের প্রয়োজন হয়। `CoreLoadTable`-এর কাউন্টারগুলো স্বাধীনভাবে কাজ করে, সিলেকশন ফলাফল শুধুমাত্র প্লেসমেন্ট সাজেশন, সিংক পয়েন্ট নয়; প্রকৃত নির্ভরযোগ্যতা `OwnedConnGuard` নিশ্চিত করে, রিং ফুল, ক্যানসেলেশন ও ক্লোজার প্রতিটি এনভেলপ ডিসপোজিশনে একটি দখল সঠিকভাবে রোলব্যাক করে। সিলেক্টর স্টেট পোর্টের সাথে নিজ কোরে থাকে, `PowerOfTwo` ও `RoundRobin` ধ্রুবক সময়ে চলে, `LeastLoaded` লিনিয়ার স্ক্যান করে।
