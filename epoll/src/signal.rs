#![cfg(all(target_os = "linux", feature = "signal"))]

//! Linux signal watches for the `epoll` driver.
//!
//! The `sigaction` handler, wake-descriptor slots and process-wide registration
//! lock live in [`hio_linux_sys::signal`], so the `io_uring` and `epoll` loops
//! share one disposition per signal. This module only connects that engine to
//! [`EpollDriver`], whose turns latch deliveries around every `epoll_wait`.

use std::{cell::RefCell, rc::Rc};

use hio_linux_sys::signal::{LinuxSignal, LinuxSignalState};
use hio_trait::{IoResult, SignalDriver, SignalKind, SignalSet};

use crate::epoll::EpollDriver;

impl EpollDriver {
  /// Clones the signal state owned by this loop.
  fn signal_state(&self) -> Rc<RefCell<LinuxSignalState>> {
    Rc::clone(&self.signal)
  }
}

impl SignalDriver for EpollDriver {
  type Signal = LinuxSignal;

  fn signal_open(&self, set: SignalSet) -> IoResult<Self::Signal> {
    let sig = LinuxSignal::open(&self.signal_state(), set)?;
    // The turn skips the state borrow while this stays false, so a fresh watch
    // must be visible to it immediately.
    self.signal_armed.set(true);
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
    self.signal_armed.set(armed);
    Ok(())
  }
}
