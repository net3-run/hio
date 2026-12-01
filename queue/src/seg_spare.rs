//! Lock-free spare-block cache shared by the unbounded segmented queues.
//!
//! A drained block is parked in the first free slot instead of returning to the
//! allocator, and the next block switch reuses one. Every slot is a null-or-block
//! `AtomicPtr`, so the pool needs no lock and no extra allocation.

use core::{
  ptr,
  sync::atomic::{AtomicPtr, Ordering},
};

use crate::pad::CachePad;

/// Fixed-size, lock-free spare pool of `N` block pointers, shared by every
/// producer and the single consumer of a segmented queue.
pub(crate) struct SparePool<B, const N: usize> {
  slot_li: [CachePad<AtomicPtr<B>>; N],
}

impl<B, const N: usize> SparePool<B, N> {
  /// Creates an empty pool without touching the allocator.
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      slot_li: [const { CachePad::new(AtomicPtr::new(ptr::null_mut())) }; N],
    }
  }

  /// Empties the pool, handing every block to `free`, and returns the count.
  pub(crate) fn trim(&self, mut free: impl FnMut(*mut B)) -> usize {
    let mut freed = 0usize;
    for slot in &self.slot_li {
      let raw = slot.swap(ptr::null_mut(), Ordering::AcqRel);
      if !raw.is_null() {
        free(raw);
        freed += 1;
      }
    }
    freed
  }

  /// Takes one cached block, or `None` when the pool is empty.
  #[inline]
  pub(crate) fn take(&self) -> Option<*mut B> {
    for slot in &self.slot_li {
      let raw = slot.swap(ptr::null_mut(), Ordering::Acquire);
      if !raw.is_null() {
        return Some(raw);
      }
    }
    None
  }

  /// Parks `block` in the first free slot, returning `false` when the pool is full.
  #[inline]
  pub(crate) fn put(&self, block: *mut B) -> bool {
    for slot in &self.slot_li {
      if slot
        .compare_exchange(ptr::null_mut(), block, Ordering::Release, Ordering::Relaxed)
        .is_ok()
      {
        return true;
      }
    }
    false
  }
}
