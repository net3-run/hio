//! A waker displaced by a slot poll drops after the table borrow ends.
//!
//! Replacing the waker of a waiting slot is the only moment the poll path drops
//! caller code. That destructor may re-enter the driver through the same
//! `RefCell`, so it must not run while the poll still holds the borrow.

#![cfg(feature = "net")]

use std::{
  cell::Cell,
  future::Future,
  pin::pin,
  ptr::NonNull,
  rc::Rc,
  task::{Context, RawWaker, RawWakerVTable, Waker},
};

use hio_bare::{BareDriver, BareNullHook};
use hio_trait::{Domain, DriverCfg, NetDriver, SockCfg, SockType};

thread_local! {
  /// Driver the probe re-enters; installed only while the test polls.
  static REENTER: Cell<Option<*const BareDriver>> = const { Cell::new(None) };
  /// Probe waker handles still alive.
  static LIVE_CNT: Cell<usize> = const { Cell::new(0) };
  /// Wakes observed so far.
  static WAKE_CNT: Cell<usize> = const { Cell::new(0) };
  /// Probe destructors run so far.
  static DROP_CNT: Cell<usize> = const { Cell::new(0) };
}

/// Reads a driver counter guarded by the cell a poll borrows.
fn reenter() {
  let Some(driver) = REENTER.get() else {
    return;
  };
  // SAFETY: the test installs the pointer on its own thread and clears it
  // before the driver is dropped, and the probe never leaves that thread.
  let _ = unsafe { &*driver }.live_slot_cnt();
}

/// Releases one probe handle; the last one runs the probe destructor.
fn release() {
  let live = LIVE_CNT.get() - 1;
  LIVE_CNT.set(live);
  if live == 0 {
    DROP_CNT.set(DROP_CNT.get() + 1);
    reenter();
  }
}

/// Builds a waker whose waker methods re-enter the driver.
///
/// A shared `Waker` payload must be `Send + Sync`, while [`BareDriver`] is
/// `!Send`, so the probe keeps no driver handle: the vtable ignores its data
/// pointer and the `!Send` pointer only lives in the thread-local above.
fn probe_waker() -> Waker {
  fn raw() -> RawWaker {
    // The vtable never dereferences its data pointer, so a dangling but aligned
    // address is a sound identity for this probe.
    RawWaker::new(NonNull::<()>::dangling().as_ptr(), &VTABLE)
  }
  fn clone_fn(_data: *const ()) -> RawWaker {
    LIVE_CNT.set(LIVE_CNT.get() + 1);
    raw()
  }
  fn wake_cnt_add() {
    WAKE_CNT.set(WAKE_CNT.get() + 1);
    reenter();
  }
  fn wake_fn(_data: *const ()) {
    wake_cnt_add();
    release();
  }
  fn wake_by_ref_fn(_data: *const ()) {
    wake_cnt_add();
  }
  fn drop_fn(_data: *const ()) {
    release();
  }
  static VTABLE: RawWakerVTable = RawWakerVTable::new(clone_fn, wake_fn, wake_by_ref_fn, drop_fn);
  LIVE_CNT.set(1);
  // SAFETY: every callback matches the data the vtable is built with, and the
  // probe state lives in thread locals this test owns.
  unsafe { Waker::from_raw(raw()) }
}

#[test]
fn displaced_waker_drops_outside_the_slot_borrow() {
  let (driver, _wake) = BareDriver::new(&DriverCfg::new(), BareNullHook).expect("driver");
  let sock = driver
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .and_then(|unbound| driver.sock_adopt(unbound))
    .expect("open socket");

  REENTER.set(Some(Rc::as_ptr(&driver)));
  {
    let probe = probe_waker();
    let mut fut = pin!(driver.sock_close(sock));
    let mut cx = Context::from_waker(&probe);
    assert!(
      fut.as_mut().poll(&mut cx).is_pending(),
      "the close waits for its completion"
    );
    assert_eq!(driver.live_slot_cnt(), 1, "the pending close owns one slot");
    assert_eq!(LIVE_CNT.get(), 2, "the slot holds a clone of the probe");
    probe.wake_by_ref();
    assert_eq!(
      WAKE_CNT.get(),
      1,
      "waking the registered probe must re-enter the driver"
    );

    // The slot keeps the only remaining handle, so the second poll is what
    // destroys the probe.
    drop(probe);
    assert_eq!(DROP_CNT.get(), 0, "the slot still owns the probe");

    let mut cx = Context::from_waker(Waker::noop());
    assert!(
      fut.as_mut().poll(&mut cx).is_pending(),
      "a replacement waker must not resolve the waiting close"
    );
    assert_eq!(
      DROP_CNT.get(),
      1,
      "the displaced probe must drop exactly once, after the borrow"
    );
  }
  REENTER.set(None);

  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "the dropped close must release its slot"
  );
}
