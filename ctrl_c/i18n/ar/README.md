# hio_ctrl_c

واجهات الطرفية وحلقات الألعاب أو برامج العرض لا يمكنها عادةً استخدام `.await` في منتصف الإطار؛ وعندما تستقبل العملية إشارة `Ctrl+C` تُقتَل مباشرةً في منتصف الإخراج قبل أن يتسنى استعادة حالة الطرفية.

يثبّت `hio_ctrl_c` مستمع إشارة لمرة واحدة لبيئة تشغيل [hio](https://crates.io/crates/hio)، ويسجّل `Ctrl+C` (و`SIGTERM` في Unix) في قفل خالٍ من الحواجز قابل للمشاركة بين الأنوية، ويُكتفى بأن يستعلم كود التطبيق بنشاط في نهاية كل إطار.

اعتراض الإشارة يؤخّر توقيت الإنهاء فقط ولا يلتهم طلب الخروج: بعد رصد الإشارة يتخذ المستدعي قرارًا — استعادة الطرفية أو حفظ التقدم أو الخروج مباشرةً.

## الاستخدام

انظر كود العرض في [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

أمر التشغيل: `cargo run -p hio_ctrl_c --example watch`

```rust
//! انتظار Ctrl+C والإبلاغ عن النتيجة
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

يجب أن يعمل `watch()` داخل بيئة تشغيل hio؛ وعودة `false` تعني عدم وجود بيئة تشغيل حالية، وتبقى سلوكية النظام الافتراضية كما هي.

### الاستعلام في حلقة الإطارات

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // ارسم إطارًا ثم تحقّق من استلام انقطاع
    if sig.hit() {
      break;
    }
  }
}
```

ينفّذ `hit()` قراءة acquire واحدة فقط، دون تخصيص أو قفل، ويمكن استدعاؤه في كل إطار على المسار الساخن.

### الإشعار بين الأنوية

يعيد `flag()` كائن `hio::signal::ShutdownFlag` الأساسي؛ تكلفة التنسيخ عداد مرجع واحد، ويمكن تسليمه إلى نوى تنفيذ أخرى أو خيوط حجب للاستعلام.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // سلّم flag إلى النوى الأخرى التي تحتاج إلى رصد الخروج
  while !flag.hit() {
    // ...
  }
}
```

### تنفيذ تنظيف قبل الخروج

يستدعي `watch_with` الإغلاق عند استلام الإشارة للمرة الأولى، مناسب لاستعادة الطرفية أو إغفال البيانات إلى القرص أو طباعة الإحصاءات؛ الإشارات المتكررة لا تُشغّله مجددًا.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // استعادة الطرفية وحفظ التقدم
  }));
  // الحلقة الرئيسية
}
```

للمراقبة المتزامنة لـ `SIGTERM` في Unix، استخدم `watch_shutdown` أو `watch_shutdown_with` بدلاً من ذلك.

## الواجهة

### CtrlC

قفل قابل للتنسيخ ونقطة دخول المستمع.

- `CtrlC::new()`: يُنشئ قفلًا خاملًا دون تثبيت معالج إشارة.
- `watch()`: يُثبّت مستمع `Ctrl+C` في بيئة تشغيل hio الحالية، ويعيد ما إذا نجح التثبيت.
- `watch_shutdown()`: يُتتبع `SIGTERM` في Unix بالإضافة؛ على Windows يتتبع `Ctrl+C` فقط.
- `hit()`: ما إذا كان القفل قد أُعدّ بإشارة أو طلب يدوي.
- `set()`: إعداد يدوي، يمكن استخدامه للاختبار أو مفاتيح مخصصة أو تحويل مصادر خروج أخرى.
- `flag()`: ينسّخ `ShutdownFlag` الأساسي لاستعلام الأنوى الأخرى.

كل استدعاء لـ `watch` / `watch_shutdown` يثبّت مهمة مستمع مستقلة؛ تنتمي المهمة لبيئة التشغيل الحالية وتبقى طوال دورة حياتها.

### watch_with وwatch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

يثبّت مستمعًا في بيئة التشغيل الحالية وينفّذ `on_signal` مرة واحدة عند استلام الإشارة الأولى. يعمل الإغلاق في مهمة الإشارة ولا يمكن أن يحجب؛ عند الحاجة إلى تنظيف غير متزامن يجب إيقاظ مهمة التطبيق عبر قناة.

عودة `false` تعني عدم وجود بيئة تشغيل hio حالية، ولم يُثبّت المستمع.

## العلاقة مع hio::signal

يعيد القفل استخدام `hio::signal::ShutdownFlag` مباشرةً، دون مجموعة ثانية من القنوات أو الأقفال:

- `CtrlC` ما هو إلا غلاف رقيق حول `ShutdownFlag`، مسؤول عن إيجاد محرّك بيئة التشغيل أثناء `watch`.
- خلفيات الإشارات وإزالة التكرار والاستيقاظ بين الأنوى توفّرها `hio::signal`؛ هذه الحزمة لا تسجّل أي حالة عامة.
- يدعم Unix وWindows؛ الأهداف الأخرى تُنتج خطأً في وقت التجميع.
