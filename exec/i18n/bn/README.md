[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-এর সিঙ্গেল-কোর শিডিউলিং কোর। একটি অপারেটিং সিস্টেম থ্রেড একটি এক্সিকিউশন কোর একচেটিয়াভাবে ধারণ করে; টাস্ক, রেডি কিউ, টাইমার হুইল ও ব্লকিং পুল—সবই এই থ্রেডের অধিকারে। শিডিউলিং হটপথে লক নেই, অ্যাটমিক ইনস্ট্রাকশনও নেই।

এটি উপরের স্তরে তিনটি জিনিস দেয়: টাস্ক তৈরি ও জাগ্র করা, ডেডলাইন অনুসারে টাস্ক জাগ্র করা, আর ব্লকিং কল কোর-বাইরের থ্রেডে হস্তান্তর করা। সম্পন্ন ইভেন্ট কলকার ড্রাইভারের মাধ্যমে প্রেরিত হয়, তাই একই কোর সত্যিকারের প্ল্যাটফর্ম ড্রাইভারে চলে, আবার শুধুমাত্র মেমোরিভিত্তিক ডিটারমিনিস্টিক টেস্ট ব্যাকএন্ডেও।

## মূল বৈশিষ্ট্য

- বাইয়াসড রেফারেন্স কাউন্টিং: ৫৬ বাইটের টাস্ক হেড অওনার থ্রেডে সাধারণ কাউন্ট ব্যবহার করে; শুধুমাত্র ক্রস-কোর ক্লোন্ড ওয়াকারই রিমোট কাউন্টে যায়—স্থানিক ওয়াক, ক্লোনিং ও রিলিজ সবই সাধারণ রিড-রাইট।
- টাস্ক রেফারেন্স ধারণ করে না: কোর কনটেক্সটের মাধ্যমে উৎপন্ন টাস্ক শুধুমাত্র নিজের থ্রেড ও কনটেক্সট আইডি রেকর্ড করে; তৈরি ও রিলিজ—প্রতিটির রেফারেন্স কাউন্ট এক করে কম। ইনবক্স টিকিট রিটার্ন করলে তবেই আইডি অনুসারে খোঁজা হয়।
- শূন্য-অ্যালাকেশন রেডি কিউ: ২ KB ফিক্সড রিং L1 ক্যাশেতে নিয়মিত থাকে; সাথে একটি রিসেন্ট ওয়াক স্লট এবং টাস্ক হেড ফিল্ড রিইউজ করে এমন একটি ইনভেসিভ ওভারফ্লো লিংকড লিস্ট—পিক স্পাইকে পরে কিউ ফিক্সড অকিউপেন্সিতে ফিরে আসে।
- ধ্রুবক-সময় টাইমিং: চার-স্তরের ৬৪-স্লট বিটম্যাপ টাইমার হুইল মিলিয়ে ৪ KB জায়গা নেয়; পরবর্তী ডেডলাইন বিটম্যাপ রোটেশন ও ট্রেইলিং-জিরো কাউন্ট একবারে নির্ণয় হয়, খালি স্লট সম্পূর্ণ বাদ পড়ে।
- আইডল মেমোরি রিকোয়ারি: ১ Hz রিকোয়ারি হুক লুপের সাথে এগিয়ে যায়; স্লট টেবিল, বফার পুল বা ড্রাইভার এতে করে আইডল ফিজিক্যাল মেমোরি ফেরত দিতে পারে—আলাদা ডেডিকেটেড টাইমার টাস্কের প্রয়োজন নেই।
- লেজি-স্টার্ট ব্লকিং পুল: প্রথম ব্লকিং টাস্কের সময়ই ওয়ার্কার থ্রেড তৈরি হয়; আইডল টাইমআউট পেরিয়ে থ্রেড নিজে বেরিয়ে যায়; ব্লকিং ব্যবহার না করা কোরে কোনো থ্রেড বাকি থাকে না।
- ক্রমবিন্যসিত শাটডাউন: এক্সিকিউটর প্রথমে রুট ওয়াক বন্ধ করে, তারপর সক্রিয় টাস্ক বাতিল, টাইমার হুইল খালি, ওয়ার্কার থ্রেড জয়েন, শেষে ড্রাইভার রিলিজ; দেরিতে আসা ওয়াক শুধুই বন্ধ সিগনালে লাগে।

## ফাইল লেআউট

| ফাইল                    | বিষয়বস্তু                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | প্যাকেজ-স্তরের পরিচিতি ও পাবলিক ইন্টারফেস এক্সপোর্ট।                           |
| `src/task.rs`           | টাস্ক হেড, বাইয়াসড রেফারেন্স কাউন্টিং, স্টেট মেশিন ও রাউ টাস্ক হ্যান্ডেল।     |
| `src/waker.rs`          | ডুয়াল-পাস ওয়াক টেবিল, বোরোড ওয়াকার ও ক্রস-কোর টিকিট ইনবক্স।                 |
| `src/queue.rs`          | রেডি রিং, ওভারফ্লো লিস্ট, কো-অপারেটিভ বাজেট ও কোর কনটেক্সট।                    |
| `src/timer.rs`          | টাইমার হুইল, স্লিপ ও টাইমআউট প্রাইমিটিভ, পার্যায়বৃত্ত টাইমিং ও রিকোয়ারি হুক। |
| `src/blocking.rs`       | প্রয়োজনে তৈরি, আইডলে বেরিয়ে যাওয়া ব্লকিং থ্রেড পুল।                         |
| `src/exec.rs`           | এক্সিকিউটর লুপ, সিস্টেম ক্লক ও শাটডাউন ক্রম।                                   |
| `src/join.rs`           | টাস্ক জয়েন হ্যান্ডেল ও রেজাল্ট এক্সটেনশন।                                     |
| `src/error.rs`          | টাস্ক ব্যর্থতার কারণ।                                                          |
| `examples/exec_loop.rs` | সম্পূর্ণ ডেমো: টাস্ক স্পন, ইলড, টাইমিং, ব্লকিং ও শাটডাউনে ক্লিনআপ।             |

## ব্যবহার ও ইন্টারফেস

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

সম্পূর্ণ ডেমো `examples/exec_loop.rs`-এ দেখুন; ডিটারমিনিস্টিক টেস্ট ব্যাকএন্ডে চলে।

## ইন্টারফেস

### এক্সিকিউটর

`Executor<D, C = SystemClock>` একটি কোর কনটেক্সটকে একটি ড্রাইভারের সাথে বাঁধা রাখে।

- `new`, `with_driver_clock`, `with_clock`: যথাক্রমে সিস্টেম ক্লক, ড্রাইভারের নিজস্ব ক্লক, বা যেকোনো ক্লকে তৈরি।
- `driver`, `ctx`, `local_wake`, `enter`: ড্রাইভার, কোর কনটেক্সট, লুপ ওয়াক হ্যান্ডল ফেরত নেওয়া, অথবা কনটেক্সটে প্রবেশ।
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: টাস্ক স্পন, ব্লকিং ক্লোজার সাবমিট, পুল তৈরির আগে তার কনফিগ সেট।
- `register_reclaim`, `unregister_reclaim`: ১ Hz রিকোয়ারি হুক যোগ বা মুছুন।
- `block_on` : মূল future চালিত করে। প্রতি রাউন্ডে প্রথমে ক্রস-কোর টিকিট মুছে ফেলা হয়, সময়-চাকা ও রিক্লেম বিট এগিয়ে নেওয়া হয়, এবং একটি সহযোগী-বাজেট চক্র সম্পন্ন করা হয়; সিঙ্গেল-কোর ফাস্ট পাথ লোকাল কোয়, অপেক্ষমাণ টিকিট, বা রুট ওয়েকআপে কাজ থাকলে সরাসরি পরবর্তী রাউন্ডে প্রবেশ করে, তিনটিরই ফাঁকা হলে তবেই অপেক্ষায় থাকে। কোনো টাইমার না থাকলে এবং ড্রাইভারের `has_dirty_reclaim()` মিথ্যা হলে `None` পাঠানো হয়, ফলে অসীম ব্লকিং ঘটে; অন্যথায় নিকটতম ডেডলাইন অনুযায়ী সীমিত অপেক্ষা করা হয়। লোকাল খালি-কোয় যাচাই শুধুমাত্র দৈর্ঘ্য কাউন্ট পড়ে, রেডি রিং স্ক্যান করে না। নিজস্ব চালিত future-এর ভিতরে পুনঃপ্রবেশ করলে সরাসরি এরর সৃষ্টি হয়।
- `Clock` ও `LocalSpawn` ইমপ্লিমেন্ট করে; ডিস্ট্রাক্টর ফিক্সড ক্রমে সিগনাল বন্ধ, টাস্ক বাতিল, ওয়ার্কার থ্রেড জয়েন ও ড্রাইভার রিলিজ করে।

`SystemClock`-এর মূলবিন্দু `Instant`; পড়ার মান মনোটোনিক ন্যানোসেকেন্ড, সিস্টেম স্লিপ সময় বাদ।

### কোর কনটেক্সট ও টাস্ক

`CoreContext` রেডি কিউ, সক্রিয় টাস্ক টেবিল, টাইমার হুইল, ক্রস-কোর টিকিট ইনবক্স ও ব্লকিং পুল ধারণ করে।

- `new`, `with_now_ns`: শূন্য বা প্রদত্ত রিডিং থেকে তৈরি।
- `enter`: গার্ড ডিস্ট্রাক্ট না হওয়া পর্যন্ত কনটেক্সটে প্রবেশ; `spawn` টাস্ক স্পন।
- `drive_budget`, `drive_until_idle`, `drain_remote`: একটি কো-অপারেটিভ বাজেট চালানো, আইডল পর্যন্ত চালাতে, বা শুধু রিমোট টিকিট হ্যান্ডেল করা।
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: টাইমলাইন এগিয়ে দেওয়া ও ক্যুয়ারি করা।
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`।

`ReadyQueue` হলো শূন্য-অ্যালাকেশন রেডি কিউ; `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ও লেংথ ক্যুয়ারি দেয়; `drive_budget` ফেরত দেয় `DriveStat { polled, has_more }`। ফিক্সড শেপ কনস্ট্যান্ট `L1_RING_CAP`, `LIFO_STREAK_MAX` ও `COOP_BUDGET` দিয়ে বর্ণিত।

`spawn_local` ও `try_spawn_local` বর্তমান প্রবেশিত কনটেক্সটে টাস্ক স্পন করে; `yield_now` একবার ইল্ড করে আর রি-সচালনা FIFO এন্ডে ছেড়ে দেয়। `RawTask` ও `LocalWakeHandle` টাস্ক-স্তরের শিডিউলিং, বাতিল, ওয়াক ও জয়েন দেয়; `TaskSched` টাস্কের সাথে বহিত শিডিউলার কনট্রাক্ট, `TaskHdr` ফিক্সড ৫৬ বাইটের টাস্ক হেড, `current_owner_id` বর্তমান থ্রেডের অওনার আইডি ফেরত দেয়।

`JoinHandle<T>` `Future<Output = io::Result<T>>` ইমপ্লিমেন্ট করে; `is_finished`, `cancel`, `detach` ও `abort` দেয়। `JoinResultExt` রেজাল্টে `exec_error`, `is_cancelled`, `is_panicked` ও `unwrap_or_cancel` দেয়, যাতে ক্যানসেলেশন ও প্যানিক আলাদাভাবে হ্যান্ডেল করা যায়।

### টাইমিং

`TimerWheel` চার-স্তরের বিটম্যাপ টাইমার হুইল; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` মাউন্ট, বাতিল, এগানো ও ক্যুয়ারি কভার করে; `TOTAL_SLOT`, `WHEEL_SPAN` ও `NS_PER_TICK` তার ফিক্সড স্কেল বর্ণনা করে।

`sleep` ও `sleep_until` ইনলাইন `TimerNode`-যুক্ত `Sleep` ফেরত দেয়, মেমোরি অ্যালাকেশন হয় না; `timeout` ও `timeout_at` `Timeout<F>` ফেরত দেয়, টাইমআউটে `Elapsed` রিপোর্ট হয়; `interval` `Interval` ফেরত দেয়, `tick` পার্যায় অনুসারে এগিয়ে যায় এবং জমা জমাই টিক স্কিপ করে। `Deadline` `Instant` বা ন্যানোসেকেন্ড রিডিং গ্রহণ করে।

`register_reclaim`, `try_register_reclaim` ও `unregister_reclaim` প্রবেশিত কনটেক্সটে ১ Hz রিকোয়ারি হুক ম্যানেজ করে, পর্যায় `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` একটি এডভান্সে ট্রিগার হওয়া নোড সংখ্যা ও চালিত হুক সংখ্যা রিপোর্ট করে।

### ব্লকিং পুল

`BlockingPool` প্রথম `spawn`-এ প্রথম ওয়ার্কার থ্রেড তৈরি করে; `idle_timeout` পেরে আইডল থ্রেড নিজে বেরিয়ে যায়।

- `new`, `with_wake`: লুপ ওয়াক সোর্স ছাড়া বা সাথে তৈরি।
- `spawn`: ক্লোজার সাবমিট করে `BlockingHandle<R>` ফেরত দেয়।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: কাউন্ট দেখা বা পুল শাট ডাউন।
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ডিফল্ট সীমা `DEFAULT_MAX_THREAD`, ডিফল্ট আইডল `DEFAULT_IDLE_TIMEOUT`।
- `BlockingHandle` `Future<Output = io::Result<R>>` ইমপ্লিমেন্ট করে; `is_finished`, `cancel` ও `abort` দেয়; হ্যান্ডল ড্রপ করলেই টাস্ক বাতিল।
- `spawn_blocking` ও `try_spawn_blocking`: বর্তমান প্রবেশিত কনটেক্সটে ক্লোজার সাবমিট।

### ক্রস-কোর ওয়াক ও এরর

`WakeDrainQueue` অওনার থ্রেড পক্ষের টিকিট ইনবক্স; `set_remote_wake` লুপ ওয়াক সোর্স ইনস্টল করে; `WakeReturn` রিমোট থ্রেডে দেওয়া প্রোডিউসার হ্যান্ডল; `WakerRef` বোরোড ওয়াকার যে কাউন্ট বাড়ায় না।

প্রতিটি কোর কনটেক্সটের ইনবক্স শার্ডেড রেজিস্ট্রিতে অওনার থ্রেড ও কনটেক্সট আইডি দিয়ে নিবন্ধিত; টাস্ক টিকিট রিটার্ন করলে তবেই আইডি অনুসারে প্রোডিউসার হ্যান্ডল নেওয়া হয়। ইনবক্স বন্ধে তবেই ডি-রেজিস্টার; দেরিতে আসা টিকিট সেন্ডার জায়গাতেই রিলিজ করে।

`ExecError` টাস্ক ক্যানসেলেশন, টাস্ক প্যানিক, এক্সিকিউটর অনুপস্থিত ও এক্সিকিউটর বন্ধ—এগুলো আলাদা করে এবং `std::io::Error`-এ কনভার্ট করা যায়।
