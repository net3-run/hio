[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio හි ඒකා-නියාස ස්කෙජ්චිං මූලය. මෙහෙයන් පද්ධති ක්‍රියාකාරී එකක් විධානයුත් ඛණ්ඩයක් පූර්ණයෙන් අයිති කරගනී; කාර්ය, සූදානම් පටුව, කාල රොඩ් සහ බ්ලොක් පිටත ඒ ක්‍රියාකාරීයේම අයිතියට වන අතර, ස්කෙජ්චිං උණුකම් මාර්ගයේ අඛණ්ඩ නොගෙන, පරමාණුී උපදේශ ද නොමැත.

එය ඉහල මට්ටමට දේ තුනක් සපයයි: කාර්යයක් නිර්මාණය කර අනුබෝධනය කිරීම, ඔක්වාලිමිත අනුව කාර්යයක් අනුබෝධනය කිරීම, බ්ලොක් අදාල ඛණ්ඩ-බාහිර ක්‍රියාකාරීයකට භාර දීම. සම්පූර්ණතා සිදුවීම් අදාලකරුවාගේ චාලක මගින් ඇතුල් කරනු ලබන බැවින්, එකම මූලය සැබෑ වේදිකා චාලක මත ක්‍රියාත්මක වන පරිද්දකි, ශුද්ධ ස්මාරකයේ නිශ්චිතතා පරීක්ෂා පසුපසු මත ද ක්‍රියාත්මක විය හැක.

## මූලික විශේෂාංග

- උක්තා පුරුදු ගණනය: 56 අක්ෂර කාර්ය ශීර්ෂය හිමිකාර ක්‍රියාකාරීයේ සාමාන්‍ය ගණනය භාවිතා කරයි; ඛණ්ඩ-අතර ක්ලෝන් කළ අනුබෝධකයන් පමණක් දුරස්ථ ගණනය භාවිතා කරන අතර, පේච්චි අනුබෝධනය, ක්ලෝන් සහ මුක්තිය සියල්ල සාමාන්‍ය කියවීම්/ලේඛන වේ.
- කාර්ය පුරුදු නොදරයි: ඛණ්ඩ පරිදර්ශනයේ ඔපිණි කළ කාර්ය අයත් ක්‍රියාකාරී සහ පරිදර්ශන අංකය පමණක් සටහන් කරන අතර, නිර්මාණය සහ මුක්තිය සඳහා පුරුදු ගණනය එකක් අඩු වේ; inbox ප්‍රමාණපත් ආපසු ගිය විට පමණක් අංකයෙන් අල්ලා ගනී.
- ශුන්‍ය වෙන්කරවා ගැනීමේ සූදානම් පටුව: 2 KB නියත වළල්ල මූලික තැන්ව තබාගෙන පවතින අතර, අවසන් අනුබෝධන ඛැන්ඩයක් සහ කාර්ය ශීර්ෂ ක්ෂේත්‍ර ආවර්තනය කරන ආකර්ෂිත අධි-ප්‍රතිසාධන ලිඟුවක් ද ඇත; උපරිම ප්‍රවාහය නිවී ගිය පසු පටුව නියත භාවිතයට ආපසු යයි.
- නියත කාල දර්පනය: මට්ටම් හතරක් සහ 64 ඛැන්ඩ තෘප්තාලේඛ්‍ය කාල රොඩ් එකතුවෙන් 4 KB අඩංගු වන අතර, ඊළඟ ඔක්වාලිමිත තෘප්තාලේඛ්‍ය භරතාරය සහ අවසාන ශුන්‍ය ගණනය මගින් එකවර ගණනය කෙරේ; ඛාලි ඛැන්ඩ සියල්ල ඉකුත් කරනු ලැබේ.
- නිෂ්ක්‍රීය ස්මාරක ආපසු ගෙන යාම: 1 Hz ආපසු ගෙන යාමේ hook චක්‍රය සමඟ ප්‍රගතී වන අතර, ඛැන්ඩ වගු, බෆර් පිටත හෝ චාලක මෙමගින් නිෂ්ක්‍රීය භෞතික ස්මාරක ආපසු ලබා දිය හැක, විශේෂ දර්පන කාර්යයක් අවශ්‍ය නොවේ.
- අපෙරිත ආරම්භ බ්ලොක් පිටත: පළමු බ්ලොක් කාර්යය හෙළමාස ක්‍රියාකාරී නිර්මාණය කරන අතර, නිෂ්ක්‍රීය ඔක්වාලිමිත පසු ක්‍රියාකාරී ඔවුන්ගේම නිවැර්දියෙන් අවසන් වේ; බ්ලොක් අවශ්‍යතාවය නොමැති ඛණ්ඩවල ක්‍රියාකාරී නතු නොවේ.
- ආච්ඡනික වැසුම: චක්‍රාලකය පළමුව මූල අනුබෝධනය වසා දැමී, ඉන්පසු ක්‍රියාකාරී කාර්ය අවලංගු කර, කාල රොඩ් හිස් කර, ක්‍රියාකාරී සාදනවා, අවසානයට චාලක මුක්තිය; පසුගිය අනුබෝධනයන් වසා ඇති සංඥාවට පමණක් ගැටේ.

## ගොනු සකස් කිරීම

| ගොනුව                   | අන්තර්ගතය                                                                      |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | පැකේජ මට්ටමේ පෙරහැරුම සහ පොදු ඒපි එක්කෝර්.                                     |
| `src/task.rs`           | කාර්ය ශීර්ෂ, උක්තා පුරුදු ගණනය, ස්ථිතිය අභිවර්තනය සහ මූලික කාර්ය handles.      |
| `src/waker.rs`          | දෙමාර්ග අනුබෝධන වගු, භාර අනුබෝධක සහ ඛණ්ඩ-අතර ප්‍රමාණපත් inbox.                 |
| `src/queue.rs`          | සූදානම් වළල්ල, අධි-ප්‍රතිසාධන ලිඟුව, සහෝද්‍ය හාමි සහ ඛණ්ඩ පරිදර්ශනය.           |
| `src/timer.rs`          | කාල රොඩ්, නිදාමා සහ ඔක්වාලිමිත මූලික, චක්‍රීය දර්පනය සහ ආපසු ගෙන යාමේ hook.    |
| `src/blocking.rs`       | අවශ්‍යතාවය අනුව නිර්මාණය, නිෂ්ක්‍රීය අවසන් බ්ලොක් ක්‍රියාකාරී පිටත.            |
| `src/exec.rs`           | චක්‍රාලක චක්‍රය, පද්ධති ඔසප් සහ වැසුම් අනුපිළිවෙළ.                             |
| `src/join.rs`           | කාර්ය සම්බන්ධ handles සහ ප්‍රතිපල ව්‍යාප්තිය.                                  |
| `src/error.rs`          | කාර්ය අසාර්ථකත්ව හේතු.                                                         |
| `examples/exec_loop.rs` | පූර්ණ ප්‍රදර්ශනය: ඔපිණි කාර්ය, යනම්, දර්පනය, බ්ලොක් සහ වැසුම් කලි මිලිල්කිරීම. |

## භාවිතය සහ ඒපි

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

පූර්ණ ප්‍රදර්ශනය `examples/exec_loop.rs` හි ඇත, නිශ්චිතතා පරීක්ෂා පසුපසු මත ක්‍රියාත්මක වේ.

## ඒපි

### චක්‍රාලක

`Executor<D, C = SystemClock>` ඛණ්ඩ පරිදර්ශනයක් සහ චාලකයක් එකතු කරයි.

- `new`, `with_driver_clock`, `with_clock`: පිළිවෙලින් පද්ධති ඔසප්, චාලකයේ ස්වයං ඔසප් හෝ ඕනෑම ඔසප් මගින් නිර්මාණය කරයි.
- `driver`, `ctx`, `local_wake`, `enter`: චාලක, ඛණ්ඩ පරිදර්ශනය, චක්‍ර අනුබෝධන handles, හෝ පරිදර්ශනයට ඇතුල් වීම.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: කාර්ය ඔපිණි, බ්ලොක් closure, පිටත නිර්මාණයට පෙර එහි වින්‍යාසය.
- `register_reclaim`, `unregister_reclaim`: 1 Hz ආපසු ගෙන යාමේ hook එකතු/අදුරු.
- `block_on` මූලික future ධාවනය කරයි. හැරවුමේ ආරම්භයේදී නියුක්ලියස් අතර ටිකට් ඉවත් කරයි, තවර් රවුම සහ ප්‍රතිපත්‍රීකරණ තාක්සය ඉදිරිපත් කරයි, ප්‍රයෝජයකරණ භාර දීමක් ඉවත් කරයි; නියුක්ලියස් එකක් වැනි ප්‍රමාර්ග ප්‍රති ආරක්ෂිත කූට්, ක්‍රියාත්මක වන ටිකට් හෝ මූලික උත්සාහ තවදෝ ක්‍රියාදායී විට සෘජුවම ඊළඟ හැරවුමට යාමයි, ත්‍රිත්වයම ශුන්‍ය විට පමණක් බේන්ටි කරයි. කාල නිර්ණයක් නැති විට දියත් කිරීමේ `has_dirty_reclaim()` මන්දයක් විට `None` ආවේශ කර අනන්ත බ්ලොක් කරයි, නැතනම් අවම කාල සීමාව අනුව සීමා කළ බේන්ටි කරයි. ආරක්ෂිත ශුන්‍ය කූට් පරීක්ෂාව දිග ගණනය කිරීම පමණක් කියවයි, සූදානම් වෘත්තය ගවේෂණය නොකරයි. ස්වයං ධාවනය වන future තුළ පුනරාවර්තනය කළ විට සෘජුවම දෝෂයක් සිදුවේ.
- `Clock` සහ `LocalSpawn` ක්‍රියාත්මක කරයි; විනාශකරණය නියත අනුපිළිවෙළට සංඥා වසා දැමී, කාර්ය අවලංගු කර, ක්‍රියාකාරී සාදනවා, චාලක මුක්තිය.

`SystemClock` `Instant` මුලින්, සංචිතය නිලය සෘජු නානෝතත්, පද්ධති නිදාමා කාලය ඈත්තු කරයි.

### ඛණ්ඩ පරිදර්ශනය සහ කාර්ය

`CoreContext` සූදානම් පටුව, ක්‍රියාකාරී කාර්ය වගු, කාල රොඩ්, ඛණ්ඩ-අතර ප්‍රමාණපත් inbox සහ බ්ලොක් පිටත දරයි.

- `new`, `with_now_ns`: ශුන්‍යයෙන් හෝ දී ඇති සංචිතයෙන් නිර්මාණය කරයි.
- `enter`: පරිදර්ශනයට ඇතුල් වී guard විනාශය දක්වා; `spawn` කාර්ය ඔපිණි.
- `drive_budget`, `drive_until_idle`, `drain_remote`: එක සහෝද්‍ය හාමි ක්‍රියාත්මක, නිෂ්ක්‍රීය දක්වා දිගු කිරීම, හෝ දුරස්ථ ප්‍රමාණපත් පමණක් සකසනවා.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: කාල රේඛාව ප්‍රගතී සහ විමසීම.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ශුන්‍ය වෙන්කරවා ගැනීමේ සූදානම් පටුවකි, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` සහ දිග විමසුම් සපයයි; `drive_budget` `DriveStat { polled, has_more }` ආපසු ලබා දේ. නියත ආකාර `L1_RING_CAP`, `LIFO_STREAK_MAX` සහ `COOP_BUDGET` නියත විස්තර කරයි.

`spawn_local` සහ `try_spawn_local` දැනට ඇතුල් වූ පරිදර්ශනයට කාර්ය ඔපිණි, `yield_now` එක් වරක් යනම් කර FIFO අතට ප්‍රති-කරමල් භාර දේ. `RawTask` සහ `LocalWakeHandle` කාර්ය මට්ටමේ ස්කෙජ්චිං, අවලංගු, අනුබෝධනය සහ සම්බන්ධතා සපයයි; `TaskSched` කාර්ය රැගෙන යන ස්කෙජ්චර සම්මුඛයයි, `TaskHdr` නියත 56 අක්ෂර කාර්ය ශීර්ෂය, `current_owner_id` දැනට සක්‍රීය ක්‍රියාකාරී හිමිකාර අංකය ආපසු ලබා දේ.

`JoinHandle<T>` `Future<Output = io::Result<T>>` ක්‍රියාත්මක කරයි, `is_finished`, `cancel`, `detach` සහ `abort` සපයයි. `JoinResultExt` ප්‍රතිපලය මත `exec_error`, `is_cancelled`, `is_panicked` සහ `unwrap_or_cancel` සපයයි, අවලංගු සහ පැනික් වෙන වෙනම හැසිරවිය හැකි ලෙස.

### කාල දර්පනය

`TimerWheel` මට්ටම් හතරක් තෘප්තාලේඛ්‍ය කාල රොඩ්, `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` බැඳීම, ඉවත් කිරීම, ප්‍රගතී සහ විමසුම් ආවරණය කරයි; `TOTAL_SLOT`, `WHEEL_SPAN` සහ `NS_PER_TICK` එහි නියත මානයන් විස්තර කරයි.

`sleep` සහ `sleep_until` අතුරු `TimerNode` අඩංගු `Sleep` ආපසු ලබා දී, ස්මාරක නොවෙන්කරවයි; `timeout` සහ `timeout_at` `Timeout<F>` ආපසු ලබා දී, ඔක්වාලිමිත `Elapsed` වාර්තා කරයි; `interval` `Interval` ආපසු ලබා දී, `tick` චක්‍රය අනුව ප්‍රගතී කර රැඳෙන ඛැන්ඩ ඉකුත් කරයි. `Deadline` `Instant` හෝ නානෝතත් සංචිතය පිළිගනී.

`register_reclaim`, `try_register_reclaim` සහ `unregister_reclaim` පරිදර්ශනයට ඇතුල් වූ 1 Hz ආපසු ගෙන යාමේ hook කළමනාකරණය කරයි, චක්‍රය `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` එක ප්‍රගතියක මන්දගාමී ඛැන්ඩ සංචිතය සහ ක්‍රියාත්මක hook සංචිතය වාර්තා කරයි.

### බ්ලොක් පිටත

`BlockingPool` පළමු `spawn` හෙළමාස ක්‍රියාකාරී නිර්මාණය කරන අතර, `idle_timeout` ඉක්මවූ නිෂ්ක්‍රීය ක්‍රියාකාරී ඔවුන්ගේම නිවැර්දියෙන් අවසන් වේ.

- `new`, `with_wake`: අනුබෝධන සූර්ෂයක් නොමැති හෝ ඇති ලෙස නිර්මාණය කරයි.
- `spawn`: closure ඉවපිරි `BlockingHandle<R>` ආපසු ලබා දේ.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: සංචිත නිරීක්ෂණය හෝ පිටත වැසීම.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: අන්තර්ගත උපරිමය `DEFAULT_MAX_THREAD`, අන්තර්ගත නිෂ්ක්‍රීය `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` ක්‍රියාත්මක කරයි, `is_finished`, `cancel` සහ `abort` සපයයි, handles අත් හැර දැමීමෙන් කාර්ය අවලංගු වේ.
- `spawn_blocking` සහ `try_spawn_blocking`: දැනට ඇතුල් වූ පරිදර්ශනයට closure ඉවපිරීම.

### ඛණ්ඩ-අතර අනුබෝධනය සහ ව්‍යාකූලිය

`WakeDrainQueue` හිමිකාර ක්‍රියාකාරී පැත්තේ ප්‍රමාණපත් inbox, `set_remote_wake` චක්‍ර අනුබෝධන සූර්ෂය ස්ථාපනය කරයි; `WakeReturn` දුරස්ථ ක්‍රියාකාරීයට භාර දෙන නිෂ්පාදක handles; `WakerRef` භාර නොගෙන ගණනය නොවැඩි කරන අනුබෝධකයකි.

සෑම ඛණ්ඩ පරිදර්ශනයක inbox ක්‍රියාකාරී සහ පරිදර්ශන අංකයෙන් ෂාඩ් එකතු වගුවේ ලියාපදිංචි වේ; කාර්ය ප්‍රමාණපත් ආපසු ගිය විට පමණක් අංකයෙන් නිෂ්පාදක handles ගනී. inbox වසා දැමූ විට මිලිල්කරන අතර, පසුගිය ප්‍රමාණපත් ප්‍රේෂකයාගේම ස්ථානයේ මුක්තිය.

`ExecError` කාර්ය අවලංගු, කාර්ය පැනික්, චක්‍රාලක නොමැති සහ චක්‍රාලක වසා ඇත වෙන් කරන අතර, `std::io::Error` ට පරිවර්තනය කළ හැක.
