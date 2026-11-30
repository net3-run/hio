[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

ខ្លូនបង្ហាប់ម្ចាស់មួយកូរ៉េរបស់ hio។ ខ្សែបន្ទាត់ប្រតិបត្តិការមួយកាន់កាប់កូរ៉េប្រតិបត្តិការតែមួយដោយឯកជន ហើយភារកិច្ច ជួររៀបចំរួចរាល់ កង់ពេលវេលា និងអាងប្លុកទាំងអស់ស្ថិតនៅក្រោមការគ្រប់គ្រងរបស់ខ្សែបន្ទាត់នេះ ដោយផ្លូវកម្ដៅនៃការបង្ហាប់មិនប្រើការចាក់សោ ហើយក៏មិនចេញសេចក្តីបញ្ជាអាតូមិកផងដែរ។

វាផ្តល់ជូនផ្នែកខាងលើនូវបីយ៉ាង៖ បង្កើត និងដាស់ភារកិច្ច ដាស់ភារកិច្ចតាមពេលវេលាផុតកំណត់ និងប្រគល់ការហៅប្លុកទៅឱ្យខ្សែបន្ទាត់ក្រៅកូរ៉េ។ ព្រឹត្តិការណ៍បញ្ចប់ត្រូវបានបញ្ជូនដោយកម្មវិធីបញ្ជារបស់អ្នកហៅ ដូច្នេះខ្លូនបង្ហាប់តែមួយនេះអាចដំណើរការទាំងលើកម្មវិធីបញ្ជាវេទិកាពិត និងលើប៉ុតដោកសារតែការសាកល្បងក្នុងអង្គចងចាំប៉ុណ្ណោះ។

## លក្ខណៈសំខាន់

- ការរាប់យោងដែលមានទិស៖ ក្បាលភារកិច្ចទំហំ 56 បៃត្រូវបានប្រើការរាប់ធម្មតានៅលើខ្សែបន្ទាត់ម្ចាស់ មានតែអ្នកដាស់ដែលបានចម្លងឆ្លងកូរ៉េទេដែលប្រើការរាប់ពីចម្ងាយ ដាស់ក្នុងតំបន់ ការចម្លង និងការបញ្ចេញសុទ្ធតែជាការអាន/សរសេរធម្មតា។
- ភារកិច្ចមិនកាន់យោង៖ ភារកិច្ចដែលបានបង្កើតឡើងតាមបរិបទកូរ៉េនឹងកត់ត្រាតែខ្សែបន្ទាត់ម្ចាស់ និងលេខបរិបទប៉ុណ្ណោះ ការបង្កើត និងការបញ្ចេញត្រូវគ្នាបន្ថយការរាប់យោងម្តងៗ។ ប្រអប់ទទួលសំបុត្រត្រូវរង់ចាំរហូតដល់សំបុត្រត្រឡប់មកវិញទើបស្វែងរកតាមលេខបាន។
- ជួររៀបចំរួចរាល់មិនបែងចែក៖ រង្វិលជុំថេរទំហំ 2 KB ស្ថិតនៅក្នុងឃ្លាំងសម្ងាត់លំដាប់ទីមួយជាប្រចាំ មានបន្ថែមប៉ុស្តិ៍ដាស់ចុងក្រោយមួយ និងបញ្ជីខ្សែសង្វាក់លើសទម្ងន់ដែលចូលជ្រៀតចូលដោយប្រើវាលក្បាលភារកិច្ចឡើងវិញ បន្ទាប់ពីកំពូលទឹកជំនន់ស្រកចុះ ជួរត្រឡប់ទៅការប្រើប្រាស់ថេរវិញ។
- ការកំណត់ពេលវេលាថេរ៖ កង់ពេលវេលាផែនទីប៉ុស្តិ៍ 64 កម្រិតបួនសរុបទំហំ 4 KB ពេលវេលាផុតកំណត់បន្ទាប់ត្រូវបានគណនាម្តងតែមួយដោយការបង្វិលផែនទី និងការរាប់លេខសូន្យចុងក្រោយ ប៉ុស្តិ៍ទទេទាំងអស់ត្រូវបានរំលង។
- ការប្រមូលអង្គចងចាំទំនេរ៖ ក្រចកប្រមូល 1 Hz ដំណើរទៅតាមវដ្ត តារាងប៉ុស្តិ៍ អាងប៊ូហ្វឺ ឬកម្មវិធីបញ្ជាអាចប្រើវាដើម្បីប្រគល់អង្គចងចាំរូបវន្តទំនេរឱ្យវិញ ដោយមិនចាំបាច់មានភារកិច្ចកំណត់ពេលវេលាពិសេសទេ។
- អាងប្លុកចាប់ផ្តើមយឺត៖ ខ្សែបន្ទាត់ការងារត្រូវបានបង្កើតតែពេលមានភារកិច្ចប្លុកទីមួយ ខ្សែបន្ទាត់នឹងបោះបង់ចោលដោយខ្លួនឯងបន្ទាប់ពីផុតកំណត់ពេលទំនេរ កូរ៉េដែលមិនបានប្រើសមត្ថភាពប្លុកនឹងមិនមានខ្សែបន្ទាត់សេសសល់ទេ។
- បិទតាមលំដាប់៖ អ្នកប្រតិបត្តិនឹងបិទការដាស់ឫសជាមុនសិន បន្ទាប់មកលុបចោលភារកិច្ចសកម្ម ជម្រះកង់ពេលវេលាឱ្យទទេ ប្រមូលខ្សែបន្ទាត់ការងារចូលគ្នា ហើយចុងក្រោយទើបបញ្ចេញកម្មវិធីបញ្ជា ការដាស់ដែលមកយឺតនឹងប៉ះតែសញ្ញាដែលបានបិទរួចហើយ។

## ការរៀបចំឯកសារ

| ឯកសារ                   | មាតិកា                                                                              |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | សេចក្តីសង្ខេបកម្រិតកញ្ចប់ និងការនាំចេញអន្តរហ្ស៊ីជម្រៅសាធារណៈ។                       |
| `src/task.rs`           | ក្បាលភារកិច្ច ការរាប់យោងដែលមានទិស ម៉ាស៊ីនស្ថានភាព និងដៃកាន់ភារកិច្ចដើម។             |
| `src/waker.rs`          | តារាងដាស់ពីរផ្លូវ អ្នកដាស់ខ្ចី និងប្រអប់ទទួលសំបុត្រឆ្លងកូរ៉េ។                       |
| `src/queue.rs`          | រង្វិលជុំរៀបចំរួចរាល់ បញ្ជីខ្សែសង្វាក់លើសទម្ងន់ ថវិកាសហប្រតិបត្តិការ និងបរិបទកូរ៉េ។ |
| `src/timer.rs`          | កង់ពេលវេលា បុព្វការគេង និងផុតកំណត់ពេលវេលា ការកំណត់ពេលវេលាវដ្ត និងក្រចកប្រមូល។       |
| `src/blocking.rs`       | អាងខ្សែបន្ទាត់ប្លុកដែលបង្កើតតាមតម្រូវការ និងបោះបង់ចោលពេលទំនេរ។                      |
| `src/exec.rs`           | វដ្តអ្នកប្រតិបត្តិ នាឡិកាប្រព័ន្ធ និងលំដាប់បិទ។                                     |
| `src/join.rs`           | ដៃកាន់ការតភ្ជាប់ភារកិច្ច និងការពង្រីកលទ្ធផល។                                        |
| `src/error.rs`          | មូលហេតុភារកិច្ចបរាជ័យ។                                                              |
| `examples/exec_loop.rs` | ការបង្ហាញពេញលេញ៖ បង្កើតភារកិច្ច ប្រគល់ កំណត់ពេលវេលា ប្លុក និងការសម្អាតនៅពេលបិទ។     |

## ការប្រើប្រាស់ និងអន្តរហ្ស៊ីជម្រៅ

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

សូមមើលការបង្ហាញពេញលេញនៅ `examples/exec_loop.rs` ដែលដំណើរការលើប៉ុតដោកសារតែការសាកល្បង។

## អន្តរហ្ស៊ីជម្រៅ

### អ្នកប្រតិបត្តិ

`Executor<D, C = SystemClock>` ចងបរិបទកូរ៉េមួយ និងកម្មវិធីបញ្ជាមួយចូលគ្នា។

- `new`、`with_driver_clock`、`with_clock`៖ បង្កើតដោយប្រើនាឡិកាប្រព័ន្ធ នាឡិកាផ្ទាល់របស់កម្មវិធីបញ្ជា ឬនាឡិកាណាមួយតាមតម្រូវ។
- `driver`、`ctx`、`local_wake`、`enter`៖ ទទួលយកកម្មវិធីបញ្ជា បរិបទកូរ៉េ ដៃកាន់ដាស់វដ្ត ឬចូលទៅក្នុងបរិបទ។
- `spawn`、`spawn_blocking`、`set_blocking_cfg`៖ បង្កើតភារកិច្ច បញ្ជូនក្លូសប្លុក និងកំណត់ការកំណត់របស់វាមុនពេលបង្កើតអាង។
- `register_reclaim`、`unregister_reclaim`៖ បន្ថែម និងដកក្រចកប្រមូល 1 Hz ចេញ។
- `block_on`៖ ជំរុញ root future។ រាល់ជុំ វាសម្អាត cross-core ticket ទាំងអស់ជាមុន ជំរុញ timing wheel និង reclaim tick ឱ្យទៅមុខ ហើយប្រតិបត្តិ cooperative budget មួយជុំ។ single-core fast path នឹងចូលជុំបន្ទាប់ដោយផ្ទាល់ នៅពេល local queue, pending ticket ឬ root wakeup នៅមានការងារ ហើយរង់ចាំតែនៅពេលទាំងបីទទេទាំងអស់ប៉ុណ្ណោះ។ នៅពេលគ្មាន timer ហើយ `has_dirty_reclaim()` របស់ driver ជា false វាបញ្ជូន `None` ដើម្បីប្លុកគ្មានដែនកំណត់។ បើមិនដូច្នេះទេ វារង់ចាំក្នុងដែនកំណត់តាម deadline ជិតបំផុត។ ការពិនិត្យថា local queue ទទេគ្រាន់តែអាន length counter ប៉ុណ្ណោះ ដោយមិនស្កែន ready ring ឡើយ។ ការចូលឡើងវិញពីក្នុង future ដែលវាជំរុញដោយខ្លួនឯង នឹងរាយការណ៍កំហុសភ្លាមៗ។
- អនុវត្ត `Clock` និង `LocalSpawn`។ ពេលបំបែកវត្ថុ ត្រូវបិទសញ្ញា លុបចោលភារកិច្ច ប្រមូលខ្សែបន្ទាត់ការងារចូលគ្នា និងបញ្ចេញកម្មវិធីបញ្ជាតាមលំដាប់ដែលបានកំណត់។

`SystemClock` យក `Instant` ជាប្រភពចាប់ផ្តើម ការអានគឺជាណាណូវិនាទីឯកទិស ហើយមិនរាប់បញ្ចូលពេលវេលាដែលប្រព័ន្ធសម្រាក។

### បរិបទកូរ៉េ និងភារកិច្ច

`CoreContext` កាន់ជួររៀបចំរួចរាល់ តារាងភារកិច្ចសកម្ម កង់ពេលវេលា ប្រអប់ទទួលសំបុត្រឆ្លងកូរ៉េ និងអាងប្លុក។

- `new`、`with_now_ns`៖ បង្កើតពីសូន្យ ឬពីការអានដែលបានផ្តល់ឱ្យ។
- `enter`៖ ចូលទៅក្នុងបរិបទរហូតដល់អ្នកការពារត្រូវបានបំបែកវត្ថុ។ `spawn` បង្កើតភារកិច្ច។
- `drive_budget`、`drive_until_idle`、`drain_remote`៖ ប្រតិបត្តិថវិកាសហប្រតិបត្តិការមួយវដ្ត ដំណើរការរហូតដល់ទំនេរ ឬដោះស្រាយតែសំបុត្រពីចម្ងាយ។
- `advance_time`、`now_ns`、`next_deadline_ns`、`next_wakeup_ns`、`set_clock_anchor`៖ បន្ត និងសំណួរបន្ទាត់ពេលវេលា។
- `register_reclaim`、`unregister_reclaim`、`set_remote_wake`、`set_blocking_cfg`、`spawn_blocking`、`blocking_worker_cnt`、`has_blocking_pool`、`has_active`、`ready`、`wake_sink`、`shutdown_active`។

`ReadyQueue` គឺជាជួររៀបចំរួចរាល់មិនបែងចែក ផ្តល់នូវ `push_fifo`、`push_lifo`、`pop_fifo`、`pop`、`clear` និងការសំណួរប្រវែង។ `drive_budget` ប្រគល់មកវិញនូវ `DriveStat { polled, has_more }`។ ទ្រង់ទ្រាយថេរត្រូវបានពិពណ៌នាដោយថេរ `L1_RING_CAP`、`LIFO_STREAK_MAX` និង `COOP_BUDGET`។

`spawn_local` និង `try_spawn_local` បង្កើតភារកិច្ចទៅក្នុងបរិបទដែលបានចូលបច្ចុប្បន្ន `yield_now` ប្រគល់ការប្រតិបត្តិម្តង ហើយប្រគល់ការរៀបចំឡើងវិញទៅចុង FIFO។ `RawTask` និង `LocalWakeHandle` ផ្តល់ការបង្ហាប់កម្រិតភារកិច្ច ការលុបចោល ការដាស់ និងការតភ្ជាប់។ `TaskSched` គឺជាកិច្ចសន្យាអ្នកបង្ហាប់ដែលភារកិច្ចនាំយកមក `TaskHdr` គឺជាក្បាលភារកិច្ចទំហំ 56 បៃថេរ `current_owner_id` ប្រគល់មកវិញនូវលេខម្ចាស់របស់ខ្សែបន្ទាត់បច្ចុប្បន្ន។

`JoinHandle<T>` អនុវត្ត `Future<Output = io::Result<T>>` ផ្តល់នូវ `is_finished`、`cancel`、`detach` និង `abort`។ `JoinResultExt` ផ្តល់នូវ `exec_error`、`is_cancelled`、`is_panicked` និង `unwrap_or_cancel` លើលទ្ធផល ដើម្បីឱ្យការលុបចោល និងការភ័យស្លន់ស្លោអាចដោះស្រាយដាច់ដោយឡែកពីគ្នា។

### ការកំណត់ពេលវេលា

`TimerWheel` គឺជាកង់ពេលវេលាផែនទីប៉ុស្តិ៍បួនកម្រិត `new`、`arm`、`disarm`、`advance_into`、`clear`、`next_expiration`、`next_deadline_ns` គ្របដណ្តប់លើការដំឡើង ការដកចេញ ការបន្ត និងការសំណួរ។ `TOTAL_SLOT`、`WHEEL_SPAN` និង `NS_PER_TICK` ពិពណ៌នាអំពីចង្វាក់ថេររបស់វា។

`sleep` និង `sleep_until` ប្រគល់មកវិញនូវ `Sleep` ដែលមានបង្កប់ `TimerNode` ដោយមិនបែងចែកអង្គចងចាំ។ `timeout` និង `timeout_at` ប្រគល់មកវិញនូវ `Timeout<F>` ពេលផុតកំណត់នឹងរាយការណ៍ `Elapsed`។ `interval` ប្រគល់មកវិញនូវ `Interval` `tick` បន្តតាមវដ្ត និងរំលងចង្វាក់ដែលកកស្ទះ។ `Deadline` ទទួលយក `Instant` ឬការអានជាណាណូវិនាទី។

`register_reclaim`、`try_register_reclaim` និង `unregister_reclaim` គ្រប់គ្រងក្រចកប្រមូល 1 Hz ដែលចូលទៅក្នុងបរិបទ វដ្តគឺ `RECLAIM_INTERVAL_NS`។ `TimerStat { fired, reclaimed }` រាយការណ៍ពីចំនួនចំណុចដែលបានដំណើរការ និងចំនួនក្រចកដែលបានប្រតិបត្តិក្នុងការបន្តម្តង។

### អាងប្លុក

`BlockingPool` បង្កើតខ្សែបន្ទាត់ការងារទីមួយតែនៅពេល `spawn` លើកដំបូង ខ្សែបន្ទាត់ដែលទំនេរលើសពី `idle_timeout` នឹងបោះបង់ចោលដោយខ្លួនឯង។

- `new`、`with_wake`៖ បង្កើតដោយមិនមាន ឬមានប្រភពដាស់វដ្ត។
- `spawn`៖ បញ្ជូនក្លូស និងប្រគល់មកវិញនូវ `BlockingHandle<R>`។
- `worker_cnt`、`idle_cnt`、`pending_cnt`、`shutdown`៖ ត្រួតពិនិត្យការរាប់ ឬបិទអាង។
- `BlockingCfg { max_thread, idle_timeout, stack_size }`៖ កម្រិតខ្ពស់បំផុតជាលំនាំដើមគឺ `DEFAULT_MAX_THREAD` ពេលទំនេរជាលំនាំដើមគឺ `DEFAULT_IDLE_TIMEOUT`។
- `BlockingHandle` អនុវត្ត `Future<Output = io::Result<R>>` ផ្តល់នូវ `is_finished`、`cancel` និង `abort` ការបោះបង់ចោលដៃកាន់នឹងលុបចោលភារកិច្ចភ្លាម។
- `spawn_blocking` និង `try_spawn_blocking`៖ បញ្ជូនក្លូសទៅក្នុងបរិបទដែលបានចូលបច្ចុប្បន្ន។

### ការដាស់ឆ្លងកូរ៉េ និងកំហុស

`WakeDrainQueue` គឺជាប្រអប់ទទួលសំបុត្រនៅចំហៀងខ្សែបន្ទាត់ម្ចាស់ `set_remote_wake` ដំឡើងប្រភពដាស់វដ្ត។ `WakeReturn` គឺជាដៃកាន់អ្នកផលិតដែលប្រគល់ទៅឱ្យខ្សែបន្ទាត់ពីចម្ងាយ។ `WakerRef` គឺជាអ្នកដាស់ដែលខ្ចី និងមិនបន្ថែមការរាប់។

ប្រអប់ទទួលសំបុត្រនៃបរិបទកូរ៉េនីមួយៗត្រូវបានចុះបញ្ជីនៅក្នុងតារាងបញ្ជីចែកផ្នែកដោយខ្សែបន្ទាត់ម្ចាស់ និងលេខបរិបទ ហើយភារកិច្ចទាញសំបុត្រត្រឡប់មកវិញទើបយកដៃកាន់អ្នកផលិតតាមលេខ។ ប្រអប់ទទួលសំបុត្រត្រូវបានដកចេញពីបញ្ជីតែពេលបិទ ហើយសំបុត្រដែលមកយឺតត្រូវបានបញ្ចេញនៅទីនោះដោយអ្នកបញ្ជូន។

`ExecError` បែងចែករវាងការលុបចោលភារកិច្ច ការភ័យស្លន់ស្លោភារកិច្ច ការខ្វះអ្នកប្រតិបត្តិ និងអ្នកប្រតិបត្តិបានបិទរួច ហើយអាចបំប្លែងទៅជា `std::io::Error`។
