//! Unit tests of the Linux signal engine.

use std::os::fd::{AsRawFd, OwnedFd, RawFd};

use super::*;
use crate::eventfd::new_event_fd;

/// Builds one loop state backed by a fresh event descriptor.
fn loop_state() -> (Rc<RefCell<LinuxSignalState>>, OwnedFd) {
  let fd = new_event_fd().expect("eventfd");
  let state = LinuxSignalState::new(fd.as_raw_fd());
  (state, fd)
}

/// Reads one eventfd counter without blocking; `None` means the counter is
/// still zero and the descriptor was not raised.
fn read_counter(fd: RawFd) -> Option<u64> {
  let mut value = 0u64;
  // SAFETY: `fd` is a live non-blocking event descriptor and `value` is its
  // exact 8-byte read size.
  let n = unsafe { libc::read(fd, (&raw mut value).cast(), WAKE_BYTE_CNT) };
  (n as usize == WAKE_BYTE_CNT).then_some(value)
}

#[test]
fn open_after_shutdown_is_rejected_without_leaking() {
  let (state, _fd) = loop_state();
  let mut waker_li = Vec::new();
  state.borrow_mut().shutdown(&mut waker_li);
  let err = LinuxSignal::open(&state, SignalSet::INTERRUPT)
    .err()
    .expect("a shut loop must refuse a new handle");
  assert!(
    err.is_closed(),
    "a shut loop reports the shared closed-handle value"
  );
  // The refused open must leave neither a handler registration nor a wake
  // slot behind, or `release` would skip them for the rest of the process.
  assert!(
    WAKE_FD_SLOT
      .iter()
      .all(|slot| slot.load(Ordering::SeqCst) == WAKE_FD_FREE)
  );
  assert!(reg_lock().ref_cnt.iter().all(|&cnt| cnt == 0));
  assert_eq!(WAKE_FD_HIGH.load(Ordering::SeqCst), 0);
}

#[test]
fn a_signal_only_wakes_the_loop_that_watches_it() {
  let (state_a, fd_a) = loop_state();
  let (state_b, fd_b) = loop_state();
  let _handle_a = LinuxSignal::open(&state_a, SignalKind::User1.as_set()).expect("open A");
  let _handle_b = LinuxSignal::open(&state_b, SignalKind::User2.as_set()).expect("open B");
  // SAFETY: `raise` targets only this process and has no pointer arguments.
  assert_eq!(unsafe { libc::raise(libc::SIGUSR1) }, 0);
  assert!(
    read_counter(fd_a.as_raw_fd()).is_some(),
    "loop A must be raised"
  );
  assert!(
    read_counter(fd_b.as_raw_fd()).is_none(),
    "loop B does not watch SIGUSR1 and must stay quiet"
  );
  let mut waker_li = Vec::new();
  state_a.borrow_mut().shutdown(&mut waker_li);
  state_b.borrow_mut().shutdown(&mut waker_li);
}
