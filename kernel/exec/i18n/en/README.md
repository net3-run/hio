# hio_exec

hio's single-core scheduling kernel. One OS thread owns an execution core exclusively; tasks, the ready queue, the timer wheel, and the blocking pool all belong to that thread. The scheduling hot path takes no locks and issues no atomic instructions.

It exposes three things to the upper layers: create and wake tasks, wake tasks by deadline, and hand blocking calls off to off-core threads. Completion events are fed in by the caller's driver, so the same kernel can run on a real platform driver or on a pure in-memory deterministic test backend.

## Performance Benchmark

${ ./bench.md }

## Core Features

- Biased reference counting: the 56-byte task header uses a plain counter on the owner thread; only cross-core cloned wakers take the remote count. Local wake, clone, and release are all ordinary reads and writes.
- Paged task slots: five size classes from 128 to 2048 bytes are carved out of 16 KiB pages on 16-byte alignment. Each core caches free blocks; the spawn and completion hot paths issue no atomic instructions, and addresses remain stable for the lifetime of a task. When all blocks in a page are returned, the page is handed directly back to the global allocator. A size class unused for one consecutive 1 Hz tick also flushes its cached blocks back to the page, so idle cores do not pin memory indefinitely. Futures whose alignment requirement exceeds 16 bytes fall back to standalone heap allocation.
- Zero-atomic root wakeup: the `block_on` root future's waker stores its reference count and wakeup bit in plain (non-atomic) memory owned by the owner thread; local wake, clone, and drop all issue no atomic instructions. Only when the waker is cloned onto another thread is it promoted to a strong reference that notifies the loop via an atomic field. Cross-core wakeups are dispatched through a lock-free hook slot—no lock is taken per wakeup. On shutdown, in-flight cross-core signals are drained first; remaining local references are then converted to a strong-ref count, and any late waker is reclaimed by the last thread to drop it.
- Single-entry loop: the executor enters context exactly once per round. Wake tickets, time advancement, and task driving all share that single entered state. A round with no timers lazily samples the reclaim clock on a 64-round tick; idle or purely local loops no longer call the clock every round.
- Remote-wakeup-driven adaptive spinning: the park budget is reset to `SHORT_SPIN_CNT` only when a ticket genuinely crosses cores back or the root future observes a remote wakeup. Each spin halves the budget if no work arrives. A purely single-core I/O loop therefore spins zero times before entering the kernel wait, yet still catches the very next wakeup when a remote producer bursts.
- Tasks carry no references: a task spawned through the core context records only the context ID, inbox pointer, and generation—saving one ref-count increment on creation and one on drop. Cross-core tickets land directly in that inbox instead of scanning a global registry. Inboxes are reused by generation; expired tickets bounce back to the sender, so a late waker cannot write into a new context.
- Zero-allocation ready queue: a 2 KB fixed ring that stays resident in L1 cache, plus a most-recently-woken slot and an intrusive overflow list that reuses task-header fields. After a burst subsides, the queue returns to its fixed footprint.
- Constant-time scheduling: The four-level, 64-slot bitmap time wheel occupies 4 KB in total. The next deadline is determined in one pass via bitmap rotation and trailing-zero counting, skipping all empty slots. A standalone `TimerSlot` is also provided, supporting in-place reload and cancellation. `with_tick_ns` can change the tick interval to 250 µs or 500 µs; the four-level, 64-slot layout and 4 KB footprint remain unchanged, while the total duration representable by a full rotation shrinks as the tick interval shrinks. Sub-tick deadlines take a precise nanosecond fast path: when not yet due, the linked list is left untouched; across level cascades, the entire expired linked list is redistributed in bulk, with FIFO order preserved within the same slot. Batch cancellation performs a single recalculation only after removing the current minimum, avoiding per-element rescans.
- Lazy wall clock and post-wake hooks: `now_ns` / `now_ms` read the monotonic clock cached by the executor each round; `wall_clock_us` / `wall_clock_ms` use lazy calibration to avoid high-frequency `clock_gettime` system calls. `register_wake_hook` allows connection pools or state machines to register low-overhead callbacks on a per-generation basis to fire after returning from kernel wakeups.
- Weighted group scheduling: the auxiliary scheduling group picks the best candidate by minimum scaled virtual runtime. Quota conversion now uses a precomputed fixed-point reciprocal — one multiply-add and one right shift suffices for accounting, with no integer division. Each poll is charged by wall-clock delta, a single charge capped by one collaborative slice; time the core thread is preempted by the OS is not attributed to the preempted group. True blocking inside poll likewise records only one slice, since it already monopolizes the entire core — a blocking task should have been handed to the blocking pool. Cores that have never used the auxiliary group skip the idle reset entirely.
- Idle memory reclamation: a 1 Hz reclaim hook advances with the loop, letting slab tables, buffer pools, or drivers return idle physical memory without a dedicated timer task. Hooks reside in a generation-stamped dense slot table; unregistration and liveness checks are both O(1). The tick snapshot reuses a single buffer, so no allocation occurs during steady-state operation. Free size classes in the task slot table also hang off this tick, and the next reclaim time is factored into the park ceiling only when cached blocks actually exist.
- Lazy-start blocking pool: worker threads are created only on the first blocking task and self-terminate after an idle timeout, so cores that never use blocking leave no residual threads. Results are returned through a lock-free single-value channel; the waiting side polls without taking a lock, and both cancellation and pool shutdown are surfaced as explicit errors.
- Ordered shutdown: the executor first closes the root waker, then cancels active tasks, clears the timer wheel, joins worker threads, and finally releases the driver. Late wakes only hit the already-closed signal.
- `no_std` + `alloc` dual-track: the default `std` feature provides the system clock, the blocking thread pool, and std-lib error conversion. With default features disabled, the scheduling kernel, timer wheel, and ticket inbox still compile fully. Local state is then carried by a unified slot interface; bare-metal platforms can register a "current core ID + per-core slot pointer" callback via `register_bare_tls_hook`, falling back to core 0's built-in static slot when no callback is registered.

## File Layout

- `src/lib.rs`: Package-level overview and public API re-exports.
- `src/task/`: Task header, biased reference counting, state machine, and raw task handles.
- `src/slab.rs`: Per-core size-class task slot caches, 16 KiB paged chunks, and page-level reclamation.
- `src/tls.rs`: Unified per-core state slots, host thread-locals, and bare-metal slot callbacks.
- `src/cold_mutex.rs`: Cold-path mutual exclusion: host `Mutex` or bare-metal single-byte spinlock.
- `src/portable.rs`: Panic convergence, reference-count overflow termination, and yield fallback.
- `src/waker.rs`: Dual-path wakeup tables, borrowed wakers, and cross-core ticket inboxes.
- `src/queue/`: Ready rings, overflow lists, cooperative budgets, and core contexts.
- `src/timer/`: Timer wheels, sleep and timeout primitives, periodic timers, and reclamation hooks.
- `src/blocking.rs`: On-demand blocking thread pools with idle shutdown (`std` only).
- `src/exec/`: Executor loop, system clock, and shutdown ordering.
- `src/join.rs`: Task join handles and result extensions.
- `src/comb.rs`: Zero-allocation `join`, `try_join`, `select`, and `Either`.
- `src/error.rs`: Task failure causes.
- `examples/exec_loop.rs`: Full walkthrough: task spawning, yielding, timers, blocking, and cleanup on shutdown.

## Usage and API

```rust
//! Drive an `Executor` on a deterministic mock backend: spawn tasks,
//! cooperatively yield, await sleep / interval / timeout, offload a
//! blocking closure, mount a 1 Hz reclaim hook, and demonstrate that
//! background tasks are cancelled when the executor is dropped.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts reclaim ticks received.
struct TickHook {
  /// Number of ticks received.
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

/// Demo-collected value.
struct Summary {
  /// Output of a spawned task, read via `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Number of reclaim ticks received while the root future was sleeping.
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
    // The spawned task yields three times before producing its value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry points to the context this thread entered.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // The blocking closure runs off-core and reports back via the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB timer wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep exceeds the deadline, so the race times out first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports cancellation instead of a return value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // After the mock clock crosses one interval, the 1 Hz hook fires.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // The background task parks here; dropping the executor cancels it.
    // The probe is captured by the future, so a task that is never polled still drops it.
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

See `examples/exec_loop.rs` for a complete demo, run on the deterministic test backend.

## API

### Executor

`Executor<D, C = SystemClock>` is the `std` alias for `ExecutorWithClock<D, C>`, binding one core context to one driver. Bare metal has no system clock, so `Executor<D, C>` must specify the clock type explicitly. A single generic struct serves both builds; the loop and shutdown sequence are written once.

- `new`, `with_driver_clock`, `with_clock`: construct with the system clock, the driver's own clock, or an arbitrary clock respectively; `new` is available only under `std`.
- `driver`, `ctx`, `local_wake`, `enter`: retrieve the driver, core context, and loop waker handle, or enter the context.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: spawn a task, submit a blocking closure, and configure the pool before it is created; the latter two exist only under `std`.
- `set_poll_budget`, `poll_budget`: install or read the poll budget. `PollBudget` splits into a cooperative-task budget and a user-space busy-poll budget; `from_mode` maps `PollMode::BusyPoll` to a spin window of at most 50 µs, while other wait strategies keep the interrupt budget.
- `register_reclaim`, `unregister_reclaim`: add or remove a 1 Hz reclaim hook.
- `block_on`: drive the root future. Each round first drains cross-core tickets, advances the timer wheel and reclaim tick, then executes one cooperative budget; the single-core fast path goes straight to the next round while the local queue, pending tickets, or the root wakeup still has work, and only blocks when all three are empty. With no timers and the driver's `has_dirty_reclaim()` returning false, `None` is passed for an unbounded block; otherwise a bounded wait is used based on the nearest deadline. The local empty-queue check reads only the length counter, without scanning the ready ring. A round where the timer wheel has no deadlines, no reclaim hooks, and the driver is not clean skips the clock read; the reading stays at the last advanced position. Relatively-deadlined and periodic ticks mounted afterwards first refresh that reading via the clock, then resolve to absolute time. Re-entering within one's own driven future returns an error immediately.
- Implements `Clock` and `LocalSpawn`; the destructor closes the signal, cancels tasks, joins worker threads, and releases the driver in a fixed order.

`SystemClock` is anchored to `Instant`; readings are monotonic nanoseconds excluding system sleep time, and it is available only under `std`. On bare metal the caller supplies its own `Clock` via `with_clock`.

### Core Context and Tasks

`CoreContext` holds the ready queue, active task table, timer wheel, cross-core ticket inbox, and blocking pool.

- `new`, `with_now_ns`: create from zero or from a given reading.
- `enter`: enter the context until the guard is dropped; `spawn`: spawn a task.
- `drive_budget`, `drive_until_idle`, `drain_remote`: execute one cooperative budget, run until idle, or process only remote tickets.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: advance and query the time line. `next_deadline_ns` reads a cache that is refreshed on every mount, unmount, and advance; the query itself does not borrow the timer wheel.
- `next_slab_reclaim_ns`: The next 1 Hz tick for task-slot idle reclamation, returned only when cached blocks exist; returns `None` if the reading has reached `u64::MAX` and one more tick would overflow.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `has_active`, `has_queued`, `wake_sink`, `shutdown_active`; `set_clock_anchor`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool` are available only under `std`.

The ready queue is driven by `CoreContext::drive_budget` and `has_queued`; `ReadyQueue`, `push_fifo`, `push_lifo`, `pop`, and `clear` are crate-internal layout details. `drive_budget` returns `DriveStat { polled, has_more }`. `COOP_BUDGET` is the public cooperative budget; the ring capacity, LIFO consecutive-pull limit, and fixed shape are crate-internal layout constants, not named externally.

`spawn_local` and `try_spawn_local` spawn tasks into the currently entered context; `yield_now` yields once and hands reordering to the FIFO end. `RawTask` provides task-level scheduling, cancellation, wakeup, and linking; `TaskSched` is the scheduler contract carried by a task, `TaskHdr` is a fixed 56-byte task header, and `current_owner_id` returns the current thread's owner ID.

The join task that awaits `JoinHandle<T>` is enqueued on the FIFO end rather than the most-recently-woken slot: sibling tasks that just completed usually finish within the same round, so running the joiner first would only block it again. `JoinHandle<T>` implements `Future<Output = ExecResult<T>>`; under `std` that alias is `io::Result<T>`, while on bare metal it is the allocation-free `hio_trait::IoResult<T>`. `is_finished`, `cancel`, `detach`, and `abort` are provided. `JoinResultExt` adds `exec_error`, `is_cancelled`, `is_panicked`, and `unwrap_or_cancel` on the result, allowing cancellation and panics to be distinguished.

### Timers

`TimerWheel` is a four-level bitmap timer wheel; `new`, `with_tick_ns`, `arm`, `disarm`, `advance_into`, `clear`, and `next_deadline_ns` cover mounting, cancellation, advancement, and querying. `SLOT_CNT` and `WHEEL_SPAN` are crate-internal layout constants. `NS_PER_TICK` is the public default tick interval, and `NS_PER_TICK_NZ` is its `NonZeroU64` form used by the tick constructor; `tick_ns` and `span_ns` report the running tick interval and the maximum representable duration. `WHEEL_SPAN` is always counted in ticks (2²⁴ ticks), so `span_ns = WHEEL_SPAN × tick_ns`: at the default 1 ms tick the span is roughly 4.7 hours, at 250 µs roughly 70 minutes, and at 125 µs roughly 35 minutes.

`sleep` and `sleep_until` return a `Sleep` with an embedded `TimerNode`, allocating no memory; the node is initialized in place on the first poll. A `Timeout` whose inner future is already ready and is never polled writes only the deadline description, never constructs the node, and `node` returns `None` before its first poll. `timeout` and `timeout_at` return `Timeout<F>`, reporting `Elapsed` on expiry. `interval` returns an `Interval`; `tick` advances by period and skips accumulated ticks. `Deadline` accepts `Instant` (`std` only) or a nanosecond reading.

`register_reclaim`, `try_register_reclaim`, and `unregister_reclaim` manage the 1 Hz reclaim hooks that run inside an entered context, with a period of `RECLAIM_INTERVAL_NS`. `TimerStat { fired, reclaimed }` reports the number of nodes triggered and hooks executed during a single advance. Registration is placed in the context entered at the time of the call, or in a context named `Executor`/`CoreContext`. The returned `ReclaimId` records the owning context and a generation-tagged slot key, and is `!Send`: unregistration checks only the owner, independent of which context is currently entered; after the owner is destroyed it returns `false`.

`WeakReclaim<T>` downgrades `Rc<T>` to a weak reference and registers it. The reclaim beat does not extend the owner's lifetime: each beat attempts exactly one upgrade, and once the owner has been dropped it becomes a no-op; both `is_alive` and `has_reclaim` return `false`, and the idle loop parks indefinitely on this signal. `new` wraps the owner, and `is_alive` checks aliveness directly.

Once the clock has advanced to `u64::MAX`, no next tick exists: reclaim-deadline queries return `None`, triggers are handled as having no deadline, the loop will not spin on zero timeout, and the hook will not re-execute on every round.

### Blocking Pool

The blocking pool is entirely under the `std` feature. `BlockingPool` creates its first worker thread only on the first `spawn`; threads idle longer than `idle_timeout` self-terminate.

- `new(cfg)`, `with_wake(cfg, wake)`: create the pool from the given config; the latter additionally carries a loop wake source.
- `spawn`: submit a closure and return a `BlockingHandle<R>`.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: observe counts or shut the pool down.
- `BlockingCfg { max_thread, idle_timeout, stack_size, worker_init }`: the default cap is `DEFAULT_MAX_THREAD`, the default idle timeout is `DEFAULT_IDLE_TIMEOUT`. `worker_init` is a hook that runs once per worker thread before its first task; it defaults to a no-op, and the platform can use it to set efficiency-core affinity or background QoS.
- `BlockingHandle` implements `Future<Output = io::Result<R>>`, providing `is_finished`, `cancel`, and `abort`; dropping the handle cancels the task.
- `spawn_blocking` and `try_spawn_blocking`: submit a closure to the currently entered context.

### Cross-core Waking and Errors

`WakeDrainQueue` is the ticket inbox on the owner-thread side; `set_remote_wake` installs the loop wake source. `WakeReturn` is the producer handle handed to the remote thread.

Cross-core tickets land directly on the task record's inbox pointer—no registry lookup, no locking; inboxes are recycled by generation, and tickets with a mismatched generation are bounced back to the sender as-is, so a stale waker never writes into a fresh context; when a context is destroyed, its inbox returns to the process-local reuse pool rather than being deregistered.

`ExecError` distinguishes task cancellation, task panic, missing executor, and closed executor. Under `std` it converts to `std::io::Error`; on bare metal to `hio_trait::IoError`, with the specific cause encoded in the raw system-code field, so `JoinResultExt` can still distinguish cancellation from panic. `TaskWakeRef` remains an 8-byte zero-atomic handle and `TaskHdr` remains 56 bytes; both are pinned by compile-time `assert_size!`.

## Performance Evaluation Details

${ ./bench/detail.md }
