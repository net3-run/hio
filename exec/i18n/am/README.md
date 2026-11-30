[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

የhio አንድ-ኮር ማስተባበሪ ኬርነል። አንድ የኦፕሬቲንግ ሲስተም ቤት-ጊዜ አንድን ማስፈጽሪያ ኮር በቋሚ ይይዛል፤ ተልእኮች፣ ዝግጁ ሥርጭት፣ ጊዜ-ጀልባ እና የታገለ ጊዜ ጊሮ ሁሉም ለዚያ ቤት-ጊዜ ይመለሳሉ። ማስተባበሪ ሞቃት-ጉዞ ላይ ውጥን አይጨምርም፣ አቶሚክ ትዕዛዝም አያስተላለፍም።

ለላይኛው ግንኙነት ሶስት ነገሮችን ይሰጣል፤ ተልእኮ ፍጠራ እና ድሣሽ፣ በሙሉ-ጊዜ መሠረት ተልእኮ ድሣሽ፣ የታገለ ጥላያን ኮር ውጭ ቤት-ጊዜዎች ወደ ጋራ። የተጠናቀቀ ማዕበል ከተጠሪው ማሻጋሪ በመግባት ይመጣል፣ ስለዚህ አንዱ ኬርነል በእውነተኛ መዋቅር ማሻጋሪ ላይ ሆነ ይሰራል፣ በሙሉ-ጠፊታ ገምተኛ ሙከራ ለጋሪ ግንኙነት ላይም።

## ቁልፍ ባህሪያት

- የተዘዋወረ ወረፋ-ቁጥር፤ 56 ባይት ተልእኮ-ራዕስ በባለ-ሀቅ ቤት-ጊዜ ላይ ስለ-ቁጥር ይጠቀማል፤ ኮር-ለ-ኮር የተቀየረ ድሣሽ ብቻ ርቀት-ቁጥር ይጠቀማል፤ ተፈጥሯዊ ድሣሽ፣ ቅጂ እና ማስወገድ ሁሉም ስለ-ቁጥር ማንበስ-መጻፍር ናቸው።
- ተልእኮ ወረፋ አይይዝም፤ በኮር አውድ የተፈጠረ ተልእኮ የሚቀረው ባለ-ሀቅ ቤት-ጊዜ እና አውድ ቁጥር ብቻ ነው፣ ፍጠራና ማስወገድ እያንዳንዱ ከወረፋ-ቁጥር አንድ ጊዜ ይቆራል፤ መጽረፊያ ትኬት ወደ ኋላ ሲመለስ ብቻ ነው በቁጥር ያገኛለዋት።
- ዜሮ-ማስፈጠር ዝግጁ ሥርጭት፤ 2 KB ቋሚ ማድረብ በመጀመሪያ-ደረጃ ካሽ ውስጥ በቋሚ ይኖራል፣ ከዚያም የቅርብ-ድሣሽ ጫላ አንድ እና ተልእኮ-ራዕስ መስኮችን የሚጠቀም የገባ-አረፋ ሥርጭት አንድ፤ ጠልቅ ባጠፋ ሥርጭቱ ወደ ቋሚ መጠን ይመለሳል።
- ቋሚ-ጊዜ ማስተባበር፤ አራት-ደረጃ 64-ጫላ ቢት-ማጣቀሻ ጊዜ-ጀልባ ጠቅላላ 4 KB ይይዛል፣ ቀጣይ ሙሉ-ጊዜ በቢት-ማጣቀሻ ማዞር እና የመጨረሻ-ዜሮ ቁጥር በአንድ ዕለቃ ይገኛል፣ ባዶ ጫላዎች ሁሉ ይሸላላሉ።
- የባዶ ማስጎድያ መልሶ-ምላት፤ 1 Hz መልሶ-ምላት ማገገሚያ በዙር ጊዜ ይጠፋል፣ ጫላ-ሠንጥብ፣ ማጽዳ-ጊሮ ወይም ማሻጋሪ በዚህ የባዶ ፊዚካል ማስጎድያ ማስተላለፍ ይችላሉ፣ ተወጥቶ-ጊዜ ጠቋሚ ተልእኮ ያለማስፈልግ።
- ድንጋይ-መጀመሪያ የታገለ ጊዜ ጊሮ፤ የመጀመሪያው የታገለ ተልእኮ ብቻ ነው የሥራ ቤት-ጊዜዎችን የሚፈጥር፣ ከባዶ-ጊዜ ሙሌት በኋላ ቤት-ጊዜዎቹ በራሳቸው ይወጣሉ፣ የታገለ ሞያ ያልተጠቀሙበት ኮሮች ቤት-ጊዜ አይተርፋቸውም።
- ቅድመ-ተከታታይ ማቋረጥ፤ ማስፈጽሚያ መጀመሪያ የመሠረት ድሣሽ ይዘጋል፣ ከዚያም ሠርገኛ ተልእኮችን ይሰርዝ፣ ጊዜ-ጀልባን ያቅጥብ፣ የሥራ ቤት-ጊዜዎችን ያገባራል፣ ጨረሱም ማሻጋሪን ይፈቃል፣ ዘፈቀረ ድሣሽ የተዘጋውን ምልክት ብቻ ነው የሚደርሰው።

## የፋይል አወቃቀር

| ፋይል                     | ይዘት                                                          |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | የፓኬጅ ማጠቃለል እና ቀጥሎ-ገብቻ ኢንተርፊስ ማውጣት።                           |
| `src/task.rs`           | ተልእኮ-ራዕስ፣ የተዘዋወረ ወረፋ-ቁጥር፣ የሁለት-ሁነት ማሻጋሪ እና ወጥ ተልእኮ-እጅ።       |
| `src/waker.rs`          | ሁለት-መንገድ ድሣሽ ሠንጥብ፣ የተሾመ ድሣሽ እና ኮር-ለ-ኮር ትኬት መጽረፊያ።            |
| `src/queue.rs`          | ዝግጁ ማድረብ፣ የገባ-አረፋ ሥርጭት፣ አባባሊ-ቅንኝት እና ኮር አውድ።                 |
| `src/timer.rs`          | ጊዜ-ጀልባ፣ ቁጠባ እና ጊዜ-ፈጸማ መሠረታዊ ጠቋሚዎች፣ ጊዜ-ኪኬ እና መልሶ-ምላት ማገገሚያዎች። |
| `src/blocking.rs`       | በፍላጎት ፍጠራ፣ በባዶ-ጊዜ ውጤት የታገለ ቤት-ጊዜ ጊሮ።                         |
| `src/exec.rs`           | ማስፈጽሚያ ዙር፣ ሲስተም ሰዓት እና የማቋረጥ ቅድሚያ-ተከታታይ።                     |
| `src/join.rs`           | ተልእኮ-እረፍት እጅ እና ውጤት ማሰጋገጫ።                                   |
| `src/error.rs`          | የተልእኮ ጥፋት ምክንያቶች።                                            |
| `examples/exec_loop.rs` | ሙሉ ማሳያ፤ ተልእኮ ፍጠር፣ ማስገባዝ፣ ጊዜ፣ ማግገጥ እና ሲጣረበረፈ መንሸራhhtት።        |

## መጠቀም እና ኢንተርፊስ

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

ሙሉ ማሳያውን በ`examples/exec_loop.rs` ይመልከቱ፣ በገምተኛ ሙከራ ለጋሪ ግንኙነት ላይ ይሠራል።

## ኢንተርፊስ

### ማስፈጽሚያ

`Executor<D, C = SystemClock>` ኮር አውድን ከማሻጋሪ ጋር በአንድ ላይ ይያያዛል።

- `new`፣ `with_driver_clock`፣ `with_clock`፤ በሲስተም ሰዓት፣ በማሻጋሪው ራሱ ሰዓት ወይም በማንኛውም ሰዓት በቀጥታ ይገነባል።
- `driver`፣ `ctx`፣ `local_wake`፣ `enter`፤ ማሻጋሪ፣ ኮር አውድ፣ ዙር ድሣሽ እጅ ይመልሳል ወይም ወደ አውድ ይግባ።
- `spawn`፣ `spawn_blocking`፣ `set_blocking_cfg`፤ ተልእኮ ፍጠር፣ የታገለ ማረጋገጫ ጋራ፣ ጊሮ ከመፍጠር በፊት አማራጭ ማስገባት።
- `register_reclaim`፣ `unregister_reclaim`፤ 1 Hz መልሶ-ምላት ማገገሚያ ጨምር ወይም አስወግድ።
- `block_on`፡ የራጅ ፊውቸርን ይሹጣል። በእያንዳንዱ ዙር መጀመሪያ፣ ከተለያዩ ፍለጆች የሚዛመዱ ቅሎቶችን ይባክላል፣ የጊዜ ጭንዳን እና የቅጣት ግጣምን ይቀልላል፣ የተባበሪ በገበያን ይገልጣል፤ የንዑስ ፍለጋ ፈጣን መንገድ፣ የባህላዊ ባርፊያ፣ የሚጠብቁ ቅሎቶች ወይም የራጅ ማወጣ ሥራ ሲኖር ወደ ቀጣይ ዙር በቀጥታ ይሄዳል፣ ሶስቱም ባዶ ከሆኑ ብቻ ይጠበቃል። ትንቅስት ከሌለ እና የሹጣኙ `has_dirty_reclaim()` ስሜትነት ሲሆን፣ `None` ማስገባት ወላለጋ ማቆም ያደርጋል፤ በሌላ ጊዜ በቅርብ ገደብ-ጊዜ ገደብ ገብተኛ ጠብቃል። የባህላዊ ባርፊያ ባዶ መሆን በሚገመት፣ የገጽ ቁጥርን ብቻ ያንብባል፣ የተዘጋጀ ጭንዳን አያሳስፍም። በራሱ የሚሹጥበት ፊውቸር ውስጥ መገባት ስህተትን በቀጥታ ይፈጥራል።
- `Clock` እና `LocalSpawn` ይተግበራል፤ ማፈስ በቋሚ ቅድሚያ-ተከታታይ ምልክት ይዘጋል፣ ተልእኮ ይሰርዝ፣ የሥራ ቤት-ጊዜዎችን ያገባራል እና ማሻጋሪን ይፈቃል።

`SystemClock` በ`Instant` እንደ መነሻ ነው፣ ውጤቱ ተከታታይ ናኖ-ሰከንድ ነው፣ የሲስተም ቁጠባ ጊዜ ያስወግዳል።

### ኮር አውድ እና ተልእኮ

`CoreContext` ዝግጁ ሥርጭት፣ ሠርገኛ ተልእኮ ሠንጥብ፣ ጊዜ-ጀልባ፣ ኮር-ለ-ኮር ትኬት መጽረፊያ እና የታገለ ጊዜ ጊሮ ይይዛል።

- `new`፣ `with_now_ns`፤ ከዜሮ ወይም ከተሰጠ ውጤት ጋር ይፈጥራል።
- `enter`፤ ወደ አውድ ይግባ ጠባቂ ሲፈላ እስከዚያ፤ `spawn` ተልእኮ ይፈጥራል።
- `drive_budget`፣ `drive_until_idle`፣ `drain_remote`፤ አንድ ዙር አባባሊ-ቅንኝት ይሠራል፣ ባዶ እስኪደርስ ድረስ ይሠራል፣ ወይም ርቀት ትኬቶች ብቻ ይቆጣጠራል።
- `advance_time`፣ `now_ns`፣ `next_deadline_ns`፣ `next_wakeup_ns`፣ `set_clock_anchor`፤ ጊዜ-መስመርን ማሳደግ እና ማጠያቀል።
- `register_reclaim`፣ `unregister_reclaim`፣ `set_remote_wake`፣ `set_blocking_cfg`፣ `spawn_blocking`፣ `blocking_worker_cnt`፣ `has_blocking_pool`፣ `has_active`፣ `ready`፣ `wake_sink`፣ `shutdown_active`።

`ReadyQueue` ዜሮ-ማስፈጠር ዝግጁ ሥርጭት ነው፣ `push_fifo`፣ `push_lifo`፣ `pop_fifo`፣ `pop`፣ `clear` እና ርዝመት ጠያቂ ይሰጣል፤ `drive_budget` `DriveStat { polled, has_more }` ይመልሳል። ቋሚ ቅርጽ በቋሚ-ገለባዎች `L1_RING_CAP`፣ `LIFO_STREAK_MAX` እና `COOP_BUDGET` ይገለጻል።

`spawn_local` እና `try_spawn_local` በአሁን ተገባ አውድ ውስጥ ተልእኮ ይፈጥራሉ፣ `yield_now` አንድ ጊዜ ይሰጣል እና ዳግመ-ማስገባዝን በFIFO ጎን ይሰጣል። `RawTask` እና `LocalWakeHandle` የተልእኮ ደረጃ ማስተባበር፣ ማሰርዝ፣ ድሣሽ እና እረፍት ይሰጣሉ፤ `TaskSched` ተልእኮ የሚያጋድለው ማስተባበሪ መስጠግ ነው፣ `TaskHdr` ቋሚ 56-ባይት ተልእኮ-ራዕስ ነው፣ `current_owner_id` የአሁን ቤት-ጊዜ ባለ-ሀቅ ቁጥር ይመልሳል።

`JoinHandle<T>` `Future<Output = io::Result<T>>` ይተግበራል፣ `is_finished`፣ `cancel`፣ `detach` እና `abort` ይሰጣል። `JoinResultExt` በውጤት ላይ `exec_error`፣ `is_cancelled`፣ `is_panicked` እና `unwrap_or_cancel` ይሰጣል፣ ማሰርዝ እና ፓኒክ እንዲለያዩ ለማድረግ።

### ጊዜ

`TimerWheel` አራት-ደረጃ ቢት-ማጣቀሻ ጊዜ-ጀልባ ነው፣ `new`፣ `arm`፣ `disarm`፣ `advance_into`፣ `clear`፣ `next_expiration`፣ `next_deadline_ns` ግባ፣ ውድር፣ ማሳደግ እና ጠያቂን ያቀርባሉ፤ `TOTAL_SLOT`፣ `WHEEL_SPAN` እና `NS_PER_TICK` የቋሚ ትኩሳትን ይገልጻሉ።

`sleep` እና `sleep_until` ውስጥ-ገብ `TimerNode` ያለው `Sleep` ይመልሳሉ፣ ማስጎድያ አይስጡም፤ `timeout` እና `timeout_at` `Timeout<F>` ይመልሳሉ፣ ጊዜ-ፈጸማ `Elapsed` ይገልጻል፤ `interval` `Interval` ይመልሳል፣ `tick` በዙሬይያ ይግፋግፋል እና ተጠቃሽ ኪኬዎችን ይሸላላል። `Deadline` `Instant` ወይም ናኖ-ሰከንድ ውጤት ይቀበላል።

`register_reclaim`፣ `try_register_reclaim` እና `unregister_reclaim` የገባ አውድ 1 Hz መልሶ-ምላት ማገገሚያዎችን ይቆጣጠራሉ፣ ዙሬይያ `RECLAIM_INTERVAL_NS` ነው፤ `TimerStat { fired, reclaimed }` አንድ ማሳደግ ውስጥ የተነጠሩ ነጥቦችን እና የተሠሩ ማገገሚያዎችን ይገልጻል።

### የታገለ ጊዜ ጊሮ

`BlockingPool` በመጀመሪያ `spawn` ጊዜ የመጀመሪያውን የሥራ ቤት-ጊዜ ይፈጥራል፣ `idle_timeout` ከታተመ ቤት-ጊዜ በራሱ ይወጣል።

- `new`፣ `with_wake`፤ ዙር ድሣሽ ምንጭ ያለ ወይም ከነበረ ጋር ይፈጥራል።
- `spawn`፤ ማረጋገጫ ይላካል እና `BlockingHandle<R>` ይመልሳል።
- `worker_cnt`፣ `idle_cnt`፣ `pending_cnt`፣ `shutdown`፤ ቁጥሮችን ይመልከት ወይም ጊሮን ይዘጋ።
- `BlockingCfg { max_thread, idle_timeout, stack_size }`፤ ልዩ-ገብ ተጠቃቀሚ `DEFAULT_MAX_THREAD`፣ ልዩ-ገብ ባዶ-ጊዜ `DEFAULT_IDLE_TIMEOUT`።
- `BlockingHandle` `Future<Output = io::Result<R>>` ይተግበራል፣ `is_finished`፣ `cancel` እና `abort` ይሰጣል፣ እጅን ማጭላት ተልእኮን ይሰርዝ።
- `spawn_blocking` እና `try_spawn_blocking`፤ በአሁን ተገባ አውድ ውስጥ ማረጋገጫ ይላካል።

### ኮር-ለ-ኮር ድሣሽ እና ስህተት

`WakeDrainQueue` የባለ-ሀቅ ቤት-ጊዜ ወገን ትኬት መጽረፊያ ነው፣ `set_remote_wake` ዙር ድሣሽ ምንጭ ያስገባል፤ `WakeReturn` ለርቀት ቤት-ጊዜ የሚሰጥ ማመንጫ እጅ ነው፤ `WakerRef` ቁጥር አያሳድግም የተሾመ ድሣሽ ነው።

እያንዳንዱ ኮር አውድ መጽረፊያ በባለ-ሀቅ ቤት-ጊዜ እና አውድ ቁጥር በሽፋን ማዘጋጀት ይመዝገባል፣ ተልእኮ ትኬት ወደ ኋላ ሲመለስ በቁጥር ማመንጫ እጅ ይገኛል። መጽረፊያ ሲዘጋ ብቻ ነው የሚሰረዘው፣ ዘፈቀረ ትኬት በላኪው ግዞ ይፈቃል።

`ExecError` የተልእኮ ማሰርዝ፣ የተልእኮ ፓኒክ፣ የሌለ ማስፈጽሚያ እና የተዘጋ ማስፈጽሚያን ይለያል፣ እና ወደ `std::io::Error` ሊቀየር ይችላል።
