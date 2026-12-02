//! Cross-thread waker slot of one shard loop.

use core::{
  ptr,
  sync::atomic::{AtomicPtr, Ordering},
  task::Waker,
};

/// One retired waker box waiting for the slot to drop.
struct RetiredWake {
  /// Waker box no producer reads any more.
  waker: *mut Waker,
  /// Next retired box.
  next: *mut RetiredWake,
}

/// Cross-thread waker slot shared between producers and one shard worker loop.
///
/// The shard registers its loop waker before it reports phase-2 readiness and
/// re-registers on every poll, so every `invoke_on`, `invoke_on_all` or `stop`
/// issued after [`crate::Sharded::start_with_arg`] returns finds a live waker. A wake
/// hands the stored waker to `wake_by_ref()` without cloning it, and a replaced
/// box is retired until the slot drops, so the hot path allocates nothing and
/// the slot stays registered for every later round.
///
/// Publishing and waking are lock-free: the current waker is an atomic pointer
/// and a replaced box is retired on an atomic list, freed only when the slot
/// itself drops. A producer holding a retired pointer therefore always reads a
/// live waker, and a registration racing a take either stores a box the waiter
/// clears or observes the completion on its second check.
pub(super) struct WakeSlot {
  /// Current waker box, or null before the first registration.
  current: AtomicPtr<Waker>,
  /// Head of the retired waker boxes, freed with the slot.
  retired: AtomicPtr<RetiredWake>,
}

impl WakeSlot {
  pub(super) fn new() -> Self {
    Self {
      current: AtomicPtr::new(ptr::null_mut()),
      retired: AtomicPtr::new(ptr::null_mut()),
    }
  }

  /// Retires `waker` until the slot drops.
  fn retire(&self, waker: *mut Waker) {
    let node = Box::into_raw(Box::new(RetiredWake {
      waker,
      next: ptr::null_mut(),
    }));
    let mut head = self.retired.load(Ordering::Relaxed);
    loop {
      // SAFETY: `node` is a fresh box this call owns until the compare-exchange
      // publishes it.
      unsafe { (*node).next = head };
      match self
        .retired
        .compare_exchange_weak(head, node, Ordering::Release, Ordering::Relaxed)
      {
        Ok(_) => return,
        Err(cur) => head = cur,
      }
    }
  }

  pub(super) fn set_waker(&self, waker: &Waker) {
    let cur = self.current.load(Ordering::Acquire);
    if !cur.is_null() {
      // SAFETY: the current box stays alive until the slot drops, and this is
      // the only writer that replaces it.
      if unsafe { (*cur).will_wake(waker) } {
        return;
      }
    }
    // Cloned only after the `will_wake` check, so a re-poll that targets the
    // already stored waker costs no allocation.
    let fresh = Box::into_raw(Box::new(waker.clone()));
    let old = self.current.swap(fresh, Ordering::AcqRel);
    if !old.is_null() {
      self.retire(old);
    }
  }

  pub(super) fn clear(&self) {
    let old = self.current.swap(ptr::null_mut(), Ordering::AcqRel);
    if !old.is_null() {
      self.retire(old);
    }
  }

  pub(super) fn wake(&self) {
    let ptr = self.current.load(Ordering::Acquire);
    if !ptr.is_null() {
      // SAFETY: a retired box is freed only when the slot drops, and a live
      // caller holds the slot.
      let waker = unsafe { &*ptr };
      waker.wake_by_ref();
    }
  }

  pub(super) fn wake_take(&self) {
    let old = self.current.swap(ptr::null_mut(), Ordering::AcqRel);
    if !old.is_null() {
      // SAFETY: the swap removes the box from every later lookup, and a
      // producer that loaded it earlier still finds it alive until the slot
      // drops, so a borrowed wake is the only valid operation here.
      let waker = unsafe { &*old };
      waker.wake_by_ref();
      self.retire(old);
    }
  }
}

impl Drop for WakeSlot {
  fn drop(&mut self) {
    let current = *self.current.get_mut();
    if !current.is_null() {
      // SAFETY: the slot owns the current box and no other thread reaches it.
      drop(unsafe { Box::from_raw(current) });
    }
    let mut node = *self.retired.get_mut();
    while !node.is_null() {
      // SAFETY: every retired node comes from `Box::into_raw` in `retire`.
      let boxed = unsafe { Box::from_raw(node) };
      node = boxed.next;
      // SAFETY: the retired node owned exactly one waker box.
      drop(unsafe { Box::from_raw(boxed.waker) });
    }
  }
}
