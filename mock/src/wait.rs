//! Cancellation guard shared by the mock watch waits.

use std::task::Waker;

use hio_slab::WakerSlot;

/// Runs one cleanup action when a wait future is dropped before completing.
///
/// Every mock watch wait registers a clone of its waker in a [`WakerSlot`] so the
/// cleanup can tell whether the shared slot still targets it. The guard owns no
/// driver borrow itself; the closure it runs takes a short-lived `try_borrow_mut`
/// and returns any displaced waker, which then drops outside the borrow.
pub(crate) struct WaitGuard<F: FnOnce()> {
  /// Cleanup still owed, or `None` after the wait completed.
  cleanup: Option<F>,
}

impl<F: FnOnce()> WaitGuard<F> {
  /// Arms the guard around one wait registration.
  pub(crate) fn new(cleanup: F) -> Self {
    Self {
      cleanup: Some(cleanup),
    }
  }

  /// Keeps the registration because the wait already delivered its result.
  pub(crate) fn disarm(&mut self) {
    self.cleanup = None;
  }
}

impl<F: FnOnce()> Drop for WaitGuard<F> {
  fn drop(&mut self) {
    if let Some(cleanup) = self.cleanup.take() {
      cleanup();
    }
  }
}

/// Clears `slot` when it still targets `own`, reporting whether it is now empty.
///
/// A waker registered by another waiter stays in place, so a cancelled future
/// never steals the wake of a live one. The displaced waker is handed back for
/// the caller to drop outside any driver borrow.
pub(crate) fn clear_own(slot: &WakerSlot, own: &Waker) -> (Option<Waker>, bool) {
  match slot.take() {
    Some(cur) if cur.will_wake(own) => (Some(cur), true),
    Some(cur) => {
      let _ = slot.replace(Some(cur));
      (None, false)
    }
    None => (None, true),
  }
}
