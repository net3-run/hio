# hio_mesh

لایهٔ ارتباط بین‌هسته‌ای درون زمان‌ساز hio، هدف‌گرفته برای هسته‌های مشترک حافظه و زمان‌سازهای محصورشده به رشته. برای هر جفت هسته، یک کانال جهت‌دار با تولیدکنندهٔ یکتا و مصرف‌کنندهٔ یکتا نگه داشته می‌شود، برای هر هسته یک صندوق دریافت که تولیدکننده‌های خارجی می‌توانند هم‌زمان در آن بنویسند، و با لبهٔ خواب بیداریِ بین‌هسته‌ای هماهنگ می‌شود.

سه زیرسیستم بر بستر کانال و صندوق ارائه می‌شود: `SockDispatcher` سوکت‌های نبستهٔ دریافت‌شده از سوی گوشند را بر اساس بار به هسته‌ها پخش می‌کند؛ `SpawnHub` صندوق هر هسته را می‌سازد و به worker و client تقسیم می‌نماید، `SpawnClient::spawn_on` آیندهٔ `!Send` را به هستهٔ مشخص برای اجرا ارجاع می‌دهد؛ `Sharded<T>` برای هر هسته در رشتهٔ اختصاصی یک نمونهٔ سرویس `!Send` نگه می‌دارد و دروازهٔ فراخوان بین‌هسته‌ای فراهم می‌آورد. تمامی این مسیرها صرفاً مالکیت را منتقل می‌کنند و از به‌اشتراک‌گذاری وضعیت کار پرهیز می‌نمایند.

## ویژگی‌های کلیدی

- ماتریس SPSC یک‌طرفه با تخصیص تنبل: `MeshSpscMatrix::new(core_cnt, ring_cap)` فقط `core_cnt²` سرور `CachePad<LazySpscRing<T>>` را تخصیص می‌دهد و آرایهٔ اسلات‌ها در اولین نوشتن تخصیص می‌یابد. جفت‌های جهت‌دارِ بی‌ارتباط و قطری‌های بی‌استفاده فضای اسلات اشغال نمی‌کنند. `CachePad` در x86_64 و aarch64 به‌صورت ۱۲۸ بایتی هم‌راستا می‌شود، بنابراین جفت‌های جهت‌دارِ همسایه بر یکدیگر خطِ حافظه‌پوش را رقوب نمی‌کنند. ماتریس از نوع `!Sync` است، `split` برای هر هسته یک `CoreEndpoint` یکتا برمی‌دارد؛ پایانه از نوع `Send` ولی `!Sync` است و تضمین می‌کند که هر حلقه فقط یک رشتهٔ تولیدکننده و یک رشتهٔ مصرف‌کننده دارد.
- صندوق MPSC قطعه‌ای بدون جعبه: `MpscInbox<T>` مقادیر را مستقیماً با `hio_queue::MpscSeg<T>` ذخیره می‌کند، پیش از نخستین صف‌گذاری تخصیصی ندارد، جریان پایدار به بلوک‌های ۶۴ اسلاتی بازتجدید می‌شود و دو بلوک ذخیره‌ای حفظ می‌ماند، دیگر هر پیام در جعبهٔ جدا بسته نمی‌شود. صف‌گذاری ابتدا `pending_cnt.fetch_add(1, Release)` را اجرا و سپس مقدار را می‌نویسد؛ بازبینی لبهٔ خواب عنصری که در حال انتشار است را از قلم نمی‌اندازد؛ `try_pop` پس از برداشت `fetch_sub(1, AcqRel)` انجام می‌دهد، هنگام برخورد با عنصری که جای‌گذاری شده ولی منتشر نشده است، به‌جای حلقهٔ خالی، عقب‌نشینی می‌کند؛ `trim_spare` می‌تواند بلوک‌های ذخیره‌ای را بازگرداند. تولیدکننده از طریق `MpscPush<'_, T>` می‌نویسد، خودِ صندوق `!Sync` باقی می‌ماند و قیود مصرف‌کنندهٔ یکتا برقرار است.
- بیداری لبهٔ خواب: `CoreWakeGate<R>` با چهار حالت `CORE_RUNNING`، `CORE_SLEEPING`، `CORE_PENDING` و `CORE_NOTIFIED` هر دو سوی را هماهنگ می‌کند؛ ماشین حالت از `hio_queue::SleepGate` بهره می‌گیرد و با اجرایی‌ساز و اجزای دیگر hio یک لبهٔ دکرری یکپارچه می‌بندد. تولیدکننده ابتدا پیام را منتشر، پس از اجرای `light_barrier` حالت را می‌خواند؛ تنها لبهٔ باریک `CORE_SLEEPING -> CORE_PENDING` فراخوانی `RemoteWake` به درون هسته را انجام می‌دهد، و پس از پذیرش توسط پس‌موقع `CORE_NOTIFIED` قرار می‌گیرد. تولیدکننده‌ای که به `CORE_PENDING` برخورد می‌کند، منتظر تعیین‌شدن این درخواست مانده و درخواستی که رسیده نیست را «اطلاع‌رسانی‌شده» نمی‌شمارد؛ در شکست بیداری، لبه به `CORE_SLEEPING` بازمی‌گردد و تولیدکنندهٔ بعدی (یا تکرار فراخوان) بیداری را دوباره آغاز می‌کند. مصرف‌کننده `prepare_sleep` ابتدا وارد حالت خواب می‌شود (این عمل همراه با خالی‌کردن پیش‌بُفر نوشتن کل‌فراینده است)، سپس صف را بازبینی می‌کند، و تنها در صورتی که واقعاً کاری نباشد، تعلیق مجاز است؛ پس از بازگشت از تعلیق، `finish_sleep` فراخوانی می‌شود. `WakeMatrix<R>` برای هر هسته یک دروازهٔ مستقلِ هم‌ترازِ خط حافظه‌سانده نگه می‌دارد؛ با `new` به‌طور مستقل قابل ساخت است و با `new_with_state` می‌توان `CoreState` اجرایی‌ساز را به اشتراک گذاشت.
- اجرای دور آیندهٔ `!Send`: قیود `SpawnClient::spawn_on` عبارتند از `F: AsyncFnOnce() -> T + Send + 'static` و `T: Send + 'static`؛ محیط کلوزور و خروجی باید بین رشته‌ها عبور کنند، اما آینده‌ای که کلوزور درون هستهٔ هدف می‌سازد می‌تواند `!Send` باشد و `Rc`، `Cell`، `RefCell` را در بر بگیرد. هستهٔ هدف پس از ورود رشته به `CoreContext` کلوزور را اجرا و آینده را با `try_spawn_local` زمان‌بندی می‌کند؛ panic گرفته و به `MeshError::TaskPanicked` تبدیل می‌شود. نتیجه از طریق `RemoteJoinHandle<T>` برمی‌گردد؛ این دسته بر مبنای کانال تک‌مقداری بی‌قفل `hio_queue::Oneshot` است، هستهٔ هدف هنگام انتشار نتیجه قفلی نمی‌گیرد، و انتظار می‌تواند در هستهٔ اصلی، هستهٔ سوم یا اجرایی‌ساز خارجی انجام شود؛ رها کردن دسته صرفاً انتظار را برمی‌دارد و کار را لغو نمی‌کند.
- مایعین تقسیم‌شدهٔ متقارن: `Sharded<T>` برای هر هسته در رشتهٔ اختصاصی یک نمونهٔ سرویس `!Send` می‌سازد؛ `invoke_on` / `invoke_on_all` / `map_reduce` فراخوان بین‌هسته‌ای انجام و نتایج را گرد هم می‌آورند؛ `stop` ابتدا کارها را خالی و سپس تکی‌تکی جمع می‌کند. `invoke_on` تنها یک بیداری ارسال می‌کند: پس از صف‌گذاری کار، بیدارکنندهٔ ریشهٔ خودِ قسمت هم‌زمان آیندهٔ هدف را علامت‌گذاری و حلقه را بیدار می‌کند؛ حلقهٔ قسمت و سیگنال توقف یک سلات بیداری بی‌قفل مشترک دارند، هنگام جایگزینی بیدارکنندهٔ قدیمی تنها جعبهٔ کهنه به زنجیرهٔ بازنشسته وصل و تا تجزیهٔ سلات رها نمی‌شود. `start_with_arg` پارامتر هر هسته را دریافت می‌کند، `start_with_enter` پس از استقرار راننده یک نگهبان ورود نصب می‌کند که تا خروج رشتهٔ کاری زنده می‌ماند و `init` و تمامی فراخوان‌ها را می‌پوشاند؛ `start_with_enter_tick` از اجرایی‌سازِ قسمت استفاده می‌کند تا تیک‌های تایمر زمان‌سازِ فراخواننده را ادامه دهد.
- تقسیم‌بندی سوکت: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` تعداد هسته‌ها، ظرفیت حلقه، ماتریس بیداری و سیاست انتخاب را ثابت می‌کند؛ `split` برای هر هسته یک `SockCorePort`، یک `Arc<CoreLoadTable>` مشترک و یک `Arc<WakeMatrix<R>>` می‌دهد. `CoreLoadTable` برای هر هسته یک `AtomicU32` هم‌ترازِ خط حافظه‌سانده دارد؛ `SelectPolicy::PowerOfTwo` تنها دو بار خوانش آزاد انجام و هدف را در زمان ثابت انتخاب می‌کند، `RoundRobin` از نشانگر خصوصیِ پورت استفاده، `LeastLoaded` اسکن خطی دارد؛ منبع تصادفی `fastrand::Rng` است که بذر را فراخواننده ارائه می‌دهد. هر تقسیم‌بندی ابتدا با `OwnedConnGuard::acquire` اسلات بارِ هدف را در دست می‌گیرد، در پرشدن حلقه، لغو یا بستن، با تجزیهٔ پاکت به‌طور خودکار واگرد می‌شود. هستهٔ هدف با `try_recv_from` یا `drain_inbox` یک `AdoptedSock<S>` به دست می‌آورد؛ در طول عمر سوکت شمارندهٔ بار حفظ می‌شود، پس از رهایِ نگهبان شمارندهٔ آن هسته یک کم و در نبود اتصال دیگر به صفر می‌رسد.

## چیدمان پرونده

- `src/lib.rs`: اعلامِ ماژول‌ها، باز-export از ریشهٔ crate، مستندات در سطحِ crate و محدودیت‌های lint سراسری.
- `src/error.rs`: شاخه‌های مختلفِ خطای `MeshError` و نوعِ مستعارِ `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` و سرانتهأ هر هستهٔ `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` و دستگیرهٔ تولیدکنندهٔ `MpscPush`.
- `src/wake.rs`: لبهٔ چهارحالهٔ `CoreWakeGate` و `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`، `SpawnClient`، `SpawnWorker` و `RemoteJoinHandle` مبتنی بر `hio_queue::Oneshot`.
- `src/sharded.rs`: مایعین تقسیم‌شدهٔ متقارن `Sharded<T>`، راه‌اندازی دومرحله‌ای و چرخهٔ عمرِ نگهبان ورود.
- `src/dispatch.rs`: `SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` و `SelectPolicy`.
- `examples/spawn_dispatch.rs`: نمایشِ کاملِ اجرای دورِ future از نوع `!Send` و توزیعِ سوکت بر اساسِ هسته.

## کاربرد و رابط

نمونهٔ کامل و قابل‌اجرایِ زیر متناظر با `examples/spawn_dispatch.rs` است:

```rust
//! اجرای آیندهٔ `!Send` روی هستهٔ کاری و تقسیم‌بندی سوکت‌ها بین هسته‌های mesh.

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

/// هستهٔ کاریِ اشتقاق‌یافتهٔ دور را دریافت می‌کند.
const SPAWN_CORE: usize = 0;

/// تعداد سوکت‌های واگذارشده به تقسیم‌بند.
const CONN_CNT: usize = 16;

/// تعداد هسته‌های تحت پوشش تقسیم‌بند.
const CORE_CNT: usize = 3;

/// ظرفیت حلقه: هر سوکتِ تقسیم‌شده جا می‌شود، واگرد به‌دلیل صفِ پُر رخ نمی‌دهد.
const RING_CAP: usize = CONN_CNT;

/// بودجهٔ کار و وظیفه برای هر دور رشتهٔ کاری.
const BUDGET: usize = 32;

/// سوکت خطیِ شبیه‌سازی‌شده: `Copy` نیست، بنابراین هنگام تقسیم‌بندی مانند توصیف‌گر واقعی جابه‌جا می‌شود.
struct MockUnboundSock {
  /// شناسهٔ یکتا در جایگزینِ توصیف‌گر پرونده.
  fd_id: usize,
}

/// نشانهٔ قطعیِ طرف مقابل از شناسهٔ سوکت مشتق‌شده.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// دستهٔ بیداری با پشتیبانی از کانال نامحدود.
///
/// بیداریِ صادرشده بین بازبینی خواب و تعلیق در صف می‌ماند، بنابراین
/// رشتهٔ کاری روی اطلاع‌رسانیِ انجام‌شده مسدود نمی‌شود.
#[derive(Clone)]
struct ParkWake {
  /// بیداری رشتهٔ کاریِ معلق.
  tx: Sender<()>,
}

impl ParkWake {
  /// ساخت گیرنده‌ای که رشتهٔ کاری آن را در دست دارد و دستهٔ متناظر.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// ساخت دسته برای هسته‌ای که هرگز معلق نمی‌شود.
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

/// بیدارکنندهٔ وظیفهٔ محلی که تعلیقِ رشتهٔ منتظر را برمی‌دارد.
struct ThreadWake {
  /// رشته‌ای که در `block_on` مسدود است.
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

/// راندن `fut` در رشتهٔ فراخواننده تا تکمیل.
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

/// خالی‌کردن کارهای اشتقاق‌یافته و وظایف محلیِ یک هسته تا زمانِ برقرارشدن `stop`.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` ابتدا کارهای صف‌بندی‌شده را اجرا، سپس زیر پُردهٔ سراسریِ درِ خواب
    // صندوق و صف محلی را بازبینی می‌کند، و سپس تعلیق مجاز می‌شود.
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

/// اجرای آیندهٔ `!Send` روی `SPAWN_CORE` و انتظار نتیجه.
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
    // دو متغیر محلی `Rc<Cell>` آینده را `!Send` می‌کند؛ هر دو فقط روی
    // هستهٔ کاری ساخته و استفاده می‌شوند، هرگز روی رشتهٔ فراخواننده.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // رهای رشتهٔ کاریِ معلق تا حلقهٔ آن نشانهٔ توقف را ببیند.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// تقسیم‌بندی سوکتِ شبیه‌سازی‌شده با انتخاب تصادفیِ دوگانه و بررسی رهای بار.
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

  // هستهٔ 0 نقش پذیرنده را دارد: هر سوکت با سیاست
  // تصادفیِ دوگانه انتخاب و از حلقهٔ جهت‌دارِ هستهٔ هدف جابه‌جا می‌شود.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // هر پورت سوکت‌های ارسالی به هستهٔ خودش را خالی می‌کند.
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

  // رهای سوکت‌های پذیرفته‌شده تمام نگهبان‌ها را رها و جدول بار را به صفر می‌رساند.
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

## زمینهٔ طراحی

دو رویکرد رایج برای ارتباط بین‌هسته‌ای وجود دارد: به‌اشتراک‌گذاری یک صف سراسری، یا ساخت کانال مستقل برای هر جفت هسته. صف سراسری نیازمند همگام‌سازی سراسری است و هرچه هسته بیشتر، رقابت سنگین‌تر؛ کانال مستقل رقابت را محدود به یک جفت هسته می‌کند، اما حافظهٔ اسلات‌های `core_cnt²` حلقه ممکن است بسیار فراتر از حجم واقعی ارتباط باشد. `hio_mesh` خواص بی‌قفل کانال‌های مستقل را حفظ و تخصیص اسلات را تا نخستین نوشتن به تأخیر می‌اندازد: هزینهٔ ثابت تنها `core_cnt²` سر حلقه و `core_cnt` دروازهٔ بیداری است، و هزینهٔ واقعی با جفت‌های جهت‌دارِ فعال رشد می‌کند. جفت هستهٔ بیکار نه اسلاتی تخصیص داده و نه رقابت خط حافظهٔ سنده ایجاد می‌کند.

طراحی لبهٔ خواب بر عدم‌تقارن هزینهٔ دو سوی متمرکز است. تولیدکننده برای هر پیام تنها یک `light_barrier` و یک خوانش حالت اجرا می‌کند؛ هدفِ `CORE_RUNNING` یا `CORE_NOTIFIED` فراخوان سیستمی برنمی‌انگیزد؛ مصرف‌کننده برای هر تعلیق تنها یک `heavy_barrier` اجرا و با بازبینی صف پس از ورود به حالت خواب، پنجرهٔ بیداریِ گم‌شده را می‌بندد. تنها تولیدکننده‌ای که از `CORE_SLEEPING` به `CORE_PENDING` درخواست ثبت می‌کند، بیداریِ پس‌موقع را فراخوانی می‌کند، و پس از پذیرش توسط پس‌موقع `CORE_NOTIFIED` منتشر می‌شود؛ در شکست به `CORE_SLEEPING` بازمی‌گردد و اطلاع‌رسانیِ تولیدکننده‌های بعدی این بیداری را دوباره آغاز می‌کند. تولیدکننده‌ای که به درخواست ثبتِ در حال عبورِ `CORE_PENDING` برخورد می‌کند، تا تعیین‌شدن آن صبر و سپس تصمیم می‌گیرد، بنابراین لبه‌ای که «ثبت‌شده ولی هرگز نرسیده» باشد به‌اشتباه «اطلاع‌رسانی‌شده» شمرده نمی‌شود. دروازه‌ها برای هر هسته خط حافظهٔ سندهٔ مستقلی پر می‌کنند، بنابراین اطلاع‌رسانیِ یک تولیدکننده وضعیت خوابِ هستهٔ مجاور را بی‌اعتبار نمی‌کند.

جای‌گذاریِ سوکت از انتخابِ تصادفیِ دومرتبه‌ای استفاده می‌کند: در هر بار فقط شمارندهِٔ شلِ (relaxed) دو هسته خوانده و سبک‌تر انتخاب می‌شود؛ قفلِ سراسری نیازی نیست و هم‌چنین اسنتاژِ اتمیِ همهِٔ هسته‌ها. شمارنده‌هایِ `CoreLoadTable` هرکدام مستقل هستند و نتیجهِٔ انتخاب فقط یک راهنمایِ جای‌گذاری است نه نقطهِٔ هم‌گام‌سازی؛ صحتِ واقعی توسط `OwnedConnGuard` تضمین می‌شود و پرِ بودنِ حلقه، لغو و بستن در زمانِ تخریبِ پاکت دقیقاً یک بار رزرو را بازگردانی می‌کند. وضعیتِ انتخابگر با پورت در هستهِٔ محلی می‌ماند؛ `PowerOfTwo` و `RoundRobin` در زمانِ ثابت و `LeastLoaded` در اسکنِ خطی عمل می‌کنند.
