[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_net

الأساس المشترك لروستما الشبكة في hio. يضع الأجزاء المشتركة بين محركات النقل في طبقة واحدة: تحليل العنوان الحرفي في موقعه، وحوض مخازن مؤقتة يُنشأ كسولاً لكل نواة، وبنّاء خيارات المقابس، ومقابض مقابس خطية لم تتبنّها أيّ نواة بعد.

صُمّمت الواجهات حول حلقة أحداث أحادية النواة. يحتفظ `NetCore<D>` بمحرّك وحوض مخازن مؤقتة، ويمثّل `Unbound<D>` مقابس مُهيّأة لكن غير مسجّلة، بينما لا يحلّل `ToSockAddr` عناوين رقمية فحسب، ولا يجري استعلامات نطاق.

## خصائص أساسية

- تحليل العنوان بدون تخصيص: يحلّل `to_sock_addr` و`first_sock_addr` في `ToSockAddr` النصّ في موقعه إلى `SocketAddr` دون تحليل نطاق. يحفظ `SingleAddrIter` النتيجة في حقل `Option<SocketAddr>` على المخزن الفوقاني، وتُستنتج `size_hint` و`count` و`ExactSizeIterator::len` من هذا الحقل الواحد. نُفّذ على `str` و`String` و`SocketAddr` و`SocketAddrV4` و`SocketAddrV6` و`(IpAddr, u16)` و`(Ipv4Addr, u16)` و`(Ipv6Addr, u16)` و`([u8; 4], u16)` و`([u8; 16], u16)` و`(&str, u16)` و`(String, u16)` و`[SocketAddr; N]` و`&T`؛ ويُعاد `NetError::InvalidAddr` عند نصّ غير صالح، و`NetError::EmptyAddr` عند مصدر فارغ.
- حوض مخازن مؤقتة كسول: يستخدم `NetBufPool<D>` خليّتين من `OnceCell` لحفظ حوض المحرّك المؤسّس وحوض الساحة المحلية على التوالي. يُقيّم `NetBufPool::new` و`NetCore::new` خانة فارغة فقط دون تخصيص مخازن؛ `driver_pool` يطلب من `NetDriver::buf_pool_new` عند الاستدعاء الأول فقط، ولا يُخزَّن الفشل، ويُعاد المحاولة عند الاستدعاء التالي؛ `local_pool` يُقيم الحوض باستخدام `BufPool::with_cfg` عند الاستدعاء الأول فقط. يختار `alloc(size)` أصغر `SizeClass` يتّسع لحجم `size`، بينما يأخذ `alloc_class(class)` فئة الحجم المحدّدة مباشرة.
- خطّاف استرداد بتردّد 1 Hz: عند إنشاء الحوض المحلي، إذا كان ضمن `hio_exec::CoreContext` بالفعل، يُسجَّل كـ `ReclaimHook` عبر `hio_exec::try_register_reclaim`، ثمّ تستدعي نبضة الاسترداد الثوانيّة للمنفّذ `on_reclaim` لتحرير الساحة الخاملة. يُبلّغ `is_reclaim_registered` عن نتيجة التسجيل؛ عند عدم الدخول إلى السياق يبقى الحوض غير مسجَّل، ويمكن إنشاءه قبل بدء الحلقة. يُحرّك `trim_idle_rss(now_ns)` نفس سير الاسترداد يدوياً عندما يكون الحوض قائماً، ولا يُنشأ حوض غير منشأ بسبب ذلك؛ يُلغى تسجيل الخطّاف عند إتلاف `NetBufPool`.
- مقبض غير مرتبط خطي: يُغلّف `Unbound<D>` كائن `NetDriver::UnboundSock`، ويحفظ `Domain` و`SockType`، ويُحرَّك بالقيمة عبر الخيوط. يستهلك `adopt` المقبض ويستدعي `NetDriver::sock_adopt` على النواة المستهدفة، فلا يمكن تسجيل المعرّف نفسه مرّتين. `SockOpt` بنّاء قابل للنسخ لـ `SockCfg`، ويوفّر `with_reuse_addr` و`with_reuse_port` و`with_reuse_addr_port` و`with_nodelay` و`with_snd_buf` و`with_rcv_buf` و`with_buf_size` و`with_v6_only`. يُشارك `NetCore<D>` المحرّك والحوض عبر خليّتَي `Rc`، و`clone` يزيد عداد المراجع فقط.
- اقتران منخفض ومزامنة خيوط غائبة: يعتمد هذا الصندوق على `hio_trait` و`hio_buf` و`hio_exec` فقط عدا `thiserror`، ولا يعتمد على `hio_sync` أو `hio_dns` أو صناديق البروتوكولات. يحافظ `NetBufPool` على `!Send + !Sync` عبر `PhantomData<*mut ()>`، وتورث `NetCore<D>` القيود نفسها عبر `Rc<NetBufPool<D>>` في داخلها؛ لا يُحرَّك عبر الخيوط سوى ملكية `Unbound<D>`. تُنظَّم حالة الحوض بواسطة `Rc` و`Cell` و`RefCell`، دون أوامر ذرّية أو أقفال.

## بنية الوحدات

- `src/lib.rs`: إعلانات الوحدات، وتوثيق الصندوق على مستوى الصندوق، وقيد المراجعة العام، وإعادة تصدير جذر الصندوق.
- `src/error.rs`: فرع فشل `NetError`، وسمّ `Result<T>`، والتحويل إلى `std::io::Error`.
- `src/addr.rs`: `ToSockAddr` و`SingleAddrIter` وكلّ تنفيذات مصادر العنوان.
- `src/pool.rs`: `NetBufPool` و`NetBufPoolCfg` و`DEFAULT_DRIVER_BUF_CAP` و`DEFAULT_DRIVER_BUF_LEN`.
- `src/sock.rs`: `SockOpt` و`Unbound<D>` و`NetCore<D>`.
- `examples/net_base.rs`: عرض شامل لتحليل العنوان، وحوض مخازن مؤقتة كسول، ومقبس غير مرتبط.

## مثال استخدام

ما يلي مثال قابل للتشغيل كاملاً يقابِل `examples/net_base.rs`：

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

## خلفية التصميم

يُسلّم `ToSocketAddrs` في المكتبة القياسية النصّ إلى تحليل النطاق، وقد يخصّص وقد يعطّل، ويربط التحليل العددي مع تحليل الاسم في مسار واحد. يتحمّل `hio_net` العناوين العددية فقط: يُسلَّم النصّ محلياً إلى `SocketAddr::parse`، وتُترك سلاسل النطاق للطبقة العليا `hio_dns`. يُوحّد `ToSockAddr` عبر خاصية (trait) مصادر مثل النصّ و`SocketAddr` وفرائط العنوان مع المنفذ والمصفوفات، فلا يحتاج كود البروتوكول إلى التمييز عن نوع ما يقدّمه المستدعي؛ ويُمكّن `SingleAddrIter` عودة نتيجة مفردة كشكّال دون تغليف أو تخصيص `Vec`.

يعتمد اختيار حوض المخازن المؤقتة على ما إذا كانت الوصلة تستخدم الاستقبال المؤسّس فعلاً. البرامج التي ترسل وتستقبل عبر مقابس عادية لا تحتاج حوض المحرّك، والبرامج التي تجرى عليها بروتوكولات قليلة لا تحتاج ساحة كبيرة. مؤسّستا `OnceCell` تؤجّلان إنشاء الحوض حتى أول استعارة، و`NetBufPool::new` لا يولّد تخصيصاً على الكومة بذاته، بينما يخصص `NetCore::new` `Rc` واحدة للمقبض المشترك فقط؛ لا يُكتب فشل `driver_pool` في الخانة، لتفادي جعل الحوض غير متاح نهائياً بسبب خطأ لحظي. يُوزّع المحرّك حوضه بعدد كتل ثابت، ويُطابق الحوض المحليّ الساحة وفق فئات الحجم، ولكلٍّ دور مختلف، فلا يُحرّك أحدهما الآخر.

تتوسّع الساحة عند هجمة حركة، وبعد انتهاء الهجمة لا تزال الكتل الخاملة تحتلّ صفحات مُرقّمة. كل نواة تملك بالفعل نبضة استرداد للمنفّذ، فلا يحتاج الحوض سوى التسجيل كـ `ReclaimHook`، دون مؤقّت داخلي أو خيط خلفي؛ دقّة الثانية كافية لاسترداد الذاكرة الخاملة دون أن يكون الاسترداد عبئاً في حدّ ذاته. يعلَّق الاسترداد على المنفّذ لا على الحوض: لتحديد الخمول مصدر ساعة موحّد، فلا يحمل الحوض مؤقّتا، ولا يفترض وجوده داخل حلقة عاملة.

لا يمكن تسجيل مُعرِّف المقبس سوى مرّة واحدة، ويُترجم `Unbound` هذه القيود إلى نظام الأنواع عبر `adopt` الاستهلاكي: يُمرَّر المقبض بالقيمة، وبعد التبني لا يبقى الأصل. حالة الحوض تخصّ نواة واحدة، ويجعل `!Send + !Sync` في `NetBufPool` مشاركة عبر الخيوط خطأ تجميع؛ عبر النوى لا يُحرَّك سوى `Unbound`، والمقبض الخام الذي يحمله هو `Send`. هكذا لا حاجة لعدّادات ذرّية أو أقفال، والصحة مضمونة بالملكية لا بطُليّات المزامنة.
