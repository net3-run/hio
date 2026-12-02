#![cfg(all(target_os = "linux", feature = "watch"))]

//! `epoll` mount-table watch layer.
//!
//! `/proc/self/mountinfo` reports `EPOLLPRI` once per namespace change and
//! clears that flag as soon as it is polled, so the descriptor of one
//! [`LinuxMountWatch`] stays registered on the loop's single `epoll` descriptor
//! for the whole life of the handle. The readiness loop resolves the shared
//! mount user value, latches the notification in every open slot and wakes the
//! parked futures; no polling thread exists. Every wait first diffs the mount
//! table, so a change that landed before the first await is never missed.

use std::{
  cell::RefCell,
  future::poll_fn,
  os::fd::{AsRawFd, OwnedFd},
  rc::{Rc, Weak},
  task::{Poll, Waker},
};

use hio_linux_sys::mount::{LinuxMountWatch, snapshot_mount_li};
use hio_slab::{GenSlab, ReadyKey};
use hio_trait::{ErrorKind, IoError, IoResult, MountEvent, MountWatchDriver};
use libc::{EPOLLERR, EPOLLPRI};

use crate::epoll::{DriverInner, EpollDriver, MOUNT_UDATA, defer_mount_release};

/// Interest the mount descriptor registers on the loop.
///
/// `EPOLLIN` stays out of the mask even though `mounts_poll` reports it on
/// every call: a level-triggered read interest on `/proc/self/mountinfo` would
/// keep `epoll_wait` from ever sleeping.
const MOUNT_INTEREST: u32 = (EPOLLPRI | EPOLLERR) as u32;

/// Error reported once the registration behind a wait is gone.
#[inline]
fn closed_error() -> IoError {
  IoError::closed()
}

/// Error reported when a handle of another loop reaches this driver.
#[inline]
fn foreign_error() -> IoError {
  IoError::new(ErrorKind::InvalidInput)
}

/// One open mount watch waiting on the loop.
struct MountSlot {
  /// Whether the kernel reported a change since the last wait.
  dirty: bool,
  /// Task waiting on this slot.
  waker: Option<Waker>,
  /// How many wakers this slot has taken, including the parked one.
  ///
  /// One task may wait on the same watch several times concurrently, and
  /// `will_wake` cannot tell the handles of one task apart. The install count
  /// names the exact install, so a guard only ever clears the waker it put
  /// there itself and never one a concurrent wait installed after it.
  waker_gen: u64,
}

impl MountSlot {
  /// A slot that observed no notification yet.
  const fn new() -> Self {
    Self {
      dirty: false,
      waker: None,
      waker_gen: 0,
    }
  }
}

/// Per-driver table of the mount watches registered on the loop.
///
/// Every interest carries the same [`MOUNT_UDATA`] user value, because a mount
/// change is a property of the namespace rather than of one descriptor: a
/// report raises every open watch, and each of them diffs the table itself.
/// The slot table therefore only tracks the waiters, not the kernel tokens.
pub(crate) struct MountState {
  /// Open slots, keyed by index and generation.
  slab: GenSlab<MountSlot>,
}

impl MountState {
  /// Empty mount table that opens its first slot on demand.
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      slab: GenSlab::new(),
    }
  }

  /// Reserves one slot and reports its generation-guarded key.
  fn alloc(&mut self) -> ReadyKey {
    self.slab.insert(MountSlot::new())
  }

  /// Borrows the open slot named by `key`.
  fn slot_mut(&mut self, key: ReadyKey) -> Option<&mut MountSlot> {
    self.slab.get_mut(key)
  }

  /// Clears the pending notification of the open slot named by `key`.
  fn clear_dirty(&mut self, key: ReadyKey) {
    if let Some(slot) = self.slot_mut(key) {
      slot.dirty = false;
    }
  }

  /// Records one namespace change and wakes every parked task.
  pub(crate) fn on_event(&mut self, out_waker_li: &mut Vec<Waker>) {
    for (_, slot) in self.slab.iter_mut() {
      slot.dirty = true;
      if let Some(waker) = slot.waker.take() {
        out_waker_li.push(waker);
      }
    }
  }

  /// Releases the slot named by `key`.
  ///
  /// The waker leaves the slot so the caller drops it outside the loop borrow.
  /// A slot that was already released is no longer in the table, so a repeated
  /// release neither queues its index twice nor underflows [`Self::watch_cnt`].
  pub(crate) fn remove(&mut self, key: ReadyKey) -> Option<Waker> {
    self.slab.remove(key).and_then(|slot| slot.waker)
  }

  /// Clears the waker of `key` if it is still the install named by `gen`.
  ///
  /// The generation check runs before `will_wake`, because the handles of one
  /// task are `will_wake`-indistinguishable: without it, a guard that leaves
  /// early would remove a waker a concurrent wait of the same task installed
  /// after it, and that wait would never be woken.
  fn clear_waker_if(&mut self, key: ReadyKey, mine: &Waker, install_gen: u64) -> Option<Waker> {
    let slot = self.slot_mut(key)?;
    if slot.waker_gen == install_gen && slot.waker.as_ref().is_some_and(|cur| cur.will_wake(mine)) {
      slot.waker.take()
    } else {
      None
    }
  }

  /// Live mount watches this loop owns.
  #[inline]
  pub(crate) fn watch_cnt(&self) -> usize {
    self.slab.len()
  }
}

/// Handle watching the Linux mount table on one [`EpollDriver`].
pub struct EpollMountWatch {
  /// Loop that owns the registration.
  inner: Weak<RefCell<DriverInner>>,
  /// Polled descriptor kept alive until the registration is removed.
  fd: Rc<OwnedFd>,
  /// Key of this watch's slot inside [`MountState`].
  slot: ReadyKey,
  /// Snapshot, close flag and diff state of the mount table.
  watch: LinuxMountWatch,
}

impl EpollMountWatch {
  /// Whether this handle is registered on `driver`.
  fn belongs_to(&self, driver: &EpollDriver) -> bool {
    self
      .inner
      .upgrade()
      .is_some_and(|owner| Rc::ptr_eq(&owner, driver.inner()))
  }
}

impl Drop for EpollMountWatch {
  fn drop(&mut self) {
    self.watch.close();
    // The descriptor stays alive while a queued release still needs it, so the
    // registration is always removed before the last reference can close it.
    let fd = Rc::clone(&self.fd);
    let Some(inner) = self.inner.upgrade() else {
      return;
    };
    let stale = match inner.try_borrow_mut() {
      Ok(mut inner) => {
        inner.unregister_fd(fd.as_raw_fd());
        inner.mount.remove(self.slot)
      }
      Err(_) => {
        // The handle dropped while its loop was borrowed, so the removal runs
        // on the next turn of this loop instead of re-entering the cell.
        defer_mount_release(self.inner.clone(), self.slot, fd);
        return;
      }
    };
    drop(stale);
  }
}

/// Clears the waker of a cancelled [`MountWatchDriver::mount_watch_next`].
struct MountWaitGuard<'a> {
  /// Loop that owns the slot.
  driver: &'a EpollDriver,
  /// Slot this future installed a waker for.
  slot: ReadyKey,
  /// Waker this future installed, if the wait parked.
  waker: Option<Waker>,
  /// Install count of the slot when this future put its waker there.
  ///
  /// A guard whose install was replaced by a later one does nothing on drop,
  /// even though the replacement wakes the same task.
  waker_gen: u64,
}

impl Drop for MountWaitGuard<'_> {
  fn drop(&mut self) {
    let Some(mine) = self.waker.as_ref() else {
      return;
    };
    let stale = match self.driver.inner().try_borrow_mut() {
      Ok(mut inner) => inner.mount.clear_waker_if(self.slot, mine, self.waker_gen),
      Err(_) => None,
    };
    drop(stale);
  }
}

/// Parks until the kernel reports a mount-table change on `watch`.
async fn wait_change(driver: &EpollDriver, watch: &EpollMountWatch) -> IoResult<()> {
  let mut guard = MountWaitGuard {
    driver,
    slot: watch.slot,
    waker: None,
    waker_gen: 0,
  };
  let res = poll_fn(|cx| {
    let (poll, stale) = {
      let mut inner = driver.inner().borrow_mut();
      let Some(slot) = inner.mount.slot_mut(watch.slot) else {
        return Poll::Ready(Err(closed_error()));
      };
      if slot.dirty {
        // The event already landed, so the diff runs without a kernel wait.
        slot.dirty = false;
        return Poll::Ready(Ok(()));
      }
      // Keep the parked waker only while it is the install this guard owns and
      // it still wakes this task, so an idle re-poll neither clones nor drops a
      // waker. A waker another concurrent wait installed is replaced by one of
      // our own: two waits of one task share the wake target but not the
      // registration, and each guard must be able to clear exactly its own.
      let owned = guard.waker_gen != 0 && guard.waker_gen == slot.waker_gen;
      let same_waker = owned
        && slot
          .waker
          .as_ref()
          .is_some_and(|waker| waker.will_wake(cx.waker()));
      let stale = if same_waker {
        None
      } else {
        slot.waker_gen = slot.waker_gen.wrapping_add(1);
        guard.waker_gen = slot.waker_gen;
        guard.waker = Some(cx.waker().clone());
        slot.waker.replace(cx.waker().clone())
      };
      (Poll::Pending, stale)
    };
    drop(stale);
    poll
  })
  .await;
  drop(guard);
  res
}

impl EpollDriver {
  /// Mount watches registered on this loop.
  #[inline]
  pub fn mount_watch_cnt(&self) -> usize {
    self.inner().borrow().mount.watch_cnt()
  }
}

impl MountWatchDriver for EpollDriver {
  type MountWatch = EpollMountWatch;

  fn mount_watch_open(&self) -> IoResult<Self::MountWatch> {
    let watch = LinuxMountWatch::open()?;
    // The slot is reserved and the descriptor registered under one borrow, so
    // the slot cannot be handed to another registration in between.
    let (slot, register_res) = {
      let mut inner = self.inner().borrow_mut();
      let slot = inner.mount.alloc();
      let register_res = inner.register_fd(watch.raw_fd(), MOUNT_UDATA, MOUNT_INTEREST);
      (slot, register_res)
    };
    if let Err(err) = register_res {
      let stale = self.inner().borrow_mut().mount.remove(slot);
      drop(stale);
      return Err(err);
    }
    Ok(EpollMountWatch {
      inner: Rc::downgrade(self.inner()),
      fd: watch.fd_rc(),
      slot,
      watch,
    })
  }

  async fn mount_watch_next(
    &self,
    watch: &Self::MountWatch,
    out_li: &mut Vec<MountEvent>,
  ) -> IoResult<usize> {
    if watch.watch.is_closed() {
      return Err(closed_error());
    }
    if !watch.belongs_to(self) {
      return Err(foreign_error());
    }
    loop {
      // A notification that arrived before this diff is about to be consumed by
      // the diff itself, so the flag is cleared first; otherwise the following
      // park would wake at once and take a second, redundant snapshot.
      self.inner().borrow_mut().mount.clear_dirty(watch.slot);
      // Diffing before parking makes a mount that landed before the first await,
      // or after an earlier wake, visible instead of being baselined away.
      let added = watch.watch.poll_and_diff(out_li)?;
      if added != 0 {
        return Ok(added);
      }
      if watch.watch.is_closed() {
        return Err(closed_error());
      }
      wait_change(self, watch).await?;
    }
  }

  fn mount_watch_close(&self, watch: Self::MountWatch) -> IoResult<()> {
    if !watch.belongs_to(self) {
      return Err(foreign_error());
    }
    // The handle's drop removes the registration from this loop.
    watch.watch.close();
    drop(watch);
    Ok(())
  }

  async fn mount_list(&self) -> IoResult<Vec<MountEvent>> {
    snapshot_mount_li()
  }
}

#[cfg(test)]
#[path = "../tests/unit/mount.rs"]
mod test;
