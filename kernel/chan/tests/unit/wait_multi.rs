//! `MultiWait` must release a replaced wait handle outside its registry lock.

use core::{
  ptr,
  sync::atomic::{AtomicPtr, Ordering},
  task::{RawWaker, RawWakerVTable, Waker},
};

use super::*;

/// Registry observed from the drop branch of a probe waker.
static TARGET: AtomicPtr<MultiWait> = AtomicPtr::new(ptr::null_mut());

/// Builds a raw waker whose drop branch asserts the registry lock is free.
fn probe_raw() -> RawWaker {
  RawWaker::new(ptr::null(), &PROBE_VTABLE)
}

static PROBE_VTABLE: RawWakerVTable = RawWakerVTable::new(
  |_| probe_raw(),
  |_| {},
  |_| {},
  |_| {
    // SAFETY: `TARGET` names the `MultiWait` that outlives this poll.
    let mw = unsafe { &*TARGET.load(Ordering::Relaxed) };
    assert!(
      mw.inner.try_lock().is_some(),
      "the replaced wait handle was dropped while the registry lock was held"
    );
  },
);

#[test]
fn replacing_an_async_waker_drops_the_old_handle_outside_the_lock() {
  let mw = MultiWait::new();
  TARGET.store(ptr::from_ref(&mw).cast_mut(), Ordering::Relaxed);
  let node = MultiWait::new_async_node();
  // SAFETY: this test owns `mw` for the whole synchronous poll.
  let a = unsafe { Waker::from_raw(probe_raw()) };
  // SAFETY: `node` stays pinned on this stack for the whole test.
  assert!(unsafe { mw.reg_async(&node, &a) });
  // A different waker misses `will_wake`, so the previous handle is replaced.
  // SAFETY: same pinning contract.
  assert!(unsafe { mw.reg_async(&node, Waker::noop()) });
  // SAFETY: the node is still owned by this scope.
  let _ = unsafe { mw.cancel_async(&node) };
}

#[test]
fn replacing_an_edge_async_waker_drops_the_old_handle_outside_the_lock() {
  let mw = MultiWait::new();
  TARGET.store(ptr::from_ref(&mw).cast_mut(), Ordering::Relaxed);
  let node = MultiWait::new_async_node();
  // SAFETY: this test owns `mw` for the whole synchronous poll.
  let a = unsafe { Waker::from_raw(probe_raw()) };
  // SAFETY: `node` stays pinned on this stack for the whole test.
  assert!(unsafe { mw.reg_async_edge(&node, &a) });
  // A different waker misses `will_wake`, so the previous handle is replaced.
  // SAFETY: same pinning contract.
  assert!(unsafe { mw.reg_async_edge(&node, Waker::noop()) });
  // SAFETY: the node is still owned by this scope.
  let _ = unsafe { mw.cancel_async(&node) };
}
