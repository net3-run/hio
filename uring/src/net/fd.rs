use std::{
  cell::{Cell, RefCell},
  mem::{forget, replace, take},
  os::fd::{OwnedFd, RawFd},
  rc::Rc,
};

#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_slab::Slab;

#[cfg(feature = "tcp")]
use super::*;
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::uring::inner::{FdEntry, release_fd_slot};
use crate::{fixedfd::NO_FIXED_IDX, uring::DriverInner};

impl SharedFd {
  /// Raw descriptor the entry owns.
  #[inline]
  pub(crate) fn as_raw_fd(&self) -> RawFd {
    self.raw
  }

  /// Wraps a slot reference retained by the caller inside an active `DriverInner` borrow.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
  #[inline]
  pub(crate) fn new_retained(driver: Weak<RefCell<DriverInner>>, slot: u32, raw: RawFd) -> Self {
    Self { driver, slot, raw }
  }

  /// Releases this reference inside an active `DriverInner` borrow and clears the slot
  /// so [`Drop`] skips a second driver borrow.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
  #[inline]
  pub(crate) fn take_release_in(&mut self, inner: &mut DriverInner) -> Option<OwnedFd> {
    let slot = replace(&mut self.slot, NO_FD_SLOT);
    if slot == NO_FD_SLOT {
      return None;
    }
    inner.release_fd(slot)
  }

  /// Slot of the descriptor entry.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn slot(&self) -> u32 {
    self.slot
  }

  /// Whether this reference names `slot`.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn eq_slot(&self, slot: u32) -> bool {
    self.slot == slot
  }

  /// Adds one reference while the caller already holds the driver borrow.
  ///
  /// Use this instead of [`Clone`] from a method that runs under
  /// `DriverInner`'s `RefCell` borrow.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn clone_in(&self, inner: &mut DriverInner) -> Self {
    inner.retain_fd(self.slot);
    Self {
      driver: self.driver.clone(),
      slot: self.slot,
      raw: self.raw,
    }
  }

  /// Consumes this reference and returns the descriptor when it was the only
  /// one, or drops the reference and reports `None` while a clone remains.
  pub(crate) fn into_inner(self) -> Option<OwnedFd> {
    let fd = match self.driver.upgrade() {
      Some(rc) => {
        let mut inner = rc.borrow_mut();
        inner.release_fd(self.slot)
      }
      // The loop already released the table, so the descriptor is closed.
      None => None,
    };
    forget(self);
    fd
  }

  /// Drops this reference directly into a borrowed slot table.
  ///
  /// Methods that already hold `DriverInner` use this instead of letting the
  /// value drop, which would try to borrow the driver again.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  pub(crate) fn release_in(self, fd_slab: &mut Slab<FdEntry>) -> Option<OwnedFd> {
    let fd = release_fd_slot(fd_slab, self.slot);
    forget(self);
    fd
  }

  /// Builds a handle over a descriptor the test process leaves open.
  ///
  /// State-machine tests run without a loop, so the number has no slot to
  /// release; the process owns it until it exits.
  #[cfg(all(test, not(miri), any(feature = "tcp", feature = "uds")))]
  pub(crate) fn from_test_fd(fd: OwnedFd) -> Self {
    use std::os::fd::IntoRawFd;
    Self {
      driver: Weak::new(),
      slot: NO_FD_SLOT,
      raw: fd.into_raw_fd(),
    }
  }
}

impl Clone for SharedFd {
  fn clone(&self) -> Self {
    // Cloning happens before a driver borrow is taken, so the table is usually
    // reachable; a loop that is already gone released the entry and the clone
    // only keeps the number for diagnostics.
    if let Some(rc) = self.driver.upgrade() {
      let pending = match rc.try_borrow_mut() {
        Ok(mut inner) => {
          inner.retain_fd(self.slot);
          false
        }
        // A clone inside the completion pass cannot take the cell; the
        // reference rises on the next drain instead of panicking or losing
        // the retain.
        Err(_) => true,
      };
      if pending {
        HAS_PENDING_RETAIN.with(|flag| flag.set(true));
        PENDING_FD_RETAIN.with(|li| {
          li.borrow_mut().push(PendingFdRetain {
            driver: rc,
            slot: self.slot,
          });
        });
      }
    }
    Self {
      driver: self.driver.clone(),
      slot: self.slot,
      raw: self.raw,
    }
  }
}

thread_local! {
  /// Fast thread-local flag skipping `PENDING_FD_RELEASE.borrow_mut()` when empty.
  static HAS_PENDING_RELEASE: Cell<bool> = const { Cell::new(false) };
  /// Fast thread-local flag skipping `PENDING_FD_RETAIN.borrow_mut()` when empty.
  static HAS_PENDING_RETAIN: Cell<bool> = const { Cell::new(false) };
  /// References whose release landed while the driver was mutably borrowed.
  ///
  /// An orphan reclaim runs inside the completion pass, which already holds the
  /// driver borrow. The reference is queued here and released once that borrow
  /// ends, so no descriptor destructor re-enters the cell.
  static PENDING_FD_RELEASE: RefCell<Vec<PendingFdRelease>> =
    const { RefCell::new(Vec::new()) };
  /// Reference retains whose driver was mutably borrowed.
  ///
  /// A `SharedFd` clone that ran inside the completion pass queues its
  /// reference rise here; applying it before any queued release keeps the
  /// descriptor alive for the clone.
  static PENDING_FD_RETAIN: RefCell<Vec<PendingFdRetain>> =
    const { RefCell::new(Vec::new()) };
}

/// Queues a deferred descriptor/multishot release and marks the thread flag.
pub(super) fn push_pending_fd_release(entry: PendingFdRelease) {
  HAS_PENDING_RELEASE.with(|flag| flag.set(true));
  PENDING_FD_RELEASE.with(|li| {
    li.borrow_mut().push(entry);
  });
}

/// One queued reference rise waiting for the driver borrow to end.
struct PendingFdRetain {
  /// Loop that owns the slot.
  driver: Rc<RefCell<DriverInner>>,
  /// Slot whose reference count must rise.
  slot: u32,
}

/// Applies every queued reference rise whose driver is no longer borrowed.
///
/// The release drain runs this first, so a descriptor whose clone and its
/// owner left during the same borrow is never closed under the clone.
fn drain_pending_fd_retain() {
  if !HAS_PENDING_RETAIN.with(Cell::get) {
    return;
  }
  PENDING_FD_RETAIN.with(|li| {
    let mut li = li.borrow_mut();
    let mut idx = 0;
    while idx < li.len() {
      // The handle is cloned so the retain below never holds a borrow of the
      // queue while the driver cell is taken.
      let driver = Rc::clone(&li[idx].driver);
      let Ok(mut inner) = driver.try_borrow_mut() else {
        // A driver that is still borrowed keeps its retain for a later drain.
        idx += 1;
        continue;
      };
      let slot = li[idx].slot;
      inner.retain_fd(slot);
      // The borrow ends before the queue is mutated again.
      drop(inner);
      li.swap_remove(idx);
    }
    HAS_PENDING_RETAIN.with(|flag| flag.set(!li.is_empty()));
  });
}

/// One queued descriptor reference or handle teardown waiting for the driver borrow to end.
pub(super) struct PendingFdRelease {
  /// Loop that owns the slot.
  pub(super) driver: Rc<RefCell<DriverInner>>,
  /// Slot whose descriptor reference or multishot state must be released.
  pub(super) slot: u32,
  /// Fixed-descriptor slot to return, or [`NO_FIXED_IDX`] when none.
  pub(super) fixed_idx: u32,
  /// Whether multishot entries bound to `slot` must be cancelled and drained.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  pub(super) drop_multi: bool,
  /// Whether one reference to `slot` in `fd_slab` must be released.
  pub(super) release_fd: bool,
}

/// Releases every queued reference whose driver is no longer borrowed.
///
/// The owner calls this after it drops its driver borrow, so a completion that
/// reclaimed an orphan descriptor inside the borrow is settled here.
pub(crate) fn drain_pending_fd_release() {
  // A retain queued by a clone under the borrow is applied first, so the
  // releases below never drop a descriptor its clone still names.
  drain_pending_fd_retain();
  if !HAS_PENDING_RELEASE.with(Cell::get) {
    return;
  }
  loop {
    let batch = PENDING_FD_RELEASE.with(|li| {
      HAS_PENDING_RELEASE.with(|flag| flag.set(false));
      take(&mut *li.borrow_mut())
    });
    if batch.is_empty() {
      return;
    }
    let mut retry_li = Vec::new();
    let mut made_progress = false;
    for item in batch {
      let Ok(mut inner) = item.driver.try_borrow_mut() else {
        // A driver that is still borrowed keeps its entry for a later drain.
        retry_li.push(item);
        continue;
      };
      made_progress = true;
      if item.fixed_idx != NO_FIXED_IDX {
        inner.release_or_defer_fixed_slot(item.fixed_idx);
      }
      #[cfg(any(feature = "tcp", feature = "uds"))]
      let waker_li = if item.drop_multi && item.slot != NO_FD_SLOT {
        #[cfg(feature = "tcp")]
        {
          let mut li = inner.drop_multi_accept(item.slot);
          li.extend(inner.drop_multi_recv(item.slot));
          #[cfg(feature = "udp")]
          li.extend(inner.drop_multi_recvmsg(item.slot));
          li
        }
        #[cfg(not(feature = "tcp"))]
        {
          inner.drop_multi_accept(item.slot)
        }
      } else {
        Vec::new()
      };
      let fd = (item.release_fd && item.slot != NO_FD_SLOT)
        .then(|| inner.release_fd(item.slot))
        .flatten();
      // Drop the driver borrow before closing the descriptor or waking tasks,
      // because either may re-enter the driver.
      drop(inner);
      drop(fd);
      #[cfg(any(feature = "tcp", feature = "uds"))]
      for waker in waker_li {
        waker.wake();
      }
    }
    if !retry_li.is_empty() {
      HAS_PENDING_RELEASE.with(|flag| flag.set(true));
      PENDING_FD_RELEASE.with(|li| {
        let mut q = li.borrow_mut();
        if q.is_empty() {
          *q = retry_li;
        } else {
          retry_li.extend(q.drain(..));
          *q = retry_li;
        }
      });
    }
    if !made_progress {
      return;
    }
  }
}

impl Drop for SharedFd {
  fn drop(&mut self) {
    if self.slot == NO_FD_SLOT {
      return;
    }
    let Some(rc) = self.driver.upgrade() else {
      // The loop and its table are gone, so the descriptor is already closed.
      return;
    };
    let slot = self.slot;
    let pending = match rc.try_borrow_mut() {
      Ok(mut inner) => {
        let fd = inner.release_fd(slot);
        // The descriptor closes after the slot borrow ended.
        drop(inner);
        drop(fd);
        false
      }
      // The completion pass reclaims orphan tokens under the driver borrow, so
      // the reference waits for the next drain outside that borrow.
      Err(_) => true,
    };
    if pending {
      push_pending_fd_release(PendingFdRelease {
        driver: rc,
        slot,
        fixed_idx: NO_FIXED_IDX,
        #[cfg(any(feature = "tcp", feature = "uds"))]
        drop_multi: false,
        release_fd: true,
      });
    }
  }
}
