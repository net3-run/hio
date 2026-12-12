//! Segmented MPSC inbox for external producers.
//!
//! Callers hold an arbitrary `T`, so [`MpscInbox`] stores the values directly in
//! a [`MpscSeg`]: the queue allocates nothing until the first push, then reuses
//! 64-slot blocks and two spare blocks, so steady-state traffic performs no heap
//! allocation per message.
//!
//! The inbox is intentionally not `Sync`: only the owning core thread may pop,
//! while any producer thread holds a [`MpscPush`] handle that only exposes push.

use core::{
  cell::Cell,
  marker::PhantomData,
  sync::atomic::{AtomicUsize, Ordering},
};

use hio_queue::{Backoff, CachePad, MpscSeg, RawQueue};

/// Consumer backoff rounds tolerated while a producer is still publishing.
///
/// A producer bumps `pending_cnt` before it pushes the value, so a preempted
/// producer can leave the counter above zero with an empty queue. The consumer
/// spins only briefly and then defers to the next drain, which the still
/// nonzero pending count keeps scheduled, instead of stalling the owner core.
const POP_SPIN_CNT: u32 = 32;

/// Safe MPSC inbox that owns every queued `T` until it is popped or dropped.
///
/// Producers push through [`MpscPush`] handles; the owning core drains the inbox.
/// The pending counter is bumped before the value is published, so a sleep-edge
/// recheck that observes `has_pending() == true` never misses an in-flight push.
pub struct MpscInbox<T> {
  mpsc: MpscSeg<T>,
  pending_cnt: CachePad<AtomicUsize>,
  /// `Cell<T>` keeps the inbox `!Sync` (single consumer) and `Send` only for `T: Send`.
  single_cons: PhantomData<Cell<T>>,
}

impl<T> MpscInbox<T> {
  /// Builds an empty inbox.
  #[inline]
  pub fn new() -> Self {
    Self {
      mpsc: MpscSeg::new(),
      pending_cnt: CachePad::new(AtomicUsize::new(0)),
      single_cons: PhantomData,
    }
  }

  /// Creates a producer handle that may be sent to any thread.
  #[inline]
  pub fn producer(&self) -> MpscPush<'_, T> {
    MpscPush { inbox: self }
  }

  /// Pushes one value into the segmented queue.
  ///
  /// The uncontended case is one lock-free exchange, and a new 64-slot block
  /// allocates only when the tail crosses a block boundary.
  #[inline]
  pub fn push(&self, val: T) {
    // Publish the pending flag before the value so a consumer that checks the
    // queue between the two sees work to recheck instead of parking forever.
    self.pending_cnt.fetch_add(1, Ordering::Release);
    self.mpsc.push(val);
  }

  /// Pops one value, or `None` when nothing is available right now.
  ///
  /// A failed pop with a nonzero pending count means a producer claimed its
  /// slot but has not published it yet. The consumer backs off for a bounded
  /// number of rounds and then returns `None` while leaving the count raised,
  /// so a producer preempted between its counter bump and its push can never
  /// stall the owner core in an unbounded spin.
  #[inline]
  pub fn try_pop(&self) -> Option<T> {
    // The uncontended path pays no backoff state at all. The decrement stays
    // `Release`: the popped value was already acquired by the queue's own pop,
    // and the only counter reader (`has_pending`) pairs with the producer's
    // `Release` bump, so the `Acquire` half of an `AcqRel` would read nothing new.
    if let Some(val) = self.pop_ready() {
      return Some(val);
    }
    if !self.has_pending() {
      return None;
    }
    let mut backoff = Backoff::new();
    for _ in 1..POP_SPIN_CNT {
      backoff.snooze();
      if let Some(val) = self.pop_ready() {
        return Some(val);
      }
      if !self.has_pending() {
        return None;
      }
    }
    None
  }

  /// Pops one published value and pairs the pending-count decrement with it.
  ///
  /// The decrement is `Release` because the queue's own pop already acquired
  /// the value and the counter has a single reader.
  #[inline]
  fn pop_ready(&self) -> Option<T> {
    // SAFETY: the inbox is single-consumer.
    let val = unsafe { self.mpsc.try_pop() }?;
    self.pending_cnt.fetch_sub(1, Ordering::Release);
    Some(val)
  }

  /// Pops up to `limit` values, passing each to `on_val`, and returns the count.
  ///
  /// Stops early when the inbox empties, leaving the remaining values queued.
  pub fn drain_batch(&self, limit: usize, mut on_val: impl FnMut(T)) -> usize {
    let mut cnt = 0;
    while cnt < limit {
      let Some(val) = self.try_pop() else {
        break;
      };
      on_val(val);
      cnt += 1;
    }
    cnt
  }

  /// Reports whether at least one value is queued or still being published.
  #[inline]
  pub fn has_pending(&self) -> bool {
    self.pending_cnt.load(Ordering::Acquire) > 0
  }

  /// Releases the cached spare blocks and returns how many were freed.
  #[inline]
  pub fn trim_spare(&self) -> usize {
    self.mpsc.trim_spare()
  }
}

impl<T> Default for MpscInbox<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<T> Drop for MpscInbox<T> {
  fn drop(&mut self) {
    // No producer handle can outlive the inbox, so this drain sees a stable queue.
    self.drain_batch(usize::MAX, drop);
  }
}

/// Producer half of an [`MpscInbox`], usable from any thread.
///
/// The handle borrows the inbox, so it cannot outlive it, and it exposes only the
/// lock-free push path.
pub struct MpscPush<'a, T> {
  inbox: &'a MpscInbox<T>,
}

impl<T> Clone for MpscPush<'_, T> {
  #[inline]
  fn clone(&self) -> Self {
    *self
  }
}

impl<T> Copy for MpscPush<'_, T> {}

// SAFETY: the handle exposes only `push`, whose atomic hand-off and pending bump
// are valid from any thread, and the borrowed inbox outlives the handle.
unsafe impl<T: Send> Send for MpscPush<'_, T> {}

impl<T> MpscPush<'_, T> {
  /// Pushes one value into the borrowed inbox.
  #[inline]
  pub fn push(&self, val: T) {
    self.inbox.push(val);
  }
}
