[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio کے رن ٹائم کی کراس-کور کمیونیکیشن لیول، جو شیئرڈ میموری ملٹی کور اور تھریڈ-بائنڈڈ رن ٹائم کے لیے ڈیزائن کی گئی ہے۔ یہ ہر جوڑے کورز کے درمیان ایک ڈائریکٹڈ سنگل پروڈیوسر سنگل کونسمر چینل برقرار رکھتی ہے، ہر کور کے لیے ایک ان باکس برقرار رکھتی ہے جس میں بیرونی پروڈیوسر متوازی لکھ سکتے ہیں، اور تین-حالتی سلیپ ایج کے ذریعے کراس-کور ویک کا ہم آہنگی کرتی ہے۔

چینلز اور ان باکسز کے اوپر دو سبسسٹم فراہم کرتا ہے: `SockDispatcher` لسننگ سائیڈ پر وصول کردہ نان-بائنڈڈ سوکٹس کو لوڈ کے مطابق مختلف کورز پر تقسیم کرتا ہے؛ `SpawnHub` ہر کور کے لیے ان باکس بناتا ہے اور worker اور client میں تقسیم کرتا ہے، `SpawnClient::spawn_on` کوئی `!Send` فیوچر کسی مقررہ کور پر بھیجتا ہے۔ دونوں راستے صرف مالکیہ منتقل کرتے ہیں، ٹاسک کی حالت شیئر نہیں کرتے۔

## بنیادی خصوصیات

- سستِ تخصیص والی ڈائریکٹڈ SPSC میٹرکس: `MeshSpscMatrix::new(core_cnt, ring_cap)` صرف `core_cnt²` `CachePad<LazySpscRing<T>>` ہیڈرز مختص کرتا ہے، سلاٹ اریے پہلی لکھائی پر ہی مختص ہوتے ہیں۔ غیر کام کرنے والے ڈائریکٹڈ جوڑے اور غیر استعمال شدہ ڈائاگونلز کوئی سلاٹ میموری نہیں لیتے۔ `CachePad` x86_64 اور aarch64 پر 128 بائٹ الائنمنٹ پر رکھتا ہے، قریبی ڈائریکٹڈ جوڑے آپس میں کششِ کیش لائن نہیں لیتے۔ میٹرکس `!Sync` ہے، `split` ہر کور کے لیے منفرد `CoreEndpoint` اخراج کرتا ہے؛ اینڈ پوائنٹ `Send` ہے مگر `!Sync` نہیں، یہ یقینی بناتا ہے کہ ہر رینگ میں صرف ایک پروڈیوسر تھریڈ اور ایک کونسمر تھریڈ ہے۔
- انٹروسیو MPSC ان باکس: `MpscInbox<T>` ہر ویلیو کے لیے ایک `#[repr(C)]` envolop مختص کرتا ہے، لنکڈ نوڈ فیلڈ صفر پر ہوتا ہے، اس لیے ایک ان-کوئ پر صرف ایک باکسڈ الائمنٹ اور ایک ویٹ-فری `swap` ہوتی ہے۔ ان-کوئ پہلے پینڈنگ کاؤنٹ بڑھاتا ہے پھر لنک اشاعت کرتا ہے، سلیپ ایج کی ری-چیک لنک ہونے والے عناصر سے غلطی نہیں کرتی؛ کونسمن سائیڈ کی `try_pop` جب `PopRes::Busy` ملے تو باکی آف استعمال کرتی ہے، اسپن نہیں کرتی۔ پروڈیوسر `MpscPush<'_, T>` کے ذریعے لکھتا ہے، ان باکس خود `!Sync` رہتا ہے، سنگل کونسمر کی پابندی قائم رہتی ہے۔
- تین-حالتی سلیپ ایج ویک: `CoreWakeGate<R>` `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_NOTIFIED` تین حالتوں سے دونوں طرف کا ہم آہنگی کرتا ہے۔ پروڈیوسر پہلے پیغام اشاعت کرتا ہے، `light_barrier` کے بعد حالت پڑھتا ہے؛ صرف `CORE_SLEEPING -> CORE_NOTIFIED` یہ تنگ ایج ہے جو `RemoteWake` کو کورنل میں بلانے کا باعث بنتی ہے۔ کونسمر `prepare_sleep` پہلے سلیپ حالت میں داخل ہوتا ہے، `heavy_barrier` چلاتا ہے، پھر کوئ پر ری-چیک کرتا ہے، صرف تب جب حقیقی طور پر کوئی ورک نہ ہو تو سسپینڈ کرنے کی اجازت دیتا ہے؛ سسپینڈ واپس آ کر `finish_sleep` کالتا ہے۔ `WakeMatrix<R>` ہر کور کے لیے ایک الگ کیش لائن الائنڈ گیت رکھتا ہے، `new` سے الگ سے حالت بنائی جا سکتی ہے، یا `new_with_state` سے ایکسیوٹر کا `CoreState` شیئر کیا جا سکتا ہے۔
- دورانیہ `!Send` فیوچر کی ایکسیکوشن: `SpawnClient::spawn_on` کی پابندی `F: AsyncFnOnce() -> T + Send + 'static` اور `T: Send + 'static` ہے، کلاژر ماحول اور آؤٹ پٹ کو کراس تھریڈ چاہیے، کلاژر جس کور میں بنایا گیا ہے وہاں فیوچر `!Send` ہو سکتا ہے، `Rc`، `Cell`، `RefCell` رکھ سکتا ہے۔ ٹارگٹ کور جب تھریڈ `CoreContext` میں داخل ہو تو کلاژر چلاتا ہے، اور `try_spawn_local` سے فیوچر شیڈول کرتا ہے؛ پینک کو پکڑ کر `MeshError::TaskPanicked` میں تبدیل کیا جاتا ہے۔ نتیجہ `RemoteJoinHandle<T>` کے ذریعے واپس آتا ہے، یہ ہینڈل سنگل ویلیو ایٹومک سلاٹ پر مبنی ہے، اصل کور، تیسرے کور یا بیرونی ایکسیوٹر میں انتظار کیا جا سکتا ہے؛ ہینڈل چھوڑنا صرف انتظار ختم کرتا ہے، ٹاسک کینسل نہیں کرتا۔
- سوکٹ ڈسپاچ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` کورز کی تعداد، رینگ کی گنجائش، ویک میٹرکس اور سیلکشن پالیسی کو مقرر کرتا ہے، `split` ہر کور کے لیے ایک `SockCorePort`، شیئرڈ `Arc<CoreLoadTable>` اور `Arc<WakeMatrix<R>>` دیتا ہے۔ `CoreLoadTable` ہر کور کے لیے ایک کیش لائن الائنڈ `AtomicU32` رکھتا ہے؛ `SelectPolicy::PowerOfTwo` صرف دو ریلاکسڈ ریڈز کرتا ہے اور مستقل وقت میں ٹارگٹ چنتا ہے، `RoundRobin` پورٹ کے پرائیویٹ کرسر استعمال کرتا ہے، `LeastLoaded` لینیئر اسکین کرتا ہے۔ ہر ڈسپاچ میں پہلے `OwnedConnGuard::acquire` ٹارگٹ لوڈ سلاٹ کو مختص کرتا ہے، رینگ پوری، کینسلیشن یا کلوز پر envolop کی اےکرےشن کے ساتھ خودکار رول بیک ہوتا ہے۔ ٹارگٹ کور `try_recv_from` یا `drain_inbox` کے ذریعے `AdoptedSock<S>` حاصل کرتا ہے، سوکٹ کی بقائ کی مدت میں لوڈ کاؤنٹ برقرار رہتا ہے، گارڈ ریلیز کرنے پر اس کور کا کاؤنٹ ایک گھٹا جاتا ہے، کوئی اور کنکشن نہ ہو تو صفر ہو جاتا ہے۔

## ماڈول کا ڈھانچہ

- `src/lib.rs`: ماڈول کے اعلان، کریٹ روٹ کی ری ایکسپورٹ، کریٹ لیول کی دستاویزی اور گلوبل لئنٹ پابندیاں۔
- `src/error.rs`: `MeshError` کی مختلف فیل برانچز اور `Result<T>` کا آل گیز۔
- `src/spsc.rs`: `MeshSpscMatrix` اور ہر کور کے اینڈ پوائنٹ `CoreEndpoint`۔
- `src/mpsc.rs`: `MpscInbox` اور پروڈیوسر ہینڈل `MpscPush`۔
- `src/wake.rs`: `CoreWakeGate` کی تین-حالتی ایج اور `WakeMatrix`۔
- `src/spawn.rs`: `SpawnHub`، `SpawnClient`، `SpawnWorker`، `RemoteJoinHandle` اور سنگل ویلیو رٹرن سلاٹ۔
- `src/dispatch.rs`: `SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` اور `SelectPolicy`۔
- `examples/spawn_dispatch.rs`: دورانیہ `!Send` فیوچر کی ایکسیکوشن اور کور-بے-کور سوکٹ ڈسپاچ کی مکمل ڈیمو۔

## استعمال کے نمونے

مندرجہ ذیل مکمل چلنے والا نمونہ `examples/spawn_dispatch.rs` سے مطابقت رکھتا ہے:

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

## ڈیزائن کا پس منظر

کراس-کور کمیونیکیشن کے دو عام طریقے ہیں: ایک گلوبل کوئ شیئر کرنا، یا ہر جوڑے کورز کے لیے الگ چینل بنانا۔ شیئرڈ کوئ کو گلوبل سنکرائنزمز کی ضرورت ہوتی ہے، کورز جتنے زیادہ اتنی زیادہ کشش؛ الگ چینلز کشش کو ایک جوڑے کورز تک محدود کرتے ہیں، مگر `core_cnt²` رینگز کے سلاٹ میموری حقیقی کمیونیکیشن سے کہیں بڑی ہو سکتی ہے۔ `hio_mesh` الگ چینلز کی لوکس فرائی خصوصیت برقرار رکھتے ہوئے سلاٹ کی تخصیص پہلی لکھائی تک مؤخر کر دیتا ہے: فکسڈ کھپت صرف `core_cnt²` رینگ ہیڈرز اور `core_cnt` ویک گیتز ہیں، حقیقی کھپت فعال ڈائریکٹڈ جوڑوں کے ساتھ بڑھتی ہے۔ غیر فعال کور جوڑے نہ تو سلاٹ مختص کرتے ہیں اور نہ کیش لائن کشش پیدا کرتے ہیں۔

سلیپ ایج کا ڈیزائن دونوں طرف کی غیر متوازن کھپت کے لیے ہے۔ پروڈیوسر ہر پیغام پر صرف ایک `light_barrier` اور ایک ریڈ کرتا ہے، چل رہے یا اطلاع یافتہ ٹارگٹ سیسٹم کال نہیں کالتے؛ کونسمر ہر سسپینڈ پر صرف ایک `heavy_barrier` چلاتا ہے، اور سلیپ حالت میں داخل ہونے کے بعد کوئ ری-چیک سے لوست ویک ونڈو بند کر دیتا ہے۔ صرف وہ پیغام جو حقیقی طور پر `CORE_SLEEPING -> CORE_NOTIFIED` پر آگے جائے وہ بیک اینڈ ویک کالتا ہے، اس لیے ہائی تھروپٹ پاتھ صارف سطح پر رہتا ہے، اور غیر فعال پاتھ ہی کورنل کی کھپت بھگتا ہے۔ گیت ہر کور کے لیے الگ کیش لائن پر بھرے جاتے ہیں، ایک پروڈیوسر کی اطلاع قریبی کورز کی سلیپ حالت کو غیر فعال نہیں کرتی۔

سوکٹ پلسمینٹ دوسرے درجے کی بے ترتیب سیلکشن استعمال کرتا ہے: ہر بار صرف دو کورز کے ریلاکسڈ کاؤنٹس پڑھے جاتے ہیں اور ہلکا والا چنتا جاتا ہے، نہ گلوبل لاک کی ضرورت ہے اور نہ تمام کورز کا ایٹومک اسناپ شاٹ۔ `CoreLoadTable` کے کاؤنٹرز الگ الگ ہیں، سیلکشن کا نتیجہ صرف پلسمینٹ کی ہدایت ہے سنکرائنزمز پوائنٹ نہیں؛ حقیقی درستگی `OwnedConnGuard` یقینی بناتا ہے، رینگ پوری، کینسلیشن اور کلوز envolop کی اےکرےشن پر درست طریقے سے ایک مختص رول بیک کرتے ہیں۔ سیلیکٹر کی حالت پورٹ کے ساتھ اسی کور پر رہتی ہے، `PowerOfTwo` اور `RoundRobin` مستقل وقت میں ہیں، `LeastLoaded` لینیئر اسکین ہے۔
