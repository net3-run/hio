[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio ৰ এক-কোৰ ছচেডিউলিঙ কোৰ্নেল। এটা অপাৰেটিং ছিষ্টেম থ্ৰেডে এটা এক্সেকিউচন কোৰ সম্পূৰ্ণভাৱে ধৰি ৰাখে; টাছক, ৰেডি চেডি, টাইম হুইল আৰু ব্লকিং পুল — সকলোবোৰ সেই থ্ৰেডৰ মালিক। ছচেডিউলিঙৰ হট-পথত লক নলাগে, আটমিক ইনষ্ট্ৰুচনো নিৰ্গত নহয়।

ই ওপৰৰ স্তৰলৈ তিনিটা জিনিস প্ৰদান কৰে: টাছক সৃষ্টি কৰি জাগোৱা, ডেডলাইন অনুসৰি টাছক জাগোৱা, আৰু ব্লকিং কলবোৰ কোৰ-বাহিৰ থ্ৰেডক বুজায়। সম্পূৰ্ণ ইভেণ্টসমূহ কলকাৰীৰ ড্ৰাইভৰে পঠিয়ায়, সেয়ে একে কোৰ্নেলটোৱে বাস্তৱ প্ল্যাটফৰ্ম ড্ৰাইভৰত আৰু চুৰা মেমৰীৰ নিৰ্দিষ্টকৰী পৰীক্ষা ব্যাকএণ্ডত দুয়োটা পৰিৱেশত চলাব পাৰে।

## মূল বৈশিষ্ট্য

- বাইয়াছড ৰেফাৰেন্স কাউণ্টিং: ৫৬ বাইটৰ টাছক হেডে অনাৰ থ্ৰেডত সাধাৰণ কাউণ্ট ব্যৱহাৰ কৰে, কেৱল ক্ৰছ-কোৰ ক্ল'ণ হোৱা ৱেকাৰবোৰেই ৰিম'ট কাউণ্ট লয়; স্থানীয় জাগোৱা, ক্ল'নিং আৰু মুক্তকৰণ — সকলো সাধাৰণ পঢ়া-লিখা।
- টাছকে ৰেফাৰেন্স ধৰি নাৰাখে: কোৰ কনটেক্স্টৰ জৰিয়তে উৎপন্ন টাছকে কেৱল অৱতীন থ্ৰেড আৰু কনটেক্স্ট নম্বৰ নথিভুক্ত কৰে, সৃষ্টি আৰু মুক্তকৰণত প্ৰতিটোত এটা ৰেফাৰেন্স কাউণ্ট কম; ইনবক্সে টিকেট ফ্ল' আৰি লগ্নি কৰিলেহে নম্বৰৰে চিনাকি কৰে।
- জেৰ-অল'কেচ্যন ৰেডি চেডি: ২ KB স্থিৰ ৰিঙটো প্ৰথম-স্তৰৰ কেচত থাকে, ইয়াৰোপৰি এটা সাম্প্ৰতিক জাগোৱা স্ল'ট আৰু এটা টাছক হেড ফিল্ড ব্যৱহাৰ কৰি বনোৱা ইনট্ৰুছিভ 'ফাৰ লিষ্ট আছে; ঢৌৰ পিছত চেডিটো স্থিৰ স্থানলৈ ঘূৰি আহে।
- স্থিৰ কালত টাইমাৰ: চাৰি-স্তৰৰ ৬৪ স্ল'টৰ বিটম্যাপ টাইম হুইলে মুঠ ৪ KB লয়; পৰৱৰ্তী ডেডলাইন বিটম্যাপ ঘূৰণ আৰু টেইল-জাৰ' কাউণ্টে এদৰে উলিয়ায়, খালী স্ল'টসমূহ সকলো উলিট দিয়া হয়।
- খালী মেমৰী পুনৰুদ্ধাৰ: ১ Hz পুনৰুদ্ধাৰ হুক' লু'পৰ সৈতে আগবাঢ়ে; স্ল'ট টেবল, বাফাৰ পুল বা ড্ৰাইভৰে ইয়াৰ জৰিয়তে খালী ভৌতিক মেমৰী ঘূৰাই দিব পাৰে, কোনো নিৰ্দিষ্ট টাইমাৰ টাছক নালাগে।
- লে'লী-শুরু ব্লকিং পুল: প্ৰথম ব্লকিং টাছকেই ৱৰ্কাৰ থ্ৰেড সৃষ্টি কৰে, খালী টাইম-আউটৰ পিছত থ্ৰেড নিজেই ওলি যায়, ব্লকিং ক্ষমতা ব্যৱহাৰ নকৰা কোৰত থ্ৰেড ৰাহি নহয়।
- ক্ৰমিক সন্ধা: এক্সেকিউচাৰে প্ৰথমে ৰুট জাগোৱা বন্ধ কৰে, তাৰপিছত সক্ৰিয় টাছক বাতিল, টাইম হুইল খালী, ৱৰ্কাৰ থ্ৰেড মিলি যায়, আৰু শেষত ড্ৰাইভৰ মুক্ত কৰে; পিছত অহা জাগোৱাবোৰে কেৱল বন্ধ হৈ গৈ থকা ছিগনেলত মিলাই।

## ফাইল সজনি

| ফাইল                    | বিষয়                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | পেকেজ-স্তৰৰ সংক্ষেপ আৰু পাব্লিক ইণ্টাৰফেচ নিৰ্গত।                         |
| `src/task.rs`           | টাছক হেড, বাইয়াছড ৰেফাৰেন্স কাউণ্টিং, ষ্টেট মেশিন আৰু ৰে' টাছক হেণ্ডল।   |
| `src/waker.rs`          | দু-পথ ৱেকিং টেবল, ৰেফাৰেণ্ট ৱেকাৰ আৰু ক্ৰছ-কোৰ টিকেট ইনবক্স।              |
| `src/queue.rs`          | ৰেডি ৰিঙ, 'ফাৰ লিষ্ট, ক'অ'পাৰেটিভ বাজেট আৰু কোৰ কনটেক্স্ট।                |
| `src/timer.rs`          | টাইম হুইল, সুপ আৰু টাইম-আউট প্ৰিমিটিভ, চক্ৰিক টাইমাৰ আৰু পুনৰুদ্ধাৰ হুক'। |
| `src/blocking.rs`       | প্ৰয়োজনমতে সৃষ্টি, খালী-নিকাছি ব্লকিং থ্ৰেড পুল।                         |
| `src/exec.rs`           | এক্সেকিউচাৰ লু'প, ছিষ্টেম ঘড়ী আৰু সন্ধা ক্ৰম।                            |
| `src/join.rs`           | টাছক জয়েন হেণ্ডল আৰু ফলাফল প্ৰসাৰণ।                                      |
| `src/error.rs`          | টাছক বিফলতাৰ কাৰণ।                                                        |
| `examples/exec_loop.rs` | সম্পূৰ্ণ প্ৰদৰ্শন: টাছক উৎপন্ন, ইল্ড, টাইমাৰ, ব্লকিং আৰু সন্ধাত পৰিষ্কাৰ। |

## ব্যৱহাৰ আৰু ইণ্টাৰফেচ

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

সম্পূৰ্ণ প্ৰদৰ্শন `examples/exec_loop.rs`-ত চোৱা যাওক, নিৰ্দিষ্টকৰী পৰীক্ষা ব্যাকএণ্ডত চলাই।

## ইণ্টাৰফেচ

### এক্সেকিউচাৰ

`Executor<D, C = SystemClock>` এটা কোৰ কনটেক্স্টক এটা ড্ৰাইভৰৰ সৈতে জোড়া দিয়ে।

- `new`, `with_driver_clock`, `with_clock`: প্ৰথমে ছিষ্টেম ঘড়ী, ড্ৰাইভৰৰ নিজৰ ঘড়ী বা যিকোনো ঘড়ীে সৃষ্টি কৰে।
- `driver`, `ctx`, `local_wake`, `enter`: ড্ৰাইভৰ, কোৰ কনটেক্স্ট, লু'প ৱেকিং হেণ্ডল পাই লওক, বা কনটেক্স্টত প্ৰৱেশ কৰক।
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: টাছক উৎপন্ন কৰক, ব্লকিং ক্ল'জাৰ প্ৰেচাই কৰক, পুল সৃষ্টিৰ আগতে ইয়াৰ কনফিগ সেট কৰক।
- `register_reclaim`, `unregister_reclaim`: ১ Hz পুনৰুদ্ধাৰ হুক' যোগ বা মুচি কৰক।
- `block_on`：মূল future ড্ৰাইভ কৰা। প্ৰতি পৰিঘৰত প্ৰথমাংস cross-core টিকেট পৰিষ্কাৰ কৰি, সময় চকা আৰু পুনৰুদ্ধাৰৰ তেজতক আগুৱাই, এটা সংযুগ্ম বাজেটৰ পৰিঘৰ চলাই; একক কৰ্নৰ দ্ৰুত পথত স্থানীয় সৰীং, অপেক্ষমাণ টিকেট বা মূল উত্তেজকাত আৰু কাৰ্য থাকিলে পোনপটীয়াকৈ পৰৱৰ্তী পৰিঘৰলৈ যোৱা, তিনিওটা খালী হ'লেহে প্ৰত্যাগত থাকি। টাইমাৰ নাই আৰু ড্ৰাইভাৰ `has_dirty_reclaim()` সত্য নহয়ৰ ক্ষেত্ৰত `None` দি অসীম প্ৰত্যাগত থাকি, নহ'লে সৰ্বনিম্ন ডেডলাইন অনুসৰি সীমিত প্ৰত্যাগত থাকি। স্থানীয় খালী সৰীং পৰীক্ষাত কেৱল দৈৰ্ঘ্য গণনা পঢ়ি, ৰেডি ৰিং স্কেন নকৰা। নিজৰেই ড্ৰাইভ কৰা future-ৰ ভিতৰত পুনৰ্বাসন হ'লে পোনপটীয়াকৈ ত্ৰুটি দেখুৱা।
- `Clock` আৰু `LocalSpawn` আৱাসন কৰে; ধ্বংস কৰণত স্থিৰ ক্ৰমে ছিগনেল বন্ধ, টাছক বাতিল, ৱৰ্কাৰ থ্ৰেড মিলি যায়, আৰু ড্ৰাইভৰ মুক্ত কৰে।

`SystemClock` `Instant`-ক মূল বিন্দু হিচাপে লয়, পঢ়নি এক-মুখী নান'ছেকেণ্ড, ছিষ্টেম-বাতুলী সময় বাহিৰ কৰি।

### কোৰ কনটেক্স্ট আৰু টাছক

`CoreContext` ৰেডি চেডি, সক্ৰিয় টাছক টেবল, টাইম হুইল, ক্ৰছ-কোৰ টিকেট ইনবক্স আৰু ব্লকিং পুল ৰাখে।

- `new`, `with_now_ns`: শূন্যৰ পৰা বা দিয়া পঢ়নিৰ পৰা সৃষ্টি কৰে।
- `enter`: গাৰ্ড ধ্বংস নকৰা লৈ কনটেক্স্টত থাকে; `spawn`-এ টাছক উৎপন্ন কৰে।
- `drive_budget`, `drive_until_idle`, `drain_remote`: এটা ক'অ'পাৰেটিভ বাজেট পাক চলাওক, খালীলৈকে চলাওক, বা কেৱল ৰিম'ট টিকেট প্ৰসিদ্ধ কৰক।
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: সময়ৰেখা আগবাঢ়াওঁ আৰু চুচা।
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`।

`ReadyQueue` জেৰ-অল'কেচ্যন ৰেডি চেডি, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` আৰু দৈৰ্ঘ্য চুচা প্ৰদান কৰে; `drive_budget`-এ `DriveStat { polled, has_more }` ঘূৰাই দিয়ে। স্থিৰ আকৃতি `L1_RING_CAP`, `LIFO_STREAK_MAX` আৰু `COOP_BUDGET` ধ্ৰুৱকে বৰ্ণনা কৰে।

`spawn_local` আৰু `try_spawn_local`-এ বৰ্তমান প্ৰৱেশ কৰা কনটেক্স্টত টাছক উৎপন্ন কৰে, `yield_now`-এ এবাৰ ইল্ড দিয়ে আৰু পুনঃবিন্যাস FIFO পৰিবৰ্তনৰ হাতত বুজায়। `RawTask` আৰু `LocalWakeHandle`-এ টাছক-স্তৰৰ ছচেডিউলিঙ, বাতিল, ৱেকিং আৰু জয়েন প্ৰদান কৰে; `TaskSched` টাছকে ধৰি থকা ছচেডিউলাৰ চুক্তি, `TaskHdr` স্থিৰ ৫৬ বাইটৰ টাছক হেড, `current_owner_id`-এ বৰ্তমান থ্ৰেডৰ অনাৰ নম্বৰ ঘূৰাই দিয়ে।

`JoinHandle<T>`-এ `Future<Output = io::Result<T>>` আৱাসন কৰে, `is_finished`, `cancel`, `detach` আৰু `abort` প্ৰদান কৰে। `JoinResultExt`-এ ফলাফলত `exec_error`, `is_cancelled`, `is_panicked` আৰু `unwrap_or_cancel` প্ৰদান কৰে, যাতে বাতিল আৰু পাণিক বেলেগ বেলেগে সন্ধান কৰিব পাৰি।

### টাইমাৰ

`TimerWheel` চাৰি-স্তৰৰ বিটম্যাপ টাইম হুইল, `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns`-এ প্ৰত্যাৰণ, বাতিল, আগবাঢ়াওঁ আৰু চুচা কভাৰ কৰে; `TOTAL_SLOT`, `WHEEL_SPAN` আৰু `NS_PER_TICK`-এ ইয়াৰ স্থিৰ স্কেল বৰ্ণনা কৰে।

`sleep` আৰু `sleep_until`-এ অন্তৰ্নিহিত `TimerNode` থকা `Sleep` ঘূৰাই দিয়ে, মেমৰী অল'কেচ্যন নকৰে; `timeout` আৰু `timeout_at`-এ `Timeout<F>` ঘূৰাই দিয়ে, টাইম-আউটত `Elapsed` বাতৰি দিয়ে; `interval`-এ `Interval` ঘূৰাই দিয়ে, `tick`-এ চক্ৰ অনুসৰি আগবাঢ়ে আৰু সতুৰাকী পদক্ষেপবোৰ উলিট দিয়ে। `Deadline`-এ `Instant` বা নান'ছেকেণ্ড পঢ়নি গ্ৰহণ কৰে।

`register_reclaim`, `try_register_reclaim` আৰু `unregister_reclaim`-এ কনটেক্স্টত প্ৰৱেশ কৰা ৱ পুনৰুদ্ধাৰ হুক' পৰিচালনা কৰে, চক্ৰ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }`-এ এটা আগবাঢ়াওঁত প্ৰেৰিত ন'ডৰ সংখ্যা আৰু প্ৰকৃত হুক'ৰ সংখ্যা বাতৰি দিয়ে।

### ব্লকিং পুল

`BlockingPool`-এ প্ৰথম `spawn`-তহে প্ৰথম ৱৰ্কাৰ থ্ৰেড সৃষ্টি কৰে, `idle_timeout`-ৰ পিছত খালী থ্ৰেড নিজেই ওলি যায়।

- `new`, `with_wake`: লু'প ৱেকিং সূত্ৰ নাই বা থকা হ'লে সৃষ্টি কৰে।
- `spawn`: ক্ল'জাৰ প্ৰেচাই কৰি `BlockingHandle<R>` ঘূৰাই দিয়ে।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: পৰিমাণ চাওক বা পুল বন্ধ কৰক।
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: মাজদক সীমা `DEFAULT_MAX_THREAD`, মাজদক খালী `DEFAULT_IDLE_TIMEOUT`।
- `BlockingHandle`-এ `Future<Output = io::Result<R>>` আৱাসন কৰে, `is_finished`, `cancel` আৰু `abort` প্ৰদান কৰে, হেণ্ডল পেলি দিলে টাছক বাতিল হয়।
- `spawn_blocking` আৰু `try_spawn_blocking`: বৰ্তমান প্ৰৱেশ কৰা কনটেক্স্টত ক্ল'জাৰ প্ৰেচাই কৰে।

### ক্ৰছ-কোৰ ৱেকিং আৰু ত্ৰুটী

`WakeDrainQueue` অনাৰ থ্ৰেড-পক্ষৰ টিকেট ইনবক্স, `set_remote_wake`-এ লু'প ৱেকিং সূত্ৰ প্ৰতিষ্ঠা কৰে; `WakeReturn` ৰিম'ট থ্ৰেডলৈ দিয়া প্ৰোড'ছাৰ হেণ্ডল; `WakerRef` ৰেফাৰেণ্ট আৰু কাউণ্ট নবৃদ্ধি ৱেকাৰ।

প্ৰতিটো কোৰ কনটেক্স্টৰ ইনবক্স অনাৰ থ্ৰেড আৰু কনটেক্স্ট নম্বৰৰে চিপ-ৰেজিষ্টাৰত নথিভুক্ত; টাছকে টিকেট ফ্ল' আৰি লগ্নি কৰিলেহে নম্বৰৰে প্ৰোড'ছাৰ হেণ্ডল পাই লয়। ইনবক্স বন্ধ নোৱাৰলৈ নিবন্ধন নকৰা হয়, পিছত অহা টিকেট প্ৰেচাই-কাৰীয়েই স্থানত মুক্ত কৰে।

`ExecError`-এ টাছক বাতিল, টাছক পাণিক, এক্সেকিউচাৰ নাথকা, আৰু এক্সেকিউচাৰ বন্ধ হোৱা — এইবোৰ পৃথক কৰে, আৰু `std::io::Error`-লৈ ৰূপান্তৰ কৰিব পাৰি।
