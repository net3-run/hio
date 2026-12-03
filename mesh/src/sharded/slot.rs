//! Per-worker registry of the typed `!Send` shard services.

use core::{any::Any, cell::RefCell};
use std::rc::Rc;

/// Per-worker lookup table mapping `sharded_id` to its thread-local `!Send` service.
type ShardSlotLi = RefCell<Vec<(u64, Rc<dyn Any>)>>;

thread_local! {
  /// Per-worker lookup table mapping `sharded_id` to its thread-local `!Send`
  /// service `Rc<dyn Any>`. Entries are always removed before thread exit.
  static SHARD_SLOT_LI: ShardSlotLi = const { RefCell::new(Vec::new()) };
}

/// Inserts `(id, svc)` on worker start and removes it on drop before executor exit.
pub(super) struct ShardSlotGuard {
  id: u64,
}

impl ShardSlotGuard {
  pub(super) fn enter(id: u64, svc: Rc<dyn Any>) -> Self {
    SHARD_SLOT_LI.with(|li| li.borrow_mut().push((id, svc)));
    Self { id }
  }
}

impl Drop for ShardSlotGuard {
  fn drop(&mut self) {
    let _ = SHARD_SLOT_LI.try_with(|li| {
      if let Ok(mut li) = li.try_borrow_mut() {
        li.retain(|(k, _)| *k != self.id);
      }
    });
  }
}

/// Resolves the typed `!Send` service registered on the current worker thread.
pub(super) fn current_shard_service<T: 'static>(id: u64) -> Option<Rc<T>> {
  SHARD_SLOT_LI
    .try_with(|li| {
      li.try_borrow()
        .ok()?
        .iter()
        .find(|(k, _)| *k == id)
        .and_then(|(_, any)| Rc::clone(any).downcast::<T>().ok())
    })
    .ok()
    .flatten()
}
