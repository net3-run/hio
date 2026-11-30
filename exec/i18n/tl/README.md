[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

Iisang single-core na scheduling kernel ng hio. Isang OS thread ang nagmamay-ari nang eksklusibo ng isang execution core; ang task, ready queue, timer wheel, at blocking pool ay lahat ay nasa pag-aari ng thread na iyon. Ang hot path ng schedulador ay walang ginagamit na lock, at walang ipinalalabas na atomic instruction.

Tatlong bagay ang ibinibigay nito sa upper layer: paglikha at pagpapagising ng task, pagpapagising ng task ayon sa deadline, at pagbibigay ng blocking call sa off-core thread. Ang completion event ay ipinagbibigay ng driver ng caller, kaya ang iisang kernel ay maaaring tumakbo sa real platform driver at sa pure-memory na deterministic test backend.

## Pangunahing Katangian

- Biased reference counting: Ang 56-byte na task header ay gumagamit ng ordinaryong count sa owner thread; ang cross-core na cloned waker lamang ang gumagamit ng remote count; ang local wake, clone, at release ay lahat ay ordinaryong read/write.
- Hindi hawak ng task ang reference: Ang mga task na nabubuo sa pamamagitan ng core context ay nagre-record lamang ng owner thread at context ID; bawat creation at release ay nakakakulang ng isang reference count; ang inbox ay tumutuklas lamang ng producer handle ayon sa ID kapag bumabalik ang ticket.
- Zero-allocation ready queue: Ang 2 KB na fixed ring ay permanenteng nasa L1 cache, may isang recently-woken slot at isang intrusive overflow linked list na nagmumula sa mga field ng task header; pagkatapos ng peak, bumabalik ang queue sa fixed footprint.
- Constant-time timing: Ang apat na antas na 64-slot bitmap timer wheel ay 4 KB sa kabuuan; ang susunod na deadline ay nakuha sa isang bitmap rotation at trailing-zero count; ang lahat ng empty slot ay isasantabi.
- Idle memory reclamation: Ang 1 Hz reclaim hook ay nag-aadvance kasama ang loop; ang slot table, buffer pool, o driver ay maaaring gamitin ito upang ibalik ang idle na physical memory, nang walang dedicated na timer task.
- Lazy-start blocking pool: Ang unang blocking task lamang ang lumilikha ng worker thread; pagkatapos ng idle timeout, ang thread ay sariling nag-e-exit; ang mga core na hindi gumagamit ng blocking capability ay walang nanaing thread.
- Ordered shutdown: Ang executor ay muna sa sarado ang root wake, susundan ang pag-cancel ng active tasks, pagpapatay ng timer wheel, pag-join ng worker threads, at sa huli ang pag-release ng driver; ang mga late wake ay tutalumpak lamang sa closed signal.

## Estruktura ng mga File

| File                    | Nilalaman                                                                          |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Package-level na overview at pag-export ng public interface.                       |
| `src/task.rs`           | Task header, biased reference counting, state machine, at raw task handle.         |
| `src/waker.rs`          | Dual-path wake table, borrowed waker, at cross-core ticket inbox.                  |
| `src/queue.rs`          | Ready ring, overflow linked list, cooperative budget, at core context.             |
| `src/timer.rs`          | Timer wheel, sleep at timeout primitives, periodic timer, at reclaim hook.         |
| `src/blocking.rs`       | On-demand na paglikha, idle-exit na blocking thread pool.                          |
| `src/exec.rs`           | Executor loop, system clock, at shutdown sequence.                                 |
| `src/join.rs`           | Task join handle at result extension.                                              |
| `src/error.rs`          | Mga sanhi ng task failure.                                                         |
| `examples/exec_loop.rs` | Buong demo: task spawning, yielding, timing, blocking, at cleanup sa pag-shutdown. |

## Paggamit at Interface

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

Ang buong demo ay nasa `examples/exec_loop.rs`, na tumatakbo sa deterministic test backend.

## Interface

### Executor

`Executor<D, C = SystemClock>` ang nagbubundok ng isang core context at isang driver.

- `new`, `with_driver_clock`, `with_clock`: ginagawa sa gamit ng system clock, sariling clock ng driver, o arbitrary clock.
- `driver`, `ctx`, `local_wake`, `enter`: pagkuha ng driver, core context, loop wake handle, o pagpasok sa context.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: task spawning, pag-submit ng blocking closure, at pag-set ng config bago ang paglikha ng pool.
- `register_reclaim`, `unregister_reclaim`: pagdagdag o pag-alis ng 1 Hz reclaim hook.
- `block_on`: Pinagpapaandar ang root future. Bawat gilid, unang linisin ang cross-core ticket, ituloy ang time wheel at reclaim beat, at ipatupad ang isang gilid ng collaborative budget; ang single-core fast path ay agad na pumapasok sa susunod na gilid kung may trabaho pa rin sa local queue, pending ticket, o root wake—naghihintay lamang kung lahat ng tatlo ay walang laman. Kung walang timer at ang `has_dirty_reclaim()` ng driver ay false, ipasok ang `None` para walang hanggang paghintay; kung hindi, may-limit na paghintay base sa pinakamalapit na deadline. Ang pagsusuri ng walang-laman ng local queue ay nagbabasa lamang ng length count, hindi iscan ang ready ring. Ang re-entry sa loob ng sariling inuunang future ay direktang magpapagambala.
- Kinakatawan ang `Clock` at `LocalSpawn`; ang destructor ay sumusunod sa fixed order ng pag-sara ng signal, pag-cancel ng tasks, pag-join ng worker threads, at pag-release ng driver.

`SystemClock` ay gumagamit ng `Instant` bilang origin, at ang readings ay monotonic nanoseconds, na naiwasan ang system sleep time.

### Core Context at Task

`CoreContext` ang nagbabantay ng ready queue, active task table, timer wheel, cross-core ticket inbox, at blocking pool.

- `new`, `with_now_ns`: galing sa zero o sa given na reading.
- `enter`: pumasok sa context hanggang sa ang guard ay mawala; `spawn` ang lumilikha ng task.
- `drive_budget`, `drive_until_idle`, `drain_remote`: i-execute ang isang cooperative budget, tumakbo hanggang idle, o i-process lamang ang remote tickets.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: pag-advance at pag-query ng timeline.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ay zero-allocation ready queue na nagbibigay ng `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear`, at length query; `drive_budget` ay nagbabalik ng `DriveStat { polled, has_more }`. Ang fixed shape ay inilalarawan ng mga constants `L1_RING_CAP`, `LIFO_STREAK_MAX`, at `COOP_BUDGET`.

`spawn_local` at `try_spawn_local` ay naglilipat ng task sa kasalukuyang entered context; `yield_now` ay nag-a-yield ng isang beses at ibinubutas ang rescheduling sa FIFO side. `RawTask` at `LocalWakeHandle` ay nagbibigay ng task-level scheduling, cancellation, wake, at join; `TaskSched` ay task-carried scheduler contract, `TaskHdr` ay fixed 56-byte task header, at `current_owner_id` ay nagbabalik ng owner ID ng current thread.

`JoinHandle<T>` ay nagtatapos ng `Future<Output = io::Result<T>>` na may `is_finished`, `cancel`, `detach`, at `abort`. `JoinResultExt` ay nagbibigay ng `exec_error`, `is_cancelled`, `is_panicked`, at `unwrap_or_cancel` sa result, upang maaaring hiwalain ang pag-cancel at pag-panic.

### Timing

`TimerWheel` ay four-level bitmap timer wheel; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` ay sakop ang mounting, revocation, advancement, at query; `TOTAL_SLOT`, `WHEEL_SPAN`, at `NS_PER_TICK` ay naglalarawan ng fixed scale nito.

`sleep` at `sleep_until` ay nagbabalik ng `Sleep` na may embedded `TimerNode`, walang memory allocation; `timeout` at `timeout_at` ay nagbabalik ng `Timeout<F>`, ang timeout ay nagrereport ng `Elapsed`; `interval` ay nagbabalik ng `Interval`, at `tick` ay nag-a-advance sa periodic at skipping ng backlog na beats. `Deadline` ay tumatanggap ng `Instant` o nanosecond reading.

`register_reclaim`, `try_register_reclaim`, at `unregister_reclaim` ay nagsasanay ng 1 Hz reclaim hook ng current context, ang period ay `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` ay nag-uulat ng bilang ng mga fired nodes at executed hooks sa isang advance.

### Blocking Pool

`BlockingPool` ay sa unang `spawn` lamang ang lumilikha ng unang worker thread; ang mga thread na idle na higit sa `idle_timeout` ay sariling nag-e-exit.

- `new`, `with_wake`: lumilikha nang walang o may loop wake source.
- `spawn`: nag-submit ng closure at nagbabalik ng `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observation ng mga counts o pag-shutdown ng pool.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: default cap ay `DEFAULT_MAX_THREAD`, default idle ay `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` ay nagtatapos ng `Future<Output = io::Result<R>>` na may `is_finished`, `cancel`, at `abort`; ang pag-ihihan ng handle ay pag-cancel ng task.
- `spawn_blocking` at `try_spawn_blocking`: nag-submit ng closure sa kasalukuyang entered context.

### Cross-core Wake at Error

`WakeDrainQueue` ay owner-thread-side na ticket inbox; `set_remote_wake` ay nag-i-install ng loop wake source; `WakeReturn` ay producer handle na ipinapasa sa remote thread; `WakerRef` ay borrowed waker na hindi nag-a-add ng count.

Bawat core context na inbox ay narehistro sa sharded registry gamit ang owner thread at context ID; ang tasks ay tumutuklas ng producer handle lamang kapag bumabalik ang ticket. Ang inbox ay unregistered lamang sa pag-sara; ang mga late tickets ay inirerelase ng sender sa lugar.

`ExecError` ay hihiwalay ang task cancellation, task panic, missing executor, at closed executor, at maaaring i-convert sa `std::io::Error`.
