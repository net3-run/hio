[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

لایهٔ ارتباط بین‌هسته‌ای در زمان‌بازِ hio، هدف‌گذاری‌شده برای پلتفرم‌های چند‌هسته‌ای با حافظهٔ مشترک و زمان‌بازِ متصل‌نمودن رشته‌ها. این لایه برای هر جفتِ هسته یک کانال یک‌طرفهٔ SPSC نگه‌داری می‌کند، برای هر هسته یک صندوق دریافت که تولیدکننده‌های خارجی می‌توانند به‌صورت هم‌زمان در آن بنویسند نگه‌داری می‌کند، و با لبهٔ سه‌حالهٔ خواب بیدارکردن بین‌هسته‌ای را هماهنگ می‌نماید.

بر بستر کانال‌ها و صندوق‌های دریافت، دو زیرسیستم ارائه می‌شود: `SockDispatcher` سوکت‌های متصل‌نشدهٔ دریافتی از سمت شنونده را بر اساس بار به هسته‌ها پخش می‌کند؛ `SpawnHub` صندوق دریافت را برای هر هسته می‌سازد و آن را به worker و client تفکیک می‌کند، `SpawnClient::spawn_on` یک future از نوع `!Send` را به هستهٔ مشخص‌شده برای اجرا می‌رساند. هر دو مسیر فقط مالکیت را منتقل می‌کنند و از اشتراک‌گذاری وضعیت کار جلوگیری می‌کنند.

## ویژگی‌های کلیدی

- ماتریس SPSC یک‌طرفه با تخصیص تنبل: `MeshSpscMatrix::new(core_cnt, ring_cap)` فقط `core_cnt²` سرور `CachePad<LazySpscRing<T>>` را تخصیص می‌دهد و آرایهٔ اسلات‌ها در اولین نوشتن تخصیص می‌یابد. جفت‌های جهت‌دارِ بی‌ارتباط و قطری‌های بی‌استفاده فضای اسلات اشغال نمی‌کنند. `CachePad` در x86_64 و aarch64 به‌صورت ۱۲۸ بایتی هم‌راستا می‌شود، بنابراین جفت‌های جهت‌دارِ همسایه بر یکدیگر خطِ حافظه‌پوش را رقوب نمی‌کنند. ماتریس از نوع `!Sync` است، `split` برای هر هسته یک `CoreEndpoint` یکتا برمی‌دارد؛ پایانه از نوع `Send` ولی `!Sync` است و تضمین می‌کند که هر حلقه فقط یک رشتهٔ تولیدکننده و یک رشتهٔ مصرف‌کننده دارد.
- صندوق دریافت MPSC تهاجمی: `MpscInbox<T>` برای هر مقدار یک پاکت `#[repr(C)]` تخصیص می‌دهد؛ گرهٔ پیوند در فیلد صفر قرار دارد، بنابراین هر صف‌گذاری فقط یک تخصیصِ بسته‌بندی (boxing) و یک `swap` بدون انتظار دارد. صف‌گذاری ابتدا شمارندهٔ در‌انتظار را افزایش داده سپس پیوند را منتشر می‌کند؛ بازبینی لبهٔ خواب عناصرِ در‌حالِ پیوند را از قلم نمی‌اندازد؛ `try_pop` سمت مصرف‌کننده هنگام مواجهه با `PopRes::Busy` از پس‌نشینی (backoff) استفاده می‌کند و بدون‌کار نمی‌چرخد. تولیدکننده‌ها از طریق `MpscPush<'_, T>` می‌نویسند، خودِ صندوق دریافت `!Sync` باقی می‌ماند و محدودیت تک‌مصرف‌کنده برقرار است.
- بیدارکردنِ لبهٔ خوابِ سه‌حاله: `CoreWakeGate<R>` با سه حالت `CORE_RUNNING`، `CORE_SLEEPING` و `CORE_NOTIFIED` هر دو سمت را هماهنگ می‌کند. تولیدکننده ابتدا پیام را منتشر می‌کند، `light_barrier` را اجرا کرده سپس وضعیت را می‌خواند؛ فقط لبهٔ باریک `CORE_SLEEPING -> CORE_NOTIFIED` است که `RemoteWake` را برای ورود به هسته فراخوانی می‌کند. مصرف‌کننده در `prepare_sleep` ابتدا وارد حالت خواب می‌شود، `heavy_barrier` را اجرا می‌کند، سپس صف را بازبینی می‌نماید؛ فقط در صورتی که واقعاً کاری نباشد اجازهٔ تعلیق داده می‌شود؛ پس از بازگشت از تعلیق، `finish_sleep` فراخوانی می‌شود. `WakeMatrix<R>` برای هر هسته یک درِ مستقلِ هم‌راستا با خطِ حافظه‌پوش نگه‌داری می‌کند؛ می‌توان با `new` حالتِ مستقل ساخت یا با `new_with_state` از `CoreState` اجراکنندهٔ مشترک استفاده کرد.
- اجرای دورِ future از نوع `!Send`: محدودیت‌های `SpawnClient::spawn_on` عبارتند از `F: AsyncFnOnce() -> T + Send + 'static` و `T: Send + 'static`؛ محیطِ انحصار (closure) و خروجی باید بین‌رشته‌ای باشند، اما future‌ای که درون انحصار در هستهٔ مقصد ساخته می‌شود می‌تواند از نوع `!Send` باشد و `Rc`، `Cell`، `RefCell` را در خود داشته باشد. هستهٔ مقصد پس از ورود رشته به `CoreContext` انحصار را اجرا می‌کند و future را با `try_spawn_local` زمان‌بندی می‌نماید؛ panic گرفتاری‌شده و به `MeshError::TaskPanicked` تبدیل می‌شود. نتیجه از طریق `RemoteJoinHandle<T>` بازگردانده می‌شود؛ این دستگیره مبتنی بر اسلات اتمیِ تک‌مقدار است و می‌توان در هستهٔ اصلی، هستهٔ سوم، یا اجراکنندهٔ خارجی در آن انتظار کشید؛ رها کردنِ دستگیره فقط انتظار را لغو می‌کند و کار را انصراف نمی‌دهد.
- توزیعِ سوکت: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` تعداد هسته‌ها، ظرفیت حلقه، ماتریس بیدارکردن و سیاست انتخاب را ثابت می‌کند؛ `split` برای هر هسته یک `SockCorePort`، یک `Arc<CoreLoadTable>` مشترک و یک `Arc<WakeMatrix<R>>` ارائه می‌دهد. `CoreLoadTable` برای هر هسته یک `AtomicU32` هم‌راستا با خطِ حافظه‌پوش دارد؛ `SelectPolicy::PowerOfTwo` فقط دو بار خواندنِ شل (relaxed) انجام داده و در زمانِ ثابت هدف را انتخاب می‌کند، `RoundRobin` از نشانگرِ خصوصیِ پورت استفاده می‌کند، `LeastLoaded` اسکنِ خطی انجام می‌دهد. در هر توزیع ابتدا `OwnedConnGuard::acquire` اسلاتِ بارِ مقصد را رزرو می‌کند؛ در صورتِ پر بودنِ حلقه، لغو یا بستن، با تخریبِ پاکت به‌طور خودکار بازگشت می‌دهد. هستهٔ مقصد از طریق `try_recv_from` یا `drain_inbox` یک `AdoptedSock<S>` دریافت می‌کند؛ تا زمانی که سوکت زنده است شمارندهٔ بار حفظ می‌شود و پس از رهاییِ گارد، شمارندهٔ آن هسته یک کاهش می‌یابد و در صورتی که اتصال دیگری نباشد به صفر می‌رسد.

## ساختارِ ماژول‌ها

- `src/lib.rs`: اعلامِ ماژول‌ها، باز-export از ریشهٔ crate، مستندات در سطحِ crate و محدودیت‌های lint سراسری.
- `src/error.rs`: شاخه‌های مختلفِ خطای `MeshError` و نوعِ مستعارِ `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` و سرانتهأ هر هستهٔ `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` و دستگیرهٔ تولیدکنندهٔ `MpscPush`.
- `src/wake.rs`: لبهٔ سه‌حالهٔ `CoreWakeGate` و `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`، `SpawnClient`، `SpawnWorker`، `RemoteJoinHandle` و اسلاتِ بازگشتِ تک‌مقدار.
- `src/dispatch.rs`: `SockDispatcher`، `SockCorePort`، `SockDispatchSplit`، `SockEnvelope`، `AdoptedSock`، `CoreLoadTable`، `OwnedConnGuard`، `CoreSelector` و `SelectPolicy`.
- `examples/spawn_dispatch.rs`: نمایشِ کاملِ اجرای دورِ future از نوع `!Send` و توزیعِ سوکت بر اساسِ هسته.

## نمونهٔ استفاده

نمونهٔ کامل و قابل‌اجرایِ زیر متناظر با `examples/spawn_dispatch.rs` است:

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

## زمینهٔ طراحی

برای ارتباطِ بین‌هسته‌ای دو رویکردِ رایج وجود دارد: استفاده از یک صفِ سراسری، یا ساختِ کانالِ مستقل برای هر جفتِ هسته. صفِ سراسری نیازمندِ هم‌گام‌سازیِ سراسری است و با افزایشِ هسته‌ها رقوب شدیدتر می‌شود؛ کانال‌هایِ مستقل رقوب را به یک جفتِ هسته محدود می‌کنند، اما فضایِ اسلاتِ `core_cnt²` حلقه ممکن است بسیار بیشتر از حجمِ ارتباطِ واقعی باشد. `hio_mesh` ویژگیِ بدونقفلِ کانال‌هایِ مستقل را حفظ می‌کند و هم‌زمان تخصیصِ اسلات را به اولین نوشتن موکول می‌سازد: هزینهِٔ ثابت فقط `core_cnt²` سرِ حلقه و `core_cnt` درِ بیدارکردن است و هزینهِٔ واقعی با جفت‌هایِ جهت‌دارِ فعال رشد می‌کند. جفت‌هایِ هستهِٔ بی‌کار نه اسلات تخصیص می‌دهند و نه رقوبِ خطِ حافظه‌پوش ایجاد می‌کنند.

طراحیِ لبهٔ خواب برایِ عدم‌تقارنِ هزینهٔ دو سمت است. تولیدکننده در هر پیام فقط یک `light_barrier` و یک خواندنِ وضعیت اجرا می‌کند؛ اگر هدف در حالِ اجرا یا اعلان‌داده باشد، فراخوانیِ سیستمی اتفاق نمی‌افتد؛ مصرف‌کننده در هر تعلیق فقط یک `heavy_barrier` اجرا می‌کند و با بازبینیِ صف پس از ورود به حالتِ خواب، پنجرهٔ از‌دست‌دادنِ بیدارشدن را می‌بندد. فقط پیامی که واقعاً از `CORE_SLEEPING -> CORE_NOTIFIED` عبور کند، `RemoteWake` را برای ورود به هسته فراخوانی می‌کند؛ بنابراین مسیرِ عبورِ بالا در فضایِ کاربر باقی می‌ماند و فقط مسیرِ بی‌کار هزینهٔ هسته‌ای را متحمل می‌شود. درها برایِ هر هسته مستقل بر خطِ حافظه‌پوش پُر می‌شوند؛ اعلانِ یک تولیدکننده، وضعیتِ خوابِ هسته‌هایِ مجاور را بی‌اعتبار نمی‌کند.

جای‌گذاریِ سوکت از انتخابِ تصادفیِ دومرتبه‌ای استفاده می‌کند: در هر بار فقط شمارندهِٔ شلِ (relaxed) دو هسته خوانده و سبک‌تر انتخاب می‌شود؛ قفلِ سراسری نیازی نیست و هم‌چنین اسنتاژِ اتمیِ همهِٔ هسته‌ها. شمارنده‌هایِ `CoreLoadTable` هرکدام مستقل هستند و نتیجهِٔ انتخاب فقط یک راهنمایِ جای‌گذاری است نه نقطهِٔ هم‌گام‌سازی؛ صحتِ واقعی توسط `OwnedConnGuard` تضمین می‌شود و پرِ بودنِ حلقه، لغو و بستن در زمانِ تخریبِ پاکت دقیقاً یک بار رزرو را بازگردانی می‌کند. وضعیتِ انتخابگر با پورت در هستهِٔ محلی می‌ماند؛ `PowerOfTwo` و `RoundRobin` در زمانِ ثابت و `LeastLoaded` در اسکنِ خطی عمل می‌کنند.
