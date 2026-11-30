//! Zero-allocation Vyukov intrusive MPSC queue under strict Tree Borrows provenance.

use alloc::boxed::Box;
use core::{
  cell::Cell,
  ptr::{self, NonNull},
  sync::atomic::{AtomicPtr, Ordering},
};

use crate::{backoff::Backoff, pad::CachePad};

/// Intrusive link node embedded inside externally owned items queued in [`IntrusiveMpsc`].
#[repr(C)]
pub struct MpscNode {
  next: AtomicPtr<Self>,
}

impl MpscNode {
  /// Constructs an unlinked intrusive node.
  #[inline]
  pub const fn new() -> Self {
    Self {
      next: AtomicPtr::new(ptr::null_mut()),
    }
  }
}

impl Default for MpscNode {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Result of one [`IntrusiveMpsc::try_pop`] attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PopRes {
  /// Dequeued one item node pointer (next pointer cleared).
  Item(NonNull<MpscNode>),
  /// Queue observed empty at this instant.
  Empty,
  /// A concurrent producer swapped `tail` but has not yet published `prev.next`.
  Busy,
}

/// Lock-free zero-allocation Vyukov intrusive MPSC queue.
pub struct IntrusiveMpsc {
  stub: NonNull<MpscNode>,
  tail: CachePad<AtomicPtr<MpscNode>>,
  head: CachePad<Cell<NonNull<MpscNode>>>,
}

// SAFETY: only node pointers (`AtomicPtr`) cross threads cleanly while consumer stays single-owner.
unsafe impl Send for IntrusiveMpsc {}
// SAFETY: `tail` uses lock-free `swap(AcqRel)` across producers; single consumer uses `try_pop`.
unsafe impl Sync for IntrusiveMpsc {}

impl IntrusiveMpsc {
  /// Allocates a fresh intrusive queue backed by a fixed heap-pinned stub node.
  pub fn new() -> Self {
    let stub = Box::into_raw(Box::new(MpscNode::new()));
    // SAFETY: `Box::into_raw` never yields null.
    let stub_nn = unsafe { NonNull::new_unchecked(stub) };
    Self {
      stub: stub_nn,
      tail: CachePad::new(AtomicPtr::new(stub)),
      head: CachePad::new(Cell::new(stub_nn)),
    }
  }

  /// Pushes caller-owned `node` using a single lock-free `swap(AcqRel)` with zero CAS loop.
  ///
  /// # Safety
  ///
  /// `node` must point to a valid, exclusively owned [`MpscNode`] that is not currently
  /// linked in any queue and stays valid at that address until popped from this queue.
  #[inline]
  pub unsafe fn push(&self, node: NonNull<MpscNode>) {
    // SAFETY: `node` is exclusively owned upon push until popped by consumer.
    unsafe {
      (*node.as_ptr())
        .next
        .store(ptr::null_mut(), Ordering::Relaxed)
    };
    let prev = self.tail.swap(node.as_ptr(), Ordering::AcqRel);
    // SAFETY: `prev` points either to `stub` or a live node in the chain awaiting link.
    unsafe { (*prev).next.store(node.as_ptr(), Ordering::Release) };
  }

  /// Attempts to pop one queued [`MpscNode`] on the single consumer side.
  ///
  /// # Safety
  ///
  /// Caller must uphold the single-consumer invariant (never called concurrently with
  /// another `try_pop` or `drain_batch` on the same queue).
  pub unsafe fn try_pop(&self) -> PopRes {
    let mut head = self.head.get();
    // SAFETY: `head` points to `stub` or a live unpopped node in the chain.
    let mut next = unsafe { (*head.as_ptr()).next.load(Ordering::Acquire) };

    if ptr::eq(head.as_ptr(), self.stub.as_ptr()) {
      let Some(next_nn) = NonNull::new(next) else {
        let tail = self.tail.load(Ordering::Acquire);
        return if ptr::eq(head.as_ptr(), tail) {
          PopRes::Empty
        } else {
          PopRes::Busy
        };
      };
      self.head.set(next_nn);
      head = next_nn;
      // SAFETY: `head` (`next_nn`) is a live pushed node in the chain.
      next = unsafe { (*head.as_ptr()).next.load(Ordering::Acquire) };
    }

    if let Some(next_nn) = NonNull::new(next) {
      self.head.set(next_nn);
      // SAFETY: `head` is detached from the list and cleared before returning.
      unsafe {
        (*head.as_ptr())
          .next
          .store(ptr::null_mut(), Ordering::Relaxed)
      };
      return PopRes::Item(head);
    }

    let tail = self.tail.load(Ordering::Acquire);
    if !ptr::eq(head.as_ptr(), tail) {
      return PopRes::Busy;
    }

    // Re-enqueue the stub sentinel cleanly behind the last item.
    // SAFETY: `self.stub` is unlinked whenever `head != self.stub`.
    unsafe {
      (*self.stub.as_ptr())
        .next
        .store(ptr::null_mut(), Ordering::Relaxed)
    };
    let prev = self.tail.swap(self.stub.as_ptr(), Ordering::AcqRel);
    // SAFETY: `prev` points to `head` or a concurrent producer's just-swapped node.
    unsafe { (*prev).next.store(self.stub.as_ptr(), Ordering::Release) };

    // SAFETY: re-read `head.next` after linking `stub` (or after a concurrent producer linked itself).
    let next2 = unsafe { (*head.as_ptr()).next.load(Ordering::Acquire) };
    if let Some(next2_nn) = NonNull::new(next2) {
      self.head.set(next2_nn);
      // SAFETY: `head` is detached from the list before returning.
      unsafe {
        (*head.as_ptr())
          .next
          .store(ptr::null_mut(), Ordering::Relaxed)
      };
      PopRes::Item(head)
    } else {
      PopRes::Busy
    }
  }

  /// Drains up to `limit` items, passing each popped node to `on_item`, and returns the count.
  ///
  /// Spins past transient `Busy` windows (e.g. a concurrent producer midway between `swap`
  /// and linking `prev.next`) up to completion or `limit`.
  ///
  /// # Safety
  ///
  /// Caller must uphold the single-consumer invariant across the entire batch drain.
  pub unsafe fn drain_batch(
    &self,
    limit: usize,
    mut on_item: impl FnMut(NonNull<MpscNode>),
  ) -> usize {
    let mut cnt = 0usize;
    let mut backoff = Backoff::new();
    while cnt < limit {
      // SAFETY: single-consumer invariant forwarded from caller.
      match unsafe { self.try_pop() } {
        PopRes::Item(node) => {
          on_item(node);
          cnt += 1;
          backoff.reset();
        }
        PopRes::Busy => {
          backoff.spin();
        }
        PopRes::Empty => break,
      }
    }
    cnt
  }
}

impl Default for IntrusiveMpsc {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for IntrusiveMpsc {
  fn drop(&mut self) {
    // SAFETY: `stub` was heap-allocated via `Box::into_raw` in `IntrusiveMpsc::new`.
    drop(unsafe { Box::from_raw(self.stub.as_ptr()) });
  }
}
