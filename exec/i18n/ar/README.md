[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

نواة جدولة أحادية النواة في hio. خيط نظام تشغيل واحد يحتكر نواة تنفيذ واحدة، والمهام وطوابير الجاهزية والدوَّرات الزمنية ومجمَّعات الحظر جميعها تابعة لذلك الخيط؛ ومسار الجدولة الحرج خالٍ من الأقفال ولا يصدر أيَّ تعليمات ذرّية.

يوفّر للمستوى الأعلى ثلاثَ خدمات: إنشاء المهام وإيقاظها، إيقاظ المهام وفق مهلة نهائية، وتوكيل استدعاءات الحظر إلى خيوط خارج النواة. أحداث الاكتمال تُغذَّى من قِبل مُحرِّك المُستدعي، لذا تستطيع النواة ذاتها أن تعمل على مُحرِّكات منصة حقيقية كما تعمل على خلفية اختبار حتمي في الذاكرة البحتة.

## الميزات الأساسية

- عدّ مرجعي متحيّز: رأس المهمة (٥٦ بايت) يستخدم عدّادًا عاديًا على الخيط المالك، ولا يسلك العدّاد البعيد إلّا الموقظون المنسوخون بين النوى. الإيقاظ المحلي والنسخ والإفراج جميعها عمليات قراءة وكتابة عادية.
- المهام لا تحمل مراجع: المهام المنشأة عبر سياق النواة تسجّل فقط الخيط المالك ورقم السياق، فتوفّر عملية عدّ مرجعي واحدة عند الإنشاء وأخرى عند الإفراج؛ وصندوق الاستقبال يستطلع برقم المعرّف فقط عند عودة التذكرة.
- طابور جاهزية بلا تخصيص: حلقة ثابتة (٢ ك.ب) تقيم في ذاكرة L1، إضافةً إلى خانة الإيقاظ الأخير وقائمة فائض باقتراميّة تعيد استخدام حقول رأس المهمة؛ وبعد انقضاء الذروة يعود الطابور إلى حجمه الثابت.
- جدولة بوقت ثابت: دوّار زمني بأربعة مستويات بخريطة بتّية من ٦٤ خانة يشغل ٤ ك.ب إجمالًا؛ تُحسَب المهلة التالية في خطوة واحدة عبر تدوير الخريطة وعدّ الأصفار الذيلية، وتُتجاوز الخانات الفارغة جميعًا.
- استرجاع ذاكرة الخمول: خطاف استرجاع (١ هرتز) يتقدّم مع الدورة؛ يمكن لجدول الخانات أو مسابيح العتاد أو المُحرِّك أن يستعمله لإرجاع الذاكرة الفيزيائية الخاملة دون مهمة مؤقّتة مخصّصة.
- مجمّع حظر كسول: أول مهمة حظر تُنشئ خيوط العمل؛ بعد انقضاء مهلة الخمول تنسحب الخيوط ذاتيًا، والنوى التي لا تستعمل القدرة الحظرية لا تُبقي خيوطًا زائدة.
- إيقاف منظّم: يوصّل المنفّذ أولًا الإيقاظ الجذري، ثم يلغي المهام النشطة، يفرّغ الدوّار الزمني، يجمع خيوط العمل، وأخيرًا يُفرج عن المُحرِّك؛ الإيقاظ المتأخر لا يُصبّ إلّا إشارة أُوصدت مسبقًا.

## توزيع الملفات

| الملف                   | المحتوى                                                                |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | نظرة عامّة على الحزمة وتصدير الواجهات العامة.                          |
| `src/task.rs`           | رأس المهمة، العدّ المرجعي المتحيّز، آلة الحالات ومقبض المهمة الخام.    |
| `src/waker.rs`          | جدول إيقاظ بمسارين، موقظ مُستعار، وصندوق استقبال التذاكر بين النوى.    |
| `src/queue.rs`          | حلقة الجاهزية، قائمة الفائض، الميزانية التعاونية وسياق النواة.         |
| `src/timer.rs`          | الدوّار الزمني، عمليات النوم والتهجير، التوقيت الدوري وخطاف الاسترجاع. |
| `src/blocking.rs`       | مجمّع خيوط الحظر: إنشاء عند الطلب، انسحاب عند الخمول.                  |
| `src/exec.rs`           | دورة المنفّذ، ساعة النظام وتسلسل الإيقاف.                              |
| `src/join.rs`           | مقبض ربط المهمة وامتدادات النتيجة.                                     |
| `src/error.rs`          | أسباب فشل المهمة.                                                      |
| `examples/exec_loop.rs` | عرض كامل: إنشاء مهام، تفريط، توقيت، حظر وتنظيف عند الإيقاف.            |

## الاستخدام والواجهة

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

العرض الكامل في `examples/exec_loop.rs`، يعمل على خلفية اختبار حتمي.

## الواجهة

### المنفّذ

`Executor<D, C = SystemClock>` يربط سياق نواة بمُحرِّك واحد.

- `new`، `with_driver_clock`، `with_clock`: إنشاء بساعة النظام، بساعة المُحرِّك الخاصة، أو بأي ساعة.
- `driver`، `ctx`، `local_wake`، `enter`: استرجاع المُحرِّك، سياق النواة، مقبض الإيقاظ الدوري، أو الدخول إلى السياق.
- `spawn`، `spawn_blocking`، `set_blocking_cfg`: إنشاء مهمة، تقديم دالة مغلقة للحظر، أو ضبط تكوين المجمّع قبل إنشائه.
- `register_reclaim`، `unregister_reclaim`: إضافة أو إزالة خطاف استرجاع (١ هرتز).
- `block_on` : تُشغِّل future الجذر. في كل دورة، تُفرَّغ أولًا تذاكر بين النوى، وتُقدَّم عجلة الوقت وإيقاع الاسترجاع، ثم تنفَّذ دورة ميزانية تعاونية واحدة؛ والمسار السريع للنواة المفردة يدخل الدورة التالية مباشرةً ما دام في الطابور المحلّي أو التذاكر المعلَّقة أو استيقاظ الجذر عملٌ متبقٍّ، ولا ينتظر إلّا إذا كانت الثلاثة فارغةً جميعًا. عند غياب مؤقّت مجدول وكان `has_dirty_reclaim()` لدى المُشغِّل كاذبًا، يُمرَّر `None` لانتظارٍ لا نهائيّ، وإلّا يُنتظر ضمن حدٍّ محسوبٍ على أقرب موعد نهائيّ. فحص فراغ الطابور المحلّي يقرأ عدّاد الطول فقط دون مسح حلقة الجاهزية. إعادة الدخول ضمن future تُشغِّله هو نفسه تُسبِّب خطأً فوريًا.
- ينفّذ `Clock` و`LocalSpawn`؛ التدمير يوصّل الإشارات بالترتيب الثابت، يلغي المهام، يجمع خيوط العمل ويُفرج عن المُحرِّك.

`SystemClock` يأخذ `Instant` نقطة صفر، وقراءاته نانوثوانٍ أحادية الاتجاه مستثناةً من وقت سبات النظام.

### سياق النواة والمهام

`CoreContext` يحتضن طابور الجاهزية، جدول المهام النشطة، الدوّار الزمني، صندوق استقبال التذاكر بين النوى، ومجمّع الحظر.

- `new`، `with_now_ns`: إنشاء من الصفر أو من قراءة محدّدة.
- `enter`: الدخول إلى السياق حتى تدمير الحارس؛ `spawn` إنشاء مهمة.
- `drive_budget`، `drive_until_idle`، `drain_remote`: تنفيذ جولة ميزانية تعاونية، أو تشغيل حتى الخمول، أو معالجة التذاكر البعيدة فقط.
- `advance_time`، `now_ns`، `next_deadline_ns`، `next_wakeup_ns`، `set_clock_anchor`: تقدّم الجدول الزمني واستعلامه.
- `register_reclaim`، `unregister_reclaim`، `set_remote_wake`، `set_blocking_cfg`، `spawn_blocking`، `blocking_worker_cnt`، `has_blocking_pool`، `has_active`، `ready`، `wake_sink`، `shutdown_active`.

`ReadyQueue` طابور جاهزية بلا تخصيص يوفّر `push_fifo`، `push_lifo`، `pop_fifo`، `pop`، `clear` واستعلام الطول؛ `drive_budget` يُرجع `DriveStat { polled, has_more }`. الشكل الثابت يوصفه الثوابت `L1_RING_CAP` و`LIFO_STREAK_MAX` و`COOP_BUDGET`.

`spawn_local` و`try_spawn_local` تنشئان مهمة في السياق المُدخل حاليًا، و`yield_now` يُفوِّت مرةً ويُعيد الترتيب إلى طرف FIFO. `RawTask` و`LocalWakeHandle` يوفران الجدولة والإلغاء والإيقاظ والربط على مستوى المهمة؛ `TaskSched` عقد المُجدوِل الذي تحمله المهمة، و`TaskHdr` رأس مهمة ثابت (٥٦ بايت)، و`current_owner_id` يُرجع رقم مالك الخيط الحالي.

`JoinHandle<T>` ينفّذ `Future<Output = io::Result<T>>` ويوفّر `is_finished`، `cancel`، `detach` و`abort`. `JoinResultExt` يوفّر على النتيجة `exec_error`، `is_cancelled`، `is_panicked` و`unwrap_or_cancel` ليتسنى تمييز الإلغاء عن الهلع.

### التوقيت

`TimerWheel` دوّار زمني بأربعة مستويات خريطة بتّية؛ `new`، `arm`، `disarm`، `advance_into`، `clear`، `next_expiration`، `next_deadline_ns` تغطي التثبيت والإزالة والتقدّم والاستعلام؛ و`TOTAL_SLOT` و`WHEEL_SPAN` و`NS_PER_TICK` تصف سلّمه الثابت.

`sleep` و`sleep_until` تُرجعان `Sleep` مضمَّنًا `TimerNode` دون تخصيص ذاكرة؛ `timeout` و`timeout_at` تُرجعان `Timeout<F>` ويُبلَّغ عن `Elapsed` عند التهجير؛ `interval` يُرجع `Interval` و`tick` يتقدّم دوريًا ويتخطّى الدورات المتراكمة. `Deadline` يقبل `Instant` أو قراءة بالنانوثواني.

`register_reclaim`، `try_register_reclaim` و`unregister_reclaim` تدير خطاف استرجاع (١ هرتز) داخل السياق، ودورته `RECLAIM_INTERVAL_NS`؛ `TimerStat { fired, reclaimed }` يُبلِّغ عن عدد العقد المُنبَّهة والخطّافات المنفَّذة في تقدّم واحد.

### مجمّع الحظر

`BlockingPool` يُنشئ أول خيط عمل عند أول `spawn`؛ الخيوط التي تتجاوز `idle_timeout` تنسحب ذاتيًا.

- `new`، `with_wake`: إنشاء بدون أو مع مصدر إيقاظ دوري.
- `spawn`: تقديم دالة مغلقة وإرجاع `BlockingHandle<R>`.
- `worker_cnt`، `idle_cnt`، `pending_cnt`، `shutdown`: مراقبة العدّادات أو إيقاف المجمّع.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: حدّ افتراضي `DEFAULT_MAX_THREAD`، خمول افتراضي `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` ينفّذ `Future<Output = io::Result<R>>` ويوفّر `is_finished`، `cancel` و`abort`؛ إسقاط المقبض يعني إلغاء المهمة.
- `spawn_blocking` و`try_spawn_blocking`: تقديم دالة مغلقة إلى السياق المُدخل حاليًا.

### الإيقاظ بين النوى والأخطاء

`WakeDrainQueue` صندوق استقبال التذاكر على جانب الخيط المالك؛ `set_remote_wake` يُثبّت مصدر إيقاظ دوري؛ `WakeReturn` مقبض المُنتِج المُسلَّم للخيط البعيد؛ `WakerRef` موقظ مُستعار لا يزيد العدّاد.

صندوق الاستقبال لكل سياق نواة يُسجَّل في السجل المُجزَّأ برقم الخيط المالك ورقم السياق، ولا يُستطلع مقبض المُنتِج برقمه إلّا عند عودة التذكرة. يُلغى التسجيل فقط عند إغلاق الصندوق، والتذاكر المتأخرة يُفرج عنها المُرسِل في مكانها.

`ExecError` يميّز بين إلغاء المهمة، هلع المهمة، غياب المنفّذ، وإيقاف المنفّذ، ويمكن تحويله إلى `std::io::Error`.
