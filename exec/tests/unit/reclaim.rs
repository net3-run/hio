//! Reclaim hook registration, clearing and weak-owner behavior.

use alloc::rc::Rc;
use core::cell::Cell;

use super::*;

/// Hook that registers a sibling the first time its destructor runs.
struct RegisterOnDrop {
  /// List the destructor re-enters.
  list: *const ReclaimHookList,
  /// Guards against a destructor that fires more than once.
  fired: Cell<bool>,
}

impl ReclaimHook for RegisterOnDrop {
  fn on_reclaim(&self, _now_ns: u64) {}
}

impl Drop for RegisterOnDrop {
  fn drop(&mut self) {
    if self.fired.replace(true) {
      return;
    }
    // SAFETY: `clear` owns the list for the whole call and drops this hook
    // synchronously inside it, so the pointer stays valid.
    let list = unsafe { &*self.list };
    list.register(Rc::new(NoopHook), 0);
  }
}

/// Hook that does nothing; stands in for a reentrantly registered sibling.
struct NoopHook;

impl ReclaimHook for NoopHook {
  fn on_reclaim(&self, _now_ns: u64) {}
}

/// A hook destructor that re-enters `register` must not survive `clear`.
#[test]
fn clear_drops_hooks_registered_during_drop() {
  let list = ReclaimHookList::new(0);
  list.register(
    Rc::new(RegisterOnDrop {
      list: &raw const list,
      fired: Cell::new(false),
    }),
    0,
  );
  assert!(!list.is_empty());
  list.clear();
  assert!(
    list.is_empty(),
    "a hook registered during Drop is swept by the same clear"
  );
}
