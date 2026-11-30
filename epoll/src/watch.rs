#![cfg(all(target_os = "linux", feature = "watch"))]

//! `epoll` watch layer: directory, process-exit and raw-descriptor waits.
//!
//! Every watch rides on the single `epoll` descriptor owned by [`EpollDriver`],
//! so no background watcher thread exists. A watch registers its descriptor
//! with `EPOLLONESHOT` under a token tagged with
//! [`WATCH_TAG_BIT`](crate::epoll::WATCH_TAG_BIT); the readiness loop resolves
//! the token back to its slot, records the ready bits and wakes the parked
//! future. The guard around one registration deletes the interest when the
//! future completes or is dropped, always before the caller-owned descriptor
//! can close.

use std::{
  future::poll_fn,
  io,
  os::fd::{AsRawFd, RawFd},
  rc::Rc,
  task::{Poll, Waker},
};

use hio_linux_sys::watch::{
  LinuxDirWatch, decode_poll_ready, drive_dir_watch, open_pidfd, raw_poll_mask, reap_pidfd,
  try_reap_pid,
};
use hio_slab::{GEN_MAX, GenSlab, ReadyKey};
use hio_trait::{
  DirEvent, IoError, IoResult, PathView, ProcExitStatus, RawPollKind, RawPollReady, WatchDriver,
  WatchFilter,
};
use libc::{EBADF, EPOLLIN, EPOLLONESHOT, ESRCH};

use crate::epoll::{EpollDriver, WATCH_TAG_BIT, defer_watch_release};

/// Compile-time proof that the largest tagged token stays below [`u64::MAX`].
///
/// [`GenSlab`] hands out indices below `u32::MAX` (the next handout panics) and
/// generations up to [`GEN_MAX`], so the widest token is
/// `2^63 + (2^31 - 1) * 2^32 + (2^32 - 2) = 2^64 - 2`.
const _: () = assert!(
  (WATCH_TAG_BIT | ((GEN_MAX as u64) << 32) | ((u32::MAX - 1) as u64)) != u64::MAX,
  "a watch token must never collide with the wake user value"
);

/// Error reported once the registration behind a wait is gone.
#[inline]
fn closed_error() -> IoError {
  IoError::from(io::Error::from_raw_os_error(EBADF))
}

/// One registered watch wait.
pub(crate) struct WatchSlot {
  /// Readiness bits the kernel reported.
  event_mask: u32,
  /// Whether an event landed for this slot.
  ready: bool,
  /// Task waiting on this slot.
  pub(crate) waker: Option<Waker>,
}

impl WatchSlot {
  /// A slot that observed no readiness yet.
  const fn new() -> Self {
    Self {
      event_mask: 0,
      ready: false,
      waker: None,
    }
  }
}

/// Per-driver watch table routed from `epoll` events matching
/// [`WATCH_TAG_BIT`](crate::epoll::WATCH_TAG_BIT).
///
/// Slots are dense and generation tagged: a token names its slot index and the
/// generation that slot held when the token was handed out, so a late kernel
/// event for a released interest can never revive the next registration at the
/// same index.
pub(crate) struct WatchState {
  /// Live and free slots, keyed by index and generation.
  slab: GenSlab<WatchSlot>,
}

impl WatchState {
  /// Empty watch table that opens its first slot on demand.
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      slab: GenSlab::new(),
    }
  }

  /// Reserves one free tagged token.
  ///
  /// The guard keeps the highest slot index below `u32::MAX`, so a token can
  /// never reach the `u64::MAX` the wake event uses even at the generation
  /// ceiling. Reaching the limit needs four billion live-or-recycled slots, so
  /// the panic is unreachable in practice.
  fn alloc(&mut self) -> u64 {
    assert!(
      self.slab.slot_cnt() < u32::MAX as usize,
      "watch slot index would collide with the wake user value"
    );
    WATCH_TAG_BIT | self.slab.insert(WatchSlot::new()).encode()
  }

  /// Unpacks the slot key a tagged token names.
  #[inline]
  fn key_of(token: u64) -> Option<ReadyKey> {
    (token & WATCH_TAG_BIT != 0).then(|| ReadyKey::decode(token & !WATCH_TAG_BIT))
  }

  /// Borrows the live slot named by `token`.
  fn slot_mut(&mut self, token: u64) -> Option<&mut WatchSlot> {
    self.slab.get_mut(Self::key_of(token)?)
  }

  /// Records one readiness report and wakes the parked task.
  pub(crate) fn on_event(&mut self, token: u64, event_mask: u32, out_waker_li: &mut Vec<Waker>) {
    let Some(slot) = self.slot_mut(token) else {
      return;
    };
    slot.event_mask |= event_mask;
    slot.ready = true;
    if let Some(waker) = slot.waker.take() {
      out_waker_li.push(waker);
    }
  }

  /// Releases the live slot named by `token`, returning it for a drop outside
  /// the caller's loop borrow.
  ///
  /// A token whose generation no longer matches names a released slot and is
  /// rejected without touching the current registration.
  pub(crate) fn remove(&mut self, token: u64) -> Option<WatchSlot> {
    self.slab.remove(Self::key_of(token)?)
  }
}

/// Registration of one descriptor, removed when the wait ends.
struct PollGuard<'a> {
  /// Loop that owns the registration.
  driver: &'a EpollDriver,
  /// Tagged token of the registration.
  token: u64,
  /// Descriptor registered with the loop.
  fd: RawFd,
}

impl Drop for PollGuard<'_> {
  fn drop(&mut self) {
    // The slot and its waker leave the borrow before the removal syscall, so a
    // waker destructor cannot observe a borrowed loop.
    let inner_rc = self.driver.inner();
    let Ok(mut inner) = inner_rc.try_borrow_mut() else {
      // A future dropped from inside one of the loop's own completions cannot
      // borrow it here; the registration is released on the next turn instead
      // of panicking on a re-entrant borrow.
      defer_watch_release(Rc::downgrade(inner_rc), self.token, self.fd);
      return;
    };
    let stale = inner.watch.remove(self.token);
    inner.unregister_fd(self.fd);
    drop(inner);
    drop(stale);
  }
}

/// Waits once on `fd` for `interest` and reports the ready bits.
async fn poll_fd_once(driver: &EpollDriver, fd: RawFd, interest: u32) -> IoResult<u32> {
  // The token is reserved and the descriptor registered under one borrow, so
  // the slot cannot be handed to another registration in between.
  let (token, register_res) = {
    let mut inner = driver.inner().borrow_mut();
    let token = inner.watch.alloc();
    let register_res = inner.register_fd(fd, token, interest | EPOLLONESHOT as u32);
    (token, register_res)
  };
  if let Err(err) = register_res {
    let stale = driver.inner().borrow_mut().watch.remove(token);
    drop(stale);
    return Err(err);
  }
  let guard = PollGuard { driver, token, fd };
  // The waker this wait last installed. A slot holds one waker, so the wait
  // keeps its own copy: the shortcut below may only keep a waker this closure
  // put there, never one another wait installed, whose guard could not clear
  // it without hitting the same-task indistinguishability of `will_wake`.
  let mut parked: Option<Waker> = None;
  let event_mask = poll_fn(|cx| {
    let (poll, stale) = {
      let mut inner = driver.inner().borrow_mut();
      let Some(slot) = inner.watch.slot_mut(token) else {
        return Poll::Ready(Err(closed_error()));
      };
      if slot.ready {
        return Poll::Ready(Ok(slot.event_mask));
      }
      // Keep the parked waker while it is our own install and it still wakes
      // this task, so an idle re-poll neither clones nor drops a waker. Any
      // foreign waker is replaced by one of ours, so the registration always
      // belongs to a live waiter.
      let same_waker = parked.is_some()
        && slot
          .waker
          .as_ref()
          .is_some_and(|waker| waker.will_wake(cx.waker()));
      let stale = if same_waker {
        None
      } else {
        let mine = cx.waker().clone();
        parked = Some(mine.clone());
        slot.waker.replace(mine)
      };
      (Poll::Pending, stale)
    };
    drop(stale);
    poll
  })
  .await;
  drop(guard);
  event_mask
}

impl WatchDriver for EpollDriver {
  type DirWatch = LinuxDirWatch;
  type WatchRawHandle = RawFd;

  fn dir_watch_open(&self, path: PathView<'_>, filter: WatchFilter) -> IoResult<Self::DirWatch> {
    self.inotify_mux()?.add_watch(path, filter)
  }

  async fn dir_watch_next(
    &self,
    watch: &Self::DirWatch,
    out_li: &mut Vec<DirEvent>,
  ) -> IoResult<usize> {
    drive_dir_watch(watch, out_li, || async {
      poll_fd_once(self, watch.raw_fd(), EPOLLIN as u32).await?;
      Ok(())
    })
    .await
  }

  fn dir_watch_close(&self, watch: Self::DirWatch) -> IoResult<()> {
    watch.close();
    drop(watch);
    Ok(())
  }

  async fn proc_wait_exit(&self, pid: u32) -> IoResult<ProcExitStatus> {
    let fd = match open_pidfd(pid) {
      Ok(fd) => fd,
      Err(err) => {
        if err.raw_os_error() == Some(ESRCH)
          && let Some(status) = try_reap_pid(pid)?
        {
          return Ok(status);
        }
        return Err(err);
      }
    };
    loop {
      if let Some(status) = reap_pidfd(fd.as_raw_fd(), pid)? {
        return Ok(status);
      }
      poll_fd_once(self, fd.as_raw_fd(), EPOLLIN as u32).await?;
    }
  }

  async fn raw_fd_wait(
    &self,
    handle: Self::WatchRawHandle,
    kind: RawPollKind,
  ) -> IoResult<RawPollReady> {
    if handle < 0 {
      return Err(closed_error());
    }
    // `epoll_ctl` reports `EBADF` itself, so no extra `fcntl` probe is needed.
    let event_mask = poll_fd_once(self, handle, raw_poll_mask(kind)).await?;
    // The shared decoder reads poll masks, and `epoll` reports the same bit
    // values, so one translation serves both Linux loops.
    Ok(decode_poll_ready(event_mask))
  }
}

#[cfg(test)]
#[path = "../tests/unit/watch.rs"]
mod test;
