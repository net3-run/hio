[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

hio نیٹ ورک اسٹیک کا مشترک بنیادی طبقہ۔ یہ مختلف ٹرانسمیشن بیک اینڈز کے مشترکہ حصوں کو ایک ہی سطح پر رکھتا ہے: ایڈریس لٹیرلز کا مقامی حل، کور-بائی-کور جھمٹیدار بفر پولز، سوکیٹ آپشنز بلڈر، اور ایسی لکیری سوکیٹ ہینڈلز جن پر ابھی کوئی کور قبضہ نہیں کیا۔

انٹرفیس سنگل کور ایونٹ لوپ کے گرد ڈیزائن کیا گیا ہے۔ `NetCore<D>` ایک ڈرائیور اور ایک بفر پول رکھتا ہے، `Unbound<D>` سے مراد وہ سوکیٹ ہے جو سیٹ کردہ لیکن رجسٹرڈ نہیں، `ToSockAddr` صرف نمبر ایڈریس حل کرتا ہے، ڈومین نیماں نہیں کرتا۔

## بنیادی خصوصیات

- زیرو آلوکیشن ایڈریس حل: `ToSockAddr` کے `to_sock_addr` اور `first_sock_addr` متن کو مقامی طور پر `SocketAddr` میں حل کرتے ہیں، ڈومین حل نہیں کرتے۔ `SingleAddrIter` نتیجے کو اسٹیک پر `Option<SocketAddr>` میں محفوظ کرتا ہے، `size_hint`، `count` اور `ExactSizeIterator::len` سب اسی ایک فیلڈ سے اخذ ہوتے ہیں۔ `str`، `String`، `SocketAddr`، `SocketAddrV4`، `SocketAddrV6`، `(IpAddr, u16)`، `(Ipv4Addr, u16)`، `(Ipv6Addr, u16)`، `([u8; 4], u16)`، `([u8; 16], u16)`، `(&str, u16)`، `(String, u16)`، `[SocketAddr; N]` اور `&T` کے لیے نافذ کیا گیا ہے؛ غیر قانونی متن پر `NetError::InvalidAddr` اور خالی ذریعہ پر `NetError::EmptyAddr` واپس آتا ہے۔
- جھمٹیدار بفر پول: `NetBufPool<D>` دو `OnceCell` استعمال کرتا ہے، ایک ڈرائیور منیجڈ پول کے لیے اور دوسرہ لوکل ارینا پول کے لیے۔ `NetBufPool::new` اور `NetCore::new` صرف خالی اسلوٹس بناتے ہیں، بفرز کی آلوکیشن نہیں کرتے؛ `driver_pool` پہلی کوال میں ہی `NetDriver::buf_pool_new` سے درخواست کرتا ہے، ناکامی کو محفوظ نہیں کیا جاتا، اگلی کوال میں دوبارہ کوشش ہوتی ہے؛ `local_pool` پہلی کوال میں ہی `BufPool::with_cfg` سے پول بناتا ہے۔ `alloc(size)` `size` کو سمیٹنے والا سب سے چھوٹا `SizeClass` چنتا ہے، `alloc_class(class)` مطلوبہ سائز کلاس کو براہِ راست لیتا ہے۔
- 1 Hz ریکلیم ہک: لوکل پول کی تخلیق پر اگر پہلے سے `hio_exec::CoreContext` میں ہو، تو `hio_exec::try_register_reclaim` کے ذریعے `ReclaimHook` کے طور پر رجسٹرڈ ہو جاتا ہے، ایگزیکوٹر کا ہر سیکنڈ ریکلیم ٹک پھر `on_reclaim` کوال کرتا ہے اور اڈل ارینا آزاد کرتا ہے۔ `is_reclaim_registered` رجسٹریشن کا نتیجہ بتاتا ہے؛ کنٹیکسٹ میں نہ ہونے پر پول غیر رجسٹرڈ رہتا ہے، اسٹارٹ اپ لوپ کے پہلے پول بنا سکتا ہے۔ `trim_idle_rss(now_ns)` پول موجود ہوں تو اسی ریکلیم عمل کو دستی طور پر چلاتا ہے، تخلیق نہ ہونے والا پول اس سے تخلیق نہیں ہوتا؛ `NetBufPool` کے تحلیل پر ہک منسوخ ہو جاتی ہے۔
- لکیری ان باؤنڈ ہینڈل: `Unbound<D>` `NetDriver::UnboundSock` کو وراپ کرتا ہے، `Domain` اور `SockType` محفوظ رکھتا ہے، ویلیو پر ختم کرکس ٹھریڈ نقل کرتا ہے۔ `adopt` ہینڈل کو ختم کرتا ہے اور ٹارگٹ کور پر `NetDriver::sock_adopt` کوال کرتا ہے، اسی لیے ایک ہی ڈیسکرپٹر دو بار رجسٹرڈ نہیں ہو سکتا۔ `SockOpt` `SockCfg` کا کاپی ایبل بلڈر ہے، جو `with_reuse_addr`، `with_reuse_port`، `with_reuse_addr_port`، `with_nodelay`، `with_snd_buf`، `with_rcv_buf`، `with_buf_size` اور `with_v6_only` فراہم کرتا ہے۔ `NetCore<D>` دو `Rc` کے ذریعے ڈرائیور اور پول شیئر کرتا ہے، `clone` صرف ریفرنس کاؤنٹ بڑھاتا ہے۔
- کم کپلنگ اور بغیر ٹھریڈ سنکرنائزیشن: کریٹ `thiserror` کے علاوہ صرف `hio_trait`، `hio_buf` اور `hio_exec` پر انحصار کرتا ہے، `hio_sync`، `hio_dns` یا پروٹوکول کریٹ پر نہیں۔ `NetBufPool` `PhantomData<*mut ()>` کے ذریعے `!Send + !Sync` برقرار رکھتا ہے، `NetCore<D>` اس کے اندر کے `Rc<NetBufPool<D>>` کے ذریعے اسی پابندی کا وارث ہے؛ کرس ٹھریڈ میں صرف `Unbound<D>` کی ملکیت منتقل ہوتی ہے۔ پول کے اندر کی حالت `Rc`، `Cell` اور `RefCell` سے منظم ہے، کوئی ایٹامک انسٹرکشنز یا لوکس نہیں۔

## ماڈول ڈھانچہ

- `src/lib.rs`: ماڈول اعلان، کریٹ درجہ دستاویزات، عالمی لینٹ پابندیوں اور کریٹ روٹ ری ایکسپورٹ۔
- `src/error.rs`: `NetError` کے ناکام شاخیں، `Result<T>` کے الیاس اور `std::io::Error` میں تبدیلی۔
- `src/addr.rs`: `ToSockAddr`، `SingleAddrIter` اور تمام ایڈریس ذرائع کی عملداری۔
- `src/pool.rs`: `NetBufPool`، `NetBufPoolCfg`، `DEFAULT_DRIVER_BUF_CAP` اور `DEFAULT_DRIVER_BUF_LEN`۔
- `src/sock.rs`: `SockOpt`، `Unbound<D>` اور `NetCore<D>`۔
- `examples/net_base.rs`: ایڈریس حل، جھمٹیدار بفر پول اور ان باؤنڈ سوکیٹس کا مکمل مظاہرہ۔

## استعمال کی مثال

ذیل میں مکمل چلانے یوگ مثال `examples/net_base.rs` کے مطابق ہے:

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

## ڈیزائن پس منظر

اسٹینڈارڈ لائبریری کا `ToSocketAddrs` متن کو ڈومین حل پر چھوڑ دیتا ہے، آلوکیشن بھی ہو سکتی ہے، بلاکنگ بھی، اور عددی حل اور نام حل کو ایک ہی راستے پر جکڑ دیتا ہے۔ `hio_net` صرف عددی ایڈریس سنبھالتا ہے: متن مقامی طور پر `SocketAddr::parse` کو دیا جاتا ہے، ڈومین اسٹرنگز اوپر کی تہہ کے `hio_dns` کے لیے چھوڑی جاتی ہیں۔ `ToSockAddr` ٹریٹ کے ذریعے متن، `SocketAddr`، ایڈریس اور پورٹ ٹیپلز، اور ایاریز جیسے ذرائع کو یکجا کرتا ہے، پروٹوکول کوڈ کو یہ جاننے کی ضرورت نہیں ہوتی کہ کوالر نے کون سا دی؛ `SingleAddrIter` ایک نتیجے کو بھی ائٹریٹر کے فارم میں واپس کرنے کی اجازت دیتا ہے، بغیر باکسنگ یا `Vec` کی آلوکیشن کے۔

بفر پول کے انتخاب کا انحصار اس بات پر ہے کہ کنکشن واقعی منیجڈ ریسیپشن استعمال کر رہا ہے یا نہیں۔ صرف معمولی سوکیٹس کے ذریعے بھیجنا اور موصول کرنے والے پروگراموں کو ڈرائیور پول کی ضرورت نہیں، اور تھوڑے پروٹوکول حل کرنے والے پروگراموں کو بڑے اریناس کی بھی ضرورت نہیں۔ دو `OnceCell` تخلیق کا وقت پہلی قرض لینے تک مؤخر کر دیتے ہیں، `NetBufPool::new` خود گیلڈ آلوکیشن پیدا نہیں کرتا، `NetCore::new` شیئرڈ ہینڈل کے لیے صرف ایک `Rc` الوکیٹ کرتا ہے؛ `driver_pool` کی ناکامی کا نتیجہ اسلوٹ میں درج نہیں کیا جاتا، تاکہ ایک عارضی غلطی سے پول مستقل طور پر دستیاب نہ رہے۔ ڈرائیور پول بیک اینڈ کے ذریعے مقررہ بلاکس میں الوکیٹ ہوتا ہے، لوکل پول سائز کلاس کے مطابق ارینا میپ کرتا ہے، دونوں کا مقصد مختلف ہے اس لیے ایک دوسرے کو متحرک نہیں کرتے۔

ارینا ٹریفک بٹے پر کشیدہ ہوتا ہے، بٹے کے بعد اڈل بلاکس ابھی بھی میپڈ پیجز پر قبضے میں ہوتے ہیں۔ ہر کور پر پہلے سے ایگزیکوٹر کا ریکلیم ٹک موجود ہے، پول کو صرف `ReclaimHook` کے طور پر رجسٹرڈ ہونا ہے، خود سے ٹائمر یا بیک گراؤنڈ ٹھریڈ کی ضرورت نہیں؛ ایک سیکنڈ کی دھڑام اڈل میموری ریکلیم کے لیے کفایت ہے، اور ریکلیم خود بوجھ نہ بنے۔ ریکلیم ایگزیکوٹر پر چنکی ہوئی ہے، پول پر نہیں: اڈل فیصلے کا ایک متحد کلک سورس موجود ہے، پول کو خود ٹائمر نہیں رکھنا، اور نہ یہ فرض کرنا ہے کہ وہ کسی چلتے لوپ میں ہے۔

سوکیٹ ڈیسکرپٹر صرف ایک بار رجسٹرڈ ہو سکتا ہے، `Unbound` اس پابندی کو کانسومنگ `adopt` کے ذریعے ٹائپ سسٹم میں لکھ دیتا ہے: ہینڈل ویلیو پر منتقل ہوتا ہے، قبول کرنے کے بعد اصل ویلیو مزید موجود نہیں رہتی۔ پول کی حالت سنگل کور کی ہے، `NetBufPool` کا `!Send + !Sync` کرس ٹھریڈ شیئرنگ کو کمپائل ایرر بناتا ہے؛ کرس کور میں صرف `Unbound` منتقل ہوتا ہے، جس کی ملکیت والا اصل ہینڈل `Send` ہے۔ اس طرح کوئی ایٹامک کاؤنٹس یا لوکس نہیں چاہیے، درستگی ملکیت سے یقینی ہے، سنکرونائزیشن پرنپس نہیں۔
