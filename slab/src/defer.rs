//! Thread-local deferred work queue.
//!
//! A handle may drop while its owning loop is borrowed, so the release cannot
//! run immediately. The handle queues the work on the thread-local queue
//! instead, and the loop drains every entry of its owner on the next turn. The
//! queue is single-core state built from a [`RefCell`], so a push and a drain
//! cost no atomic instruction.
//!
//! A drain takes the whole queue out before running any callback, so a callback
//! may push again without touching a borrowed queue. The [`Cell`] mirrors the
//! queue length, which lets a clean turn check for pending work with one flag
//! read instead of borrowing the vector.

use alloc::{
  rc::{Rc, Weak},
  vec::Vec,
};
use core::{
  cell::{Cell, RefCell},
  mem::take,
};

/// Owner handle a deferred entry names.
///
/// A [`Weak`] owner is pruned once its strong count reaches zero, so a queue
/// entry never keeps an owner alive and a loop that already stopped is skipped.
pub trait DeferOwner {
  /// Whether the named owner is still alive.
  fn is_alive(&self) -> bool;

  /// Whether both handles name the same owner.
  fn same_owner(&self, other: &Self) -> bool;
}

impl<T: ?Sized> DeferOwner for Weak<T> {
  #[inline]
  fn is_alive(&self) -> bool {
    self.strong_count() != 0
  }

  #[inline]
  fn same_owner(&self, other: &Self) -> bool {
    self.ptr_eq(other)
  }
}

impl<T: ?Sized> DeferOwner for Rc<T> {
  #[inline]
  fn is_alive(&self) -> bool {
    true
  }

  #[inline]
  fn same_owner(&self, other: &Self) -> bool {
    Rc::ptr_eq(self, other)
  }
}

impl DeferOwner for () {
  #[inline]
  fn is_alive(&self) -> bool {
    true
  }

  #[inline]
  fn same_owner(&self, _other: &Self) -> bool {
    true
  }
}

/// Deferred work queued for an owner and drained on a later loop turn.
///
/// The value is `!Sync` because it owns single-core state, and its [`new`] is
/// `const`, so it initializes a `thread_local!` slot without a lazy allocation.
pub struct DeferQueue<O, T> {
  /// Entries in push order, each naming the owner that must drain it.
  queue: RefCell<Vec<(O, T)>>,
  /// Cheap mirror of `queue.is_empty()` readable without borrowing.
  non_empty: Cell<bool>,
}

impl<O, T> DeferQueue<O, T> {
  /// Creates an empty queue that allocates nothing.
  #[inline]
  pub const fn new() -> Self {
    Self {
      queue: RefCell::new(Vec::new()),
      non_empty: Cell::new(false),
    }
  }

  /// Queues one item for `owner`.
  #[inline]
  pub fn push(&self, owner: O, item: T) {
    self.non_empty.set(true);
    self.queue.borrow_mut().push((owner, item));
  }

  /// Whether the queue currently holds an entry, live or stale.
  #[inline]
  pub fn is_empty(&self) -> bool {
    !self.non_empty.get()
  }

  /// Queued entry count.
  #[inline]
  pub fn len(&self) -> usize {
    self.queue.borrow().len()
  }

  /// Drops every entry of `owner` and keeps the entries of other owners.
  ///
  /// A loop calls this while shutting down: its own queued work can no longer
  /// reach a turn, while an entry of another loop on the same thread stays
  /// queued for that loop.
  pub fn retain_other(&self, owner: &O)
  where
    O: DeferOwner,
  {
    self.retain(|entry_owner| !entry_owner.same_owner(owner));
  }

  /// Drops the entries whose owner is already gone.
  pub fn prune_dead(&self)
  where
    O: DeferOwner,
  {
    self.retain(DeferOwner::is_alive);
  }

  /// Keeps the entries whose owner passes `keep`.
  ///
  /// Drops happen outside the queue borrow, so the destructor of a removed item
  /// may push again. Entries pushed by such a destructor are appended after the
  /// surviving ones and stay queued for the next drain.
  fn retain(&self, mut keep: impl FnMut(&O) -> bool) {
    if !self.non_empty.get() {
      return;
    }
    let mut scratch = take(&mut *self.queue.borrow_mut());
    self.non_empty.set(false);
    scratch.retain(|(owner, _)| keep(owner));
    let mut queue = self.queue.borrow_mut();
    if queue.is_empty() {
      *queue = scratch;
    } else {
      // A removed item pushed during its drop; the older survivors stay before
      // the entries that destructor queued.
      scratch.append(&mut queue);
      *queue = scratch;
    }
    let empty = queue.is_empty();
    drop(queue);
    self.non_empty.set(!empty);
  }

  /// Drains every queued entry, skipping the owners that are already gone.
  ///
  /// The queue is taken out before the first callback runs, so a callback may
  /// call [`Self::push`] again; that entry stays queued for the next drain.
  /// The vector allocation is retained when no callback queued new work.
  pub fn drain_with(&self, mut run: impl FnMut(&O, T))
  where
    O: DeferOwner,
  {
    if !self.non_empty.get() {
      return;
    }
    let mut scratch = take(&mut *self.queue.borrow_mut());
    self.non_empty.set(false);
    // Dropping a stale entry runs its destructor outside the queue borrow.
    for (owner, item) in scratch.drain(..) {
      if owner.is_alive() {
        run(&owner, item);
      }
    }
    let mut queue = self.queue.borrow_mut();
    if queue.is_empty() {
      *queue = scratch;
    }
    let empty = queue.is_empty();
    drop(queue);
    self.non_empty.set(!empty);
  }

  /// Takes every queued entry, live or stale, without running a callback.
  ///
  /// A thread-local teardown uses this to inspect entries whose owner already
  /// dropped, which [`Self::drain_with`] skips. The queue is emptied before the
  /// caller drops anything, so a destructor may push again.
  pub fn take_all(&self) -> Vec<(O, T)> {
    if !self.non_empty.get() {
      return Vec::new();
    }
    let out = take(&mut *self.queue.borrow_mut());
    self.non_empty.set(false);
    out
  }

  /// Drops every queued entry after its destructors ran outside the borrow.
  pub fn clear(&self) {
    if !self.non_empty.get() {
      return;
    }
    let mut scratch = take(&mut *self.queue.borrow_mut());
    self.non_empty.set(false);
    scratch.clear();
    let mut queue = self.queue.borrow_mut();
    if queue.is_empty() {
      *queue = scratch;
    }
    let empty = queue.is_empty();
    drop(queue);
    self.non_empty.set(!empty);
  }
}

impl<O, T> Default for DeferQueue<O, T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
