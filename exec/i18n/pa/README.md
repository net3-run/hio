[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio ਦਾ ਸਿੰਗਲ-ਕੋਰ ਸਕੈਡਿਊਲਿੰਗ ਕਰਨਲ। ਇੱਕ ਓਪਰੇਟਿੰਗ ਸਿਸਟਮ ਥ੍ਰੇਡ ਇੱਕ ਈਕਜ਼ੈਕਿਊਸ਼ਨ ਕੋਰ ਨੂੰ ਪੂਰੀ ਤਰ੍ਹਾਂ ਲੈਂਦਾ ਹੈ; ਟਾਸਕ, ਰੈਡੀ ਕਿਊ, ਟਾਈਮਰ ਵਹੀਲ ਅਤੇ ਬਲਾਕਿੰਗ ਪੂਲ ਸਭ ਉਸੇ ਥ੍ਰੇਡ ਦੇ ਹੁੰਦੇ ਹਨ; ਸਕੈਡਿਊਲਿੰਗ ਹੌਟ ਪਾਥ 'ਤੇ ਕੋਈ ਲਾੱਕ ਨਹੀਂ, ਨਾ ਕੋਈ ਐਟਮਿਕ ਇੰਸਟਰਕਸ਼ਨ।

ਇਹ ਉੱਪਰਲੇ ਪੱਧਰ ਨੂੰ ਤਿੰਨ ਕੰਮ ਦੇਂਦਾ ਹੈ: ਟਾਸਕ ਬਣਾ ਕੇ ਜਾਗਾਉਣਾ, ਡੈਡਲਾਈਨ ਮੁਤਾਬਕ ਟਾਸਕ ਜਾਗਾਉਣਾ, ਅਤੇ ਬਲਾਕਿੰਗ ਕਾਲਾਂ ਨੂੰ ਕੋਰ-ਬਾਹਰ ਥ੍ਰੇਡਾਂ 'ਤੇ ਛੱਡਣਾ। ਕੰਪਲੀਸ਼ਨ ਈਵੈਂਟ ਬੁਲਾਉਣ ਵਾਲੇ ਡ੍ਰਾਈਵਰ ਵੱਲੋਂ ਭੇਜੇ ਜਾਂਦੇ ਹਨ, ਇਸ ਲਈ ਇੱਕੋ ਕਰਨਲ ਫਿਲਾਂ ਪਲਾਟਫਾਰਮ ਡ੍ਰਾਈਵਰ 'ਤੇ ਵੀ ਚੱਲ ਸਕਦਾ ਹੈ ਅਤੇ ਪ੍ਰਿੰ-ਮੈਮੋਰੀ ਡਿਟਰਮਿਨਿਸਟਿਕ ਟੈਸਟ ਬੈਕਐਂਡ 'ਤੇ ਵੀ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਬਾਇਜ਼ਡ ਰੈਫਰੈਂਸ ਕਾਊਂਟਿੰਗ: 56 ਬਾਈਟ ਟਾਸਕ ਹੈਡ ਅਪਨਾਉਂਦੇ ਥ੍ਰੇਡ ਵਿੱਚ ਨਾਰਮਲ ਕਾਊਂਟ ਵਰਤਦਾ ਹੈ, ਸਿਰਫ਼ ਕ੍ਰੋਸ-ਕੋਰ ਕਲੋਨ ਕੀਤੇ ਗਏ ਵੇਕਰੇ ਹੀ ਰਿਮੋਟ ਕਾਊਂਟ ਦਾ ਰਸਤਾ ਲੈਂਦੇ ਹਨ; ਲੋਕਲ ਵੇਕਅਪ, ਕਲੋਨ ਅਤੇ ਫ੍ਰੀ ਸਭ ਨਾਰਮਲ ਰੀਡ-ਰਾਈਟ ਹਨ।
- ਟਾਸਕ ਰੈਫਰੈਂਸ ਨਹੀਂ ਰੱਖਦੇ: ਕੋਰ ਕੰਟੈਕਸਟ ਰਾਹੀਂ ਡੈਰਾਈਵ ਕੀਤੇ ਗਏ ਟਾਸਕ ਸਿਰਫ਼ ਆਪਣਾ ਥ੍ਰੇਡ ਅਤੇ ਕੰਟੈਕਸਟ ਨੰਬਰ ਰਿਕਾਰਡ ਕਰਦੇ ਹਨ, ਜਨਰੇਸ਼ਨ ਅਤੇ ਫ੍ਰੀ 'ਤੇ ਕਾਊਂਟ ਇੱਕ ਵਾਰ ਘੱਟ; ਇਨਬਾਕਸ ਟਿਕਟ ਵਾਪਸੀ 'ਤੇ ਨੰਬਰ ਨਾਲ ਖੋਜਦਾ ਹੈ।
- ਜ਼ੀਰੋ-ਅਲਾਕੇਸ਼ਨ ਰੈਡੀ ਕਿਊ: 2 KB ਫਿਕਸਡ ਰਿੰਗ ਪਹਿਲੇ ਪੱਧਰ ਦੇ ਕੈਸ਼ 'ਤੇ ਰਹਿੰਦਾ ਹੈ, ਇੱਕ ਰੀਸੈਂਟ ਵੇਕਅਪ ਸਲਾਟ ਅਤੇ ਇੱਕ ਇੰਟ੍ਰੂਸਿਵ ਓਵਰਫਲੋ ਲਿੰਕਡ ਲਿਸਟ ਜੋ ਟਾਸਕ ਹੈਡ ਫੀਲਡ ਕੋਇਲੈੱਟ ਕਰਦੀ ਹੈ; ਸਪਾਈਕ ਖਤਮ ਹੋਣ 'ਤੇ ਕਿਊ ਫਿਕਸਡ ਆਕਾਰ ਵਿੱਚ ਵਾਪਸ ਆ ਜਾਂਦੀ ਹੈ।
- ਕੰਸਟੈਂਟ-ਟਾਈਮ ਟਾਈਮਿੰਗ: ਚਾਰ ਪੱਧਰੀ 64-ਸਲਾਟ ਬਿਟਮੈਪ ਟਾਈਮਰ ਵਹੀਲ 4 KB ਵਿੱਚ ਹੁੰਦੀ ਹੈ; ਅਗਲੀ ਡੈਡਲਾਈਨ ਬਿਟਮੈਪ ਰੋਟੇਸ਼ਨ ਅਤੇ ਟ੍ਰੇਇਲਿੰਗ ਜ਼ੀਰੋ ਕਾਊਂਟ ਨਾਲ ਇੱਕ ਵਾਰੀ ਵਿੱਚ ਨਿਰਧਾਰਤ ਹੁੰਦੀ ਹੈ, ਖਾਲੀ ਸਲਾਟ ਸਾਰੇ ਸਕਿੱਪ ਹੁੰਦੇ ਹਨ।
- ਆਈਡਲ ਮੈਮੋਰੀ ਰੀਕਲੇਮ: 1 Hz ਰੀਕਲੇਮ ਹੁੱਕ ਲੂਪ ਨਾਲ ਅੱਗੇ ਵਧਦਾ ਹੈ; ਸਲਾਟ ਟੇਬਲ, ਬਫਰ ਪੂਲ ਜਾਂ ਡ੍ਰਾਈਵਰ ਇਸ ਰਾਹੀਂ ਆਈਡਲ ਫਿਜ਼ਿਕਲ ਮੈਮੋਰੀ ਵਾਪਸ ਕਰ ਸਕਦੇ ਹਨ, ਕੋਈ ਆਲੋਕ ਟਾਈਮਰ ਟਾਸਕ ਲੋੜ ਨਹੀਂ।
- ਲੇਜ਼ੀ ਸਟਾਰਟ ਬਲਾਕਿੰਗ ਪੂਲ: ਪਹਿਲਾ ਬਲਾਕਿੰਗ ਟਾਸਕ ਹੀ ਵਰਕਰ ਥ੍ਰੇਡ ਬਣਾਉਂਦਾ ਹੈ, ਆਈਡਲ ਟਾਈਮਆਉਟ ਬਾਅਦ ਥ੍ਰੇਡ ਆਪ ਖਤਮ ਹੋ ਜਾਂਦਾ ਹੈ, ਬਲਾਕਿੰਗ ਆਬਿਲਿਟੀ ਨਾ ਵਰਤਣ ਵਾਲੇ ਕੋਰ 'ਤੇ ਕੋਈ ਥ੍ਰੇਡ ਨਹੀਂ ਰਹਿੰਦਾ।
- ਕ੍ਰਮਵਾਰ ਸ਼ੱਟਡਾਊਨ: ਈਜ਼ੈਕਿਊਟਰ ਪਹਿਲਾਂ ਰੂਟ ਵੇਕਅਪ ਬੰਦ ਕਰਦਾ ਹੈ, ਫਿਰ ਐਕਟਿਵ ਟਾਸਕ ਕੈਂਸਲ ਕਰਦਾ ਹੈ, ਟਾਈਮਰ ਵਹੀਲ ਖਾਲੀ ਕਰਦਾ ਹੈ, ਵਰਕਰ ਥ੍ਰੇਡ ਜੋੜਦਾ ਹੈ, ਅਤੇ ਅੰਤ ਵਿੱਚ ਡ੍ਰਾਈਵਰ ਛੱਡਦਾ ਹੈ; ਬਾਅਦ ਵਾਲੇ ਵੇਕਅਪ ਸਿਰਫ਼ ਬੰਦ ਸਿਗਨਲ 'ਤੇ ਹੀਟ ਕਰਦੇ ਹਨ।

## ਫਾਈਲ ਵਿਵਸਥਾ

| ਫਾਈਲ                    | ਸਮੱਗਰੀ                                                                        |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | ਪੈਕ ਲੈਵਲ ਓਵਰਵਿਊ ਅਤੇ ਪਬਲਿਕ ਇੰਟਰਫੇਸ ਐਕਸਪੋਰਟ।                                    |
| `src/task.rs`           | ਟਾਸਕ ਹੈਡ, ਬਾਇਜ਼ਡ ਰੈਫਰੈਂਸ ਕਾਊਂਟਿੰਗ, ਸਟੇਟ ਮਸ਼ੀਨ ਅਤੇ ਰਾਓ ਟਾਸਕ ਹੈਂਡਲ।             |
| `src/waker.rs`          | ਡੂਅਲ-ਪਾਥ ਵੇਕ ਟੇਬਲ, ਬੋਰੋਡ ਵੇਕਰੇ ਅਤੇ ਕ੍ਰੋਸ-ਕੋਰ ਟਿਕਟ ਇਨਬਾਕਸ।                     |
| `src/queue.rs`          | ਰੈਡੀ ਰਿੰਗ, ਓਵਰਫਲੋ ਲਿਸਟ, ਕੋ-ਓਪਰੇਟਿਵ ਬਜਟ ਅਤੇ ਕੋਰ ਕੰਟੈਕਸਟ।                       |
| `src/timer.rs`          | ਟਾਈਮਰ ਵਹੀਲ, ਸਲੀਪ ਅਤੇ ਟਾਈਮਆਉਟ ਪ੍ਰਿੰਮਿਟਿਵ, ਪੀਰੀਡਿਕ ਟਾਈਮਿੰਗ ਅਤੇ ਰੀਕਲੇਮ ਹੁੱਕ।     |
| `src/blocking.rs`       | ਓਨ-ਡਿਮੈਂਡ ਬਣਾਉਣ, ਆਈਡਲ ਖਤਮ ਹੋਣ ਵਾਲਾ ਬਲਾਕਿੰਗ ਥ੍ਰੇਡ ਪੂਲ।                         |
| `src/exec.rs`           | ਈਜ਼ੈਕਿਊਟਰ ਲੂਪ, ਸਿਸਟਮ ਕਲਾੱਕ ਅਤੇ ਸ਼ੱਟਡਾਊਨ ਕ੍ਰਮ।                                 |
| `src/join.rs`           | ਟਾਸਕ ਜੁਆਨ ਹੈਂਡਲ ਅਤੇ ਰਿਜ਼ਲਟ ਐਕਸਟੈਂਸ਼ਨ।                                         |
| `src/error.rs`          | ਟਾਸਕ ਫੇਲਰ ਕਾਰਨ।                                                               |
| `examples/exec_loop.rs` | ਪੂਰਾ ਡੈਮੋ: ਟਾਸਕ ਡੈਰਾਈਵੇਸ਼ਨ, ਯੀਲਡ, ਟਾਈਮਿੰਗ, ਬਲਾਕਿੰਗ ਅਤੇ ਸ਼ੱਟਡਾਊਨ ਵਿੱਚ ਕਲੀਨਅੱਪ। |

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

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

ਪੂਰਾ ਡੈਮੋ `examples/exec_loop.rs` ਵਿੱਚ ਹੈ, ਡਿਟਰਮਿਨਿਸਟਿਕ ਟੈਸਟ ਬੈਕਐਂਡ 'ਤੇ ਚਲਾਇਆ ਜਾਂਦਾ ਹੈ।

## ਇੰਟਰਫੇਸ

### ਈਜ਼ੈਕਿਊਟਰ

`Executor<D, C = SystemClock>` ਇੱਕ ਕੋਰ ਕੰਟੈਕਸਟ ਨੂੰ ਇੱਕ ਡ੍ਰਾਈਵਰ ਨਾਲ ਜੋੜਦਾ ਹੈ।

- `new`, `with_driver_clock`, `with_clock`: ਕ੍ਰਮਵਾਰ ਸਿਸਟਮ ਕਲਾੱਕ, ਡ੍ਰਾਈਵਰ ਆਪਣਾ ਕਲਾੱਕ ਜਾਂ ਕਿਸੇ ਵੀ ਕਲਾੱਕ ਨਾਲ ਬਣਾਉਣਾ।
- `driver`, `ctx`, `local_wake`, `enter`: ਡ੍ਰਾਈਵਰ, ਕੋਰ ਕੰਟੈਕਸਟ, ਲੂਪ ਵੇਕ ਹੈਂਡਲ ਵਾਪਸ ਲਿਆਉਣਾ ਜਾਂ ਕੰਟੈਕਸਟ ਵਿੱਚ ਆਉਣਾ।
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ਟਾਸਕ ਡੈਰਾਈਵ ਕਰਨਾ, ਬਲਾਕਿੰਗ ਕਲੋਜ਼ਰ ਜਮ੍ਹਾਂ ਕਰਨਾ, ਪੂਲ ਬਣਨ ਤੋਂ ਪਹਿਲਾਂ ਉਸ ਦੀ ਕਾਨਫਿਗ ਸੈੱਟ ਕਰਨਾ।
- `register_reclaim`, `unregister_reclaim`: 1 Hz ਰੀਕਲੇਮ ਹੁੱਕ ਜੋੜਨਾ/ਹਟਾਉਣਾ।
- `block_on` : ਮੂਲ ਫਿਊਚਰ ਨੂੰ ਚਲਾਉਂਦਾ ਹੈ। ਹਰ ਚੱਕਰ ਵਿੱਚ ਸਭ ਤੋਂ ਪਹਿਲਾਂ ਕ੍ਰਾਸ-ਕੋਰ ਟਿਕਟ ਸਾਫ਼ ਕਰੇ, ਸਮਾਂ-ਵਹੀਲ ਅਤੇ ਰੀਕਲੇਮ ਬੀਟ ਅੱਗੇ ਵਧਾਏ, ਅਤੇ ਇੱਕ ਰਾਊਂਡ ਦੇ ਨਿਵੇਕਿਅਰ ਬਜਟ ਚਲਾਏ; ਸਿੰਗਲ-ਕੋਰ ਫਾਸਟ ਪਾਥ ਲੋਕਲ ਕੁਇ, ਬਾਕੀ ਟਿਕਟ ਜਾਂ ਮੂਲ ਵੱਕਅਪ ਵਿੱਚ ਕੰਮ ਹੋਣ 'ਤੇ ਸਿੱਧੀ ਅਗਲੇ ਚੱਕਰ ਵਿੱਚ ਚਲਦੀ ਹੈ—ਸਿਰਫ਼ ਤਿੰਨਾਂ ਦੀ ਖ਼ਾਲੀ ਹੋਣ 'ਤੇ ਉਡਾਈ ਲੈਂਦੀ ਹੈ। ਕੋਈ ਟਾਈਮਰ ਨਾ ਹੋਣ ਅਤੇ ਡ੍ਰਾਈਵਰ ਦਾ `has_dirty_reclaim()` ਮਾਨਕ ਹੋਣ 'ਤੇ `None` ਨਾਲ ਅਨੰਤ ਅਡਾਲਾ, ਨਹੀਂ ਤਾਂ ਸਭ ਤੋਂ ਦੇਖੀਆਂ ਕੱਟ-ਆਫ਼ ਡੈਡਲਾਈਨ ਅਨੁਸਾਰ ਸੀਮਿਤ ਅਡਾਲਾ। ਲੋਕਲ ਖ਼ਾਲੀ ਕੁਇ ਦੀ ਜਾਂਚ ਸਿਰਫ਼ ਲੰਬਾਈ ਗਿਣਤੀ ਫੋਰਮ ਕਰਦੀ ਹੈ, ਰਿਡੀ ਰਿੰਗ ਛਕੇਂਦੀ ਨਹੀਂ। ਆਪਣੇ ਚਲਾਈ ਫਿਊਚਰ ਦੇ ਅੰਦਰ ਮੁੜ-ਪ੍ਰਵੇਸ਼ ਸਿੱਧਾ ਤਰੱਕੀ ਪੈਦਾ ਕਰੇਗਾ।
- `Clock` ਅਤੇ `LocalSpawn` ਅਦਾ ਕਰਦਾ ਹੈ; ਡਿਸਟ੍ਰਕਸ਼ਰ ਫਿਕਸਡ ਕ੍ਰਮ 'ਤੇ ਸਿਗਨਲ ਬੰਦ ਕਰਦਾ ਹੈ, ਟਾਸਕ ਕੈਂਸਲ ਕਰਦਾ ਹੈ, ਵਰਕਰ ਥ੍ਰੇਡ ਜੋੜਦਾ ਹੈ ਅਤੇ ਡ੍ਰਾਈਵਰ ਛੱਡਦਾ ਹੈ।

`SystemClock` `Instant` ਨੂੰ ਮੂਲ ਬਿੰਦੂ ਵਜੋਂ ਲੈਂਦਾ ਹੈ, ਪੜ੍ਹਾਅ ਮੋਨੋਟੋਨਿਕ ਨੈਨੋਸੈਕੰਡ 'ਤੇ ਹੁੰਦਾ ਹੈ, ਸਿਸਟਮ ਸਲੀਪ ਸਮਾਂ ਬਾਹਰ ਰੱਖਿਆ ਜਾਂਦਾ ਹੈ।

### ਕੋਰ ਕੰਟੈਕਸਟ ਅਤੇ ਟਾਸਕ

`CoreContext` ਰੈਡੀ ਕਿਊ, ਐਕਟਿਵ ਟਾਸਕ ਟੇਬਲ, ਟਾਈਮਰ ਵਹੀਲ, ਕ੍ਰੋਸ-ਕੋਰ ਟਿਕਟ ਇਨਬਾਕਸ ਅਤੇ ਬਲਾਕਿੰਗ ਪੂਲ ਰੱਖਦਾ ਹੈ।

- `new`, `with_now_ns`: ਜ਼ੀਰੋ ਤੋਂ ਜਾਂ ਦਿੱਤੇ ਪੜ੍ਹਾਅ ਨਾਲ ਬਣਾਉਣਾ।
- `enter`: ਗਾਰਡ ਡਿਸਟ੍ਰਕਟ ਹੋਣ ਤੱਕ ਕੰਟੈਕਸਟ ਵਿੱਚ ਆਉਣਾ; `spawn` ਟਾਸਕ ਡੈਰਾਈਵ ਕਰਦਾ ਹੈ।
- `drive_budget`, `drive_until_idle`, `drain_remote`: ਇੱਕ ਕੋ-ਓਪਰੇਟਿਵ ਬਜਟ ਚਲਾਉਣਾ, ਆਈਡਲ ਤੱਕ ਚਲਾਉਣਾ, ਜਾਂ ਸਿਰਫ਼ ਰਿਮੋਟ ਟਿਕਟ ਪ੍ਰੋਸੈਸ ਕਰਨਾ।
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: ਟਾਈਮਲਾਈਨ ਅੱਗੇ ਵਧਾਉਣਾ ਅਤੇ ਪੁੱਛਣਾ।
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`।

`ReadyQueue` ਜ਼ੀਰੋ-ਅਲਾਕੇਸ਼ਨ ਰੈਡੀ ਕਿਊ ਹੈ, ਜੋ `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ਅਤੇ ਲੰਬਾਈ ਪੁੱਛਣ ਦੇਂਦੀ ਹੈ; `drive_budget` `DriveStat { polled, has_more }` ਲੈਾਂਟਰਨਦੀ ਹੈ। ਫਿਕਸਡ ਸ਼ੇਪ ਕੰਸਟੈਂਟ `L1_RING_CAP`, `LIFO_STREAK_MAX` ਅਤੇ `COOP_BUDGET` ਨਾਲ ਦੱਸਿਆ ਜਾਂਦਾ ਹੈ।

`spawn_local` ਅਤੇ `try_spawn_local` ਮੌਜੂਦਾ ਐਂਟਰਡ ਕੰਟੈਕਸਟ ਵਿੱਚ ਟਾਸਕ ਡੈਰਾਈਵ ਕਰਦੇ ਹਨ, `yield_now` ਇੱਕ ਵਾਰ ਯੀਲਡ ਕਰਦਾ ਹੈ ਅਤੇ ਰੀਸ਼ੈਡਿਊਲ FIFO ਟਿੱਪ 'ਤੇ ਸੌਂਪਦਾ ਹੈ। `RawTask` ਅਤੇ `LocalWakeHandle` ਟਾਸਕ-ਲੈਵਲ ਸਕੈਡਿਊਲਿੰਗ, ਕੈਂਸਲੇਸ਼ਨ, ਵੇਕਅਪ ਅਤੇ ਜੁਆਨ ਦੇਂਦੇ ਹਨ; `TaskSched` ਟਾਸਕ ਨਾਲ ਰੱਖਿਆ ਗਿਆ ਸਕੈਡਿਊਲਰ ਕੰਟਰੈਕਟ ਹੈ, `TaskHdr` ਫਿਕਸਡ 56 ਬਾਈਟ ਟਾਸਕ ਹੈਡ ਹੈ, `current_owner_id` ਮੌਜੂਦਾ ਥ੍ਰੇਡ ਦਾ ਮਾਲਕ ਨੰਬਰ ਵਾਪਸ ਕਰਦਾ ਹੈ।

`JoinHandle<T>` `Future<Output = io::Result<T>>` ਅਦਾ ਕਰਦਾ ਹੈ, `is_finished`, `cancel`, `detach` ਅਤੇ `abort` ਦੇਂਦਾ ਹੈ। `JoinResultExt` ਰਿਜ਼ਲਟ 'ਤੇ `exec_error`, `is_cancelled`, `is_panicked` ਅਤੇ `unwrap_or_cancel` ਦੇਂਦਾ ਹੈ, ਤਾਂ ਜੋ ਕੈਂਸਲੇਸ਼ਨ ਅਤੇ ਪੈਨਿਕ ਵੱਖਰੇ ਤੌਰ 'ਤੇ ਹੇੰਧਲ ਕੀਤੇ ਜਾ ਸਕਣ।

### ਟਾਈਮਿੰਗ

`TimerWheel` ਚਾਰ ਪੱਧਰੀ ਬਿਟਮੈਪ ਟਾਈਮਰ ਵਹੀਲ ਹੈ, `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` ਮਾਉਂਟ, ਅਣਮਾਉਂਟ, ਅੱਗੇ ਵਧਾਉਣਾ ਅਤੇ ਪੁੱਛਣਾ ਕਵਰ ਕਰਦੇ ਹਨ; `TOTAL_SLOT`, `WHEEL_SPAN` ਅਤੇ `NS_PER_TICK` ਉਸ ਦੀ ਫਿਕਸਡ ਸਕੇਲਿੰਗ ਦੱਸਦੇ ਹਨ।

`sleep` ਅਤੇ `sleep_until` ਐਮਬੈਡਡ `TimerNode` ਵਾਲਾ `Sleep` ਰਿਟਰਨ ਕਰਦੇ ਹਨ, ਮੈਮੋਰੀ ਅਲਾਕੇਟ ਨਹੀਂ ਕਰਦੇ; `timeout` ਅਤੇ `timeout_at` `Timeout<F>` ਰਿਟਰਨ ਕਰਦੇ ਹਨ, ਟਾਈਮਆਉਟ `Elapsed` ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ; `interval` `Interval` ਰਿਟਰਨ ਕਰਦਾ ਹੈ, `tick` ਪੀਰੀਡ ਨਾਲ ਅੱਗੇ ਵਧਦਾ ਹੈ ਅਤੇ ਬੁਲਡ-ਅੱਪ ਟਿਕ ਸਕਿੱਪ ਕਰਦਾ ਹੈ। `Deadline` `Instant` ਜਾਂ ਨੈਨੋਸੈਕੰਡ ਪੜ੍ਹਾਅ ਆਂਦਾ ਹੈ।

`register_reclaim`, `try_register_reclaim` ਅਤੇ `unregister_reclaim` ਕੰਟੈਕਸਟ ਵਿੱਚ 1 Hz ਰੀਕਲੇਮ ਹੁੱਕ ਮੈਨੇਜ ਕਰਦੇ ਹਨ, ਪੀਰੀਡ `RECLAIM_INTERVAL_NS` ਹੈ; `TimerStat { fired, reclaimed }` ਇੱਕ ਅੱਗੇ-ਵਧਾਈ ਵਿੱਚ ਫਾਇਰਡ ਨੋਡਾਂ ਅਤੇ ਚਲਾਈ ਹੁੱਕਾਂ ਦੀ ਗਿਣਤੀ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ।

### ਬਲਾਕਿੰਗ ਪੂਲ

`BlockingPool` ਪਹਿਲੇ `spawn` 'ਤੇ ਪਹਿਲਾ ਵਰਕਰ ਥ੍ਰੇਡ ਬਣਾਉਂਦਾ ਹੈ, `idle_timeout` ਟੱਕਰ ਤੋਂ ਬਾਅਦ ਥ੍ਰੇਡ ਆਪ ਖਤਮ ਹੋ ਜਾਂਦਾ ਹੈ।

- `new`, `with_wake`: ਲੂਪ ਵੇਕ ਸੋਰ ਨਾਲ ਜਾਂ ਬਿਨਾਂ ਬਣਾਉਣਾ।
- `spawn`: ਕਲੋਜ਼ਰ ਜਮ੍ਹਾਂ ਕਰਨਾ ਅਤੇ `BlockingHandle<R>` ਵਾਪਸ ਕਰਨਾ।
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: ਕਾਊਂਟ ਦੇਖਣਾ ਜਾਂ ਪੂਲ ਬੰਦ ਕਰਨਾ।
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ਡਿਫੌਲਟ ਉੱਪਰੀ ਹੱਦ `DEFAULT_MAX_THREAD`, ਡਿਫੌਲਟ ਆਈਡਲ `DEFAULT_IDLE_TIMEOUT`।
- `BlockingHandle` `Future<Output = io::Result<R>>` ਅਦਾ ਕਰਦਾ ਹੈ, `is_finished`, `cancel` ਅਤੇ `abort` ਦੇਂਦਾ ਹੈ, ਹੈਂਡਲ ਛੁਡਾਉਣਾ ਟਾਸਕ ਕੈਂਸਲ ਕਰ ਦਿੰਦਾ ਹੈ।
- `spawn_blocking` ਅਤੇ `try_spawn_blocking`: ਮੌਜੂਦਾ ਐਂਟਰਡ ਕੰਟੈਕਸਟ ਵਿੱਚ ਕਲੋਜ਼ਰ ਜਮ੍ਹਾਂ ਕਰਨਾ।

### ਕ੍ਰੋਸ-ਕੋਰ ਵੇਕਅਪ ਅਤੇ ਐਰਰ

`WakeDrainQueue` ਮਾਲਕ ਥ੍ਰੇਡ ਪਾਸੇ ਦਾ ਟਿਕਟ ਇਨਬਾਕਸ ਹੈ, `set_remote_wake` ਲੂਪ ਵੇਕ ਸੋਰ ਲਗਾਉਂਦਾ ਹੈ; `WakeReturn` ਰਿਮੋਟ ਥ੍ਰੇਡ ਨੂੰ ਦਿੱਤਾ ਪ੍ਰੋਡਿਊਸਰ ਹੈਂਡਲ ਹੈ; `WakerRef` ਬੋਰੋਡ ਅਤੇ ਕਾਊਂਟ ਬਿਨਾਂ ਵੇਕਰੇ ਹੈ।

ਹਰ ਕੋਰ ਕੰਟੈਕਸਟ ਦਾ ਇਨਬਾਕਸ ਮਾਲਕ ਥ੍ਰੇਡ ਅਤੇ ਕੰਟੈਕਸਟ ਨੰਬਰ ਨਾਲ ਸ਼ੈੱਡ ਰਜਿਸਟਰੀ ਵਿੱਚ ਦਰਜ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਟਾਸਕ ਦੀ ਟਿਕਟ ਵਾਪਸੀ ਹੋਣ 'ਤੇ ਹੀ ਨੰਬਰ ਅਨੁਸਾਰ ਪ੍ਰੋਡਿਊਸਰ ਹੈਂਡਲ ਪ੍ਰਾਪਤ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਇਨਬਾਕਸ ਬੰਦ ਹੋਣ 'ਤੇ ਹੀ ਅਣਦਰਜ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਰੁਕੀਆਂ ਟਿਕਟ ਭੇਜਣ ਵਾਲੇ ਵੱਲੋਂ ਸਥਾਨਕ ਢੰਗ ਨਾਲ ਛੁੱਡੀਆਂ ਜਾਂਦੀਆਂ ਹਨ।

`ExecError` ਟਾਸਕ ਕੈਂਸਲ, ਟਾਸਕ ਪੈਨਿਕ, ਮਿਸ਼ਿੰਗ ਈਜ਼ੈਕਿਊਟਰ ਅਤੇ ਈਜ਼ੈਕਿਊਟਰ ਬੰਦ ਹੋਣ ਵਿੱਚ ਫਰਕ ਕਰਦਾ ਹੈ, ਅਤੇ `std::io::Error` ਵਿੱਚ ਪਰਿਵਰਤਿਤ ਹੋ ਸਕਦਾ ਹੈ।
