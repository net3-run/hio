# hio_mac

الطرف الخلفي لوقت تشغيل hio على macOS، مُنفَّذ مباشرةً فوق واجهة `kevent64` في `kqueue`، يوفِّر لحلقة التنفيذ أحادية النواة: إدارة الطوبولوجيا وجودة الخدمة، والإيقاظ بين الخيوط، وذاكرة جاهزية المقابس، و TCP، و UDP، ومقابِس نطاق Unix، ومخزون ملفات يُشغَّل عند الطلب.

macOS لا يتوفَّر فيه `eventfd`، ولا يمكن تقديم طلبات غير متزامنة على المقابس. يحمل `hio_mac` الحلقة بموصِّف `kqueue` واحد؛ والتقديم والحصاد والإيقاظ كلها تلتقي في مسار واحد؛ والملفات الاعتيادية لا يمكن تشغيلها عبر `kqueue`، فتُسلَّم إلى خيط مخزون الملفات الذي يُشغَّل عند الطلب.

## المزايا الجوهرية

- حلقة أحداث بمُصِفّ واحد: الإرسال والحصاد والإيقاظ يشاركون مُصِفّ `kqueue` واحدًا؛ تُقسَّم التغييرات إلى دفعات من 128 تُمرَّر إلى النواة مع قراءة استجابة `EV_ERROR`، وحدُّ دفعة الأحداث 128 أيضًا.
- جاهزية محفَّزة بالحافة: عند التبني الأولي، تُحجز `EVFILT_READ` و`EVFILT_WRITE` (مع `EV_CLEAR`) مؤقتًا، وتُسجَّل دفعةً واحدةً في جولة `submit_wait` التالية؛ فلا تُقدَّم تغييرات جديدة في وضع الثبات عند الإرسال والاستقبال. يشارك مُغلِّف المقبض المحركَ المشترك `hio_reactor::Sock`، ويتصل مباشرةً بذاكرة `Rc<SockReady>` أحادية النواة، دون أقفال في المسار الساخن. بعد نجاح التقديم، يُكتَب `set_registered(true)` مباشرةً استنادًا إلى البادئة المستهلكة، دون فكّ ترميز `udata` أو استعلام عن الجدول؛ تكلفة تعليمات مرشّح الأزواج مستقلة عن طول التغيُّر. تُدفع البادئة المستهلكة عبر مؤشر `change_head`، دون نقل الذيل. عند اقتطاع البادئة في منتصف زوج، يبقى ذلك الزوج معلَّقًا ويُطرح منه العدد المستهلك فقط. عند تحرير المقبس، تُوضع علامة ضريح على تغييراته وتُزال العناصر المعلَّقة المقابلة، ويُضغط الذيل دفعةً واحدةً عند التقديم التالي، دون إعادة ترتيب مؤشرات أخرى لكل مقبس.
- تحرير مؤجَّل مقسَّم: عند إغلاق حلقة وهي تستعير مُعرِّفًا، تُرتَّب عناصر التحرير في طوابير مجمَّعة حسب الحلقة المالكة؛ كل جولة تأخذ فقط مجموعة حلقتها، وعناصر التحرير المعلَّقة لحلقات أخرى لا تشارك في الفحص، وتُحرَّر المجموعات للحلقات المختفية بواسطة هذا الخيط قبل إكمال النواة.
- تكيّف الصفحة الأساسية والمحاذاة: خانات التخزين المؤقَّت الدُّفعي في `getattrlistbulk` تُقرَّب صعودًا وفق `hio_buf::page_byte()`، ومعلومات الحجم تُرجَع إلى الصفحة الأساسية عند عدم تقرير `statfs` لحجم الكتلة؛ فواصل `F_PREALLOCATE` تُقرَّب خارجيًا وفق `hio_buf::io_align()` (صفحة أساسية لا تقل عن 4 KiB)، ولم يعد يُعامل 4 KiB كحجم صفحة Apple Silicon.
- الإيقاظ بين الخيوط: `MacWake` يحتفظ بعلامة يقظة مشتركة وبـ `EVFILT_USER` المُسجَّل؛ عند تشغيل الحلقة المستهدفة يُغَيَّر العلم فقط، ولا يدخل `NOTE_TRIGGER` إلى النواة إلاّ إذا كان الهدف نائمًا أو على وشك السُّموت.
- توجيه جودة الخدمة: يحلّل `MacTopo` أنوية الأداء وأنوية الكفاءة من `hw.perflevel*`، ويضبط صنف `pthread` لجودة الخدمة عند التوجيه، مع إضافة تلميح تقارب ذاكرة Mach؛ حلقة الأحداث تأخذ `QOS_CLASS_USER_INTERACTIVE`، ويمكن لخيوط العمل المحاصرة أن تأخذ `QOS_CLASS_UTILITY` عبر `background_worker_init`، وعند رفض النواة يُحتفظ فقط بالصنف الموروث؛ صنف خيوط مخزون الأقراص يستكشفه `hio_fsblock` ذاتيًا.
- مخزون أقراص اختياري: يُشغَّل `hio_fsblock::FsPool` عند أول عملية ملفات، وتقيم خيوط العمل على أنوية الأداء بصنف `QOS_CLASS_USER_INITIATED`، لتجنُّب دفع تأخير الإيقاظ بين العناقيد أثناء الذروات المتزامنة؛ النواة والخيوط تتواصل عبر حلقتين SPSC بمحاذاة 128 بايت، وخانات الحلقة محدودة بسطر تخزين مؤقت واحد (`FsOp` ≤ 48 بايت، `SubJob` و`DoneJob` ≤ 64 بايت)، وتُعاد صناديق `OpenPath` و`IovSet` الخالية إلى المخزون لإعادة الاستخدام.
- الإتلاف المتزامن: ينفّذ `Drop` لكلٍ من `MacFile` و`MacSock` تحرير الواصفات وتسجيلات الجاهزية مباشرةً عبر `file_drop` / `sock_drop` الافتراضيين في خيط الاستدعاء، من دون تخصيص مهام أو الاعتماد على تشغيل الحلقة.
- شرائح ميزات متعامدة: كلٌّ من `net` و `tcp` و `udp` و `uds` و `fs` مُبوَّبة بشكل مستقلّ، وتُدخَل البدائيات المقابلة عند الحاجة.

## بوابة الميزات

| اسم الميزة | التفعيل المرتبط | القدرات الجديدة                                                                                             |
| ---------- | -------- | ---------------------------------------------------------------------------------------------------- |
| الميزة فارغة افتراضيًا | لا شيء       | `MacPlatform`، `MacDriver`، `MacWake`، `MacTopo`، `MacClock`، `mono_now_ns`، `AuxDrain`         |
| `net`      | لا شيء       | `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، جدول الجاهزية المشترك في `hio_reactor`                    |
| `tcp`      | `net`    | تنفيذ `TcpDriver`، إنشاء اتصال عبر `connectx`، إرسال واستقبال متجهي، استلام مُدار وفقًا لتوجيه `kevent64_s::data`                    |
| `udp`      | `net`    | تنفيذ `UdpDriver`، إرسال واستقبال دفعات من 64 حزمة، إرسال واستقبال ECN، التحقق من وجهة المقبس المتصل                                        |
| `uds`      | `net`    | `UdsDriver`، `UdsHandlePassDriver` (تمرير ذرّي متعدد المُقابض عبر `SCM_RIGHTS`)                                    |
| `fs`       | لا شيء       | `MacFile`، `FsOp`/`FsPool` من `hio_fsblock`، كامل الملفات غير المتزامنة مع `FsExtDriver`، `FsBulkDirDriver` (`getattrlistbulk`) |
| `watch`    | لا شيء | `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/أنابيب) و `MountWatchDriver` (`EVFILT_FS` + `getfsstat`) |
| `shm`      | لا شيء | `ShmDriver` و `MacShm` (`shm_open` + `mmap`)                                                       |
| `proc`     | لا شيء | `ProcSpawnDriver` (إرث قائمة الأسماء البيضاء عبر `posix_spawnp`، `Suspend`/`Resume`/`Kill`)                            |
| `tty`      | لا شيء | `TtyDriver` و `MacRawGuard`                                                                         |
| `signal`   | لا شيء | `SignalDriver` و `MacSignal` (`EVFILT_SIGNAL`)                                                     |

عند تفعيل `fs` و `tcp` معًا، يُنفِّذ `MacDriver` أيضًا `SendFileDriver` لنقل مقاطع ملفات إلى المقابس عبر `sendfile` في Darwin.

## تخطيط الملفات

- `src/lib.rs`: تنظيم الوحدات، وبوابات الميزات، والتصديرات العامة لجذر crate.
- `src/tune.rs`: استنتاجات بحتة غير مرتبطة بالمنصة: خرائط أصناف جودة الخدمة، تقريب فترات الانتظار إلى التقسيمات، تقريب فواصل `io_align` واسترجاع الاستكشاف، يمكن اختبارها وحيديًا على مضيف غير Darwin.
- `src/topo.rs`: تحليل طوبولوجيا `MacTopo` وتوجيه جودة الخدمة، استكشاف الصفحة الأساسية ونقص الطاقة، `MacClock`، `mono_now_ns`.
- `src/wake.rs`: علامة اليقظة المشتركة وتطبيق الإيقاظ عبر `EVFILT_USER` في `MacWake`.
- `src/kqueue.rs`: `MacPlatform`، `MacDriver` وحلقة أحداث `kevent64`، حالة جاهزية مشتركة `ReactorInner`؛ قوائم الحجز المؤقَّت تستخدم مؤشر `change_head` وعلامات ضريح لإزالة النقل المفرد لكل مقبس، وإعادة استخدام تسجيل التفريغ المساعد من `hio_posix::aux`.
- `src/watch.rs`: تنفيذات `WatchDriver` لمراقبة المجلدات وانتهاء المعالجات والمعرِّفات الصريحة؛ جدول الفتحات يعيد استخدام `hio_slab::GenSlab`، ورموز المراقبة تحتفظ بعلامة المراقبة في البتات العليا.
- `src/net.rs`: `UnboundSock`، `MacSock`، `MacBufPool`، `MacManagedBuf`، تنفيذات `ReactorHost`، وتوجيه `NetDriver` / `NetStdDriver` إلى المحرك المشترك.
- `src/tcp.rs`: توجيه `TcpDriver`، إنشاء الاتصال عبر `connectx`، `sendfile` وإرسال مُبعثر `writev` في `StreamVecHost`.
- `src/udp.rs`: توجيه `UdpDriver` ومعالجة `recvmsg_x`/`sendmsg_x` الدفعية في `UdpBatchHost` مع تراجع حزمة-حزمة.
- `src/uds.rs`: توجيه `UdsDriver`؛ عناوين نطاق Unix والربط واسترداد المسارات البالية توفّرها المحرك المشترك و`hio_posix::uds`.
- `src/fs.rs`: مقبض `MacFile` عديم الشفافية، ربط `FsBlockHost`، توجيه `FsDriver` و`SendFileDriver`؛ `file_alloc` تقرّب الفواصل وفق `io_align` قبل تسليمها لمخزون الأقراص، ومخزون الأقراص والعمليات العامة للملفات من `hio_fsblock`، والمساعدات POSIX للملفات من `hio_posix`.
- `src/fs_bulk.rs`: مسح دفعة وقراءة معلومات الحجم في `getattrlistbulk` بواسطة `FsBulkDirDriver`؛ خانات التخزين المؤقَّت الدُّفعية تُقرَّب صعودًا إلى الصفحة الأساسية.
- `src/mount.rs`: لقطة جدول تركيب `EVFILT_FS` + `getfsstat` ودمج الفروقات (يعاد استخدام `hio_trait::diff_mount_li`، والتغييرات المتبقية والإجمالية في السعة لا تُحسب كإعادة تركيب)؛ فتحات المقابض تُعاد من `hio_slab::GenSlab`، وعند فقدان حجم كتلة الحجم تُرجَع إلى `hio_buf::page_byte()`.
- `examples/wake_cancel.rs`: استعراض الإيقاظ بين الخيوط، والتفريغ المساعد، والإرسال المؤقَّت، واسترجاع الكسَل.

## الاستخدام والواجهات

النموذج القابل للتنفيذ الكامل أدناه يقابل `examples/wake_cancel.rs`:

```rust
//! إيقاظ بين خيوط، وتفريغ مساعد، وتقديم حجز مؤقَّت على حلقة أحداث macOS واحدة.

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

  /// الوقت المسموح للمُرسِّل بالعمل في العرض.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// الفاصل بين إيقاظين للمُرسِّل.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// حد انتظار قصير لإنهاء العرض.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// عدد العناصر التي يدفعها المُنتج في كل إيقاظ.
  const ITEM_CNT: usize = 3;

  /// المصادر المساعدة التي تُفرَّغها الحلقة قبل وبعد كل انتظار.
  struct DrainHook {
    /// عدد العناصر التي دفعها المُنتج ولم تحرّرها الحلقة بعد.
    pending: Arc<AtomicUsize>,
    /// عدد العناصر التي حرّرها هذا الخطّاف خلال دورة حياة الحلقة.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// تشغيل العرض.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // لا يمكن في macOS تثبيت معرّف الخيط، عند التوجيه يُطلب صنف جودة الخدمة للنواة المختارة،
    // مع إضافة تلميح تقارب ذاكرة Mach بجانبها.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // الحلقة تحمل فقط مرجعًا ضعيفًا، والمصدر يدير دورة حياته ذاتيًا.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // خيط نظام تشغيل عادي لا يحمل الحلقة، لذا يرفع فقط عداد الإيقاظ،
    // ويدفع عملًا للتفريغ المساعد.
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
    // الإيقاظات التي تصل قبل إعادة الحلقة إلى الخمول ستجعل الجولة التالية
    // مسحًا غير محاصر دون أحداث نواة، لذا يستمر المُرسِّل في الإيقاظ حتى حصاد حدث إيقاظ حقيقي.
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

    // البناء الأساسي لا يحجز أي تغييرات نواة، لذا لا يقدّم الغسل أي شيء.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // الانتظار المحدود يُرجع بعد انتهاء المؤقّت حتى دون إكمال.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // استرداد الخمول يُحرّر الخانات المتروكة من ذروة التفريغ.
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

- `MacPlatform` ينفّذ `Platform`، `probe_topo` يُرجع `MacTopo`، `new_driver` ينشئ `Rc<MacDriver>` مرتبطًا بالخيط الحالي و`MacWake` قابلًا للتحويل بين الخيوط، مع محاولة ضبط الخيط الحالي على `QOS_CLASS_USER_INTERACTIVE`؛ `MacDriver::new` قابل للاستخدام بالتكافؤ؛ `new_with_tick` يستقبل تقسيم الانتظار مباشرةً.
- `MacDriver` ينفّذ `IoDriver`، يوفر `flush_submit`، `submit_wait`، `reclaim_idle` و`local_wake`؛ `submit_wait(None)` ينتظر حتى الإكمال أو الإيقاظ أو الإشارة، و`Some(d)` يحدِّد مدة الانتظار؛ بعد تثبيت التقسيم، تُقرَّب الانتظارات غير الصفرية صعودًا إليه، والانتظار الصفري أو التقسيم غير المثبَّت يحافظ على المدة الأصلية، ومدة تجاوز `i32::MAX` ثانية تُقتطع.
- `MacDriver` له أيضًا `cfg`، `timer_tick_ns`، `kq_fd`، `wake_event_cnt`، `pending_change_cnt` و`register_aux_drain`؛ عند تفعيل `net` يوفر `ready_live_cnt`، `ready_seg_cnt`؛ وعند تفعيل `fs` يوفر `fs_pool_started` و`fs_pool`.
- يعيد `AuxDrain::drain` عدد المدخلات المعالجة في الدورة الحالية. تُفرِّغ `submit_wait` المصادر المُسجَّلة مرةً قبل السُّموت ومرةً بعد العودة، لذا لا تحتاج المدخلات التي يدفعها الخيط الأساسي إلى انتظار مؤقِّت، بينما تصل مدخلات الخيوط الأخرى مع الإيقاظ.
- يُنفِّذ `MacWake` واجهة `RemoteWake`، ويمكن استدعاء `wake` من أيّ خيط. بعد إغلاق المعرِّف يصبح الاستدعاء عمليةً فارغة؛ وأثناء تشغيل الحلقة المستهدفة يُضبط العلم المشترك فقط، ولا يُثَّار `EVFILT_USER` إلاّ إذا كان الهدف خاملًا.

### اكتشاف البنية والساعة

- يُنفِّذ `MacTopo` واجهة `Topology`، ويقرأ `hw.nperflevels` إلى جانب `hw.perflevel{level}.logicalcpu` و `hw.perflevel{level}.physicalcpu`، ويعلِّم المستوى صفرًا كنوات أداء والبقية كنوات كفاءة؛ عند غياب هذه الشجرة يتراجع إلى `hw.logicalcpu` و `hw.ncpu` و `hw.physicalcpu`.
- يضبط `pin_current` فئة جودة الخدمة `QOS_CLASS_USER_INTERACTIVE` أو `QOS_CLASS_UTILITY` بحسب نوع النواة، ويكتب تلميح اتِّصاف الكاش عبر `thread_affinity_policy`؛ يقرأ `pin_verify` سياسة الاتِّصاف عكسيًا، وعند عدم دعم النواة للاستعلام يتّخذ تلميح جودة الخدمة الخاصّ بهذا الخيط.
- `probe_page_byte` يفضِّل قراءة `hw.pagesize`، عند الفشل يُرجَع إلى `hio_buf::page_byte()`، ثم 4 KiB؛ `probe_low_power` يقرأ فقط `HIO_LOW_POWER`، غيابه أو كونه `0` يعطيان `false`، ولن يُفعَّل الاستفسار النشط بسبب فشل الاستكشاف.
- `profile_env` يجمع الصفحة الأساسية ونقص الطاقة والإعدادات المسبقة في `ProfileEnv`؛ macOS لا يملك NUMA ولا cgroup، البقّان تبقى معطّلتين.
- `background_worker_init` يمكن تمريرها مباشرة إلى `hio_exec::BlockingCfg::with_worker_init`؛ عند إنشاء `MacDriver` يُضبط الخيط الحالي على صنف التفاعلي بنفس الأصل؛ كلاهما يستخدم `pthread_set_qos_class_np` لضبط الخيط الحالي، والفشل يحافظ فقط على الصنف الموروث.
- يُنفِّذ `MacClock` واجهة `Clock`، وتقرأ كلٌّ من `now_ns` و `mono_now_ns` قيمة `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. هذه الساعة يوفِّرها commpage، ولا تدخل القراءة أيَّ استدعاء نظام، وتبقى أحادية التزايد طوال دورة حياة العملية.
- وُجود وحدة `platform` في تجميعات macOS فقط، و `IS_NATIVE` ثابتةٌ صحيحة دائمًا.

### درجات تكيّف الأجهزة

- يُعتمد `hw.pagesize` كحجم الصفحة، و`io_align` يأخذ `max(4 KiB, page_byte)`؛ صفحة Apple Silicon البالغة 16 KiB تُقيِّد بالتالي مخازن I/O المباشرة وفواصل الحجز المسبق معًا.
- حلقة الأحداث تحافظ افتراضيًا على الانتظار الدقيق للطرف المستدعي؛ عند تمرير تقسيم غير صفري عبر `new_with_tick`، تُقرَّب فترات الانتظار المحدودة صعودًا إليه، والانتظار الصفري لا يزال ينفّذ مسحًا واحدًا غير محاصر.
- تُحدَّد أنوية P/E من `hw.perflevel*`، وعند الغياب تُرجَع كلها إلى أنوية الأداء؛ حلقة الأحداث تأخذ الصنف التفاعلي، والخيوط المحاصرة يمكنها تثبيت الصنف الأداة، والضبط يمكن أن يفشل بأمان أثناء التشغيل، والخيوط المرتبطة بالفعل بنواة تحتفظ بصنفها.
- يُعلَن نقص الطاقة من الطرف المُشغِّل عبر `HIO_LOW_POWER` (غير فارغ وغير `0` يعني مفعّلًا)؛ عند ضبطه تُفرض `Interrupt` في المنظومة ويُغلق NAPI، ولا يخمِّن الطرف الخلفي لـ macOS حالة البطارية ذاتيًا.

### المقابس والفرزات العامة

يتطلَّب تفعيل ميزة `net`.

- يغلّف `UnboundSock` مُصِفّات لم تُسنَد بعد إلى حلقة، ويُنفِّذ `AsRawFd` و `AsFd`، ويمكن الاطّلاع على عائلة البروتوكول والنوع عبر `domain` و `sock_type`، مع ترحيله بالقيمة بين النوى.
- يُمثِّل `MacSock` مقبسًا تبنّته الحلقة، ويوفّر `raw_fd` و `domain` و `sock_type` و `AsRawFd`. هذا النوع غير قابل للتمرير بين الخيوط، ويُعيد خانة الجاهزية عند التفكيك.
- `MacBufPool` و`MacManagedBuf` نوعان مستعاران على التوالي لـ`hio_buf::ManagedBufPool` و`ManagedBuf`، يشتركان في التنفيذ نفسه مع بقية الأطراف الخلفية؛ المخزون يوفر `buf_cap`، `buf_len`، `live_block_cnt`، `total_arena_cnt` و`mapped_byte_cnt`؛ والخانات توفر `len`، `cap`، `is_empty`، `class`، `as_slice`، وتنفي `Deref<[u8]>`، `AsRef<[u8]>`، `IoBuf`، `IoBufMut` و`SetLen`.
- ينفّذ `MacDriver` الواجهة `NetDriver`، ويوفّر `sock_open` و`sock_adopt` و`sock_from_std_tcp` و`sock_from_std_udp` و`buf_pool_new` و`sock_close` و`sock_drop` الافتراضي. تُضبط جميع الواصفات المنشأة حديثًا بصورة موحدة على وضع عدم الحجب مع تفعيل `FD_CLOEXEC` و`SO_NOSIGPIPE`، وتُطبَّق إعادة استخدام العنوان و`TCP_NODELAY` وأحجام مخازن الإرسال والاستقبال المؤقتة و`IPV6_V6ONLY` وفقًا لـ`SockCfg`.
- يُرمَّز العنوان بكتابة `sin_len` أو `sin6_len`؛ عند فكّ الترميز يتحقَّق أولًا من كفاية الطول لتغطية عائلة العنوان ومتغيّره المقابل، ثمّ تُقرأ الحقول.

### نقل TCP وإرسال الملفات

- عند تفعيل `tcp`، يُنفِّذ `MacDriver` واجهة `TcpDriver`: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و `tcp_shutdown`.
- يُفضِّل `tcp_connect_with` استدعاء `connectx` وإرسال الحزمة الأولى مع SYN؛ عند رفض النواة لهذا الاستدعاء يتراجع إلى `connect` العادي مع إرسال. بعد اكتمال إنشاء الاتصال غير المتزامن، تُستخدَم `SO_ERROR` للتمييز بين النجاح والرفض.
- تستخدم الإرساليات المتجهية `readv` و `writev`؛ تُوضَع حتى 16 عنصر `iovec` على المعيل، وما يتجاوزها يُنقل إلى الكومة مع حدّ `IOV_MAX`. و `tcp_send_zc` لا يملك مسارًا بدون نسخ في Darwin، وهو مطابق لـ `tcp_send`.
- تقرأ `tcp_recv_managed` تلميح عدد البايتات الذي تحمله حدث الجاهزية، وعند الحاجة تتحقَّق عبر `FIONREAD` ومعطِّفة واحدة `MSG_PEEK`، ثمّ تستعير أصغر كتلة بركة تناسب التلميح؛ عند عدم دقّة التلميح تُعاد الكتلة إلى البركة وتُستأنف الحلقة في السُّموت.
- عند تفعيل `fs` و`tcp` معًا، يستخدم `MacDriver::send_file_fd` و`SendFileDriver::send_file_raw` `sendfile` لنقل فواصل الملفات؛ النواة تكتب عدد البايتات المتقدَّمة حتى عند `EAGAIN` أو مقاطعة بالإشارة، وتُدفع الحلقة الإزاحة بناءً على ذلك؛ طلبات الصفر الطول تُرجَع قبل الاستدعاء، والمقابِس غير التيارية تُبلِّغ `InvalidInput`.

### معالجة دفعات UDP و ECN

يتطلَّب تفعيل ميزة `udp`.

- يُنفِّذ `MacDriver` واجهة `UdpDriver`، وتشمل: تهيئة متزامنة (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، وإرسال واستلام غير متزامن لحزمة واحدة أو دفعات (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`)، ومسارات سريعة غير متزامنة (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`).
- الحد الأقصى للدفعة الواحدة 64 حزمة بيانات. `recvmsg_x` و`sendmsg_x` تُحلَّل عبر `dlsym(RTLD_DEFAULT, ...)` عند أول استخدام وتُخزَّن في ذاكرة مؤقتة على مستوى العملية؛ عند غياب الرمز أو إرجاع `ENOSYS`، `ENOTSUP`، `EOPNOTSUPP` يُعاد التراجع حزمة-حزمة إلى `recvmsg` و`sendmsg`؛ في البناء التصحيحي يمكن ضبط `HIO_MAC_UDP_NO_MSG_X` لإجبار مسار التراجع، ويُقرأ المتغير مرة واحدة على مستوى العملية.
- `udp_send_connected` و`try_send_connected` تترك عنوان الوجهة في المقابس المتصلة، لتجنُّب رفض XNU للعناوين الصريحة بـ`EISCONN`.
- يُعلَن `MsghdrX` مطابقًا لـ `struct msghdr_x` في XNU، وتُثبَّت إزاحة كل حقل من حقول `msghdr` العامة وحجم البنية ككلّ ومحاذاتها على تلك البنية عبر مُتأكيدات وقت الترجمة.
- تقرأ جهة الاستلام فئة التدفّق لكل حزمة عبر `IP_RECVTOS` أو `IPV6_RECVTCLASS`، وتأخذ الخانتين المنخفضتين كنقطة شيفرة ECN؛ و `set_tos_ecn` تكتب في `IP_TOS` و `IPV6_TCLASS` على التوالي.
- أرسل الدفعات على المقابس المتصلة يبدأ بقراءة الطرف المقابل عبر `getpeername` ومطابقة كل حزمة؛ عند عدم التطابق يُبلَّغ `EISCONN` لتجنُّب أن تتجاهل `sendmsg_x` عنوان الوجهة صامتًا في المسار السريع للاتصال.
- يقبل `set_gro` الطلب دون تنفيذ الدمج، وتعيد `gso_max_seg` القيمة 1؛ و `udp_send_gso` تمرِّر كل مقطع كحزمة مستقلة إلى استدعاء الدفعة.

### مقابس نطاق Unix

يتطلَّب تفعيل ميزة `uds`.

- يُنفِّذ `MacDriver` واجهة `UdsDriver`، ويوفّر `uds_bind` و `uds_listen` و `uds_accept_unbound` و `uds_connect` و `uds_recv` و `uds_send` و `uds_shutdown`.
- يجب أن يكون المسار مسار ملفات غير فارغ: الأسماء التجريدية التي يبدأ بايتها الأول بـ NUL تُرفَض، ويُرفَض أيضًا أيّ NUL داخليّ أو طول المسار مع NUL الختاميّ الذي لا يتّسع في `sun_path`؛ عند الترميز تُكتب `sun_len` بطول يغطي عائلة العنوان والمسار و NUL الختامي.
- عند مواجهة `EADDRINUSE` في `uds_bind`، يُصلُّ مجسّ حزم إلى المسار أولًا: فقط العنصر القديم الذي لا يزال ملف مقابس ويعيد `ECONNREFUSED` يُحذف ثم تُعاد المحاولة، بينما يبقى المُنصت النشط والملفات العادية والمجلدات والروابط الرمزية كما هي.

### تحرير مؤجَّل لمقابض الاستماع

- مقابض مراقبة المجلدات ومراقبة التركيب عند تفكيكها مع استعارة حالة الحلقة، تُسلَّم الفتحة والمُعرِّف إلى طابور تأخير محلي الخيط، وتُغلق في جولة `submit_wait` التالية؛ يبقى المُعرِّف مفتوحًا حتى إكمال `EV_DELETE`، لتجنُّب حذف مستمع جديد يعيد استخدام رمز الموصِّف نفسه.
- عند فراغ طابور تحرير المقابس، يُتخطَّى التدهور إلى مرجع ضعيف ومقارنة المالك، فلا تدفع الجولات الخالية هذه التكلفة.

### عمليات الملفات وبركة الأقراص

يتطلَّب تفعيل ميزة `fs`.

- يوفّر `MacFile` كلًّا من `raw_fd` و `AsRawFd` و `Debug`. يُحفَظ المُصِفّ كـ `Rc<OwnedFd>`، وتحتفظ كل عملية قائمة بنسختها الخاصة؛ بعد إلغاء الـ future وإسقاط المعرِّف، يُغلق المُصِفّ بواسطة آخر مالك.
- يُشغَّل `hio_fsblock::FsPool` بواسطة `MacDriver::fs_pool` عند الطلب؛ `submit` يُرجع `FsFuture`، و`submit_batch` يُرجع `Vec<FsFuture<R>>` مرتَّبة حسب ترتيب المدخلات، ومخرجاتها كلها `(FsOutcome, R)`؛ وتُستخدم `live_slot_cnt`، `in_flight_cnt`، `skipped_cancel_cnt` و`worker_qos` للمراقبة.
- يوفّر `FsOp` كلًّا من `nop` و `callback`، وأيضًا مُنشِئَين غير آمنَين `read_at` و `write_at` يتطلَّبان من المُستدعي ضمان بقاء المُصِفّ والفرزة حيّين. عند إسقاط الـ future مبكرًا، تُختَصَر المسار بحسب علم الإلغاء في خانة الحلقة، والحمولة المتروكة تبقى ملاصقةً للخانة حتى يحرّرها الخيط الأساسي عند تفريغ أحداث الاكتمال.
- بين الخيط الأساسي وخيط العمل حلقتان من 256 خانة بمُنتِج واحد ومُستهلك واحد، وكلّ فهرس يشغل صفّ كاش 128 بايتًا؛ يُنفَّذ حاجز `SeqCst` قبل دخول خيط العمل في السُّموت وقبل رنين الجرس من الخيط الأساسي، لتجنُّب فقدان الإيقاظ بسبب إعادة ترتيب التخزين والتحميل على ARM64. يلتقط خيط العمل أيّ panic في العملية وينشر اكتمالًا خاطئًا لتجنُّب فقدان خانة الحلقة نهائيًا.
- `MacDriver` ينفّذ `FsDriver`：`file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، الافتراضي `file_drop`، بالإضافة إلى `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- لا يوجد في Darwin `O_DIRECT`، و`Cap::direct_io` حقيقي، عند الفتح تُغلق ذاكرة التخزين المؤقَّت الموحَّدة للموصِّف عبر `F_NOCACHE`، ورفض هذا التلميح يُفشل الفتح؛ `no_cache` يحاول فقط إغلاق التخزين المؤقَّت. القراءة والكتابة الاعتياديتان تُسلَّمان على التوالي عبر `pread` و`pwrite` إلى خيط العمل، بطول لا يتجاوز `i32::MAX` لكل عملية؛ المقبس مع `O_APPEND` يُستبدل بـ`write` لأن XNU يُلغي دلالة الإضافة في `pwrite`.
- تتّبع `SyncMode::Data` و `SyncMode::Barrier` في `file_sync` مسار `F_BARRIERFSYNC`، بينما `SyncMode::Full` يتّبع `F_FULLFSYNC`؛ عند عدم دعم القرص للأمر المقابل يُرجَع إلى `fsync`. وتفتح `fs_sync_dir` المجلد بـ `O_DIRECTORY` ثمّ تنفّذ `F_FULLFSYNC`.
- `file_alloc` تقرّب أولًا `[off, off + len)` خارجيًا وفق `io_align`، ثم تحجز حتى النهاية المستهدفة عبر `F_PREALLOCATE` و`F_PEOFPOSMODE`، تطلب الاستمرارية أولًا، وعند الفشل تُلغي الاستمرارية وتعيد المحاولة؛ عند تجاوز التقريب لـ`i64::MAX` تُحفَظ الفاصل الأصلية وتُسلَّم لفحص النطاق، والطلبات خارج النطاق أصلًا تُرجع إدخالًا غير صالح، دون التفاف.
- الموصِّفات المفتوحة عبر `F_NOCACHE` لا تمر عبر التخزين المؤقَّت الموحَّد، على أن تكون مخازن القراءة والكتابة وفواصل الملفات على حدود `io_align`؛ جانب المخزن تضمنه `hio_buf::AlignedBuf`، و`file_advise` يبدّل القراءة المسبقة التسلسلية عبر `F_RDAHEAD`، و`Advise::DontNeed` يُرجع مباشرةً.

### التجميع المتقاطع غير macOS

في الأهداف غير macOS لا تُجمَّع وحدات المحرك والشبكة والملفات، ولا توجد وحدة `platform`، والحزمة تحتفظ فقط بجذر فارغ. بذلك يمكن للأطرقة العليا إكمال الترجمة والفحص متعدد المنصات على بيئات Linux وWindows وما شابه.
