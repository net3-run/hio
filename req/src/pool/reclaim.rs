//! Reclaim hook that sweeps one pool on the executor tick.

use core::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use hio_exec::{Executor, ReclaimId, try_register_reclaim, unregister_reclaim};
use hio_trait::{Clock, IoDriver, ReclaimHook};

use super::inner::PoolInner;
use crate::error::Result;

/// Reclaim hook that closes the parked connections of one pool.
///
/// The executor registry stores a strong `Rc` of every hook, so a hook holding
/// a strong pool reference would keep the pool alive forever. The weak reference
/// lets the pool leave once the last user handle is released, and the first tick
/// that finds it gone removes the hook itself from the executor that is running
/// the tick, so a long-lived executor does not accumulate dead hooks. The
/// self-removal needs the handle installed by [`Self::register_current`] or
/// [`Self::register_on`]; a hook registered directly on an executor stays until
/// that executor drops.
pub struct PoolReclaim<T> {
  /// Pool to sweep, when it is still alive.
  pool: Weak<RefCell<PoolInner<T>>>,
  /// Handle of the registered copy, taken by that copy when the pool dies.
  id: Cell<Option<ReclaimId>>,
}

impl<T> PoolReclaim<T> {
  /// Builds an unregistered hook for `pool`.
  pub(super) fn new(pool: Weak<RefCell<PoolInner<T>>>) -> Self {
    Self {
      pool,
      id: Cell::new(None),
    }
  }

  /// Builds the copy that is handed to the executor registry.
  ///
  /// The handle slot lives on that copy itself, so it needs no shared cell: the
  /// registering caller keeps the only `Rc` until the registry stores it.
  fn hook(&self) -> Rc<Self> {
    Rc::new(Self {
      pool: Weak::clone(&self.pool),
      id: Cell::new(None),
    })
  }

  /// Registers a copy of this hook on the executor whose context is entered.
  ///
  /// Returns [`crate::ReqError::Exec`] with
  /// [`hio_exec::ExecError::NoExecutor`] when no context is entered.
  pub fn register_current(&self) -> Result<ReclaimId>
  where
    T: 'static,
  {
    let hook = self.hook();
    let id = try_register_reclaim(Rc::clone(&hook) as Rc<dyn ReclaimHook>)?;
    hook.id.set(Some(id));
    Ok(id)
  }

  /// Registers a copy of this hook on `exec` and returns its handle.
  pub fn register_on<D: IoDriver, C: Clock>(&self, exec: &Executor<D, C>) -> ReclaimId
  where
    T: 'static,
  {
    let hook = self.hook();
    let id = exec.register_reclaim(Rc::clone(&hook) as Rc<dyn ReclaimHook>);
    hook.id.set(Some(id));
    id
  }
}

impl<T: 'static> ReclaimHook for PoolReclaim<T> {
  fn on_reclaim(&self, now_ns: u64) {
    let Some(pool) = self.pool.upgrade() else {
      // The pool is gone, so this hook is dead weight. The free function
      // resolves the context that is running this tick, which is the executor
      // the hook was registered on, so the removal cannot touch a sibling
      // registry on another context.
      if let Some(id) = self.id.take() {
        unregister_reclaim(id);
      }
      return;
    };
    let evicted_li = {
      let mut inner = pool.borrow_mut();
      inner.evict_expired(now_ns)
    };
    drop(evicted_li);
  }
}
