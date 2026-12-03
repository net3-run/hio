//! One-shot Ctrl+C interception for hio runtimes.
//!
//! [`CtrlC::watch`] arms the process handler on the current runtime and records
//! delivery in a shareable latch, so a render loop that cannot await anything
//! can poll [`CtrlC::hit`] between frames. Intercepting the signal keeps the
//! process alive long enough to restore the terminal and print a summary
//! instead of dying mid-frame.
//!
//! ```no_run
//! use hio_ctrl_c::CtrlC;
//!
//! # #[hio::main]
//! # async fn demo() {
//! let sig = CtrlC::new();
//! assert!(sig.watch());
//! // ... polled from the same core between frames
//! if sig.hit() {
//!   // restore the terminal, print the summary, then exit(130)
//! }
//! # }
//! ```
//!
//! Every watched kind stays armed for the runtime's lifetime: the detached
//! signal task owns the backend watch. The latch itself is
//! [`hio::signal::ShutdownFlag`], so a clone costs one reference count and a
//! poll costs one acquire load without a lock or a second channel.
//!
//! Handlers are installed only when [`CtrlC::watch`] or [`watch_with`] runs,
//! never on load; a library that merely holds the latch has no process-wide
//! side effect.

#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

use hio::{rt::try_current_driver, signal};
#[cfg(not(any(unix, windows)))]
compile_error!("hio_ctrl_c supports only Unix and Windows targets");

use hio::signal::{ShutdownFlag, SignalSet};

/// Shareable interrupt latch; cheap to clone and safe to poll from another
/// core.
#[derive(Clone, Default)]
pub struct CtrlC(ShutdownFlag);

impl CtrlC {
  /// Creates an idle latch.
  #[inline]
  pub fn new() -> Self {
    Self::default()
  }

  /// Borrows the underlying lock-free latch for cross-core shutdown polling.
  #[inline]
  pub fn flag(&self) -> ShutdownFlag {
    self.0.clone()
  }

  /// Arms the process Ctrl+C handler on the current hio runtime.
  ///
  /// Repeated calls each arm an independent watcher. Returns `false` when no
  /// hio runtime is current; the OS default (immediate termination) then still
  /// applies.
  #[must_use = "the handler is not armed when the returned flag is false"]
  pub fn watch(&self) -> bool {
    arm(&self.0, SignalSet::INTERRUPT)
  }

  /// Arms Ctrl+C (`SIGINT`) and Unix `SIGTERM` shutdown listeners on the
  /// current hio runtime.
  ///
  /// On Windows only Ctrl+C is armed.
  #[must_use = "the handler is not armed when the returned flag is false"]
  pub fn watch_shutdown(&self) -> bool {
    arm(&self.0, SignalSet::TERM)
  }

  /// Whether a signal or a manual request already set the latch.
  #[inline]
  pub fn hit(&self) -> bool {
    self.0.hit()
  }

  /// Marks the latch manually.
  ///
  /// Useful for tests, custom key bindings, or forwarding another shutdown
  /// source. The first cause wins, so a signal that already arrived keeps the
  /// kind it recorded.
  #[inline]
  pub fn set(&self) {
    self.0.set();
  }
}

/// Arms `set` on the current hio runtime and records delivery in `flag`.
fn arm(flag: &ShutdownFlag, set: SignalSet) -> bool {
  let Some(driver) = try_current_driver() else {
    return false;
  };
  // Dropping the returned handle detaches the watch task, so the listener stays
  // armed for the runtime's whole life.
  flag.watch(driver, set).is_ok()
}

/// Arms the process Ctrl+C handler and runs `on_signal` once on delivery.
///
/// The watcher task belongs to the current hio runtime, so this must run inside
/// one. Returns `false` when no runtime is current.
#[must_use = "the handler is not armed when the returned flag is false"]
pub fn watch_with<F>(on_signal: F) -> bool
where
  F: FnOnce() + 'static,
{
  arm_once(SignalSet::INTERRUPT, on_signal)
}

/// Arms Ctrl+C (`SIGINT`) and Unix `SIGTERM` shutdown listeners and runs
/// `on_signal` once on delivery.
///
/// On Windows only Ctrl+C is armed.
#[must_use = "the handler is not armed when the returned flag is false"]
pub fn watch_shutdown_with<F>(on_signal: F) -> bool
where
  F: FnOnce() + 'static,
{
  arm_once(SignalSet::TERM, on_signal)
}

/// Arms `set` on the current runtime and calls `on_signal` for the first
/// delivery only.
fn arm_once<F>(set: SignalSet, on_signal: F) -> bool
where
  F: FnOnce() + 'static,
{
  let Some(driver) = try_current_driver() else {
    return false;
  };
  let mut once = Some(on_signal);
  signal::watch_with(driver, set, move |_| {
    if let Some(f) = once.take() {
      f();
    }
  })
  .is_ok()
}
