[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio ၏ single-core scheduling kernel ဖြစ်သည်။ OS thread ၁ ခုသည် execution core ၁ ခုကို exclusive အဖြစ် သုံးပြီး tasks၊ ready queues၊ timer wheels နှင့် blocking pool တို့သည် ထို thread ကိုယ်တိုင်၏ ပိုင်ဆိုင်သည်။ Scheduling hot path မှာ lock မတပ်ဘဲ atomic instructions မထုတ်ဘဲ လည်ပတ်သည်။

ထို kernel သည် upper layer မှာ အရာ ၃ မျိုး ပေးသည် — task ကို ဖန်တီး၍ wake လုပ်ခြင်း၊ deadline အလိုက် task ကို wake လုပ်ခြင်း၊ blocking call ကို core-အပြင် thread မှာ handoff လုပ်ခြင်း။ Completion event များသည် caller ၏ driver မှ ဖြေရှင်းပေးသောကြောင့် ထို kernel တစ်ခုတည်းသည် real platform driver ပေါ်တွင် ရှိ၍ pure-memory deterministic test backend ပေါ်တွင်လည်း လည်ပတ်နိုင်သည်။

## အဓိက လက္ခဏာများ

- Biased reference counting — 56-byte task header သည် owner thread တွင် plain counting သုံးပြီး cross-core clone လုပ်ထားသော waker များသာ remote counting မှတစ်ဆင့် ဖြတ်သွားသည်။ Local wake၊ clone နှင့် release တွင် ပုံမှန် read/write ပဲ ဖြစ်သည်။
- Tasks မှာ reference မသိမ်းထား — core context ဖြင့် spawn ခဲ့သော tasks များသည် owner thread နှင့် context ID သာ record လုပ်ထားပြီး create နှင့် release တို့တွင် refcount တစ်ကြိမ်စီ ကျော်လွှတ်နိုင်သည်။ Inbox မှာ ticket ပြန်လည်ရောက်မှ ID ဖြင့် search လုပ်သည်။
- Zero-allocation ready queue — 2 KB fixed ring သည် L1 cache တွင် နေမဖြစ်စေ တင်ထားပြီး most-recent wake slot တစ်ခုနှင့် task header field များကို ပြန်သုံးသော intrusive overflow list တစ်ခု ပါဝင်သည်။ Peak က ကျော်သွားပြီးနောက် queue သည် fixed footprint သို့ ပြန်သွားသည်။
- Constant-time timing — ၄-level 64-slot bitmap timer wheel သည် စုစုပေါင်း 4 KB သာ ယူသည်။ Next deadline သည် bitmap rotation နှင့် trailing-zero count တစ်ကြိမ်တွင် ရရှိပြီး empty slots များကို စုံတွဲဖြင့် skip လုပ်သည်။
- Idle memory reclamation — 1 Hz reclaim hook သည် loop နှင့်အတူ advance လုပ်သည်။ Slot table၊ buffer pool သို့မဟုတ် driver များသည် idle physical memory ကို ပြန်သိမ်းရန် အသုံးပြုနိုင်ပြီး dedicated timer task မလိုတော့တော့ပါ။
- Lazy-start blocking pool — blocking task ပထမဦးဆုံး ပေါ်မှသာ worker thread များ create လုပ်ပြီး idle timeout နောက်တွင် thread များ ကိုယ်တိုင် exit လုပ်သည်။ Blocking capability သုံးမသုံးသော core များတွင် thread မကျန်မရှိ။
- Ordered shutdown — Executor သည် အရင်ဆုံး root wake ကို close လုပ်ပြီး active tasks များကို cancel၊ timer wheel ကို clear၊ worker threads များကို join၊ နောက်ဆုံးမှ driver ကို release လုပ်သည်။ Late-coming wake များသည် already-closed signal ထဲသာ hit လုပ်မည်ဖြစ်သည်။

## File Layout

| File                    | Content                                                                   |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Package-level overview နှင့် public interface export များ။                |
| `src/task.rs`           | Task header၊ biased refcount၊ state machine နှင့် raw task handle။        |
| `src/waker.rs`          | Dual-path wake table၊ borrowed waker နှင့် cross-core ticket inbox။       |
| `src/queue.rs`          | Ready ring၊ overflow list၊ cooperative budget နှင့် core context။         |
| `src/timer.rs`          | Timer wheel၊ sleep/timeout primitives၊ periodic timer နှင့် reclaim hook။ |
| `src/blocking.rs`       | On-demand create၊ idle-exit blocking thread pool။                         |
| `src/exec.rs`           | Executor loop၊ system clock နှင့် shutdown sequence။                      |
| `src/join.rs`           | Task join handle နှင့် result extension။                                  |
| `src/error.rs`          | Task failure reason များ။                                                 |
| `examples/exec_loop.rs` | Full demo — task spawn၊ yield၊ timer၊ blocking နှင့် shutdown cleanup။    |

## Usage & Interface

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

Full demo မှာ `examples/exec_loop.rs` တွင်ရှိပြီး deterministic test backend ပေါ်တွင် လည်ပတ်သည်။

## Interface

### Executor

`Executor<D, C = SystemClock>` သည် core context ၁ ခုနှင့် driver ၁ ခုကို bind လုပ်သည်။

- `new`၊ `with_driver_clock`၊ `with_clock` — system clock၊ driver self clock သို့မဟုတ် arbitrary clock ဖြင့် construct လုပ်နိုင်သည်။
- `driver`၊ `ctx`၊ `local_wake`၊ `enter` — driver၊ core context၊ loop wake handle ကို retrieve လုပ်ခြင်း သို့မဟုတ် context သို့ enter လုပ်ခြင်း။
- `spawn`၊ `spawn_blocking`၊ `set_blocking_cfg` — task spawn၊ blocking closure submit၊ pool create ချက် မတိုင်မီ pool config set လုပ်ခြင်း။
- `register_reclaim`၊ `unregister_reclaim` — 1 Hz reclaim hook များ add/remove လုပ်သည်။
- `block_on` ။ root future ကို drive လုပ်သည်။ တစ်ရိုးတိုင်းတွင် ပထမ cross-core ticket များကို clear လုပ်၊ time wheel နှင့် reclaim cadence ကို advance လုပ်၊ cooperative budget တစ်ရိုးကို execute လုပ်သည်။ single-core fast path သည် local queue၊ pending ticket၊ သို့မဟုတ် root wakeup တို့တွင် အလုပ်ကျန်ရှိလျှင် တိုက်ရိုက်နောက်ရိုးသို့သွားပြီး၊ သုံးခုလုံးအလွတ်ဖြစ်မှသာ wait လုပ်သည်။ timer မရှိသလို driver ၏ `has_dirty_reclaim()` false ဖြစ်လျှင် `None` ဖြင့် indefinitely block လုပ်သည်၊ သို့မဟုတ်လျှင် nearest deadline အရ bounded wait လုပ်သည်။ local empty queue check သည် length count ကို အဖတ်သာပြုလုပ်ပြီး ready ring ကို scan မလုပ်ပါ။ ကိုယ် drive လုပ်သည့် future အတွင်း reenter လျှင် တိုက်ရိုက် error ပြန်လေ့ရှိသည်။
- `Clock` နှင့် `LocalSpawn` ကို implement လုပ်သည်။ Drop ၌ fixed order အရ signal close၊ task cancel၊ worker thread join၊ driver release တို့ကို ပြီးဆုံးစေသည်။

`SystemClock` သည် `Instant` ကို origin အဖြစ် သုံးပြီး monotonically increasing nanoseconds တွင် read လုပ်ကာ system sleep time ကို exclude လုပ်သည်။

### Core Context & Tasks

`CoreContext` သည် ready queue၊ active task table၊ timer wheel၊ cross-core ticket inbox နှင့် blocking pool များကို hold လုပ်သည်။

- `new`၊ `with_now_ns` — zero ဖြစ်ပုံမှ၊ given reading ဖြစ်ပုံမှ create လုပ်နိုင်သည်။
- `enter` — guard drop ဖြစ်သည့်အထိ context သို့ enter။ `spawn` မှ task spawn။
- `drive_budget`၊ `drive_until_idle`၊ `drain_remote` — cooperative budget တစ်ကြိမ် execute၊ idle အထိ drive၊ remote ticket များသာ process။
- `advance_time`၊ `now_ns`၊ `next_deadline_ns`၊ `next_wakeup_ns`၊ `set_clock_anchor` — timeline advance နှင့် query။
- `register_reclaim`၊ `unregister_reclaim`၊ `set_remote_wake`၊ `set_blocking_cfg`၊ `spawn_blocking`၊ `blocking_worker_cnt`၊ `has_blocking_pool`၊ `has_active`၊ `ready`၊ `wake_sink`၊ `shutdown_active`။

`ReadyQueue` သည် zero-allocation ready queue ဖြစ်ပြီး `push_fifo`၊ `push_lifo`၊ `pop_fifo`၊ `pop`၊ `clear` နှင့် length query များကို provide လုပ်သည်။ `drive_budget` သည် `DriveStat { polled, has_more }` ပြန်ပေးသည်။ Fixed shape သည် constant `L1_RING_CAP`၊ `LIFO_STREAK_MAX` နှင့် `COOP_BUDGET` ဖြင့် describe လုပ်ထားသည်။

`spawn_local` နှင့် `try_spawn_local` သည် current entered context သို့ task spawn လုပ်သည်။ `yield_now` သည် တစ်ကြိမ် yield လုပ်ပြီး reschedule ကို FIFO side သို့ handoff လုပ်သည်။ `RawTask` နှင့် `LocalWakeHandle` များသည် task-level scheduling၊ cancellation၊ waking နှင့် joining ကို provide လုပ်သည်။ `TaskSched` သည် task ၏ scheduler contract ဖြစ်ပြီး `TaskHdr` သည် fixed 56-byte task header ဖြစ်သည်။ `current_owner_id` သည် current thread ၏ owner ID ကို return လုပ်သည်။

`JoinHandle<T>` သည် `Future<Output = io::Result<T>>` ကို implement လုပ်ပြီး `is_finished`၊ `cancel`၊ `detach` နှင့် `abort` များကို provide လုပ်သည်။ `JoinResultExt` သည် result ပေါ်တွင် `exec_error`၊ `is_cancelled`၊ `is_panicked` နှင့် `unwrap_or_cancel` များကို provide လုပ်ပြီး cancellation နှင့် panics များကို distinguish လုပ်ခွင့် ပေးသည်။

### Timers

`TimerWheel` သည် ၄-level bitmap timer wheel ဖြစ်ပြီး `new`၊ `arm`၊ `disarm`၊ `advance_into`၊ `clear`၊ `next_expiration`၊ `next_deadline_ns` များသည် mounting၊ disarming၊ advancing နှင့် querying ကို cover လုပ်သည်။ `TOTAL_SLOT`၊ `WHEEL_SPAN` နှင့် `NS_PER_TICK` များသည် fixed tick size များကို describe လုပ်သည်။

`sleep` နှင့် `sleep_until` များသည် embedded `TimerNode` ပါသော `Sleep` ကို return လုပ်ပြီး memory မ allocate တော့တော့ပါ။ `timeout` နှင့် `timeout_at` များသည် `Timeout<F>` ကို return လုပ်ပြီး timeout ဖြစ်လျှင် `Elapsed` ပြန်ပေးသည်။ `interval` သည် `Interval` ကို return လုပ်ပြီး `tick` သည် periodic advance လုပ်ကာ backlog tick များကို skip လုပ်သည်။ `Deadline` သည် `Instant` သို့မဟုတ် nanosecond reading များကို accept လုပ်သည်။

`register_reclaim`၊ `try_register_reclaim` နှင့် `unregister_reclaim` များသည် current context သို့ 1 Hz reclaim hook များကို manage လုပ်ပြီး period သည် `RECLAIM_INTERVAL_NS` ဖြစ်သည်။ `TimerStat { fired, reclaimed }` သည် တစ်ကြိမ် advance တွင် fired node များနှင့် executed hook များကို report လုပ်သည်။

### Blocking Pool

`BlockingPool` သည် `spawn` ပထမကြိမ်မှသာ initial worker thread ကို create လုပ်ပြီး `idle_timeout` ထက်ကြာသော idle thread များသည် ကိုယ်တိုင် exit လုပ်သည်။

- `new`၊ `with_wake` — loop wake source မပါ/ပါသောဖြင့် create။
- `spawn` — closure submit လုပ်ပြီး `BlockingHandle<R>` ပြန်ပေးသည်။
- `worker_cnt`၊ `idle_cnt`၊ `pending_cnt`၊ `shutdown` — count များကို observe သို့မဟုတ် pool ကို close လုပ်သည်။
- `BlockingCfg { max_thread, idle_timeout, stack_size }` — default limit `DEFAULT_MAX_THREAD`၊ default idle `DEFAULT_IDLE_TIMEOUT`။
- `BlockingHandle` သည် `Future<Output = io::Result<R>>` ကို implement လုပ်ပြီး `is_finished`၊ `cancel` နှင့် `abort` များကို provide လုပ်သည်။ Handle ကို drop လျှင် task cancel ဖြစ်မည်။
- `spawn_blocking` နှင့် `try_spawn_blocking` — current entered context သို့ closure submit လုပ်သည်။

### Cross-core Waking & Errors

`WakeDrainQueue` သည် owner thread side ၏ ticket inbox ဖြစ်ပြီး `set_remote_wake` မှ loop wake source ကို install လုပ်သည်။ `WakeReturn` သည် remote thread သို့ handoff လုပ်သော producer handle ဖြစ်ပြီး `WakerRef` သည် borrowed ဖြစ်ပြီး refcount မတိုးသော waker ဖြစ်သည်။

Core context တစ်ခုချင်း၏ inbox သည် owner thread နှင့် context ID ဖြင့် sharded registry တွင် register လုပ်ထားသည်။ Task ticket ပြန်လည်ရောက်မှ ID ဖြင့် producer handle ကို retrieve လုပ်သည်။ Inbox close လိုက်မှ deregister လုပ်ပြီး late-coming ticket များသည် sender side တွင် release လုပ်သည်။

`ExecError` သည် task cancellation၊ task panic၊ missing executor နှင့် executor-closed များကို distinguish လုပ်ပြီး `std::io::Error` သို့ convert လုပ်နိုင်သည်။
