[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio نىڭ يەككە يادرولۇق ئورۇنداش يادروسى。بىر مەشغۇلات سىستېمىسى تىمى بىر ئىجرا يادروسىنى مونوپول قىلىدۇ، ۋەزىپە، تەييار ئۆچرىتى، ۋاقىت چاقى ۋە توسۇلۇش كۆلچىكىنىڭ ھەممىسى شۇ تىمىغا تەۋە بولىدۇ، ئورۇنداشنىڭ قىزىق يولىدا قۇلۇپ ئىشلىتىلمەيدۇ، ئاتوملىق بۇيرۇقمۇ ئىجرا قىلىنمايدۇ。

ئۇ يۇقىرى قاتلامغا ئۈچ ئىقتىدارنى تەمىنلەيدۇ：ۋەزىپە قۇرۇش ۋە ئويغىتىش، مۆھلەت بويىچە ۋەزىپە ئويغىتىش، توسۇلۇش چاقىرىشلىرىنى يادرو سىرتىدىكى تىمىلارغا تاپشۇرۇش。تاماملىنىش ۋەقەلىرىنى چاقىرغۇچىنىڭ قوزغاتقۇچى كىرگۈزىدۇ، شۇڭا ئوخشاش يادرو ھەم ھەقىقىي سۇپا قوزغاتقۇچىدا، ھەم ساپ ئىچكى ساقلىغۇچنى ئىشلىتىدىغان بەلگىلەنگەنلىك سىناق ئارقا سۇپىسىدا ئىجرا بولالايدۇ。

## يادرولۇق ئالاھىدىلىكلەر

- بىر تەرەپكە مايىل پايدىلىنىش سانى：56 بايتلىق ۋەزىپە بېشى ئىگىدار تىمىدا ئادەتتىكى ساناشنى ئىشلىتىدۇ، پەقەت يادرو ئارا كىلونلانغان ئويغاتقۇچلارلا يىراق مۇساپىلىك ساناشنى ئىشلىتىدۇ، يەرلىك ئويغىتىش، كىلونلاش ۋە قويۇپ بېرىشنىڭ ھەممىسى ئادەتتىكى ئوقۇش-يېزىشتىن ئىبارەت。
- ۋەزىپە پايدىلىنىشنى ساقلىمايدۇ：يادرو كونتېكستى ئارقىلىق قوزغىتىلغان ۋەزىپىلەر پەقەت تەۋە تىما بىلەن كونتېكست نومۇرىنى خاتىرىلەيدۇ، قۇرۇش بىلەن قويۇپ بېرىشتە پايدىلىنىش ساناش بىر قېتىمدىن ئاز بولىدۇ؛كىرىش ساندۇقى تىكەت قايتقاندا ئاندىن نومۇر بويىچە تېپىلىدۇ。
- بوش ئورۇن بۆلۈمەيدىغان تەييار ئۆچرىتى：2 KB لىق مۇقىم ھالقا بىرىنچى دەرىجىلىك غەملەكتە دائىم تۇرىدۇ، ئۇنىڭدىن باشقا بىر يېقىنقى ئويغىتىش ئورنى ۋە ۋەزىپە بېشىدىكى مەيدانلارنى قايتا ئىشلىتىدىغان بىر ئىچكى ئېشىپ كېتىش ئۇلانما تىزىملىكى بار، يۈك دولقۇنى پەسەيگەندىن كېيىن ئۆچرەت مۇقىم ئىگىلەش ھالىتىگە قايتىدۇ。
- مۇقىم ۋاقىتتا ۋاقىت بېكىتىش：تۆت دەرىجىلىك 64 ئورۇنلۇق بىت خەرىتىسى ۋاقىت چاقى جەمئىي 4 KB ئورۇن ئىگىلەيدۇ، كېيىنكى مۆھلەت بىت خەرىتىسىنى ئايلاندۇرۇش بىلەن ئاخىرقى نۆللەرنى ساناش ئارقىلىق بىر قېتىمدا ھېسابلىنىدۇ، بوش ئورۇنلارنىڭ ھەممىسى ئاتلىنىدۇ。
- بوش ئىچكى ساقلىغۇچنى قايتۇرۇۋېلىش：1 Hz لىق قايتۇرۇۋېلىش ئىلگىكى ئايلانما بىلەن بىللە ئىلگىرىلەيدۇ، ئورۇن جەدۋىلى، بۇفېر كۆلچىكى ياكى قوزغاتقۇچ بۇ ئارقىلىق بوش تۇرغان فىزىكىلىق ئىچكى ساقلىغۇچنى قايتۇرۇپ بېرەلەيدۇ، مەخسۇس ۋاقىت بېكىتىش ۋەزىپىسى كەتمەيدۇ。
- كېچىكىپ قوزغىتىلىدىغان توسۇلۇش كۆلچىكى：پەقەت تۇنجى توسۇلۇش ۋەزىپىسىدە ئاندىن ئىشچى تىما قۇرۇلىدۇ، بوش قېلىش ۋاقتى ئاشقاندىن كېيىن تىما ئۆزلۈكىدىن چېكىنىدۇ، توسۇلۇش ئىقتىدارىنى ئىشلەتمىگەن يادرولاردا تىما قالدۇرمايدۇ。
- تەرتىپلىك تاقاش：ئىجرا قىلغۇچى ئاۋۋال يىلتىز ئويغىتىشنى تاقايدۇ، ئاندىن پائال ۋەزىپىلەرنى بىكار قىلىپ، ۋاقىت چاقىنى تازىلاپ، ئىشچى تىمىلارنى بىرىكتۈرىدۇ، ئاخىرىدا ئاندىن قوزغاتقۇچنى قويۇپ بېرىدۇ، كېچىكىپ كەلگەن ئويغىتىشلار پەقەت تاقالغان سىگنالغا ئۇرۇلىدۇ。

## ھۆججەت ئورۇنلاشتۇرۇشى

| ھۆججەت                  | مەزمۇن                                                                                                    |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | بوغچە دەرىجىلىك ئومۇمىي چۈشەندۈرۈش ۋە ئاشكارا ئىنتېرفېيس چىقىرىشلىرى。                                    |
| `src/task.rs`           | ۋەزىپە بېشى، بىر تەرەپكە مايىل پايدىلىنىش سانى، ھالەت ماشىنىسى ۋە خام ۋەزىپە تۇتقۇچى。                    |
| `src/waker.rs`          | قوش يوللۇق ئويغىتىش جەدۋىلى، قەرز ئېلىنغان ئويغاتقۇچ ۋە يادرو ئارا تىكەت كىرىش ساندۇقى。                  |
| `src/queue.rs`          | تەييار ھالقا، ئېشىپ كېتىش ئۇلانما تىزىملىكى، ھەمكارلىق خامچوتى ۋە يادرو كونتېكستى。                       |
| `src/timer.rs`          | ۋاقىت چاقى، ئۇخلاش ۋە ۋاقىت ئېشىش ئىپتىدائىي مەشغۇلاتلىرى، دەۋرىي ۋاقىت بېكىتىش ۋە قايتۇرۇۋېلىش ئىلگىكى。 |
| `src/blocking.rs`       | ئېھتىياج بويىچە قۇرۇلىدىغان، بوش قالغاندا چېكىنىدىغان توسۇلۇش تىما كۆلچىكى。                              |
| `src/exec.rs`           | ئىجرا قىلغۇچى ئايلانمىسى، سىستېما سائىتى ۋە تاقاش تەرتىپى。                                               |
| `src/join.rs`           | ۋەزىپە بىرىكتۈرۈش تۇتقۇچى ۋە نەتىجە كېڭەيتىلمىلىرى。                                                      |
| `src/error.rs`          | ۋەزىپىنىڭ مەغلۇپ بولۇش سەۋەبلىرى。                                                                        |
| `examples/exec_loop.rs` | تولۇق كۆرسىتىش：ۋەزىپە قوزغىتىش، يول قويۇش، ۋاقىت بېكىتىش، توسۇلۇش ۋە تاقاش چاغىدىكى تازىلاش。            |

## ئىشلىتىش ۋە ئىنتېرفېيس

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

تولۇق كۆرسىتىش `examples/exec_loop.rs` دا بولۇپ، بەلگىلەنگەنلىك سىناق ئارقا سۇپىسىدا ئىجرا قىلىنىدۇ。

## ئىنتېرفېيس

### ئىجرا قىلغۇچى

`Executor<D, C = SystemClock>` بىر يادرو كونتېكستىنى بىر قوزغاتقۇچ بىلەن باغلايدۇ。

- `new`، `with_driver_clock`، `with_clock`：ئايرىم-ئايرىم ھالدا سىستېما سائىتى، قوزغاتقۇچنىڭ ئۆز سائىتى ياكى خالىغان سائەت بىلەن قۇرىدۇ。
- `driver`، `ctx`، `local_wake`، `enter`：قوزغاتقۇچ، يادرو كونتېكستى، ئايلانما ئويغىتىش تۇتقۇچىنى قايتۇرۇپ بېرىدۇ ياكى كونتېكستقا كىرىدۇ。
- `spawn`، `spawn_blocking`، `set_blocking_cfg`：ۋەزىپە قوزغايدۇ، توسۇلۇش يېپىق فۇنكسىيەسىنى تاپشۇرىدۇ ياكى كۆلچەك قۇرۇلۇشتىن بۇرۇن ئۇنىڭ سەپلىمىسىنى بېكىتىدۇ。
- `register_reclaim`، `unregister_reclaim`：1 Hz لىق قايتۇرۇۋېلىش ئىلگەكلىرىنى قوشىدۇ ياكى ئۆچۈرىدۇ。
- `block_on`: يىلتىز future نى ھەرىكەتلەندۈرىدۇ. ھەر دورىدا بىرىنچى يادرولار ئارا تىپەتچەكلەرنى تازىلايدۇ، ۋاقىت ۋالى بىلەن ھەسلىك ھەقسىنى ئىلگىرىلىتىدۇ، بىر دورا ھەمكارلىق بايۋىتسىنى ئىجرا قىلىدۇ؛ يەككە يادرو تېز يولى يەرلىك نىپىز، كۈتۈلۈۋاتقان تىپەتچەك ياكى يىلتىز ئويغىنىشتا تېخى ئىش قالغان بولسا كېيىنكى دورىغا بىۋاسىتە ئۆتىدۇ، ئۈچىمۇ بوش بولغاندالا كۈتىدۇ. ۋاقىت بەلگىلەش يوق ۋە ھەرىكەتلەندۈرگۈچى `has_dirty_reclaim()` يالغان بولسا `None` نى سېلىپ بىمۇددەت توسىدۇ، ئەمما بولمىسا ئەڭ يېقىن ئاخىرقى ۋاقىت بويىچە چەكلىك ۋاقىت كۈتىدۇ. يەرلىك بوش نىپىز تەكشۈرۈشى پەقەت ئۇزۇنلۇق ھېسابلىغۇچنى ئوقۇيدۇ، تەييار ھالقا سىرىقلىمايدۇ. ئۆزى ھەرىكەتلەندۈرگەن future ئىچىدە قايتا كىرىش بىۋاسىتە خاتالىق كۆرسىتىدۇ.
- `Clock` بىلەن `LocalSpawn` نى ئىشقا ئاشۇرىدۇ؛بۇزغۇچ مۇقىم تەرتىپ بويىچە سىگنالنى تاقايدۇ، ۋەزىپىلەرنى بىكار قىلىدۇ، ئىشچى تىمىلارنى بىرىكتۈرىدۇ ۋە قوزغاتقۇچنى قويۇپ بېرىدۇ。

`SystemClock` `Instant` نى باشلىنىش نۇقتىسى قىلىدۇ، ئوقۇش قىممىتى مونوتون نانوسېكۇنت بولۇپ، سىستېمىنىڭ ئۇخلاش ۋاقتىنى ئۆز ئىچىگە ئالمايدۇ。

### يادرو كونتېكستى ۋە ۋەزىپىلەر

`CoreContext` تەييار ئۆچرىتى، پائال ۋەزىپە جەدۋىلى، ۋاقىت چاقى، يادرو ئارا تىكەت كىرىش ساندۇقى ۋە توسۇلۇش كۆلچىكىنى ساقلايدۇ。

- `new`، `with_now_ns`：نۆلدىن ياكى بېرىلگەن ئوقۇش قىممىتىدىن قۇرىدۇ。
- `enter`：قوغدىغۇچى بۇزۇلغانغا قەدەر كونتېكستقا كىرىدۇ؛`spawn` ۋەزىپە قوزغايدۇ。
- `drive_budget`، `drive_until_idle`، `drain_remote`：بىر قېتىملىق ھەمكارلىق خامچوتىنى ئىجرا قىلىدۇ، بوش ھالەتكە كەلگۈچە ئىجرا قىلىدۇ ياكى پەقەت يىراق تىكەتلەرنى بىر تەرەپ قىلىدۇ。
- `advance_time`، `now_ns`، `next_deadline_ns`، `next_wakeup_ns`، `set_clock_anchor`：ۋاقىت لىنىيەسىنى ئىلگىرى سۈرىدۇ ۋە سۈرۈشتۈرىدۇ。
- `register_reclaim`، `unregister_reclaim`، `set_remote_wake`، `set_blocking_cfg`، `spawn_blocking`، `blocking_worker_cnt`، `has_blocking_pool`، `has_active`، `ready`، `wake_sink`، `shutdown_active`。

`ReadyQueue` بوش ئورۇن بۆلۈمەيدىغان تەييار ئۆچرىتى بولۇپ، `push_fifo`، `push_lifo`، `pop_fifo`، `pop`، `clear` بىلەن ئۇزۇنلۇقنى سۈرۈشتۈرۈشنى تەمىنلەيدۇ؛`drive_budget` `DriveStat { polled, has_more }` نى قايتۇرىدۇ。مۇقىم قۇرۇلمىسى `L1_RING_CAP`، `LIFO_STREAK_MAX` بىلەن `COOP_BUDGET` مۇقىم قىممەتلىرى ئارقىلىق سۈپەتلىنىدۇ。

`spawn_local` بىلەن `try_spawn_local` نۆۋەتتە كىرىلگەن كونتېكستقا ۋەزىپە قوزغايدۇ، `yield_now` بىر قېتىم يول قويۇپ، ئۆزىنى FIFO نىڭ ئاخىرىغا قايتا تىزىدۇ。`RawTask` بىلەن `LocalWakeHandle` ۋەزىپە دەرىجىلىك ئورۇنداش، بىكار قىلىش، ئويغىتىش ۋە بىرىكتۈرۈشنى تەمىنلەيدۇ؛`TaskSched` ۋەزىپە ئېلىپ يۈرىدىغان ئورۇنداشتۇرغۇچ كېلىشىمى، `TaskHdr` مۇقىم 56 بايتلىق ۋەزىپە بېشى، `current_owner_id` نۆۋەتتىكى تىمىنىڭ ئىگىدار نومۇرىنى قايتۇرىدۇ。

`JoinHandle<T>` `Future<Output = io::Result<T>>` نى ئىشقا ئاشۇرۇپ، `is_finished`، `cancel`، `detach` بىلەن `abort` نى تەمىنلەيدۇ。`JoinResultExt` نەتىجە ئۈستىدە `exec_error`، `is_cancelled`، `is_panicked` بىلەن `unwrap_or_cancel` نى تەمىنلەپ، بىكار قىلىش بىلەن پانىكا ھالىتىنى پەرقلەندۈرۈپ بىر تەرەپ قىلىشقا يول قويىدۇ。

### ۋاقىت بېكىتىش

`TimerWheel` تۆت دەرىجىلىك بىت خەرىتىسى ۋاقىت چاقى بولۇپ، `new`، `arm`، `disarm`، `advance_into`، `clear`، `next_expiration`، `next_deadline_ns` ئورنىتىش، بىكار قىلىش، ئىلگىرى سۈرۈش ۋە سۈرۈشتۈرۈشنى قاپلايدۇ؛`TOTAL_SLOT`، `WHEEL_SPAN` بىلەن `NS_PER_TICK` ئۇنىڭ مۇقىم ۋاقىت كېسىكىنى سۈپەتلەيدۇ。

`sleep` بىلەن `sleep_until` ئىچىگە كىرگۈزۈلگەن `TimerNode` بار `Sleep` نى قايتۇرىدۇ، ئىچكى ساقلىغۇچ بۆلۈمەيدۇ؛`timeout` بىلەن `timeout_at` `Timeout<F>` نى قايتۇرىدۇ، ۋاقىت ئاشقاندا `Elapsed` نى دوكلات قىلىدۇ؛`interval` `Interval` نى قايتۇرىدۇ، `tick` دەۋر بويىچە ئىلگىرىلەپ، يىغىلىپ قالغان رىتىملارنى ئاتلايدۇ。`Deadline` `Instant` ياكى نانوسېكۇنت ئوقۇش قىممىتىنى قوبۇل قىلىدۇ。

`register_reclaim`، `try_register_reclaim` بىلەن `unregister_reclaim` كىرىلگەن كونتېكستتىكى 1 Hz لىق قايتۇرۇۋېلىش ئىلگەكلىرىنى باشقۇرىدۇ، دەۋرى `RECLAIM_INTERVAL_NS`؛`TimerStat { fired, reclaimed }` بىر قېتىملىق ئىلگىرى سۈرۈشتە قوزغىتىلغان تۈگۈنلەرنىڭ سانى بىلەن ئىجرا قىلىنغان ئىلگەكلەرنىڭ سانىنى دوكلات قىلىدۇ。

### توسۇلۇش كۆلچىكى

`BlockingPool` تۇنجى `spawn` دا ئاندىن تۇنجى ئىشچى تىمىنى قۇرىدۇ، بوش قېلىش ۋاقتى `idle_timeout` دىن ئاشقان تىمىلار ئۆزلۈكىدىن چېكىنىدۇ。

- `new`، `with_wake`：ئايلانما ئويغىتىش مەنبەسىسىز ياكى ئۇنىڭ بىلەن قۇرىدۇ。
- `spawn`：يېپىق فۇنكسىيە تاپشۇرۇپ `BlockingHandle<R>` نى قايتۇرىدۇ。
- `worker_cnt`، `idle_cnt`، `pending_cnt`، `shutdown`：سانلارنى كۆزىتىدۇ ياكى كۆلچەكنى تاقايدۇ。
- `BlockingCfg { max_thread, idle_timeout, stack_size }`：سۈكۈتتىكى يۇقىرى چەك `DEFAULT_MAX_THREAD`، سۈكۈتتىكى بوش قېلىش ۋاقتى `DEFAULT_IDLE_TIMEOUT`。
- `BlockingHandle` `Future<Output = io::Result<R>>` نى ئىشقا ئاشۇرۇپ، `is_finished`، `cancel` بىلەن `abort` نى تەمىنلەيدۇ، تۇتقۇچنى تاشلىۋەتسە ۋەزىپە بىكار قىلىنىدۇ。
- `spawn_blocking` بىلەن `try_spawn_blocking`：نۆۋەتتە كىرىلگەن كونتېكستقا يېپىق فۇنكسىيە تاپشۇرىدۇ。

### يادرو ئارا ئويغىتىش ۋە خاتالىق

`WakeDrainQueue` ئىگىدار تىما تەرەپتىكى تىكەت كىرىش ساندۇقى بولۇپ، `set_remote_wake` ئايلانما ئويغىتىش مەنبەسىنى ئورنىتىدۇ؛`WakeReturn` يىراق تىمىغا بېرىلىدىغان ئىشلەپچىقارغۇچى تۇتقۇچ؛`WakerRef` قەرز ئېلىنغان ھەمدە ساناشنى كۆپەيتمەيدىغان ئويغاتقۇچ。

ھەر بىر يادرو كونتېكستىنىڭ كىرىش ساندۇقى ئىگىدار تىما ۋە كونتېكست نومۇرى بويىچە پارچىلانغان تىزىملىككە تىزىملىتىلىدۇ، ۋەزىپە تىكەتنى قايتۇرغاندا ئاندىن نومۇر بويىچە ئىشلەپچىقارغۇچى تۇتقۇچ ئېلىنىدۇ。كىرىش ساندۇقى تاقالغاندا ئاندىن تىزىمدىن ئۆچۈرۈلىدۇ، كېچىكىپ كەلگەن تىكەتلەرنى ئەۋەتكۈچى شۇ جايدا قويۇپ بېرىدۇ。

`ExecError` ۋەزىپىنىڭ بىكار قىلىنىشى، ۋەزىپىدە پانىكا يۈز بېرىشى، ئىجرا قىلغۇچىنىڭ كەم بولۇشى ۋە ئىجرا قىلغۇچىنىڭ تاقالغانلىقىنى ئايرىيدۇ ھەمدە `std::io::Error` غا ئايلاندۇرغىلى بولىدۇ。
