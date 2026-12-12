#![cfg(all(target_os = "windows", feature = "watch"))]

//! Windows drive-volume mount table watch ([`MountWatchDriver`]).
//!
//! Windows exposes no mount table file to poll. The configuration manager owns
//! the authoritative volume-interface stream, so one `CM_Register_Notification`
//! registration on `GUID_DEVINTERFACE_VOLUME` feeds this loop instead of a
//! background thread. Its callback runs on a system thread and only posts a
//! [`MOUNT_NOTIFY_KEY`] record into the loop's completion port; the loop then
//! diffs a fresh `GetLogicalDriveStringsW` snapshot against the one the watch
//! observed last, with the snapshot itself taken on the offload worker.
//!
//! # Snapshot offload
//!
//! [`snapshot_mount_li`] queries every volume with `GetDriveTypeW`,
//! `GetVolumeInformationW` and `GetDiskFreeSpaceExW`. On a stale or unreachable
//! network volume (SMB, WebDAV) the redirector blocks each query until its own
//! timeout expires, so the snapshot runs on the shared blocking worker and
//! never on the event-loop thread: the loop keeps harvesting completions,
//! wakes and timers while a dead volume answers. The first
//! [`MountWatchDriver::mount_watch_next`] therefore produces the full snapshot
//! from an empty previous list, diffing it into a batch of `Mounted` events.
//! A drive without media and a disconnected share drop out of the snapshot,
//! while every other volume-query failure aborts it and reaches the caller.
//!
//! [`MountState`] reference-counts the open [`WinMountWatch`] handles: the
//! first handle registers the notification and the last one unregisters it, so
//! a driver that never watches the mount table also never loads `cfgmgr32.dll`.

use std::{
  cell::{Cell, RefCell},
  future::poll_fn,
  rc::{Rc, Weak},
  task::{Context, Poll, Waker},
};

use hio_trait::{IoResult, MountEvent, MountWatchDriver, TXT_FOREIGN_MOUNT, diff_mount_snapshot};

use crate::{
  error::{input_error, invalid_handle},
  iocp::{DriverInner, WinDriver},
};

mod cm;
mod snapshot;
mod watch_table;

use snapshot::snapshot_mount_li;
pub(crate) use watch_table::MountState;

/// Clears the waker of a cancelled [`MountWatchDriver::mount_watch_next`].
struct MountWaitGuard<'a> {
  /// Loop that owns the slot.
  driver: &'a WinDriver,
  /// Watch identifier this future installed a waker for.
  id: usize,
  /// Waker this future installed, if the wait parked.
  waker: Option<Waker>,
}

impl Drop for MountWaitGuard<'_> {
  fn drop(&mut self) {
    let Some(mine) = self.waker.take() else {
      return;
    };
    // The guard waker is cleared outside the driver borrow. A conflict means the
    // loop is already borrowed during this drop, which the poll contract
    // forbids: surface it instead of leaking the waker into the slot.
    let stale = self
      .driver
      .inner()
      .borrow_mut()
      .mount
      .clear_waker_if(self.id, &mine);
    drop(stale);
  }
}

/// Handle watching the Windows drive-volume mount table on one [`WinDriver`].
pub struct WinMountWatch {
  /// Identifier inside [`MountState`].
  id: usize,
  /// Idempotent close flag.
  closed: Cell<bool>,
  /// Loop this watch belongs to.
  driver: Weak<RefCell<DriverInner>>,
  /// Sorted snapshot the last delivered event batch was diffed against.
  prev_li: RefCell<Vec<MountEvent>>,
}

impl WinMountWatch {
  /// Detaches this watch and unregisters the notification with the last handle.
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let Some(inner_rc) = self.driver.upgrade() else {
      self.closed.set(true);
      return;
    };
    // The handle closes only outside the driver borrow. A borrow conflict means
    // the topology is broken: `close_inner` is the sole cleanup entry point, so
    // requiring the borrow surfaces the bug instead of silently leaving the
    // slot, its parked waker and the notification registration behind.
    let (stale_waker, notify) = {
      let mut inner = inner_rc.borrow_mut();
      self.closed.set(true);
      inner.mount.close(self.id)
    };
    drop(inner_rc);
    drop(stale_waker);
    drop(notify);
  }
}

impl Drop for WinMountWatch {
  fn drop(&mut self) {
    self.close_inner();
  }
}

impl WinDriver {
  /// Mount watch handles this loop currently owns.
  #[cfg(any(test, feature = "test-support"))]
  pub fn mount_watch_cnt(&self) -> usize {
    self.inner().borrow().mount.watch_cnt()
  }

  /// Whether this loop holds a live volume-interface notification.
  #[cfg(any(test, feature = "test-support"))]
  pub fn mount_notify_active(&self) -> bool {
    self.inner().borrow().mount.is_active()
  }

  /// Polls the mount notification of `watch` and installs its waker when idle.
  fn poll_mount_notify(
    &self,
    watch: &WinMountWatch,
    cx: &mut Context<'_>,
    wait_guard: &mut MountWaitGuard<'_>,
  ) -> Poll<IoResult<bool>> {
    if watch.closed.get() {
      return Poll::Ready(Err(invalid_handle()));
    }
    let Some(owner) = watch.driver.upgrade() else {
      return Poll::Ready(Err(invalid_handle()));
    };
    if !Rc::ptr_eq(&owner, self.inner()) {
      return Poll::Ready(Err(input_error(TXT_FOREIGN_MOUNT)));
    }
    let mut stale_waker = None;
    let mut stale_guard_waker = None;
    let outcome = {
      let mut inner = self.inner().borrow_mut();
      match inner.mount.take_notify(watch.id) {
        Some(missed) => Poll::Ready(Ok(missed)),
        None => {
          let next_waker = cx.waker().clone();
          // The guard waker replaced here leaves the borrow too: its destructor
          // may re-enter the driver.
          stale_guard_waker = wait_guard.waker.replace(next_waker.clone());
          match inner.mount.set_waker(watch.id, next_waker) {
            Some(prev_waker) => {
              stale_waker = prev_waker;
              Poll::Pending
            }
            None => Poll::Ready(Err(invalid_handle())),
          }
        }
      }
    };
    drop(stale_waker);
    drop(stale_guard_waker);
    outcome
  }
}

impl MountWatchDriver for WinDriver {
  type MountWatch = WinMountWatch;

  fn mount_watch_open(&self) -> IoResult<Self::MountWatch> {
    let iocp = self.iocp_raw();
    let id = {
      let mut inner = self.inner().borrow_mut();
      inner.mount.ensure_notify(iocp)?;
      inner.mount.alloc_id()
    };
    // No snapshot runs here: the registration precedes the slot, so a change
    // that lands before the first poll marks it dirty and is part of the full
    // snapshot that poll takes.
    Ok(WinMountWatch {
      id,
      closed: Cell::new(false),
      driver: Rc::downgrade(self.inner()),
      prev_li: RefCell::new(Vec::new()),
    })
  }

  async fn mount_watch_next(
    &self,
    watch: &Self::MountWatch,
    out_li: &mut Vec<MountEvent>,
  ) -> IoResult<usize> {
    loop {
      let mut wait_guard = MountWaitGuard {
        driver: self,
        id: watch.id,
        waker: None,
      };
      let missed = poll_fn(|cx| self.poll_mount_notify(watch, cx, &mut wait_guard)).await?;
      drop(wait_guard);
      // Volume queries run on the offload worker; see the module doc.
      let snap = match self.offload() {
        Ok(offload) => offload.run_blocking(snapshot_mount_li).await,
        Err(err) => Err(err),
      };
      let snap = match snap {
        Ok(event_li) => event_li,
        Err(err) => {
          // The notification was consumed without a snapshot, so the slot owes
          // another attempt before it parks again. The loop must be free here,
          // so require the borrow rather than losing the retry marker.
          self.inner().borrow_mut().mount.mark_dirty(watch.id);
          return Err(err);
        }
      };
      let added = diff_mount_snapshot(&mut watch.prev_li.borrow_mut(), snap, missed, out_li);
      if added == 0 {
        continue;
      }
      return Ok(added);
    }
  }

  fn mount_watch_close(&self, watch: Self::MountWatch) -> IoResult<()> {
    watch.close_inner();
    drop(watch);
    Ok(())
  }

  async fn mount_list(&self) -> IoResult<Vec<MountEvent>> {
    self.offload()?.run_blocking(snapshot_mount_li).await
  }
}

#[cfg(test)]
#[path = "../../tests/unit/mount.rs"]
mod test;
