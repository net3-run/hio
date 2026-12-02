//! Weak hook registry shared by pools and loops.
//!
//! A long-lived owner registers a [`Weak`] handle instead of a strong one, so
//! the hook never extends the life of the object it names. The list upgrades a
//! hook only while running a turn and prunes the ones whose owner already
//! dropped, which keeps the registry allocation bounded by the number of live
//! hooks rather than by the number ever registered.

use alloc::{
  rc::{Rc, Weak},
  vec::Vec,
};

use hio_trait::ReclaimHook;

/// Registry of `Weak<T>` hooks with dead-entry pruning.
///
/// `T` may be unsized, so one list can hold `Weak<dyn Trait>` hooks. The list
/// is `no_std` + `alloc` compatible and stays single-core via `alloc::rc`.
pub struct WeakHookList<T: ?Sized> {
  /// Hooks registered by the owners of one loop.
  hook_li: Vec<Weak<T>>,
}

impl<T: ?Sized> WeakHookList<T> {
  /// Creates an empty registry that allocates nothing.
  #[inline]
  pub const fn new() -> Self {
    Self {
      hook_li: Vec::new(),
    }
  }

  /// Registers one weak hook.
  #[inline]
  pub fn register(&mut self, hook: Weak<T>) {
    self.hook_li.push(hook);
  }

  /// Whether no hook is registered, live or stale.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.hook_li.is_empty()
  }

  /// Number of registered hooks, including stale ones.
  #[inline]
  pub fn len(&self) -> usize {
    self.hook_li.len()
  }

  /// Allocated hook slots retained by the registry.
  #[inline]
  pub fn capacity(&self) -> usize {
    self.hook_li.capacity()
  }

  /// Drops every stale hook and returns how many live hooks remain.
  pub fn prune(&mut self) -> usize {
    self.hook_li.retain(|hook| hook.strong_count() != 0);
    self.hook_li.len()
  }

  /// Upgrades every live hook into `out` while keeping live entries registered.
  ///
  /// Dead hooks are pruned in place during the same pass, so live owners stay
  /// registered across turns without `Weak` re-insertion or scratch allocation.
  pub fn upgrade_into(&mut self, out: &mut Vec<Rc<T>>) {
    out.clear();
    self.hook_li.retain(|hook| match hook.upgrade() {
      Some(live) => {
        out.push(live);
        true
      }
      None => false,
    });
  }

  /// Upgrades every live hook into a fresh list while keeping live entries registered.
  ///
  /// Useful when the caller only upgrades occasionally (such as idle reclaim)
  /// and runs the upgraded hooks after dropping the registry borrow.
  pub fn upgrade_all(&mut self) -> Vec<Rc<T>> {
    // Lazy growth: every hook may already be dead, so the count is only an
    // upper bound and a zero-capacity start avoids a wasted allocation.
    let mut live_li = Vec::new();
    self.upgrade_into(&mut live_li);
    live_li
  }

  /// Upgrades every live hook and drops the stale ones.
  ///
  /// The caller runs the returned strong handles after releasing any borrow it
  /// held while taking them, so a callback may re-enter the owner.
  pub fn drain(&mut self) -> Vec<Rc<T>> {
    // Lazy growth: every hook may already be dead, so the count is only an
    // upper bound and a zero-capacity start avoids a wasted allocation.
    let mut live_li = Vec::new();
    for hook in self.hook_li.drain(..) {
      if let Some(live) = hook.upgrade() {
        live_li.push(live);
      }
    }
    live_li
  }

  /// Drops stale hooks and releases the registry allocation past `cap` idle entries.
  pub fn reclaim_idle(&mut self, cap: usize) {
    self.hook_li.retain(|hook| hook.strong_count() != 0);
    if self.hook_li.is_empty() && self.hook_li.capacity() > cap {
      self.hook_li = Vec::new();
    }
  }

  /// Drops every hook, live or stale.
  #[inline]
  pub fn clear(&mut self) {
    self.hook_li.clear();
  }
}

impl<T: ReclaimHook + ?Sized> WeakHookList<T> {
  /// Whether any live hook still owns reclaimable memory.
  ///
  /// Stale entries are skipped without pruning, so the common clean state costs
  /// one failed upgrade per registered hook and nothing else.
  pub fn has_reclaim(&self) -> bool {
    self
      .hook_li
      .iter()
      .any(|hook| hook.upgrade().is_some_and(|live| live.has_reclaim()))
  }
}

impl<T: ?Sized> Default for WeakHookList<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
