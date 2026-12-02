//! Cancellation guard and event-slot machinery shared by the mock watch waits.

use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  io,
  rc::{Rc, Weak},
  task::Waker,
};

use hio_slab::{GenSlab, ReadyKey, WakerSlot};
use hio_trait::IoError;

use crate::{
  driver::{MockDriver, MockInner},
  error::err,
};

/// Message reported when the driver behind a handle is gone.
const TXT_DRIVER_GONE: &str = "mock driver was dropped";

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

/// Queue and parked waker of one simulated event watch.
pub(crate) struct EventSlot<T> {
  /// Events routed to this watch and not drained yet.
  pub(crate) queue: VecDeque<T>,
  /// Task parked in the matching `*_watch_next`.
  pub(crate) waker: WakerSlot,
}

impl<T> EventSlot<T> {
  /// Creates an empty slot.
  pub(crate) fn new() -> Self {
    Self {
      queue: VecDeque::new(),
      waker: WakerSlot::new(),
    }
  }

  /// Opens one empty slot in `slab`.
  pub(crate) fn insert(slab: &mut GenSlab<Self>) -> ReadyKey {
    slab.insert(Self::new())
  }

  /// Releases one slot and hands back its parked waker.
  ///
  /// The caller wakes the waker after the borrow ends: closing the watch must
  /// release the task parked in the matching wait, or it would hang forever.
  pub(crate) fn remove(slab: &mut GenSlab<Self>, key: ReadyKey) -> Option<Waker> {
    slab.remove(key).and_then(|slot| slot.waker.take())
  }

  /// Appends one event and hands back the waker it displaced.
  pub(crate) fn push(&mut self, ev: T) -> Option<Waker> {
    self.queue.push_back(ev);
    self.waker.take()
  }
}

/// One generation-tagged mock watch handle over an [`EventSlot`].
pub(crate) struct WatchHandle {
  /// Slot key, so a reused index never aliases an old watch.
  pub(crate) key: ReadyKey,
  /// Idempotent close flag.
  closed: Cell<bool>,
  /// Loop this handle belongs to, or empty once it was dropped.
  inner: Weak<RefCell<MockInner>>,
  /// Detaches the key from the table that owns it.
  remove: fn(&mut MockInner, ReadyKey) -> Option<Waker>,
}

impl WatchHandle {
  /// Wraps `key` in a handle that detaches itself through `remove`.
  pub(crate) fn new(
    key: ReadyKey,
    inner: &Rc<RefCell<MockInner>>,
    remove: fn(&mut MockInner, ReadyKey) -> Option<Waker>,
  ) -> Self {
    Self {
      key,
      closed: Cell::new(false),
      inner: Rc::downgrade(inner),
      remove,
    }
  }

  /// Detaches the slot, waking a task parked in the matching wait.
  pub(crate) fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let waker = if let Some(inner_rc) = self.inner.upgrade() {
      if let Ok(mut inner) = inner_rc.try_borrow_mut() {
        self.closed.set(true);
        (self.remove)(&mut inner, self.key)
      } else {
        None
      }
    } else {
      self.closed.set(true);
      None
    };
    // Closing the watch must wake the task parked in the matching wait: a real
    // backend reports HUP when the watch descriptor closes, so dropping the
    // waker would park the waiter forever. The state borrow already ended
    // above, so waking cannot re-enter the borrowed state.
    if let Some(waker) = waker {
      waker.wake();
    }
  }

  /// Reports why this handle cannot be polled on `driver`, if it cannot.
  pub(crate) fn check_open(
    &self,
    driver: &MockDriver,
    closed_msg: &'static str,
    foreign_msg: &'static str,
  ) -> Result<(), IoError> {
    if self.closed.get() {
      return Err(err(io::ErrorKind::NotConnected, closed_msg));
    }
    let Some(owner) = self.inner.upgrade() else {
      return Err(err(io::ErrorKind::NotConnected, TXT_DRIVER_GONE));
    };
    if !Rc::ptr_eq(&owner, driver.inner()) {
      return Err(err(io::ErrorKind::InvalidInput, foreign_msg));
    }
    Ok(())
  }
}

impl Drop for WatchHandle {
  fn drop(&mut self) {
    self.close_inner();
  }
}
