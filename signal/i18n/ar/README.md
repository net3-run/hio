[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

مكتبة مراقبة إشارات العمليات وإعادة التحميل الفوري والتوقف بأناقة عبر المنصات في hio.

تقدّم أنظمة التشغيل المختلفة في الطبقة السفلية عقد إشارة موحّدًا عبر `hio_trait::SignalDriver`. فوق ذلك، تُخفي `hio_signal` اختلافات المنصة وتوفر تدفقات إشارات متعددة دائمة، وانتظارًا غير متزامن لمرة واحدة، وتدفق تحكم موحّدًا في الخدمة `Control`، وأعلام إعادة تحميل وتوقف خالية من القفلات عبر الخيوط، ومراقبة استرجاعية مُسلّحة مزامنة.

إعادة التحميل والتوقف عند مستوى العقد هما مجموعتا إشارتين متنافيتان: يستخدم Unix إشارة `SIGHUP` لإعادة التحميل، وينتقل Windows إلى الوضع غير النشط عند حدث إغلاق وحدة التحكم. لذا لن يخطئ خادم الخلفية في اعتبار نافذة الإغلاق إعادة تحميل فورية، ولن يخطئ في اعتبار الإيقاف المؤقت توقفًا.

استدعاء `watch_with` أو `ShutdownFlag::watch` أو `ReloadFlag::watch` يُكمل تسجيل مُعالج إشارات نظام التشغيل مزامنة قبل الإرجاع. حتى إذا وصلت إشارة مباشرة بعد الإرجاع، فإن الخلفية تُسقطها في طابور المقبض ولن تضيع خلال نافذة الانتظار قبل أول جدولة للمهمة غير المتزامنة.

## نقاط التصميم

- صفر تجميع شرطي حسب المنصة: لا تحتوي الحزمة على `#[cfg]`، وجميع الكود موحّد تجاه `SignalDriver` و`SignalSet`.
- انتظار مستمر دون فقدان إشارة: تحجز `Signal` الإشارات المُشترَك بها باستمرار طوال دورة حياتها، والحدث الوارد بين استدعَيتي `recv` يُرجَع فورًا في الانتظار التالي.
- تدفق تحكم موحّد: يستقبل `Control` إشارة إعادة التحميل والتوقف معًا عبر استدعاء `recv` واحد، ويُفسّرها إلى `ControlEvent` حسب نوع الإشارة؛ إذا وقعت الإشارة نفسها في المجموعتين معًا تُعامل كإعادة تحميل.
- استطلاع خالٍ من القفلات عبر الخيوط: تسجّل `ShutdownFlag` حالة ذرّية أحادية البايت لتسجيل ما إذا كان التوقف قد حدث ونوع `SignalKind` المحدد، بينما تستخدم `ReloadFlag` جيلًا أحادي التزايد ليتيح لخيوط متعددة كلٌّ منها حافظ مؤشر مستقل لتفقد إعادة التحميل.
- تسليح زمني يمنع سباقات التسابق: فتح مراقب الخلفية يسبق إنشاء المهام؛ إذا لم يكن الخيط الحالي يشغّل منفّذ `hio_exec`، يُطلق المقبض فورًا ويعيد `SignalError::NoRuntime`.

## تخطيط الملفات

| الملف                | المحتوى                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | نظرة عامة على مستوى الحزمة وتصدير الرموز العامة.                                                            |
| `src/error.rs`      | تعريف خطأ `SignalError` والتحويلة إلى `io::Error`.                                         |
| `src/signal.rs`     | تدفق الإشارة الدائم `Signal`، الانتظار غير المتزامن لمرة واحدة، وتدفق التحكم الموحّد `Control`.                         |
| `src/flag.rs`       | علم التوقف `ShutdownFlag`، جيل إعادة التحميل `ReloadFlag`، حارس المهمة `SignalWatch`، والمراقبة الاسترجاعية. |
| `examples/watch.rs` | عرض لتشغيل تدفق التحكم الموحّد، استطلاع جيل إعادة التحميل، وعلم التوقف على خلفية محاكاة.                          |

## الاستخدام والواجهة

```rust
//! تشغيل تدفق تحكم الخدمة الموحّد على خلفية محاكاة حتمية: توزيع أحداث إعادة التحميل والتوقف عبر مقبض [`Control`] واحد،
//! تتبع جيل إعادة التحميل عبر الخيوط باستخدام [`ReloadFlag`]، وتسجيل إشارة التوقف باستخدام [`ShutdownFlag`].

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// حدّ مهلة انتظار خيط الاستطلاع لإشارة إعادة التحميل.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // كلا العلمين حالة ذرّية مشتركة، ويمكن لخيوط العمل استخدام مؤشرات مستقلة لاستطلاع جيل إعادة التحميل، بينما يستمر المنفّذ في الاحتفاظ
  // بمقبض المراقبة؛ اقرأ الجيل الأولي قبل بدء الخيط لتفادي تفويت أول إعادة تحميل إذا تأخر بدء الخيط.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // مقبض تحكم واحد يعالج كلا النوعَين من الإشارات: عند استلام إعادة التحميل يواصل التشغيل، وعند استلام التوقف ينتهي.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // يُستكمل تسجيل الإشارات مزامنة قبل أول `await`، والإشارات الواردة مباشرة بعد الإرجاع تُصفَّ في الخلفية دون أن تضيع.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // حقن الإشارات واحدًا تلو الآخر وتشغيل المنفّذ بين الحقنَين لضمان رصد كل تسليم على حدة.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

يعمل العرض على خلفية محاكاة حتمية، والشكل المتوقع للمخرج هو `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` هو الجيل الذي رصده خيط الاستطلاع؛ قد يستغرق وقتًا أطول لرؤية ثاني إعادة تحميل، لذا قد يكون `Some(1)` أو `Some(2)`.

## الواجهة

### تدفق الإشارة الدائم

يوفر `Signal<D>` الدوال `open`، `open_supported`، `ctrl_c`، `shutdown`، `shutdown_all`، `reload`، `set`، `recv` و`close`.

- يتحقق `open` بصرامة من أن المجموعة غير فارغة وأن كل الإشارات مدعومة من الخلفية الحالية، وإلا يعيد `SignalError::EmptySet` أو `SignalError::Unsupported` حسب الحالة.
- يأخذ `open_supported` التقاطع بين المجموعة المطلوبة وقدرة الخلفية، ويعيد `SignalError::Unsupported` إذا كان التقاطع فارغًا؛ `shutdown` يقابل `SignalSet::TERM`، `shutdown_all` يقابل `SignalSet::SHUTDOWN`، و`reload` يقابل `SignalSet::RELOAD`.

### انتظار غير متزامن لمرة واحدة

تسلّح `ctrl_c` و`wait` و`wait_any` و`shutdown` و`shutdown_all` و`reload` المقبض خلال `await` واحد وتُطلقه عند الإرجاع أو الإلغاء. يتحقق `wait_any` بصرامة من المجموعة المدخلة، بينما تُصفّي الدوال السهلة الأخرى تلقائيًا إلى الجزء المدعوم من المنصة الحالية.

### تدفق تحكم الخدمة الموحّد

يدمج `Control<D>` مجموعة إعادة تحميل ومجموعة توقف في مقبض مراقبة واحد.

- يستخدم `open` التركيبة الافتراضية: `SignalSet::SHUTDOWN` للتوقف و`SignalSet::RELOAD` لإعادة التحميل.
- يقبل `with_set` مجموعتين مخصصتين؛ يعيد `SignalError::EmptySet` إذا كان الاتحاد فارغًا، ويعيد `SignalError::Unsupported` إذا لم تدعم الخلفية أيًّا منهما.
- يعيد `set` المجموعة الفعلية المسلّحة.
- ينتظر `recv` الحدث التالي ويعيد `ControlEvent::Reload` أو `ControlEvent::Shutdown(SignalKind)`. عند تقاطع المجموعتين تُعامل الإشارة كـ`Reload`، لذا يجب إبقاء المجموعات المخصصة غير متقاطعة، وإلا تُنزل إشارة التوقف إلى إعادة تحميل.
- لا يجب أن يكون هناك سوى `recv` واحد في الطريق لمقبض واحد في أي لحظة، حيث تُسجّل عقد القيادة مُنبّهًا واحدًا لكل مقبض.
- يُطلق `close` مقبض المراقبة.

### أعلام التوقف وإعادة التحميل عبر الخيوط

يوفر `ShutdownFlag` الدوال `new` و`hit` و`kind` و`set` و`set_kind` و`reset`، بالإضافة إلى `watch` و`watch_ctrl_c` و`watch_shutdown` و`watch_shutdown_all` المرتبطة بالمنفّذ الحالي.

`ReloadFlag` عدّاد أجيال أحادي التزايد، يوفر `new` و`epoch` و`trigger` و`changed` و`watch` و`watch_set`. تحدّث `changed(&mut seen)` المؤشر وتعيد `true` عندما يتقدّم الجيل؛ الخيوط المتعددة التي تحمل مؤشرات مستقلة يمكنها رصد نفس إعادة التحميل بشكل مستقل، وإعادة التحميل المتعددة الواردة بين استطلاعَين تُدمج في رصد واحد، لكن قيمة الجيل لا تضيع.

تعيد `watch_with` و`watch_ctrl_c_with` و`watch_shutdown_with` و`watch_shutdown_all_with` و`watch_reload_with` و`watch_control_with` كائن `SignalWatch`. يستدعي `watch_control_with` الاسترجاع حسب `ControlEvent`، بما يعادل فتح `Control` مزامنةً ثم إعادة توجيه الحدث تلو الآخر. عند تحليل `SignalWatch` تُفصل المهمة وتبقى المراقبة سارية، ويمكن أيضًا استدعاء `cancel` أو `abort` أو `is_finished` للسحب الفعّال والاستعلام عن الحالة.

### الأخطاء

يميّز `SignalError` أربع حالات: `Io` يُمرّر أخطاء النظام السفلية بشكل شفاف، و`EmptySet` تدل على مجموعة إشارات فارغة، و`Unsupported` تدل على أن الخلفية لا تدعم الإشارة المطلوبة، و`NoRuntime` تدل على أن الخيط الحالي لم يدخل سياق منفاذ `hio_exec`، مع تنفيذ `From<SignalError> for io::Error`.
