[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-യുടെ ഏക-കോർ സ്കെഡുലിംഗ് കെർണൽ. ഒരു ഓ.എസ്. ത്രെഡ് ഒരു എക്സിക്യൂഷൻ കോർ ആയുക്തമായി ഉടമസ്ഥമാക്കുന്നു; ടാസ്കുകൾ, റെഡി ക്യൂകൾ, ടൈമർ വീലുകളും ബ്ലോക്കിംഗ് പൂളുകളും ആ ത്രെഡിന്റേതാണ്. സ്കെഡുലിംഗ് ഹോട്ട് പാത്ത്-ൽ ലോക്കില്ല, ആറ്റോമിക് ഇൻസ്റ്റ്രക്ഷനുകളും പുറപ്പെടുവിക്കുന്നില്ല.

അത് മുകളിലെ ലയറുകളോട് മൂന്ന് കാര്യങ്ങൾ നൽകുന്നു: ടാസ്കുകൾ സൃഷ്ടിച്ച് വേക്കെപ്പിക്കൽ, ഡെഡ്ലൈൻ അനുസരിച്ച് ടാസ്കുകൾ വേക്കെപ്പിക്കൽ, ബ്ലോക്കിംഗ് വിളികൾ കോർ-ബാഹ്യ ത്രെഡുകളിലേക്ക് കൈമാറ്റം ചെയ്യൽ. പൂർത്തീകരണ ഇവന്റുകൾ വിളിക്കുന്നവരുടെ ഡ്രൈവർ വഴി എത്തുന്നതിനാൽ, ഒരേ കെർണൽ യഥാർത്ഥ പ്ലാറ്റ്ഫോം ഡ്രൈവറിലും പ്രവർത്തിക്കും, പൂർണ്ണ-മെമ്മറി ഡിട്ടേർമിനിസ്റ്റിക് ടെസ്റ്റ് ബാക്ക്എൻഡിലും.

## പ്രധാന ഫീച്ചറുകൾ

- ബൈയ്‌സ്ഡ് റഫറൻസ് കൗണ്ടിംഗ്: 56 ബൈറ്റ് ടാസ്ക് ഹെഡർ ഓണർ ത്രെഡിൽ സാധാരണ കൗണ്ടിംഗ് ഉപയോഗിക്കുന്നു; ക്രോസ്-കോർ ക്ലോൺ ചെയ്ത വേക്കറുകൾക്ക് മാത്രം റിമോട്ട് കൗണ്ടിംഗ്. ലോക്കൽ വേക്ക്, ക്ലോണും ഡ്രോപ്പും സാധാരണ റീഡ്/റൈറ്റ്.
- ടാസ്കുകൾ റഫറൻസ് പിടിക്കുന്നില്ല: കോർ കോൺടക്സ്റ്റിലൂടെ സ്പോൺ ചെയ്ത ടാസ്കുകൾ ഉടമസ്ഥ ത്രെഡും കോൺടക്സ്റ്റ് ഐഡിയും മാത്രം പേജിക്കുന്നു; സൃഷ്ടിയിലും ഡ്രോപ്പിലും ഒരു റഫറൻസ് കൗണ്ട് ലാഭിക്കുന്നു; ഇൻബോക്സ് ടിക്കറ്റ് തിരിച്ചെത്തുമ്പോൾ മാത്രം ഐഡി പ്രകാരം കണ്ടെത്തും.
- സീറോ-ആലോക്കേഷൻ റെഡി ക്യൂ: 2 KB ഫിക്സഡ് റിംഗ് L1 കാഷിൽ നിലനിൽക്കുന്നു, കൂടാതെ ഏറ്റവും താൽക്കാലിക വേക്ക് സ്ലോട്ടും ടാസ്ക്-ഹെഡർ ഫീൾഡുകൾ പുനർസൃഷ്ടിക്കുന്ന ഇൻട്രൂസീവ് ഓവർഫ്ലോ ലിസ്റ്റും ഉണ്ട്; ബാർസ്റ്റ് ഇടിഞ്ഞ ശേഷം ക്യൂ ഫിക്സഡ് ഫൂട്പ്രിന്റിൽ തിരികെ വരുന്നു.
- കോൺസ്റ്റന്റ്-ടൈം ടൈമിംഗ്: നാല്-തല 64-സ്ലോട്ട് ബിറ്റ്മാപ്പ് ടൈമർ വീലുകൾ മൊത്തം 4 KB; അടുത്ത ഡെഡ്ലൈൻ ബിറ്റ്മാപ്പ് റൊട്ടേഷനും ട്രേയിംഗ്-സീറോ കൗണ്ടും ചേർന്ന് ഒരൊറ്റ പാസ്-ൽ കണക്കാക്കുന്നു; ശൂന്യ സ്ലോട്ടുകളെല്ലാം പാസ് ചെയ്യുന്നു.
- ഐഡിൾ മെമ്മറി റീക്ലമേഷൻ: 1 Hz റീക്ലെയിം ഹൂക്ക് ലൂപിനൊപ്പം മുന്നോട്ട് വരുന്നു; സ്ലോട്ട് ടേബിളുകൾ, ബഫർ പൂളുകൾ, അല്ലെങ്കിൽ ഡ്രൈവറുകൾ ഇതിലൂടെ ഐഡിൾ ഫിസിക്കൽ മെമ്മറി തിരികെ നൽകാം, പ്രത്യേക ടൈമർ ടാസ്ക് അാവശ്യമില്ല.
- ലാസി-സ്റ്റാർട്ട് ബ്ലോക്കിംഗ് പൂൾ: ആദ്യത്തെ ബ്ലോക്കിംഗ് ടാസ്ക് വർക്ക് ത്രെഡ് സൃഷ്ടിക്കുന്നു; ഐഡിൾ ടൈംഔട്ടിന് ശേഷം ത്രെഡ് സ്വയം പോകുന്നു; ബ്ലോക്കിംഗ് ഉപയോഗിക്കാത്ത കോറുകളിൽ ത്രെഡുകൾ ബാക്കിനിൽക്കില്ല.
- ക്രമീകൃത ഷട്ട്ഡൗൺ: എക്സിക്യൂട്ടർ ആദ്യം റൂട്ട് വേക്കർ ഓഫ് ചെയ്യുന്നു, പിന്നീട് സജീവ ടാസ്കുകൾ റദ്ദാക്കുന്നു, ടൈമർ വീൽ വൃത്തിയാക്കുന്നു, വർക്ക് ത്രെഡുകൾ ജോയിൻ ചെയ്യുന്നു, അവസാനമായി ഡ്രൈവർ റിലീസ് ചെയ്യുന്നു; വൈകി എത്തുന്ന വേക്കുകൾ ഇതിനകം ഓഫ് ചെയ്ത സിഗ്നലിൽ മാത്രം തെറ്റുന്നു.

## ഫൈൽ ലേഔട്ട്

| ഫൈൽ                     | ഉള്ളടക്കം                                                                           |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | പാക്കേജ് സംഗ്രഹവും പരസ്യ ഇന്റർഫേസ് എക്സ്പോർട്ടുകളും.                                |
| `src/task.rs`           | ടാസ്ക് ഹെഡർ, ബൈയ്‌സ്ഡ് റഫറൻസ് കൗണ്ടിംഗ്, സ്റ്റേറ്റ് മഷീനും റോ ടാസ്ക് ഹെൻഡിലും.      |
| `src/waker.rs`          | ഡുയൽ-പാത്ത് വേക്ക് ടേബിൾ, ബോറോഡ് വേക്കറും ക്രോസ്-കോർ ടിക്കറ്റ് ഇൻബോക്സും.           |
| `src/queue.rs`          | റെഡി റിംഗ്, ഓവർഫ്ലോ ലിസ്റ്റ്, കോ-ഓപ്പറേറ്റീവ് ബഡ്ജറ്റും കോർ കോൺടക്സ്റ്റും.          |
| `src/timer.rs`          | ടൈമർ വീൽ, സ്ലിപ്പും ടൈംഔട്ട് പ്രിമിറ്റീവുകൾ, പീരിയോഡിക് ടൈമിംഗും റീക്ലെയിം ഹൂക്കും. |
| `src/blocking.rs`       | ഡിമാൻഡ്-ബേസ്ഡ് സൃഷ്ടി, ഐഡിൾ-എക്സിറ്റ് ബ്ലോക്കിംഗ് ത്രെഡ് പൂൾ.                       |
| `src/exec.rs`           | എക്സിക്യൂട്ടർ ലൂപ്, സിസ്റ്റം ക്ലോക്കും ഷട്ട്ഡൗൺ ക്രമവും.                            |
| `src/join.rs`           | ടാസ്ക് ജോയിൻ ഹെൻഡിലും റിസൾട്ട് എക്സ്റ്റൻഷനുകളും.                                    |
| `src/error.rs`          | ടാസ്ക് ഫെയിലർ കാരണങ്ങൾ.                                                             |
| `examples/exec_loop.rs` | പൂർണ്ണ ഡെമോ: ടാസ്ക് സ്പോൺ, യീൽഡ്, ടൈമിംഗ്, ബ്ലോക്കിംഗ്, ഷട്ട്ഡൗൺ നേരത്തെ ക്ലീനപ്പ്. |

## ഉപയോഗവും ഇന്റർഫേസും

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

പൂർണ്ണ ഡെമോ `examples/exec_loop.rs`-ൽ; ഡിട്ടേർമിനിസ്റ്റിക് ടെസ്റ്റ് ബാക്ക്എൻഡിൽ പ്രവർത്തനം.

## ഇന്റർഫേസ്

### എക്സിക്യൂട്ടർ

`Executor<D, C = SystemClock>` ഒരു കോർ കോൺടക്സ്റ്റും ഒരു ഡ്രൈവറും ബൈൻഡ് ചെയ്യുന്നു.

- `new`, `with_driver_clock`, `with_clock`: യഥാക്രമം സിസ്റ്റം ക്ലോക്ക്, ഡ്രൈവർ സ്വന്തം ക്ലോക്ക്, അല്ലെങ്കിൽ ഏതെങ്കിലും ക്ലോക്കിൽ ന്യൂണു.
- `driver`, `ctx`, `local_wake`, `enter`: ഡ്രൈവർ, കോർ കോൺടക്സ്റ്റ്, ലൂപ് വേക്ക് ഹെൻഡിൾ ലഭിക്കുക, അല്ലെങ്കിൽ കോൺടക്സ്റ്റിലേക്ക് പ്രവേശിക്കുക.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ടാസ്ക് സ്പോൺ, ബ്ലോക്കിംഗ് ക്ലോസർ സബ്മിറ്റ്, പൂൾ സൃഷ്ടിക്കുന്നതിന് മുൻപ് അതിന്റെ കോൺഫിഗ് സെറ്റ് ചെയ്യുക.
- `register_reclaim`, `unregister_reclaim`: 1 Hz റീക്ലെയിം ഹൂക്ക് ചേർക്കുക/നീക്കം ചെയ്യുക.
- `block_on`: മൂല ഫ്യൂച്ചർ ഡ്രൈവ് ചെയ്യുന്നു. ഓരോ ചക്രത്തിലും ആദ്യം ക്രോസ്-കോർ ടിക്കറ്റുകൾ വൃത്തിയാക്കി, ടൈം വീലും റീക്ലെയ്മേഷൻ റിതവും പുരോഗതിപ്പെടുത്തി, ഒരു കോഎപ്പറേറ്റീവ് ബഡ്ജറ്റ് റൺ നടത്തുന്നു; സിംഗിൾ-കോർ ഫാസ്റ്റ് പാത്ത് ലോക്കൽ ക്യൂ, അലിഖിത ടിക്കറ്റുകൾ അല്ലെങ്കിൽ മൂല വാക്കപ്പ് എന്നിവയിൽ ജോലി അവശേഷിക്കുമ്പോൾ അടുത്ത ചക്രത്തിലേക്ക് നേരിട് പോകുന്നു, മൂന്നും ശൂന്യമാകുമ്പോൾ മാത്രം കാത്തിരിക്കുന്നു. ടൈമർ ഇല്ലെങ്കിലും ഡ്രൈവറിന്റെ `has_dirty_reclaim()` ഫോഴ്സ് ആണെങ്കിൽ `None` നൽകി അനന്ത ബ്ലോക്കിംഗ്, അല്ലെങ്കിൽ ഏറ്റവും അടുത്ത ഡെഡ്‌ലൈൻ പ്രകാരം ബൗണ്ടഡ് വെയിറ്റ്. ലോക്കൽ ഏറ്റി ക്യൂ പരിശോധന നീള കൗണ്ടർ മാത്രം വായിക്കുന്നു, റെഡി റിംഗ് സ്കാനു ചെയ്യില്ല. സ്വന്തം ഡ്രൈവിംഗ് ചെയ്യുന്ന ഫ്യൂച്ചറിനുള്ളിൽ റീഎൻട്രൻസ് നടത്തിയാൽ നേരിട്ട് എറർ.
- `Clock`-ഉം `LocalSpawn`-ഉം ഇംപ്ലിമെൻറ് ചെയ്യുന്നു; ഡിസ്ട്രക്ഷൻ ഫിക്സഡ് ക്രമത്തിൽ സിഗ്നലുകൾ ഓഫ്, ടാസ്കുകൾ റദ്ദാക്കൽ, വർക്ക് ത്രെഡുകൾ ജോയിൻ, ഡ്രൈവർ റിലീസ്.

`SystemClock` `Instant`-െ പ്രമേയം, റീഡിംഗ് മൊണോടോണിക് നാനോസെക്കൻഡ്, സിസ്റ്റം സിൽപ്പ് സമയം ഒഴിവാക്കുന്നു.

### കോർ കോൺടക്സ്റ്റും ടാസ്കുകളും

`CoreContext` റെഡി ക്യൂ, അക്റ്റീവ് ടാസ്ക് ടേബിൾ, ടൈമർ വീൽ, ക്രോസ്-കോർ ടിക്കറ്റ് ഇൻബോക്സ്, ബ്ലോക്കിംഗ് പൂൾ എന്നിവ പിടിക്കുന്നു.

- `new`, `with_now_ns`: ഷീറോ അല്ലെങ്കിൽ നൽകിയിരിക്കുന്ന റീഡിംഗിൽ നിന്ന് സൃഷ്ടിക്കുക.
- `enter`: ഗാർഡ് ഡിസ്ട്രോയ് ചെയ്തുവരെ കോൺടക്സ്റ്റിൽ പ്രവേശിക്കുക; `spawn` ടാസ്ക് സ്പോൺ ചെയ്യുക.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ഒരു കോ-ഓപ്പറേറ്റീവ് ബഡ്ജറ്റ് എക്സ്യൂട്ട്, ഐഡിൾ വരെ ഡ്രൈവ്, അല്ലെങ്കിൽ റിമോട്ട് ടിക്കറ്റുകൾ മാത്രം പ്രോസസ് ചെയ്യുക.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: ടൈംലൈൻ മുന്നോട്ട് കൊണ്ടുപോകൽ ও ഇന്ററോയ്ക്കൽ.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` സീറോ-ആലോക്കേഷൻ റെഡി ക്യൂ; `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ഓപ്പറേഷനുകളും ലെങ്ത് ക്വറി; `drive_budget` `DriveStat { polled, has_more }` മടക്കിക്കുന്നു. ഫിക്സഡ് ഷേപ്പ് `L1_RING_CAP`, `LIFO_STREAK_MAX`, `COOP_BUDGET` കോൺസ്റ്റന്റുകൾ വിവരിക്കുന്നു.

`spawn_local` ও `try_spawn_local` നിലവിലെ എൻടറഡ് കോൺടക്സ്റ്റിലേക്ക് ടാസ്ക് സ്പോൺ ചെയ്യുന്നു; `yield_now` ഒരാൾ യീൽഡ് ചെയ്ത് റീസ്‌ക്യൂളിംഗ് FIFO എൻഡിൽ വിടുന്നു. `RawTask` ও `LocalWakeHandle` ടാസ്ക്-ലെവൽ സ്കെഡുലിംഗ്, ക്യാൻസൽ, വേക്കെപ്പ്, ജോയിൻ നൽകുന്നു; `TaskSched` ടാസ്ക് കരുതുന്ന സ്കെഡുലർ കൺട്രാക്ട്, `TaskHdr` ഫിക്സഡ് 56-ബൈറ്റ് ടാസ്ക് ഹെഡർ, `current_owner_id` നിലവിലെ ത്രെഡിന്റെ ഓണർ ഐഡി മടക്കിക്കുന്നു.

`JoinHandle<T>` `Future<Output = io::Result<T>>` ഇംപ്ലിമെൻറ് ചെയ്യുന്നു; `is_finished`, `cancel`, `detach`, `abort` നൽകുന്നു. `JoinResultExt` റിസൾട്ടിൽ `exec_error`, `is_cancelled`, `is_panicked`, `unwrap_or_cancel` നൽകുന്നു, ക്യാൻസലേഷനും പാനിക്കും വേർതിരിച്ചു പലനിലയിൽ നോക്കാനായി.

### ടൈമിംഗ്

`TimerWheel` നാല്-തല ബിറ്റ്മാപ്പ് ടൈമർ വീൽ; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` എന്നിവ ഹാൻഗിംഗ്, ഡിസആർം, അഡ്വാൻസ്, ക്വറി കവർ ചെയ്യുന്നു; `TOTAL_SLOT`, `WHEEL_SPAN`, `NS_PER_TICK` ഫിക്സഡ് ടിക് സ്കേൽ വിവരിക്കുന്നു.

`sleep` ও `sleep_until` ഇംബെഡഡ് `TimerNode` ഉള്ള `Sleep` മടക്കിക്കുന്നു, മെമ്മറി ആലോക്കേഷൻ ഇല്ല; `timeout` ও `timeout_at` `Timeout<F>` മടക്കിക്കുന്നു, ടൈംഔട്ട് `Elapsed` റിപ്പോർട്ട് ചെയ്യുന്നു; `interval` `Interval` മടക്കിക്കുന്നു, `tick` പീരിയോഡ് അനുസരിച്ച് മുന്നോട്ട് വന്ന് ബാക്ക്‌ലോഗ് ബീറ്റുകൾ പാസ് ചെയ്യുന്നു. `Deadline` `Instant` അല്ലെങ്കിൽ നാനോസെക്കൻഡ് റീഡിംഗ് ഏജ്ക്സെപ്റ്റ്.

`register_reclaim`, `try_register_reclaim`, `unregister_reclaim` എൻടറഡ് കോൺടക്സ്റ്റിലെ 1 Hz റീക്ലെയിം ഹൂക്കുകൾ മാനേജ് ചെയ്യുന്നു, പീരിയഡ് `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ഒരു അഡ്വാൻസിൽ ഫയർ ചെയ്ത ഡിജിറ്റുകളുടെയും എക്സ്യൂട്ട് ചെയ്ത ഹൂക്കുകളുടെയും എണ്ണം റിപ്പോർട്ട് ചെയ്യുന്നു.

### ബ്ലോക്കിംഗ് പൂൾ

`BlockingPool` ആദ്യ `spawn`-ൽ മാത്രം ആദ്യത്തെ വർക്ക് ത്രെഡ് സൃഷ്ടിക്കുന്നു; `idle_timeout`-വിൽ കഴിഞ്ഞ ഐഡിൾ ത്രെഡുകൾ സ്വയം പോകുന്നു.

- `new`, `with_wake`: വേക്ക് സോഴ്സ് ഇല്ലാതെ അല്ലെങ്കിൽ ലൂപ് വേക്ക് സോഴ്സോടെ സൃഷ്ടിക്കുക.
- `spawn`: ക്ലോസർ സബ്മിറ്റ് ചെയ്ത് `BlockingHandle<R>` മടക്കിക്കുക.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: കൗണ്ടുകൾ നിരീക്ഷിക്കുക അല്ലെങ്കിൽ പൂൾ ഓഫ് ചെയ്യുക.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ഡിഫോൾട്ട് ലിമിറ്റ് `DEFAULT_MAX_THREAD`, ഡിഫോൾട്ട് ഐഡിൾ `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` ഇംപ്ലിമെൻറ് ചെയ്യുന്നു; `is_finished`, `cancel`, `abort` നൽകുന്നു; ഹെൻഡിൾ ഡിസ്പോസ്പോസ് ചെയ്താൽ ടാസ്ക് ക്യാൻസൽ.
- `spawn_blocking` ও `try_spawn_blocking`: നിലവിലെ എൻടറഡ് കോൺടക്സ്റ്റിലേക്ക് ക്ലോസർ സബ്മിറ്റ് ചെയ്യുക.

### ക്രോസ്-കോർ വേക്കെപ്പും എററുകളും

`WakeDrainQueue` ഓണർ ത്രെഡിലെ ടിക്കറ്റ് ഇൻബോക്സ്; `set_remote_wake` ലൂപ് വേക്ക് സോഴ്സ് ഇൻസ്റ്റോൾ ചെയ്യുന്നു; `WakeReturn` റിമോട്ട് ത്രെഡിന് നൽകുന്ന പ്രൊഡ്യൂസർ ഹെൻഡിൾ; `WakerRef` ബോറോഡ്, കൗണ്ട് വർദ്ധിപ്പിക്കാത്ത വേക്കർ.

ഓരോ കോർ കോൺടക്സ്റ്റിന്റെ ഇൻബോക്സ് ഓണർ ത്രെഡും കോൺടക്സ്റ്റ് ഐഡിയും പ്രകാരം ഷാർഡഡ് റെജിസ്ട്രിയിൽ റെജിസ്റ്റർ ചെയ്തിരിക്കുന്നു; ടാസ്ക് ടിക്കറ്റ് തിരിച്ചെത്തുമ്പോൾ മാത്രം ഐഡി പ്രകാരം പ്രൊഡ്യൂസർ ഹെൻഡിൾ എടുക്കുന്നു. ഇൻബോക്സ് ഓഫ് ചെയ്യുമ്പോൾ മാത്രം അൺറെജിസ്റ്റർ; വൈകി എത്തുന്ന ടിക്കറ്റുകൾ സെൻഡർ സ്ഥലത്ത് ഡ്രോപ്പ് ചെയ്യുന്നു.

`ExecError` ടാസ്ക് ക്യാൻസൽ, ടാസ്ക് പാനിക്, എക്സിക്യൂട്ടർ അഭാവം, എക്സിക്യൂട്ടർ ഓഫ് എന്നിവ വേർതിരിക്കുന്നു; `std::io::Error`-ലേക്ക് ക്യാസ്റ്റ് ചെയ്യാം.
