[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Library for cross-platform process signal monitoring, hot reload, and graceful shutdown in hio.

Different underlying operating systems expose a unified signal contract through `hio_trait::SignalDriver`. On top of this, `hio_signal` abstracts away platform differences, providing persistent multi-signal streams, one-shot async waiting, a unified service control flow `Control`, cross-thread lock-free reload and shutdown flags, and synchronously armed callback listeners.

At the contract level, reload and shutdown are two mutually exclusive signal sets: Unix uses `SIGHUP` for reload, Windows uses the console close event for shutdown. Daemons therefore will not misinterpret a window close as a hot reload, nor a hangup as a shutdown.

Calling `watch_with`, `ShutdownFlag::watch`, or `ReloadFlag::watch` synchronously completes the OS signal handler registration before returning. If a signal arrives immediately after the return, the backend enqueues it into the handle queue, so it will not be lost in the window before the async task's first scheduling.

## Key design points

- Zero platform conditional compilation: the package contains no `#[cfg]`; it is written uniformly against `SignalDriver` and `SignalSet`.
- Continuous waiting without signal loss: `Signal` continuously latches subscribed signals within its lifetime; events arriving between two `recv` calls are returned immediately on the next wait.
- Unified control flow: `Control` receives both reload and shutdown signals in a single `recv` call, resolving them into `ControlEvent` by signal category; when the same signal falls into both sets, it is treated as a reload.
- Cross-thread lock-free polling: `ShutdownFlag` uses a single-byte atomic state to record whether shutdown has occurred and the specific `SignalKind`; `ReloadFlag` uses a monotonically increasing epoch so that multiple threads each maintain a cursor to check for reloads.
- Synchronous arming prevents races: opening the backend listener happens before task spawning; if the current thread is not running the `hio_exec` executor, the handle is released immediately and `SignalError::NoRuntime` is returned.

## File layout

| File                | Content                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Package-level overview and public symbol exports.                                   |
| `src/error.rs`      | `SignalError` error definition and conversion to `io::Error`.                       |
| `src/signal.rs`     | Persistent signal stream `Signal`, one-shot async waiting, and unified control flow `Control`. |
| `src/flag.rs`       | Shutdown flag `ShutdownFlag`, reload epoch `ReloadFlag`, task guard `SignalWatch`, and callback listeners. |
| `examples/watch.rs` | Demo running unified control flow, reload epoch polling, and shutdown flags on a simulated backend. |

## Usage and interfaces

```rust
//! Run a unified service control flow on a deterministic simulated backend: dispatch reload and shutdown events with a single [`Control`] handle,
//! track reload epochs across threads with [`ReloadFlag`], and record shutdown signals with [`ShutdownFlag`].

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Timeout limit for the polling thread waiting on reload signals.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Both flags are shared atomic state; worker threads can poll reload epochs with independent cursors while the executor continues to hold
  // the listening handles; read the initial epoch before spawning threads to avoid missing the first reload when threads start late.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // A single control handle processes both signal types: on reload, continue running; on shutdown, exit.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signal registration is completed synchronously before the first await; signals arriving immediately after the return are queued by the backend and will not be lost.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Inject signals one by one and drive the executor between injections, ensuring each delivery is observed individually.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

The demo runs on a deterministic simulated backend, producing output like `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` is the epoch observed by the polling thread; waiting longer will reveal the second reload, so it may be `Some(1)` or `Some(2)`.

## Interfaces

### Persistent signal streams

`Signal<D>` provides `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv`, and `close`.

- `open` strictly validates that the set is non-empty and all signals are supported by the current backend, otherwise returning `SignalError::EmptySet` or `SignalError::Unsupported` respectively.
- `open_supported` computes the intersection of the requested set with backend capabilities, returning `SignalError::Unsupported` when the intersection is empty; `shutdown` maps to `SignalSet::TERM`, `shutdown_all` maps to `SignalSet::SHUTDOWN`, and `reload` maps to `SignalSet::RELOAD`.

### One-shot async waiting

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all`, and `reload` arm the handle during a single `await` and release it upon return or cancellation. `wait_any` strictly validates the input set; the other convenience functions automatically filter down to the subset supported by the current platform.

### Unified service control flow

`Control<D>` merges a reload set and a shutdown set into the same listening handle.

- `open` uses the default combination: `SignalSet::SHUTDOWN` for shutdown, `SignalSet::RELOAD` for reload.
- `with_set` accepts two custom sets; an empty union returns `SignalError::EmptySet`, and if the backend supports none of them it returns `SignalError::Unsupported`.
- `set` returns the signal set actually armed.
- `recv` waits for the next event, returning `ControlEvent::Reload` or `ControlEvent::Shutdown(SignalKind)`. When the sets overlap, that signal is treated as `Reload`; therefore, custom sets should remain disjoint, otherwise shutdown signals will be downgraded to reload.
- Only one `recv` should be in flight per handle at a time; the driver contract registers only one waker per handle.
- `close` releases the listening handle.

### Cross-thread shutdown and reload flags

`ShutdownFlag` provides `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, and the executor-bound `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` is a monotonically increasing epoch counter, providing `new`, `epoch`, `trigger`, `changed`, `watch`, and `watch_set`. `changed(&mut seen)` updates the cursor and returns `true` when the epoch advances; multiple threads each holding a cursor can independently observe the same reload event, and multiple reloads arriving between two polls are coalesced into a single observation, but the epoch value is never lost.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with`, and `watch_control_with` return `SignalWatch`. `watch_control_with` callbacks on `ControlEvent`, equivalent to synchronously opening `Control` and then forwarding events one by one. Upon destruction, `SignalWatch` detaches the task and keeps the listener active; you can also call `cancel`, `abort`, or `is_finished` to proactively disarm and query state.

### Errors

`SignalError` distinguishes four states: `Io` transparently forwards underlying system errors, `EmptySet` indicates an empty signal set, `Unsupported` indicates the backend does not support the requested signal, and `NoRuntime` indicates the current thread has not entered the `hio_exec` execution context; it also implements `From<SignalError> for io::Error`.
