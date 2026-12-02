//! Deferred abandonment and teardown cancellation of armed Windows idle probes.

use std::{
  cell::RefCell,
  rc::{Rc, Weak},
  vec::Vec,
};

use hio_slab::{DeferQueue, SlotKey};
use windows_sys::Win32::{
  Foundation::HANDLE,
  System::IO::{CancelIoEx, OVERLAPPED},
};

use super::state::IdleSlotEntry;
use crate::{
  iocp::{DriverInner, WinDriver, orphan_slot},
  net::WinSock,
};

/// One probe whose idle set was dropped while its loop was borrowed.
pub(super) struct DeferAbandon {
  /// Slot the cancelled probe owns until its completion arrives.
  pub(super) key: SlotKey,
  /// Socket handle kept alive until the cancellation is issued.
  pub(super) sock: WinSock,
}

thread_local! {
  /// Probes whose idle set was dropped while their loop held the cell, per loop.
  static DEFER_ABANDON: DeferQueue<Weak<RefCell<DriverInner>>, DeferAbandon> =
    const { DeferQueue::new() };
}

/// Pushes one deferred abandonment onto the thread-local queue.
#[inline]
pub(super) fn push_defer_abandon(owner: &Rc<RefCell<DriverInner>>, key: SlotKey, sock: WinSock) {
  DEFER_ABANDON.with(|queue| {
    queue.push(Rc::downgrade(owner), DeferAbandon { key, sock });
  });
}

/// Issues `CancelIoEx` on `handle` when an active overlay pointer exists.
#[inline]
pub(super) fn cancel_ov(handle: HANDLE, ov_ptr: Option<*mut OVERLAPPED>) {
  if let Some(ov_ptr) = ov_ptr {
    // SAFETY: `handle` stays open in caller ownership until `CancelIoEx`
    // returns, and `ov_ptr` belongs to an orphaned slot kept alive until IOCP
    // reports the cancellation.
    unsafe { CancelIoEx(handle, ov_ptr) };
  }
}

/// Abandons one probe immediately, or queues it for the next loop turn.
///
/// The queue keeps the socket alive so the kernel still owns a valid handle
/// when `CancelIoEx` runs; a re-entrant borrow never panics here.
fn abandon_probe(owner: &Rc<RefCell<DriverInner>>, key: SlotKey, sock: WinSock) {
  let Ok(mut inner) = owner.try_borrow_mut() else {
    push_defer_abandon(owner, key, sock);
    return;
  };
  let _ = inner.idle_map.remove(&key);
  let ov_ptr = orphan_slot(&mut inner, key, ());
  drop(inner);
  cancel_ov(sock.raw_handle(), ov_ptr);
  // The handle drops after the cancellation was issued, so the kernel never
  // writes through a closed handle.
  drop(sock);
}

/// Cancels every active idle probe when `WinDriver` tears down before its sets.
pub(crate) fn cancel_all_idle(owner: &Rc<RefCell<DriverInner>>) {
  let mut inner = owner.borrow_mut();
  if inner.idle_map.is_empty() {
    return;
  }
  let entry_li: Vec<(SlotKey, IdleSlotEntry)> = inner.idle_map.drain().collect();
  let mut cancel_li = Vec::with_capacity(entry_li.len());
  for (key, entry) in entry_li {
    if let Some(set_rc) = entry.set.upgrade()
      && let Ok(mut idle_inner) = set_rc.try_borrow_mut()
      && let Some(parked) = idle_inner.sock_slab.get_mut(entry.sock_key)
      && parked.armed_slot == Some(key)
    {
      parked.armed_slot = None;
    }
    if let Some(ov_ptr) = orphan_slot(&mut inner, key, ()) {
      cancel_li.push((entry.handle, ov_ptr));
    }
  }
  drop(inner);
  for (handle, ov_ptr) in cancel_li {
    cancel_ov(handle, Some(ov_ptr));
  }
}

/// Settles the probes dropped while `driver` held the cell.
///
/// Only entries naming this loop are taken, so a later turn of another loop
/// keeps its own deferrals.
pub(crate) fn drain_defer_abandon(driver: &WinDriver) {
  let owner = driver.inner();
  let me = Rc::downgrade(owner);
  // `try_with` reports a slot the thread teardown already destroyed instead of
  // panicking, which matters because a drain can run from a destructor.
  let Ok(deferred_li) = DEFER_ABANDON.try_with(|queue| queue.take_all()) else {
    return;
  };
  if deferred_li.is_empty() {
    return;
  }
  let mut put_back = Vec::new();
  for (entry_owner, entry) in deferred_li {
    // This loop's entries are taken first, because during its own drop the
    // strong count is already zero while the port is still open.
    if entry_owner.ptr_eq(&me) {
      abandon_probe(owner, entry.key, entry.sock);
      continue;
    }
    if entry_owner.strong_count() > 0 {
      put_back.push((entry_owner, entry));
    }
    // A loop that is gone can never harvest the cancellation, so its socket is
    // closed here and the slot is left to the process teardown.
  }
  if !put_back.is_empty() {
    DEFER_ABANDON.with(|queue| {
      for (entry_owner, entry) in put_back {
        queue.push(entry_owner, entry);
      }
    });
  }
}
