[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-வின் ஒற்றை-கோர் திட்டமிடல் கர்னல். ஒரு இயக்க முறைமை இழை ஒரு செயலாக்க மையத்தைத் தனியாக ஆக்கிரமிக்கிறது; பணிகள், தயார் வரிசை, நேரச் சக்கரம் மற்றும் தடுப்புத் தொகுப்பு ஆகியவை அந்த இழைக்கே சொந்தம்; திட்டமிடல் சூடான பாதையில் பூட்டு இல்லை, அணு கட்டளைகளும் இல்லை.

இது மேலடுக்குக்கு மூன்று விஷயங்களை வழங்குகிறது: பணிகளை உருவாக்கி எழுப்புதல், காலக்கெடுவின்படி பணிகளை எழுப்புதல், தடுக்கும் அழைப்புகளை கர்னலுக்கு வெளியேயுள்ள இழைகளுக்கு ஒப்படைத்தல். நிறைவு நிகழ்வுகளை அழைப்பவரின் இயக்கி உள்ளே அனுப்புகிறது, எனவே அதே கர்னல் உண்மையான தள இயக்கிகளிலும், தூய நினைவகத்தில் இயங்கும் உறுதியான சோதனைப் பின்தளத்திலும் இயங்க முடியும்.

## முக்கிய அம்சங்கள்

- சார்பு குறிப்பு எண்ணிக்கை: 56 பைட் பணித் தலைப்பு உரிமையாளர் இழையில் சாதாரண எண்ணிக்கையைப் பயன்படுத்துகிறது; கோர்-கடந்து நகலெடுக்கப்பட்ட எழுப்பிகள் மட்டுமே தொலை எண்ணிக்கைக்குச் செல்கின்றன; உள்ளூர் எழுப்புதல், நகலெடுத்தல் மற்றும் விடுவித்தல் அனைத்தும் சாதாரண படிப்பு/எழுத்துச் செயல்பாடுகள்.
- பணிகள் குறிப்பை வைத்திருக்காது: கோர் சூழல் வழியாக உருவாக்கப்படும் பணிகள் சொந்த இழை மற்றும் சூழல் எண்ணை மட்டுமே பதிவு செய்கின்றன, உருவாக்கம் மற்றும் விடுவித்தலில் தலா ஒரு குறிப்பு எண்ணிக்கை குறைகிறது; டிக்கெட் திரும்பி வரும்போதுதான் இன்பாக்ஸ் எண்ணின் மூலம் தேடுகிறது.
- பூஜ்ய ஒதுக்கீட்டு தயார் வரிசை: 2 KB நிலையான வளையம் முதல் நிலை தற்காலிக சேமகத்தில் நிலைத்திருக்கிறது; கூடுதலாக ஒரு சமீபத்திய எழுப்பு இடமும், பணித் தலைப்புப் புலங்களை மீண்டும் பயன்படுத்தும் ஊடுருவும் வழிமிகு இணைப்பட்டியலும் உள்ளன; உச்சநிலை வடிந்த பிறகு வரிசை நிலையான ஆக்கிரமிப்புக்குத் திரும்புகிறது.
- மாறா நேர நேரக்கட்டுப்பாடு: நான்கு நிலை 64 இடமிடப் பட நேரச் சக்கரம் மொத்தம் 4 KB ஆக்கிரமிக்கிறது; அடுத்த காலக்கெடு படச் சுழற்சி மற்றும் வால் பூஜ்ய எண்ணிக்கையால் ஒரே முறையில் கணக்கிடப்படுகிறது; காலி இடமிடங்கள் அனைத்தும் தவிர்க்கப்படுகின்றன.
- செயலற்ற நினைவக மீட்பு: 1 Hz மீட்புக் கொக்கி சுழற்சி முன்னேற்றத்துடன் இயங்குகிறது; இடமிட அட்டவணை, இடையகத் தொகுப்பு அல்லது இயக்கி இதன் மூலம் செயலற்ற இயற்பியல் நினைவகத்தைத் திருப்பித் தரலாம்; தனி நேரக்கட்டுப்பாட்டுப் பணி தேவையில்லை.
- தாமதத் தொடக்க தடுப்புத் தொகுப்பு: முதல் தடுக்கும் பணிதான் பணி இழையை உருவாக்குகிறது; செயலற்ற காலக்கெடு முடிந்த பிறகு இழை தானாக வெளியேறுகிறது; தடுப்புத் திறனைப் பயன்படுத்தாத கோர்களில் இழைகள் எஞ்சாது.
- ஒழுங்கான மூடல்: இயக்கி முதலில் மூல எழுப்பலை மூடுகிறது, பின்னர் செயலில் உள்ள பணிகளை ரத்துசெய்கிறது, நேரச் சக்கரத்தைக் காலி செய்கிறது, பணி இழைகளை ஒன்றுசேர்க்கிறது, இறுதியாகவே இயக்கியை விடுவிக்கிறது; தாமதமாக வரும் எழுப்புதல் ஏற்கனவே மூடப்பட்ட சமிக்ஞையையே தாக்கும்.

## கோப்பு அமைப்பு

| கோப்பு                  | உள்ளடக்கம்                                                                                                            |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | தொகுப்பு-நிலை கண்ணோட்டமும் பொது இடைமுக ஏற்றுமதியும்.                                                                  |
| `src/task.rs`           | பணித் தலைப்பு, சார்பு குறிப்பு எண்ணிக்கை, நிலை இயந்திரம் மற்றும் மூல பணிக் கைப்பிடி.                                  |
| `src/waker.rs`          | இருபாதை எழுப்பு அட்டவணை, கடன் எழுப்பி மற்றும் கோர்-கடந்து டிக்கெட் இன்பாக்ஸ்.                                         |
| `src/queue.rs`          | தயார் வளையம், வழிமிகு இணைப்பட்டியல், ஒத்துழைப்பு பட்ஜெட் மற்றும் கோர் சூழல்.                                          |
| `src/timer.rs`          | நேரச் சக்கரம், உறக்கம் மற்றும் காலாவதி அடிப்படைச் செயல்பாடுகள், கால இடைவெளி நேரக்கட்டுப்பாடு மற்றும் மீட்புக் கொக்கி. |
| `src/blocking.rs`       | தேவைக்கேற்ப உருவாக்கி, செயலற்ற நிலையில் வெளியேறும் தடுப்பு இழைத் தொகுப்பு.                                            |
| `src/exec.rs`           | இயக்கி சுழற்சி, கணினி நேரக்கடிகாரம் மற்றும் மூடல் வரிசை.                                                              |
| `src/join.rs`           | பணி இணைப்புக் கைப்பிடி மற்றும் முடிவு நீட்டிப்பு.                                                                     |
| `src/error.rs`          | பணி தோல்விக்கான காரணங்கள்.                                                                                            |
| `examples/exec_loop.rs` | முழுமையான விளக்கம்: பணிகளை உருவாக்குதல், வழங்குதல், நேரக்கட்டுப்பாடு, தடுத்தல் மற்றும் மூடும்போது சுத்தம் செய்தல்.    |

## பயன்பாடு மற்றும் இடைமுகங்கள்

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

முழுமையான விளக்கத்தை `examples/exec_loop.rs`-ல் காண்க; அது உறுதியான சோதனைப் பின்தளத்தில் இயங்குகிறது.

## இடைமுகங்கள்

### இயக்கி

`Executor<D, C = SystemClock>` ஒரு கோர் சூழலையும் ஒரு இயக்கியையும் ஒன்றோடொன்று பிணைக்கிறது.

- `new`, `with_driver_clock`, `with_clock`: முறையே கணினி நேரக்கடிகாரம், இயக்கியின் சொந்த நேரக்கடிகாரம் அல்லது ஏதேனும் நேரக்கடிகாரத்துடன் கட்டமைக்கும்.
- `driver`, `ctx`, `local_wake`, `enter`: இயக்கி, கோர் சூழல், சுழற்சி எழுப்புக் கைப்பிடியை மீட்டெடுக்கும், அல்லது சூழலுக்குள் நுழையும்.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: பணியை உருவாக்குதல், தடுக்கும் முடிவுச் சார்பைச் சமர்ப்பித்தல், தொகுப்பு உருவாக்கப்படும் முன் அதன் அமைப்பை அமைத்தல்.
- `register_reclaim`, `unregister_reclaim`: 1 Hz மீட்புக் கொக்கியைச் சேர்த்தல் அல்லது நீக்குதல்.
- `block_on`: மூல future-ஐ இயக்குகிறது. ஒவ்வொரு சுற்றிலும் முதலில் cross-core டிக்கெட்டுகளை காலியாக்கி, நேரச் சக்கரமும் மீட்புத் தாளமும் முன்னேற்றி, ஒரு சுற்றின் கூட்டாண்மைப் பட்ஜெட்டைச் செயல்படுத்துகிறது; single-core விரைவுப் பாதை உள்ளூர் வரிசையிலோ, நிலைவரி டிக்கெட்டுகளிலோ அல்லது root wakeup இலோ இன்னும் வேலை இருந்தால் அடுத்த சுற்றுக்கு நேரடியாகச் செல்கிறது; மூன்றும் காலியாக இருந்தால் மட்டுமே காத்திருக்கிறது. டைமர் இல்லாத நிலையிலும் இயக்கி `has_dirty_reclaim()` false ஆகவும் இருந்தால் `None` வழியாக முடிவிலி உயர்வு நடைபெறும்; மற்ற நேரத்தில் அருகிலுள்ள கடைசி நேரத்திற்கேற்ப வரம்பு காத்திருப்பு. உள்ளூர் காலி வரிசைச் சோதனை நீள எண்ணிக்கையை மட்டுமே படிக்கும்; ready ring ஐ ஸ்கேன் செய்யாது. தனது சொந்த future-ல் மீள்நுழைதல் நேரடியாகப் பிழை தரும்.
- `Clock` மற்றும் `LocalSpawn`-ஐச் செயல்படுத்துகிறது; அழிவுச் செயல்பாடு நிலையான வரிசையில் சமிக்ஞைகளை மூடி, பணிகளை ரத்துசெய்து, பணி இழைகளை ஒன்றுசேர்த்து, இயக்கியை விடுவிக்கிறது.

`SystemClock` `Instant`-ஐ மூலப்புள்ளியாகக் கொண்டது; அளவீடு ஒற்றைச்சீரான நானோவினாடிகள்; கணினி உறக்க நேரம் விலக்கப்பட்டுள்ளது.

### கோர் சூழல் மற்றும் பணிகள்

`CoreContext` தயார் வரிசை, செயலில் உள்ள பணி அட்டவணை, நேரச் சக்கரம், கோர்-கடந்து டிக்கெட் இன்பாக்ஸ் மற்றும் தடுப்புத் தொகுப்பை வைத்திருக்கிறது.

- `new`, `with_now_ns`: பூஜ்யத்திலிருந்து அல்லது கொடுக்கப்பட்ட அளவீட்டிலிருந்து உருவாக்கும்.
- `enter`: காவலர் அழியும் வரை சூழலுக்குள் நுழையும்; `spawn` பணியை உருவாக்கும்.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ஒரு சுற்று ஒத்துழைப்பு பட்ஜெட்டை இயக்குதல், செயலற்ற நிலை வரை இயக்குதல், அல்லது தொலை டிக்கெட்டுகளை மட்டும் கையாளுதல்.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: காலக்கோட்டை முன்னேற்றுதல் மற்றும் வினவுதல்.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` பூஜ்ய ஒதுக்கீட்டு தயார் வரிசை; `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` மற்றும் நீள வினவலை வழங்குகிறது; `drive_budget` `DriveStat { polled, has_more }`-ஐத் திரும்பத் தருகிறது. நிலையான வடிவம் `L1_RING_CAP`, `LIFO_STREAK_MAX` மற்றும் `COOP_BUDGET` மாறிலிகளால் விவரிக்கப்படுகிறது.

`spawn_local` மற்றும் `try_spawn_local` தற்போது நுழைந்துள்ள சூழலுக்குப் பணிகளை உருவாக்குகின்றன; `yield_now` ஒரு முறை வழங்கி மறுவரிசைப்படுத்தலை FIFO முனைக்கு அளிக்கிறது. `RawTask` மற்றும் `LocalWakeHandle` பணி-நிலை திட்டமிடல், ரத்து, எழுப்புதல் மற்றும் இணைப்பை வழங்குகின்றன; `TaskSched` என்பது பணிகள் சுமக்கும் திட்டமிடல் ஒப்பந்தம்; `TaskHdr` நிலையான 56 பைட் பணித் தலைப்பு; `current_owner_id` தற்போதைய இழையின் உரிமையாளர் எண்ணைத் திரும்பத் தருகிறது.

`JoinHandle<T>` `Future<Output = io::Result<T>>`-ஐச் செயல்படுத்துகிறது; `is_finished`, `cancel`, `detach` மற்றும் `abort`-ஐ வழங்குகிறது. `JoinResultExt` முடிவின் மீது `exec_error`, `is_cancelled`, `is_panicked` மற்றும் `unwrap_or_cancel`-ஐ வழங்கி, ரத்து மற்றும் பீதியை வேறுபடுத்திக் கையாள உதவுகிறது.

### நேரக்கட்டுப்பாடு

`TimerWheel` நான்கு நிலை பட நேரச் சக்கரம்; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` ஆகியவை இணைத்தல், ரத்துசெய்தல், முன்னேற்றுதல் மற்றும் வினவுதலை உள்ளடக்குகின்றன; `TOTAL_SLOT`, `WHEEL_SPAN` மற்றும் `NS_PER_TICK` அதன் நிலையான அளவுகோலை விவரிக்கின்றன.

`sleep` மற்றும் `sleep_until` உள்ளமைந்த `TimerNode`-ஐக் கொண்ட `Sleep`-ஐத் திரும்பத் தருகின்றன, நினைவக ஒதுக்கீடு இல்லை; `timeout` மற்றும் `timeout_at` `Timeout<F>`-ஐத் திரும்பத் தருகின்றன, காலாவதி `Elapsed`-ஐ அறிவிக்கிறது; `interval` `Interval`-ஐத் திரும்பத் தருகிறது, `tick` கால இடைவெளியின்படி முன்னேறி தேங்கிய துடிப்புகளைத் தவிர்க்கிறது. `Deadline` `Instant` அல்லது நானோவினாடி அளவீட்டை ஏற்கிறது.

`register_reclaim`, `try_register_reclaim` மற்றும் `unregister_reclaim` சூழலுக்குள் நுழையும் 1 Hz மீட்புக் கொக்கியை நிர்வகிக்கின்றன; கால இடைவெளி `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ஒரு முன்னேற்றத்தில் தூண்டப்பட்ட முனைகளின் எண்ணிக்கையையும் இயக்கப்பட்ட கொக்கிகளின் எண்ணிக்கையையும் தெரிவிக்கிறது.

### தடுப்புத் தொகுப்பு

`BlockingPool` முதல் `spawn`-இல் மட்டுமே முதல் பணி இழையை உருவாக்குகிறது; `idle_timeout`-ஐ வượt செயலற்றிருக்கும் இழைகள் தானாக வெளியேறுகின்றன.

- `new`, `with_wake`: சுழற்சி எழுப்பு மூலம் இல்லாமல் அல்லது அதனுடன் உருவாக்குதல்.
- `spawn`: முடிவுச் சார்பைச் சமர்ப்பித்து `BlockingHandle<R>`-ஐத் திரும்பத் தருகிறது.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: எண்ணிக்கைகளைக் கவனித்தல் அல்லது தொகுப்பை மூடுதல்.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: இயல்புநிலை உச்சவரம்பு `DEFAULT_MAX_THREAD`, இயல்புநிலை செயலற்ற நிலை `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>`-ஐச் செயல்படுத்துகிறது; `is_finished`, `cancel` மற்றும் `abort`-ஐ வழங்குகிறது; கைப்பிடியைக் கைவிட்டால் பணி ரத்துசெய்யப்படும்.
- `spawn_blocking` மற்றும் `try_spawn_blocking`: தற்போது நுழைந்துள்ள சூழலுக்கு முடிவுச் சார்பைச் சமர்ப்பிக்கும்.

### கோர்-கடந்து எழுப்புதல் மற்றும் பிழைகள்

`WakeDrainQueue` உரிமையாளர் இழைப் பக்கத்தின் டிக்கெட் இன்பாக்ஸ்; `set_remote_wake` சுழற்சி எழுப்பு மூலத்தை நிறுவுகிறது; `WakeReturn` தொலை இழைகளுக்கு ஒப்படைக்கப்படும் உற்பத்தியாளர் கைப்பிடி; `WakerRef` கடனாகப் பெறப்பட்ட, எண்ணிக்கையை அதிகரிக்காத எழுப்பி.

ஒவ்வொரு கோர் சூழலின் இன்பாக்ஸூம் உரிமையாளர் இழை மற்றும் சூழல் எண்ணின் மூலம் துண்டுப் பதிவேட்டில் பதிவு செய்யப்படுகிறது; பணி டிக்கெட்டுகளைத் திரும்பச் செலுத்தும்போதுதான் எண்ணின் மூலம் உற்பத்தியாளர் கைப்பிடி எடுக்கப்படுகிறது. இன்பாக்ஸ் மூடப்படும்போதுதான் பதிவு நீக்கப்படும்; தாமதமாக வரும் டிக்கெட்டுகளை அனுப்புநர் அதே இடத்தில் விடுவிக்கிறார்.

`ExecError` பணி ரத்து, பணிப் பீதி, இயக்கி இல்லாமை மற்றும் இயக்கி ஏற்கனவே மூடப்பட்டுள்ளது ஆகியவற்றை வேறுபடுத்துகிறது; மேலும் `std::io::Error`-ஆக மாற்றப்படலாம்.
