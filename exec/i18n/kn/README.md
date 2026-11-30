[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio ನ ಏಕ-ಕೋರ್ ಸ್ಕ್ಯೆಡ್ಯೂಲಿಂಗ್ ಕೋರ್. ಒಂದು ಆಪರೇಟಿಂಗ್ ಸಿಸ್ಟಮ್ ಥ್ರೆಡ್ ಒಂದು ಎಕ್ಸಿಕ್ಯೂಷನ್ ಕೋರ್‌ನ್ನು ಏಕಾಂಗಿಯಾಗಿ ಹೊಂದಿದೆ, ಟಾಸ್ಕುಗಳು, ರೆಡಿ ಕ್ಯೂ, ಟೈಮರ್ ವ್ಹೀಲ್ ಮತ್ತು ಬ್ಲಾಕಿಂಗ್ ಪೂಲ್ ಎಲ್ಲವೂ ಆ ಥ್ರೆಡ್‌ಗೆ ಸೇರಿವೆ, ಸ್ಕ್ಯೆಡ್ಯೂಲಿಂಗ್ ಹಾಟ್ ಪಾತ್‌ನಲ್ಲಿ ಲಾಕ್ ಇಲ್ಲ, ಅಡ್ಯಾಟಮಿಕ್ ಇನ್‌ಸ್ಟ್ರಕ್ಷನ್‌ಗಳೂ ಕಳುಹಿಸುವುದಿಲ್ಲ.

ಇದು ಉನ್ನತ ಮಟ್ಟಕ್ಕೆ ಮೂರು ಕಾರ್ಯಗಳನ್ನು ಒದಗಿಸುತ್ತದೆ: ಟಾಸ್ಕ್‌ಗಳನ್ನು ರಚಿಸಿ ಎಚ್ಚರಿಸುವುದು, ಡಿಡ್‌ಲೈನ್ ಪ್ರಕಾರ ಟಾಸ್ಕ್‌ಗಳನ್ನು ಎಚ್ಚರಿಸುವುದು, ಮತ್ತು ಬ್ಲಾಕಿಂಗ್ ಕಾಲ್‌ಗಳನ್ನು ಕೋರ್-ಬಾಹಿರ ಥ್ರೆಡ್‌ಗಳಿಗೆ ವರ್ಗಾಯಿಸುವುದು. ಪೂರ್ಣತೆ ಘಟನೆಗಳನ್ನು ಕಾಲಿಸಿದವರ ಡ್ರೈವರ್ ನೀಡುತ್ತದೆ; ಆದ್ದರಿಂದ ಅದೇ ಕೋರ್ ನಿಜವಾದ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಡ್ರೈವರ್‌ಗಳ ಮೇಲೆಯೂ, ಪೂರ್ತಿ ಮೆಮೊರಿಯಲ್ಲಿರುವ ಡಿಸಿಲ್ಟಿಂಡ್ ಟೆಸ್ಟ್ ಬ್ಯಾಕೆಂಡ್‌ಗಳ ಮೇಲೆಯೂ ಕಾರ್ಯನಿರ್ವಹಿಸಬಲ್ಲದು.

## ಮೂಲ ವಿಶಿಷ್ಟತೆಗಳು

- ಬ್ಯಾಸ್ಡ್ ರೆಫರೆನ್ಸ್ ಕೌಂಟಿಂಗ್: 56-ಬೈಟ್ ಟಾಸ್ಕ್ ಹೆಡರ್ ಆದ್ಯ ಥ್ರೆಡ್‌ನಲ್ಲಿ ಸಾಮಾನ್ಯ ಕೌಂಟ್ ಬಳಕೆ ಮಾಡುತ್ತದೆ; ಕೋರ್-ಕ್ರಾಸಿಂಗ್ ಖೋನಿನ ವೇಕರ್‌ಗಳು ಮಾತ್ರ ರಿಮೋಟ್ ಕೌಂಟ್‌ಗೆ ಹೋಗುತ್ತವೆ; ಸ್ಥಳೀಯ ಎಚ್ಚರಿಕೆ, ಖೋನಿ ಮತ್ತು ವಿಮೋಚನೆ ಎಲ್ಲವೂ ಸಾಮಾನ್ಯ ಓದು/ಬರಹ.
- ಟಾಸ್ಕ್‌ಗಳು ರೆಫರೆನ್ಸ್ ಹಿಡಿಯುವುದಿಲ್ಲ: ಕೋರ್ ಕನ್ಟೆಕ್ಸ್ಟ್ ಮೂಲಕ ಉತ್ಪಾದಿಸಿದ ಟಾಸ್ಕ್‌ಗಳು ಸಂಬಂಧಿಸಿದ ಥ್ರೆಡ್ ಮತ್ತು ಕನ್ಟೆಕ್ಸ್ಟ್ ಸಂಖ್ಯೆಯನ್ನು ಮಾತ್ರ ದಾಖಲಿಸುತ್ತವೆ; ಉತ್ಪಾದನೆ ಮತ್ತು ವಿಮೋಚನೆಯಲ್ಲಿ ಪರ್ಯಾಯ ಒಂದು ರೆಫರೆನ್ಸ್ ಕೌಂಟ್ ಕಡಿಮೆಯಾಗುತ್ತದೆ; ಇನ್‌ಬಾಕ್ಸ್ ಟಿಕೆಟ್ ಹಿಂತಿರುಗಿದಾಗ ಸಂಖ್ಯೆಯ ಪ್ರಕಾರ ಪಡೆಯಬೇಕಾಗುತ್ತದೆ.
- ಶೂನ್ಯ-ವಿಂಗಡಿಸುವ ರೆಡಿ ಕ್ಯೂ: 2 KB ಫಿಕ್ಸ್ಡ್ ರಿಂಗ್ L1 ಕ್ಯಾಶ್‌ನಲ್ಲಿ ಸ್ಥಿರವಾಗಿದೆ; ಇದರ ಜೊತೆಗೆ ಒಂದು ಇತ್ತೀಚಿನ ವೇಕ್ ಸ್ಲಾಟ್ ಮತ್ತು ಟಾಸ್ಕ್ ಹೆಡರ್ ಫೀಲ್ಡ್‌ಗಳನ್ನು ಪುನಃಬಳಕೆ ಮಾಡುವ ಇಂಟ್ರೂಸಿವ್ ಆಫ್ಲೋ ಪಿಪ್ಲಿಂಗ್ ಲಿಸ್ಟ್; ಫ್ಲೋಡ್ ಇದ್ದಂತೆ ಕ್ಯೂ ಫಿಕ್ಸ್ಡ್ ಆಕ್ಯೂಪೆನ್ಸಿಗೆ ಹಿಂತಿರುಗುತ್ತದೆ.
- ಸ್ಥಿರ-ಸಮಯ ಟೈಮಿಂಗ್: ನಾಲ್ಕು ಮಟ್ಟದ 64-ಸ್ಲಾಟ್ ಬಿಟ್‌ಮ್ಯಾಪ್ ಟೈಮರ್ ವ್ಹೀಲ್ ಒಟ್ಟು 4 KB ಸ್ವೀಕರಿಸುತ್ತದೆ; ಇಳಿಜಾರಿನ ಡಿಡ್‌ಲೈನ್ ಬಿಟ್‌ಮ್ಯಾಪ್ ರೊಟೇಶನ್ ಮತ್ತು ಟ್ರೇಲಿಂಗ್ ಜಿರೋ ಕೌಂಟ್‌ನಿಂದ ಒಮ್ಮೆಯಲ್ಲಿ ಲೆಕ್ಕಿಸಲಾಗುತ್ತದೆ; ಖಾಲಿ ಸ್ಲಾಟ್‌ಗಳು ಎಲ್ಲವೂ ದಾಟಿಕೊಳ್ಳುತ್ತವೆ.
- ಖಾಲಿ ಮೆಮೊರಿ ರಿಕ್ಲೆಮ್: 1 Hz ರಿಕ್ಲೆಮ್ ಹುಕ್‌ಗಳು ಲೂಪ್‌ನೊಂದಿಗೆ ಮುನ್ನಡೆಯುತ್ತವೆ; ಸ್ಲಾಟ್ ಟೇಬಲ್, ಬಫರ್ ಪೂಲ್ ಅಥವಾ ಡ್ರೈವರ್ ಖಾಲಿ ಭೌತಿಕ ಮೆಮೊರಿಯನ್ನು ಹಿಂತಿರುಗಿಸಬಹುದು, ಡೆಡಿಕ್ಯೇಟೆಡ್ ಟೈಮರ್ ಟಾಸ್ಕ್ ಬೇಡ.
- ಲೇಜಿ ಸ್ಟಾರ್ಟ್ ಬ್ಲಾಕಿಂಗ್ ಪೂಲ್: ಮೊದಲ ಬ್ಲಾಕಿಂಗ್ ಟಾಸ್ಕ್‌ನಿಂದಲೇ ವರ್ಕರ್ ಥ್ರೆಡ್ ರಚನೆಯಾಗುತ್ತದೆ; ಖಾಲಿ ಸಮಯದ ಮಿತಿ ಮೀರಿದ ನಂತರ ಥ್ರೆಡ್‌ಗಳು ತಮ್ಮದೇ ಆದ ವಿಧಾನದಿಂದ ನಿರ್ಗಮಿಸುತ್ತವೆ; ಬ್ಲಾಕಿಂಗ್ ಸಾಮರ್ಥ್ಯವನ್ನು ಬಳಸದ ಕೋರ್‌ಗಳಲ್ಲಿ ಥ್ರೆಡ್‌ಗಳು ಉಳಿಯುವುದಿಲ್ಲ.
- ವ್ಯವಸ್ಥಿತ ಶಟ್‌ಡೌನ್: ಎಕ್ಸಿಕ್ಯೂಟರ್ ಮೊದಲು ರೂಟ್ ವೇಕ್‌ನ್ನು ಮುಚ್ಚುತ್ತದೆ, ನಂತರ ಸಕ್ರಿಯ ಟಾಸ್ಕ್‌ಗಳನ್ನು ರದ್ದುಗೊಳಿಸಿ, ಟೈಮರ್ ವ್ಹೀಲ್‌ನ್ನು ಶೂನ್ಯಗೊಳಿಸಿ, ವರ್ಕರ್ ಥ್ರೆಡ್‌ಗಳನ್ನು ಸೇರಿಸಿ, ಇಡೀಕೊನೆಯಲ್ಲಿ ಡ್ರೈವರ್‌ನ್ನು ವಿಮೋಚಿಸುತ್ತದೆ; ಇಳಿಜಾರಿನ ವೇಕ್‌ಗಳು ಮುಚ್ಚಿದ ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಮಾತ್ರ ತಾಗುತ್ತವೆ.

## ಫೈಲ್ ಜೋಡಿ

| ಫೈಲ್                    | ವಿಷಯ                                                                                               |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | ಪ್ಯಾಕೇಜ್ ಮಟ್ಟದ ಸಂಕ್ಷಿಪ್ತ ವಿವರಣೆ ಮತ್ತು ಸಾರ್ವಜನಿಕ ಇಂಟರ್ಫೇಸ್ ರಫ್ಕೆ.                                   |
| `src/task.rs`           | ಟಾಸ್ಕ್ ಹೆಡರ್, ಬ್ಯಾಸ್ಡ್ ರೆಫರೆನ್ಸ್ ಕೌಂಟಿಂಗ್, ಸ್ಟೇಟ್ ಮಷಿನ್ ಮತ್ತು ಕರಾವಳಿ ಟಾಸ್ಕ್ ಹ್ಯಾಂಡಲ್.              |
| `src/waker.rs`          | ಡ್ಯುಲ್-ಪಾತ್ ವೇಕಿಂಗ್ ಟೇಬಲ್, ಬೋರ್ಡ್ ವೇಕರ್ ಮತ್ತು ಕೋರ್-ಕ್ರಾಸಿಂಗ್ ಟಿಕೆಟ್ ಇನ್‌ಬಾಕ್ಸ್.                    |
| `src/queue.rs`          | ರೆಡಿ ರಿಂಗ್, ಆಫ್ಲೋ ಲಿಸ್ಟ್, ಕೋಆಪ್ ಬಜೆಟ್ ಮತ್ತು ಕೋರ್ ಕನ್ಟೆಕ್ಸ್ಟ್.                                      |
| `src/timer.rs`          | ಟೈಮರ್ ವ್ಹೀಲ್, ಸ್ಲೀಪ್ ಮತ್ತು ಟೈಮ್‌ಔಟ್ ಪ್ರಿಮಿಟಿವ್‌ಗಳು, ಪೀರಿಯಾಡಿಕ್ ಟೈಮಿಂಗ್ ಮತ್ತು ರಿಕ್ಲೆಮ್ ಹುಕ್‌ಗಳು.    |
| `src/blocking.rs`       | ಬೇಕಾದಾಗ ರಚಿಸುವ, ಖಾಲಿ ಸಮಯದಲ್ಲಿ ನಿರ್ಗಮಿಸುವ ಬ್ಲಾಕಿಂಗ್ ಥ್ರೆಡ್ ಪೂಲ್.                                    |
| `src/exec.rs`           | ಎಕ್ಸಿಕ್ಯೂಟರ್ ಲೂಪ್, ಸಿಸ್ಟಮ್ ಕ್ಲಾಕ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಕ್ರಮ.                                             |
| `src/join.rs`           | ಟಾಸ್ಕ್ ಜಾಯಿನ್ ಹ್ಯಾಂಡಲ್ ಮತ್ತು ರಿಸಲ್ಟ್ ಎಕ್ಸ್‌ಟೆನ್ಷನ್.                                                |
| `src/error.rs`          | ಟಾಸ್ಕ್ ಫೇಲ್ ಕಾರಣಗಳು.                                                                               |
| `examples/exec_loop.rs` | ಪೂರ್ಣ ಪ್ರದರ್ಶನೆ: ಟಾಸ್ಕ್ ಉತ್ಪಾದನೆ, ಯೀಲ್ಡ್, ಟೈಮಿಂಗ್, ಬ್ಲಾಕಿಂಗ್ ಮತ್ತು ಶಟ್‌ಡೌನ್ ಸಮಯದ ಸ್ವಚ್ಛಗೊಳಿಸುವಿಕೆ. |

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್ಫೇಸ್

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

ಪೂರ್ಣ ಪ್ರದರ್ಶನೆ `examples/exec_loop.rs` ನಲ್ಲಿ, ಡಿಸಿಲ್ಟಿಂಡ್ ಟೆಸ್ಟ್ ಬ್ಯಾಕೆಂಡ್‌ನ ಮೇಲೆ ಕಾರ್ಯನಿರ್ವಹಿಸುತ್ತದೆ.

## ಇಂಟರ್ಫೇಸ್

### ಎಕ್ಸಿಕ್ಯೂಟರ್

`Executor<D, C = SystemClock>` ಒಂದು ಕೋರ್ ಕನ್ಟೆಕ್ಸ್ಟ್ ಮತ್ತು ಒಂದು ಡ್ರೈವರ್‌ನ್ನು ಬಂಧಿಸುತ್ತದೆ.

- `new`, `with_driver_clock`, `with_clock`: ಸಿಸ್ಟಮ್ ಕ್ಲಾಕ್, ಡ್ರೈವರ್‌ನ ಸ್ವಂತ ಕ್ಲಾಕ್ ಅಥವಾ ಯಾವುದೇ ಕ್ಲಾಕ್‌ನಿಂದ ರಚಿಸುವುದು.
- `driver`, `ctx`, `local_wake`, `enter`: ಡ್ರೈವರ್, ಕೋರ್ ಕನ್ಟೆಕ್ಸ್ಟ್, ಲೂಪ್ ವೇಕ್ ಹ್ಯಾಂಡಲ್ ಪಡೆಯುವುದು, ಅಥವಾ ಕನ್ಟೆಕ್ಸ್ಟ್‌ಗೆ ಪ್ರವೇಶಿಸುವುದು.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ಟಾಸ್ಕ್ ಉತ್ಪಾದನೆ, ಬ್ಲಾಕಿಂಗ್ ಕ್ಲೋಜರ್ ಸಬ್ಮಿಟ್, ಪೂಲ್ ರಚನೆಯ ಮೊದಲು ಅದರ ಕಾನ್ಫಿಗರೇಷನ್ ಮೊದಲೇ ಸೆಟ್ ಮಾಡುವುದು.
- `register_reclaim`, `unregister_reclaim`: 1 Hz ರಿಕ್ಲೆಮ್ ಹುಕ್‌ಗಳನ್ನು ಸೇರಿಸುವುದು/ತೆಗೆಯುವುದು.
- `block_on`ಃ ಮೂಲ future ಅನ್ನು ಚಾಲನೆ ಮಾಡುತ್ತದೆ. ಪ್ರತಿ ಸುತ್ತು ಮೊದಲಿಗೆ ಕ್ರಾಸ್-ಕೋರ್ ಟಿಕೆಟ್‌ಗಳನ್ನು ಶೂನ್ಯಗೊಳಿಸಿ, ಸಮಯ ಚಕ್ಕಿ ಮತ್ತು ಪುನಃಪ್ರಾಪ್ತಿ ಬೀಟ್ ಅನ್ನು ಮುನ್ನಡೆಸಿ, ಒಂದು ಸಹಕಾರಿ ಬಜೆಟ್ ಚಕ್ರವನ್ನು ನಡೆಸಲಾಗುತ್ತದೆ; ಸಿಂಗಲ್-ಕೋರ್ ಫಾಸ್ಟ್ ಪಾತ್ ಸ್ಥಳೀಯ ಕ್ಯೂ, ಪೆಂಡಿಂಗ್ ಟಿಕೆಟ್‌ಗಳು ಅಥವಾ ಮೂಲ ವೇಕ್-ಅಪ್‌ನಲ್ಲಿ ಇನ್ನೂ ಕೆಲಸವಿದ್ದರೆ ನೇರವಾಗಿ ಮುಂದಿನ ಸುತ್ತುಗೆ ಹೋಗುತ್ತದೆ, ಮೂರೂ ಖಾಲಿಯಾಗಿದ್ದರೆ ಮಾತ್ರ ಕಾಯುತ್ತದೆ. ಟೈಮರ್ ಇಲ್ಲದಿದ್ದಾಗ ಮತ್ತು ಡ್ರೈವರ್‌ನ `has_dirty_reclaim()` false ಆಗಿದ್ದಾಗ `None` ಕಳುಹಿಸಿ ಅನಂತ ಕಾಲದವರೆಗೆ block ಆಗುತ್ತದೆ; ಇಲ್ಲದಿದ್ದರೆ ಅತ್ಯಂತ ಹತ್ತಿರದ ಡೆಡ್‌ಲೈನ್ ಆಧಾರದ ಮಿತ ಕಾಯುವಿಕೆ ಮಾಡುತ್ತದೆ. ಸ್ಥಳೀಯ ಖಾಲಿ ಕ್ಯೂ ಪರಿಶೀಲನೆ ಕೇವಲ ಉದ್ದದ ಎಣಿಕೆಯನ್ನು ಓದುತ್ತದೆ, ರೆಡಿ ರಿಂಗ್ ಅನ್ನು ಸ್ಕ್ಯಾನ್ ಮಾಡುವುದಿಲ್ಲ. ತಾನು ಚಾಲನೆ ಮಾಡುತ್ತಿರುವ future ಒಳಗೆ re-entry ಮಾಡಿದರೆ ನೇರವಾಗಿ ದೋಷ ಕಳುಹಿಸುತ್ತದೆ.
- `Clock` ಮತ್ತು `LocalSpawn` ಅನ್ನು ಒಳಗೊಂಡಿದೆ; ಡಿಸ್ಟ್ರಕ್ಟರ್ ಸ್ಥಿರ ಕ್ರಮದಲ್ಲಿ ಸಿಗ್ನಲ್‌ಗಳನ್ನು ಮುಚ್ಚಿ, ಟಾಸ್ಕ್‌ಗಳನ್ನು ರದ್ದುಗೊಳಿಸಿ, ವರ್ಕರ್ ಥ್ರೆಡ್‌ಗಳನ್ನು ಸೇರಿಸಿ ಡ್ರೈವರ್‌ನ್ನು ವಿಮೋಚಿಸುತ್ತದೆ.

`SystemClock` `Instant`‌ನ್ನು ಮೂಲದ್ವಾರವಾಗಿ ಹೊಂದಿದೆ; ರೀಡಿಂಗ್‌ಗಳು ಮೊನೋಟಾನಿಕ್ ನ್ಯಾನೋಸೆಕೆಂಡ್‌ಗಳಾಗಿದ್ದು, ಸಿಸ್ಟಮ್ ಸ್ಲೀಪ್ ಸಮಯವನ್ನು ಬಿಟ್ಟುಬಿಡುತ್ತದೆ.

### ಕೋರ್ ಕನ್ಟೆಕ್ಸ್ಟ್ ಮತ್ತು ಟಾಸ್ಕುಗಳು

`CoreContext` ರೆಡಿ ಕ್ಯೂ, ಸಕ್ರಿಯ ಟಾಸ್ಕ್ ಟೇಬಲ್, ಟೈಮರ್ ವ್ಹೀಲ್, ಕೋರ್-ಕ್ರಾಸಿಂಗ್ ಟಿಕೆಟ್ ಇನ್‌ಬಾಕ್ಸ್ ಮತ್ತು ಬ್ಲಾಕಿಂಗ್ ಪೂಲ್‌ನ್ನು ಹೊಂದಿರುತ್ತದೆ.

- `new`, `with_now_ns`: ಶೂನ್ಯದಿಂದ ಅಥವಾ ನೀಡಿರುವ ರೀಡಿಂಗ್‌ನಿಂದ ರಚಿಸುವುದು.
- `enter`: ಗಾರ್ಡ್ ಡಿಸ್ಟ್ರಕ್ಟ್ ಆವರೆಗೆ ಕನ್ಟೆಕ್ಸ್ಟ್‌ಗೆ ಪ್ರವೇಶಿಸುವುದು; `spawn` ಟಾಸ್ಕ್ ಉತ್ಪಾದಿಸುತ್ತದೆ.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ಒಂದು ಕೋಆಪ್ ಬಜೆಟ್ ಚಕ್ರ ಕಾರ್ಯನಿರ್ವಹಿಸಿ, ಖಾಲಿ ಆಗುವವರೆಗೆ ನಡೆಸಿ, ಅಥವಾ ರಿಮೋಟ್ ಟಿಕೆಟ್‌ಗಳನ್ನು ಮಾತ್ರ ಪ್ರೊಸೆಸ್ ಮಾಡಿ.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: ಟೈಮ್‌ಲೈನ್‌ನನ್ನು ಮುನ್ನಡೆಸುವುದು ಮತ್ತು ಪರಿಶೋಧಿಸುವುದು.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ಶೂನ್ಯ-ವಿಂಗಡಿಸುವ ರೆಡಿ ಕ್ಯೂ, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ಮತ್ತು ಉದ್ದ ಪರಿಶೋಧನೆ ಒದಗಿಸುತ್ತದೆ; `drive_budget` `DriveStat { polled, has_more }` ಮರಳಿಸುತ್ತದೆ. ಫಿಕ್ಸ್ಡ್ ಆಕಾರವನ್ನು ಸ್ಥಿರಗಳ `L1_RING_CAP`, `LIFO_STREAK_MAX` ಮತ್ತು `COOP_BUDGET` ವಿವರಿಸುತ್ತವೆ.

`spawn_local` ಮತ್ತು `try_spawn_local` ಪ್ರಸ್ತುತ ಪ್ರವೇಶಿಸಿದ ಕನ್ಟೆಕ್ಸ್ಟ್‌ಗೆ ಟಾಸ್ಕ್‌ಗಳನ್ನು ಉತ್ಪಾದಿಸುತ್ತವೆ; `yield_now` ಒಮ್ಮೆ ಯೀಲ್ಡ್ ಮಾಡಿ ರೀಸೊರ್ಟ್‌ನ್ನು FIFO ಎಂಡ್‌ಗೆ ಹanded ಹೆಚ್ಚಿಸುತ್ತದೆ. `RawTask` ಮತ್ತು `LocalWakeHandle` ಟಾಸ್ಕ್-ಮಟ್ಟದ ಸ್ಕ್ಯೆಡ್ಯೂಲಿಂಗ್, ರದ್ದು, ಎಚ್ಚರಿಕೆ ಮತ್ತು ಜಾಯಿನ್ ಒದಗಿಸುತ್ತವೆ; `TaskSched` ಟಾಸ್ಕ್ ಹೊರುವ ಸ್ಕ್ಯೆಡ್ಯೂಲರ್ ಒಪ್ಪಂದ, `TaskHdr` ಫಿಕ್ಸ್ಡ್ 56-ಬೈಟ್ ಟಾಸ್ಕ್ ಹೆಡರ್, `current_owner_id` ಪ್ರಸ್ತುತ ಥ್ರೆಡ್‌ನ ಆದ್ಯ ಸಂಖ್ಯೆಯನ್ನು ಮರಳಿಸುತ್ತದೆ.

`JoinHandle<T>` `Future<Output = io::Result<T>>` ಅನ್ನು ಒಳಗೊಳ್ಳುತ್ತದೆ, `is_finished`, `cancel`, `detach` ಮತ್ತು `abort` ಒದಗಿಸುತ್ತದೆ. `JoinResultExt` ರಿಸಲ್ಟ್ ಮೇಲೆ `exec_error`, `is_cancelled`, `is_panicked` ಮತ್ತು `unwrap_or_cancel` ಒದಗಿಸುತ್ತದೆ, ರದ್ದುಗೊಳಿಸುವಿಕೆ ಮತ್ತು ಪ್ಯಾನಿಕ್‌ಗಳನ್ನು ಬೇರೆಯಾಗಿ ಗುರುತಿಸಲು ಅನುವು ಮಾಡಿಕೊಳ್ಳುತ್ತದೆ.

### ಟೈಮಿಂಗ್

`TimerWheel` ನಾಲ್ಕು-ಮಟ್ಟದ ಬಿಟ್‌ಮ್ಯಾಪ್ ಟೈಮರ್ ವ್ಹೀಲ್; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` ಮೌಂಟ್, ವಿಮೋಚನೆ, ಮುನ್ನಡೆ ಮತ್ತು ಪರಿಶೋಧನೆಗಳನ್ನು ಒಳಗೊಳ್ಳುತ್ತವೆ; `TOTAL_SLOT`, `WHEEL_SPAN` ಮತ್ತು `NS_PER_TICK` ಅದರ ಫಿಕ್ಸ್ಡ್ ಸ್ಕೇಲ್‌ನ್ನು ವಿವರಿಸುತ್ತವೆ.

`sleep` ಮತ್ತು `sleep_until` ಒಳಗೊಂಡಿರುವ `TimerNode` ಒಟ್ಟಿಗೆ `Sleep` ಮರಳಿಸುತ್ತವೆ, ಮೆಮೊರಿಯನ್ನು ವಿಂಗಡಿಸುವುದಿಲ್ಲ; `timeout` ಮತ್ತು `timeout_at` `Timeout<F>` ಮರಳಿಸುತ್ತವೆ, ಟೈಮ್‌ಔಟ್ `Elapsed` ವರದಿ ಮಾಡುತ್ತದೆ; `interval` `Interval` ಮರಳಿಸುತ್ತದೆ, `tick` ಪೀರಿಯಾಡಿಕ್ ಮುನ್ನಡೆಸಿ ನಿಲ್ಲಿಸಿದ ಟಿಕ್‌ಗಳನ್ನು ದಾಟುತ್ತದೆ. `Deadline` `Instant` ಅಥವಾ ನ್ಯಾನೋಸೆಕೆಂಡ್ ರೀಡಿಂಗ್ ಸ್ವೀಕರಿಸುತ್ತದೆ.

`register_reclaim`, `try_register_reclaim` ಮತ್ತು `unregister_reclaim` ಕನ್ಟೆಕ್ಸ್ಟ್‌ಗೆ ಪ್ರವೇಶಿಸುವ 1 Hz ರಿಕ್ಲೆಮ್ ಹುಕ್‌ಗಳನ್ನು ನಿರ್ವಹಿಸುತ್ತವೆ, ಪೀರಿಯಾಡ್ `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ಒಂದು ಮುನ್ನಡೆಯಲ್ಲಿ ಟ್ರಿಗರ್ ಆದ ನೋಡ್ ಸಂಖ್ಯೆ ಮತ್ತು ಕಾರ್ಯನಿರ್ವಹಿಸಿದ ಹುಕ್ ಸಂಖ್ಯೆಯನ್ನು ವರದಿ ಮಾಡುತ್ತದೆ.

### ಬ್ಲಾಕಿಂಗ್ ಪೂಲ್

`BlockingPool` ಮೊದಲ `spawn`‌ನಲ್ಲಿ ಮಾತ್ರ ಮೊದಲ ವರ್ಕರ್ ಥ್ರೆಡ್‌ನ್ನು ರಚಿಸುತ್ತದೆ; `idle_timeout` ಮೀರಿದ ಖಾಲಿ ಥ್ರೆಡ್‌ಗಳು ತಾವೇ ನಿರ್ಗಮಿಸುತ್ತವೆ.

- `new`, `with_wake`: ಲೂಪ್ ವೇಕ್ ಸೋರ್ಸ್ ಇಲ್ಲದೆ ಅಥವಾ ಇದ್ದಂತೆ ರಚಿಸುವುದು.
- `spawn`: ಕ್ಲೋಜರ್‌ನ್ನು ಸಬ್ಮಿಟ್ ಮಾಡಿ `BlockingHandle<R>` ಮರಳಿಸುತ್ತದೆ.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: ಗಣನೆಯನ್ನು ಗಮನಿಸಿ ಅಥವಾ ಪೂಲ್‌ನ್ನು ಮುಚ್ಚಿ.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ಡೀಫಾಲ್ಟ್ ಮಿತಿ `DEFAULT_MAX_THREAD`, ಡೀಫಾಲ್ಟ್ ಖಾಲಿ ಸಮಯ `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` ಅನ್ನು ಒಳಗೊಳ್ಳುತ್ತದೆ, `is_finished`, `cancel` ಮತ್ತು `abort` ಒದಗಿಸುತ್ತದೆ; ಹ್ಯಾಂಡಲ್‌ನ್ನು ತ್ಯಜಿಸಿದಾಗ ಟಾಸ್ಕ್ ರದ್ದುಗೊಳಿಸಲ್ಪಡುತ್ತದೆ.
- `spawn_blocking` ಮತ್ತು `try_spawn_blocking`: ಪ್ರಸ್ತುತ ಪ್ರವೇಶಿಸಿದ ಕನ್ಟೆಕ್ಸ್ಟ್‌ಗೆ ಕ್ಲೋಜರ್‌ನ್ನು ಸಬ್ಮಿಟ್ ಮಾಡುತ್ತದೆ.

### ಕೋರ್-ಕ್ರಾಸಿಂಗ್ ವೇಕಿಂಗ್ ಮತ್ತು ಏರ್‌ಪರ್‌ಗಳು

`WakeDrainQueue` ಆದ್ಯ ಥ್ರೆಡ್ ಪಾರ್ಶ್‌ನ ಟಿಕೆಟ್ ಇನ್‌ಬಾಕ್ಸ್; `set_remote_wake` ಲೂಪ್ ವೇಕ್ ಸೋರ್ಸ್ ಇನ್‌ಸ್ಟಾಲ್ ಮಾಡುತ್ತದೆ; `WakeReturn` ರಿಮೋಟ್ ಥ್ರೆಡ್‌ಗೆ ನೀಡುವ ಪ್ರೋಡ್ಯೂಸರ್ ಹ್ಯಾಂಡಲ್; `WakerRef` ಬೋರ್ಡ್ ಮತ್ತು ಕೌಂಟ್ ಸೇರಿಸದ ವೇಕರ್.

ಪ್ರತಿಯೊಂದು ಕೋರ್ ಕನ್ಟೆಕ್ಸ್ಟ್‌ನ ಇನ್‌ಬಾಕ್ಸ್ ಆದ್ಯ ಥ್ರೆಡ್ ಮತ್ತು ಕನ್ಟೆಕ್ಸ್ಟ್ ಸಂಖ್ಯೆಯಿಂದ ಷಾರ್ಡ್ ರೆಜಿಸ್ಟ್ರಿಯಲ್ಲಿ ದಾಖಲಿಸಲಾಗಿದೆ; ಟಾಸ್ಕ್ ಟಿಕೆಟ್ ಹಿಂತಿರುಗಿದಾಗ ಸಂಖ್ಯೆಯ ಪ್ರಕಾರ ಪ್ರೋಡ್ಯೂಸರ್ ಹ್ಯಾಂಡಲ್ ಪಡೆಯಲಾಗುತ್ತದೆ. ಇನ್‌ಬಾಕ್ಸ್ ಮುಚ್ಚಿದಾಗ ಮಾತ್ರ ಅನ್‌ರೆಜಿಸ್ಟರ್ ಆಗುತ್ತದೆ; ಇಳಿಜಾರಿನ ಟಿಕೆಟ್‌ಗಳನ್ನು ಬಿಸ್ತುಕೊಡುವವರು ಸ್ಥಳೀಯವಾಗಿ ವಿಮೋಚಿಸುತ್ತಾರೆ.

`ExecError` ಟಾಸ್ಕ್ ರದ್ದು, ಟಾಸ್ಕ್ ಪ್ಯಾನಿಕ್, ಎಕ್ಸಿಕ್ಯೂಟರ್ ಕೊರತೆ ಮತ್ತು ಎಕ್ಸಿಕ್ಯೂಟರ್ ಮುಚ್ಚಿರುವಿಕೆಗಳನ್ನು ವಿಭಜಿಸುತ್ತದೆ, ಮತ್ತು `std::io::Error` ಗೆ ಪರಿವರ್ತಿಸಬಹುದು.
