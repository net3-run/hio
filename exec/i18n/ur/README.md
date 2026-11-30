[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio کی سنگل کور شیڈولنگ کورنل۔ ایک آپریٹنگ سسٹم تھریڈ ایک ایکسیوٹیشن کور پر مکمل قبضہ رکھتا ہے؛ ٹاسک، ریڈیو کویو، ٹائم وہیل اور بلاکنگ پول سب اسی تھریڈ کی ملکیت میں ہیں۔ شیڈولنگ کی ہاٹ پیتھ پر نہ لاک لگتے ہیں اور نہ اٹامک انسٹرکشنز چلتی ہیں۔

یہ اوپری تہوں کو تین چیزیں فراہم کرتا ہے: ٹاسک تخلیق کرنا اور جگانا، ڈیڈ لائن کے مطابق ٹاسک جگانا، اور بلاکنگ کالز کو کور سے باہر تھریڈز سپرد کرنا۔ مکمل ہونے کے ایونٹس کالنگ پارٹی کے ڈرائیور سے پہنچتے ہیں، اس لیے وہی کورنل حقیقی پلیٹ فارم ڈرائیورز پر بھی چل سکتا ہے اور خالص میموری پر مبنی ڈٹرم니스ٹک ٹیسٹ بیک اینڈ پر بھی۔

## بنیادی خصوصیات

- بائیسڈ ریفرنس کائونٹنگ: 56 بائٹ کا ٹاسک ہیڈر مالک تھریڈ میں عام کائونٹ استعمال کرتا ہے، صرف کراس کور کلونڈ ویکرز ہی ریموٹ کائونٹ پر چلتے ہیں؛ مقامی ویک، کلون اور فری—all عام ریڈز اور رائٹس ہیں۔
- ٹاسک ریفرنس نہیں رکھتے: کور کنٹیکسٹ کے ذریعے تخلیق شدہ ٹاسک صرف اپنے مالک تھریڈ اور کنٹیکسٹ نمبر ریکارڈ کرتے ہیں؛ تخلیق اور آزادی دونوں میں ایک ریفرنس کائونٹ کم ہو جاتا ہے؛ ان باکس صرف اوقات ٹکٹ کی واپسی پر نمبر کے ذریعے تلاش کرتا ہے۔
- سیفر الوکیشن ریڈیو کویو: 2 KB کا فکسڈ رِنگ L1 کیش میں مستقل رہتا ہے، ساتھ ایک حالیہ ویک اسلوٹ اور ایک انٹروسیو اوورفلو لنکڈ لسٹ ہے جو ٹاسک ہیڈر کے فیلڈز کو دوبارہ استعمال کرتی ہے؛ فلیوڈ کے ریخت ہونے کے بعد کویو اپنی فکسڈ جگہ پر واپس آ جاتا ہے۔
- مستقل وقت ٹائمنگ：چار درجوں کی 64-اسلوٹ بٹ مپ ٹائم وہیل مجموعہ 4 KB جگہ رکھتی ہے، اگلے ڈیڈ لائن کو بٹ مپ روٹیشن اور ٹریلنگ زیرو کائونٹ سے ایک ہی مرحلے میں نکالا جاتا ہے، خالی اسلوٹس ساری چھوڑ دی جاتی ہیں۔
- غیر مستعمل میموری کی واپسی: 1 Hz ری کلیم ہُک لوپ کے ساتھ آگے بڑھتا ہے؛ اسلو ٹیبلز، بفر پولز یا ڈرائیورز اس ذریعے غیر مستعمل فزیکل میموری واپس کر سکتے ہیں، کسی مخصوص ٹائمر ٹاسک کی ضرورت نہیں۔
- لیژی اسٹارٹ بلاکنگ پول: پہلا بلاکنگ ٹاسک ہی ورکر تھریڈز تخلیق کرتا ہے؛ آئیڈل ٹائم آؤٹ کے بعد تھریڈز خود بخود نکل جاتے ہیں، بلاکنگ صلاحیت استعمال نہ کرنے والے کورز پر کوئی تھریڈ باقی نہیں رہتا۔
- ترتیب وار بندش: ایکسیوٹر پہلے روٹ ویکر بند کرتا ہے، پھر فعال ٹاسکس کیلگول کر دیتا ہے، ٹائم وہیل خالی کرتا ہے، ورکر تھریڈز کو join کرتا ہے، اور آخر میں ڈرائیور آزاد کرتا ہے؛ تاخیر سے آنے والی ویکس صرف پہلے سے بند شدہ سگنل پر لگتی ہیں۔

## فائل کی ترتیب

| فائل                    | مواد                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | پیکیج کے سطح کا خلاصہ اور عوامی انٹرفیس کے ایکسپورٹ۔                  |
| `src/task.rs`           | ٹاسک ہیڈر، بائیسڈ ریفرنس کائونٹنگ، اسٹیٹ مشین اور رِو ٹاسک ہینڈل۔     |
| `src/waker.rs`          | دوہری پیتھ ویک ٹیبل، بورُود ویکر اور کراس کور ٹکٹ ان باکس۔            |
| `src/queue.rs`          | ریڈیو رِنگ، اوورفلو لنکڈ لسٹ، کوشیرئسٹیو بجٹ اور کور کنٹیکسٹ۔         |
| `src/timer.rs`          | ٹائم وہیل، سلپ اور ٹائم آؤٹ پرائمیٹوز، پیریڈک ٹائمنگ اور ری کلیم ہُک۔ |
| `src/blocking.rs`       | ضرورت پر تخلیق، آئیڈل پر نکل جانے والا بلاکنگ تھریڈ پول۔              |
| `src/exec.rs`           | ایکسیوٹر لوپ، سسٹم کلک اور بندش کی ترتیب۔                             |
| `src/join.rs`           | ٹاسک join ہینڈل اور نتیجے کے extensions۔                              |
| `src/error.rs`          | ٹاسک کی ناکامی کے اسباب۔                                              |
| `examples/exec_loop.rs` | مکمل مظاہرہ: ٹاسک تخلیق، yield، ٹائمنگ، بلاکنگ اور بندش پر صفائی۔     |

## استعمال اور انٹرفیس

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

مکمل مظاہرہ `examples/exec_loop.rs` میں دیکھیں، یہ ڈٹرم니스ٹک ٹیسٹ بیک اینڈ پر چلتا ہے۔

## انٹرفیس

### ایکسیوٹر

`Executor<D, C = SystemClock>` ایک کور کنٹیکسٹ کو ایک ڈرائیور سے جوڑتا ہے۔

- `new`، `with_driver_clock`، `with_clock`: ترتیباً سسٹم کلک، ڈرائیور کا اپنا کلک یا کسی بھی کلک سے کنسٹرکٹ کرتے ہیں۔
- `driver`، `ctx`، `local_wake`، `enter`: ڈرائیور، کور کنٹیکسٹ، لوپ ویک ہینڈل حاصل کریں، یا کنٹیکسٹ میں داخل ہوں۔
- `spawn`، `spawn_blocking`، `set_blocking_cfg`: ٹاسک تخلیق کریں، بلاکنگ کلسور سپرد کریں، یا پول کی تخلیق سے پہلے اس کی سیٹنگ مقرر کریں۔
- `register_reclaim`، `unregister_reclaim`: 1 Hz ری کلیم ہُک شامل کریں یا ہٹائیں۔
- `block_on` : روٹ فیوچر کو ڈرائیو کرنا۔ ہر راؤنڈ میں پہلے کراس کور ٹکٹس صاف کیے جاتے ہیں، ٹائم وہیل اور ریکلیم بیٹ کو آگے بڑھایا جاتا ہے، اور ایک راؤنڈ کا تعاونی بجٹ سرانجام دیا جاتا ہے؛ سنگل کور فاسٹ پیٹھ میں اگر لوکل کویو، زیر التواء ٹکٹس یا روٹ ویکیو اپ میں ابھی بھی کام موجود ہو تو سیدھا اگلے راؤنڈ میں داخل ہو جاتا ہے، صرف جب تینوں خالی ہوں تو انتظار کیا جاتا ہے۔ کوئی ٹائمر نہ ہو اور ڈرائیور کا `has_dirty_reclaim()` جھوٹا ہو تو `None` گزار کر لامحدود بلاک کیا جاتا ہے، ورنہ قریب ترین ڈیڈ لائن کے مطابق محدود انتظار کیا جاتا ہے۔ لوکل خالی کویو کی جانچ صرف لمبائی کا شمار پڑھتی ہے، ریڈی رِنگ اسکرین نہیں کی جاتی۔ اپنے ہی ڈرائیو کردہ فیوچر کے اندر دوبارہ داخل ہونے پر براہِ راست ایرر ہو جاتا ہے۔
- `Clock` اور `LocalSpawn` کی ترسیل؛ ڈسٹرکٹیکر مقررہ ترتیب میں سگنل بند کرتا ہے، ٹاسکس کیلگول کرتا ہے، ورکر تھریڈز join کرتا ہے اور ڈرائیور آزاد کرتا ہے۔

`SystemClock` کی اصل `Instant` ہے، قراءات monotonic نانوسینکنڈز میں ہیں اور سسٹم کی slumber کا وقت نکال دیا جاتا ہے۔

### کور کنٹیکسٹ اور ٹاسکس

`CoreContext` میں ریڈیو کویو، فعال ٹاسکس کا جدول، ٹائم وہیل، کراس کور ٹکٹ ان باکس اور بلاکنگ پول رکھتے ہیں۔

- `new`، `with_now_ns`: صفر سے یا دی گئی قراءت سے تخلیق کریں۔
- `enter`: کنٹیکسٹ میں داخل ہوں جب تک guard کی ڈسٹرکٹیکشن نہ ہو؛ `spawn` سے ٹاسک تخلیق کریں۔
- `drive_budget`، `drive_until_idle`، `drain_remote`: ایک راؤنڈ کوشیرئسٹیو بجٹ چلائیں، آئیڈل ہونے تک چلائیں، یا صرف ریموٹ ٹکٹس پروسیس کریں۔
- `advance_time`、`now_ns`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`：ٹائم لائن کو آگے بڑھائیں اور پوچھیں۔
- `register_reclaim`、`unregister_reclaim`、`set_remote_wake`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool`、`has_active`、`ready`、`wake_sink`、`shutdown_active`۔

`ReadyQueue` صفر الوکیشن ریڈیو کویو ہے، جس میں `push_fifo`、`push_lifo`、`pop_fifo`、`pop`、`clear` اور لمبائی کی دریافت موجود ہے؛ `drive_budget` `DriveStat { polled, has_more }` واپس کرتا ہے۔ فکسڈ شکل کنسٹنٹس `L1_RING_CAP`、`LIFO_STREAK_MAX` اور `COOP_BUDGET` سے بیان ہوتی ہے۔

`spawn_local` اور `try_spawn_local` موجودہ داخل شدہ کنٹیکسٹ میں ٹاسک تخلیق کرتے ہیں، `yield_now` ایک بار yield کر کے ری شیڈولنگ FIFO سر کو سپرد کرتا ہے۔ `RawTask` اور `LocalWakeHandle` ٹاسک سطح پر شیڈولنگ、کیلگول、ویک اور join فراہم کرتے ہیں؛ `TaskSched` ٹاسک سے وابستہ شیڈولر کا معاہدہ ہے، `TaskHdr` فکسڈ 56 بائٹ کا ٹاسک ہیڈر ہے، `current_owner_id` موجودہ تھریڈ کا مالک نمبر واپس کرتا ہے۔

`JoinHandle<T>` `Future<Output = io::Result<T>>` کی ترسیل کرتا ہے، `is_finished`、`cancel`、`detach` اور `abort` فراہم کرتا ہے۔ `JoinResultExt` نتیجے پر `exec_error`、`is_cancelled`、`is_panicked` اور `unwrap_or_cancel` فراہم کرتا ہے، تاکہ کیلگول اور پنک کو الگ الگ ہاتھ سے سنبھالا جا سکے۔

### ٹائمنگ

`TimerWheel` چار درجوں کی بٹ مپ ٹائم وہیل ہے، `new`、`arm`、`disarm`、`advance_into`、`clear`、`next_expiration`、`next_deadline_ns` مہارت、منسوخ、پروگریشن اور دریافت پر محیط ہیں؛ `TOTAL_SLOT`،`WHEEL_SPAN` اور `NS_PER_TICK` اس کی فکسڈ اسکیل بیان کرتے ہیں۔

`sleep` اور `sleep_until` اندر شامل `TimerNode` والے `Sleep` واپس کرتے ہیں، کوئی میموری الوکیشن نہیں ہوتی؛ `timeout` اور `timeout_at` `Timeout<F>` واپس کرتے ہیں، ٹائم آؤٹ پر `Elapsed` رپورٹ ہوتا ہے؛ `interval` `Interval` واپس کرتا ہے، `tick` پیریڈ کے مطابق آگے بڑھتا ہے اور جمع شدہ بیٹس چھوڑ دیتا ہے۔ `Deadline` `Instant` یا نانوسیکنڈ قراءت قبول کرتا ہے۔

`register_reclaim`،`try_register_reclaim` اور `unregister_reclaim` کنٹیکسٹ میں داخل شدہ 1 Hz ری کلیم ہُکس کا انتظام کرتے ہیں، پیریڈ `RECLAIM_INTERVAL_NS` ہے؛ `TimerStat { fired, reclaimed }` ایک پروگریشن میں فائر ہوئے نوائز اور چلے ہُکس کی تعداد رپورٹ کرتا ہے۔

### بلاکنگ پول

`BlockingPool` پہلی `spawn` پر ہی پہلا ورکر تھریڈ تخلیق کرتا ہے؛ `idle_timeout` سے زیادہ آئیڈل رہنے والا تھریڈ خود بخود نکل جاتا ہے۔

- `new`،`with_wake`：لوپ ویک سورس کے بغیر یا اس کے ساتھ تخلیق کریں۔
- `spawn`：کلسور سپرد کریں اور `BlockingHandle<R>` واپس لیں۔
- `worker_cnt`،`idle_cnt`،`pending_cnt`،`shutdown`：کائونٹس دیکھیں یا پول بند کریں۔
- `BlockingCfg { max_thread, idle_timeout, stack_size }`：طے شدہ حد `DEFAULT_MAX_THREAD`، طے شدہ آئیڈل `DEFAULT_IDLE_TIMEOUT`۔
- `BlockingHandle` `Future<Output = io::Result<R>>` کی ترسیل کرتا ہے، `is_finished`،`cancel` اور `abort` فراہم کرتا ہے، ہینڈل خارج کر دینے پر ٹاسک کیلگول ہو جاتا ہے۔
- `spawn_blocking` اور `try_spawn_blocking`: موجودہ داخل شدہ کنٹیکسٹ میں کلسور سپرد کریں۔

### کراس کور ویک اور ارجر

`WakeDrainQueue` مالک تھریڈ کی طرف کا ٹکٹ ان باکس ہے، `set_remote_wake` لوپ ویک سورس نصب کرتا ہے؛ `WakeReturn` ریموٹ تھریڈ کو سپرد کیا جانے والا پروڈیوسر ہینڈل ہے؛ `WakerRef` ایک بورُود ویکر ہے جو کائونٹ میں اضافہ نہیں کرتا۔

ہر کور کنٹیکسٹ کا ان باکس مالک تھریڈ اور کنٹیکسٹ نمبر سے شیئڈ رجزسٹری میں رجسٹرڈ ہوتا ہے، ٹیکٹ واپس آنے پر ہی نمبر سے پروڈیوسر ہینڈل لیا جاتا ہے۔ ان باکس بند ہونے پر ہی ڈی رجسٹریشن ہوتی ہے، تاخیر سے آنے والی ٹکٹس بھیجنے والے طرف مقامی طور پر آزاد کر دی جاتی ہیں۔

`ExecError` ٹاسک کیلگول، ٹاسک پنک، ایکسیوٹر کا نہ ہونا اور ایکسیوٹر کا بند ہونا میں فرق کرتا ہے، اور `std::io::Error` میں تبدیل کیا جا سکتا ہے۔
