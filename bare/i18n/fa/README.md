# hio_bare

بک‌اندهای bare-metal و unikernel برای hio. این بک‌اند به‌جای فراخوانی‌های سیستم‌عامل، از یک `BarePlatHook` استفاده می‌کند که کد سطح برد فراهم می‌آورد: ساعت یکنواخت، انتظار کوتاه با `sevl`/`wfe`، خواب طولانی با `wfi` و وقفه بین‌هسته‌ای، و همچنین دو حلقه تکمیل برای دستگاه بلوکی و کارت شبکه. قابلیت‌های حوزه‌ای مانند شمارش ولوم‌ها، پایش مونت، حافظه مشترک، جداسازی تسک‌ها، کنسول و سیگنال‌ها نیز از طریق قلاب‌های حوزه‌ای قابل‌اتصال افزوده می‌شوند و نیازی نیست همه دستگاه‌ها در یک رابط واحد جا داده شوند.

راننده فقط به `core` و `alloc` وابسته است و روی `target_os = "none"` مستقیماً کامپایل می‌شود. ارسال (submit) همچنان در اختیار رشتهٔ حلقه است: runtime توصیف‌کننده‌ها را از صف ارسال می‌گیرد و دستگاه را برنامه‌ریزی می‌کند؛ پس از تکمیل، دستگاه `BareDoneItem` را به حلقهٔ تکمیل هوک برمی‌گرداند. هوک تنها عملیات سمت قطعِ بدون تخصیص حافظه و بدون قفل مسدودکننده انجام می‌دهد. هوک‌های دامنه‌ای به‌صورت همگام روی هستهٔ مالک اجرا می‌شوند، ممکن است به‌طور موقت قفل سطح بورد را در اختیار داشته باشند، اما نباید مسدود شوند یا به خواب بروند.

## ویژگی‌های کلیدی

- دو حلقهٔ ارسال و دو حلقهٔ تکمیل: درخواست‌های بلک و شبکه جداگانه صف‌بندی می‌شوند؛ کد سطح بورد توصیف‌کننده‌ها را به‌صورت صفی دریافت می‌کند و سمت قطع، تکمیل را بر اساس کلید slot برمی‌گرداند.
- رشد slot table بر اساس نیاز: هنگام راه‌اندازی راننده، slot رزرو نمی‌شود؛ ظرفیت با اولین نوشتن به‌صورت page‌ای تا سقف `sq_cap` رشد می‌کند و آدرس slot در کل چرخهٔ عمر توصیف‌کننده ثابت می‌ماند.
- شمارهٔ نسل (generation) برای جلوگیری از بازچرخانی: هنگام آزادسازی slot، نسل افزایش می‌یابد؛ تکمیل‌های دیرهنگام پس از لغو task به‌دلیل عدم تطابق نسل به‌عنوان تکمیل کهنه (stale) شمارش می‌شوند و با slot بازچرخانی‌شده برخورد نمی‌کنند.
- بیداری بدون از‌دست‌دادن: پیش از خواب، در همان critical section، نسل بیداری و شمارندهٔ تکمیل‌ها رااریکایی می‌کند؛ انتظار کوتاه با `sevl`/`wfe` و انتظار طولانی با `wfi` به‌علاوهٔ قطع بین‌هسته‌ای.
- ویژگی‌های متعامد (orthogonal): `fs`، `net`، `watch`، `shm`، `proc`، `tty`، `signal` هرکدام مستقلند؛ پیش‌فرض همه خاموش است و می‌توان ترکیب دلخواه را روی `aarch64-unknown-none` و `x86_64-unknown-none` کامپایل کرد.
- هوک‌های قابل‌تعویض حوزه‌ای: `BareBlkVolumeHook`، `BareShmHook`، `BareProcHook`، `BareConsoleHook`، `BareSignalHook` از طریق `BareDriver::set_*_hook` نصب می‌شوند؛ در صورت نبودن هوک، قابلیت متناظر مقدار `Unsupported` را برمی‌گرداند و `cap()` نیز آن قابلیت را غیرفعال می‌کند.
- اعتبارسنجی مالکیت handle: دستگیره‌های watch بر mount و watch بر سیگنال، شناسهٔ مالک را همراه دارند؛ اگر به رانندهٔ دیگری سپرده شوند، `InvalidInput` برمی‌گردانند و روی slot های بی‌ربط دستبرد نمی‌زنند.
- بدون وابستگی به کتابخانه استاندارد: خطاهای داخلی درایورها، `Display` را به‌صورت دستی پیاده‌سازی می‌کنند و به `hio_trait::IoError` تبدیل می‌شوند، در حالی که کد وضعیت اصلی دستگاه حفظ می‌شود؛ قلاب‌های حوزه‌ای مستقیماً `IoResult` برمی‌گردانند و رابط عمومی، enumهای خطای داخلی را افشا نمی‌کند.

## چیدمان فایل‌ها

| فایل                   | محتوا                                                                |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | خروجی ماژول‌ها و رابط عمومی.                                         |
| `src/hook.rs`            | `BarePlatHook`، `BareDoneItem` و `BareNullHook` قابل‌انتقال.         |
| `src/driver.rs`          | `BareDriver`، `BarePlatform`، `BareTopo`، `BareWake` و جدول slot.   |
| `src/future.rs`          | task عملیاتی در انتظار تکمیل: state، نتیجهٔ ثابت‌طول، بافر خواندن و بافر نوشتن. |
| `src/error.rs`           | طبقه‌بندی خطاهای داخلی و رمزگشایی state تکمیل.                       |
| `src/event_queue.rs`     | صف رویداد مشترک mount، directory و کنسول.                              |
| `src/op.rs`              | opcode توصیف‌کننده، بیت‌های option و بیت‌های flag تکمیل.             |
| `src/fs.rs`              | پیاده‌سازی `FsDriver` و `BareFile`.                                  |
| `src/fs_bulk.rs`         | پیاده‌سازی `FsBulkDirDriver`: دایرکتوری حجمی و اطلاعات volume.      |
| `src/net.rs`             | پیاده‌سازی `NetDriver`، `BareSock`، `BareUnboundSock` و `BareBufPool`. |
| `src/watch.rs`           | پیاده‌سازی `WatchDriver`، `BareDirWatch` و صف رویداد دایرکتوری.     |
| `src/mount.rs`           | پیاده‌سازی `MountWatchDriver`، `BareMountWatch` و صف رویداد hot-plug. |
| `src/shm.rs`             | پیاده‌سازی `ShmDriver` و `BareShmRegion`.                             |
| `src/proc.rs`            | پیاده‌سازی `ProcSpawnDriver` و استعلام state خروج.                   |
| `src/tty.rs`             | پیاده‌سازی `TtyDriver`، `BareRawGuard` و صف رویداد کنسول.           |
| `src/signal.rs`          | پیاده‌سازی `SignalDriver`، `BareSignal` و ارسال bitmap قطع.           |
| `tests/bare_sim.rs`      | شبیه‌سازی قطعی: تزریق تکمیل، قطع بین‌هسته‌ای، انقضا و لغو.         |
| `tests/bare_ext_sim.rs`  | شبیه‌سازی هوک‌های دامنه‌ای: شمارش volume، mount، صفحهٔ اشتراکی، task، کنسول و سیگنال. |

## استفاده و رابط

کد سطح بورد ابتدا هوک را پیاده‌سازی می‌کند، سپس راننده را به رشتهٔ حلقه می‌سپارد:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// اسکلت هوک سطح بورد: هر متد، سخت‌افزار متناظر را می‌خواند یا رانندهٔ آن را اجرا می‌کند.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // خواندن تایمر سطح بورد
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // برانگیختن sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // بازبررسی نسل بیداری، سپس wfi یا hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // برانگیختن قطع بین‌هسته‌ای
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // انتقال تکمیل‌های بلکِ در انتظار به out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // انتقال تکمیل‌های شبکه‌ایِ در انتظار به out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // رشتهٔ حلقه ابتدا توصیف‌کننده‌های موقت را تخلیه می‌کند، با آن‌ها دستگاه را برنامه‌ریزی می‌کند، سپس منتظر تکمیل یا بیداری بین‌هسته‌ای می‌ماند.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // برنامه‌ریزی دستگاه بلک با item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` یک `Arc<dyn BarePlatHook>` می‌پذیرد؛ کد سطح بورد می‌تواند handle همان هوک را برای تزریق قطع نگه داشته باشد، در حالی که رشتهٔ حلقه همچنان `Rc<BareDriver>` را در اختیار دارد.

### راننده

- `new` / `new_on`: راننده و handle بیداری را بر اساس `DriverCfg` می‌سازد؛ پیش‌فرض پردازندهٔ منطقی صفر است.
- `with_shared_hook`: راننده را با هوک اشتراکی می‌سازد تا سمت بورد ورودی قطع را حفظ کند.
- `now_ns`: ساعت monotonic سطح بورد را می‌خواند و همزمان `Clock` را برآورده می‌کند.
- `flush_submit`: توصیف‌کننده‌های موقت را به صف ارسالِ قابل‌دریافت منتقل می‌کند؛ وقتی `submit_all` false باشد، هر بار حداکثر 32 مورد منتقل می‌شود.
- `drain_blk_submit_li` / `drain_net_submit_li`: توصیف‌کننده‌ها را بر اساس نوع دستگاه می‌کَنَد و تعداد نوشتن‌شده را برمی‌گرداند.
- `submit_wait`: ابتدا ارسال می‌کند، سپس هر دو حلقهٔ تکمیل را خالی می‌کند؛ در نبود تکمیل، بر اساس انقضا وارد انتظار کوتاه یا `wfi` می‌شود و اگر با قطع بین‌هسته‌ای بیدار شود، صفر برمی‌گرداند.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: شمارش slot در حال پرواز، تکمیل کهنه، تکمیل جمع‌آوری‌شده، توصیف‌کنندهٔ موقت و توصیف‌کنندهٔ قابل‌دریافت.
- `local_wake`: `BareWake` اشاره‌گر به این حلقه را برمی‌گرداند.

### پلتفرم و توپولوژی

- `BarePlatform<H>` رابط `Platform` را پیاده‌سازی می‌کند: `probe_topo` یک `BareTopo` تک‌هسته برمی‌گرداند و `new_driver` هوک را با `H::default()` می‌سازد؛ بوردی که پارامترهای اجرایی نیاز دارد مستقیماً `BareDriver::new_on` را استفاده می‌کند.
- `BareTopo::with_core_cnt` هسته‌های همگن عملکردی می‌سازد، `with_cpu_li` جدول پردازندهٔ همراه بورد را می‌پذیرد؛ `pin_current` هستهٔ فعلی را ثبت می‌کند و `pin_verify` ثبت را کنترل می‌کند.
- `BareWake` رابط `RemoteWake` را پیاده‌سازی می‌کند: `wake` نسل بیداری را افزایش داده و قطع بین‌هسته‌ای را برمی‌انگیزد؛ `wake_from_core` وقتی هستهٔ مبدأ همان هستهٔ مالک باشد، از `sev` استفاده می‌کند.

### سیستم فایل

با فعال‌سازی `fs`، `FsDriver` پیاده‌سازی می‌شود؛ نوع handle `BareFile` است و `Cap::direct_io` true می‌باشد.

- open، read، write، sync، تغییر طول، پیش‌تخصیص، پیشنهاد دسترسی و close همگی از صف ارسال بلک عبور می‌کنند؛ بافرها و مسیرها تا پیش از تکمیل در اختیار task هستند.
- `file_stat` و `fs_stat`، `FileStat` را از بافر نتیجهٔ slot که دستگاه نوشته است، کپی می‌کنند؛ بافر نتیجه 128 بایت ثابت دارد.
- `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename` و `fs_sync_dir` تنها status برمی‌گردانند.
- `fs_read_dir` مقدار `Unsupported` برمی‌گرداند: رکوردهای دایرکتوری نام فایل با طول متغیر دارند و ABI توصیف‌کنندهٔ ثابت‌طول نمی‌تواند آن‌ها را بیان کند؛ بورد باید فرمت رکورد خودش را داشته باشد.

### شبکه

با فعال‌سازی `net`، `NetDriver` پیاده‌سازی می‌شود.

- `sock_open` شمارهٔ socket را تخصیص داده و توصیف‌کنندهٔ کنترل را به صف ارسال شبکه تحویل می‌دهد؛ بیت‌های option در ماژول `op` هستند؛ `sock_adopt` handle غیرمتصل را به `BareSock` متعلق به حلقه تبدیل می‌کند.
- `buf_pool_new` یک `BareBufPool` برمی‌گرداند و تعداد chunk و حجم هر chunk (برحسب بایت) را ثبت می‌کند؛ اگر تعداد chunk یا حجم هر chunk صفر باشد، رد می‌شود. `ManagedBuf` از نوع `Vec<u8>` است.
- `sock_close` از حلقهٔ تکمیل شبکه عبور می‌کند و پس از تکمیل، handle را بازگردانی می‌کند.

### نظارت

با فعال‌سازی `watch`، `WatchDriver` پیاده‌سازی می‌شود.

- `dir_watch_open` مسیر و بیت‌های فیلتر را ذخیره می‌کند و فیلتر خالی را رد می‌کند؛ بورد پس از دریافت تغییرات دایرکتوری در رشتهٔ حلقه، `inject_dir_event` را فراخوانی می‌کند و راننده رویداد را latch کرده و task متناظر را بیدار می‌کند.
- هنگام از بین رفتن (destructor) handle نظارت، رویدادها و منتظرانِ خودش پاک می‌شوند؛ حتی اگر `dir_watch_close` صریحاً فراخوانی نشده باشد، چیزی باقی نمی‌ماند.
- `dir_watch_next` در یک فراخوانی، تمام رویدادها را از آن watcher برمی‌دارد؛ هنگام لغو task فقط منتظران پاک می‌شوند و رویدادی باقی نمی‌ماند.
- `dir_watch_close` idempotent است؛ رویدادهای پس از بستن نادیده گرفته می‌شوند و انتظارهای بعدی `Closed` برمی‌گردانند.
- `proc_wait_exit` و `raw_fd_wait` از حلقهٔ تکمیل شبکه عبور می‌کنند و به‌ترتیب state خروج و flag آمادگی را رمزگشایی می‌کنند؛ اگر هم‌زمان `proc` فعال باشد و هوک نصب شده باشد، `proc_wait_exit` ابتدا از `BareProcHook::wait_exit` سؤال می‌کند و اگر هوک `Unsupported` برگرداند، به حلقهٔ تکمیل بازمی‌گردد.

### هوک‌های دامنه‌ای

همه‌ی هوک‌های حوزه‌ای به‌صورت `&'static dyn` در درایور ذخیره شده و از طریق `set_*_hook` نصب می‌شوند. هوک‌های نصب‌نشده باعث می‌شوند فراخوانی متناظر مقدار `Unsupported` را برگرداند و `IoDriver::cap()` بیت متناظر را صفر می‌کند؛ ثابت `CAP` همچنان ویژگی‌های زمان کامپایل را منعکس می‌کند.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` و `volume_info`، `FsBulkDirDriver` را پشتیبانی می‌کنند؛ `mount_list` snapshot اولیه را برای mount watch فراهم می‌کند. رکوردهای دایرکتوری مستقیماً از لایهٔ volume read-only سطح بورد تولید می‌شوند و از توصیف‌کنندهٔ بلک عبور نمی‌کنند.
- `MountWatchDriver` (`watch`): `mount_watch_open` در اولین باز شدن، با هوک snapshot seed می‌کند؛ بورد با `inject_mount_event` رویداد hot-plug را گزارش می‌دهد و راننده snapshot را به‌روزرسانی و task منتظر را بیدار می‌کند. اگر انباشت هر watcher بیش از 8 مورد شود، به یک مورد `Overflow` جمع می‌شود و فراخوان باید `mount_list` را دوباره بخواند. handle شناسهٔ مالک را همراه دارد و سپردن به رانندهٔ دیگر، `InvalidInput` برمی‌گرداند.
- `BareShmHook` (`shm`): `shm_alloc` از pool صفحه‌های فیزیکی رزروشده، آدرس پایهٔ mapping مستقیم و handle فیزیکی را برمی‌گرداند؛ راننده alignment و طول را اعتبارسنجی می‌کند و هنگام از بین رفتن `BareShmRegion`، سهمیه با `shm_free` بازگردانده می‌شود. alignment پیش‌فرض 4 KiB است و `shm_create_aligned` تا 16 KiB پشتیبانی می‌کند؛ `shm_from_raw` با `shm_adopt` منطقهٔ منتقل‌شده را می‌پذیرد و پیش‌فرض `Unsupported` برمی‌گرداند.
- `BareProcHook` (`proc`): `spawn` pid و handle لوله‌های جریان استاندارد را برمی‌گرداند، `signal` یک `ProcSignal` تحویل می‌دهد و `wait_exit`، `ProcExitStatus` را گزارش می‌کند؛ `proc_wait_status` استعلام state خروج را در اختیار قرار می‌دهد.
- `BareConsoleHook` (`tty`): `info` مقدار `TtyInfo` را برمی‌گرداند و `set_raw` حالت raw پیش از تغییر را برمی‌گرداند؛ `BareRawGuard` هنگام از بین رفتن، آن state را به‌دقت بازگردانی می‌کند و nested شدن امن است. بورد با `inject_tty_event` رویداد کلید، abort key یا تغییر اندازهٔ پنجره را گزارش می‌دهد و `tty_next_event` task منتظر را بیدار می‌کند.
- `BareSignalHook` (`signal`): برنامهٔ سرویس‌دهندهٔ قطع فقط بیت‌های bitmap اتمی را تنظیم می‌کند و `take_pending` روی هستهٔ حلقه، pending را خالی می‌کند؛ راننده هر سیگنال را روی watcherی که آن را درخواست کرده latch کرده و task را بیدار می‌کند؛ سیگنال‌های تکراری ادغام می‌شوند. `inject_signal`/`inject_signal_set` برای تحویل مستقیم توسط رشتهٔ حلقه در دسترس هستند. handle watcher نیز مالکیت را اعتبارسنجی می‌کند و handle خارجی، `InvalidInput` برمی‌گرداند.

## ABI توصیف‌کننده

`BareSubmitItem` توصیف‌کنندهٔ 12 فیلدی با `#[repr(C)]` است (شامل فیلد `_pad` برای padding صریح)؛ `slot_key` صفر یعنی فقط کنترل انجام می‌شود و تکمیلی جمع‌آوری نمی‌شود. ماژول `op` opcode های پایدار را ارائه می‌دهد:

- عملیات فایل از 1 تا 16، عملیات شبکه 32 و 33، عملیات نظارت 48 و 49.
- `flag` گزینه‌های open، سطح sync، پیشنهاد دسترسی یا جهت readiness را حمل می‌کند؛ `handle`، handle فایل، socket، watcher یا process است؛ `off` و `arg0`، `arg1` مقدار offset و اسکالرهای تکمیلی را حمل می‌کنند؛ `addr` و `len` ورودی را توصیف می‌کنند و `out_addr` و `out_len` خروجی ثابت‌طول را.

`BareDoneItem` رکورد 16 بایتی با `#[repr(C)]` است: `slot_key` به slot اشاره می‌کند، `res` تعداد بایت، handle یا status منفی است و `flag`، flag readiness یا exit است. status منفی به `IoError` نگاشت می‌شود و کد خام حفظ می‌گردد.

