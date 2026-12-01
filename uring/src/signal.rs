#![cfg(all(target_os = "linux", feature = "signal"))]

//! Linux signal watches for the `io_uring` driver.
//!
//! The `sigaction` handler, wake-descriptor slots and process-wide registration
//! lock live in [`hio_linux_sys::signal`], so the `io_uring` and `epoll` loops
//! share one disposition per signal. This module only connects that engine to
//! [`UringDriver`].

use std::{cell::RefCell, rc::Rc};

use hio_linux_sys::signal::{LinuxSignal, LinuxSignalState};
use hio_trait::{IoResult, SignalDriver, SignalKind, SignalSet};

use crate::uring::UringDriver;

impl UringDriver {
  /// Clones the signal state owned by this loop.
  fn signal_state(&self) -> Rc<RefCell<LinuxSignalState>> {
    Rc::clone(&self.inner.borrow().signal)
  }
}

impl SignalDriver for UringDriver {
  type Signal = LinuxSignal;

  fn signal_open(&self, set: SignalSet) -> IoResult<Self::Signal> {
    let sig = LinuxSignal::open(&self.signal_state(), set)?;
    // The drain path skips the state borrow when this stays false, so a fresh
    // watch must be visible to it immediately.
    self.inner.borrow_mut().signal_armed = true;
    Ok(sig)
  }

  async fn signal_next(&self, sig: &Self::Signal) -> IoResult<SignalKind> {
    let state = self.signal_state();
    LinuxSignal::next(&state, sig).await
  }

  fn signal_close(&self, sig: Self::Signal) -> IoResult<()> {
    let state = self.signal_state();
    LinuxSignal::close(&state, sig)?;
    let armed = state.borrow().is_armed();
    self.inner.borrow_mut().signal_armed = armed;
    Ok(())
  }
}
