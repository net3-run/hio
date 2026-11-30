[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mac

الواجهة الخلفية لنظام macOS في وقت تشغيل hio، مُنفَّذة مباشرةً فوق واجهة `kevent64` في `kqueue`، وتوفر لحلقة التنفيذ أحادية النواة إدارة الطوبولوجيا وجودة الخدمة، والتنبيه بين الخيوط، وتخزين جاهزية المقابس مؤقتًا، ودعم TCP وUDP ومقابس نطاق Unix، وتجمع ملفات يُشغَّل عند الطلب.

لا يوفّر macOS الواجهة `eventfd`، ولا يتيح تقديم طلبات غير متزامنة للمقابس. يشغّل `hio_mac` الحلقة باستخدام واصف `kqueue` واحد، وتتجمع عمليات الإرسال واستلام الإكمالات والتنبيه في المسار نفسه؛ أما الملفات العادية فلا يمكن إدارتها عبر `kqueue`، لذا تُحال إلى خيوط تجمع الملفات الذي يُشغَّل عند الطلب.

## المزايا الجوهرية

- حلقة أحداث بمُصِفّ واحد: الإرسال والحصاد والإيقاظ يشاركون مُصِفّ `kqueue` واحدًا؛ تُقسَّم التغييرات إلى دفعات من 128 تُمرَّر إلى النواة مع قراءة استجابة `EV_ERROR`، وحدُّ دفعة الأحداث 128 أيضًا.
- الجاهزية المُشغَّلة بالحواف: عند التبنّي الأول، تُخزَّن `EVFILT_READ` و`EVFILT_WRITE` (`EV_CLEAR`) مؤقتًا، ثم تُرسل طلبات تسجيلها دفعةً واحدة مع الجولة التالية من `submit_wait`، ولا تُرسل أي تغييرات أثناء الإرسال والاستقبال في الحالة المستقرة؛ ويتصل كل مقبس مباشرةً بذاكرة تخزين مؤقت أحادية النواة عبر `Rc<SockReady>`، فيكون المسار السريع خاليًا من الأقفال.
- الإيقاظ بين الخيوط: `MacWake` يحتفظ بعلامة يقظة مشتركة وبـ `EVFILT_USER` المُسجَّل؛ عند تشغيل الحلقة المستهدفة يُغَيَّر العلم فقط، ولا يدخل `NOTE_TRIGGER` إلى النواة إلاّ إذا كان الهدف نائمًا أو على وشك السُّموت.
- توزيع جودة الخدمة: يحلّل `MacTopo` نوى الأداء ونوى الكفاءة من `hw.perflevel*`، ويضبط فئة جودة الخدمة في `pthread` عند التوزيع، مع إضافة تلميح اتِّصاف كاش Mach.
- تجمع أقراص اختياري: يبدأ `FsPool` عند أول عملية على الملفات، وتستقر خيوط العمل على أنوية الأداء بفئة `QOS_CLASS_USER_INITIATED`، لتفادي تكبّد زمن انتقال التنبيه بين العناقيد عند اندفاع العمليات المتزامنة؛ وتتواصل النواة وخيوط العمل عبر حلقتين للمنتج الواحد والمستهلك الواحد بمحاذاة 128 بايت، ويُحصر حجم خانات الحلقة في سطر تخزين مؤقت واحد (`FsOp` ≤ 48 بايت، و`SubJob` و`DoneJob` ≤ 64 بايت)، وتُعاد صناديق `OpenPath` و`IovSet` غير المستخدمة إلى التجمع لإعادة استخدامها.
- الإتلاف المتزامن: ينفّذ `Drop` لكلٍ من `MacFile` و`MacSock` تحرير الواصفات وتسجيلات الجاهزية مباشرةً عبر `file_drop` / `sock_drop` الافتراضيين في خيط الاستدعاء، من دون تخصيص مهام أو الاعتماد على تشغيل الحلقة.
- شرائح ميزات متعامدة: كلٌّ من `net` و `tcp` و `udp` و `uds` و `fs` مُبوَّبة بشكل مستقلّ، وتُدخَل البدائيات المقابلة عند الحاجة.

## بوابة الميزات

| اسم الميزة | التفعيل المرتبط | القدرات الجديدة                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| الميزة الفارغة الافتراضية | لا شيء | `MacPlatform`، `MacDriver`، `MacWake`، `MacTopo`، `MacClock`، `mono_now_ns`، `AuxDrain`، `MacError`  |
| `net`      | لا شيء | `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، جدول جاهزية المقابس                                |
| `tcp`      | `net`    | تنفيذ `TcpDriver`، إنشاء اتصال عبر `connectx`، إرسال واستقبال متجهي، استلام مُدار وفقًا لتوجيه `kevent64_s::data`                    |
| `udp`      | `net`    | تنفيذ `UdpDriver`، إرسال واستقبال دفعات من 64 حزمة، إرسال واستقبال ECN، التحقق من وجهة المقبس المتصل                                        |
| `uds`      | `net`    | `UdsDriver`، `UdsHandlePassDriver` (تمرير ذرّي متعدد المُقابض عبر `SCM_RIGHTS`)                                    |
| `fs`       | لا شيء | `MacFile`، `FsOp`، `FsPool`، مجموعة الملفات غير المتزامنة الكاملة مع `FsExtDriver`، `FsBulkDirDriver` (`getattrlistbulk`)    |
| `watch`    | لا شيء | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/أنابيب) و `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | لا شيء | `ShmDriver` و `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | لا شيء | `ProcSpawnDriver` (إرث قائمة الأسماء البيضاء عبر `posix_spawnp`، `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | لا شيء | `TtyDriver` و `MacRawGuard`                                                                         |
| `signal`   | لا شيء | `SignalDriver` و `MacSignal` (`EVFILT_SIGNAL`)                                                     |

عند تفعيل `fs` و `tcp` معًا، يُنفِّذ `MacDriver` أيضًا `SendFileDriver` لنقل مقاطع ملفات إلى المقابس عبر `sendfile` في Darwin.

## تخطيط الملفات

- `src/lib.rs`: تنظيم الوحدات، وبوابات الميزات، والتصديرات العامة لجذر crate.
- `src/error.rs`: `MacError` والتحويل إلى `io::Error`.
- `src/topo.rs`: تحليل البنية وتوزيع جودة الخدمة عبر `MacTopo`، و `MacClock`، و `mono_now_ns`.
- `src/wake.rs`: علامة اليقظة المشتركة وتطبيق الإيقاظ عبر `EVFILT_USER` في `MacWake`.
- `src/kqueue.rs`: `MacPlatform`، `MacDriver`، `AuxDrain`، وحلقة أحداث `kevent64`.
- `src/net.rs`: `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، ترميز عناوين المقابس وانتظار الجاهزية.
- `src/tcp.rs`: `TcpDriver`، إنشاء اتصال عبر `connectx`، إرساليات متجهية، استلام مُدار، و `sendfile`.
- `src/udp.rs`: `UdpDriver`، `MsghdrX`، معالجة دفعات `recvmsg_x` / `sendmsg_x` مع تراجع حزمة-بحزمة.
- `src/uds.rs`: `UdsDriver`، ترميز عناوين نطاق Unix واسترجاع مسارات قديمة.
- `src/fs_pool.rs`: `FsPool`، حلقات مُنتِج واحد مُستهلك واحد، `FsOp`، `FsFuture`، `FsOutcome`.
- `src/fs.rs`: `MacFile`، `FsDriver` و `SendFileDriver`.
- `examples/wake_cancel.rs`: استعراض الإيقاظ بين الخيوط، والتفريغ المساعد، والإرسال المؤقَّت، واسترجاع الكسَل.

## الاستخدام والواجهات

النموذج القابل للتنفيذ الكامل أدناه يقابل `examples/wake_cancel.rs`:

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

### المُشغِّل الأساسي والإيقاظ بين الخيوط

- يُنفِّذ `MacPlatform` واجهة `Platform`، ويعيد `probe_topo` كائن `MacTopo`، و `new_driver` يُنشئ `Rc<MacDriver>` مرتبطةً بالخيط الحالي مع `MacWake` قابلةً للتمرير بين الخيوط. و `MacDriver::new` مكافئ متاح.
- يُنفِّذ `MacDriver` واجهة `IoDriver`، ويوفّر `flush_submit` و `submit_wait` و `reclaim_idle` و `local_wake`. و `submit_wait(None)` ينتظر حتى الانتهاء أو الإيقاظ أو الإشارة، بينما `Some(d)` يقيّد مدة الانتظار؛ أيُّ مُهلة تتجاوز `i32::MAX` ثانيةً تُقطَع.
- يوفر `MacDriver` أيضًا `cfg` و `kq_fd` و `wake_event_cnt` و `pending_change_cnt` و `register_aux_drain`. عند تفعيل `net` يتوفّر `ready_live_cnt` و `ready_seg_cnt`؛ وعند تفعيل `fs` يتوفّر `fs_pool_started` و `fs_pool`.
- يعيد `AuxDrain::drain` عدد المدخلات المعالجة في الدورة الحالية. تُفرِّغ `submit_wait` المصادر المُسجَّلة مرةً قبل السُّموت ومرةً بعد العودة، لذا لا تحتاج المدخلات التي يدفعها الخيط الأساسي إلى انتظار مؤقِّت، بينما تصل مدخلات الخيوط الأخرى مع الإيقاظ.
- يُنفِّذ `MacWake` واجهة `RemoteWake`، ويمكن استدعاء `wake` من أيّ خيط. بعد إغلاق المعرِّف يصبح الاستدعاء عمليةً فارغة؛ وأثناء تشغيل الحلقة المستهدفة يُضبط العلم المشترك فقط، ولا يُثَّار `EVFILT_USER` إلاّ إذا كان الهدف خاملًا.

### اكتشاف البنية والساعة

- يُنفِّذ `MacTopo` واجهة `Topology`، ويقرأ `hw.nperflevels` إلى جانب `hw.perflevel{level}.logicalcpu` و `hw.perflevel{level}.physicalcpu`، ويعلِّم المستوى صفرًا كنوات أداء والبقية كنوات كفاءة؛ عند غياب هذه الشجرة يتراجع إلى `hw.logicalcpu` و `hw.ncpu` و `hw.physicalcpu`.
- يضبط `pin_current` فئة جودة الخدمة `QOS_CLASS_USER_INTERACTIVE` أو `QOS_CLASS_UTILITY` بحسب نوع النواة، ويكتب تلميح اتِّصاف الكاش عبر `thread_affinity_policy`؛ يقرأ `pin_verify` سياسة الاتِّصاف عكسيًا، وعند عدم دعم النواة للاستعلام يتّخذ تلميح جودة الخدمة الخاصّ بهذا الخيط.
- يُنفِّذ `MacClock` واجهة `Clock`، وتقرأ كلٌّ من `now_ns` و `mono_now_ns` قيمة `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. هذه الساعة يوفِّرها commpage، ولا تدخل القراءة أيَّ استدعاء نظام، وتبقى أحادية التزايد طوال دورة حياة العملية.
- وُجود وحدة `platform` في تجميعات macOS فقط، و `IS_NATIVE` ثابتةٌ صحيحة دائمًا.

### المقابس والفرزات العامة

يتطلَّب تفعيل ميزة `net`.

- يغلّف `UnboundSock` مُصِفّات لم تُسنَد بعد إلى حلقة، ويُنفِّذ `AsRawFd` و `AsFd`، ويمكن الاطّلاع على عائلة البروتوكول والنوع عبر `domain` و `sock_type`، مع ترحيله بالقيمة بين النوى.
- يُمثِّل `MacSock` مقبسًا تبنّته الحلقة، ويوفّر `raw_fd` و `domain` و `sock_type` و `AsRawFd`. هذا النوع غير قابل للتمرير بين الخيوط، ويُعيد خانة الجاهزية عند التفكيك.
- يوفّر `MacBufPool` كلًّا من `buf_cap` و `buf_len` و `live_block_cnt` و `total_arena_cnt` و `mapped_byte_cnt`؛ ويوفّر `MacManagedBuf` كلًّا من `len` و `cap` و `is_empty` و `class` و `as_slice`، ويُنفِّذ `Deref<[u8]>` و `AsRef<[u8]>` و `IoBuf` و `IoBufMut` و `SetLen`.
- ينفّذ `MacDriver` الواجهة `NetDriver`، ويوفّر `sock_open` و`sock_adopt` و`sock_from_std_tcp` و`sock_from_std_udp` و`buf_pool_new` و`sock_close` و`sock_drop` الافتراضي. تُضبط جميع الواصفات المنشأة حديثًا بصورة موحدة على وضع عدم الحجب مع تفعيل `FD_CLOEXEC` و`SO_NOSIGPIPE`، وتُطبَّق إعادة استخدام العنوان و`TCP_NODELAY` وأحجام مخازن الإرسال والاستقبال المؤقتة و`IPV6_V6ONLY` وفقًا لـ`SockCfg`.
- يُرمَّز العنوان بكتابة `sin_len` أو `sin6_len`؛ عند فكّ الترميز يتحقَّق أولًا من كفاية الطول لتغطية عائلة العنوان ومتغيّره المقابل، ثمّ تُقرأ الحقول.

### نقل TCP وإرسال الملفات

- عند تفعيل `tcp`، يُنفِّذ `MacDriver` واجهة `TcpDriver`: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown`.
- يُفضِّل `tcp_connect_with` استدعاء `connectx` وإرسال الحزمة الأولى مع SYN؛ عند رفض النواة لهذا الاستدعاء يتراجع إلى `connect` العادي مع إرسال. بعد اكتمال إنشاء الاتصال غير المتزامن، تُستخدَم `SO_ERROR` للتمييز بين النجاح والرفض.
- تستخدم الإرساليات المتجهية `readv` و `writev`؛ تُوضَع حتى 16 عنصر `iovec` على المعيل، وما يتجاوزها يُنقل إلى الكومة مع حدّ `IOV_MAX`. و `tcp_send_zc` لا يملك مسارًا بدون نسخ في Darwin، وهو مطابق لـ `tcp_send`.
- تقرأ `tcp_recv_managed` تلميح عدد البايتات الذي تحمله حدث الجاهزية، وعند الحاجة تتحقَّق عبر `FIONREAD` ومعطِّفة واحدة `MSG_PEEK`، ثمّ تستعير أصغر كتلة بركة تناسب التلميح؛ عند عدم دقّة التلميح تُعاد الكتلة إلى البركة وتُستأنف الحلقة في السُّموت.
- عند تفعيل `fs` و `tcp` معًا، يستخدم `MacDriver::send_file_fd` و `SendFileDriver::send_file_raw` أمر `sendfile` لنقل مقاطع الملفات. تكتب النواة عدد البايتات المُتقدَّم حتى عند `EAGAIN` أو المقاطعة بإشارة، فتُحرِّك الحلقة الإزاحة بناءً على ذلك؛ الطلبات بطول صفر تعود مباشرةً قبل الاستدعاء.

### معالجة دفعات UDP و ECN

يتطلَّب تفعيل ميزة `udp`.

- يُنفِّذ `MacDriver` واجهة `UdpDriver`، وتشمل: تهيئة متزامنة (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، وإرسال واستلام غير متزامن لحزمة واحدة أو دفعات (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`)، ومسارات سريعة غير متزامنة (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`).
- حدُّ الدفعة الواحدة 64 حزمة. تُستخرَج `recvmsg_x` و `sendmsg_x` عبر `dlsym(RTLD_DEFAULT, ...)` عند أول استخدام وتُخزَّن كاشًّا لكل عملية؛ عند غياب الرمز أو إعادته `ENOSYS` أو `ENOTSUP` أو `EOPNOTSUPP` يتراجع الإرسال/الاستلام حزمة-بحزمة إلى `recvmsg` و `sendmsg`. في تجميعات التصحيح يمكن ضبط `HIO_MAC_UDP_NO_MSG_X` لفرض المسار التراجعي.
- يُعلَن `MsghdrX` مطابقًا لـ `struct msghdr_x` في XNU، وتُثبَّت إزاحة كل حقل من حقول `msghdr` العامة وحجم البنية ككلّ ومحاذاتها على تلك البنية عبر مُتأكيدات وقت الترجمة.
- تقرأ جهة الاستلام فئة التدفّق لكل حزمة عبر `IP_RECVTOS` أو `IPV6_RECVTCLASS`، وتأخذ الخانتين المنخفضتين كنقطة شيفرة ECN؛ و `set_tos_ecn` تكتب في `IP_TOS` و `IPV6_TCLASS` على التوالي.
- أرسل الدفعات على المقابس المتصلة يبدأ بقراءة الطرف المقابل عبر `getpeername` ومطابقة كل حزمة؛ عند عدم التطابق يُبلَّغ `EISCONN` لتجنُّب أن تتجاهل `sendmsg_x` عنوان الوجهة صامتًا في المسار السريع للاتصال.
- يقبل `set_gro` الطلب دون تنفيذ الدمج، وتعيد `gso_max_seg` القيمة 1؛ و `udp_send_gso` تمرِّر كل مقطع كحزمة مستقلة إلى استدعاء الدفعة.

### مقابس نطاق Unix

يتطلَّب تفعيل ميزة `uds`.

- يُنفِّذ `MacDriver` واجهة `UdsDriver`، ويوفّر `uds_bind` و `uds_listen` و `uds_accept_unbound` و `uds_connect` و `uds_recv` و `uds_send` و `uds_shutdown`.
- يجب أن يكون المسار مسار ملفات غير فارغ: الأسماء التجريدية التي يبدأ بايتها الأول بـ NUL تُرفَض، ويُرفَض أيضًا أيّ NUL داخليّ أو طول المسار مع NUL الختاميّ الذي لا يتّسع في `sun_path`؛ عند الترميز تُكتب `sun_len` بطول يغطي عائلة العنوان والمسار و NUL الختامي.
- عند مواجهة `EADDRINUSE` في `uds_bind`، يُصلُّ مجسّ حزم إلى المسار أولًا: فقط العنصر القديم الذي لا يزال ملف مقابس ويعيد `ECONNREFUSED` يُحذف ثم تُعاد المحاولة، بينما يبقى المُنصت النشط والملفات العادية والمجلدات والروابط الرمزية كما هي.

### عمليات الملفات وبركة الأقراص

يتطلَّب تفعيل ميزة `fs`.

- يوفّر `MacFile` كلًّا من `raw_fd` و `AsRawFd` و `Debug`. يُحفَظ المُصِفّ كـ `Rc<OwnedFd>`، وتحتفظ كل عملية قائمة بنسختها الخاصة؛ بعد إلغاء الـ future وإسقاط المعرِّف، يُغلق المُصِفّ بواسطة آخر مالك.
- تُطلَق `FsPool` عبر `MacDriver::fs_pool` عند الطلب. تعيد `submit` كائن `FsFuture`، وتعيد `submit_batch` متجه `Vec<FsFuture<R>>` مرتَّبًا بترتيب المدخلات، وكل مخرجاتها على شكل `(FsOutcome, R)`؛ وتُستخدَم `live_slot_cnt` و `in_flight_cnt` و `skipped_cancel_cnt` و `worker_qos` لأغراض المراقبة.
- يوفّر `FsOp` كلًّا من `nop` و `callback`، وأيضًا مُنشِئَين غير آمنَين `read_at` و `write_at` يتطلَّبان من المُستدعي ضمان بقاء المُصِفّ والفرزة حيّين. عند إسقاط الـ future مبكرًا، تُختَصَر المسار بحسب علم الإلغاء في خانة الحلقة، والحمولة المتروكة تبقى ملاصقةً للخانة حتى يحرّرها الخيط الأساسي عند تفريغ أحداث الاكتمال.
- بين الخيط الأساسي وخيط العمل حلقتان من 256 خانة بمُنتِج واحد ومُستهلك واحد، وكلّ فهرس يشغل صفّ كاش 128 بايتًا؛ يُنفَّذ حاجز `SeqCst` قبل دخول خيط العمل في السُّموت وقبل رنين الجرس من الخيط الأساسي، لتجنُّب فقدان الإيقاظ بسبب إعادة ترتيب التخزين والتحميل على ARM64. يلتقط خيط العمل أيّ panic في العملية وينشر اكتمالًا خاطئًا لتجنُّب فقدان خانة الحلقة نهائيًا.
- ينفّذ `MacDriver` الواجهة `FsDriver`: `direct_supported` و`file_open` و`file_read_at` و`file_write_at` و`file_sync` و`file_set_len` و`file_alloc` و`file_advise` و`file_stat` و`file_close` و`file_drop` الافتراضي، بالإضافة إلى `fs_stat` و`fs_mkdir` و`fs_mkdir_all` و`fs_unlink` و`fs_rmdir` و`fs_rename` و`fs_sync_dir` و`fs_read_dir`.
- لا يتوفَّر `O_DIRECT` في Darwin، وتعيد `direct_supported` صحيحًا؛ عند الفتح يُغلَّق كاش التخزين الموحَّد للمُصِفّ عبر `F_NOCACHE`، ورفض هذا التلميح يُفشل الفتح؛ و `no_cache` يُغلق الكاش بأقصى جهد. تُسلَّم القراءات والكتابات العادية إلى خيط العمل عبر `pread` و `pwrite` بطول لا يتجاوز `i32::MAX` في المرة الواحدة؛ والمعرِّفات بحالة `O_APPEND` تستخدم `write` بدلًا من ذلك لأن XNU يتخلّى عن دلالة الإلصاق مع `pwrite`.
- تتّبع `SyncMode::Data` و `SyncMode::Barrier` في `file_sync` مسار `F_BARRIERFSYNC`، بينما `SyncMode::Full` يتّبع `F_FULLFSYNC`؛ عند عدم دعم القرص للأمر المقابل يُرجَع إلى `fsync`. وتفتح `fs_sync_dir` المجلد بـ `O_DIRECTORY` ثمّ تنفّذ `F_FULLFSYNC`.
- تُرسّب `file_alloc` عبر `F_PREALLOCATE` مع `F_PEOFPOSMODE` حتى النهاية المستهدفة، متطلبةً الاستمرارية أولًا؛ عند الفشل تُعيد المحاولة دون استمرارية. وتستخدم `file_advise` مفتاح `F_RDAHEAD` للقراءة الاستباقية التسلسلية، بينما `Advise::DontNeed` تعود مباشرةً.

### التجميع المتقاطع غير macOS

في أهداف غير macOS لا يُترجم المُشغِّل ولا وحدات الشبكة والملفات، ولا تُصدَّر إلاّ `MacError` وتحويل `From<MacError> for io::Error`، كما لا توجَد وحدة `platform`. وبالتالي يمكن للمساحة العلوية إتمام الترجمة والتدقيق متعدد المنصّات على Linux و Windows وغيرها.
