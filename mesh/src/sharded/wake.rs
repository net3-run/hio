//! Erased remote wake handle and the cross-thread waker slot of one shard loop.

use core::{
  ptr,
  sync::atomic::{AtomicPtr, Ordering},
  task::Waker,
};
use std::sync::Arc;

use hio_trait::{CoreId, IoResult, RemoteWake};

/// Object-safe wrapper around [`RemoteWake`].
pub(super) trait WakeFn: Send + Sync {
  fn wake(&self) -> IoResult<()>;
  fn wake_from_core(&self, core: CoreId) -> IoResult<()>;
}

impl<W: RemoteWake> WakeFn for W {
  fn wake(&self) -> IoResult<()> {
    RemoteWake::wake(self)
  }

  fn wake_from_core(&self, core: CoreId) -> IoResult<()> {
    RemoteWake::wake_from_core(self, core)
  }
}

/// Erased [`RemoteWake`] avoiding extra type parameters on [`Sharded`].
#[derive(Clone)]
pub(super) struct ErasedWake(Arc<dyn WakeFn>);

impl ErasedWake {
  pub(super) fn new<W: RemoteWake>(wake: W) -> Self {
    Self(Arc::new(wake))
  }
}

impl RemoteWake for ErasedWake {
  fn wake(&self) -> IoResult<()> {
    self.0.wake()
  }

  fn wake_from_core(&self, core: CoreId) -> IoResult<()> {
    self.0.wake_from_core(core)
  }
}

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
/// clones the stored waker instead of taking it, which keeps it registered for
/// every later round and avoids a take/re-register dance between polls.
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
      let waker = unsafe { (*ptr).clone() };
      waker.wake();
    }
  }

  pub(super) fn wake_take(&self) {
    let old = self.current.swap(ptr::null_mut(), Ordering::AcqRel);
    if !old.is_null() {
      // SAFETY: the swap gave this call the only handle to the box.
      let waker = unsafe { (*old).clone() };
      self.retire(old);
      waker.wake();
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
