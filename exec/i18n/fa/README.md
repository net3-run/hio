[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

هستهٔ راه‌بر تک‌هسته‌ای hio. یک نخ سیستم‌عامل به‌طور انحصاری یک هستهٔ اجرایی را در اختیار دارد؛ وظایف، صف آماده، چرخهٔ زمان‌سنج و انبار مسدودی همگی متعلق به همان نخ هستند. مسیر داغ راه‌بری بدون قفل است و هیچ دستور اتمیکی صادر نمی‌کند.

سه چیز را به لایهٔ بالا ارائه می‌دهد: ایجاد و بیدار کردن وظایف، بیدار کردن وظایف بر اساس مهلت، و سپردن فراخوانی‌های مسدود به نخ‌های بیرون‌هسته. رویدادهای اتمام توسط درایور فراخواننده ارسال می‌شوند، بنابراین همین هسته هم می‌تواند بر درایورهای پلتفرم واقعی اجرا شود و هم بر پس‌زمینهٔ تست قطعیِ حافظه‌محور.

## ویژگی‌های بنیادین

- شمارش ارجاع سو‌گرفته: سرِ ۵۶ بایتیِ وظیفه در نخ مالک از شمارندهٔ معمولی بهره می‌برد؛ تنها بیدارکننده‌های کلون‌شدهٔ بین‌هسته‌ای شمارش راه‌بر را طی می‌کنند و بیدار کردن، کلون و آزادسازیِ محلی همگی خواندن/نویسندگی ساده‌اند.
- وظایف ارجاع نگه نمی‌دارند: وظایفِ از میان بافت هسته ایجادشده تنها نخ مالک و شمارهٔ بافت را ثبت می‌کنند، به‌طوری‌که در ایجاد و آزادسازی هر بار یک شمارش ارجاع کمتر می‌شود؛ صندوق ورودی تنها هنگام بازگشت برگه بر اساس شماره جستجو می‌شود.
- صف آمادهٔ بدون تخصیص: حلقهٔ ثابت ۲ کیلوبایتی همواره در حافظهٔ کش L1 ساکن است؛ علاوه بر آن یک اسلات بیداریِ اخیر و یک فهرست زنجیره‌ایِ سرریزِ تداخلی که فیلدهای سر وظیفه را باز استفاده می‌کند وجود دارد؛ پس از فروکش‌کردن پیک، صف به ظرفیت ثابت برمی‌گردد.
- زمان‌سنجی با زمان ثابت: چرخهٔ زمان‌سنجِ چهارسطحی با نقشهٔ بیتی ۶۴ اسلوتی در مجموع ۴ کیلوبایت را اشغال می‌کند؛ مهلت بعدی یک‌باره با چرخش نقشهٔ بیتی و شمارش صفرهای انتهایی محاسبه می‌شود و اسلات‌های خالی همگی رد می‌شوند.
- بازیابی حافظهٔ بیکار: قلاب بازیابی ۱ هرتز با پیشروی حلقه جابه‌جا می‌شود؛ جداول اسلات، انبار بافر یا درایور می‌توانند به این طریق حافظهٔ فیزیکی بیکار را بازگردانند، بدون نیاز به وظیفهٔ زمان‌سنجی اختصاصی.
- انبار مسدود با راه‌اندازی تنبل: نخ‌های کاری تنها با اولین وظیفهٔ مسدود ساخته می‌شوند؛ پس از اتمام مهلت بیکاری، نخ‌ها خودبه‌خود خارج می‌شوند و هسته‌هایی که از قابلیت مسدودی استفاده نکرده‌اند هیچ نخ باقی نمی‌گذارند.
- بستن مرتب: مجری نخست بیدارکنندهٔ ریشه را می‌بندد، سپس وظایف فعال را لغو، چرخهٔ زمان‌سنج را خالی، نخ‌های کاری را همگرا و در پایان درایور را آزاد می‌کند؛ بیداری‌های دیررس تنها با سیگنالِ بسته‌شده برخورد می‌کنند.

## چیدمان فایل‌ها

| فایل                    | محتوا                                                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | نمایهٔ سطح بسته و خروجی‌دهی رابط‌های عمومی.                                         |
| `src/task.rs`           | سر وظیفه، شمارش ارجاع سو‌گرفته، ماشین حالت و دستگیرهٔ خام وظیفه.                    |
| `src/waker.rs`          | جدول بیداری دوگانه، بیدارکنندهٔ امانتی و صندوق ورودی برگه‌های بین‌هسته.             |
| `src/queue.rs`          | حلقهٔ آماده، فهرست زنجیره‌ای سرریز، بودجهٔ همکاری‌محور و بافت هسته.                 |
| `src/timer.rs`          | چرخهٔ زمان‌سنج، پرایمیتیوهای خواب و مهلت‌فرسودگی، زمان‌سنجی دوره‌ای و قلاب بازیابی. |
| `src/blocking.rs`       | انبار نخ‌های مسدود: ساخت بر اساس نیاز و خروج هنگام بیکاری.                          |
| `src/exec.rs`           | حلقهٔ مجری، ساعت سیستم و ترتیب بستن.                                                |
| `src/join.rs`           | دستگیرهٔ اتصال وظیفه و گسترش نتیجه.                                                 |
| `src/error.rs`          | دلایل شکست وظیفه.                                                                   |
| `examples/exec_loop.rs` | نمایش کامل: ایجاد وظیفه، واگذاری، زمان‌سنجی، مسدودسازی و پاک‌سازی هنگام بستن.       |

## کاربرد و رابط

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

نمایش کامل را در `examples/exec_loop.rs` ببینید که بر روی پس‌زمینهٔ تست قطعی اجرا می‌شود.

## رابط

### مجری

`Executor<D, C = SystemClock>` یک بافت هسته را با یک درایور گره می‌زند.

- `new`، `with_driver_clock`، `with_clock`: به‌ترتیب با ساعت سیستم، ساعت خودِ درایور یا ساعت دلخواه ساخت می‌شوند.
- `driver`، `ctx`، `local_wake`، `enter`: درایور، بافت هسته و دستگیرهٔ بیداری حلقه را برمی‌گردانند یا وارد بافت می‌شوند.
- `spawn`، `spawn_blocking`، `set_blocking_cfg`: ایجاد وظیفه، ارسال کپسول مسدودکننده و تنظیم پیکربندی انبار پیش از ساخت آن.
- `register_reclaim`، `unregister_reclaim`: افزودن و حذف قلاب بازیابی ۱ هرتز.
- `block_on` : رهنمایی آیندهٔ ریشه. در هر دور، ابتدا تیکت‌های بین‌هسته‌ای را خالی می‌کند، چرخ زمان و ریتم بازیابی را پیش می‌برد و یک دور بودجهٔ همکاری را اجرا می‌کند؛ مسیر سریع تک‌هسته‌ای، اگر در صف محلی، تیکت‌های در انتظار یا بیدار شدن ریشه هنوز کاری وجود داشته باشد، مستقیماً به دور بعد می‌رود و تنها وقتی هر سه خالی باشند انتظار می‌کشد. در نبود زمان‌سنج و وقتی در رهنما `has_dirty_reclaim()` کاذب است، `None` برای مسدودسازی نامحدود عبور داده می‌شود؛ در غیر این صورت، انتظار محدود بر اساس نزدیک‌ترین مهلت انجام می‌شود. بررسی خالی بودن صف محلی فقط شمارندهٔ طول را می‌خواند و حلقهٔ آماده‌سازی را اسکن نمی‌کند. بازورودی درون آینده‌ای که توسط خودِ رهنما راه‌اندازی می‌شود، مستقیماً خطا می‌دهد.
- `Clock` و `LocalSpawn` را پیاده‌سازی می‌کند؛ تخریب بر اساس ترتیب ثابت سیگنال را می‌بندد، وظایف را لغو، نخ‌های کاری را همگرا و درایور را آزاد می‌کند.

`SystemClock` با مبدا `Instant` خوانش‌ها نانو‌ثانیه‌های منوتون هستند و زمان خواب سیستمی را حذف می‌کنند.

### بافت هسته و وظایف

`CoreContext` صف آماده، جدول وظایف فعال، چرخهٔ زمان‌سنج، صندوق ورودی برگه‌های بین‌هسته و انبار مسدود را در خود نگه می‌دارد.

- `new`، `with_now_ns`: از صفر یا با خوانش معین ساخته می‌شوند.
- `enter`: در بافت قرار می‌گیرد تا تخریب نگهبان؛ `spawn` وظیفه ایجاد می‌کند.
- `drive_budget`، `drive_until_idle`، `drain_remote`: اجرای یک دور بودجهٔ همکاری‌محور، اجرای تا بیکاری، یا تنها پردازش برگه‌های راه‌بر.
- `advance_time`، `now_ns`، `next_deadline_ns`، `next_wakeup_ns`، `set_clock_anchor`: پیشبرد و پرسش از خط زمان.
- `register_reclaim`، `unregister_reclaim`، `set_remote_wake`، `set_blocking_cfg`، `spawn_blocking`، `blocking_worker_cnt`، `has_blocking_pool`، `has_active`، `ready`، `wake_sink`، `shutdown_active`.

`ReadyQueue` صف آمادهٔ بدون تخصیص است و `push_fifo`، `push_lifo`، `pop_fifo`، `pop`، `clear` و پرسش طول را فراهم می‌آورد؛ `drive_budget` مقدار `DriveStat { polled, has_more }` برمی‌گرداند. شکل ثابت توسط ثابت‌های `L1_RING_CAP`، `LIFO_STREAK_MAX` و `COOP_BUDGET` توصیف می‌شود.

`spawn_local` و `try_spawn_local` وظیفه را در بافتِ فعلیِ واردشده ایجاد می‌کنند؛ `yield_now` یک بار واگذاری انجام می‌دهد و بازآرایی را به انتهأ FIFO می‌سپارد. `RawTask` و `LocalWakeHandle` راه‌بری، لغو، بیداری و اتصال در سطح وظیفه را فراهم می‌آورند؛ `TaskSched` قرارداد راه‌برِ همراه با وظیفه است، `TaskHdr` سرِ ثابت ۵۶ بایتیِ وظیفه و `current_owner_id` شمارهٔ مالک نخ فعلی را برمی‌گرداند.

`JoinHandle<T>` واجههٔ `Future<Output = io::Result<T>>` را پیاده‌سازی می‌کند و `is_finished`، `cancel`، `detach` و `abort` را فراهم می‌آورد. `JoinResultExt` بر روی نتیجه `exec_error`، `is_cancelled`، `is_panicked` و `unwrap_or_cancel` را در دسترس قرار می‌دهد تا لغو و panick بتوانند به‌طور جداگانه مدیریت شوند.

### زمان‌سنجی

`TimerWheel` چرخهٔ زمان‌سنجِ چهارسطحیِ نقشه‌بیتی است؛ `new`، `arm`، `disarm`، `advance_into`، `clear`، `next_expiration`، `next_deadline_ns` نصب، لغو، پیشبرد و پرسش را پوشش می‌دهند؛ `TOTAL_SLOT`، `WHEEL_SPAN` و `NS_PER_TICK` تارک ثابت آن را توصیف می‌کنند.

`sleep` و `sleep_until` مقدار `Sleep` را برمی‌گردانند که `TimerNode` درون‌بندی‌شده دارد و هیچ حافظه‌ای تخصیص نمی‌دهد؛ `timeout` و `timeout_at` مقدار `Timeout<F>` برمی‌گردانند و مهلت‌فرسودگی را با `Elapsed` گزارش می‌کنند؛ `interval` مقدار `Interval` برمی‌گرداند و `tick` به‌صورت دوره‌ای پیش می‌رود و ضربان‌های انباشته را رد می‌کند. `Deadline` مقدار `Instant` یا خوانش نانو‌ثانیه را می‌پذیرد.

`register_reclaim`، `try_register_reclaim` و `unregister_reclaim` قلاب‌های بازیابی ۱ هرتزِ وارد بافت را مدیریت می‌کنند و دورهٔ آن‌ها `RECLAIM_INTERVAL_NS` است؛ `TimerStat { fired, reclaimed }` تعداد گره‌های فعال‌شده و قلاب‌های اجراشده در یک دور پیشبرد را گزارش می‌کند.

### انبار مسدود

`BlockingPool` نخستین نخ کاری را تنها هنگام اولین `spawn` می‌سازد و نخ‌هایی که بیکاری‌شان بیش از `idle_timeout` باشد خودبه‌خود خارج می‌شوند.

- `new`، `with_wake`: بدون یا با منبع بیداری حلقه ساخته می‌شوند.
- `spawn`: کپسول را ارسال و `BlockingHandle<R>` برمی‌گرداند.
- `worker_cnt`، `idle_cnt`، `pending_cnt`، `shutdown`: مشاهدهٔ شمارنده‌ها یا بستن انبار.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: سقف پیش‌فرض `DEFAULT_MAX_THREAD` و بیکاری پیش‌فرض `DEFAULT_IDLE_TIMEOUT` است.
- `BlockingHandle` واجههٔ `Future<Output = io::Result<R>>` را پیاده‌سازی می‌کند و `is_finished`، `cancel` و `abort` را فراهم می‌آورد؛ رها کردن دستگیره به معنای لغو وظیفه است.
- `spawn_blocking` و `try_spawn_blocking`: کپسول را در بافتِ فعلیِ واردشده ارسال می‌کنند.

### بیداری بین‌هسته‌ای و خطاها

`WakeDrainQueue` صندوق ورودی برگه‌ها در سمت نخ مالک است؛ `set_remote_wake` منبع بیداری حلقه را نصب می‌کند؛ `WakeReturn` دستگیرهٔ تولیدکننده‌ای است که به نخ راه‌بر واگذار می‌شود؛ `WakerRef` بیدارکنندهٔ امانتی است که شمارش را افزایش نمی‌دهد.

صندوق ورودی هر بافت هسته با نخ مالک و شمارهٔ بافت در ثبتِ قطعه‌بندی‌شده ثبت می‌شود؛ وظیفه تنها هنگام بازگشت برگه دستگیرهٔ تولیدکننده را بر اساس شماره دریافت می‌کند. لغو ثبت تنها هنگام بستن صندوق انجام می‌شود و برگه‌های دیررس توسط فرستنده در همان‌جا آزاد می‌شوند.

`ExecError` میان لغو وظیفه، panick وظیفه، فقدان مجری و بسته‌بودن مجری تمایز قائل می‌شود و قابل تبدیل به `std::io::Error` است.
