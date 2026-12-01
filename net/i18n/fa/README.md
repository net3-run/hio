[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

زیربنای مشترک استک شبکهٔ hio. این ماژول بخش‌های مشترک بین بک‌اندهای انتقال را در یک لایه قرار می‌دهد: تحلیل جاییِ حروف‌نمادهای آدرس، استخر بافرِ ایجادشده به‌صورت تنبل به‌ازای هر هسته، سازندهٔ گزینه‌های سوکت، و دستگیرهٔ خطی سوکتی که هنوز توسط هیچ هسته‌ای تصاحب نشده است.

رابط‌ها برچرخهٔ رویداد تک‌هسته‌ای طراحی شده‌اند. `NetCore<D>` یک درایور و یک استخر بافر را نگه می‌دارد، `Unbound<D>` سوکتی را نشان می‌دهد که پیکرسانی شده ولی ثبت نشده است، و `ToSockAddr` فقط آدرس‌های عددی را تحلیل می‌کند و جستجوی نام دامنه انجام نمی‌دهد.

## ویژگی‌های اصلی

- تحلیل آدرس بدون تخصیص: `to_sock_addr` و `first_sock_addr` در `ToSockAddr` متن را به‌صورت جایی به `SocketAddr` تحلیل می‌کنند و تحلیل نام دامنه انجام نمی‌شود. `SingleAddrIter` نتیجه را در یک `Option<SocketAddr>` روی پشته ذخیره می‌کند و `size_hint`، `count` و `ExactSizeIterator::len` همگی از همین یک فیلد به‌دست می‌آیند. پیاده‌سازی برای `str`، `String`، `SocketAddr`، `SocketAddrV4`، `SocketAddrV6`، `(IpAddr, u16)`، `(Ipv4Addr, u16)`، `(Ipv6Addr, u16)`، `([u8; 4], u16)`، `([u8; 16], u16)`، `(&str, u16)`، `(String, u16)`، `[SocketAddr; N]` و `&T` انجام شده است؛ متن نامعتبر `NetError::InvalidAddr` و منبع خالی `NetError::EmptyAddr` برمی‌گرداند.
- استخر بافر تنبل: `NetBufPool<D>` با دو `OnceCell` به‌ترتیب استخر تحت‌مدیریتِ درایور و استخر arena محلی را نگه می‌دارد. `NetBufPool::new` و `NetCore::new` فقط جایگاه‌های خالی ایجاد می‌کنند و بافری تخصیص نمی‌دهند؛ `driver_pool` در نخستین فراخوانی از `NetDriver::buf_pool_new` درخواست می‌کند و در صورت شکست نتیجه را در حافظه‌پوش نمی‌گذارد و فراخوانی بعدی دوباره تلاش می‌کند؛ `local_pool` در نخستین فراخوانی با `BufPool::with_cfg` استخر را می‌سازد. `alloc(size)` کوچک‌ترین `SizeClass` را که `size` را گنجاند انتخاب می‌کند و `alloc_class(class)` مستقیم همان طبقهٔ اندازهٔ معیّن را برمی‌گرداند.
- قلاب بازیابی ۱ هرتز: استخر محلی هنگام ساختن، اگر وارد `hio_exec::CoreContext` شده باشد، از طریق `hio_exec::try_register_reclaim` به‌عنوان `ReclaimHook` ثبت می‌شود و تیک بازیابی ثانیه‌ایِ اجراکننده سپس `on_reclaim` را فراخوانیده و arenaهای آزاد را رها می‌کند. `is_reclaim_registered` نتیجهٔ ثبت را گزارش می‌دهد؛ اگر در بستر وارد نشده باشد، استخر در حالت ثبت‌نشده می‌ماند و می‌توان پیش از حلقهٔ راه‌اندازی استخر را ساخت. `trim_idle_rss(now_ns)` زمانی که استخر وجود دارد، همان فرآیند بازیابی را به‌صورت دستی اجرا می‌کند و استخری که هنوز ساخته نشده باشد به این دلیل ساخته نمی‌شود؛ هنگام ازبین‌رفتن `NetBufPool` قلاب لغو ثبت می‌شود.
- دستگیرهٔ خطیِ نامربوط: `Unbound<D>` برون‌جعبهٔ `NetDriver::UnboundSock` است، `Domain` و `SockType` را نگه می‌دارد و به‌صورت مقدار بین رشته‌ها جابه‌جا می‌شود. `adopt` دستگیره را مصرف کرده و در هستهٔ مقصد `NetDriver::sock_adopt` را فراخوانی می‌کند، بنابراین یک توضیح‌نامهٔ هم‌سان نمی‌تواند دو بار ثبت شود. `SockOpt` سازندهٔ قابل‌کپی `SockCfg` است و `with_reuse_addr`، `with_reuse_port`، `with_reuse_addr_port`، `with_nodelay`، `with_snd_buf`، `with_rcv_buf`، `with_buf_size` و `with_v6_only` را در اختیار می‌گذارد. `NetCore<D>` با دو `Rc` درایور و استخر را به اشتراک می‌گذارد و `clone` فقط شمارندهٔ ارجاع را افزایش می‌دهد.
- پایین‌بودن چسبندگی و نبود هم‌زمان‌سازی رشته‌ای: این کریت جز `thiserror` فقط به `hio_trait`، `hio_buf` و `hio_exec` وابسته است و به `hio_sync`، `hio_dns` یا کریت‌های پروتکولی وابسته نیست. `NetBufPool` با `PhantomData<*mut ()>` صفت `!Send + !Sync` را حفظ می‌کند و `NetCore<D>` از طریق `Rc<NetBufPool<D>>` موجود در آن همان قید را به ارث می‌برد؛ بین رشته‌ها فقط مالکیت `Unbound<D>` جابه‌جا می‌شود. حالت درون استخر با `Rc`، `Cell` و `RefCell` سازمان‌دهی شده و هیچ دستور اتمیک یا قفلی وجود ندارد.

## ساختار ماژول‌ها

- `src/lib.rs`: اعلام ماژول‌ها، مستندات سطح کریت، قیود lint سراسری و بازصادرات از ریشهٔ کریت.
- `src/error.rs`: شاخه‌های شکست `NetError`، نام مستعار `Result<T>` و تبدیل به `std::io::Error`.
- `src/addr.rs`: `ToSockAddr`، `SingleAddrIter` و پیاده‌سازیِ تمام منابع آدرس.
- `src/pool.rs`: `NetBufPool`، `NetBufPoolCfg`، `DEFAULT_DRIVER_BUF_CAP` و `DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt`، `Unbound<D>` و `NetCore<D>`.
- `examples/net_base.rs`: نمایش کاملِ تحلیل آدرس، استخر بافر تنبل و سوکتِ نامربوط.

## نمونهٔ استفاده

نمونهٔ کامل و قابل‌اجرای زیر متناظر با `examples/net_base.rs` است:

```rust
//! Parse socket addresses in place, borrow lazily created pool buffers and
//! adopt a linear unbound socket on one core.

use std::{
  error::Error,
  net::{IpAddr, Ipv4Addr, Ipv6Addr},
};

use hio_buf::SizeClass;
use hio_exec::CoreContext;
use hio_mock::MockDriver;
use hio_net::{DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetCore, SockOpt, ToSockAddr};
use hio_trait::{Domain, DriverCfg, SockType};

/// Parses text and value sources without touching the heap.
fn parse_demo() -> Result<(), Box<dyn Error>> {
  // A text literal is parsed in place: no DNS lookup and no intermediate
  // string. IPv4 and IPv6 literals share the same entry point.
  let v4 = "127.0.0.1:8080".first_sock_addr()?;
  let v6 = "[::1]:443".first_sock_addr()?;
  assert_eq!(v4.to_string(), "127.0.0.1:8080");
  assert_eq!(v6.to_string(), "[::1]:443");

  // An address value plus a port is already in memory, so the tuple source
  // only wraps it into a `SocketAddr`.
  let pair4 = (IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 9000).first_sock_addr()?;
  let pair6 = (IpAddr::V6(Ipv6Addr::LOCALHOST), 9001).first_sock_addr()?;
  assert_eq!(pair4.to_string(), "10.0.0.1:9000");
  assert_eq!(pair6.to_string(), "[::1]:9001");

  println!("v4={v4} v6={v6} pair4={pair4} pair6={pair6}");
  Ok(())
}

/// Creates both pools on first use and adopts one unbound socket.
fn core_demo() -> Result<(), Box<dyn Error>> {
  let cfg = DriverCfg::new();
  let (driver, _wake) = MockDriver::new(&cfg)?;
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  let core = NetCore::new(driver);

  // `NetCore::new` wraps an uninitialised pool: neither backing pool exists
  // yet, so constructing the core allocates no buffer storage.
  assert!(!core.pool().is_driver_init());
  assert!(!core.pool().is_local_init());
  assert!(!core.pool().is_reclaim_registered());

  // The first local borrow creates the arena pool. Because this runs inside an
  // entered core context, the pool also registers its 1 Hz reclaim hook.
  let block = core.pool().alloc_class(SizeClass::K1);
  assert_eq!(block.class(), SizeClass::K1);
  assert_eq!(block.cap(), SizeClass::K1.block_size());
  assert_eq!(block.len(), 0);
  assert!(core.pool().is_local_init());
  assert!(core.pool().is_reclaim_registered());

  // `alloc` picks the smallest class that holds the requested size.
  let sized = core.pool().alloc(3000).expect("3000 fits a size class");
  assert_eq!(sized.class(), SizeClass::K4);
  assert_eq!(sized.cap(), SizeClass::K4.block_size());

  // The driver-owned receive pool is created by the backend on its first
  // borrow and cached afterwards; a failed creation would not be cached.
  let pool = core.pool().driver_pool(core.driver())?;
  assert_eq!(pool.total_cap(), usize::from(DEFAULT_DRIVER_BUF_CAP));
  assert_eq!(pool.buf_len(), DEFAULT_DRIVER_BUF_LEN as usize);
  assert!(core.pool().is_driver_init());

  // Options are a copyable builder over the contract's `SockCfg`.
  let opt = SockOpt::new()
    .with_reuse_addr_port()
    .with_nodelay(true)
    .with_buf_size(64 * 1024, 32 * 1024);
  let unbound = core.open_unbound(Domain::V4, SockType::Stream, &opt)?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);

  // `Unbound` is a linear handle: adoption consumes it and registers it on
  // this core, so the same descriptor cannot be adopted twice.
  let sock = unbound.adopt(core.driver())?;
  println!("adopted socket: {sock:?}");
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  parse_demo()?;
  core_demo()?;
  Ok(())
}
```

## زمینهٔ طراحی

`ToSocketAddrs` در کتابخانهٔ استاندارد متن را به تحلیل نام دامنه واگذار می‌کند که ممکن است تخصیص ایجاد کند، ممکن است مسدود شود، و تحلیل عددی و تحلیل نامی را در یک مسیر واحد گره زده است. `hio_net` فقط آدرس‌های عددی را بر عهده دارد: متن جایی به `SocketAddr::parse` سپرده می‌شود و رشته‌های نام دامنه به `hio_dns` در لایهٔ بالاتر باقی می‌ماند. `ToSockAddr` با یک trait منابع متن، `SocketAddr`، توبل‌های آدرس و پورت و آرایه‌ها را یکپارچه می‌کند تا کد پروتکلی نیاز نداشته باشد بگوید فراخوانی‌کننده کدام نوع را داده است؛ `SingleAddrIter` اجازه می‌دهد نتیجهٔ تکی نیز به‌صورت آیتراتر برگردانده شود بدون اینکه جعبه‌بندی یا تخصیص `Vec` لازم باشد.

انتخاب استخر بافر بستگی دارد که آیا اتصال واقعاً از دریافت تحت‌مدیریت استفاده می‌کند. برنامه‌ای که فقط با سوکت‌های معمولی می‌فرستد و می‌گیرد نیازی به استخر درایور ندارد و برنامه‌ای که تحلیل پروتکلیِ اندکی انجام می‌دهد هم نیازی به arenaهای بزرگ ندارد. دو `OnceCell` موقعیت ایجاد را تا نخستین ارجاع به تأخیر می‌اندازد؛ `NetBufPool::new` به‌خودی‌خود تخصیصی روی تپه ایجاد نمی‌کند و `NetCore::new` فقط یک `Rc` برای دستگیرهٔ مشترک تخصیص می‌دهد. نتیجهٔ شکست `driver_pool` در جایگاه ثبت نمی‌شود تا یک خطای زودگذر استخر را برای همیشه غیرقابل‌دسترسی نسازد. استخر درایور توسط بک‌اندر با تعداد ثابتی بلوک تخصیص می‌یابد و استخر محلی بر اساس طبقهٔ اندازه arena نگاشت می‌کند؛ کاربرد این دو متفاوت است و یکدیگر را برنمی‌انگیزند.

arena در هنگام جهش ترافیک گسترش می‌یابد و پس از پایان جهش، بلوک‌های آزاد هنوز صفحات نگاشت‌شده را اشغال کرده‌اند. هر هسته از پیش تیک بازیابیِ اجراکننده را دارد و استخر فقط کافی است به‌عنوان `ReclaimHook` ثبت شود؛ نیازی به تایمر یا رشتهٔ پس‌زمینهٔ اختصاصی ندارد. دقتِ یک‌ثانیه‌ای برای بازیابی حافظهٔ آزاد کافی است و خودِ بازیابی بار اضافی نمی‌گذارد. بازیابی به اجراکننده آویزان است نه به استخر: تعیینِ حالت آزاد از یک منبع ساعتِ واحد بهره می‌برد، استخر خودش نیاز به نگهداری تایمر ندارد و نیازی به فرضِ اینکه در یک حلقهٔ فعال باشد هم نیست.

توضیح‌نامهٔ سوکت فقط یک بار قابل ثبت است؛ `Unbound` با `adopt` مصرفی این قید را در سیستم نوع می‌نویسد: دستگیره به‌صورت مقدار منتقل می‌شود و پس از تصاحب، مقدار اصلی دیگر وجود ندارد. حالت استخر متعلق به تک‌هسته است و `!Send + !Sync` در `NetBufPool` اشتراک‌گذاری بین‌رشته‌ای را خطای کامپایلر می‌کند؛ بین‌هسته‌ای فقط `Unbound` جابه‌جا می‌شود و دستگیرهٔ اصلیِ در اختیار آن `Send` است. این‌گونه نیازی به شمارندهٔ اتمیک یا قفل نیست و درستی را مالکیت تضمین می‌کند نه پرایمیتوهای هم‌زمان‌سازی.
