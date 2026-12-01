# hio_mesh

hio رن ٹائم کا کراس کور کومونیکیشن لے، شیئرڈ میموری ملٹی کور اور تھریڈ بائنڈڈ رن ٹائم کے لیے۔ یہ ہر کور جوڑے کے لیے ایک ڈائریکٹڈ سنگل پروڈیوسر سنگل کنزیومر چینل برقرار رکھتا ہے، ہر کور کے لیے ایک ایسا ان باکس برقرار رکھتا ہے جس میں بیرونی پروڈیوسر متوازی لکھ سکتے ہیں، اور سلپ ایج کے ذریعے کراس کور واکنگ کی کوآرڈینیشن کرتا ہے۔

چینلز اور ان باکسز کے اوپر تین سبسٹم فراہم کرتا ہے: `SockDispatcher` لسننگ سائیڈ پر وصول شدہ اِن باؤنڈ سوکیٹس کو لوڈ کے حساب سے ہر کور پر تقسیم کرتا ہے؛ `SpawnHub` ہر کور کے لیے ان باکس بناتا ہے اور اسے worker اور client میں تقسیم کرتا ہے، `SpawnClient::spawn_on` `!Send` فیوچر کو مقررہ کور پر عمل کے لیے بھیجتا ہے؛ `Sharded<T>` ہر کور کو منسوخی تھریڈ پر `!Send` سروس کا ایک انسٹنس رکھنے کی سہولت دیتا ہے اور کراس کور کال کے لیے داخلہ فراہم کرتا ہے۔ یہ تمام راستے صرف ملکیت منتقل کرتے ہیں، ٹاسک کی حالت شیئر نہیں کرتے۔

## بنیادی خصوصیات

- سستِ تخصیص والی ڈائریکٹڈ SPSC میٹرکس: `MeshSpscMatrix::new(core_cnt, ring_cap)` صرف `core_cnt²` `CachePad<LazySpscRing<T>>` ہیڈرز مختص کرتا ہے، سلاٹ اریے پہلی لکھائی پر ہی مختص ہوتے ہیں۔ غیر کام کرنے والے ڈائریکٹڈ جوڑے اور غیر استعمال شدہ ڈائاگونلز کوئی سلاٹ میموری نہیں لیتے۔ `CachePad` x86_64 اور aarch64 پر 128 بائٹ الائنمنٹ پر رکھتا ہے، قریبی ڈائریکٹڈ جوڑے آپس میں کششِ کیش لائن نہیں لیتے۔ میٹرکس `!Sync` ہے، `split` ہر کور کے لیے منفرد `CoreEndpoint` اخراج کرتا ہے؛ اینڈ پوائنٹ `Send` ہے مگر `!Sync` نہیں، یہ یقینی بناتا ہے کہ ہر رینگ میں صرف ایک پروڈیوسر تھریڈ اور ایک کونسمر تھریڈ ہے۔
- سگمینٹڈ باکس لیس MPSC ان باکس: `MpscInbox<T>` ویلیوز براہِ راست `hio_queue::MpscSeg<T>` میں محفوظ کرتا ہے، پہلی ان کوئ سے پہلے کوئی ایلوکیشن نہیں ہوتی، مستحکم ٹریفک 64 سلاٹس کے بلاکس میں دوبارہ استعمال ہوتی ہے اور دو ری سیور بلاکس محفوظ رہتے ہیں، اب ہر پیغام کے لیے باکسنگ نہیں ہوتی۔ ان کوئ پہلے `pending_cnt.fetch_add(1, Release)` چلاتا ہے پھر ویلیو لکھتا ہے، سلپ ایج کی ری چیک پبلش ہو رہے عنصر کو نہیں چھوڑتی؛ `try_pop` نکالنے کے بعد `fetch_sub(1, AcqRel)` چلاتا ہے، اُس پلےس ہولڈڈ لیکن پبلش نہ شدہ عنصر پر پھنسنے پر بیک آف کرتا ہے نہ کہ اسپن کرتا ہے، `trim_spare` ری سیور بلاکس واپس کر سکتا ہے۔ پروڈیوسر `MpscPush<'_, T>` سے لکھتا ہے، ان باکس خود `!Sync` رہتا ہے، سنگل کنزیومر اسٹرینٹ سٹڈی قائم رہتی ہے۔
- سلپ ایج واکنگ: `CoreWakeGate<R>` `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_PENDING`، `CORE_NOTIFIED` چار اسٹیٹس سے دونوں اطراف کی کوآرڈینیشن کرتا ہے، اسٹیٹ مشین `hio_queue::SleepGate` کا دوبارہ استعمال کرتی ہے، ایکسیکیوٹر اور دیگر hio اجزاء کے ساتھ ایک ہی ڈیکر ایج کو بند کرتی ہے۔ پروڈیوسر پہلے پیغام پبلش کرتا ہے، `light_barrier` چلاتے پھر اسٹیٹ پڑھتا ہے؛ صرف `CORE_SLEEPING -> CORE_PENDING` یہ تنگ ایج ہی `RemoteWake` کو کورنل میں داخل کرنے کے لیے کال کرتا ہے، بیک اینڈ قبول کرنے کے بعد ہی `CORE_NOTIFIED` سیٹ ہوتی ہے۔ `CORE_PENDING` سے ٹکرائے پروڈیوسر اس کلیم کے حتمی ہونے کا انتظار کرتے ہیں، نا پہنچی ہوئی کلیم کو نوٹیفائیڈ سمجھتے نہیں ہیں؛ واکنگ ناکام ہونے پر ایج `CORE_SLEEPING` پر واپس کی جاتی ہے، اگلے پروڈیوسر (یا کالر کی ری ٹرائل) سے واکنگ دوبارہ شروع ہوگی۔ کنزیومر `prepare_sleep` پہلے سلپ اسٹیٹ میں داخل ہوتا ہے (یہ عمل خود بخود پوری پروسیس کا رائٹ بافر فلش کرتا ہے)، پھر کوئ کی ری چیک کرتا ہے، صرف واقعی کام نہ ملنے پر سیسپینڈ کی اجازت دیتا ہے؛ سیسپینڈ واپسی پر `finish_sleep` کال کرتا ہے۔ `WakeMatrix<R>` ہر کور کے لیے ایک الگ کیش لائن ایلائنڈ گیٹ محفوظ رکھتا ہے، `new` سے آزادانہ اسٹیٹ بنایا جا سکتا ہے، یا `new_with_state` سے ایکسیکیوٹر کا `CoreState` شیئر کیا جا سکتا ہے۔
- ریموٹ ایکسیکیوٹ `!Send` فیوچر: `SpawnClient::spawn_on` کی شرط `F: AsyncFnOnce() -> T + Send + 'static` اور `T: Send + 'static` ہے، کلوزر ماحول اور آؤٹ پٹ کو تھریڈ کراس کرنے کی ضرورت ہوتی ہے، کلوزر جو ٹارگیٹ کور پر بنتا ہے وہ `!Send` فیوچر ہو سکتا ہے، `Rc`، `Cell`، `RefCell` رکھ سکتا ہے۔ ٹارگیٹ کور جب تھریڈ `CoreContext` میں داخل ہو جائے تو کلوزر چلایا جاتا ہے، اور `try_spawn_local` سے فیوچر شیڈول کیا جاتا ہے؛ پینک کچھ کر کے `MeshError::TaskPanicked` میں تبدیل کیا جاتا ہے۔ نتیجہ `RemoteJoinHandle<T>` کے ذریعے واپس آتا ہے، یہ ہینڈل `hio_queue::Oneshot` پر مبنی لوک فری سنگل ویلیو چینل ہے، ٹارگیٹ کور نتیجہ پبلش کرتے وقت لاک نہیں لگاتا، اصل کور پر، تیسرے کور پر، یا بیرونی ایکسیکیوٹر میں انتظار کیا جا سکتا ہے؛ ہینڈل ختم کرنا صرف انتظار ختم کرتا ہے، ٹاسک کولڈ نہیں کرتا۔
- سمیٹریک شیڑڈ کنٹینر: `Sharded<T>` ہر کور کے لیے منسوخی تھریڈ پر `!Send` سروس کا ایک انسٹانس بناتا ہے، `invoke_on` / `invoke_on_all` / `map_reduce` کراس کور کالز کرتے ہیں اور نتائج جمع کرتے ہیں، `stop` پہلے ٹاسکس ختم کرتا ہے پھر ایک ایک کر کے ری سائیکل کرتا ہے۔ `invoke_on` صرف ایک بار واکنگ بھیجتا ہے: ٹاسک ان کوئ ہونے کے بعد شیڑ کا اپنا روٹ ویکر ٹارگیٹ فیوچر کو مارک کرنے اور لوپ کو جگانے کے لیے ہم وقت استعمال ہوتا ہے؛ شیڑ لوپ اور اسٹاپ سیگنل ایک ہی لوک فری واکنگ سلاٹ شیئر کرتے ہیں، پرانے ویکر کی جگہ نیا لگاتے وقت پرانا باکس صرف ریٹائرمنٹ لنک لسٹ پر لٹکا دیا جاتا ہے، سلاٹ ڈیسٹرکٹ ہونے پر ہی آزاد کیا جاتا ہے۔ `start_with_arg` ہر کور کے لیے پیرامیٹرز قبول کرتا ہے، `start_with_enter` ڈرائیور بننے کے بعد ورک تھریڈ کے ختم ہونے تک قائم رہنے والا اینٹر گارڈ انسٹال کرتا ہے، جو `init` اور تمام کالز کو کور کرتا ہے؛ `start_with_enter_tick` شیڑ ایکسیکیوٹر کو کالر کے رن ٹائم کے ٹائمر ٹک استعمال کرنے دیتا ہے۔
- سوکیٹ ڈسپچ: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` کور کا عدد، رنج کی صلاحیت، واکنگ میٹرکس اور انتخابی پالیسی فکس کرتا ہے، `split` ہر کور کو ایک `SockCorePort` دیتا ہے، شیئرڈ `Arc<CoreLoadTable>` اور `Arc<WakeMatrix<R>>`۔ `CoreLoadTable` ہر کور کے لیے ایک کیش لائن ایلائنڈ `AtomicU32` رکھتا ہے؛ `SelectPolicy::PowerOfTwo` صرف دو لگزر ریڈز کرتا ہے اور کونسٹنٹ ٹائم میں ٹارگیٹ چنتا ہے، `RoundRobin` پورٹ پرائیویٹ کرسیل استعمال کرتا ہے، `LeastLoaded` لینیئر اسکین چلتا ہے؛ ری اینڈم سورس `fastrand::Rng` ہے، سیڈ کالر دیتا ہے۔ ہر ڈسپچ میں پہلے `OwnedConnGuard::acquire` ٹارگیٹ لوڈ سلاٹ کو آکوپائی کرتا ہے، رنج بھرنے، کالنس یا بند کرنے پر اینو لپ ڈیسٹرکشن کے ساتھ آٹو رول بیک ہوتا ہے۔ ٹارگیٹ کور `try_recv_from` یا `drain_inbox` سے `AdoptedSock<S>` حاصل کرتا ہے، سوکیٹ کی بقا کے دوران لوڈ کاؤنٹ برقرار رہتا ہے، گارڈ چھوڑنے پر اس کور کا کاؤنٹ ایک کم ہوتا ہے، کوئی اور کنیکشن نہ ہو تو صفر پر آتا ہے۔

## فائل لی آؤٹ

- `src/lib.rs`: ماڈول کے اعلان، کریٹ روٹ کی ری ایکسپورٹ، کریٹ لیول کی دستاویزی اور گلوبل لئنٹ پابندیاں۔
- `src/error.rs`: `MeshError` کی مختلف فیل برانچز اور `Result<T>` کا آل گیز۔
- `src/spsc.rs`: `MeshSpscMatrix` اور ہر کور کے اینڈ پوائنٹ `CoreEndpoint`۔
- `src/mpsc.rs`: `MpscInbox` اور پروڈیوسر ہینڈل `MpscPush`۔
- `src/wake.rs`: `CoreWakeGate` چار اسٹیٹ ایجز اور `WakeMatrix`۔
- `src/spawn.rs`: `SpawnHub`، `SpawnClient`، `SpawnWorker` اور `hio_queue::Oneshot` پر مبنی `RemoteJoinHandle`۔
- `src/sharded.rs`: `Sharded<T>` سمیٹریک شیڑڈ کنٹینر، دو مرحلہ اسٹارٹ اپ اور اینٹر گارڈ لائف سائیکل۔
- `src/dispatch.rs`: `SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` اور `SelectPolicy`۔
- `examples/spawn_dispatch.rs`: دورانیہ `!Send` فیوچر کی ایکسیکوشن اور کور-بے-کور سوکٹ ڈسپاچ کی مکمل ڈیمو۔

## استعمال اور انٹرفیس

مندرجہ ذیل مکمل چلنے والا نمونہ `examples/spawn_dispatch.rs` سے مطابقت رکھتا ہے:

```rust
//! ورک کور پر `!Send` فیوچر چلائیں، اور میش کے کورز کے درمیان سوکیٹس تقسیم کریں۔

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

/// ریموٹ اسپاؤنڈڈ ورک کور کو وصول کریں۔
const SPAWN_CORE: usize = 0;

/// ڈسپچر کو دیے جانے والے سوکیٹس کی تعداد۔
const CONN_CNT: usize = 16;

/// ڈسپچر کے کورز کی تعداد۔
const CORE_CNT: usize = 3;

/// رنج کی صلاحیت: ہر تقسیم شدہ سوکیٹ ڈھل سکتا ہے، کوئ بھرنے پر رول بیک نہیں ہوگا۔
const RING_CAP: usize = CONN_CNT;

/// ہر راؤنڈ میں ورک تھریڈ کے سنبھالنے والے جابز اور ٹاسکس کا بجٹ۔
const BUDGET: usize = 32;

/// لینیئر سوکیٹ کی نمائندگی: غیر `Copy`، اس لیے تقسیم پر حقیقی ڈی اسکرپٹر کی طرح موومنٹ ہوتی ہے۔
struct MockUnboundSock {
  /// فائل ڈی اسکرپٹر کی جگہ انوکھا شناختی نمبر۔
  fd_id: usize,
}

/// سوکیٹ شناخت سے ماخوذ حتمی کونٹر پارٹی ایڈریس۔
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// ان باؤنڈ چینل پر مبنی واکنگ ہینڈل۔
///
/// سلپ ری چیک اور سیسپینڈ کے درمیان بھیجی گئی واکنگ کوئ میں رہ جاتی ہے، اس لیے
/// ورک تھریڈ پہلے سے ہونے والی نوٹیفیکیشن پر بلاک نہیں ہوگا۔
#[derive(Clone)]
struct ParkWake {
  /// سیسپینڈڈ ورک تھریڈ کو جگائیں۔
  tx: Sender<()>,
}

impl ParkWake {
  /// ورک تھریڈ کے ری سیور اینڈ اور متعلقہ ہینڈل بنائیں۔
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// کبھی سیسپینڈ نہ کرنے والے کور کے لیے ہینڈل بنائیں۔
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

/// انتظار کرنے والے تھریڈ کی سیسپینڈ ختم کرنے والا لوکل ٹاسک ویکر۔
struct ThreadWake {
  /// `block_on` میں بلاکڈ تھریڈ۔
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

/// کالر تھریڈ پر `fut` کو مکمل ہونے تک چلائیں۔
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

/// ایک کور کے لیے اسپاؤنڈڈ جابز اور لوکل ٹاسکس ختم کریں، یہاں تک کہ `stop` سیٹ ہو۔
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` پہلے قطار میں لگے جابز چلاتا ہے، پھر سلپ گیٹ کے فول بیریئر کے تحت
    // ان باکس اور لوکل کوئ کی ری چیک کرتا ہے، اور پھر سیسپینڈ کی اجازت دیتا ہے۔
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

/// `SPAWN_CORE` پر `!Send` فیوچر چلائیں اور نتیجے کا انتظار کریں۔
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
    // دو `Rc<Cell>` لوکل وییریبلز اس فیوچر کو `!Send` بناتے ہیں؛ دونوں صرف
    // ورک کور پر بنائے اور استعمال کیے جاتے ہیں، کبھی کالر تھریڈ پر نہیں۔
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // سیسپینڈڈ ورک تھریڈ کو آزاد کریں، تاکہ اس کا لوپ اسٹاپ فلگ دیکھ سکے۔
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// پاور آف ٹو ری اینڈم سیلکشن سے سوکیٹس تقسیم کریں اور لوڈ ریلیف چیک کریں۔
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

  // کور 0 ایکسپٹیئر کے طور پر کام کرتا ہے: ہر سوکیٹ پاور آف ٹو
  // پالیسی سے چنتا جاتا ہے، اور ٹارگیٹ کور کے ڈائریکٹڈ رنج سے گزرتا ہے۔
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // ہر پورٹ اپنی کور کے لیے بھیجے گئے سوکیٹس ختم کرتا ہے۔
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

  // قبول شدہ سوکیٹس چھوڑنا تمام گارڈس کو آزاد کرتا ہے، اور لوڈ ٹیبل کو صفر کرتا ہے۔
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

کراس کور کومونیکیشن کے دو عام طریقے ہیں: ایک گلوبل کوئ شیئر کرنا، یا ہر کور جوڑے کے لیے الگ چینل بنانا۔ شیئرڈ کوئ کو گلوبل سنجوگیں درکار ہوتی ہے، کورز جتنا زیادہ ہوں گے مقابلہ اتنا شدید ہوگا؛ الگ چینلز مقابلہ کو ایک کور جوڑے تک محدود کرتے ہیں، لیکن `core_cnt²` رنجز کے سلاٹ میموری حقیقی ٹریفک سے کہیں زیادہ ہو سکتا ہے۔ `hio_mesh` الگ چینلز کے لوک فری اوصاف برقرار رکھتا ہے، ساتھ ہی سلاٹ ایلوکیشن کو پہلی لکھائی تک موخر کرتا ہے: فکسڈ لاگت صرف `core_cnt²` رنج ہیڈز اور `core_cnt` واکنگ گیٹس ہیں، حقیقی لاگت سرگرم ڈائریکٹڈ جوڑوں کے ساتھ بڑھتی ہے۔ غیر فعال کور جوڑے نہ سلاٹس ایلوکیٹ کرتے ہیں، نہ کیش لائن مقابلہ پیدا کرتے ہیں۔

سلپ ایج ڈیزائن دونوں اطراف کی لاگت کی عدم توازن کے لیے ہے۔ پروڈیوسر ہر پیغام پر صرف ایک `light_barrier` اور ایک اسٹیٹ ریڈ چلاتا ہے، `CORE_RUNNING` یا `CORE_NOTIFIED` ٹارگیٹ پر سسٹم کال نہیں ہوتی؛ کنزیومر ہر سیسپینڈ پر صرف ایک `heavy_barrier` چلاتا ہے، اور سلپ اسٹیٹ میں داخل ہونے کے بعد کوئ ری چیک سے لوست واکنگ ونڈو بند کر لیتا ہے۔ صرف `CORE_SLEEPING` سے `CORE_PENDING` تک کلیم کرنے والا پروڈیوسر بیک اینڈ واکنگ کال کرتا ہے، بیک اینڈ قبول کرنے کے بعد `CORE_NOTIFIED` پبلش ہوتی ہے؛ ناکامی پر `CORE_SLEEPING` پر واپس، بعد کے پروڈیوسرز کی نوٹیفیکیشن سے واکنگ دوبارہ شروع ہوگی۔ `CORE_PENDING` پر ٹکرائے پروڈیوسر اس کلیم کے حتمی ہونے کا انتظار کرتے ہیں، اس لیے «کلیم ہو چکی لیکن کبھی نہیں پہنچی» کو نوٹیفائیڈ سمجھنے والا ایج نہیں ہوتا۔ گیٹ کور وار الگ کیش لائن پر پیلڈ ہوتا ہے، ایک پروڈیوسر کی نوٹیفیکیشن آس پاس کے کور کے سلپ اسٹیٹ کو انولیڈیٹ نہیں کرتی۔

سوکٹ پلسمینٹ دوسرے درجے کی بے ترتیب سیلکشن استعمال کرتا ہے: ہر بار صرف دو کورز کے ریلاکسڈ کاؤنٹس پڑھے جاتے ہیں اور ہلکا والا چنتا جاتا ہے، نہ گلوبل لاک کی ضرورت ہے اور نہ تمام کورز کا ایٹومک اسناپ شاٹ۔ `CoreLoadTable` کے کاؤنٹرز الگ الگ ہیں، سیلکشن کا نتیجہ صرف پلسمینٹ کی ہدایت ہے سنکرائنزمز پوائنٹ نہیں؛ حقیقی درستگی `OwnedConnGuard` یقینی بناتا ہے، رینگ پوری، کینسلیشن اور کلوز envolop کی اےکرےشن پر درست طریقے سے ایک مختص رول بیک کرتے ہیں۔ سیلیکٹر کی حالت پورٹ کے ساتھ اسی کور پر رہتی ہے، `PowerOfTwo` اور `RoundRobin` مستقل وقت میں ہیں، `LeastLoaded` لینیئر اسکین ہے۔
