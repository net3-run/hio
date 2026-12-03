# hio_epoll

خلفية جاهزية Linux لوقت التشغيل hio. تعتمد على مُعرِّف `epoll` واحد لحمل حلقة أحداث أحادية النواة، وتوفّر الاستيقاظ العابر للخيوط، والبنية والساعة، وإدارة جاهزية المقابس، وTCP وUDP ومقابس Unix الإقليمية، وعمليات الملفات، ومراقبة الإشارات، وإرسال `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) يُستخدم مباشرةً كـ crate، أو يُرجَع إليه تلقائيًا في الوضع التلقائي عندما لا تدعم النواة `io_uring` (مثل الإصدارات أدنى من 5.1) أو عندما تكون صلاحيات الحاوية مقيَّدة. يتشارك كلا الخلفيتين نفس الأنواع العامة وأقودس محرّك [hio_trait](https://docs.rs/hio_trait)، دون حاجة لبروتوكولات المستوى العلوي لمعرفة الخلفية الفعلية.

`epoll` لا يستطيع قيادة الملفات الاعتيادية، فتُسلَّم التحديات المرتبطة بالقرص إلى خيوط مجموعة القرص المشتركة التي تُفعَّل عند الحاجة، وتعود أحداث الاكتمال إلى حلقة الأحداث مع الاستيقاظ.

## الميزات الأساسية

- حلقة أحداث بمُعرِّف واحد: تُنشأ الحلقة عبر `epoll_create1`، وتُحصَد الجاهزية عبر `epoll_pwait2` بمهلة بالنانو ثانية (على أنوية قديمة يُرجَع إلى `epoll_wait` مع تقريب نحو الأعلى بالمللي ثانية)، بحد أقصى 128 حدثًا لكل دورة، ويُحتفظ بـ 32 خانة بعد استرداد الخمول.
- إثارة على الحافة: عند تبَنِّي المقبس، تُسجَّل اهتمامات القراءة مرة واحدة كـ `EPOLLIN | EPOLLET | EPOLLRDHUP`، وحافة القراءة الجانبية تبلغ فقط عن الانتقالات الفعلية في الحالة؛ يمكن لـ`HIO_EPOLL_ET=0` الرجوع إلى الإثارة المستوية عند إنشاء الحلقة. يبقى `EPOLLOUT` على الإثارة المستوية ويُثبَّت فقط عندما يتوقّف الكاتب، لتجنُّب حالة القابلية للكتابة شبه الدائمة التي تمنع الحلقة من الخمول. يُسجَّل لكل مَقبس نمط الاهتمام المُسجَّل في النواة، ولا يُرسَل `EPOLL_CTL_MOD` إلا عند تغيُّر النمط؛ عند فشل التعديل تُصفَّر حقول الجاهزية المخزَّنة ويُسلَّم الخطأ إلى الانتظار التالي، ولا يُعتَرَد به كجاهزية قطُّ.
- تبديل كاش الجاهزية الجانبية للقراءة: عندما تكون القراءة أقصر من سعة المؤشِّر، يُثبت أنّ المقبس قد أفرِغ، فتُصفَّر `RD_READY` / `RD_ASSUMED` فورًا، ويتوقّف الاستقبال التالي عند `epoll_pwait2`؛ عند امتلاء النافذة كاملةً يُحتفظ بالبيت المخزَّن، لأن نواة الإثارة على الحافة لن تبلّغ عن حالة القابلية للقراءة ذاتها مرتين، فيسمح البيت المخزَّن للاستقبال التالي بالدخول المباشر إلى النواة دون توقّف دائم. النتيجة الصفرية (إغلاق جزئي من الطرف الآخر) تُحتفظ أيضًا بالبيت المخزَّن، وتبقى القراءات اللاحقة تُرجع 0 مباشرةً. يوضِّح توثيق الوحدة هذا القيد: «التفريغ حتى `EAGAIN` أو الاحتفاظ بنافذة ممتلئة».
- كاش الجاهزية والتحقّق من الجيل: يغلّف المُقبض `Sock` من المحرِّك المشترك [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) مباشرةً ويحمل `Rc<SockReady>`، وتقرأ المسار الساخن الحقول المخزَّنة دون استعارة المحرِّك أو الاستعلام من الجدول؛ يتحقّق `SockReadyTable` من جيل `ReadyKey` لكل خانة، فلا تُصاب أحداث النواة المتأخرة خانات مُطلَقة أو مُعاد استخدامها.
- عزل الإغلاق الجزئي والأخطاء المنقضية: يُسجَّل `EPOLLRDHUP` كـ `RD_EOF`، وهو يُشير فقط إلى أنّ الطرف الآخر أغلق جانب الكتابة، ولا يُستيقظ منتظرو الكتابة؛ عند مواجهة `WouldBlock` تُصفَّر الحقول المخزَّنة و`RD_ERR` منقضِية، وتُبلَّغ الأخطاء القائمة عبر `EPOLLERR` في الدورة التالية.
- إرسال بدون إشارة: تُضاف `MSG_NOSIGNAL` بشكل موحَّد لمسار `send`، ويُرجَع إعادة تعيين الطرف الآخر كخطأ دون توليد `SIGPIPE`.
- استطلاع نشِط للمقابس: عندما يكون `DriverCfg.net_busy_poll_us` غير صفر، يُضبط `SO_BUSY_POLL` مرة واحدة على المقابس المتبنَّاة (بما فيها `sock_from_std_tcp` / `sock_from_std_udp`)، ويُضبط `SO_INCOMING_CPU` حسب النواة التي يعمل عليها الخيط الداعي، ليُبقي طبقة الشبكة المقاطعات البرمجية لاستقبال حزم هذا المقبس على نفس النواة. عند عدم دعم النواة لأي خيار أو رفضه، يبقى مسار المقاطعة الافتراضي ساريًا ويبقى التبني ناجحًا.
- استيقاظ عابر للخيوط: يتكوَّن `EpollWake` من `eventfd` و`AwakeFlag` مشترك. أثناء تشغيل الحلقة الهدف يُضبط العلم فقط، ولا يُكتَب في العدّاد إلا عندما تكون الحلقة على وشك النوم؛ بعد إغلاق الحلقة يصبح الاستيقاظ عملية فارغة.
- دورة نظيفة دون استعارة: يُخزَّن وضع مراقبة الإشارات في `EpollDriver`، فلا تُستعار حالة الإشارات طوال الدورة عندما لا يوجد مستمع؛ تتحقّق أربعة طوابير إفراج مؤجَّل محليّة الخيط من الفراغ أولًا، فالدورة الفارغة لا تُنزل إلى مُرجع ضعيف ولا تستعير الطابور.
- إعادة استخدام جدول الخانات الجيلية: تدير `GenSlab` من [hio_slab](https://docs.rs/hio_slab) خانات مراقبة المجلدات / العمليات / المُعرِّفات الخام ومراقبة التركيب، وتُحدَّد بمؤشِّر وجيل بوقت O(1)، فلا تُصاب أحداث النواة المتأخرة خانات مُطلَقة أو مُعاد استخدامها.
- إعادة استخدام القاعدة المشتركة: يوفّر [hio_posix](https://docs.rs/hio_posix) مجموعة خيوط الملفات وأدوات المقابس، ويوفّر [hio_linux_sys](https://docs.rs/hio_linux_sys) البنية والساعة ومحرك الإشارات ومسح المجلدات الدفعي وتوليد العمليات والذاكرة المشتركة ومراقبة الملفات واستطلاع المُعرِّفات الخام، ويتشارك كلا خلفيتي Linux نفس التنفيذ.
- نقل بدون نسخ داخل النواة: عند تفعيل `fs` و`tcp` معًا، يُنفَّذ `SendFileDriver` لنقل نطاقات الملفات إلى مَقبس تدفقي عبر `libc::sendfile`، بحد أقصى 1 MiB في المرة، وعند امتلاء مخزن الإرسال يتوقف على جاهزية الكتابة ليكمل الإرسال.
- تدمير متزامن: `Drop` لـ`EpollSock` يلغي الاشتراك بأمان في الخيط الداعي، ويُرجع الخانة، ويُغلق المُعرِّف، ويُوقظ المهام المتوقفة؛ `EpollFile` يُشترك في المُعرِّف عبر `Rc<OwnedFd>`، وتمسك كل عملية جارية نسخة مُستنسَخة، ويُغلقها آخر حامل. يستوي المستوى العلوي من إسقاط المقبض/الملف عبر `sock_drop` / `file_drop` الافتراضيَّين دون جدولة مهام.
- شقوق ميزات متعامدة: `net`، `tcp`، `udp`، `uds`، `fs`، `ktls`، `signal`، `shm`، `proc`، `tty`، `watch` مُبوّابة كلٌّ على حدة، تُستَضاف المقادير الأساسية المقابلة عند الحاجة فقط؛ وتظلّ أهداف غير Linux قابلة للتجمّع.

## بوابة الميزات

| اسم الميزة     | تفعّل معياري | القدرات المضافة                                                                                              |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| ميزة فارغة افتراضية | لا       | `EpollPlatform`، `EpollDriver`، `EpollWake`                                                   |
| `net`      | `hio_posix/net`، `hio_reactor/net`، `hio_buf` | `UnboundSock`، `EpollSock`، `EpollBufPool`، `EpollManagedBuf`، حالة جاهزية الوصلات و `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`، `hio_posix/tcp`، `hio_reactor/tcp` | تنفيذ `TcpDriver`، إرسال واستقبال متجهي، استقبال مُدار بتخصيص كتل حسب فئة حجم تكيفية                                  |
| `udp`      | `net`، `hio_posix/udp`، `hio_reactor/udp` | تنفيذ `UdpDriver`، إرسال واستقبال دفعات من 64 حزمة، إرسال واستقبال ECN وإرسال مُقطَّع                                          |
| `uds`      | `net`، `hio_posix/uds`، `hio_reactor/uds` | تنفيذ `UdsDriver`، وصلات بمسار وفساحة أسماء مجردة                                                 |
| `fs`       | `hio_posix/fs`، `hio_linux_sys/fs`، `hio_fsblock` | `EpollFile`، `FsDriver`، `FsExtDriver`، مشاركة محرّك [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs)                              |
| `ktls`     | `hio_linux_sys/ktls` | عند تفعيل `tcp` معاً، تُنفِّذ `EpollSock` واجهة `AsKtlsFd`：تُبلّغ `ktls_supported` عن نتائج الاستكشاف، `install_ktls` تثبّت مفاتيح الإرسال والاستقبال عبر `install_ktls_stream` |
| `signal`   | `hio_posix/signal`، `hio_linux_sys/signal` | `SignalDriver`، مقابض الإشارات هي `LinuxSignal` من hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` و `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`، `proc_spawn` و `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` و `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`، مراقبة المجلدات، انتظار انتهاء العمليات، انتظار مُعرِّفات خام، ومراقبة جدول التركيب `EpollMountWatch`            |

عند تفعيل `fs` و`tcp` معًا، يُنفِّذ `EpollDriver` أيضًا `SendFileDriver`.

## توزيع الملفات

- `src/lib.rs`: تنظيم الوحدات وبوابات الميزات والتصدير العام من جذر crate.
- `src/epoll/`: `EpollPlatform`، `EpollDriver`، حلقة أحداث `epoll`، حالة جاهزية مشتركة `ReactorInner`، تصريف مساعد، وبنية تأخير `hio_slab::DeferQueue` (تغييرات اهتمام الكتابة، تحرير الوصلات/المستمعات).
- `src/wake.rs`: `EpollWake` المكوَّن من `eventfd` و`AwakeFlag`.
- `src/net.rs`: `UnboundSock`، `EpollSock`، `EpollBufPool`، `EpollManagedBuf`، تنفيذ `ReactorHost`، إعادة توجيه `NetDriver` / `NetStdDriver` إلى المحرِّك المشترك، وتبديل كاش الجاهزية الجانبية للقراءة (`note_stream_read`).
- `src/tcp.rs`: إعادة توجيه `TcpDriver` وإرسال مُشتَّت بـ`MSG_NOSIGNAL` عبر `StreamVecHost`.
- `src/udp.rs`: إعادة توجيه `UdpDriver` والرجوع حزمة بحزمة عبر `UdpBatchHost`.
- `src/uds.rs`: إعادة توجيه `UdsDriver`؛ تُشفَّر المسارات ومساحات الأسماء المجردة من قِبل المحرِّك المشترك.
- `src/fs.rs`: مقبض `EpollFile` معتم، ربط `FsBlockHost` وإعادة توجيه `FsDriver`؛ العمليات العامة يوفّرها `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`، قراءة وكتابة مُبعثرة/مجمَّعة، قفل نطاقات، روابط وعلامات زمنية.
- `src/fs_bulk.rs`: يُسند مسح المجلدات الدفعي واستعلام بيانات الطُرقات من hio_linux_sys إلى مجموعة القرص للتنفيذ.
- `src/signal.rs`: `SignalDriver`، يتصل بجدول تسجيل الإشارات على مستوى العملية في hio_linux_sys.
- `src/watch.rs`: `WatchDriver` وجدول خانات رموز مبني على `GenSlab`؛ انتظار المجلدات وإنهاء العمليات والمُعرِّفات الخام.
- `src/mount.rs`: مراقبة جدول التركيب `EpollMountWatch` وجدول خانات انتظار مبني على `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`، يربط تنفيذ توليد العمليات في hio_linux_sys.
- `src/shm.rs`: `ShmDriver` و`EpollShm`.
- `src/splice.rs`: `SendFileDriver`، ينقل نطاقات الملفات عبر `libc::sendfile`.
- `src/net_ext.rs`: ضبط المقابس وتصدير مقابض أصلية عبر `NetExtDriver`.
- `src/uds_pass.rs`: تمرير مُعرِّفات متعددة، `MAX_PASS_FD` وأدوات الإرسال والاستقبال من المحرِّك المشترك.
- `src/tty.rs`: وضع الطرفية الخام وقراءة/كتابة الأبعاد.
- `tests/unit/`: `net.rs`، `mount.rs`، `watch.rs`، و `epoll.rs` تغطي بوابة الجاهزية، جداول الفتحات، وبنية التأخير؛ الاختبارات التكاملية في جذر `tests/`.
- توفّر البنية والساعة من قِبل hio_linux_sys، ولا يعيد هذا crate تصديرها.

## الاستخدام والواجهات

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // يمكن لأي خيط آخر استنساخ EpollWake ثم استدعاء wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### المحرِّك الأساسي والاستيقاظ العابر للخيوط

- `EpollPlatform` ينفّذ `Platform`: `probe_topo` تُرجع `LinuxTopo` من hio_linux_sys، و`new_driver` تُنشئ `Rc<EpollDriver>` مرتبطًا بالخيط الحالي و`EpollWake` قابلًا للاستنساخ عابرًا للخيوط. `EpollDriver::new` خاصّ، والتعمير يمرّ حصريًا عبر هذه النقطة.
- `EpollDriver` ينفّذ `IoDriver`: `flush_submit` (لا يوجد طابور تقديم في نموذج الجاهزية، تُرجع عدد إشارات الإرسال المُقفلَة في هذه الدورة)، `submit_wait`، `reclaim_idle`، `has_dirty_reclaim`، `raw_poll_handle` (تُرجع مُعرِّف `epoll`) و`local_wake`.
- `EpollDriver::cfg()` تُرجع `DriverCfg` وقت الإنشاء؛ `register_aux_drain` تسجّل خطاف تفريغ مساند بمُرجع ضعيف؛ بعد تفعيل `fs`، تُبلّغ `fs_pool_started` وتُشغّل `fs_pool` مجموعة القرص الخاصة بهذه الحلقة.
- `EpollWake` ينفّذ `RemoteWake`، ويمكن استدعاء `wake` من أي خيط. يُنشأ المقبض عبر `new_driver`، والمُستنسخات تشارك نفس `eventfd`؛ بعد إغلاق الحلقة يصبح الاستدعاء عملية فارغة.
- `hio_posix::aux::AuxDrain::drain` تُرجع عدد العناصر المُعالجة في هذه الدورة. يُفرِّغ `submit_wait` المصادر المسجَّلة مرة قبل النوم ومرة بعد العودة، والعناصر التي يُدفعها خيط أساس لا تنتظر مؤقتًا.

### البنية والساعة

- `LinuxTopo` من hio_linux_sys ينفّذ `Topology`، يقرأ المعالجات المنطقية المُسمَّح بها ويوفّر `pin_current` و`pin_verify` لربط النواة.
- `LinuxClock` من hio_linux_sys ينفّذ `Clock`، `now_ns` يقرأ الساعة الأحادية؛ `mono_now_ns` تُرجع طابعًا زمنيًا بالنانو ثانية من نفس الساعة.
- `platform::IS_NATIVE` يُبيّن ما إذا كان البناء الحالي موجَّهًا لمنصة Linux.

### المقابس والمخازن المؤقتة

يتطلب تفعيل ميزة `net`.

- `UnboundSock` يغلّف مُعرِّفًا غير مُسند إلى حلقة بعد، ينفّذ `AsRawFd` و`AsFd`، ويُعرَض بروتوكول العائلة والنوع عبر `domain` و`sock_type`، وينتقل بالقيمة إلى النواة الهدف.
- `EpollSock` مَقبس مُتبَنًّى من قِبل الحلقة، يوفّر `raw_fd` و`domain` و`sock_type` و`AsRawFd`. لا يمكنه عبور الخيوط؛ بعد الإغلاق تُرجع `raw_fd` القيمة `-1`.
- `EpollBufPool` و`EpollManagedBuf` هما مستعارا نوع لـ`ManagedBufPool` و`ManagedBuf` في [hio_buf](https://docs.rs/hio_buf) على التوالي، يشاركان الخلفيات الأخرى نفس التنفيذ.
- `EpollDriver` ينفّذ `NetDriver`: `sock_open`، `sock_adopt`، `buf_pool_new`، `sock_close` والإفتراضي `sock_drop`؛ كما ينفّذ `NetStdDriver` ويوفّر `sock_from_std_tcp` و`sock_from_std_udp`.
- تُضبط المُعرِّفات الجديدة بشكل موحَّد على غير مقيِّد مع `FD_CLOEXEC`، وتُطبَّق خيارات إعادة استخدام العناوين ومخازن الإرسال/الاستقبال و`IPV6_V6ONLY` وغيرها وفق `SockCfg`.

### TCP وإرسال الملفات

يتطلب تفعيل ميزة `tcp`.

- `EpollDriver` ينفّذ `TcpDriver`: `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with`، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec` و`tcp_shutdown`.
- `tcp_connect_with` يكمل الاتصال الاعتيادي أولًا ثم يرسل الحزمة الأولى؛ الاتصال غير المتزامن يُشار إليه بجاهزية الكتابة، ويُستخدَم `SO_ERROR` للتمييز بين النجاح والرفض.
- `tcp_recv_managed` يقبل فقط جاهزية القراءة المُقدَّمة من النواة، ويستأجر كتل المخزن المؤقت حسب فئات حجم تكيّفية (3 بت لكل مَقبس: K1/K2/K4/K16/K64، البداية K4): عند امتلاء سعة الكتلة يُصعَد درجة، وبعد قراءات قصيرة متتالية يُنزل درجة، `EAGAIN` يُبقي الدرجة. لم يعد المسار الساخن يستدعي `FIONREAD`، ولم تعد حاجة لـ`MSG_PEEK` لتدقيق حواف قديمة؛ `FIONREAD` يبقى فقط كواجهة استعلام قدرات عامة عبر `NetExtDriver::sock_fionread`.
- يستخدم الاستقبال المتجهي `readv` والإرسال المتجهي `sendmsg` مع `MSG_NOSIGNAL`، لا تتجاوز 16 عنصر `iovec` تُوضع على المكدّس، وما يتجاوزها يُنقل إلى كومة وتخضع لحد `UIO_MAXIOV`. `tcp_send_zc` على `epoll` لا يملك مسار نقل بدون نسخ، ويتطابق مع `tcp_send`.
- عند تفعيل `fs` و`tcp` معًا، ينقل `SendFileDriver::send_file_raw` نطاقات الملفات عبر `sendfile`؛ يُرجَع خطأ عند تجاوز الإزاحة نطاق `i64` القابل للتعبير، ويُقتطع الطول حسب النطاق المتبقي القابل للتعبير، والطلب بطول صفر يُرجَع مباشرةً.
- عند تفعيل `ktls`، تُبلّغ تنفّيث `AsKtlsFd` على `EpollSock` عن نتائج `probe_kernel_tls` المخزَّنة عبر `ktls_supported`، وترفض `install_ktls` مقابض غير التدفُّقية ثمّ تثبّت مفاتيح الإرسال والاستقبال عبر `install_ktls_stream`؛ عند عدم تفعيل هذه الميزة تكون `AsKtlsFd` تنفيذاً فارغاً ويكون مؤشر الإمكانية غير مفعّل.

### نقل UDP

يتطلب تفعيل ميزة `udp`.

- `EpollDriver` تنفّذ `UdpDriver`: تهيئة متزامنة `udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`، `set_ttl`، `dont_frag_ok`؛ إرسال واستقبال غير متزامن `udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`؛ مسارات سريعة غير حاضنة `try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`.
- الحد الأقصى للدفع الواحد 64 حزمة. الإرسال والاستقبال الدفعي يُفضَّل `recvmmsg` و`sendmmsg` مرة واحدة لإكمال الدفع بالكامل، وعند عدم تنفيذ النواة يُرجَع إلى حزمة حزمة عبر `recvmsg` و`sendmsg`.
- `set_gro` يُضبط `UDP_GRO`؛ `gso_max_seg` يكتشف دعم `UDP_SEGMENT` بإعداد تجريبي واحد، ويُرجع حد الحمولة حسب عائلة العنوان (IPv4: 65507، IPv6: 65487)، وعند فشل الاستكشاف أو الفتح يُرجع 1؛ `udp_send_gso` يدمج ما حتى 64 مقطعًا في `sendmsg` واحدة مع `UDP_SEGMENT`.
- عنوان الوجهة للمقبس المتصل يُتحقَّق منه عبر الطرف المخزَّن عند التبني و`udp_connect`، ولا يُستدعى `getpeername` لكل دفع إرسال دفعي؛ عند عدم تطابق عنوان الوجهة يُرفض مع `EISCONN`.

### مقابس Unix الإقليمية

يتطلب تفعيل ميزة `uds`.

- `EpollDriver` ينفّذ `UdsDriver`: `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send` و`uds_shutdown`، يدعم مسارات نظام الملفات وأسماء مجرَّدة يكون فيها البيت الأول NUL.
- عند مواجهة `EADDRINUSE` في `uds_bind`، يُستكشف المسار أولًا؛ فقط العنصر القديم الذي لا يزال ملف مَقبس ويرفض الاتصال يُحذَف ويُعاد، بينما يبقى المستمع النشط والملفات الاعتيادية كما هي.

### عمليات الملفات

يتطلب تفعيل ميزة `fs`.

- `EpollFile` يوفّر `raw_fd` و`AsRawFd` و`Debug`. بعد الإغلاق تُرجع `raw_fd` القيمة `-1`.
- `EpollDriver` ينفّذ `FsDriver`: `file_open`، `file_read_at`، `file_write_at`، `file_sync`، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، والإفتراضي `file_drop`، وكذلك `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- `file_open` يدعم `O_DIRECT` وتلميحات تعطيل التخزين المؤقت؛ القراءة والكتابة المُحدَّدة تستخدم `pread` و`pwrite` دون تحريك مؤشر الملف المشترك؛ `SyncMode::Data` و`Barrier` في `file_sync` تمرّ عبر `fdatasync`، و`Full` عبر `fsync`.
- `EpollDriver` ينفّذ `FsExtDriver`: `file_from_raw`، `file_readv_at`، `file_writev_at`، `file_try_lock_range`، `file_unlock_range`، `fs_read_link`، `fs_symlink`، `fs_hard_link` و`fs_set_time`.

### الإشارات

يتطلب تفعيل ميزة `signal`.

- `EpollDriver` ينفّذ `SignalDriver`،`Cap::signal` هي `POSIX_SUPPORTED`، وتوفّر `signal_open` و`signal_next` و`signal_close`؛ مقبض الإشارة هو `hio_linux_sys::signal::LinuxSignal`، يشارك الخلفية `io_uring` نفس تسجيل الإشارات ومعالجها على مستوى العملية.
- وضع المراقبة يُخزَّن مؤقتًا في المحرِّك، `signal_open` يضبط الحقيقة، و`signal_close` وإغلاق الحلقة يُحدِّثان حسب الحالة الفعلية؛ الدورات بدون مستمع لا تستعير حالة الإشارات.

### البناء متعدد المنصات

في أهداف غير Linux يكون جسم crate فارغًا، ولا وجود لمحرِّكات أو شبكات أو ملفات أو أنواع إشارات. لذا يمكن للمستوى العلوي إتمام البناء والفحص متعدد المنصات في بيئات macOS وWindows وغيرها.
