[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

پشتیبان لینوکسِ hio که مستقیماً بر اساس رابطِ خامِ هسته‌ای `io_uring` پیاده‌سازی شده و به حلقهٔ اجرای تک‌هسته‌ای امکان کشف توپولوژی، بیدارگری ترکیبی، اسلات‌های ثابتِ فایل، TCP، TLS داخلی، پردازش دسته‌ای و تجمیعِ قطعه‌بندی UDP، سوکت‌های دامنهٔ یونیکس و توابع اولیهٔ غیرهمزمانِ فایل را فراهم می‌کند.

درخواست‌های هسته‌ایِ از نوع تکمیلی تا زمان بازگشت، بافرها و وضعیت توصیفی را در اختیار نگه می‌دارند و رشته‌های سیستمی معمولی به هیچ حلقه‌ای وابسته نیستند. `hio_linux` نمونهٔ حلقه، اسلات‌های در جریان و استخر بافر را روی یک هستهٔ کاری ثابت می‌کند و تنها دستگیرهٔ بیدارگری `LinuxWake` را بین رشته‌ها به اشتراک می‌گذارد؛ بیدارگری به‌اولویت از طریق پرچمِ اتمیِ مشترکِ بیداری انجام می‌شود و هسته‌های کاری در همان فرآیند می‌توانند رویدادهای تکمیل را مستقیماً از طریق حلقهٔ پیامی تحویل دهند.

## ویژگی‌های اصلی

- رابطِ بدون لایه‌بندیِ هسته‌ای: آیتم‌های صفِ ارسال، آیتم‌های صفِ تکمیل و سرِ حلقهٔ مشترک بر اساس ABI هسته‌ای، بایت‌به‌بایت نگاشت می‌شوند و با آسانسیون‌های اندازه و آفست در زمان کامپایل اعتبارسنجی می‌شوند؛ بدون استفاده از کتابخانهٔ لایه‌بندیِ شخصِ سوم.
- مذاکرهٔ تدریجیِ ویژگی‌ها: راه‌اندازی حلقه بر اساس میزانِ پشتیبانیِ نسخهٔ هسته، پرچم‌های `EINVAL` را به حالت پیش‌فرض برمی‌گرداند؛ کشفِ عمل‌کدها و ثبتِ توصیفگرهای حلقه تا حدِ امکان فعال‌سازی می‌شوند و در صورتِ فقدان، به مسیرِ عمومی بازمی‌گردند.
- بیدارگری ترکیبیِ بین‌هسته‌ای: `LinuxWake` پرچمِ بیداری، `eventfd` و توصیفگرِ حلقهٔ مقصد را در اختیار دارد؛ در صورتِ بیدار بودنِ هستهٔ مقصد، فراخوانی سیستمی رخ نمی‌دهد؛ برای هسته‌های کاریِ مقصد، تحویلِ بدون دستگیره از طریق `IORING_OP_MSG_RING` به‌اولویت انجام می‌شود و رشته‌های معمولی به `eventfd` بازمی‌گردند.
- لغوِ غیرهمزمان و بازیابیِ یتیم‌ها: `OpFuture` هنگامِ رها شدن در وضعیتِ «در جریان»، مالکیتِ بافر را به بافتِ اسلات منتقل و لغوِ غیرهمزمان را در صف قرار می‌دهد؛ پس از بازگشتِ تأخیردارِ هسته، بافرها، بلوک‌های وام‌گرفته از حلقهٔ بافر یا توصیفگرهای دریافتیِ جدید آزاد می‌شوند.
- انتظارِ ارسالِ تکی: استیپینگ بیدارشدن و ارسال موقت، با یک فراخوانی واحد `submit_and_wait(1, ...)` به هسته وارد می‌شوند و دور انتظار دیگر هزینه یک فراخوانی سیستمی اضافی برای ارسال را نمی‌پردازد.
- بازاستفاده از بافرهای موقت: باز کردن مسیر کوتاه و scatter-gather کوچک، از `ScratchPool` مشترک درون درایور استفاده می‌کنند؛ بافر مسیر و جدول `iovec` در هر دور بازاستفاده می‌شوند و در حالت بیکاری، بازیابی با سقف نگهداری تعدیل می‌شود.
- جستجوی تکی اسلات: رویداد تکمیل با یک فراخوانی `get_checked_mut` هم‌زمان نسل را تأیید و اسلات را به دست می‌آورد؛ تکمیل‌های آزادشده یا منقضی‌شده مستقیماً دور ریخته می‌شوند و جستجوی مکرر در جدول انجام نمی‌شود.
- تخریب همگام: `LinuxFile` و `LinuxSock` یک `Rc<OwnedFd>` تک‌هسته‌ای را به اشتراک می‌گذارند و عملیات‌های در جریان هرکدام یک کلون از آن را نگه می‌دارند؛ `Drop` از طریق `file_drop` / `sock_drop` پیش‌فرض، در رشتهٔ فراخوان‌کننده به‌صورت ایمن در برابر لغو آزاد می‌شود و وظیفه‌ای به صف نمی‌رود.
- بازیابی مشروط در حالت بیکاری: `has_dirty_reclaim` تنها وقتی راست می‌شود که در slab صفحه‌ای قابل بازیابی وجود داشته باشد، هوک بازیابی ثبت شده باشد یا بافر موقت از سقف نگهداری فراتر رفته باشد؛ بنابراین حلقهٔ بیکار می‌تواند بی‌نهایت مسدود بماند بدون آنکه استیپینگ کند.
- تکه‌های متعامدِ ویژگی‌ها: `net`، `tcp`، `udp`، `uds`، `fs` و `ktls` هرکدام به‌صورتِ مستقل درگرمیِ (gate) کامپایل می‌شوند؛ اهدافِ غیر لینوکس همچنان به‌درستی کامپایل می‌شوند و فقط `LinuxError` صادر می‌شود.

## درگرمیِ ویژگی‌ها

| نام ویژگی            | فعال‌سازی وابسته                         | قابلیت‌های جدید                                                                                                          |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ویژگیِ خالیِ پیش‌فرض | ندارد                                    | `LinuxPlatform`، `LinuxDriver`، `LinuxWake`، `LinuxTopo`، `LinuxClock`، `LinuxError`                                     |
| `net`                | ندارد                                    | جدولِ اسلات‌های ثابتِ فایلِ ترکه، `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf`                          |
| `tcp`                | `net`                                    | پیاده‌سازی `TcpDriver`، دریافتِ تحتِ مدیریتِ حلقهٔ بافر (شاملِ بازتأمینِ `ENOBUFS`) و بازگشت به نوشتن بدون کپی `SEND_ZC` |
| `ktls`               | ندارد (نیازمند فعال‌سازیِ همزمانِ `tcp`) | نصبِ کلیدِ `SOL_TLS` / `TCP_ULP` و `AsKtlsFd`                                                                            |
| `udp`                | `net`                                    | پیاده‌سازی `UdpDriver`، ارسال/دریافت دسته‌ای ۶۴ بسته، تجمیعِ قطعه‌بندیِ GSO/GRO و مسیرِ سریعِ ترافیکیِ غیرمسدود          |
| `uds`                | `net`                                    | پیاده‌سازی `UdsDriver`، اتصال و ارسال/دریافتِ غیرهمزمانِ سوکت‌های مسیرِ `AF_UNIX` و فضایِ نامِ انتزاعی                   |
| `fs`                 | ندارد                                    | `LinuxFile`، `FsDriver` خواندن/نوشتن در آدرسِ ثابت، `O_DIRECT`، `fsync`/`fdatasync`، پیش‌تخصیص و مدیریتِ دایرکتوری       |

هنگامِ فعال‌سازیِ همزمانِ `fs` و `tcp`، `LinuxDriver` به‌طورِ اضافی `SendFileDriver` را پیاده‌سازی می‌کند و با استفاده از استخرِ لوله از طریق `splice` انتقالِ بدون کپیِ فایل به سوکت را انجام می‌دهد.

## چیدمانِ فایل‌ها

- `src/lib.rs`: سازمان‌دهیِ ماژول‌ها، درگرمیِ ویژگی‌ها و صادراتِ عمومیِ ریشهٔ crate.
- `src/error.rs`: `LinuxError` و تبدیل به `io::Error`.
- `src/topo.rs`: تحلیلِ توپولوژیِ `LinuxTopo` (رعایتِ سهم‌بندیِ cgroup/cpuset) و `LinuxClock`.
- `src/uring/abi.rs`: ساختارهایِ هسته‌ایِ `io_uring`، ثابت‌ها، `op_code` و بسته‌بندیِ فراخوانیِ سیستمی.
- `src/uring/ring.rs`: نگاشتِ حافظهٔ حلقه، تقدیم و پیشرویِ نشانگرهایِ ارسال و تکمیل.
- `src/uring/mod.rs`: پیاده‌سازیِ حلقهٔ رویدادِ `LinuxPlatform` و `LinuxDriver`.
- `src/wake.rs`: پیاده‌سازیِ بیدارگریِ `LinuxWake` شاملِ پرچمِ اتمیِ بیداری، `eventfd` و حلقهٔ پیامی.
- `src/cancel.rs`: `UringOp`، `OpFuture`، ماشینِ حالتِ لغو/بازیابی و توابعِ اولیهٔ مهلت.
- `src/net.rs`: اسلات‌های ثابتِ فایلِ ترکه، `LinuxSock`، `UnboundSock`، `LinuxBufPool` و `NetDriver`.
- `src/bufring.rs`: حلقهٔ بافرِ ثبت‌شده در هسته `PbufRing` و بازیابیِ اسلات‌ها.
- `src/tcp.rs`: `TcpDriver`، ارسال/دریافتِ برداری و برقراریِ اتصال با `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: دریافتِ تحتِ مدیریت، خودتأمینِ `ENOBUFS`ِ حلقهٔ بافر و ارسالِ بدون کپیِ `SEND_ZC`.
- `src/ktls.rs`: ساختارِ کلیدِ `SOL_TLS` و `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`، رمزگشایی/بازنویسیِ پیام‌هایِ کنترلِ GSO/GRO و بازگشتِ خودکار در صورتِ عدمِ پشتیبانیِ هسته.
- `src/uds.rs`: `UdsDriver` و بازیابیِ توصیفگرهایِ دریافتِ اتصالاتِ یتیم.
- `src/fs.rs`: `LinuxFile` و مجموعهٔ کاملِ توابعِ اولیهٔ غیرهمزمانِ فایل، دایرکتوری و همگام‌سازی در `FsDriver`.
- `src/splice.rs`: مدیریتِ استخرِ لوله و `SendFileDriver`.
- `examples/wake_cancel.rs`: نمایشِ بیدارگریِ بین‌رشته‌ای، عملِ خالیِ غیرهمزمان و بازگرداندنِ بافرِ مهلت‌یافته.

## استفاده و رابط‌ها

نمونهٔ کاملِ قابل اجرا زیر معادلِ `examples/wake_cancel.rs` است:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### درایورِ پایه و بیدارگریِ بین‌هسته‌ای

- `LinuxPlatform` رابطِ `Platform` را پیاده‌سازی می‌کند و از طریق `new_driver` یک `Rc<LinuxDriver>` وابسته به رشتهٔ فعلی و یک `LinuxWake` قابلِ عبور بین رشته‌ها را ایجاد می‌کند.
- `LinuxDriver`، `IoDriver` را پیاده‌سازی می‌کند (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`) و `nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res` و روش‌های مشاهدهٔ وضعیت (`setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_slot_cnt`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`) را در اختیار می‌گذارد.
- `LinuxWake` رابطِ `RemoteWake` را پیاده‌سازی می‌کند؛ `wake` برای رشته‌هایِ معمولی و `wake_from_core` زمانی که رشتهٔ فراخواننده درایور را در اختیار دارد، به‌اولویتِ تحویلِ مستقیم از طریقِ حلقهٔ پیامی.
- `op_code` ثابت‌هایِ عمل‌کدهایِ `io_uring` مورد استفاده در پروب‌هایِ داخلی را منتشر می‌کند.

### کشفِ توپولوژی و ساعت

- `LinuxTopo` رابطِ `Topology` را پیاده‌سازی می‌کند، داده‌هایِ CPUِ سیستم، گره‌هایِ NUMA، گروه‌هایِ ابرترد (hyperthread) و محدودیت‌هایِ cpuset/cgroup را می‌خواند و بستنِ وابستگیِ هسته‌ای (core affinity) را فراهم می‌آورد.
- `LinuxClock` رابطِ `Clock` را پیاده‌سازی می‌کند، `mono_now_ns` نشانگرِ زمانیِ نانو‌ثانیه‌ایِ یکسویه برمی‌گرداند.
- `platform::IS_NATIVE` مشخص می‌کند که آیا ساختِ فعلی برای پلتفرمِ لینوکس است یا نه.

### سوکتِ عمومی و جدولِ اسلات‌های ثابتِ فایل

فعال‌سازیِ ویژگیِ `net` لازم است.

- `UnboundSock` توصیفگرِ سوکتِ پایه را که به حلقهٔ مشخصی از `io_uring` وابسته نیست، کپسوله می‌کند (پیاده‌سازیِ `AsRawFd` و `AsFd`، مشاهدهِٔ خانوادهِٔ پروتکل و نوع با `domain` / `sock_type`) و می‌تواند از طریق `sock_adopt` به هستهِٔ مقصد منتقل شود.
- `LinuxSock` یک شاخصِ اسلاتِ ثابتِ فایلِ اختیاری دارد (`fixed_idx`، `raw_fd`، `detach_fd`، `domain`، `sock_type`) و هنگامِ تحلیلِ مالکیت، اسلات به‌طورِ خودکار لغو و توصیفگر بسته می‌شود.
- `LinuxBufPool` و `LinuxManagedBuf` بافرهایِ دریافتی را بر اساس آژن‌هایِ صفحه‌ای مدیریت می‌کنند؛ از ثبتِ حلقهٔ بافرِ هسته‌ای پشتیبانی می‌شود (`pbuf_active`، `enobuf_cnt`، `alloc`، `live_buf_cnt`، `live_arena_cnt`، `mapped_byte_cnt`، `buf_cap`، `buf_len`).
- `LinuxDriver`، `NetDriver` را پیاده‌سازی می‌کند (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، `sock_drop` پیش‌فرض) و رابط مشاهده و استیپینگ جدول فایل ثابت (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`، `submit_poll_sock`) را در اختیار می‌گذارد.

### انتقالِ TCP و رمزنگاریِ هسته‌ای

- پس از فعال‌سازیِ ویژگیِ `tcp`، `LinuxDriver` رابطِ `TcpDriver` را پیاده‌سازی می‌کند که شامل `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with` (با پشتیبانی از برقراریِ اتصالِ TFO)، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown` است.
- هنگامِ فعال‌سازیِ همزمانِ `tcp` و `ktls`، `install_ktls_key`، `SOL_TLS`، `TCP_ULP`، `TLS_TX`/`TLS_RX`، `TLS_1_2_VERSION`/`TLS_1_3_VERSION`، ثابت‌هایِ `TLS_CIPHER_*` و ساختارهایِ `TlsCryptoInfo` صادر می‌شوند و `LinuxSock` از طریقِ پیاده‌سازیِ `AsKtlsFd` امکانِ تزریقِ کلیدهایِ ارسال/دریافت به هسته را فراهم می‌آورد.

### پردازشِ دسته‌ایِ UDP و تجمیعِ قطعه‌بندی

فعال‌سازیِ ویژگیِ `udp` لازم است.

- `LinuxDriver` رابطِ `UdpDriver` را پیاده‌سازی می‌کند، شاملِ تنظیماتِ همزمان (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، ارسال/دریافتِ غیرهمزمانِ تک‌بسته و دسته‌ای (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`) و مسیرِ سریعِ غیرمسدود (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`).
- حداکثرِ هر دسته ۶۴ دیتاگرام است؛ سقفِ بارِ هر بسته در GSO بسته به خانوادهِٔ پروتکل، به ۶۵۵۰۷ بایت برای IPv4 / ۶۵۴۸۷ بایت برای IPv6 بومی می‌رسد (در صورتِ شکستِ پروب یا بازگشت به حالتِ پایینِ `gso_max_seg`، مقدار ۱ برمی‌گردد)؛ در صورتِ عدمِ پشتیبانیِ `UDP_SEGMENT` در هسته یا خطایِ عبور از سقف، به‌طورِ خودکار بسته به قطعه تقسیم و از مسیرِ `sendmmsg` ارسال می‌شود.

### سوکت‌هایِ دامنهِٔ یونیکس

فعال‌سازیِ ویژگیِ `uds` لازم است.

- `LinuxDriver` رابطِ `UdsDriver` را پیاده‌سازی می‌کند و `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و `uds_shutdown` را در اختیار می‌گذارد؛ از سوکت‌هایِ مسیر و فضایِ نامِ انتزاعی پشتیبانی می‌شود.

### عملیاتِ فایل و ارسالِ بدون کپی

- با فعال‌سازی ویژگی `fs`، `LinuxFile` (`raw_fd` و `AsRawFd`) صادرات می‌شود؛ `LinuxDriver`، `FsDriver` را پیاده‌سازی می‌کند و `direct_supported` (تشخیص)، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (`SyncMode::Data` و `SyncMode::Barrier` از مسیر `IORING_FSYNC_DATASYNC` عبور می‌کنند)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، `file_drop` پیش‌فرض، و همچنین `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir` را در اختیار می‌گذارد.
- هنگامِ فعال‌سازیِ همزمانِ `fs` و `tcp`، `LinuxDriver` روشِ `SendFileDriver::send_file_raw` را پیاده‌سازی می‌کند، جفتِ لوله‌هایِ داخلیِ هسته را کش می‌کند و از طریقِ `splice` ناحیهِٔ فایل را به‌صورتِ غیرهمزمان به سوکتِ جریان‌دار منتقل می‌کند.

### ساختِ متقاطعِ غیر لینوکس

در اهدافِ غیر لینوکس، درایورها، انواعِ شبکه و فایل صادر نمی‌شوند و فقط `LinuxError` و `From<LinuxError> for io::Error` باقی می‌ماند تا مطمئن شود فضایِ کاریِ بالاتر می‌تواند در محیط‌هایی مانندِ macOS و Windows، کامپایل و بررسیِ بین‌پلتفرمی را به درستی انجام دهد.
