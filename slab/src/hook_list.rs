//! Weak hook list with a reusable drain scratch buffer.
//!
//! A loop registers its hooks as [`Weak`] handles, upgrades them into a scratch
//! buffer while running a turn, and prunes the owners that already dropped. The
//! scratch buffer stays between turns, so a steady turn allocates nothing; live
//! hooks remain registered in place and need no re-insertion.

use alloc::{
  rc::{Rc, Weak},
  vec::Vec,
};
use core::mem::take;

use hio_trait::ReclaimHook;

use crate::WeakHookList;

/// Capacity an idle list keeps before releasing its allocations.
pub const IDLE_CAP: usize = 8;

/// Weak hook registry that drains through a reusable strong-handle buffer.
///
/// `T` may be unsized, so one list can hold `Weak<dyn Trait>` hooks. Both the
/// registry and the scratch buffer stay allocated across turns and are released
/// only when the list is empty and grew past [`IDLE_CAP`].
pub struct HookDrainList<T: ?Sized> {
  /// Hooks registered by the owners of one loop.
  hook_li: WeakHookList<T>,
  /// Strong handles of the current drain, kept between turns.
  live_li: Vec<Rc<T>>,
}

impl<T: ?Sized> HookDrainList<T> {
  /// Creates an empty list that allocates nothing.
  #[inline]
  pub const fn new() -> Self {
    Self {
      hook_li: WeakHookList::new(),
      live_li: Vec::new(),
    }
  }

  /// Registers one hook through its strong handle.
  #[inline]
  pub fn register(&mut self, hook: &Rc<T>) {
    self.hook_li.register(Rc::downgrade(hook));
  }

  /// Registers one weak hook directly.
  #[inline]
  pub fn push(&mut self, hook: Weak<T>) {
    self.hook_li.register(hook);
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

  /// Upgrades every live hook into the scratch buffer and prunes dead ones.
  ///
  /// The caller runs the returned hooks after the owning loop borrow ended,
  /// clears the buffer there and only then hands it back with
  /// [`Self::give_back`]. Clearing outside any borrow means dropping the last
  /// `Rc` cannot re-enter a loop that still holds this list borrowed. Live
  /// entries remain registered in place, so a re-entrant registration or the
  /// next turn sees the complete registry without re-inserting handles.
  pub fn take_live(&mut self) -> Vec<Rc<T>> {
    let mut live_li = take(&mut self.live_li);
    self.hook_li.upgrade_into(&mut live_li);
    live_li
  }

  /// Returns a drained buffer to the list.
  ///
  /// The caller must clear the buffer outside any borrow before calling this,
  /// and may then pass the empty one. A callback may have entered the loop and
  /// installed its own scratch buffer, so the larger of the two is kept and a
  /// smaller returned buffer never replaces it.
  pub fn give_back(&mut self, mut live_li: Vec<Rc<T>>) {
    // Defensive no-op on the already-empty buffer the caller hands back.
    live_li.clear();
    if self.live_li.capacity() < live_li.capacity() {
      self.live_li = live_li;
    }
  }

  /// Drops stale hooks and runs `run` on every live hook.
  ///
  /// The hook stays registered while its callback runs, so the next turn sees
  /// it again without re-insertion. The scratch buffer is taken out and put
  /// back, so a steady turn performs no heap allocation. A callback that needs
  /// to re-enter the loop must use [`Self::take_live`] and [`Self::give_back`]
  /// instead, so the list is not borrowed across the callback.
  pub fn drain_with(&mut self, mut run: impl FnMut(&T)) {
    let live_li = self.take_live();
    for hook in &live_li {
      run(hook);
    }
    self.give_back(live_li);
  }

  /// Whether an allocation exceeds `cap`.
  #[inline]
  pub fn has_idle_capacity_with(&self, cap: usize) -> bool {
    self.hook_li.capacity() > cap || self.live_li.capacity() > cap
  }

  /// Whether an allocation exceeds [`IDLE_CAP`].
  #[inline]
  pub fn has_idle_capacity(&self) -> bool {
    self.has_idle_capacity_with(IDLE_CAP)
  }

  /// Drops stale hooks and releases allocations grown past `cap`.
  pub fn reclaim_idle_with(&mut self, cap: usize) {
    self.hook_li.reclaim_idle(cap);
    if self.live_li.is_empty() && self.live_li.capacity() > cap {
      self.live_li = Vec::new();
    }
  }

  /// Drops stale hooks and releases allocations grown past [`IDLE_CAP`].
  pub fn reclaim_idle(&mut self) {
    self.reclaim_idle_with(IDLE_CAP);
  }

  /// Drops every hook, live or stale.
  #[inline]
  pub fn clear(&mut self) {
    self.hook_li.clear();
    self.live_li.clear();
  }
}

impl<T: ReclaimHook + ?Sized> HookDrainList<T> {
  /// Whether any live hook still owns reclaimable memory.
  ///
  /// Stale entries are skipped without pruning, so a clean loop pays one failed
  /// upgrade per registered hook and nothing else.
  #[inline]
  pub fn has_reclaim(&self) -> bool {
    self.hook_li.has_reclaim()
  }
}

impl<T: ?Sized> Default for HookDrainList<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
