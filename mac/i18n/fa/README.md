[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

بک‌اند macOS زمان‌اجرای hio که مستقیماً بر پایهٔ روبرفت `kevent64` از `kqueue` پیاده‌سازی شده است؛ مدیریت توپولوژی و سطح خدمت، بیداری میان‌رشته‌ای، کش آماده‌سازی سوکت، TCP، UDP، سوکت‌های دامنهٔ Unix و حوضهٔ فایل به‌تقاضا را به حلقهٔ اجرای تک‌هسته‌ای ارائه می‌دهد.

macOS فاقد `eventfd` است و امکان تحویل ناهمگام به سوکت‌ها نیز ندارد. `hio_mac` حلقهٔ رویداد را بر یک دسکریپتور `kqueue` پایه می‌گذارد؛ تحویل، برداشت و بیداری همگی به یک مسیر مشترک هم‌گرا می‌شوند؛ فایل‌های معمولی را نمی‌توان با `kqueue` به‌حرکت درآورد، پس به رشتهٔ حوضهٔ فایل به‌تقاضا سپرده می‌شوند.

## ویژگی‌های بنیادین

- حلقه‌ی رویداد تک‌توصیف‌گر: ارسال، برداشت و بیدارسازی یک `kqueue` را به اشتراک می‌گذارند؛ تغییرات در دسته‌های 128‌تایی به هسته‌ی عامل تحویل داده و رسید `EV_ERROR` خوانده می‌شود، سقف دسته‌ی رویداد نیز 128 است.
- آماده‌سازی با تحریک لبه‌ای: در اولین پذیرش، `EVFILT_READ` و `EVFILT_WRITE` (با `EV_CLEAR`) موقتاً در انتظار نگه داشته می‌شوند و با دور بعدی `submit_wait` به‌صورت دسته‌ای ثبت می‌شوند؛ در حالت پایدار، ارسال و دریافت دیگر تغییری ثبت نمی‌کند؛ هر سوکت مستقیماً به کش تک‌هسته‌ای `Rc<SockReady>` متصل است و مسیر گرم بدون قفل است.
- بیدارسازی میان‌رشته‌ای: `MacWake` پرچم بیداری مشترک و `EVFILT_USER` ثبت‌شده را نگه می‌دارد؛ وقتی حلقه‌ی هدف در حال اجراست فقط پرچم تغییر می‌کند و تنها هنگامی‌که هدف در خواب است یا در آستانه‌ی خواب، `NOTE_TRIGGER` وارد هسته می‌شود.
- جاسازی سطح‌خدمت: `MacTopo` هسته‌های عملکردی و کم‌بُرد را از `hw.perflevel*` استخراج و هنگام جاسازی، کلاس سطح‌خدمت `pthread` را تنظیم و راهنمای همگرایی کش Mach را ضمیمه می‌کند.
- حوضهٔ دیسک اختیاری: `FsPool` در اولین عملیات فایل راه‌اندازی می‌شود؛ رشته‌های کاری با `QOS_CLASS_USER_INITIATED` بر هسته‌های عملکردی استقرار می‌یابند تا تأخیر بیداری میان‌کلاستر ناشی از انفجاری همگام پرداخت نشود؛ هسته و رشته‌های کاری از طریق دو حلقهٔ تک‌تولیدکننده/تک‌مصرف‌کننده با همگامی ۱۲۸ بایتی با یکدیگر ارتباط برقرار می‌کنند؛ خانه‌های حلقه در یک خط کش محدود شده‌اند (`FsOp` ≤ ۴۸ بایت، `SubJob` و `DoneJob` ≤ ۶۴ بایت)؛ جعبه‌های `OpenPath` و `IovSet` در حالت بیکار به حوضه بازگردانده و دوباره استفاده می‌شوند.
- تخریب همگام: `Drop` روی `MacFile` و `MacSock` به‌طور مستقیم از طریق `file_drop` / `sock_drop` پیش‌فرض، در رشتهٔ فراگیرنده دسکریپتورها و ثبت‌های آماده‌سازی را آزاد می‌کند؛ هیچ وظیفه‌ای تخصیص داده نمی‌شود و به اجرای حلقه وابسته نیست.
- برش‌های ویژگی متعارف‌سازی‌شده: `net`، `tcp`، `udp`، `uds`، `fs` هرکدام دروازه‌بندی‌شده و پرایمیوهای متناظر به‌صورت بر-اساس-درخواست افزوده می‌شوند.

## دروازه‌بندی ویژگی‌ها

| نام ویژگی | فعال‌سازی وابسته | قابلیت‌های جدید |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| ویژگی پیش‌فرض خالی | بدون | `MacPlatform`، `MacDriver`، `MacWake`، `MacTopo`، `MacClock`، `mono_now_ns`، `AuxDrain`، `MacError` |
| `net` | بدون | `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، جدول آمادگی سوکت‌ها |
| `tcp` | `net` | پیاده‌سازی `TcpDriver`، برقراری اتصال با `connectx`، ارسال/دریافت برداری، دریافت مدیریت‌شده بر اساس دادهٔ `kevent64_s::data` |
| `udp` | `net` | پیاده‌سازی `UdpDriver`، ارسال/دریافت دسته‌ای ۶۴ بسته، ارسال/دریافت ECN، اعتبارسنجی مقصد سوکت متصل |
| `uds` | `net` | `UdsDriver`، `UdsHandlePassDriver` (انتقال اتمی چند هندل با `SCM_RIGHTS`) |
| `fs` | بدون | `MacFile`، `FsOp`، `FsPool`، مجموعه کامل فایل‌های ناهمزمان و `FsExtDriver`، `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch` | بدون | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/لوله) و `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm` | بدون | `ShmDriver` و `MacShm` (`shm_open` + `mmap`) |
| `proc` | بدون | `ProcSpawnDriver` (وراثت فهرست سفید با `posix_spawnp`، `Suspend`/`Resume`/`Kill`) |
| `tty` | بدون | `TtyDriver` و `MacRawGuard` |
| `signal` | بدون | `SignalDriver` و `MacSignal` (`EVFILT_SIGNAL`) |

با فعال‌سازی همزمان `fs` و `tcp`، `MacDriver` افزون بر آن `SendFileDriver` را نیز پیاده‌سازی می‌کند و بازه‌های فایل را از طریق `sendfile` داروین به سوکت منتقل می‌کند.

## چیدمان فایل

- `src/lib.rs`: سازماندهی ماژول‌ها، دروازه‌بندی ویژگی‌ها و صادرات عمومی ریشه‌ی crate.
- `src/error.rs`: `MacError` و تبدیل به `io::Error`.
- `src/topo.rs`: `MacTopo` برای تحلیل توپولوژی و جاسازی سطح‌خدمت، `MacClock`، `mono_now_ns`.
- `src/wake.rs`: پرچم بیداری مشترک و پیاده‌سازی بیدارسازی `EVFILT_USER` با `MacWake`.
- `src/kqueue.rs`: `MacPlatform`، `MacDriver`، `AuxDrain` و حلقه‌ی رویداد `kevent64`.
- `src/net.rs`: `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، کُدگذاری آدرس سوکت و انتظار برای آمادگی.
- `src/tcp.rs`: `TcpDriver`، اتصال `connectx`، ارسال/دریافت برداری، دریافت امانت‌دار و `sendfile`.
- `src/udp.rs`: `UdpDriver`، `MsghdrX`، پردازش دسته‌ای `recvmsg_x`/`sendmsg_x` و افت بسته‌به‌بسته.
- `src/uds.rs`: `UdsDriver`، کُدگذاری آدرس دامنه‌ی Unix و بازیابی مسیرهای مانده.
- `src/fs_pool.rs`: `FsPool`، رینگ تک‌تولیدکننده‌ی تک‌مصرف‌کننده، `FsOp`، `FsFuture`، `FsOutcome`.
- `src/fs.rs`: `MacFile`، `FsDriver` و `SendFileDriver`.
- `examples/wake_cancel.rs`: نمایش بیدارسازی میان‌رشته‌ای، تخلیه‌ی کمکی، ارسال موقت و بازیابی بیکار.

## کاربرد و رابط

نمونه‌ی کامل و قابل اجرای زیر متناظر با `examples/wake_cancel.rs` است:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one macOS loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS cannot pin a thread id, so placement asks for the QoS class of the
    // chosen core instead and adds a Mach cache-affinity hint beside it.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel event, so the sender keeps
    // ringing until one wake event was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // A base build stages no kernel change, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation releases the buffers a drained burst left behind.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### درایو پایه و بیدارسازی میان‌رشته‌ای

- `MacPlatform` پیاده‌سازی `Platform` است، `probe_topo` مقدار `MacTopo` را برمی‌گرداند و `new_driver` یک `Rc<MacDriver>` متصل به رشته‌ی فعلی و یک `MacWake` قابل انتقال میان‌رشته‌ای می‌سازد. `MacDriver::new` به‌عنوان جایگزین معادل در دسترس است.
- `MacDriver` پیاده‌سازی `IoDriver` است و `flush_submit`، `submit_wait`، `reclaim_idle` و `local_wake` را فراهم می‌کند. `submit_wait(None)` تا پایان، بیدارسازی یا سیگنال انتظار می‌کشد و `Some(d)` مدت انتظار را محدود می‌کند؛ زمان‌ماتی بیش از `i32::MAX` ثانیه بریده می‌شود.
- `MacDriver` دارای `cfg`، `kq_fd`، `wake_event_cnt`، `pending_change_cnt` و `register_aux_drain` است. با فعال‌شدن `net`، `ready_live_cnt` و `ready_seg_cnt` در دسترسند؛ با فعال‌شدن `fs`، `fs_pool_started` و `fs_pool` موجودند.
- `AuxDrain::drain` تعداد اقلام پردازش‌شده در دور جاری را برمی‌گرداند. `submit_wait` پیش از خواب و پس از بازگشت، هر دو بار منابع ثبت‌شده را خالی می‌کند، ازاین‌رو اقیمی که رشته‌ی اصلی وارد می‌کند نیازی به انتظار برای تایمر ندارند و اقیمی که سایر رشته‌ها وارد می‌کنند همراه با بیدارسازی می‌رسند.
- `MacWake` پیاده‌سازی `RemoteWake` است و `wake` در هر رشته‌ای قابل فراخوانی است. پس از بسته‌شدن دستگی، فراخوانی خنثی می‌شود؛ وقتی حلقه‌ی هدف در حال اجراست فقط پرچم مشترک تنظیم می‌شود و تنها در حالت بیکاری هدف، `EVFILT_USER` فعال می‌شود.

### کشف توپولوژی و ساعت

- `MacTopo` پیاده‌سازی `Topology` است و `hw.nperflevels` را به‌همراه `hw.perflevel{level}.logicalcpu` و `hw.perflevel{level}.physicalcpu` می‌خواند، سطح صفر را هسته‌ی عملکردی و بقیه را هسته‌های کم‌بُرد نشانه‌گذاری می‌کند؛ در غیاب این درخت، به `hw.logicalcpu`، `hw.ncpu` و `hw.physicalcpu` افت می‌کند.
- `pin_current` بر اساس نوع هسته، `QOS_CLASS_USER_INTERACTIVE` یا `QOS_CLASS_UTILITY` را تنظیم و با `thread_affinity_policy` برچسب همگرایی کش را می‌نویسد؛ `pin_verify` سیاست همگرایی را می‌خواند و در صورت عدم پشتیبانی از پرسش‌گری در هسته، از راهنمای سطح‌خدمت رشته‌ی فعلی استفاده می‌کند.
- `MacClock` پیاده‌سازی `Clock` است؛ `now_ns` و `mono_now_ns` هر دو مقدار `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` را می‌خوانند. این ساعت از commpage تأمین می‌شود، نمونه‌برداری وارد فراخوانی سیستمی نمی‌شود و در طول عمر فرایند تک‌نمایی باقی می‌ماند.
- ماژول `platform` صرفاً در ساخت macOS وجود دارد و `IS_NATIVE` همواره راست است.

### سوکت و بافر عمومی

نیاز به فعال‌سازی ویژگی `net`.

- `UnboundSock` توصیف‌گری را که هنوز متعلق به حلقه‌ای نیست، در بر می‌گیرد و `AsRawFd` و `AsFd` را پیاده‌سازی می‌کند؛ با `domain` و `sock_type` می‌توان خانواده‌ی پروتکل و نوع را بررسی کرد و بین هسته‌ها به‌صورت مقادیری جابه‌جا کرد.
- `MacSock` سوکتی است که توسط حلقه پذیرفته شده و `raw_fd`، `domain`، `sock_type` و `AsRawFd` را فراهم می‌کند. این نوع قابل انتقال میان‌رشته‌ای نیست و هنگام تخریب، خانۀ آمادگی را پس می‌دهد.
- `MacBufPool` دارای `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` و `mapped_byte_cnt` است؛ `MacManagedBuf` دارای `len`، `cap`، `is_empty`، `class` و `as_slice` و پیاده‌سازی `Deref<[u8]>`، `AsRef<[u8]>`، `IoBuf`، `IoBufMut` و `SetLen` را دارد.
- `MacDriver` رابط `NetDriver` را پیاده‌سازی می‌کند و `sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close` و `sock_drop` پیش‌فرض را فراهم می‌آورد. دسکریپتورهای نوپا به‌طور یکنواخت به حالت ناصرف‌شونده، `FD_CLOEXEC` و `SO_NOSIGPIPE` تنظیم می‌شوند و بر اساس `SockCfg`، استفادهٔ مجدد آدرس، `TCP_NODELAY`، بافرهای فرستنده/دریافت‌کننده و `IPV6_V6ONLY` اعمال می‌شود.
- کُدگذاری آدرس در `sin_len` یا `sin6_len` نوشته می‌شود؛ هنگام رمزگشایی، ابتدا راستی‌آزمایی می‌شود که طول کافی است تا خانواده‌ی آدرس و متغیر متناظر را پوشش دهد، سپس میدان‌ها خوانده می‌شوند.

### انتقال TCP و ارسال فایل

- با فعال‌سازی ویژگی `tcp`، `MacDriver` پیاده‌سازی `TcpDriver` را می‌کند: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown`.
- `tcp_connect_with` ترجیحاً `connectx` را فراخوانی و بسته‌ی نخست را هم‌زمان با SYN ارسال می‌کند؛ اگر هسته این فراخوانی را رد کند، به `connect` عادی به‌همراه ارسال افت می‌کند. پس از پایان اتصال ناهماهنگ، `SO_ERROR` موفقیت و ردشدن را از هم تفکیک می‌کند.
- ارسال/دریافت برداری از `readv` و `writev` استفاده می‌کند؛ 16 `iovec` یا کمتر روی ستک قرار می‌گیرد و بیشتر از آن به پشته منتقل و تحت محدودیت `IOV_MAX` است. `tcp_send_zc` در داروین مسیر بدون-کپی ندارد و همسان `tcp_send` عمل می‌کند.
- `tcp_recv_managed` راهنمای بایت‌های همراه رویداد آمادگی را می‌خواند، در صورت نیاز با `FIONREAD` و یک `MSG_PEEK` راستی‌آزمایی می‌کند، سپس بلوک کوچک‌ترین اندازه‌ی لازم از استخر را امانت می‌گیرد؛ اگر راهنما برنخورد، بلوک استخر را پس می‌دهد و دوباره به خواب می‌رود.
- با فعال‌سازی همزمان `fs` و `tcp`، `MacDriver::send_file_fd` و `SendFileDriver::send_file_raw` از `sendfile` برای جابه‌جایی بازه‌های فایل استفاده می‌کنند. هسته در `EAGAIN` یا قطع‌شدن توسط سیگنال نیز بایت‌های پیش‌رفته‌شده را می‌نویسد و حلقه بر اساس آن آفست را جلو می‌برد؛ درخواست صفر-طول پیش از فراخوانی مستقیماً بازگشت می‌کند.

### پردازش دسته‌ای UDP و ECN

نیاز به فعال‌سازی ویژگی `udp`.

- `MacDriver` پیاده‌سازی `UdpDriver` را می‌کند که شامل تنظیمات همگام (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، ارسال/دریافت تک‌بسته و دسته‌ای ناهماهنگ (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) و مسیرهای سریع غیر-مسدود (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`) است.
- سقف هر دسته 64 دیتاگرام است. `recvmsg_x` و `sendmsg_x` در نخستین استفاده با `dlsym(RTLD_DEFAULT, ...)` تحلیل و در سطح فرایند کش می‌شوند؛ در نبود نماد یا بازگشت `ENOSYS`، `ENOTSUP`، `EOPNOTSUPP` به `recvmsg` و `sendmsg` بسته‌به‌بسته افت می‌کند. در ساخت اشکال‌زدایی با تنظیم `HIO_MAC_UDP_NO_MSG_X` می‌توان مسیر افت را اجباری کرد.
- `MsghdrX` مطابق `struct msghdr_x` XNU تعریف شده و اثبات در زمان کامپایل، آفست هر میدان `msghdr` عمومی و اندازه و هم‌ترازی کل را به این ساختار قفل می‌کند.
- گیرنده با `IP_RECVTOS` یا `IPV6_RECVTCLASS` کلاس ترافیک هر بسته را می‌خواند و دو بیت پایینی را به‌عنوان کُدپُنت ECN می‌گیرد؛ `set_tos_ecn` به‌ترتیب در `IP_TOS` و `IPV6_TCLASS` می‌نویسد.
- ارسال دسته‌ای سوکت‌های اتصال‌شده ابتدا با `getpeername` طرف مقابل را می‌خواند و بسته‌به‌بسته مقایسه می‌کند؛ در عدم تطبیق `EISCONN` گزارش می‌شود تا از نادیده‌گرفتن خاموش مقصد در مسیر سریع `sendmsg_x` جلوگیری شود.
- `set_gro` درخواست را پذیرا می‌شود ولی ادغامی انجام نمی‌دهد و `gso_max_seg` مقدار 1 را برمی‌گرداند؛ `udp_send_gso` هر بخش را به‌عنوان دیتاگرام مستقل به فراخوانی دسته‌ای سپرده می‌کند.

### سوکت دامنه‌ی Unix

نیاز به فعال‌سازی ویژگی `uds`.

- `MacDriver` پیاده‌سازی `UdsDriver` را می‌کند و `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و `uds_shutdown` را فراهم می‌کند.
- مسیر باید مسیر غیر-خالی سیستم‌پایه باشد: نام انتزاعی با بایت نخست NUL رد می‌شود، NUL داخلی و مسیر به‌همراه NUL پایانی که در طول `sun_path` جا نمی‌شوند نیز خطا تولید می‌کنند؛ هنگام کُدگذاری `sun_len` نوشته می‌شود و طول باید خانواده‌ی آدرس، مسیر و NUL پایانی را پوشش دهد.
- `uds_bind` در مواجهه با `EADDRINUSE` ابتدا با یک پروب دیتاگرامی به آن مسیر متصل می‌شود: تنها اقیمی که هنوز فایل سوکت هستند و `ECONNREFUSED` برمی‌گردانند (اقیم‌های مانده) حذف و دوباره تلاش می‌شود؛ گوش‌دهنده‌های فعال، فایل‌های عادی، پوشه‌ها و پیوندهای نمادین دست‌نخورده باقی می‌مانند.

### عملیات فایل و استخر دیسک

نیاز به فعال‌سازی ویژگی `fs`.

- `MacFile` دارای `raw_fd`، `AsRawFd` و `Debug` است. توصیف‌گر با `Rc<OwnedFd>` نگهداری می‌شود، عملیات‌های در حال اجرا کلن خود را دارند و پس از لغو future و رهاشدن دستگی، آخرین دارنده آن را می‌بندد.
- `FsPool` توسط `MacDriver::fs_pool` بر-اساس-درخواست راه‌اندازی می‌شود. `submit` یک `FsFuture` برمی‌گرداند، `submit_batch` یک `Vec<FsFuture<R>>` به ترتیب ورودی و خروجی هر دو `(FsOutcome, R)` است؛ `live_slot_cnt`، `in_flight_cnt`، `skipped_cancel_cnt` و `worker_qos` برای مشاهده در دسترسند.
- `FsOp` دارای `nop` و `callback` و سازنده‌های ناامن `read_at` و `write_at` است که از فراخواننده می‌خواهد ماندگاری توصیف‌گر و بافر را تضمین کند. هنگامی‌که future زودتر رها شود، بر اساس پرچم لغو خانۀ رینگ کوتاه‌سازی می‌شود و بار رهاشده در کنار خانه توقف می‌کند تا رشته‌ی اصلی هنگام تخلیه رویدادهای تکمیل آن را آزاد کند.
- بین هسته و رشته‌ی کاری دو رینگ تک‌تولیدکننده‌ی تک‌مصرف‌کننده‌ی 256 خانگی وجود دارد و هر دو شاخص یک خط کش 128 بایتی را اشغال می‌کنند؛ رشته‌ی کاری پیش از خواب و رشته‌ی اصلی پیش از بیدارکردن، هر دو بارلیه‌ی `SeqCst` را اجرا می‌کنند تا از تغییر ترتیب ذخیره و بار در ARM64 که بیدارسازی را از دست بدهد جلوگیری شود. رشته‌ی کاری panic عملیات را به‌مباری می‌کند و تکمیل خطا را منتشر می‌سازد تا خانۀ رینگ برای همیشه گم نشود.
- `MacDriver` رابط `FsDriver` را پیاده‌سازی می‌کند: `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، `file_drop` پیش‌فرض، همچنین `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- در داروین `O_DIRECT` وجود ندارد؛ `direct_supported` راست برمی‌گرداند و هنگام باز شدن، کش یکپارچه‌ی این توصیف‌گر با `F_NOCACHE` غیرفعال می‌شود و رد این راهنما باعث شکست بازشدن می‌کند؛ `no_cache` صرفاً تا حد ممکن کش را غیرفعال می‌کند. خواندن/نوشتن عادی به‌ترتیب با `pread` و `pwrite` به رشته‌ی کاری سپرده می‌شوند و طول هر بار بیش از `i32::MAX` نیست؛ دستگی‌های دارای `O_APPEND` از `write` استفاده می‌کنند زیرا XNU در `pwrite` معنای پیوستن را رد می‌کند.
- `SyncMode::Data` و `SyncMode::Barrier` در `file_sync` از `F_BARRIERFSYNC` و `SyncMode::Full` از `F_FULLFSYNC` استفاده می‌کنند؛ در صورت عدم پشتیبانی حجم از دستور متناظر، به `fsync` افت می‌شود. `fs_sync_dir` پوشه را با `O_DIRECTORY` باز و `F_FULLFSYNC` را اجرا می‌کند.
- `file_alloc` با `F_PREALLOCATE` و `F_PEOFPOSMODE` تا انتها‌ی هدف رزرو می‌کند، ابتدا پیوستگی را می‌خواهد و در صورت شکست، پیوستگی را برمی‌دارد و دوباره تلاش می‌کند؛ `file_advise` با `F_RDAHEAD` پیش‌خوانی سری را روشن/خاموش می‌کند و `Advise::DontNeed` مستقیماً بازگشت می‌کند.

### ساخت تکاملی غیر-macOS

در هدف‌های غیر-macOS، ماژول‌های درایو، شبکه و فایل ترجمه نمی‌شوند و صرفاً `MacError` و `From<MacError> for io::Error` صادر می‌شوند و ماژول `platform` نیز موجود نیست. ازاین‌رو بَحثگاهِ بالادست می‌تواند ترجمه و بررسی بین‌پلتفرمی را در محیط‌هایی مانند Linux و Windows به پایان برساند.
