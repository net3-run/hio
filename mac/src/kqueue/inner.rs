//! Loop state, staged submission queue and pending registrations.

use std::os::fd::RawFd;
#[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
use std::task::Waker;
#[cfg(feature = "net")]
use std::{
  cell::RefCell,
  io,
  os::fd::OwnedFd,
  ptr,
  rc::{Rc, Weak},
};

use hio_posix::aux::AuxList;
#[cfg(feature = "net")]
use hio_reactor::{ReactorInner, SockReady};
#[cfg(feature = "net")]
use hio_slab::{DeferQueue, ReadyKey};
use hio_trait::DriverCfg;
#[cfg(feature = "net")]
use ihash::HashMap;
#[cfg(any(feature = "net", test))]
use libc::EV_RECEIPT;
use libc::kevent64_s;
#[cfg(feature = "net")]
use libc::{EINTR, EV_DELETE, EVFILT_READ, EVFILT_WRITE, KEVENT_FLAG_NONE, c_int, kevent64};

#[cfg(feature = "net")]
use super::DEAD_UDATA;
#[cfg(feature = "signal")]
use crate::signal::SignalState;
#[cfg(feature = "watch")]
use crate::{mount::MountState, watch::WatchState};

thread_local! {
  /// Socket releases whose loop was borrowed when the handle dropped.
  ///
  /// The queue names the owning loop with every entry, so a turn touches only
  /// its own releases and never walks the entries of another driver. The
  /// descriptor travels with the entry, so it stays open until the queued
  /// release removed the staged change and the slot of its socket.
  #[cfg(feature = "net")]
  pub(super) static DEFER_RELEASE: DeferQueue<Weak<RefCell<DriverInner>>, DeferredRelease> =
    const { DeferQueue::new() };
  /// Write-interest changes whose loop was borrowed when the writer parked.
  #[cfg(feature = "net")]
  pub(super) static DEFER_INTEREST: DeferQueue<Weak<RefCell<DriverInner>>, DeferredInterest> =
    const { DeferQueue::new() };
}

/// One queued write-interest change: slot and direction.
#[cfg(feature = "net")]
pub(super) struct DeferredInterest {
  /// Slot whose interest the change addresses.
  pub(super) key: ReadyKey,
  /// Whether writable interest is armed (`true`) or disarmed (`false`).
  pub(super) on: bool,
}

/// One queued socket release: slot and descriptor.
#[cfg(feature = "net")]
pub(super) struct DeferredRelease {
  /// Slot the release frees.
  pub(super) key: ReadyKey,
  /// Descriptor that stays open until the release runs.
  pub(super) fd: OwnedFd,
}

/// One socket whose staged change pair has not reached the kernel yet.
///
/// Adoption stages the read and write filter of one socket as adjacent changes,
/// so the entry records the index of the second one: a submitted prefix that
/// covers it consumed the whole pair, while a prefix ending between the two
/// filters leaves the socket unregistered.
#[cfg(feature = "net")]
pub(crate) struct PendingReg {
  /// Slot the two staged filters address.
  pub(crate) key: ReadyKey,
  /// Readiness state to mark once both filters are consumed.
  pub(crate) ready: Rc<SockReady>,
  /// Index of the write filter relative to the front of the staged list.
  ///
  /// Every submission subtracts its consumed prefix from the entries that
  /// remain, so releasing one socket never renumbers the others and a purge
  /// never has to re-derive these indices.
  pub(crate) end_idx: usize,
}

/// Marks the sockets whose staged change pair lies inside `submitted`.
///
/// The markers are written directly through the recorded readiness state, so a
/// turn never decodes the user data of a change and never looks a slot up: the
/// cost is one flag write per fully consumed pair.
///
/// A prefix that ends between the two filters of a pair leaves that pair in the
/// staged tail, which now starts at `submitted`; every surviving entry is
/// renumbered against that new front. Only an empty prefix leaves the indices
/// untouched, because it consumes no change at all.
#[cfg(feature = "net")]
pub(crate) fn mark_pending_prefix(pending_reg_li: &mut Vec<PendingReg>, submitted: usize) {
  if submitted == 0 {
    return;
  }
  let mut done = 0;
  while done < pending_reg_li.len() && pending_reg_li[done].end_idx < submitted {
    pending_reg_li[done].ready.set_registered(true);
    done += 1;
  }
  if done > 0 {
    pending_reg_li.drain(..done);
  }
  for reg in pending_reg_li.iter_mut() {
    // Entries keep stage order, so a pair the prefix did not cover ends at or
    // after the new front; a half-submitted pair ends exactly on it.
    debug_assert!(
      reg.end_idx >= submitted,
      "pending registrations are ordered by their staged index"
    );
    reg.end_idx -= submitted;
  }
}

/// Queues one slot release for the next turn of its owning loop.
#[cfg(feature = "net")]
pub(crate) fn defer_release(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, fd: OwnedFd) {
  DEFER_RELEASE.with(|queue| queue.push(owner.clone(), DeferredRelease { key, fd }));
}

/// Queues one write-interest change for the next turn of its owning loop.
#[cfg(feature = "net")]
pub(crate) fn defer_write_interest(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, on: bool) {
  DEFER_INTEREST.with(|queue| queue.push(owner.clone(), DeferredInterest { key, on }));
}

/// State owned by the loop thread.
///
/// Declared `pub` only because the public `FsBlockHost::Owner` associated type
/// names it; the module itself stays private, so the type is not reachable from
/// outside this crate.
pub struct DriverInner {
  /// `kqueue` descriptor this loop polls and submits on.
  pub(crate) kq_fd: RawFd,
  /// Ring geometry chosen when the loop was created.
  pub(super) cfg: DriverCfg,
  /// Timer-wheel tick that bounds how precisely a wait may end.
  pub(super) timer_tick_ns: u64,
  /// Changes staged by the layers above, submitted on the next turn.
  ///
  /// The consumed prefix stays in place as dead space until the list drains, so
  /// a partial submission advances [`Self::change_head`] instead of shifting the
  /// tail with `Vec::drain`.
  pub(crate) change_li: Vec<kevent64_s>,
  /// Absolute index in [`Self::change_li`] of the first staged change.
  pub(crate) change_head: usize,
  /// Changes tombstoned by a release but not yet compacted out of the tail.
  #[cfg(feature = "net")]
  pub(super) dead_change_cnt: usize,
  /// Staged changes that carry `EV_RECEIPT`.
  ///
  /// A receipt makes the kernel skip the scan of the call that carries it, so
  /// a staged receipt must be flushed on its own before the wait may harvest.
  /// The count turns that probe into an O(1) check instead of a per-turn scan
  /// of the staged tail.
  pub(super) receipt_stage_cnt: usize,
  /// `EVFILT_USER` events this loop has reaped.
  pub(super) wake_event_cnt: u64,
  /// Idle drains of pools owned by this loop.
  pub(super) aux: AuxList,
  /// Wakers a turn collected, kept between turns to avoid allocating.
  #[cfg(any(feature = "net", feature = "watch", feature = "signal"))]
  pub(crate) waker_buf: Vec<Waker>,
  /// Socket-layer state shared with the readiness engine.
  #[cfg(feature = "net")]
  pub(crate) reactor: ReactorInner,
  /// Ready-table key of every descriptor this loop adopted as a socket.
  ///
  /// The watch layer consults this map before it stages a raw-descriptor
  /// knote: an `EV_ADD` on an ident that already carries a socket filter
  /// would silently replace that filter's `udata` and lose the socket
  /// readiness.
  #[cfg(feature = "net")]
  pub(crate) sock_key_by_fd: HashMap<RawFd, ReadyKey>,
  /// Sockets whose staged filter pair has not reached the kernel yet.
  #[cfg(feature = "net")]
  pub(crate) pending_reg_li: Vec<PendingReg>,
  /// Directory, child-process and raw-descriptor watch state.
  #[cfg(feature = "watch")]
  pub(crate) watch: WatchState,
  /// Filesystem mount table watch state.
  #[cfg(feature = "watch")]
  pub(crate) mount: MountState,
  /// Process signal waiters registered on this `kqueue`.
  #[cfg(feature = "signal")]
  pub(crate) signal: SignalState,
}

impl DriverInner {
  /// Whether any socket, path watch, mount watch, or signal filter is active on this loop.
  #[inline]
  pub(super) fn has_kernel_source(&self) -> bool {
    #[cfg(feature = "net")]
    let active = !self.sock_key_by_fd.is_empty();
    #[cfg(not(feature = "net"))]
    let active = false;
    #[cfg(feature = "watch")]
    let active = active || !self.watch.is_empty() || !self.mount.is_empty();
    #[cfg(feature = "signal")]
    let active = active || !self.signal.is_empty();
    active
  }

  /// Number of staged changes the kernel has not consumed yet.
  #[inline]
  pub(crate) fn staged_len(&self) -> usize {
    let live = self.change_li.len() - self.change_head;
    #[cfg(feature = "net")]
    {
      live - self.dead_change_cnt
    }
    #[cfg(not(feature = "net"))]
    {
      live
    }
  }

  /// Forgets the staged list and resets the cursor.
  pub(super) fn clear_staged(&mut self) {
    self.change_li.clear();
    self.change_head = 0;
    self.receipt_stage_cnt = 0;
    #[cfg(feature = "net")]
    {
      self.dead_change_cnt = 0;
    }
  }

  /// Stages one change, keeping the receipt count current.
  ///
  /// The readiness layer is its production caller, while the loop unit tests
  /// stage changes directly even when that layer is not compiled.
  #[cfg(any(feature = "net", test))]
  pub(crate) fn stage_change(&mut self, ev: kevent64_s) {
    self.receipt_stage_cnt += usize::from((ev.flags & EV_RECEIPT) != 0);
    self.change_li.push(ev);
  }

  /// Invalidates one staged change if it still carries `udata`.
  #[cfg(feature = "net")]
  fn tombstone_change(&mut self, idx: usize, udata: u64) {
    let Some(ev) = self.change_li.get_mut(idx) else {
      return;
    };
    if ev.udata == udata {
      ev.udata = DEAD_UDATA;
      self.dead_change_cnt += 1;
    }
  }

  /// Removes every staged change still addressed to `key`.
  ///
  /// A change that never reached the kernel must not outlive its socket: the
  /// descriptor closes right after, so a later adoption that reuses its number
  /// would otherwise inherit a stale `EV_ADD` carrying an old key.
  ///
  /// The changes are only tombstoned here. The tail is compacted once, at the
  /// next submission, so releasing many sockets between two turns costs one
  /// marker write each instead of a full-list memmove or an O(K^2) re-derivation
  /// of every other registration's index.
  #[cfg(feature = "net")]
  pub(crate) fn purge_pending(&mut self, key: ReadyKey) {
    let udata = key.encode();
    let Some(pos) = self.pending_reg_li.iter().position(|reg| reg.key == key) else {
      // No staged registration names `key`; any change that still carries it is
      // stale, so it is invalidated where it sits.
      for idx in self.change_head..self.change_li.len() {
        self.tombstone_change(idx, udata);
      }
      return;
    };
    let end_idx = self.pending_reg_li.remove(pos).end_idx;
    let head = self.change_head;
    // The pair is contiguous and ends at `end_idx`. A pair that an earlier
    // submission split keeps only its write filter, and that survivor is the
    // front of its remaining run; the read filter is then already gone.
    self.tombstone_change(head + end_idx, udata);
    if end_idx > 0
      && self
        .change_li
        .get(head + end_idx - 1)
        .is_some_and(|ev| ev.udata == udata)
    {
      self.tombstone_change(head + end_idx - 1, udata);
    }
    // Lazy `EVFILT_WRITE` registration can also stage changes after initial adoption.
    for idx in (head + end_idx + 1)..self.change_li.len() {
      self.tombstone_change(idx, udata);
    }
  }

  /// Compacts tombstoned changes out of the staged tail.
  ///
  /// Pending indices are relative to [`Self::change_head`], so one forward walk
  /// subtracts the dead changes that precede each registration's write filter,
  /// and one in-place pass drops every tombstone. The two walks are linear and
  /// run at most once per submission, however many sockets were released.
  #[cfg(feature = "net")]
  pub(crate) fn compact_dead_change(&mut self) {
    if self.dead_change_cnt == 0 {
      return;
    }
    let DriverInner {
      change_li,
      change_head,
      pending_reg_li,
      dead_change_cnt,
      receipt_stage_cnt,
      ..
    } = self;
    let head = *change_head;
    let tail_len = change_li.len() - head;
    let mut scan = 0usize;
    let mut removed = 0usize;
    for reg in pending_reg_li.iter_mut() {
      // A restored buffer keeps its registrations in range by construction; the
      // clamp is a purely defensive bound that keeps a stale index from ever
      // reading past the tail.
      reg.end_idx = reg.end_idx.min(tail_len);
      while scan < reg.end_idx {
        if change_li[head + scan].udata == DEAD_UDATA {
          removed += 1;
        }
        scan += 1;
      }
      debug_assert!(
        reg.end_idx >= removed,
        "a pending index never drops below the tombstones before it"
      );
      reg.end_idx -= removed;
    }
    // Every tombstone leaves the list, including the ones after the last
    // pending registration, so the staged receipt count must be reduced by the
    // receipts the compaction pass actually removes. Counting only the scanned
    // prefix would leave a dead receipt keeping the flush probe armed.
    let mut write = head;
    let mut receipt_removed = 0usize;
    for read in head..change_li.len() {
      let ev = change_li[read];
      if ev.udata == DEAD_UDATA {
        receipt_removed += usize::from((ev.flags & EV_RECEIPT) != 0);
      } else {
        change_li[write] = ev;
        write += 1;
      }
    }
    change_li.truncate(write);
    *dead_change_cnt = 0;
    *receipt_stage_cnt -= receipt_removed;
  }

  /// Removes any committed `EVFILT_READ` / `EVFILT_WRITE` filters for `fd`
  /// synchronously so a detached descriptor stops waking the main `kqueue`.
  #[cfg(feature = "net")]
  pub(crate) fn delete_fd_filters(&self, fd: RawFd) {
    let changes = [EVFILT_READ, EVFILT_WRITE].map(|filter| kevent64_s {
      ident: fd as u64,
      filter,
      flags: EV_DELETE | EV_RECEIPT,
      fflags: 0,
      data: 0,
      udata: 0,
      ext: [0; 2],
    });
    let mut receipts = [kevent64_s {
      ident: 0,
      filter: 0,
      flags: 0,
      fflags: 0,
      data: 0,
      udata: 0,
      ext: [0; 2],
    }; 2];
    loop {
      // SAFETY: `changes` and `receipts` hold two initialized `kevent64_s`
      // entries each, and `self.kq_fd` is our open loop kqueue descriptor.
      let res = unsafe {
        kevent64(
          self.kq_fd,
          changes.as_ptr(),
          changes.len() as c_int,
          receipts.as_mut_ptr(),
          receipts.len() as c_int,
          KEVENT_FLAG_NONE,
          ptr::null(),
        )
      };
      if res < 0 && io::Error::last_os_error().raw_os_error() == Some(EINTR) {
        continue;
      }
      break;
    }
  }
}
