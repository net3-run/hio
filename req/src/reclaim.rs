//! Weak target and registry handle shared by executor reclaim hooks.

use core::cell::Cell;
use std::rc::{Rc, Weak};

use hio_exec::{ReclaimId, unregister_reclaim};

/// Weak target of a reclaim hook plus the handle of its registry entry.
///
/// The executor stores a strong reference to every hook, so a hook that kept its
/// target strongly would keep it alive forever. The slot upgrades weakly on
/// every tick and, once the target is gone, removes the hook from the registry
/// that is running the tick, so a long-lived executor does not accumulate dead
/// hooks.
pub(crate) struct WeakReclaim<T> {
  /// Target swept by the hook, when it is still alive.
  target: Weak<T>,
  /// Handle of the registered hook; taken by the copy that removes itself.
  id: Cell<Option<ReclaimId>>,
}

impl<T> WeakReclaim<T> {
  /// Wraps `target` in an unregistered slot.
  #[inline]
  pub(crate) fn new(target: Weak<T>) -> Self {
    Self {
      target,
      id: Cell::new(None),
    }
  }

  /// Builds a fresh slot pointing at the same target.
  ///
  /// The handle lives on the copy itself, so the registering caller keeps the
  /// only `Rc` until the registry stores it.
  #[inline]
  pub(crate) fn copy(&self) -> Self {
    Self::new(Weak::clone(&self.target))
  }

  /// Upgrades the target, unregistering the hook when it is gone.
  ///
  /// The handle is taken before `unregister_reclaim` runs, so a tick that finds
  /// the target gone removes the hook exactly once.
  #[inline]
  pub(crate) fn acquire(&self) -> Option<Rc<T>> {
    match self.target.upgrade() {
      Some(target) => Some(target),
      None => {
        self.unregister();
        None
      }
    }
  }

  /// Keeps the handle of the registry entry this slot was installed as.
  #[inline]
  pub(crate) fn set_id(&self, id: ReclaimId) {
    self.id.set(Some(id));
  }

  /// Removes the registration named by the handle, once.
  pub(crate) fn unregister(&self) {
    if let Some(id) = self.id.take() {
      unregister_reclaim(id);
    }
  }
}
