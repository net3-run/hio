# hio

فاسادِ زمان اجرای ناهمگام تک‌رشته‌ای به‌ازای هر هسته. برنامه فقط به همین یک crate وابسته است؛ بک‌اند پلتفرم در زمان کامپایل به‌صورت ایستا انتخاب می‌شود: Linux از io_uring یا epoll، macOS از kqueue، Windows از IOCP و bare metal از حلقهٔ تکمیل ارائه‌شده توسط برد استفاده می‌کند.

نام بسته و نام کتابخانه هر دو `hio` است. نمادهای سیم‌کشی مانند گروه‌های زمان‌بندی، برچسب‌های نوع کانال و تبدیل kTLS با `#[doc(hidden)]` علامت‌گذاری می‌شوند؛ قراردادهای بک‌اند مانند `DriverCfg` و `PollMode` از این پس از طریق `hio::r#trait` افشا می‌شوند، و سطح عمومی بر پایهٔ ماژول‌های زیر است.

هر لایه به‌درخواست فعال می‌شود: شبکه (TCP/UDP/UDS)، فایل، DNS، TLS، کلاینت HTTP، سیگنال، تایمر، برنامه‌ریزی بین‌هسته‌ای و کانال. نه دزدکاریِ جهانیِ کار وجود دارد و نه حالت مشترک بین‌هسته‌ای؛ هر هسته درایور، استخر بافر و صف وظایفِ خود را دارد و همکاری بین‌هسته‌ای فقط از طریق پیام و بیدار کردن صورت می‌گیرد.

## ویژگی‌های محوری

- وابستگی واحد: اپلیکیشن تنها `use hio::...` را می‌نویسد؛ بک‌اند و بسته‌های حوزه از طریق ویژگی‌ها به‌صورت ایستا مونتاژ می‌شوند و انتخاب پلتفرم به هر فراخوانی منتقل نمی‌شود.
- انحصارِ هسته‌ای: یک `Runtime` یک هسته را درایو می‌کند، وظایف `Send` را لازم ندارند، و درایور، استخر بافر و صف‌ها هرگز بین رشته‌ای نیستند.
- نام‌های مستعار ایستای پلتفرم: `PlatPlatform`، `PlatDriver` و `PlatTopo` در زمان کامپایل به سیستم هدف مقید می‌شوند، و کد کسب‌وکار بر همین اساس تک‌ریختی (monomorphize) می‌شود؛ `PlatWake` هندلِ بیدارباشی است که `local_wake` برمی‌گرداند.
- پله‌های سخت‌افزاری: `RuntimeBuilder` بر اساس پیش‌تنظیم و شناسایی سخت‌افزاری عمق حلقه، روش انتظار و سقف استخر مسدودکننده را استنتاج می‌کند؛ `Runtime::profile` مقادیر مؤثر واقعی را گزارش می‌دهد.
- ورودی دوگانه‌حالت: `Runtime::block_on` برای هدایت دستی است؛ `#[hio::main]` و `#[hio::test]` در زمان کامپایل ورودی تک‌هسته یا چند‌هسته متقارن را مونتاژ می‌کنند.
- ویژگی‌های متعامد: شبکه، فایل، DNS، TLS، HTTP، سیگنال، کانال و شبکهٔ بین‌هسته‌ای هرکدام دروازه‌بندی جداگانه دارند و لایه‌های غیرفعال به نمودار وابستگی نمی‌آیند.
- رُخسِ برهنه: با `target_os = "none"` از طریق `#![no_std]` + `alloc` کامپایل می‌شود، انواع حوزهٔ کاربرد حفظ می‌شوند و `Runtime` اختصاصی میزبان حذف می‌گردد.

## کاربرد و رابط

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // ساخت پشتهٔ ناهم‌زمان تک‌هسته؛ حلقهٔ رویداد به رشتهٔ فعلی متصل است.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // وظیفه نیازی به Send ندارد و می‌تواند حالت‌های تک‌رشته‌ای مانند Rc و RefCell را به‌دامن بگیرد.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### پشتهٔ ناهم‌زمان تک‌هسته

`Runtime::new` با پیکربندی پیش‌فرض ساخته می‌شود؛ برای تعیین بک‌اند، پله یا پیوند به هسته از `RuntimeBuilder` استفاده کنید.

- `RuntimeBuilder::new`: پیش‌فرض `Backend::Auto`، `ProfilePreset::Balanced`، بدون پیوند به هسته.
- `backend`: `Auto`، `IoUring`، `Epoll`، `Kqueue` و `Iocp`؛ در صورت مشخص کردن حلقه‌ای که پلتفرم فعلی آن را پشتیبانی نمی‌کند، `build` مقدار `Unsupported` برمی‌گرداند.
- `preset` / `profile`: انتخاب پله یا نصب مستقیم `HardwareProfile` استنباط‌شده.
- `pin_cpu` / `pin_li` / `numa_local`: پیوند به یک هستهٔ منطقی، مجموعه‌ای از هسته‌ها یا نزدیک‌ترین گرهٔ NUMA.
- `tick_ns`، `sq_cap`، `cq_mult`، `fixed_fd_cap`، `submit_all`: گامِ چرخ زمانی و هندسهٔ حلقه.
- `build`: ساخت `Runtime`؛ استعلامات یا ثبت‌هایی که توسط هستهٔ سیستم‌عامل رد شوند، پس‌میزان می‌شوند و `profile` به‌طور صادقانه گزارش می‌دهد.

`Runtime` فراهم می‌کند:

- `block_on`: در رشتهٔ فعلی یک future را درایو می‌کند و در حین ورود، بافت درایور فعال را نصب می‌کند.
- `spawn` / `spawn_in`: وظیفه‌های `!Send` را در گروه زمان‌بندی همین هسته صف‌بندی می‌کنند و یک `JoinHandle` قابل انتظار برمی‌گردانند؛ گروه زمان‌بندی و اجزای تنظیم سهمیه از `hio::rt::tuning` گرفته می‌شوند.
- `spawn_blocking`: بستهٔ مسدودکننده را به استخر رشته‌های کاریِ آکسته‌شدهٔ همین هسته می‌سپارد.
- `set_group_share` / `group_share`: تنظیم سهم انصافِ گروه برنامه‌ریزی.
- `driver`، `cap`، `profile`، `backend`، `pinned_cpu`، `local_wake`، `core_state`: خواندن درایور، قابلیت‌ها، پله و هندل بیدارکنندهٔ همین هسته.
- `current_driver` / `try_current_driver`: بازیابی درایور هستهٔ فعلی از درون پشته.

### سیگنال‌ها و Ctrl+C

`hio::signal` جریان سیگنال، انتظار یک‌بار مصرف، بازبارگذاری و قفل بستن، و همچنین ورودی Ctrl+C که به‌صورت ضمنی به زمان‌اجرای جاری متصل است را در دسترس قرار می‌دهد. `ShutdownFlag` سیگنال Ctrl+C (و `watch_ctrl_c_shutdown` نیز `SIGTERM` در یونیکس را شامل می‌شود) را در قفلی ثبت می‌کند که می‌تواند بین هسته‌ها به اشتراک گذاشته شود؛ حلقه‌های فریمی که امکان انتظار ندارند، کافی است بین هر فریم `hit` را بررسی کنند.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // فراخوانی خارج از زمان‌اجرا خطا برمی‌گرداند و دیگر به false جمع نمی‌شود.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // ترمینال را بازیابی می‌کند، خلاصه‌ای چاپ می‌کند و سپس خارج می‌شود.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: قفل را ایجاد، بررسی، خواندن نوع سیگنال، تنظیم دستی و بازنشانی می‌کنند.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: در زمان‌اجرای جاری به‌ترتیب به سیگنال‌های Ctrl+C و خاموشی گوش می‌دهند، رویداد ارسال را در قفل موجود ثبت می‌کنند و یک `SignalWatch` بک‌اند برمی‌گردانند؛ فراخوانی خارج از زمان‌اجرا خطا برمی‌گرداند.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: هنگام اولین ارسال، یک فراخوانی بازگشتی را یک‌بار اجرا می‌کنند؛ وظیفه همچنان متعلق به زمان‌اجرای جاری می‌ماند.

`SignalWatch` هنگام دور انداخته شدن فقط دستگیره را آزاد می‌کند و وظیفهٔ گوش‌دادن همچنان همراه زمان‌اجرا زنده می‌ماند؛ برای لغو باید `abort` آن را فراخوانی کنید.

### بافرهای ثابت

`hio::fs` خواندن/نوشتنِ بافرهای ثبت‌شده را که بک‌اند از پیش پیاده‌سازی کرده است در معرض دید قرار می‌دهد، و فراخواننده نیازی ندارد نوع‌های `io_uring` را نام ببرد:

- `fixed_buf`: آیا درایور فعلی بافرهای ثبت‌شده را پین می‌کند؛ `epoll`، `kqueue` و IOCP مقدار `false` برمی‌گردانند، و bare metal این مجموعه از نماها (facadeها) را ارائه نمی‌کند.
- `register_buf_li` / `unregister_buf_li`: یک بازهٔ حافظهٔ پیوسته را به‌عنوان بافر ثابت ثبت می‌کنند؛ در طول دورهٔ ثبت، آزادسازی یا تخصیص مجدد این حافظه مجاز نیست.

پس از ثبت، `read_at` / `write_at` معمولی وقتی کل بافر درون یکی از شکاف‌های ثبت‌شده قرار می‌گیرد به‌طور خودکار به `READ_FIXED` / `WRITE_FIXED` تغییر مسیر می‌دهند؛ بافرهایی که بیرون بیفتند مسیر عادی را ادامه می‌دهند. انتقال‌های ثابت همچنان مالکیت بافر را حمل می‌کنند؛ وقتی future لغو می‌شود، درایور بافر را تا تکمیل نگه می‌دارد، بنابراین هیچ رابط اضافی مبتنی بر اشاره‌گر خام لازم نیست. دلیل رایج شکست ثبت، سهمیهٔ locked-memory کرنل است؛ در این حالت `fixed_buf` همچنان `true` است و فراخواننده باید بر اساس مقدار بازگشتی `register_buf_li` تصمیم بگیرد که ثبت را ادامه دهد یا نه. `unregister_buf_li` از نوع `unsafe` است: لغو ثبت فقط پس از تکمیل همهٔ انتقال‌های ثابت مجاز است.

### چندهسته و ورودی‌های ماکرو

`run_each` برای هر هسته یک `Runtime` متصل‌شده ایجاد می‌کند، روی همان بسته‌بند به‌صورت متقارن اجرا می‌شود و در نهایت نتایج را به ترتیب شمارهٔ هسته جمع‌آوری می‌کند.

```rust
use hio_trait::Placement;

// هر چهار هسته شاخصِ خود را برمی‌گرداند.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` و `#[hio::test]` توسط [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) تحت ویژگی `macro` بازتوزیع می‌شوند. پیش‌فرض `mode = "master"` است؛ هنگامی که `mode = "each"` باشد، هر هسته یک نسخه اجرا می‌کند و مقدار هستهٔ ۰ برگردانده می‌شود.

```rust
use std::io;

// مونتاژِ ایستأ ورودی تک‌هسته در زمان کامپایل.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### سرور HTTP

با فعال شدن ویژگی `srv`، ماژول `hio::srv`، `hio_srv` را به درایور پلتفرم جاری متصل می‌کند و `Server::bind` و `with_ctrl_c` را با دریافت ضمنی زمان‌اجرای جاری فراهم می‌کند:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // آدرس گوش‌دادن روی هستهٔ زمان‌اجرا متصل می‌شود و قفل Ctrl+C نیز همراه آن نصب می‌شود.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: به هستهٔ زمان‌اجرای جاری، هستهٔ شبکهٔ صریح یا سوکتی که در حال گوش‌دادن است متصل می‌شوند.
- `with_ctrl_c`: نظارت Ctrl+C / `SIGTERM` را که فقط یک‌بار توسط `serve` فعال می‌شود نصب می‌کند؛ معادل پاس دادن `ShutdownFlag::new()` است.
- `as_inner` / `into_inner`: `hio_srv::Server` با پارامترهای درایور صریح را بازیابی می‌کنند.
- `with_tls` و `serve_h3` به‌ترتیب توسط ویژگی‌های `srv-tls` و `srv-h3` معرفی می‌شوند.

### پله‌های سخت‌افزاری

`ProfilePreset` شامل `Balanced`، `Latency`، `Throughput` و `LowMemory` است. `Runtime::profile` عمق حلقهٔ پذیرفته‌شده توسط درایور، `poll_mode`، `napi`، `page_byte` و مانند آن را برمی‌گرداند؛ استعلامات ردشده توسط هستهٔ سیستم‌عامل با مقادیر پس‌رو ظاهر می‌شوند و مقادیر درخواستی به‌عنوان واقعیت ثبت نمی‌شوند.

### بازخروجیِ واحدها

`hio::buf`، `hio::sync`، `hio::mesh`، `hio::chan`، `hio::signal`، `hio::net`، `hio::tcp`، `hio::idle`، `hio::udp`، `hio::uds`، `hio::fs`، `hio::dns`، `hio::tls`، `hio::cert`، `hio::req`، `hio::srv`، `hio::time`، `hio::topo`، `hio::watch`، `hio::shm`، `hio::proc` و `hio::tty` بر اساس هر ویژگی، انواعِ crate متناظر را در دسترس قرار می‌دهند. `hio::rt` شامل `Runtime`، `CoreCtx`، `run_each` و نام‌های مستعار استاتیک پلتفرم (ازجمله `PlatWake`) است؛ زیرماژول `tuning` آن تنظیم گروه‌های زمان‌بندی، پیش‌دستزی و وضعیت هسته را در دسترس قرار می‌دهد. `hio::r#trait` قراردادهای بک‌اندی مانند `DriverCfg`، `PollMode` و `SetupTier` را ارائه می‌کند. `hio::time` شامل `sleep`، `timeout`، `interval`، `TimerSlot` و خواندن ساعت واقعی است؛ `hio::slab` بازنشر تکمیلی لیست‌های پیوندی تهاجمی، `WakerSlot`، `WeakHookList` و صف‌های به‌تعویق را دارد؛ `hio::buf` بازنشر تکمیلی `ManagedBuf` و عملگرهای بنیادین کپی مبتنی بر pool را ارائه می‌دهد؛ `hio::sync` شامل کانال پخش `watch` است؛ `hio::topo` کشف توپولوژی، فهرست هسته‌های در دسترس و اتصال به هسته را فراهم می‌کند. `hio::tcp` همچنین `listen`، `listen_reused`، `connect` و `connect_host` را ارائه می‌دهد؛ `hio::idle` در حالت فعال‌بودن ویژگی `idle`، `IdleTcpSet`، `IdleEvent`، `IdleKey`، `idle_set`، `idle_set_with` و `idle_set_on` را در دسترس قرار می‌دهد؛ `hio::dns` در حالت فعال‌بودن ویژگی `tcp`، `connect_happy` و `connect_happy_with` را بازنشر می‌کند؛ `hio::tls` شامل بازنشر `TlsSplit`، `TlsReadHalf`، `TlsReadIo`، `TlsWriteHalf` و `ktls_compiled` است؛ `hio::cert` در حالت فعال‌بودن ویژگی `cert`، `hio_cert` و `hio_cert_trait` را به‌صورت تجمیعی بازنشر می‌کند؛ `hio::signal` همچنین `ShutdownFlag`، `ReloadFlag`، `PlatSignal`، `PlatControl`، `open_signal`، `open_control`، `watch_reload` و `watch_ctrl_c*` را ارائه می‌دهد. دسترسی‌دهنده‌های زمینهٔ رشته‌نخی و هک‌های پس از بیداری همگی از ریشهٔ crate دریافت می‌شوند: `current_driver`، `current_net_core`، `current_resolver` (و شکل‌های `try_` آن) و `register_wake_hook` / `unregister_wake_hook`.

## دروازه‌بندیِ ویژگی‌ها

| ویژگی       | فعال‌سازیِ وابسته                     | قابلیتِ افزوده                                              |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| پیش‌فرض       | `macro`، `epoll`، `uring`       | `Runtime`، نام‌های مستعار پلتفرم، ورودی‌های ماکرو و حلقهٔ رویداد پیش‌فرض            |
| `macro`    | —                              | `#[hio::main]`، `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`، `MockRuntimeBuilder`، `run_each_mock` |
| `sync`     | —                              | `hio::sync` ارجع‌سازهای همگام‌سازی تک‌هسته           |
| `mesh`     | —                              | `hio::mesh` زمان‌بندی بین‌هسته                        |
| `chan`     | `hio_chan/rt`                   | `hio::chan` کانال‌های مسدودکننده و ناهمگام           |
| `net`      | بک‌اند `net`                      | `hio::net` لایهٔ پایهٔ سوکت                            |
| `tcp`      | `net`                           | `hio::tcp` جریان و گوش‌کردن TCP                     |
| `idle`    | `tcp`، `hio_tcp/idle`           | گوش‌دادن دسته‌ای با تراکم بالا به TCPهای بیکار در `hio::idle` (بدون هیچ بار اضافی در مسیر عادی و داغ) |
| `udp`      | `net`                           | `hio::udp` پکت‌های داده و ارسال/دریافت دسته‌ای       |
| `uds`      | `net`                           | `hio::uds` سوکت حوزهٔ Unix                            |
| `dns`      | `net`، `udp`، `sync`            | `hio::dns` تحلیل‌گر                                   |
| `fs`       | بک‌اند `fs`                       | `hio::fs` فایل‌های ناهمگام                            |
| `tls`      | `hio_tls`، `hio_req?/tls`       | جریان‌های TLS در سطح کاربر در `hio::tls`                             |
| `cert`     | `tls`، `hio_cert`، `hio_cert_trait` | قرارداد کش و بارگذاری پویای گواهی در یک هسته برای `hio::cert`               |
| `ktls`     | `tls`، `hio_tls/ktls`، `hio_linux/ktls` | باری‌گیری اختیاری TLS در هسته پس از مذاکرهٔ امنیتی                            |
| `req`      | `tcp`، `dns`، `tls`، `fs`       | `hio::req` مشتری HTTP                                |
| `req-json`  | `req`                               | بدنهٔ درخواست JSON                                           |
| `srv`      | `hio_srv`، `tcp`، `signal` | سرور HTTP در `hio::srv`                              |
| `srv-mw`   | `srv`                          | میان‌افزار عمومی HTTP در `hio::srv`                          |
| `srv-tls`  | `srv`、`tls`                   | دست‌زدن TLS سمت سرور                                      |
| `srv-h2`   | `srv`                           | سرور HTTP/2                                        |
| `srv-h3`   | `srv-tls`、`udp`                | سرور HTTP/3                                        |
| `srv-cert` | `srv-tls`، `cert`              | سرور TLS با تحلیل پویای گواهی بر اساس SNI                      |
| `signal`   | `hio_signal`، `signal` بک‌اند     | جریان سیگنال در `hio::signal`                                 |
| `shm`      | `hio_queue`                     | حافظهٔ اشتراکی `hio::shm`                                  |
| `watch`    | بک‌اند `watch`                    | `hio::watch` گوش‌کردن به پوشه و مونت                  |
| `proc`     | بک‌اند `proc`                     | `hio::proc` فرایند فرزند                               |
| `tty`      | بک‌اند `tty`                      | `hio::tty` اطلاعات ترمینال                            |
| `ext`      | `hio_fs`                       | توابع کمکیِ افزونهٔ سیستم‌فایل `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | بک‌اند رایانه بدون سیستم‌عمل‌افزاری (bare-metal)        |
| `full`     | `macro`، `sync`، `mesh`، `chan`، `idle`، `tcp`، `udp`، `uds`، `shm`، `watch`، `ext`، `proc`، `tty`، `signal`، `dns`، `fs`، `tls`، `cert`، `req-json`، `srv-mw`، `srv-h2`، `srv-h3`، `srv-cert` | شامل `srv-h2`/`srv-h3`/`srv-cert`، بدون `mock` و `bare` |

در `target_os = "none"` می‌توان برش‌های `bare`، `net`، `fs`، `watch`، `proc`، `tty` و `shm` را کامپایل کرد؛ `Runtime` اختصاصی میزبان و همچنین `sync`، `chan`، `dns`، `mesh`، `signal`، `tls`، `mock` و سایر اجزای لایه میزبان در دسترس نیستند و پس از فعال‌سازی قابل کامپایل نخواهند بود (`unresolved import` یا فقدان `std`).
