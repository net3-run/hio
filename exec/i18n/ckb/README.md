[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

کەرنێلی ڕێکخستنی تاک-کۆری hio. یەک هێڵی سیستەم بە تایبەتی یەک کۆری جێبەجێکردن دەگرێتەوە؛ ئەرکەکان، هێڵکاریدا ئامادە، چەرخی کات و هەڕەمەی ڕێگرتوو هەموویان خاوەنی ئەو هێڵەن؛ ڕێگای گەرمی ڕێکخستن قوڕاب نییە و هیچ فەرمانی ئاتۆمیی ڕادەنێت.

سێ شت بۆ چینەکانی سەربوور دەخایەنێتەوە: دروستکردن و ڕاکێشانی ئەرکەکان، ڕاکێشانی ئەرکەکان بە کاتی کۆتایی، و گەڕاندنی پێڵاوی ڕێگرتوو بۆ هێڵەکانی دەرەوەی کۆر. ڕووداوەکانی تەواوبوون لە لایەنی دەرهێنەری بانکییەوە دەگەڕێنەوە، بۆیە هەمان کەرنێل توانێت سەر دەرهێنەری ڕاستەقینەی پلاتفۆرم و هەروەها سەر بەنچماکی تاقیکردنەوەی دیاریکراوی تەنها-بێژینگ بکاربهێنرێت.

## تایبەتمەندیی سەرەکی

- ژماردنی ئاماژەی لایەنگو: سەرەوەی 56 بایتی ئەرک لەسەر هێڵی خاوەن ژمارەی ئاسایی بەکار دەهێنێت؛ تەنها ڕاکێشەری تەواوکراوی بەناوی کۆرە کە ژمارەی دوورە بەکار دەهێنێت. ڕاکێشانی ناوخۆیی، تەواوکردن و ڕەوانەکردن هەموو خوێندنەوە و نووسینی ئاساییەن.
- ئەرکەکان ئاماژە دەنگەگرن: ئەرکەکان کە لە ڕێگای دۆخی کۆرەوە دروست دەکرێن تەنها هێڵی خاوەن و ژمارەی دۆخ تۆمار دەکەن؛ دروستکردن و ڕەوانەکردن هەر یەک جار لە ژماردنی ئاماژە کەمتر دەکەن؛ باکسی وەرگرتو تەنیا کاتێک تیکێتەکان دەگەڕێنەوە بە ژمارە دەدۆزێنەوە.
- هێڵکاریدا ئامادەی بەبێ-دەستکاری: خۆلای ستیخی 2 KB هەمیشە لە بۆخۆری L1 دەمێنێتەوە، هەروەها یەک خانەی ڕاکێشانی دوایین و زنجیرەیەکی زێڕدانی درەنگ-هەڵگرتوو کە لە فەلەگەری سەرەوەی ئەرک ڕادەگەڕێتەوە؛ دوای کەمی زەری، هێڵکاریدا گەڕانەوە بۆ شوڵی ستیخی.
- ڕێکخستنی کاتی ستیخ: چەرخی کاتی چوار-پەنگەی 64-خانەی بیتمپیک هەموو 4 KB دەگرێتەوە؛ دڵی کۆتایی داهاتوو بە سووڕانی بیتمپیک و ژماردنی سفری دوایین لە یەک جاردا دەدۆزێتەوە؛ خانە بەتاڵەکان هەموو ڕادەکرێن.
- گەڕاندنەوەی بێژینگی بەتاڵ: پێچی گەڕاندنەوەی 1 Hz لەگەڵ لووپ دەبێت؛ خشتەی خانەکان، هەڕەمەی بۆخۆر یان دەرهێنەر توانن بەم ڕێگە بێژینگی فیزیکیی بەتاڵ بنێنەوە، بەبێ ئەرکی دیاریکراوی کات.
- هەلگرتنی بەتاڵی هەڕەمەی ڕێگرتوو: تەنها ئەرکی ڕێگرتووی یەکەم هێڵی کار دروست دەکات؛ دوای دەرپەڕینی کاتی بەتاڵی، هێڵ بە خۆی ڕەوانە دەبێتەوە؛ کۆرەکانی کە توانای ڕێگرتوو بەکار نەهێنن هیچ هێڵی ماوەیی نەماوە.
- داخستن بە ڕیز: جێبەجێکەر سەرەتا ڕاکێشەری سەرەکی دەخاتەوە، پاشان ئەرکەکانی چالاک پاشەکەوت دەکات، چەرخی کات خاڵی دەکاتەوە، هێڵە کارێکەکان دەگەڕێنەوە (join) و لە کۆتایدا دەرهێنەری ڕەوانە دەکات؛ ڕاکێشانی دەرەکی تەنیا سیگناڵی داخراو دەخوێنێتەوە.

## ڕێکخستنی فایل

| فایل                    | نەوە                                                                                   |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | پوختەی کاتێپی و بڵاوکردنەوەی ئینتەرفەسی گشتی.                                          |
| `src/task.rs`           | سەرەوەی ئەرک، ژماردنی ئاماژەی لایەنگو، ماشینای دۆخ و دەستەی ڕەسەن-ئەرک.                |
| `src/waker.rs`          | خشتەی ڕاکێشانی دوو-ڕێگا، ڕاکێشەری قەرزی و باکسی وەرگرتوی تیکێتە بەناوی کۆرەکان.        |
| `src/queue.rs`          | خۆلا ئامادە، زنجیرەی زێڕدان، بودجەی هاوکاری و دۆخی کۆر.                                |
| `src/timer.rs`          | چەرخی کات، ڕەسەن-پێڵاوە ڕەسەن-کات و کاتپەڕو، کاتی ڕەسەن-کات و پێچی گەڕاندنەوە.         |
| `src/blocking.rs`       | هەڕەمەی هێڵە ڕێگرتووەکانی دروستکردنی بە-پێویست و ڕەوانەکردنی بەتاڵ.                    |
| `src/exec.rs`           | لووپی جێبەجێکەر، کاتژمێری سیستەم و ڕیزی داخستن.                                        |
| `src/join.rs`           | دەستەی گەڕانەوەی ئەرک و فراوانکردنی ئەنجام.                                            |
| `src/error.rs`          | هۆکارەکانی شکستی ئەرک.                                                                 |
| `examples/exec_loop.rs` | نیشاندانی تەواو: دروستکردنی ئەرک، ڕەوانەکردن، کات، ڕێگرتو و پاککردنەوە لە کاتی داخستن. |

## بەکارهێنان و ئینتەرفەس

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

نیشاندانی تەواو لە `examples/exec_loop.rs` دەست دەدۆزیتەوە، کە سەر بەنچماکی تاقیکردنەوەی دیاریکراو کار دەکات.

## ئینتەرفەس

### جێبەجێکەر

`Executor<D, C = SystemClock>` دۆخێکی کۆر بە دەرهێنەرێک دەبەستێتەوە.

- `new`، `with_driver_clock`، `with_clock`: بە کاتی سیستەم، کاتی خۆی دەرهێنەر یان هەر کاتێک دیاریکرا دروست دەکرێن.
- `driver`، `ctx`، `local_wake`، `enter`: دەرهێنەر، دۆخی کۆر، دەستەی ڕاکێشانی لووپ وەرگرتن، یان چوونە دۆخەوە.
- `spawn`، `spawn_blocking`، `set_blocking_cfg`: دروستکردنی ئەرک، ناردنی ڕەسەن-پێڵاوی ڕێگرتوو، و ڕێکخستنی هەڕەمە پێش دروستکردنی.
- `register_reclaim`، `unregister_reclaim`: زیادکردن و لابردنی پێچی گەڕاندنەوەی 1 Hz.
- `block_on`：root future دەشکێنێت. لە هەر خولێکدا سەرەتا بلیتەکانی نێوان کرەسەکان دەتوێتەوە، خولکەی کات و ڕیتمی گەڕاندنەوەی دەستەبەر بەرەو پێش دەخات، یەک خولی بودجەی هاوکاری جێبەجێ دەکات؛ ڕێگای خێرای تەنیا کرەسە کاتێک لە هەڵگەی ڕەسەن، بلیتە چاوەڕوانکراوەکان یان ڕەگرتنی root هێشتا کار هەیە، ڕاستەوخۆ بە خولی داهاتوو دەڕوات، تەنیا کاتێک هەمووی سێ ڕێک بەتاڵ بوو چاوەڕوان دەبێت. کاتێک تایمەر نییە و `has_dirty_reclaim()` بۆ ڕادەگر false بێ، `None` دەنێرێت بۆ چاوەڕوانکردنی بێسنوور، ئەگەر نا بەپێی نزیكترین دێدلاین چاوەڕوانکردنی بەسنوور ئەنجام دەدات. پشکنینی هەڵگەی ڕەسەنی بەتاڵ تەنیا ژمارەی درێژی دەخوێتەوە، پچوونەوەی خولکەی ئامادە ناکات. گەڕانەوەی ناو ئەو future کە خۆی ڕادەگرێت ڕاستەوخۆ هەڵە دەرئەنجام دەکات.
- `Clock` و `LocalSpawn` جێبەجێ دەکات؛ لە کاتی خۆ-پاڵێنردندا بە ڕیزی ستیخ سیگناڵ دەخاتەوە، ئەرک پاشەکەوت دەکات، هێڵە کارێکەکان دەگەڕێنەوە و دەرهێنەری ڕەوانە دەکات.

`SystemClock` بە `Instant` وەک خۆجەنەسەر، ژمارەکان خۆ-ئاوەز-ناانۆسییەن، کاتی خواووی سیستەم لێ لابراوە.

### دۆخی کۆر و ئەرک

`CoreContext` هێڵکاریدا ئامادە، خشتەی ئەرکە چالاکەکان، چەرخی کات، باکسی وەرگرتوی تیکێتە بەناوی کۆرەکان و هەڕەمەی ڕێگرتوو هەڵدەگرێت.

- `new`، `with_now_ns`: لە سفرەوە یان بە ژمارەی دیاریکراو دروست دەکرێن.
- `enter`: چوونە دۆخەوە تا دەستبەسەر-پاڵێنراو خۆ-پاڵێنرێتەوە؛ `spawn` ئەرک دروست دەکات.
- `drive_budget`، `drive_until_idle`، `drain_remote`: یەک لووپ بودجەی هاوکاری جێبەجێ دەکات، بە تا بەتاڵی ڕادەکێشێت، یان تەنیا تیکێتە دوورەکان دەپارێزێت.
- `advance_time`، `now_ns`، `next_deadline_ns`، `next_wakeup_ns`، `set_clock_anchor`: خەڵات و پرسیاری خەتەی کات.
- `register_reclaim`، `unregister_reclaim`، `set_remote_wake`، `set_blocking_cfg`، `spawn_blocking`، `blocking_worker_cnt`، `has_blocking_pool`، `has_active`، `ready`، `wake_sink`، `shutdown_active`.

`ReadyQueue` هێڵکاریدا ئامادەی بەبێ-دەستکارییە، `push_fifo`، `push_lifo`، `pop_fifo`، `pop`، `clear` و پرسیاری درێژی پێشکەش دەکات؛ `drive_budget` `DriveStat { polled, has_more }` دەگەڕێنێتەوە. شێوەی ستیخ بە ڕەسەنەکان `L1_RING_CAP`، `LIFO_STREAK_MAX` و `COOP_BUDGET` وەسف دەکرێت.

`spawn_local` و `try_spawn_local` ئەرک بۆ دۆخی ئێستای چووتو-دۆخ دروست دەکەن؛ `yield_now` جارێک ڕەوانە دەکات و ڕیزکردنەوەی بۆ لای FIFO دەگەڕێنێتەوە. `RawTask` و `LocalWakeHandle` ڕێکخستنی ئەرکی-ئەرک، پاشەکەوت، ڕاکێشان و گەڕانەوە دابەش دەکەن؛ `TaskSched` ڕێکخەری ڕێکخستنی ڕەسەن-کە-ئەرک هەڵدەگرێت، `TaskHdr` سەرەوەی ئەرکی ستیخی 56 بایتە، و `current_owner_id` ژمارەی خاوەنی هێڵی ئێستا دەگەڕێنێتەوە.

`JoinHandle<T>` `Future<Output = io::Result<T>>` جێبەجێ دەکات و `is_finished`، `cancel`، `detach` و `abort` پێشکەش دەکات. `JoinResultExt` لەسەر ئەنجام `exec_error`، `is_cancelled`، `is_panicked` و `unwrap_or_cancel` پێشکەش دەکات بۆ ئەوەی پاشەکەوت و شکستن جیاواز ڕاستەوخۆ بکرێن.

### کاتێکخستن

`TimerWheel` چەرخی کاتی چوار-پەنگەی بیتمپیکە؛ `new`، `arm`، `disarm`، `advance_into`، `clear`، `next_expiration`، `next_deadline_ns` ڕەندەوکردن، لابردن، خەڵات و پرسیار داپەڕێن؛ `TOTAL_SLOT`، `WHEEL_SPAN` و `NS_PER_TICK` پەندەی ستیخی ڕادەقەمەنن.

`sleep` و `sleep_until` `Sleep` لەگەڵ `TimerNode`-ی ناوخۆیی دەگەڕێنەوە، بەبێ-دەستکاری؛ `timeout` و `timeout_at` `Timeout<F>` دەگەڕێنەوە، کاتپەڕو `Elapsed` ڕادەنێتەوە؛ `interval` `Interval` دەگەڕێنێتەوە، `tick` بە ڕەسەن-کات دەبێت و ڕیتمە کەم-بووەکان ڕادەکرێت. `Deadline` `Instant` یان ژمارەی ناانۆسیی وەردەگرێت.

`register_reclaim`، `try_register_reclaim` و `unregister_reclaim` پێچە گەڕاندنەوەی 1 Hz-ی چووتو-دۆخ بەڕێوەدەبەن، ڕەسەن-کاتی `RECLAIM_INTERVAL_NS`؛ `TimerStat { fired, reclaimed }` ژمارەی نۆدی وەرگیراوی لە خەڵاتێکدا و ژمارەی پێچە جێبەجێکراوەکان دەڕەواندەوە.

### هەڕەمەی ڕێگرتوو

`BlockingPool` تەنیا لە کاتی یەکەم `spawn`-دا هێڵی کاری یەکەم دروست دەکات؛ هێڵەکانی کە بەتاڵی لەسەر `idle_timeout` دەرەپەڕێن بە خۆی ڕەوانە دەبنەوە.

- `new`، `with_wake`: بەبێ یان لەگەڵ سەرچاوەی ڕاکێشانی لووپ دروست دەکرێن.
- `spawn`: ڕەسەن-پێڵاو دەنێرێتەوە و `BlockingHandle<R>` دەگەڕێنێتەوە.
- `worker_cnt`، `idle_cnt`، `pending_cnt`، `shutdown`: ژمارەکان چاودێری یان هەڕەمە داخستن.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ستیخ-بەلێ `DEFAULT_MAX_THREAD`، ستیخ-بەلێی بەتاڵی `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` جێبەجێ دەکات و `is_finished`، `cancel` و `abort` پێشکەش دەکات؛ دانانی دەستە پاشەکەوتی ئەرکە.
- `spawn_blocking` و `try_spawn_blocking`: ڕەسەن-پێڵاو بۆ دۆخی ئێستای چووتو-دۆخ دەنێرنەوە.

### ڕاکێشان بەناوی کۆر و هەڵە

`WakeDrainQueue` باکسی وەرگرتوی تیکێت لە لایەنی هێڵی خاوەنە، `set_remote_wake` سەرچاوەی ڕاکێشانی لووپ دەبەشێنێتەوە؛ `WakeReturn` دەستەی چاودێری کە بۆ هێڵی دوورە دەدەدرێت؛ `WakerRef` ڕاکێشەری قەرزییە کە ژمارە زیاد ناکات.

باکسی وەرگرتوی هەر دۆخێکی کۆر بە هێڵی خاوەن و ژمارەی دۆخ لە خشتەی تۆمار-دەر-بە-شکۆردا تۆمار دەکرێت؛ ئەرک تەنیا کاتێک تیکێت دەگەڕێتەوە بە ژمارە دەستەی چاودێری دەدۆزێتەوە. باکسی وەرگرتو تەنیا لە کاتی داخستندا لابردن دەکرێت؛ تیکێتی دەرەکی لە لایەنی ناردنەوەدا ڕاستەوخۆ ڕەوانە دەکرێت.

`ExecError` پاشەکەوتی ئەرک، شکستنی ئەرک، نەبوونی جێبەجێکەر و داخراونی جێبەجێکەر جیاواز دەکات، و توانێت بۆ `std::io::Error` گۆڕان بکات.
