[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

خلفية نظام لينوكس لتشغيل hio، مُنفَّذة مباشرةً على واجهة النواة الأولية لـ `io_uring`، توفّر لحلقة تنفيذ النواة المفردة: اكتشاف البنية، الاستيقاظ الهجين، حقول الملفات الثابتة، TCP، تشفير TLS على مستوى النواة، المعالجة الدفعية لـ UDP وتجميع التقسيمات، مقابس Domain الخاصة بنظام Unix، وعمليات الملفات غير المتزامنة.

الطلبات النواة من النوع المُكمَّل تحتفظ بالحواجز وحالة الوصف حتى عودتها، بينما لا تنتمي أي خيوط نظام عادية إلى أي حلقة. تثبّت `hio_linux` مثال الحلقة والحُقُول قيد التنفيذ وخِزانة الحواجز على نواة عمل مفردة، ولا تشارك عبر الخيوط سوى مقبض الاستيقاظ `LinuxWake`؛ يُفضَّل الاستيقاظ عبر راية استيقاظ ذرّية مشتركة، ويمكن لنواة العمل ضمن نفس العملية تسليم أحداث الإكمال مباشرةً عبر حلقة الرسائل.

## المزايا الأساسية

- واجهة نواة بلا غلاف: تُرتَّب عناصر طابور التسليم وعناصر طابور الإكمال ورأس الحلقة المشتركة على مستوى بايت وفق ABI النواة، مع تحقق عبر ادعاءات الحجم والإزاحة وقت التجميع، دون المرور بمكتبة غلاف ثالثة.
- تفاوض تدريجي على الميزات: عند تهيئة الحلقة، تُستَخدَم علامات `EINVAL` تراجعًا حسب مستوى دعم إصدار النواة؛ يُستَكشف كودُ العمليات وتُسجَّل مُعرِّفاتُ الحلقة بأقصى قدر ممكن، مع التراجع إلى المسار العام عند النقصان.
- استيقاظ هجين عبر النوى: تحفظ `LinuxWake` راية الاستيقاظ و`eventfd` ومعرّف الحلقة الهدف؛ عندما لا تكون النواة الهدف في سبات، لا تُستدعى أي مكالمة نظام. يُفضَّل عبر نوى العمل التسليم بدون مقبض عبر `IORING_OP_MSG_RING`، مع تراجع الخيوط العادية إلى `eventfd`.
- إلغاء غير متزامن واستعادة العُزَلاء: عند إهمال حالة قيد التنفيذ، تنقل `OpFuture` ملكية الحاجز إلى سياق الحقل وتُرتِّب الإلغاء غير المتزامن، ثم تُطلِق منطقة الحجز بعد عودة النواة المتأخرة: خلية مستعارة من حلقة الحواجز أو مُعرِّف استقبال جديد.
- استدعاء وانتظار وحيد: يدخل الاستطلاع للاستيقاظ والعمليات المرحّلة معًا إلى النواة عبر استدعاء واحد لـ `submit_and_wait(1, ...)`، فلا تعود جولة الانتظار تكلّف استدعاءَ نظامٍ إضافيًا.
- إعادة استخدام المخازن المؤقتة: تشارك عمليات فتح المسارات القصيرة والتجميع المتناثر/المجتمّع الصغير مخزن `ScratchPool` داخل السائق، وتُعاد استخدام مخازن المسارات وجداول `iovec` بين الجولات، مع استرجاع مُقيَّد حسب حد الاحتفاظ عند الخمول.
- بحث وحيد عن الخانة: يستخدم حدث الاكتمال استدعاءً واحدًا لـ `get_checked_mut` للتحقق من الجيل واكتساب الخانة معًا، وتُستبعد عمليات الاكتمال المُحرَّرة أو منتهية الصلاحية مباشرةً دون إعادة استعلام الجدول.
- تدمير متزامن: تشارك `LinuxFile` و `LinuxSock` نواة واحدة من `Rc<OwnedFd>`، حيث تحمل كل عملية جارية نسخةً مُكرَّرةً؛ يحرّر `Drop` بأمان عبر `file_drop` / `sock_drop` الافتراضيَين في خيط الاستدعاء دون طابور مهام.
- استرجاع خمول مشروط: يُشعَر `has_dirty_reclaim` بالصواب فقط عند ظهور صفحات قابلة للاسترجاع في الطبقة، أو تسجيل خطاف استرجاع، أو تجاوز المخزن المرحّل حدّ الاحتفاظ؛ فيمكن لحلقة الخمول أن تنتظر بلا حدودٍ دون دوران خامل.
- شرائح ميزات متعامدة: تُجمَّع ميزات `net` و`tcp` و`udp` و`uds` و`fs` و`ktls` بشكل مستقل عبر بوابات تجميع؛ الأهداف غير لينوكس تُجمَّع بشكل طبيعي، مع تصدير `LinuxError` فقط.

## بوابات الميزات

| اسم الميزة           | التفعيل المرتبط                 | القدرات الجديدة                                                                                                                       |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| ميزات افتراضية فارغة | لا شيء                          | `LinuxPlatform`، `LinuxDriver`، `LinuxWake`، `LinuxTopo`، `LinuxClock`، `LinuxError`                                                  |
| `net`                | لا شيء                          | جدول حقول ملفات ثابتة متناثرة، `UnboundSock`، `LinuxSock`، `LinuxBufPool`، `LinuxManagedBuf`                                          |
| `tcp`                | `net`                           | تنفيذ `TcpDriver`، استقبال مُدار عبر حلقة الحواجز (بما في ذلك إعادة التعبئة عند `ENOBUFS`)، والتراجع عن الكتابة بلا نسخ عبر `SEND_ZC` |
| `ktls`               | لا شيء (يتطلب تفعيل `tcp` معًا) | تثبيت المفاتيح عبر `SOL_TLS` / `TCP_ULP` وتنفيذ `AsKtlsFd`                                                                            |
| `udp`                | `net`                           | تنفيذ `UdpDriver`، إرسال واستقبال دفعة من 64 حزمة، تجميع تقسيمات GSO/GRO، ومسار سريع غير حاسم للاندفاعات                              |
| `uds`                | `net`                           | تنفيذ `UdsDriver`، اتصال غير متزامن عبر مسارات `AF_UNIX` والمقابس التجريدية                                                           |
| `fs`                 | لا شيء                          | `LinuxFile`، قراءة وكتابة ثابتة عبر `FsDriver`، `O_DIRECT`، `fsync`/`fdatasync`، تخصيص مسبق وإدارة المجلدات                           |

عند تفعيل `fs` و`tcp` معًا، ينفّذ `LinuxDriver` بالإضافة `SendFileDriver` لنقل بدون نسخ من الملف إلى المقبس عبر `splice` مع خزانة أنابيب.

## تخطيط الملفات

- `src/lib.rs`: تنظيم الوحدات، بوابات الميزات، والتصديرات العامة على مستوى جذر crate.
- `src/error.rs`: `LinuxError` وتحويلها إلى `io::Error`.
- `src/topo.rs`: تحليل البنية عبر `LinuxTopo` (مع مراعاة حصص cgroup/cpuset) و`LinuxClock`.
- `src/uring/abi.rs`: هياكل نواة `io_uring` والثوابت و`op_code` وغلاف استدعاءات النظام.
- `src/uring/ring.rs`: إسناد ذاكرة الحلقة وتقدّم مؤشرات التسليم والإكمال.
- `src/uring/mod.rs`: تنفيذ حلقة الأحداث لـ `LinuxPlatform` و`LinuxDriver`.
- `src/wake.rs`: تنفيذ الاستيقاظ `LinuxWake` عبر راية استيقاظ ذرّية، `eventfd`، وحلقة الرسائل.
- `src/cancel.rs`: آلة حالات الإلغاء والاستعادة لـ `UringOp` و`OpFuture` وعمليات المهلة الزمنية.
- `src/net.rs`: حقول ملفات ثابتة متناثرة، `LinuxSock`، `UnboundSock`، `LinuxBufPool`، و`NetDriver`.
- `src/bufring.rs`: حلقة الحواجز المسجَّلة في النواة `PbufRing` واستعادة الحقول.
- `src/tcp.rs`: `TcpDriver`، الإرسال والاستقبال المتجهي، وإنشاء اتصال عبر `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: استقبال مُدار، شفء ذاتي عند `ENOBUFS` في حلقة الحواجز، وإرسال بدون نسخ عبر `SEND_ZC`.
- `src/ktls.rs`: هياكل مفاتيح `SOL_TLS` و`install_ktls_key`.
- `src/udp.rs`: `UdpDriver`، ترميز وفكّ رسائل تحكم GSO/GRO، والتراجع التلقائي عند نواة غير مدعومة.
- `src/uds.rs`: `UdsDriver` واستعادة مُعرِّفات الاستقبال المتّهمة بالتشابك.
- `src/fs.rs`: `LinuxFile` و`FsDriver` مع كامل عمليات الملفات والمجلدات والمزامنة غير المتزامنة.
- `src/splice.rs`: إدارة خزانة أنابيب وتنفيذ `SendFileDriver`.
- `examples/wake_cancel.rs`: عرض الاستيقاظ عبر الخيوط، العمليات الفارغة غير المتزامنة، وإرجاع حواجز المهلة الزمنية.

## الاستخدام والواجهات

المثال الكامل القابل للتشغيل أدناه يقابل `examples/wake_cancel.rs`:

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

### السائق الأساسي والاستيقاظ عبر النوى

- ينفّذ `LinuxPlatform` الواجهة `Platform`، وينشئ عبر `new_driver` كائن `Rc<LinuxDriver>` مرتبطًا بالخييط الحالي مع `LinuxWake` قابل للتسليم بين الخيوط.
- يطبّق `LinuxDriver` تنفيذ `IoDriver` (`submit_wait`، `flush_submit`، `reclaim_idle`، `has_dirty_reclaim`، `local_wake`)، ويوفّر `nop`، `timeout_with_buf`، `submit_nop`، `submit_poll_in`، `take_slot_res` بالإضافة إلى طرق مراقبة الحالة (`setup_flag`، `feat_flag`، `supports_op`، `ring_registered`، `no_iowait`، `live_slot_cnt`، `live_page_cnt`، `msg_wake_cnt`، `event_wake_cnt`).
- ينفّذ `LinuxWake` الواجهة `RemoteWake`؛ تُستدعى `wake` من خيوط النظام العادية، بينما تُفضِّل `wake_from_core` التسليم المباشر عبر حلقة الرسائل عندما يحمل الخيط المُستدعِ السائق.
- يتعرّض `op_code` على ثوابت أكواد عمليات `io_uring` المستخدمة في مسابر داخلية.

### اكتشاف البنية والساعة

- ينفّذ `LinuxTopo` الواجهة `Topology`، ويقرأ معالجات النظام وعقد NUMA ومجموعات الخيوط الفائضة وحدود cpuset/cgroup، مع توفير ربط تفضيلي للنوى.
- ينفّذ `LinuxClock` الواجهة `Clock`؛ تُرجِع `mono_now_ns` طابع وقت أحادي الاتجاه بالنانو ثانية.
- تُبيِّن `platform::IS_NATIVE` ما إذا كان التجميع الحالي موجّهًا لمنصة لينوكس.

### المقابس العامة وجدول الملفات الثابتة

يتطلب تفعيل ميزة `net`.

- تغليف `UnboundSock` لمعرّف مقبس أساسي غير مرتبط بحلقة `io_uring` محددة (ينفّذ `AsRawFd` و`AsFd`، ويمكن عرض عائلة البروتوكول والنوع عبر `domain` / `sock_type`)، مع إمكانية نقله إلى نواة الهدف عبر `sock_adopt`.
- يحمل `LinuxSock` فهرس حقل ملف ثابت اختياري (`fixed_idx`، `raw_fd`، `detach_fd`، `domain`، `sock_type`)؛ عند فكّ التملك، يُسجَّل الحقل ويُغلق المُعرِّف تلقائيًا.
- توفّر `LinuxBufPool` و`LinuxManagedBuf` حواجز استقبال مُدارة على ساحة صفحات؛ تدعم تسجيل حلقة الحواجز في النواة (`pbuf_active`، `enobuf_cnt`، `alloc`، `live_buf_cnt`، `live_arena_cnt`، `mapped_byte_cnt`، `buf_cap`، `buf_len`).
- يطبّق `LinuxDriver` تنفيذ `NetDriver` (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، `sock_drop` الافتراضي)، ويوفّر واجهات مراقبة جدول الملفات الثابت والاستطلاع (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`، `submit_poll_sock`).

### نقل TCP وتشفير النواة

- عند تفعيل ميزة `tcp`، ينفّذ `LinuxDriver` الواجهة `TcpDriver`، بما في ذلك `tcp_bind`، `tcp_listen`، `tcp_local_addr`، `tcp_peer_addr`، `tcp_set_nodelay`، `tcp_accept_unbound`، `tcp_connect`، `tcp_connect_with` (يدعم إنشاء اتصال TFO)، `tcp_recv`، `tcp_recv_managed`، `tcp_recv_vec`، `tcp_send`، `tcp_send_zc`، `tcp_send_vec`، و`tcp_shutdown`.
- عند تفعيل `tcp` و`ktls` معًا، تُصدَّر `install_ktls_key`، `SOL_TLS`، `TCP_ULP`، `TLS_TX`/`TLS_RX`، `TLS_1_2_VERSION`/`TLS_1_3_VERSION`، ثوابت `TLS_CIPHER_*`، وهياكل سلسلة `TlsCryptoInfo`؛ يوفّر `LinuxSock` تنفيذ `AsKtlsFd` قابلًا للاستخدام لحقن مفاتيح الإرسال والاستقبال في النواة.

### المعالجة الدفعية لـ UDP وتجميع التقسيمات

يتطلب تفعيل ميزة `udp`.

- ينفّذ `LinuxDriver` الواجهة `UdpDriver`، تشمل تهيئة متزامنة (`udp_bind`، `udp_connect`، `udp_local_addr`، `set_gro`، `gso_max_seg`، `set_tos_ecn`)، إرسال واستقبال غير متزامن لحزم مفردة ودفعية (`udp_recv_from`، `udp_send_to`، `udp_recv_batch`، `udp_send_batch`، `udp_send_gso`)، ومسارات سريعة غير حاسمة (`try_recv_from`، `try_send_to`، `try_recv_batch`، `try_send_batch`، `try_send_gso`).
- الحد الأقصى للدفعة 64 حزمة بيانات؛ يتقارب حدّ حمولة الحزمة الواحدة لـ GSO حسب عائلة البروتوكول إلى 65507 بايت لـ IPv4 / 65487 بايت لـ IPv6 الأصلية (تُرجِع `gso_max_seg` القيمة 1 عند فشل الاستكشاف أو التراجع)؛ عند عدم دعم النواة `UDP_SEGMENT` أو تجاوز الحدّ، يُقسَّم تلقائيًا أو يُحوَّل مسار الإرسال إلى `sendmmsg`.

### مقابس Domain الخاصة بنظام Unix

يتطلب تفعيل ميزة `uds`.

- ينفّذ `LinuxDriver` الواجهة `UdsDriver`، وتوفّر `uds_bind`، `uds_listen`، `uds_accept_unbound`، `uds_connect`، `uds_recv`، `uds_send`، و`uds_shutdown`، مع دعم مقابس المسارات ومساحة الأسماء التجريدية.

### عمليات الملفات والإرسال بدون نسخ

- عند تفعيل ميزة `fs`، تُصدَّر `LinuxFile` (`raw_fd` و `AsRawFd`)، ويطبّق `LinuxDriver` تنفيذ `FsDriver`، معيّدًا فحص `direct_supported`، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (`SyncMode::Data` و `SyncMode::Barrier` عبر `IORING_FSYNC_DATASYNC`)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، `file_drop` الافتراضي، وكذلك `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- عند تفعيل `fs` و`tcp` معًا، ينفّذ `LinuxDriver` `SendFileDriver::send_file_raw`؛ تُخزَّن أنابيب مُجمَّعة على مستوى النواة ويُشغَّل نقل نطاقات الملفات إلى مقبس تيار بشكل غير متزامن عبر `splice`.

### تجميع متقاطع غير لينوكس

لا تُصدَّر أنواع السائق أو الشبكة أو الملفات في الأهداف غير لينوكس، وتُحفظ فقط `LinuxError` و`From<LinuxError> for io::Error`، لضمان قيام مناطق العمل الأعلى بإتمام التجميع والفحص عبر المنصات (macOS، Windows، وغيرها).
