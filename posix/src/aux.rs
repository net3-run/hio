//! Auxiliary drain hooks shared by the readiness loops.
//!
//! A pool owned by a loop registers a weak hook instead of arming a timer:
//! the loop drains every hook before it sleeps and again after it wakes, so an
//! item pushed on the loop thread never waits for a timeout, and an item pushed
//! from another thread rides the wake-up that arrives anyway.

use std::{
  mem,
  rc::{Rc, Weak},
  task::Waker,
};

use hio_slab::WeakHookList;
pub use hio_trait::AuxDrain;

/// Weak registry of auxiliary drains owned by one loop.
///
/// The hooks are upgraded and the dead ones pruned into a scratch buffer, so a
/// callback runs after the loop borrow ended and may enter the loop again. The
/// scratch buffer is reused between turns instead of allocating per turn, and
/// live hooks stay registered inside [`WeakHookList`] without re-insertion.
pub struct AuxList {
  /// Hooks registered by the pools of the loop.
  hook_li: WeakHookList<dyn AuxDrain>,
  /// Upgraded hooks of the current drain, kept between turns.
  live_li: Vec<Rc<dyn AuxDrain>>,
}

impl AuxList {
  /// Empty registry with an unallocated scratch buffer.
  #[inline]
  pub const fn new() -> Self {
    Self {
      hook_li: WeakHookList::new(),
      live_li: Vec::new(),
    }
  }

  /// Adds one weak hook.
  #[inline]
  pub fn register(&mut self, hook: Weak<dyn AuxDrain>) {
    self.hook_li.register(hook);
  }

  /// Whether no hook was ever registered.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.hook_li.is_empty()
  }

  /// Whether a buffer of the registry grew past `cap` while idle.
  #[inline]
  pub fn has_idle_capacity(&self, cap: usize) -> bool {
    self.hook_li.capacity() > cap || self.live_li.capacity() > cap
  }

  /// Drops dead hooks and releases allocations grown past `cap`.
  pub fn reclaim_idle(&mut self, cap: usize) {
    self.hook_li.reclaim_idle(cap);
    if self.live_li.is_empty() && self.live_li.capacity() > cap {
      self.live_li = Vec::new();
    }
  }

  /// Upgrades every live hook into the scratch buffer and prunes dead ones.
  ///
  /// The caller runs the returned hooks after the loop borrow ended, then hands
  /// the buffer back with [`Self::give_back`]. Live entries remain registered
  /// in place so a re-entrant registration or subsequent turn sees the complete
  /// registry without re-inserting handles.
  pub fn take_live(&mut self) -> Vec<Rc<dyn AuxDrain>> {
    let mut live_li = mem::take(&mut self.live_li);
    self.hook_li.upgrade_into(&mut live_li);
    live_li
  }

  /// Returns the drained buffer to an empty slot of the registry.
  ///
  /// A callback may have entered the loop and installed its own buffer, so the
  /// returned one only lands when the slot is empty.
  pub fn give_back(&mut self, mut live_li: Vec<Rc<dyn AuxDrain>>) {
    live_li.clear();
    if self.live_li.is_empty() {
      self.live_li = live_li;
    }
  }
}

impl Default for AuxList {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Wakes every task collected by one loop turn.
///
/// Wakers run after the loop borrow ends, so a woken task may enter the loop
/// again; the emptied list keeps its allocation for the next turn.
pub fn wake_li(waker_li: &mut Vec<Waker>) {
  for waker in waker_li.drain(..) {
    waker.wake();
  }
}
