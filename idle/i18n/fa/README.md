# hio_idle

لایهٔ پایش گروهیِ اتصالاتِ TCP بیکارِ با تراکمِ بالا در hio که انتظارِ بیکاریِ انبوهِ اتصالاتِ بلندمدت را از «یک وظیفهٔ ناهمگام به‌ازای هر اتصال» به یک مجموعهٔ واحدِ جدولِ صفحه‌ای و چندسکوی گروهیِ OS تقلیل می‌دهد.

مسیرِ داغِ `TcpStream` برای اتصالاتِ پُرمشغولِ عادی هیچ دروازهٔ ویژگی یا بایتِ اضافیِ وارد نمی‌کند؛ تنها پس از انتقالِ اتصالِ خاموش به `IdleTcpSet<D, T>`، سوکت‌های بومی و متادیتای اختیاریِ درون‌خطیِ `T` به‌صورتِ بسته‌بندیِ صفحه‌ای ذخیره می‌شوند و مسیرهایِ سریعِ فریمِ کوتاهِ `try_recv` / `try_send` / `rearm` بدونِ جداسازی و با تخصیصِ صفرِ وظیفه پشتیبانی می‌شود.

## مقایسهٔ اندازه‌گیری حافظهٔ واقعی

استفاده از مجموعهٔ فرایندِ عایق‌شدهٔ مستقلِ [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (شاملِ آمارِ سراسریِ هیپِ `CountingAlloc` و نمونه‌گیری RSS سیستم‌عامل؛ با تأییدِ یکسان بودنِ خلاصهٔ XORِ اکوِ دوطرفه در همهٔ زمان‌های اجرا):

Linux x86_64 (Ubuntu با `sea`، 20,000 اتصالِ بیکار، 8 درگاهِ شنود):

| مدلِ اجرایی | افزایشِ هیپِ بیکار (KiB) | اوجِ افزایشِ هیپ (KiB) | مصرفِ هیپ به‌ازای هر اتصال (B) | افزایشِ RSS بیکار (KiB) | بازیابیِ هیپ پس از بستنِ همه |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (وظیفه به‌ازای هر اتصال + بافر 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (بدون بافر، `readable` به‌ازای هر اتصال) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (وظیفه بدون بافر به‌ازای هر اتصال) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`، بدون وظیفه به‌ازای هر اتصال)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (سیستمِ محلی، 2,000 اتصالِ بیکار، 8 درگاهِ شنود):

| مدلِ اجرایی | افزایشِ هیپِ بیکار (KiB) | اوجِ افزایشِ هیپ (KiB) | مصرفِ هیپ به‌ازای هر اتصال (B) | افزایشِ RSS بیکار (KiB) | بازیابیِ هیپ پس از بستنِ همه |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

در مقیاسِ 20,000 اتصال، هیپِ بیکارِ کاربردیِ `hio-idle` تنها 1/305ِ `tokio-buf` و 1/48ِ `tokio-readable` است؛ پس از بازگشتِ اوجِ بار به حالتِ بیکاریِ ثابت، بیش از 98% حافظهٔ هیپِ گذرا آزاد می‌شود.

## طراحیِ بنیادین

- ذخیره‌سازیِ فشردهٔ اسلات: `ParkedUnix<()>` ثابت 8 بایت و `ParkedWin<()>` حداکثر 40 بایت؛ با تکیه بر آرایهٔ بدون تمایزدهیِ `[MaybeUninit<T>; 64]` و بازشدنِ فضای خالیِ `hole_li` $O(1)$ در `PagedGenSlab<T>`، پس از توقفِ گروهیِ اتصالات، هیچ فریمِ وظیفه یا بافرِ دریافتی حفظ نمی‌شود.
- Linux (`epoll_ctl_mod`): استفاده از descritورِ درون‌جِ `epoll` همراه با `EPOLLONESHOT`؛ `clear_read_ready` تنها در صورتی که واقعاً بیتِ آمادگیِ کش‌شده را پاک کرده باشد، تخلیهٔ دوم‌مراتبه را فعال می‌کند؛ مسیرِ اصلیِ `io_uring` و `epoll` برای اتصالات عادی بدون هیچ تغییر و بدون هیچ شرطی.
- macOS (نصب مجددِ همراه با `EV_ONESHOT`): ثبتِ درون‌جِ `kqueue` به‌عنوانِ یک بارِ فعال‌سازی؛ هنگامِ فعال‌شدنِ رویداد، هسته به‌طورِ خودکار آن را حذف می‌کند، تغییراتِ `rearm` در دستهٔ یک‌باره قرار می‌گیرد و در چرخهٔ بعدیِ فراخوانیِ `kevent64` به‌صورتِ گروهی ارسال می‌شود، و هنگامِ `close` مستقیماً fd بسته می‌شود تا فراخوانیِ سیستمیِ `EV_DELETE` صرفه‌جویی شود.
- Windows (صفحهٔ بیدارِ هم‌ترازِ 512 بایت + پرتابِ صفرِ بایتی): بهره‌گیری از `WSARecv` صفرِ بایتیِ بدون بافر در IOCP (`ZeroRecvArm` / `ZeroRecvOwner`) بدون قفل‌کردنِ حوضچهٔ حافظهٔ ناپژند؛ هر 64 اسلات یک `WakePage` هم‌ترازِ 512 بایتی را به اشتراک می‌گذارند، `RawWaker` با ردیابیِ دقیقِ اشاره‌گر 9 بیتِ پایین را حذف کرده و مستقیماً به آدرسِ پایهٔ صفحه می‌رسد و نسل را بررسی می‌کند، که `Waker` آویزان و مشکلِ ABA را از ریشه برطرف می‌سازد.
- مسیرِ سریعِ درون‌خطی: `try_recv`، `try_send`، `rearm` مستقیماً روی اسلاتِ متوقف ارسال/دریافتِ ناسازگار و بازسازیِ درجا را اجرا می‌کنند؛ پاسخِ کوتاهِ درخواست‌ها جداسازی، بازنمایی و ثبتِ مجدد را فعال نمی‌کند.
- بازگشت در سطحِ صفحه: پس از خالی‌شدنِ یک صفحهٔ کامل توسط `close` یا `unpark`، تابعِ `reclaim_idle()` به‌صورتِ همگام صفحاتِ کاملاً خالیِ `Slab` و `WakePageHandle` ویندوز را به تخصیص‌دهنده آزاد می‌کند.

## دروازهٔ ویژگی

- ساختِ پیش‌فرض: تنها پلتفرمِ میزبانِ فعلی و پشتیبانیِ `PagedGenSlab` کامپایل می‌شود.
- `mock`: فعال‌سازیِ پس‌زمینهٔ حافظهٔ قطعیِ `MockIdleSet` برای استفاده در تست‌های بدون هستهٔ بین‌پلتفرمی و نمونه‌ها.

## چیدمانِ فایل‌ها

- `src/lib.rs`: قراردادِ `IdleKey`، `IdleEvent`، `IdlePollDriver` و ورودیِ یکپارچهٔ `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` هشت بایتیِ مشترک بین Linux و macOS، بیت‌های وضعیت و حلقهٔ اصلیِ `UnixPoller`.
- `src/linux.rs`: `LinuxIdleSet<T>` مبتنی بر `epoll` توأمان.
- `src/macos.rs`: `MacIdleSet<T>` مبتنی بر `EV_ONESHOT` و صفِ گروهیِ همراه.
- `src/windows.rs`: `WakePage` هم‌ترازِ 512B، نگهبانِ لغوِ `ZeroRecvOwner` و `WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` تحتِ ویژگیِ `mock`.
- `examples/basic.rs`: نمونهٔ کاملِ قابل‌اجرا از توقف، انتظارِ آمادگی، جداسازیِ برای خواندن و بازیابیِ صفحه.

## استفاده و رابط

نمونهٔ کاملِ قابل‌اجرای زیر معادلِ `examples/basic.rs` است:

```rust
//! ! کوچک‌ترین نمونه از توقفِ اتصالِ TCP بیکار در `IdleTcpSet`.

use std::{net::SocketAddr, rc::Rc};

use hio_exec::{Executor, spawn_local, yield_now};
use hio_idle::{IdleEvent, IdleKey, idle_set};
use hio_mock::MockDriver;
use hio_net::{NetCore, Unbound};
use hio_tcp::TcpStream;
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, NetDriver, SockCfg, SockType, TcpDriver,
};

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let core = NetCore::new(driver);

  exec.block_on(async move {
    let listener = {
      let unbound = core
        .driver()
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open listener");
      let sock = core.driver().sock_adopt(unbound).expect("adopt listener");
      let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback");
      core.driver().tcp_bind(&sock, addr).expect("bind");
      core.driver().tcp_listen(&sock, 16).expect("listen");
      sock
    };
    let addr = core.driver().tcp_local_addr(&listener).expect("local addr");

    let mut client = TcpStream::connect(core.clone(), addr)
      .await
      .expect("connect");
    let (raw, _) = core
      .driver()
      .tcp_accept_unbound(&listener)
      .await
      .expect("accept");
    let server = TcpStream::from_unbound(core.clone(), Unbound::from_raw(raw)).expect("adopt");

    let mut set = idle_set(core).expect("idle set");
    let key = set.park(server).map_err(|(_, err)| err).expect("park");

    let waiter = spawn_local(async move {
      let mut out = [IdleEvent {
        key: IdleKey::from_u64(0),
        hup: false,
      }; 4];
      let cnt = set.wait_ready(&mut out).await.expect("wait_ready");
      assert_eq!(cnt, 1);
      assert_eq!(out[0].key, key);
      let mut sock = set.unpark(out[0].key).expect("unpark");
      let (res, buf) = sock.read(vec![0u8; 4]).await;
      let n = res.expect("read");
      assert_eq!(&buf[..n], b"hi");
      set.reclaim_idle();
    });

    yield_now().await;
    let (res, _) = client.write(b"hi".to_vec()).await;
    res.expect("write");
    waiter.await.expect("join");
  });
}
```
