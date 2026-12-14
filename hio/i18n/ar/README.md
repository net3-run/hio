# hio

واجهة وقت تشغيل غير متزامن أحادية الخيوط لكل نواة. تعتمد التطبيقات على هذه الحزمة (crate) فقط، وتُختار الواجهة الخلفية للمنصة بشكل ساكن في وقت الترجمة: Linux باستخدام io_uring أو epoll، وmacOS باستخدام kqueue، وWindows باستخدام IOCP، والأنظمة العارية باستخدام حلقة الإنجاز التي توفرها اللوحة.

اسم الحزمة واسم المكتبة كلاهما `hio`. تُعلَّم رموز التوصيل مثل مجموعات الجدولة ووسوم أنواع القنوات وتحويلات kTLS بـ `#[doc(hidden)]`؛ وتُعرَض عقود الواجهة الخلفية مثل `DriverCfg` و`PollMode` عبر `hio::r#trait`، وتُحدَّد الواجهة العامة بالوحدات المذكورة أدناه.

تُفعَّل الطبقات حسب الحاجة: الشبكة (TCP/UDP/UDS)، والملفات، وDNS، وTLS، وعميل HTTP، والإشارات، والمؤقِّتات، والجدولة عبر الأنوية، والقنوات. لا توجد سرقة عمل عالمية، ولا حالة مشتركة بين الأنوية؛ كل نوية تمتلك سائقاتها وأحواض تخزينها وقوائم مهامها، والتعاون بين الأنوية يتم عبر الرسائل والاستيقاظ فقط.

## الميزات الأساسية

- اعتمادية مفردة: التطبيق يكتب فقط `use hio::...`، تُجمَّع الحزم الخلفية والمجالية ساكنًا عبر السمات، ولا ينعكس اختيار المنصّة على كل استدعاء.
- حصرية لكل نوية: يقود `Runtime` واحد نوية واحدة، ولا تتطلب المهام `Send`، ولا تعبر السائقات وأحواض التخزين والقوائم حدود الخيوط.
- أسماء مستعارة للمنصات الساكنة: تُرتبط `PlatPlatform` و`PlatDriver` و`PlatTopo` بالنظام الهدف وقت الترجمة، ويُثبَّت كود الأعمال على نوع واحد بناءً عليها؛ و`PlatWake` هو مقبض الإيقاظ الذي يُرجعه `local_wake`.
- مستويات الأجهزة: يستنتج `RuntimeBuilder` عمق الحلقات وطريقة الانتظار وحد حوض الانسداد من الإعداد المسبق واستكشاف الأجهزة، بينما يُبلِّغ `Runtime::profile` عن القيم الفعلية السارية.
- مدخل ثنائيّ النمط: `Runtime::block_on` يُشغَّل يدويًّا، و`#[hio::main]` و`#[hio::test]` يُجمَّع عند وقت الترجمة مدخل نوّي مفرد أو نوويّ متماثل متعدّد الأنوية.
- سمات متعامدة: كل من الشبكة والملفات وDNS وTLS وHTTP والإشارات والقنوات والشبكة العنقودية عبر الأنوية مُبوَّابة بشكل مستقل، والطبقات غير المفعَّلة لا تدخل في مخطط الاعتماد.
- واجهة الأجهزة العارية: يُترجم تحت `target_os = "none"` بـ `#![no_std]` + `alloc`، مع الحفاظ على أنواع المجالات وإسقاط `Runtime` المخصص للمضيف.

## الاستخدام والواجهات

```rust
use std::io;

use hio::Runtime;

fn main() -> io::Result<()> {
  // إنشاء وقت تشغيل لنواة واحدة، حلقة الأحداث مرتبطة بالخط الحالي.
  let rt = Runtime::new()?;
  let out = rt.block_on(async {
    // لا تتطلب المهام Send، ويمكن التقاط حالات الخيط الواحد مثل Rc وRefCell.
    hio::spawn_local(async { 21 * 2 }).await.expect("join")
  });
  assert_eq!(out, 42);
  Ok(())
}
```

### وقت تشغيل نواة واحدة

يُبنى `Runtime::new` بالإعدادات الافتراضية؛ عند الحاجة لتعيين المنصة الخلفية أو المستوى أو تثبيت النوية يُستخدم `RuntimeBuilder`.

- `RuntimeBuilder::new`: الافتراضي `Backend::Auto` و`ProfilePreset::Balanced`، دون تثبيت النوية.
- `backend`: `Auto` و`IoUring` و`Epoll` و`Kqueue` و`Iocp`؛ عند تحديد حلقة غير مدعومة على المنصة الحالية تُرجع `build` قيمة `Unsupported`.
- `preset` / `profile`: اختيار المستوى، أو تثبيت `HardwareProfile` المستنتج مباشرة.
- `pin_cpu` / `pin_li` / `numa_local`: ربط نوية منطقية واحدة، أو مجموعة أنوية، أو أقرب عقدة NUMA.
- `tick_ns` و`sq_cap` و`cq_mult` و`fixed_fd_cap` و`submit_all`: تدريج عجلة الوقت وهندسة الحلقات.
- `build`: إنشاء `Runtime`؛ العمليات المرفوضة من النظام تُرجَع بقيم بديلة، وتُبلِّغ `profile` بدقة.

يوفر `Runtime`:

- `block_on`: يقود future في الخيط الحالي، ويثبّت سياق السائق النشط أثناء الدخول.
- `spawn` / `spawn_in`: يُدرِج مهام `!Send` في مجموعة جدولة هذه النواة، ويُرجع `JoinHandle` قابلًا للانتظار؛ وتُؤخذ مجموعات الجدولة وأدوات ضبط الحصص من `hio::rt::tuning`.
- `spawn_blocking`: تسليم الإغلاق المنسدل لحوض خيوط العمل بتأخير الإقلاع في النوية الحالية.
- `set_group_share` / `group_share`: تعديل الحصة العادلة لمجموعة الجدولة.
- `driver` و`cap` و`profile` و`backend` و`pinned_cpu` و`local_wake` و`core_state`: قراءة سائق النوية الحالية وقدرتها ومستواها ومقبض الاستيقاظ.
- `current_driver` / `try_current_driver`: استرجاع سائق النوية الحالية من داخل وقت التشغيل.

### الإشارات وCtrl+C

تُوفّر `hio::signal` تدفقات الإشارات، والانتظار لمرة واحدة، وإعادة التحميل، وقفل الإغلاق، بالإضافة إلى مدخل Ctrl+C الذي يُربَط ضمنيًا بالبيئة التشغيلية الحالية. تسجّل `ShutdownFlag` إشارة Ctrl+C (كما تتضمن `watch_ctrl_c_shutdown` إشارة `SIGTERM` في Unix) في قفل يمكن مشاركته عبر الأنوية، ولا تحتاج حلقات الإطارات غير الداعمة للانتظار سوى إلى استطلاع `hit` بين الإطارات.

```rust
use hio::{Runtime, signal::{ShutdownFlag, watch_ctrl_c}};

let rt = Runtime::new()?;
rt.block_on(async {
  let flag = ShutdownFlag::new();
  // يؤدي الاستدعاء خارج البيئة التشغيلية إلى إرجاع خطأ، ولم يعد يُختزل إلى false.
  watch_ctrl_c(&flag).expect("arm Ctrl+C");
  if flag.hit() {
    // يستعيد الطرفية، ويضبط الملخص، ثم ينهي.
  }
});
```

- `ShutdownFlag::new` / `hit` / `kind` / `set` / `set_kind` / `reset`: لإنشاء القفل، والاستطلاع، وقراءة نوع الإشارة، والتعيين اليدوي وإعادة التعيين.
- `watch_ctrl_c` / `watch_ctrl_c_shutdown`: تستمعان على البيئة التشغيلية الحالية إلى Ctrl+C وإشارات الإغلاق على التوالي، وتسجّلان عمليات التسليم في القفل الموجود وتُرجعان `SignalWatch` للجهة الخلفية؛ ويؤدي الاستدعاء خارج البيئة التشغيلية إلى إرجاع خطأ.
- `watch_ctrl_c_with` / `watch_ctrl_c_shutdown_with`: تنفّذان استدعاءً عائدًا مرة واحدة عند أول تسليم، مع بقاء المهمة تابعةً للبيئة التشغيلية الحالية.

عند التخلص من `SignalWatch`، يُزال المقبض فقط بينما تبقى مهمة الاستماع حية مع البيئة التشغيلية؛ ولإلغائها، استدعِ `abort` الخاصة بها.

### مخازن مؤقتة ثابتة

يكشف `hio::fs` عن عمليات القراءة/الكتابة على المخازن المؤقتة المسجلة المنفّذة بالفعل في الواجهة الخلفية، دون أن يحتاج المستدعي إلى تسمية أنواع `io_uring`:

- `fixed_buf`: هل يقوم المشغّل الحالي بتثبيت المخازن المؤقتة المسجلة؛ وتُرجع `epoll` و`kqueue` وIOCP القيمة `false`، ولا توفر الأنظمة العارية هذه المجموعة من الواجهات.
- `register_buf_li` / `unregister_buf_li`: تسجيل مقطع من الذاكرة المتجاورة كمخزن مؤقت ثابت، ويجب ألا تُحرَّر هذه الذاكرة أو يُعاد تخصيصها أثناء فترة التسجيل.

بعد التسجيل، تتحوّل عمليات `read_at` / `write_at` العادية تلقائيًا إلى استخدام `READ_FIXED` / `WRITE_FIXED` عندما يقع المخزن المؤقت بالكامل ضمن إحدى فتحات التسجيل، بينما تواصل المخازن المؤقتة الواقعة خارجها اتباع المسار العادي. ولا تزال عمليات النقل الثابتة تحمل ملكية المخزن المؤقت؛ وعند إلغاء future، يُبقي المشغّل المخزن المؤقت حتى الاكتمال، لذا لا حاجة إلى واجهة إضافية للمؤشرات الخام. من الأسباب الشائعة لفشل التسجيل حدّ locked-memory في النواة؛ وفي هذه الحالة يبقى `fixed_buf` بقيمة `true`، وعلى المستدعي أن يقرر، بناءً على القيمة المعادة من `register_buf_li`، ما إذا كان سيواصل التسجيل. و`unregister_buf_li` دالة `unsafe`: يجب انتظار اكتمال جميع عمليات النقل الثابتة قبل إلغاء التسجيل.

### متعدد الأنوية ومدخلات الماكروهات

يقيم `run_each` `Runtime` مربوطة لكل نوية، ويشغّل نفس الإغلاق بشكل متناظر، ثم يجمع النتائج حسب ترتيب الأنوية.

```rust
use hio_trait::Placement;

// كل من 4 أنوية يُرجع فهرسه الخاص.
let idx_li = hio::run_each(4, Placement::Auto, |ctx| async move { ctx.core_idx })?;
assert_eq!(idx_li, [0, 1, 2, 3]);
```

`#[hio::main]` و`#[hio::test]` تُعاد صدراهما عبر [hio_macro](https://atomgit.com/net3/hio/blob/main/macro/i18n/zh/README.md) تحت سمة `macro`. الافتراضيّ `mode = "master"`؛ عند `mode = "each"` تعمل كل نواة نسخة مستقلّة، ويُعاد القيمة من النواة ذات الرقم 0.

```rust
use std::io;

// تجميع مدخل نواة واحدة في وقت الترجمة.
#[hio::main]
async fn main() -> io::Result<()> {
  hio::spawn_local(async {}).await.expect("join");
  Ok(())
}
```

### خادم HTTP

بعد تفعيل ميزة `srv`، تربط `hio::srv` مكتبة `hio_srv` بمشغّل المنصة الحالي، وتُوفّر `Server::bind` و`with_ctrl_c` اللتين تستخرجان ضمنيًا البيئة التشغيلية الحالية:

```rust
use hio::{
  Runtime,
  srv::{Response, Router, Server},
};

fn main() -> hio::IoResult<()> {
  Runtime::new()?.block_on(async {
    let app = Router::new().get("/health", || async { Response::ok("ok") });
    // يُربَط عنوان الاستماع بنواة البيئة التشغيلية، ويُثبَّت قفل Ctrl+C تبعًا لذلك.
    Server::bind("127.0.0.1:8080")?.with_ctrl_c().serve(app).await
  })
}
```

- `bind` / `on` / `with_listener`: لربط نواة البيئة التشغيلية الحالية، أو نواة شبكة صريحة، أو مقبسًا قيد الاستماع بالفعل.
- `with_ctrl_c`: تثبّت مراقبة Ctrl+C / `SIGTERM` تُفعَّل مرة واحدة فقط بواسطة `serve`، وهو ما يعادل تمرير `ShutdownFlag::new()`.
- `as_inner` / `into_inner`: لاسترداد `hio_srv::Server` التي تُظهر معاملات المشغّل بشكل صريح.
- تُقدَّم `with_tls` و`serve_h3` عبر ميزتي `srv-tls` و`srv-h3` على التوالي.

### مستويات الأجهزة

يتوفر `ProfilePreset` بـ `Balanced` و`Latency` و`Throughput` و`LowMemory`. يُرجع `Runtime::profile` عمق الحلقات و`poll_mode` و`napi` و`page_byte` وغيرها كما قبلها السائق فعلياً؛ الطلبات المرفوضة من النظام تظهر بقيم بديلة دون تمرير قيم الطلب كحقائق.

### إعادة تصدير الوحدات

تُعرِّض `hio::buf` و`hio::sync` و`hio::mesh` و`hio::chan` و`hio::signal` و`hio::net` و`hio::tcp` و`hio::idle` و`hio::udp` و`hio::uds` و`hio::fs` و`hio::dns` و`hio::tls` و`hio::cert` و`hio::req` و`hio::srv` و`hio::time` و`hio::topo` و`hio::watch` و`hio::shm` و`hio::proc` و`hio::tty` الأنواع المقابلة من الـ crate تبعًا لخاصية كل وحدة. توفر `hio::rt` كلًا من `Runtime` و`CoreCtx` و`run_each` والأسماء المستعارة الثابتة للمنصة (بما فيها `PlatWake`)، وتُعرِّض الوحدة الفرعية `tuning` ضبط مجموعات الجدولة والانتزاع وحالة النواة؛ وتوفر `hio::r#trait` عقود الواجهة الخلفية مثل `DriverCfg` و`PollMode` و`SetupTier`. توفر `hio::time` كلًا من `sleep` و`timeout` و`interval` و`TimerSlot` وقراءة الساعة العالمية؛ وتُعيد `hio::slab` تصدير القوائم التطفلية و`WakerSlot` و`WeakHookList` وطوابير التأجيل؛ وتُعيد `hio::buf` تصدير `ManagedBuf` وعمليات النسخ المكدَّس الأولية؛ وتتضمن `hio::sync` قناة البث `watch`؛ وتوفر `hio::topo` اكتشاف الطوبولوجيا وقائمة الأنوية المتاحة وربط الأنوية. كما توفر `hio::tcp` كلًا من `listen` و`listen_reused` و`connect` و`connect_host`؛ وتوفر `hio::idle` عند تفعيل خاصية `idle` كلًا من `IdleTcpSet` و`IdleEvent` و`IdleKey` و`idle_set` و`idle_set_with` و`idle_set_on`؛ وتُعيد `hio::dns` عند تفعيل خاصية `tcp` تصدير `connect_happy` و`connect_happy_with`؛ وتُعيد `hio::tls` تصدير `TlsSplit` و`TlsReadHalf` و`TlsReadIo` و`TlsWriteHalf` و`ktls_compiled`؛ وتجمع `hio::cert` عند تفعيل خاصية `cert` وتُعيد تصدير `hio_cert` و`hio_cert_trait`؛ كما توفر `hio::signal` كلًا من `ShutdownFlag` و`ReloadFlag` و`PlatSignal` و`PlatControl` و`open_signal` و`open_control` و`watch_reload` و`watch_ctrl_c*`. وأدوات الوصول إلى سياق الخيط وخطافات ما بعد الإيقاظ متاحة موحَّدةً من جذر الـ crate: `current_driver` و`current_net_core` و`current_resolver` (بما فيها صيغ `try_`) و`register_wake_hook` / `unregister_wake_hook`.

## بوابة السمات

| السمة       | تُفعَّل معها                     | القدرات الجديدة                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| افتراضي       | `macro`، `epoll`، `uring`       | `Runtime`، أسماء المنصّة، نقطة دخول الماكرو وحلّ الأحداث الافتراضي            |
| `macro`    | لا شيء                          | `#[hio::main]`، `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`، `MockRuntimeBuilder`، `run_each_mock` |
| `sync`     | لا شيء                          | بدائل التزامن الأحادية النواة لـ`hio::sync`           |
| `mesh`     | لا شيء                          | جدولة بين الأنوية عبر `hio::mesh`                    |
| `chan`     | `hio_chan/rt`                   | قنوات متزامنة وغير متزامنة عبر `hio::chan`          |
| `net`      | خلفيّة `net`                   | قاعدة المقابس عبر `hio::net`                          |
| `tcp`      | `net`                           | تدفّقات TCP والاستماع عبر `hio::tcp`                  |
| `idle`    | `tcp`، `hio_tcp/idle`           | مراقبة جماعية عالية الكثافة لـ `hio::idle` على TCP الخامل (بدون أيّ تكلفة على المسار الساخن العادي) |
| `udp`      | `net`                           | رسائل UDP والإرسال والاستقبال بالجملة عبر `hio::udp`  |
| `uds`      | `net`                           | مقابس نطاق Unix عبر `hio::uds`                       |
| `dns`      | `net`، `udp`، `sync`           | محلّل DNS عبر `hio::dns`                              |
| `fs`       | خلفيّة `fs`                    | ملفات غير متزامنة عبر `hio::fs`                       |
| `tls`      | `hio_tls`، `hio_req?/tls`       | تدفّقات TLS في مستخدم عبر `hio::tls`                             |
| `cert`     | `tls`، `hio_cert`، `hio_cert_trait` | عقد التخزين المؤقت الديناميكي للشهادات وتحميلها في نواة واحدة ضمن `hio::cert`               |
| `ktls`     | `tls`، `hio_tls/ktls`، `hio_linux/ktls` | إفراغ TLS في النواة اختيارًا بعد المصافحة                            |
| `req`      | `tcp`، `dns`، `tls`، `fs`     | عميل HTTP عبر `hio::req`                             |
| `req-json` | `req`                           | جسم طلب JSON                                          |
| `srv`      | `hio_srv`، `tcp`، `signal` | خادم HTTP عبر `hio::srv`                              |
| `srv-mw`   | `srv`                          | وسيط HTTP عام عبر `hio::srv`                          |
| `srv-tls`  | `srv`، `tls`                   | مصافحة TLS على جانب الخادم                                      |
| `srv-h2`   | `srv`                           | خادم HTTP/2                                        |
| `srv-h3`   | `srv-tls`، `udp`                | خادم HTTP/3                                        |
| `srv-cert` | `srv-tls`، `cert`              | خادم TLS يحلّ الشهادات ديناميكيًا وفق SNI                      |
| `signal`   | `hio_signal` والخلفية `signal`     | تدفّق الإشارات في `hio::signal`                                 |
| `shm`      | `hio_queue`                     | ذاكرة مشتركة `hio::shm`                                  |
| `watch`    | خلفيّة `watch`                 | مراقبة الأدلّة وأحداث التثبيت عبر `hio::watch`       |
| `proc`     | خلفيّة `proc`                  | عمليات فرعيّة عبر `hio::proc`                         |
| `tty`      | خلفيّة `tty`                   | معلومات الطرفية عبر `hio::tty`                       |
| `ext`      | `hio_fs`                       | دوالّ مريحة لإضافات نظام الملفات في `hio_fs::ext`                    |
| `bare`     | `hio_bare`                      | خلفيّة جهاز عاري                                    |
| `full`     | `macro`، `sync`، `mesh`، `chan`، `idle`، `tcp`، `udp`، `uds`، `shm`، `watch`، `ext`، `proc`، `tty`، `signal`، `dns`، `fs`، `tls`، `cert`، `req-json`، `srv-mw`، `srv-h2`، `srv-h3`، `srv-cert` | تشمل `srv-h2`/`srv-h3`/`srv-cert`، ولا تشمل `mock` و`bare` |

على `target_os = "none"`، يمكن تجميع شرائح `bare` و`net` و`fs` و`watch` و`proc` و`tty` و`shm`؛ أما `Runtime` المخصص للنظام المضيف، إلى جانب مكوّنات طبقة المضيف مثل `sync` و`chan` و`dns` و`mesh` و`signal` و`tls` و`mock` وغيرها، فهي غير متاحة، وعند تفعيلها يفشل التجميع (`unresolved import` أو غياب `std`).
