#![cfg(all(target_os = "macos", feature = "signal"))]

//! macOS process signal watch built on `kqueue` `EVFILT_SIGNAL`.
//!
//! XNU reports an `EVFILT_SIGNAL` event even while the signal disposition is
//! `SIG_IGN`, so a watch installs `SIG_IGN` for its kinds and reaps them from
//! the loop's single `kqueue` instead of running a signal thread. `SIGCHLD` is
//! the exception: `SIG_IGN` makes the kernel reap children behind `waitpid`'s
//! back, so it gets an empty handler. A process-wide table counts how many
//! drivers armed each kind: the first arm saves the previous `sigaction`, the
//! last release restores it exactly, and a failed open rolls every kind it
//! already armed back before returning.

use std::{
  cell::{Cell, RefCell},
  future::poll_fn,
  io,
  os::fd::RawFd,
  ptr,
  rc::{Rc, Weak},
  task::{Poll, Waker},
};

use hio_posix::signal::{POSIX_SUPPORTED, kind_to_sig, sig_to_kind};
use hio_slab::{SignalPoll, SignalTable};
use hio_trait::{IoError, IoResult, SignalDriver, SignalKind, SignalSet, foreign_handle};
use libc::{
  EBADF, EV_ADD, EV_CLEAR, EV_DELETE, EV_ERROR, EVFILT_SIGNAL, SIG_IGN, c_int, kevent64_s,
  sigaction,
};
use parking_lot::Mutex;

use crate::kqueue::{
  DriverInner, EMPTY_EVENT, EVENT_BATCH_CAP, MacDriver, submit_change_li, submit_change_sync_fd,
};

/// One open arms every acquired kind in a single `kevent64` chunk, so a
/// syscall-level failure can never skip the `EV_DELETE` rollback of kinds
/// installed by an earlier chunk.
const _: () = assert!(SignalKind::COUNT <= EVENT_BATCH_CAP);

/// An open requested no signal at all.
const TXT_EMPTY_SET: &str = "signal set is empty";

/// An open requested a kind macOS cannot deliver.
const TXT_UNSUPPORTED: &str = "signal kind is not supported on macOS";

/// A handle was used with a loop that never opened it.
const TXT_FOREIGN: &str = "signal handle belongs to a different MacDriver";

/// Disposition that makes the kernel ignore a signal while `kqueue` reports it.
const IGNORE_ACTION: libc::sigaction = libc::sigaction {
  sa_sigaction: SIG_IGN,
  sa_mask: 0,
  sa_flags: 0,
};

/// Empty handler installed for `SIGCHLD` while a watch is armed.
///
/// `SIG_IGN` on `SIGCHLD` tells the kernel to discard zombies automatically,
/// which breaks `waitpid` and the process-exit watch; an empty handler keeps
/// the zombie for whoever reaps it while `kqueue` still reports the delivery.
extern "C" fn noop_child(_sig_num: c_int) {}

/// Disposition a watch installs for `kind` while it is armed.
fn arm_action(kind: SignalKind) -> libc::sigaction {
  match kind {
    SignalKind::Child | SignalKind::Continue => libc::sigaction {
      sa_sigaction: noop_child as *const () as libc::sighandler_t,
      sa_mask: 0,
      sa_flags: libc::SA_RESTART,
    },
    _ => IGNORE_ACTION,
  }
}

/// Process-wide arm bookkeeping shared by every driver in this process.
struct GlobalSigState {
  /// Drivers that currently have each kind armed.
  ref_cnt: [usize; SignalKind::COUNT],
  /// Disposition captured by the first arm of each kind.
  prev_action: [Option<libc::sigaction>; SignalKind::COUNT],
}

static GLOBAL_SIG: Mutex<GlobalSigState> = Mutex::new(GlobalSigState {
  ref_cnt: [0; SignalKind::COUNT],
  prev_action: [None; SignalKind::COUNT],
});

/// Builds `EV_DELETE` changes for every kind of `set` without allocating.
///
/// Returns the array and how many leading entries are valid; callers always
/// pass `&li[..cnt]` to the kernel.
fn delete_change_li(set: SignalSet) -> ([kevent64_s; SignalKind::COUNT], usize) {
  let mut li = [EMPTY_EVENT; SignalKind::COUNT];
  // `SignalSet` yields at most `COUNT` kinds, so the zip never truncates.
  let cnt = set
    .iter()
    .zip(li.iter_mut())
    .map(|(kind, slot)| *slot = signal_change(kind, EV_DELETE))
    .count();
  (li, cnt)
}

/// Builds the `kqueue` change that adds or deletes one signal filter.
fn signal_change(kind: SignalKind, flag: u16) -> kevent64_s {
  // `Close` and `Logoff` are rejected before a change is built, so `0` is
  // never reached.
  let ident = kind_to_sig(kind).unwrap_or(0) as u64;
  kevent64_s {
    ident,
    filter: EVFILT_SIGNAL,
    flags: flag,
    fflags: 0,
    data: 0,
    udata: 0,
    ext: [0, 0],
  }
}

/// Arms `kind` process-wide, saving the previous disposition on the first arm.
fn global_acquire(kind: SignalKind) -> IoResult<()> {
  let Some(sig_num) = kind_to_sig(kind) else {
    return Err(IoError::from(io::Error::from(io::ErrorKind::Unsupported)));
  };
  let mut state = GLOBAL_SIG.lock();
  let idx = kind.index();
  if state.ref_cnt[idx] == 0 {
    let action = arm_action(kind);
    let mut prev = libc::sigaction {
      sa_sigaction: 0,
      sa_mask: 0,
      sa_flags: 0,
    };
    // SAFETY: `sig_num` is a valid signal number, `action` is a fully
    // initialized disposition and `prev` is writable storage for the old one.
    let rc = unsafe { sigaction(sig_num, &raw const action, &raw mut prev) };
    if rc < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    state.prev_action[idx] = Some(prev);
  }
  state.ref_cnt[idx] += 1;
  Ok(())
}

/// Releases one process-wide arm, restoring the saved disposition on the last.
fn global_release(kind: SignalKind) {
  let Some(sig_num) = kind_to_sig(kind) else {
    return;
  };
  let mut state = GLOBAL_SIG.lock();
  let idx = kind.index();
  let Some(cnt) = state.ref_cnt[idx].checked_sub(1) else {
    return;
  };
  state.ref_cnt[idx] = cnt;
  if cnt == 0
    && let Some(prev) = state.prev_action[idx].take()
  {
    // SAFETY: `prev` was captured by `sigaction` on this same signal number.
    unsafe {
      sigaction(sig_num, &raw const prev, ptr::null_mut());
    }
  }
}

/// Per-driver signal handles and their local arm counts backed by [`SignalTable`].
pub(crate) struct SignalState {
  /// Shared slot table, generation checks, local arm counts, and pending sets.
  table: SignalTable<c_int>,
}

impl SignalState {
  pub(crate) const fn new() -> Self {
    Self {
      table: SignalTable::new(),
    }
  }

  /// Whether no signal subscription is currently armed on this loop.
  #[inline]
  pub(crate) fn is_empty(&self) -> bool {
    self.table.armed_set().is_empty()
  }

  /// Records one harvested `EVFILT_SIGNAL` delivery on every matching handle;
  /// a fault event lands on the first one that accepts it.
  pub(crate) fn on_event(&mut self, ev: &kevent64_s, out_waker_li: &mut Vec<Waker>) {
    let Some(kind) = sig_to_kind(ev.ident as c_int) else {
      return;
    };
    if ev.flags & EV_ERROR != 0 && ev.data != 0 {
      self
        .table
        .deliver_err(kind, ev.data as c_int, true, out_waker_li);
    } else {
      self.table.deliver_signal(kind, out_waker_li);
    }
  }

  /// Records a rejected `EVFILT_SIGNAL` change on the first matching handle
  /// that accepts a fault.
  pub(crate) fn on_error(&mut self, ev: &kevent64_s, out_waker_li: &mut Vec<Waker>) {
    let Some(kind) = sig_to_kind(ev.ident as c_int) else {
      return;
    };
    self
      .table
      .deliver_err(kind, ev.data as c_int, true, out_waker_li);
  }
}

/// Persistent signal watch opened on one [`MacDriver`].
///
/// Every delivery of a subscribed kind is latched in the backing slot until a
/// wait consumes it, so a signal that arrives between two awaits is not lost.
pub struct MacSignal {
  /// Loop that owns the slot; a dead weak handle means the driver is gone.
  driver: Weak<RefCell<DriverInner>>,
  /// Index of this handle's slot.
  slot_idx: usize,
  /// Generation guarding against a recycled slot.
  gen_tag: u64,
  /// Set once the handle has released its slot.
  closed: Cell<bool>,
}

impl MacSignal {
  /// Idempotently releases the slot, kernel filter and global arm counts.
  ///
  /// `closed` is set only once the slot is gone, so a close that cannot borrow
  /// its driver leaves the handle releasable instead of silently leaking the
  /// registration.
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let Some(owner) = self.driver.upgrade() else {
      // The owning loop shut down and already released every slot.
      self.closed.set(true);
      return;
    };
    let (kq_fd, zero_li, stale) = {
      let Ok(mut inner) = owner.try_borrow_mut() else {
        return;
      };
      let (zero_li, waker) = inner.signal.table.release(self.slot_idx, self.gen_tag);
      self.closed.set(true);
      (inner.kq_fd, zero_li, waker)
    };
    if zero_li.is_empty() {
      // The slot waker leaves the cell borrow before it drops, so its
      // destructor may re-enter the driver.
      drop(stale);
      return;
    }
    // Delete the kernel filter before restoring the disposition, so a delivery
    // between the two steps cannot reach a handler that is no longer armed.
    let (del_li, cnt) = delete_change_li(zero_li);
    let _ = submit_change_sync_fd(kq_fd, &del_li[..cnt]);
    for kind in zero_li {
      global_release(kind);
    }
    // The slot waker leaves the cell borrow before it drops, so its destructor
    // may re-enter the driver after the kernel and global state are settled.
    drop(stale);
  }
}

impl Drop for MacSignal {
  fn drop(&mut self) {
    self.close_inner();
  }
}

/// Rejects a wait on a handle that lost its slot or belongs to another loop.
fn bad_handle() -> IoError {
  IoError::from(io::Error::from_raw_os_error(EBADF))
}

/// Clears the slot waker when a wait is cancelled before it is delivered.
struct WaitGuard {
  /// Loop that owns the slot.
  driver: Weak<RefCell<DriverInner>>,
  /// Slot index of the watched handle.
  slot_idx: usize,
  /// Generation of the watched handle.
  gen_tag: u64,
  /// Waker this guard installed, if any.
  waker: Option<Waker>,
}

impl Drop for WaitGuard {
  fn drop(&mut self) {
    let Some(own) = self.waker.as_ref() else {
      return;
    };
    let Some(owner) = self.driver.upgrade() else {
      return;
    };
    let Ok(mut inner) = owner.try_borrow_mut() else {
      // Assumed invariant: a wait only ends outside a callback borrow, so this
      // defensive path is never taken in practice. If it ever were, the stale
      // waker would stay in the slot until the handle is closed or the next
      // poll replaces it — bounded, unlike a watch slot, which has no idle
      // reclaim.
      return;
    };
    // The waker leaves the cell borrow before it drops, so its destructor may
    // re-enter the driver.
    let stale = inner
      .signal
      .table
      .clear_waker(self.slot_idx, self.gen_tag, own);
    drop(inner);
    drop(stale);
  }
}

impl SignalDriver for MacDriver {
  type Signal = MacSignal;

  fn signal_open(&self, set: SignalSet) -> IoResult<Self::Signal> {
    if set.is_empty() {
      return Err(IoError::invalid_input(TXT_EMPTY_SET));
    }
    if !set.difference(POSIX_SUPPORTED).is_empty() {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::Unsupported,
        TXT_UNSUPPORTED,
      )));
    }
    // Only the kinds absent from every local handle need a new kernel filter
    // and a new process-wide arm.
    let need_arm = {
      let inner = self.inner().borrow();
      inner.signal.table.unarmed_subset(set)
    };
    // Every kind is counted globally first, so the rollback below releases
    // exactly what this open acquired.
    let mut armed = SignalSet::EMPTY;
    let mut arm_err = None;
    for kind in need_arm {
      if let Err(err) = global_acquire(kind) {
        arm_err = Some(err);
        break;
      }
      // From here on the kind is counted globally and must be released on any
      // later failure of this open.
      armed |= kind.as_set();
    }
    // One syscall arms every acquired kind. Receipts carry `ident`, so the
    // walk names exactly the kinds the kernel rejected, and the rollback below
    // only deletes the filters that actually took effect.
    let mut rejected = SignalSet::EMPTY;
    if arm_err.is_none() {
      let mut add_li = [EMPTY_EVENT; SignalKind::COUNT];
      let mut add_cnt = 0;
      for kind in armed {
        add_li[add_cnt] = signal_change(kind, EV_ADD | EV_CLEAR);
        add_cnt += 1;
      }
      let (_, res) = submit_change_li(self.kq_fd(), &add_li[..add_cnt], |ev| {
        if let Some(kind) = sig_to_kind(ev.ident as c_int) {
          rejected |= kind.as_set();
        }
        Ok(())
      });
      if let Err(err) = res {
        // A syscall-level failure consumed nothing, so every acquired kind
        // counts as rejected.
        rejected = armed;
        arm_err = Some(err);
      }
    }
    if let Some(err) = arm_err {
      // A rejected kind holds no filter, so only the accepted rest is deleted;
      // every acquired kind releases its process-wide count.
      let installed = armed.difference(rejected);
      if !installed.is_empty() {
        let kq_fd = self.kq_fd();
        let (del_li, cnt) = delete_change_li(installed);
        let _ = submit_change_sync_fd(kq_fd, &del_li[..cnt]);
      }
      for kind in armed {
        global_release(kind);
      }
      return Err(err);
    }
    let (slot_idx, gen_tag) = self.inner().borrow_mut().signal.table.open(set);
    Ok(MacSignal {
      driver: Rc::downgrade(self.inner()),
      slot_idx,
      gen_tag,
      closed: Cell::new(false),
    })
  }

  async fn signal_next(&self, sig: &Self::Signal) -> IoResult<SignalKind> {
    if sig.closed.get() {
      return Err(bad_handle());
    }
    let Some(owner) = sig.driver.upgrade() else {
      return Err(bad_handle());
    };
    if !Rc::ptr_eq(&owner, self.inner()) {
      return Err(foreign_handle(TXT_FOREIGN));
    }
    drop(owner);
    let mut wait = WaitGuard {
      driver: Weak::clone(&sig.driver),
      slot_idx: sig.slot_idx,
      gen_tag: sig.gen_tag,
      waker: None,
    };
    poll_fn(|cx| {
      // The guard's waker is refreshed before the cell is borrowed, so the
      // replaced waker drops while the driver is still free to be re-entered.
      if !wait
        .waker
        .as_ref()
        .is_some_and(|waker| waker.will_wake(cx.waker()))
      {
        wait.waker = Some(cx.waker().clone());
      }
      let (poll, stale) = {
        let mut inner = self.inner().borrow_mut();
        let (outcome, stale) = inner
          .signal
          .table
          .poll_next(sig.slot_idx, sig.gen_tag, cx.waker());
        let poll = match outcome {
          SignalPoll::Ready(kind) => Poll::Ready(Ok(kind)),
          SignalPoll::Err(code) => {
            Poll::Ready(Err(IoError::from(io::Error::from_raw_os_error(code))))
          }
          SignalPoll::Pending => Poll::Pending,
          SignalPoll::Closed => Poll::Ready(Err(bad_handle())),
        };
        (poll, stale)
      };
      drop(stale);
      poll
    })
    .await
  }

  fn signal_close(&self, sig: Self::Signal) -> IoResult<()> {
    // A handle opened by another loop keeps its slot, kernel filter and arm
    // count there; rejecting the close before `closed` is set leaves the
    // owning loop to release them.
    if !sig.closed.get()
      && sig
        .driver
        .upgrade()
        .is_some_and(|owner| !Rc::ptr_eq(&owner, self.inner()))
    {
      return Err(foreign_handle(TXT_FOREIGN));
    }
    sig.close_inner();
    Ok(())
  }
}

/// Releases every signal still armed on a loop that is shutting down.
///
/// Returns the wakers of the freed handles; the caller drops them after the
/// driver cell borrow ends so their destructors may re-enter the driver.
pub(crate) fn shutdown_signal(inner: &mut DriverInner) -> Vec<Waker> {
  let mut waker_li = Vec::new();
  let armed = inner.signal.table.close_all(&mut waker_li);
  if !armed.is_empty() {
    let kq_fd: RawFd = inner.kq_fd;
    let (del_li, cnt) = delete_change_li(armed);
    let _ = submit_change_sync_fd(kq_fd, &del_li[..cnt]);
    for kind in armed {
      global_release(kind);
    }
  }
  waker_li
}
