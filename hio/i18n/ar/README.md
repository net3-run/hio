# hio

واجهة وقت تشغيل غير متزامن بثِraad لكل نواة. يعتمد التطبيق على هذا crate وحده فقط، وتُحدَّد المنصة الخلفية اختياراً ثابتاً في وقت الترجمة: يُستخدم io_uring أو epoll في Linux، وkqueue في macOS، وIOCP في Windows، وحلقة الإتمام التي يوفرها اللوح في الأنظمة العارية.

تُفعَّل الطبقات حسب الحاجة: الشبكة (TCP/UDP/UDS)، والملفات، وDNS، وTLS، وعميل HTTP، والإشارات، والمؤقِّتات، والجدولة عبر الأنوية، والقنوات. لا توجد سرقة عمل عالمية، ولا حالة مشتركة بين الأنوية؛ كل نوية تمتلك سائقاتها وأحواض تخزينها وقوائم مهامها، والتعاون بين الأنوية يتم عبر الرسائل والاستيقاظ فقط.

## الميزات الأساسية

- اعتمادية مفردة: التطبيق يكتب فقط `use hio::...`، تُجمَّع الحزم الخلفية والمجالية ساكنًا عبر السمات، ولا ينعكس اختيار المنصّة على كل استدعاء.
- حصرية لكل نوية: يقود `Runtime` واحد نوية واحدة، ولا تتطلب المهام `Send`، ولا تعبر السائقات وأحواض التخزين والقوائم حدود الخيوط.
- أسماء مستعارة ثابتة للمنصة: تُربط `PlatPlatform` و`PlatDriver` و`PlatTopo` و`PlatWake` بالنظام الهدف في وقت الترجمة، ويُفرد الكود الخاصي بناءً عليها.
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
- `spawn` / `spawn_in`: إدخال مهام `!Send` في مجموعة جدولة النوية الحالية، وإرجاع `JoinHandle` قابل للانتظار.
- `spawn_blocking`: تسليم الإغلاق المنسدل لحوض خيوط العمل بتأخير الإقلاع في النوية الحالية.
- `set_group_share` / `group_share`: تعديل الحصة العادلة لمجموعة الجدولة.
- `driver` و`cap` و`profile` و`backend` و`pinned_cpu` و`local_wake` و`core_state`: قراءة سائق النوية الحالية وقدرتها ومستواها ومقبض الاستيقاظ.
- `current_driver` / `try_current_driver`: استرجاع سائق النوية الحالية من داخل وقت التشغيل.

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

### مستويات الأجهزة

يتوفر `ProfilePreset` بـ `Balanced` و`Latency` و`Throughput` و`LowMemory`. يُرجع `Runtime::profile` عمق الحلقات و`poll_mode` و`napi` و`page_byte` وغيرها كما قبلها السائق فعلياً؛ الطلبات المرفوضة من النظام تظهر بقيم بديلة دون تمرير قيم الطلب كحقائق.

### إعادة تصدير الوحدات

`hio::buf`، `hio::slab`، `hio::sync`، `hio::mesh`، `hio::chan`، `hio::signal`، `hio::net`، `hio::tcp`، `hio::udp`، `hio::uds`، `hio::fs`، `hio::dns`، `hio::tls`، `hio::req`، `hio::time`، `hio::topo`، `hio::watch`، `hio::shm`، `hio::proc` و`hio::tty` تُعرِض أنواع الحزم المقابلة حسب السمة. `hio::time` يوفّر `sleep` و`timeout` و`interval`؛ و`hio::topo` يوفّر استكشاف الطوبولوجيا وقائمة الأنوية المتاحة والتثبيت على نواة.

## بوابة السمات

| السمة       | تُفعَّل معها                     | القدرات الجديدة                                       |
| ---------- | ------------------------------- | ---------------------------------------------------- |
| الافتراضي   | `macro`                         | `Runtime` وأسماء المنصة المستعارة ومدخلات الماكروهات  |
| `macro`    | لا شيء                          | `#[hio::main]`، `#[hio::test]`                       |
| `mock`     | `hio_mock`                      | `MockRuntime`، `MockRuntimeBuilder`، `run_each_mock` |
| `sync`     | لا شيء                          | بدائل التزامن الأحادية النواة لـ`hio::sync`           |
| `mesh`     | لا شيء                          | جدولة بين الأنوية عبر `hio::mesh`                    |
| `chan`     | `hio_chan/rt`                   | قنوات متزامنة وغير متزامنة عبر `hio::chan`          |
| `bytes`    | `hio_buf/bytes`                 | `ByteBuf`، `ByteBufMut`                              |
| `net`      | خلفيّة `net`                   | قاعدة المقابس عبر `hio::net`                          |
| `tcp`      | `net`                           | تدفّقات TCP والاستماع عبر `hio::tcp`                  |
| `udp`      | `net`                           | رسائل UDP والإرسال والاستقبال بالجملة عبر `hio::udp`  |
| `uds`      | `net`                           | مقابس نطاق Unix عبر `hio::uds`                       |
| `dns`      | `net`، `udp`، `sync`           | محلّل DNS عبر `hio::dns`                              |
| `fs`       | خلفيّة `fs`                    | ملفات غير متزامنة عبر `hio::fs`                       |
| `tls`      | `hio_tls/ktls`                  | تدفّقات TLS عبر `hio::tls`                           |
| `req`      | `tcp`، `dns`، `tls`، `fs`     | عميل HTTP عبر `hio::req`                             |
| `req-json` | `req`                           | جسم طلب JSON                                          |
| `signal`   | `hio_signal`                    | تدفّقات الإشارات عبر `hio::signal`                   |
| `shm`      | `chan`                          | ذاكرة مشتركة عبر `hio::shm`                          |
| `watch`    | خلفيّة `watch`                 | مراقبة الأدلّة وأحداث التثبيت عبر `hio::watch`       |
| `proc`     | خلفيّة `proc`                  | عمليات فرعيّة عبر `hio::proc`                         |
| `tty`      | خلفيّة `tty`                   | معلومات الطرفية عبر `hio::tty`                       |
| `ext`      | امتدادات `fs` و`net`          | خيارات ملفات ومنافذ موسّعة                           |
| `pass`     | `uds`                           | تمرير موصِّفات دالة Unix                             |
| `bare`     | `hio_bare`                      | خلفيّة جهاز عاري                                    |
| `full`     | الكل                            | تجميع كامل                                           |

يسمح `target_os = "none"` بشرائح `bare` و`net` و`fs` و`watch` فقط: `Runtime` و`chan` و`dns` و`mesh` و`signal` و`tls` و`mock` المخصصة للمضيف غير متاحة على الجهاز العاري، وعند التفعيل يُقدَّم تشخيص واضح عبر `compile_error!`.
