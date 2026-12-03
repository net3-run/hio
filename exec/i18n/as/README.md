# hio_exec

hio-ৰ এক-কোৰ চিডুলিঙ-ৰ কোৰ্নেল। একটাকৈ OS থ্ৰেড-এ একটাকৈ এক্সিকিউচন কোৰ একক ভাৱে দখল কৰে; টাস্ক, ৰেডি কিউ, টাইমাৰ হুইল আৰু ব্লকিং পুল — সকলো সেই থ্ৰেড-ৰ। চিডুলিঙ-ৰ হট পাথত কোনো লক নাপৰে, এটোমিক ইণষ্ট্ৰাউচন-ও নাপৰে।

ই ওপৰৰ স্তৰলৈ তিনিটা জিনিস প্ৰদান কৰে: টাছক সৃষ্টি কৰি জাগোৱা, ডেডলাইন অনুসৰি টাছক জাগোৱা, আৰু ব্লকিং কলবোৰ কোৰ-বাহিৰ থ্ৰেডক বুজায়। সম্পূৰ্ণ ইভেণ্টসমূহ কলকাৰীৰ ড্ৰাইভৰে পঠিয়ায়, সেয়ে একে কোৰ্নেলটোৱে বাস্তৱ প্ল্যাটফৰ্ম ড্ৰাইভৰত আৰু চুৰা মেমৰীৰ নিৰ্দিষ্টকৰী পৰীক্ষা ব্যাকএণ্ডত দুয়োটা পৰিৱেশত চলাব পাৰে।

## প্ৰাৱণতা মূল্যায়ন

${ ./bench.md }

## মূল বৈশিষ্ট্য

- বাইয়াছড ৰেফাৰেন্স কাউণ্টিং: ৫৬ বাইটৰ টাছক হেডে অনাৰ থ্ৰেডত সাধাৰণ কাউণ্ট ব্যৱহাৰ কৰে, কেৱল ক্ৰছ-কোৰ ক্ল'ণ হোৱা ৱেকাৰবোৰেই ৰিম'ট কাউণ্ট লয়; স্থানীয় জাগোৱা, ক্ল'নিং আৰু মুক্তকৰণ — সকলো সাধাৰণ পঢ়া-লিখা।
- পেজীড টাস্ক স্লট: 128–2048 বাইটৰ পাঁচটা সাইজ ক্লাছ 16-বাইট এলাইনমেন্টত 16 KiB পেজৰ পৰা কাটি উলোৱা হয়, প্ৰতি-কোৰ-স্বত্ব ফ্ৰী-ব্লক ক্যাচ থাকে; স্পন আৰু কমপ্লিট-ৰ হট পাথত এটোমিক ইণষ্ট্ৰাউচন নাপৰে, টাস্ক-ৰ প্ৰাণকাললৈ অ্যাড্ৰেছ অপৰিৱৰ্তনীয়; পোৱা পেজ-ব্লক সকলো উলিওৱা হ'লে পেজ পোনপটীয়াকৈ গ্লোবাল অ'লেচাৰলৈ ঘূৰাই দিয়া হয়, এটা 1 Hz বিট ধৰি অপ্ৰয়োগ হ'লে সাইজ ক্লাছ-ৰ ক্যাচ ব্লকবোৰো পেজলৈ ঘূৰাই দিয়া হয়, idle কোৰে দীৰ্ঘসময় মেমৰী নধৰে। 16-বাইটতকৈ বেছি এলাইনমেন্ট-আৱিষ্যক future-বোৰ পৃথক হিপ অ'লেচনলৈ ফলবাক কৰে।
- জাৰো এটোমিক ৰুট উইক: `block_on`-ৰ ৰুট future-ৰ উইকাৰে reference count আৰু wake bit মালিক থ্ৰেড-ৰ সাধাৰণ unit-ত ৰাখে; local wake, clone আৰু release-ত এটোমিক ইণষ্ট্ৰাউচন নাপৰে; আন থ্ৰেডলৈ cloned হ'লেহে strong ref-ত আপগ্ৰেড কৰি এটোমিক ফীল্ডৰ জৰিয়তে ন'টিফাই কৰা হয়। cross-core wake lock-free hook slot-ৰ জৰিয়তে প্ৰেৰণ কৰা হয়, প্ৰতিটো wake-ৰ বাবে লক নাখোৱা হয়; shutdown signal-ত পৰবে cross-core signal শেষ হ'লৈ বৈ, তাৰ পিছত বাকী local ref-বোৰ strong ref count-লৈ ৰূপান্তৰ কৰা হয়; late-arriving উইকাৰ শেষ-বছৰ থ্ৰেডে সংগ্ৰহ কৰে।
- single-entry লুপ: executor-এ প্ৰতিটো round-ত একপৰমatta context entry কৰে; wake ticket, time advance আৰু task drive — সপোনো entry state ব্যৱহাৰ কৰে; timer নথকা round-ত 64-round বিটত lazily clock reclaim কৰা হয়, idle বা pure local loop-ত প্ৰতি-round-ত clock-লৈ call নকৰা হয়।
- remote-wake-চালিত adaptive spin: প্ৰকৃত cross-core ticket reflux হ'লে বা ৰুট future-ই remote wake দেখা পালেহে park budget `SHORT_SPIN_CNT`-ত ৰিছেট হয়; প্ৰতি-স্পিনত কাৰ্য নাপালে আধা কৰা হয়। pure single-core I/O loop-ত kernel wait-ৰ আগত spin শূন্য, remote producer burst-ৰ পিছত তাৰ পিৰা next wake ধৰিব পাৰে।
- টাস্ক-ই reference নধৰে: core context-ৰ পৰা derived task-ই context number, inbox pointer আৰু generation ধৰি ৰাখে; generation আৰু release-ত প্ৰতিটো reference count-ত এটা কম; cross-core ticket পোনপটীয়াকৈ সেই inbox-লৈ যায়, global registry scan নকৰা হয়। inbox generation-ৰ পৰিৱৰ্তনত পুনৰ্ব্যৱহাৰ হয়, expired ticket sender-লৈ ঘূৰি যায়, সেয়েহে late-arriving উইকাৰ নতুন context-লৈ লিখিব নাপায়।
- জেৰ-অল'কেচ্যন ৰেডি চেডি: ২ KB স্থিৰ ৰিঙটো প্ৰথম-স্তৰৰ কেচত থাকে, ইয়াৰোপৰি এটা সাম্প্ৰতিক জাগোৱা স্ল'ট আৰু এটা টাছক হেড ফিল্ড ব্যৱহাৰ কৰি বনোৱা ইনট্ৰুছিভ 'ফাৰ লিষ্ট আছে; ঢৌৰ পিছত চেডিটো স্থিৰ স্থানলৈ ঘূৰি আহে।
- constant-time টাইমিং: চাৰি-স্তৰৰ 64-slot bitmap timer wheel মুঠত 4 KiB; next deadline bitmap rotation আৰু trailing-zero count-এ এতেকে নিৰ্ণয় কৰে, empty slot সকলো skip কৰা হয়। `with_tick_ns`-ৰে tick 250 µs বা 500 µs-লৈ সলনি কৰিব পাৰি, চাৰি-স্তৰ 64-slot লে-আউট আৰু 4 KiB footprint অপৰিৱৰ্তনীয়, full-wheel representable span tick-ৰ সৈতে কম হয়; sub-tick deadline-বোৰ precise-nanosecond fast path-ত যায়, expiry-ৰ আগত linked list অপৰিৱৰ্তিত, cascade-ত পোৱা deadline-সকলো batch re-distribute কৰা হয়, একেই slot-ত FIFO-ত থাকে। batch cancel-ত current minimum সলাই দি এয়ােটা reclaim কৰা হয়, এক-এক-কৈ re-scan নকৰা হয়।
- weighted group scheduling: auxiliary scheduling group-বোৰ minimum scaled virtual run time-ৰ পৰা pick কৰা হয়; share conversion-ত pre-computed fixed-point reciprocal ব্যৱহাৰ কৰি, এটামাৰি mul-add, এটামাৰি right-shift-ত billing কৰা হয়, integer division নকৰা হয়; billing-ত প্ৰতি-৮-task-ত monotonic clock এয়ােটা sample কৰা হয়, batch mean-ত প্ৰতি-task-ত charge কৰা হয়, share feedback ধৰি ৰখা একে clock call কমায়; auxiliary group-ক কামত ল'নাকোৰ idle reset সম্পূৰ্ণ skip কৰে।
- idle মেমৰী reclaim: 1 Hz reclaim hook loop-ৰ সৈতে আগবাঢ়ে; slot table, buffer pool বা driver-এ idle physical মেমৰী ঘূৰাই দিব পাৰে, dedicated timer task প্ৰয়োজন নাই; hook generation-যুক্ত dense slot table-ত ৰখা, deregister আৰু liveness check — দুটোই constant time; beat snapshot একেই buffer পুনৰ্ব্যৱহাৰ কৰে, steady state-ত allocation নকৰা হয়; task slot table-ৰ idle size class-বোৰো এই beat-ত থাকে, আৰু ক্যাচ ব্লক থাকিলেহে next reclaim time park limit-ত যোগ কৰা হয়।
- lazy-start ব্লকিং পুল: প্ৰথম blocking task-ইহে worker thread সৃষ্টি কৰে; idle timeout-ৰ পিছত thread নিজে exit কৰে; blocking ক্ষমতা ব্যৱহাৰ নকৰাকোৰ thread-ৰা নধৰে; result lock-free single-value channel-ৰে ঘূৰাই দিয়া হয়; wait-ৰ পক্ষ-এ polling-ত লক নধৰে, cancellation আৰু pool shutdown — দুটোই definite error-ত ৰূপান্তৰিত হয়।
- ক্ৰমিক সন্ধা: এক্সেকিউচাৰে প্ৰথমে ৰুট জাগোৱা বন্ধ কৰে, তাৰপিছত সক্ৰিয় টাছক বাতিল, টাইম হুইল খালী, ৱৰ্কাৰ থ্ৰেড মিলি যায়, আৰু শেষত ড্ৰাইভৰ মুক্ত কৰে; পিছত অহা জাগোৱাবোৰে কেৱল বন্ধ হৈ গৈ থকা ছিগনেলত মিলাই।
- `no_std` + `alloc` dual-track: default `std` feature-ই system clock, blocking thread pool আৰু stdlib error conversion প্ৰদান কৰে; default feature বন্ধ কৰিলে, scheduling kernel, timer wheel আৰু ticket inbox সম্পূৰ্ণ compile কৰি; local state-ত unified slot interface-য়ে ধৰি থাকে; bare-metal platform-ত `register_bare_tls_hook`-ৰে "current core number + per-core slot pointer" callback দাখিল কৰিব পাৰি; দাখিল নকৰিলে core 0-ৰ built-in static slot-লৈ ফলবাক কৰা হয়।

## ফাইল সজনি

| ফাইল                    | বিষয়                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | পেকেজ-স্তৰৰ সংক্ষেপ আৰু পাব্লিক ইণ্টাৰফেচ নিৰ্গত।                         |
| `src/task/`             | টাছক হেডাৰ, বি
| `src/slab.rs`           | per-core size-class task slot cache, 16 KiB paging আৰু page-level reclaim।  |
| `src/tls.rs`            | core-local state unified slot, host thread-local আৰু bare-metal slot callback।   |
| `src/cold_mutex.rs`     | cold-path mutex: host `Mutex` বা bare-metal single-byte spinlock।      |
| `src/portable.rs`       | panic collection, ref-count overflow termination আৰু yield fallback।             |
| `src/waker.rs`          | দু-পথ ৱেকিং টেবল, ৰেফাৰেণ্ট ৱেকাৰ আৰু ক্ৰছ-কোৰ টিকেট ইনবক্স।              |
| `src/queue/`            | ৰেডি-ৰিং, ওভাৰফ্ল'ৱ লিংক লিষ্ট, সহকাৰী বাজেট আৰু কোৰ কঠক।             |
| `src/timer/`            | টাইমাৰ ৱিল, সুপ্তি আৰু টাইম-আউট প্ৰিমাৰি, চক্ৰধৰ্মী টাইমাৰ আৰু পুনৰুদ্ধাৰ হুক।       |
| `src/blocking.rs`       | on-demand creation, idle-exit blocking thread pool (`std`-ৰ মাত্ৰ)।       |
| `src/exec/`             | এক্সিকুটাৰ লুপ, ছিষ্টেম ক্লক আৰু বন্ধ ক্ৰম।                   |
| `src/join.rs`           | টাছক জয়েন হেণ্ডল আৰু ফলাফল প্ৰসাৰণ।                                      |
| `src/comb.rs`           | zero-allocation `join`, `try_join`, `select` আৰু `Either`। |
| `src/error.rs`          | টাছক বিফলতাৰ কাৰণ।                                                        |
| `examples/exec_loop.rs` | সম্পূৰ্ণ প্ৰদৰ্শন: টাছক উৎপন্ন, ইল্ড, টাইমাৰ, ব্লকিং আৰু সন্ধাত পৰিষ্কাৰ। |

## ব্যৱহাৰ আৰু ইণ্টাৰফেচ

```rust
//! deterministic mock backend-ত `Executor` চালনা কৰা: task derive কৰা,
//! cooperative yield, sleep/interval/timeout-ৰ বাবে wait, blocking
//! closure offload, 1 Hz reclaim hook mount, আৰু executor destruct
//! কৰাৰ সময়ত background task cancel-ৰ প্ৰদৰ্শন।

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// reclaim beat count গণনা কৰা।
struct TickHook {
  /// প্ৰাপ্ত beat-ৰ সংখ্যা।
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// ধনি future-টো drop কৰিলে এটা flag set কৰা।
struct DropProbe {
  /// main thread-ৰ সৈতে share কৰা flag।
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// collect কৰা value-ৰ প্ৰদৰ্শন।
struct Summary {
  /// derived task-ৰ output, `JoinResultExt`-ৰে পঢ়া।
  joined: u32,
  /// free entry-ৰ পৰা derived task-ৰ output।
  nested: u32,
  /// offloaded blocking closure-ৰ output।
  offloaded: u32,
  /// ৰুট future sleep-ৰ সময়ত প্ৰাপ্ত reclaim beat-ৰ সংখ্যা।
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
    // derived task value-ৰ আগত তেজেকোৰা yield কৰে।
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // free entry-এ এই thread-ৰ entry context-লৈ pointer কৰে।
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // blocking closure core-ৰ বাহিৰত চলি, loop-ৰে result পুনৰ্বৰ্তন কৰে।
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // প্ৰতি-পাৰিৱৰ্তন-ত একটাকৈ beat, একেই 4 KiB timer wheel-ই supply কৰে।
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // inner sleep deadline-ৰ তুলাত, race-টো timeout আগতে শেষ কৰে।
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // cancel কৰা task-এ cancel report কৰে, return value নকৰে।
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // simulated clock একটাকৈ interval পার হ'লে, 1 Hz hook trigger কৰে।
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // background task-এ এইখিনিত park কৰে; executor drop-ই cancel কৰে।
    // probe future-ই capture কৰে, সেয়েহে unpoll-কৰা task-ও drop কৰে।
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

`Executor<D, C = SystemClock>` — `std`-ত `ExecutorWithClock<D, C>`-ৰ alias; একটাকৈ core context-ক একটাকৈ driver-ৰ সৈতে একত্ৰিত কৰে; bare-metal-ত system clock নাই, সেয়েহে `Executor<D, C>`-ত clock type দৰ্শন কৰিব লাগিব। single generic struct-ই দুয়োটা build ধৰি ৰাখে, loop আৰু shutdown order — এয়ােটাে প্ৰতিলিপি কৰা হয়।

- `new`, `with_driver_clock`, `with_clock`: প্ৰতিয়েন system clock, driver-ৰ নিজৰ clock, বা arbitrary clock-ত build কৰা; `new` `std`-ৰ মাত্ৰ।
- `driver`, `ctx`, `local_wake`, `enter`: ড্ৰাইভৰ, কোৰ কনটেক্স্ট, লু'প ৱেকিং হেণ্ডল পাই লওক, বা কনটেক্স্টত প্ৰৱেশ কৰক।
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: task derive, blocking closure submit, pool creation-ৰ আগত config setup; পিছতকৈ দুটা `std`-ৰ মাত্ৰ।
- `set_poll_budget`, `poll_budget`: polling budget install বা পঢ়া; `PollBudget`-ত cooperative task budget আৰু user-space busy-poll budget আছে, `from_mode`-ই `PollMode::BusyPoll`-ক 50 µs-তকৈ কমি spin window-লৈ map কৰে, বাকী wait strategy-ত interrupt budget ধৰি ৰাখে।
- `register_reclaim`, `unregister_reclaim`: ১ Hz পুনৰুদ্ধাৰ হুক' যোগ বা মুচি কৰক।
- `block_on`: ৰুট future চালনা। প্ৰতি-round-ত আগতে cross-core ticket clear, timer wheel আৰু reclaim beat advance, এক round cooperative budget চালনা; single-core fast path-ত local queue, pending ticket, বা ৰুট wake-ত কাৰ্য থাকিলে পোনপটীয়াকৈ next round-লৈ যায়, তিনিওটা empty হ'লেহে wait কৰে। Timer নথাকৈ আৰু driver-ৰ `has_dirty_reclaim()` false হ'লে `None`-ই infinite block, নহ'লে nearest deadline-ত bounded wait। Local empty queue check-ত length count পঢ়ে, ready ring scan নকৰে। Timer wheel-ত deadline নাই, reclaim hook নাই, driver clean — এই round-ত clock পঢ়া skip, reading আগৰ advance-ৰ সৈতে থাকে; তাৰ পিছত mount কৰা relative deadline আৰু periodic beat-এ clock-ৰে reading refresh কৰি, absolute time-লৈ resolve কৰে। নিজৰ driver-ৰ future-ৰ ভিতৰত re-entry-ত direct error।
- `Clock` আৰু `LocalSpawn` আৱাসন কৰে; ধ্বংস কৰণত স্থিৰ ক্ৰমে ছিগনেল বন্ধ, টাছক বাতিল, ৱৰ্কাৰ থ্ৰেড মিলি যায়, আৰু ড্ৰাইভৰ মুক্ত কৰে।

`SystemClock`-ই `Instant`-ক origin কৰি, reading-ত monotonic nanosecond, system suspend time exclude কৰি, `std`-ৰ মাত্ৰ। Bare-metal-ত caller-ই `with_clock`-ৰে নিজৰ `Clock` দি কৰে।

### কোৰ কনটেক্স্ট আৰু টাছক

`CoreContext` ৰেডি চেডি, সক্ৰিয় টাছক টেবল, টাইম হুইল, ক্ৰছ-কোৰ টিকেট ইনবক্স আৰু ব্লকিং পুল ৰাখে।

- `new`, `with_now_ns`: শূন্যৰ পৰা বা দিয়া পঢ়নিৰ পৰা সৃষ্টি কৰে।
- `enter`: গাৰ্ড ধ্বংস নকৰা লৈ কনটেক্স্টত থাকে; `spawn`-এ টাছক উৎপন্ন কৰে।
- `drive_budget`, `drive_until_idle`, `drain_remote`: এটা ক'অ'পাৰেটিভ বাজেট পাক চলাওক, খালীলৈকে চলাওক, বা কেৱল ৰিম'ট টিকেট প্ৰসিদ্ধ কৰক।
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: timeline advance আৰু query; `next_deadline_ns`-ই প্ৰতি-mount, cancel, advance-ত refresh হ'ল cache পঢ়ে, query-ই timer wheel borrow নকৰে।
- `next_slab_reclaim_ns`: task slot idle reclaim-ৰ next 1 Hz beat, ক্যাচ ব্লক থাকিলেহে return কৰে।
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `ready`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` — `std`-ৰ মাত্ৰ।

`ReadyQueue` zero-allocation ready queue, `CoreContext::ready`-ৰে access কৰা, internally `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` আৰু length query-ৰে গঠিত; `drive_budget`-ই `DriveStat { polled, has_more }` return কৰে। Fixed shape-বোৰ `L1_RING_CAP`, `LIFO_STREAK_MAX` আৰু `COOP_BUDGET` constant-ত define কৰা।

`spawn_local` আৰু `try_spawn_local` — current entered context-লৈ task derive, `yield_now` — একটা yield, FIFO end-লৈ re-schedule দি; `RawTask`-ই task-level scheduling, cancellation, wakeup, join প্ৰদান কৰে; `TaskSched` — task-ৰ carried scheduler contract, `TaskHdr` — fixed 56-বাইট task header, `current_owner_id` — current thread-ৰ owner number return কৰে।

`JoinHandle<T>`-ৰ join task completion notification-ৰে FIFO end-ত queue কৰা হয়, nearest wake slot-ত নকৰা হয়: just-completed task-ৰ same-level tasks সাধাৰণতে same round-ত শেষ হয়, join-ৰ পক্ষ-ক আগতে চলালে পুনৰ block কৰিব। `JoinHandle<T>`-ই `Future<Output = ExecResult<T>>` implement কৰে; `std`-ত এই alias `io::Result<T>`, bare-metal-ত allocation-নিৰপেক্ষ `hio_trait::IoResult<T>`; `is_finished`, `cancel`, `detach` আৰু `abort` প্ৰদান কৰে। `JoinResultExt`-ই result-ত `exec_error`, `is_cancelled`, `is_panicked` আৰু `unwrap_or_cancel` প্ৰদান কৰে, cancellation আৰু panic — দুটা পৃথক কৰি handle কৰিব পাৰি।

### টাইমাৰ

`TimerWheel` — চাৰি-স্তৰ bitmap timer wheel; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, `next_deadline_ns` — mount, cancel, advance, query-ৰ coverage; `SLOT_CNT`, `WHEEL_SPAN` আৰু `NS_PER_TICK` — fixed slot আৰু default tick; `tick_ns` আৰু `span_ns` — runtime tick আৰু maximum representable span report কৰে। `WHEEL_SPAN` সদায় tick-ত count কৰে (2²⁴ beat), সেয়েহে `span_ns = WHEEL_SPAN × tick_ns`: default 1 ms ≈ 4.7 ঘণ্টা, 250 µs ≈ 70 মিনিট, 125 µs ≈ 35 মিনিট।

`sleep` আৰু `sleep_until` — embedded `TimerNode`-যুক্ত `Sleep` return কৰে, allocation নকৰে; node-ই first poll-ত in-place init কৰে, সেয়েহে inner future ready-হ'লে, unpoll-কৰা `Timeout`-ই deadline desc লিখে মাত্ৰ, node build নকৰে, `node`-ই first poll-ৰ আগত `None` return কৰে। `timeout` আৰু `timeout_at` — `Timeout<F>` return কৰে, timeout-ত `Elapsed` report কৰে; `interval` — `Interval` return কৰে, `tick` period-ত advance কৰি backlog beat skip কৰে। `Deadline`-ই `Instant` (`std`-ৰ মাত্ৰ) বা nanosecond reading গ্ৰহণ কৰে।

`register_reclaim`、`try_register_reclaim` আৰু `unregister_reclaim` কনটেক্সটত প্ৰৱেশ কৰা ১ Hz পুনৰ্প্ৰাপ্তি হুকসমূহ পৰিচালনা কৰে, পৰ্যায় `RECLAIM_INTERVAL_NS`, নিবন্ধনৰ ফলত প্ৰজন্মসহ `ReclaimId` ঘূৰাই দিয়ে; `TimerStat { fired, reclaimed }` এ একবাৰ আগবাঢ়নত ট্ৰিগাৰ হোৱা ন'ডৰ সংখ্যা আৰু চলাওৱা হুকৰ সংখ্যাৰ বাৰ্তা দিয়ে।

`WeakReclaim<T>` ৰে `Rc<T>` ক দুৰ্বল পৰামৰ্শলৈ ৰূপান্তৰ কৰি নিবন্ধন কৰে, পুনৰ্প্ৰাপ্তি প্ৰভাৱে মালিকৰ জীৱনকাল বৃদ্ধি নকৰে: প্ৰতি প্ৰভাৱত এবাৰ উন্নীত কৰাৰ চেষ্টা কৰা হয়, মালিক মুক্ত হ'লে শূন্য ক্ৰিয়া হৈ পৰে, `is_alive` আৰু `has_reclaim` দুয়ো `false` ঘূৰাই দিয়ে, খালী চক্ৰ ইয়াৰ ভিত্তিত অসীমকাললৈ থিয়াই ৰাখে। `new` ৰে মালিকক পেকে, `is_alive` ৰে প্ৰত্যক্ষভাৱে সঁচা পৰীক্ষা কৰে।

### ব্লকিং পুল

blocking pool `std` feature-ৰ ভিতৰত। `BlockingPool`-ই first `spawn`-তহে first worker thread সৃষ্টি কৰে; `idle_timeout` পার হ'লে thread নিজে exit কৰে।

- `new(cfg)` আৰু `with_wake(cfg, wake)`: কনফিগাৰেশ্যন অনুসৰি প'ল সৃষ্টি কৰে, পিছটোৱে চক্ৰ উপজাগৰ উৎস লগালে।
- `spawn`: ক্ল'জাৰ প্ৰেচাই কৰি `BlockingHandle<R>` ঘূৰাই দিয়ে।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: পৰিমাণ চাওক বা পুল বন্ধ কৰক।
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: default limit `DEFAULT_MAX_THREAD`, default idle `DEFAULT_IDLE_TIMEOUT`; `worker_init` — প্ৰতি-থ'ৰ্কেৰ প্ৰথম task-ৰ আগত এয়াোটা পৰিচালিত হ'বলৈ hook, default no-op; platform-ই energy-efficiency core binding বা background QoS set কৰিব পাৰে।
- `BlockingHandle`-এ `Future<Output = io::Result<R>>` আৱাসন কৰে, `is_finished`, `cancel` আৰু `abort` প্ৰদান কৰে, হেণ্ডল পেলি দিলে টাছক বাতিল হয়।
- `spawn_blocking` আৰু `try_spawn_blocking`: বৰ্তমান প্ৰৱেশ কৰা কনটেক্স্টত ক্ল'জাৰ প্ৰেচাই কৰে।

### ক্ৰছ-কোৰ ৱেকিং আৰু ত্ৰুটী

`WakeDrainQueue` হৈছে মালিক থ্ৰেডৰ পক্ষত টিকিট বক্স, `set_remote_wake` ৰে চক্ৰ উপজাগৰ উৎস স্থাপন কৰে; `WakeReturn` হৈছে দূৰৱৰ্তী থ্ৰেডক হেৰাওৱা উৎপাদক হেণ্ডেল।

প্ৰতিটো কোৰ কনটেক্স্টৰ ইনবক্স অনাৰ থ্ৰেড আৰু কনটেক্স্ট নম্বৰৰে চিপ-ৰেজিষ্টাৰত নথিভুক্ত; টাছকে টিকেট ফ্ল' আৰি লগ্নি কৰিলেহে নম্বৰৰে প্ৰোড'ছাৰ হেণ্ডল পাই লয়। ইনবক্স বন্ধ নোৱাৰলৈ নিবন্ধন নকৰা হয়, পিছত অহা টিকেট প্ৰেচাই-কাৰীয়েই স্থানত মুক্ত কৰে।

`ExecError` — task cancellation, task panic, executor missing, executor closed — প্ৰকৃতি পৃথক কৰে; `std`-ত `std::io::Error`-লৈ convert, bare-metal-ত `hio_trait::IoError`-লৈ, concrete cause raw system code field-ত encodes, `JoinResultExt`-ই cancellation আৰু panic — দুটা পৃথক কৰি handle কৰিব পাৰে। `TaskWakeRef` — 8-বাইট zero-atomic handle, `TaskHdr` — 56-বাইট; দুটোই compile-time `assert_size!`-ত pin কৰা।

## প্ৰাৱণতা মূল্যায়ন বিতং

${ ./bench/detail.md }
