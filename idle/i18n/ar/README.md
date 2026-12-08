# hio_idle

طبقة الاستماع بالجملة للوصلات TCP الخاملة عالية الكثافة في hio، تُحوِّل الانتظار الخامل للوصلات طويلة العمر الضخمة من «مهمة غير متزامنة لكل وصلة» إلى مجموعة واحدة من الجداول المخطَّطة مع إعادة استخدام متعدد المسارات بالجملة على مستوى النظام التشغيلي.

لا يُدخِل مسار الأداء الحسّاس لـ `TcpStream` في الوصلات النشطة العادية أيّ بواب ميزات أو بايت إضافي على الإطلاق؛ بل بمجرد نقل الوصلات الصامتة إلى `IdleTcpSet<D, T>`، تُخزَّن المقابس الأصلية والبيانات الوصفية المضمنة الاختيارية `T` معبَّأةً على مستوى الصفحة، مع دعم مسارات سريعة للإطارات القصيرة عبر `try_recv` / `try_send` / `rearm` دون إيقاظ ولا توزيع مهام.

## مقارنة قياسات الذاكرة الفعلية

باستخدام مجموعة العمليات المعزولة المستقلة [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) (تتضمن إحصاءات الذاكرة العامة عبر `CountingAlloc` وعيّنات RSS للنظام التشغيلي، مع تحقّق تشغيلي من ملخّص XOR مطابق للاتجاهين):

Linux x86_64 (`sea` Ubuntu، 20,000 وصلة خاملة، 8 منافذ استماع):

| نموذج وقت التشغيل | زيادة الذاكرة عند الخمول (KiB) | ذروة زيادة الذاكرة (KiB) | استهلاك الذاكرة لكل وصلة (ب) | زيادة RSS عند الخمول (KiB) | استرداد الذاكرة عند الإغلاق الكامل |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` (مهمة لكل وصلة + مخزن مؤقت 4 KiB) | 94998.9 | 94999.9 | 4863 | 100032.0 | 99% |
| `tokio-readable` (`readable` بدون مخزن مؤقت لكل وصلة) | 14998.9 | 14999.9 | 767 | 20064.0 | 99% |
| `hio-readable` (مهمة بدون مخزن مؤقت لكل وصلة) | 22858.1 | 22860.1 | 1170 | 34712.0 | 93% |
| **`hio-idle` (`IdleTcpSet`، دون مهمة لكل وصلة)** | **311.2** | **21904.9** | **15** | **32464.0** | **78%** |

macOS aarch64 (محلي، 2,000 وصلة خاملة، 8 منافذ استماع):

| نموذج وقت التشغيل | زيادة الذاكرة عند الخمول (KiB) | ذروة زيادة الذاكرة (KiB) | استهلاك الذاكرة لكل وصلة (ب) | زيادة RSS عند الخمول (KiB) | استرداد الذاكرة عند الإغلاق الكامل |
| --- | ---: | ---: | ---: | ---: | ---: |
| `tokio-buf` | 9623.9 | 9624.3 | 4927 | 9744.0 | 100% |
| `tokio-readable` | 1623.9 | 1624.6 | 831 | 1728.0 | 100% |
| `hio-readable` | 1450.9 | 1451.1 | 742 | 1696.0 | 91% |
| **`hio-idle`** | **61.8** | **1115.2** | **31** | **1200.0** | **40%** |

عند مقياس 20,000 وصلة، لا يتجاوز الـ heap الخامل في وضع المستخدم لـ `hio-idle` سوى 1/305 من `tokio-buf` و 1/48 من `tokio-readable`، مع تحرُّر أكثر من 98% من الذاكرة المؤقتة بعد عودة الذروة إلى الخمول الثابت.

## التصميم الأساسي

- تخزين مضغوط للفجوات: `ParkedUnix<()>` ثابت 8 بايت، `ParkedWin<()>` لا يتجاوز 40 بايت؛ اعتمادًا على `[MaybeUninit<T>; 64]` بدون مُميِّز في `PagedGenSlab<T>` وإعادة استخدام الفجوات بـ `hole_li` بتعقيد $O(1)$، لا يُحتفظ بأيّ إطار مهمة أو مخزن استلام بعد إيقاف الوصلات بالجملة.
- Linux (`epoll_ctl_mod`): استخدام مُعرِّف `epoll` مدمج مع `EPOLLONESHOT`، حيث يُطلق `clear_read_ready` التفريغ الثاني فقط عندما يُنظَّف فعلاً بت الجاهزية المخزَّن؛ ومسار `io_uring` و`epoll` الأساسي للوصلات العادية بلا أيّ تعديل ولا حكم إضافي.
- macOS (إعادة تمهيد `EV_ONESHOT` مرفقة): تسجيل `kqueue` المدمج كإطلاق لمرة واحدة، وعند حدوث الحدث يُزال تلقائيًا في النواة، تُجمَّع تغييرات `rearm` في دفعة وتُقدَّم دفعةً واحدة عند دورة السحب التالية لـ `kevent64`، وعند `close` يُغلق fd مباشرةً بما يوفِّر استدعاء `EV_DELETE` للنظام.
- Windows (`WakePage` محاذاة 512 بايت + استكشاف صفر بايت): توظيف `WSARecv` صفر بايت بدون مخزن في IOCP (`ZeroRecvArm` / `ZeroRecvOwner`)، دون قفل مجمعات ذاكرة غير مقسَّمة؛ كل 64 فجوة تتشارك `WakePage` محاذاة 512 بايت واحدة، يحوِّل `RawWaker` بترصيص صارم للمؤشِّر بتّات 9 السفلية للوصول مباشرةً إلى عنوان الصفحة مع فحص الجيل، بما يمنع أيّ `Waker` معلق أو مشكلة ABA.
- مسارات سريعة مدمجة: تُنفَّذ `try_recv` و`try_send` و`rearm` مباشرةً على فجوة الإيقاف كإرسال واستلام غير حاسمين وإعادة تمهيد في الموقع، دون أن تُطلق الردود القصيرة أيّ إيقاظ أو إعادة فحص أو تسجيل جديد.
- إرجاع على مستوى الصفحة: بعد إفراغ الصفحة بالكامل عبر `close` أو `unpark`، يُستدعى `reclaim_idle()` لتحرير المتزامن لصفحات `Slab` الفارغة تمامًا ومقبض `WakePageHandle` في Windows إلى الموزِّع.

## تقييد الميزات

- البناء الافتراضي: يُترجَم فقط منصة المضيف الحالية ودعم `PagedGenSlab`.
- `mock`: تفعيل الذاكرة الخلفية الحتمية `MockIdleSet` للاختبارات والنماذج متعددة المنصات بدون نواة.

## تخطيط الملفات

- `src/lib.rs`: عهود `IdleKey` و`IdleEvent` و`IdlePollDriver` ونقطة الدخول الموحَّدة `IdleTcpSet<D, T>`.
- `src/unix.rs`: `ParkedUnix<T>` (8 بايت) المشترك بين Linux و macOS، وبتّات الحالة، وحلقة `UnixPoller` الرئيسية.
- `src/linux.rs`: `LinuxIdleSet<T>` المعتمد على `epoll` متداخل.
- `src/macos.rs`: `MacIdleSet<T>` المعتمد على `EV_ONESHOT` وطابور النقل الدفقي المرفق.
- `src/windows.rs`: `WakePage` محاذاة 512 بايت، حارس إلغاء `ZeroRecvOwner`، و`WinIdleSet<T>`.
- `src/mock.rs`: `MockIdleSet<T>` ضمن ميزة `mock`.
- `examples/basic.rs`: مثال قابل للتشغيل يغطي الإيقاف والانتظار على الجاهزية والإيقاظ للقراءة واسترداد الصفحات.

## الاستخدام والواجهة

المثال القابل للتشغيل الكامل التالي يقابل `examples/basic.rs`:

```rust
//! أدنى مثال لإيقاف وصلة TCP خاملة في `IdleTcpSet`.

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
