#![cfg(all(target_os = "linux", any(feature = "tcp", feature = "uds")))]

//! Multishot accept shared by TCP and Unix-domain listeners.
//!
//! `IORING_ACCEPT_MULTISHOT` submits one accept entry that keeps reporting
//! connections until it is cancelled or fails, so a listener no longer pays one
//! submission per accepted connection. The pump owns one entry per listener,
//! keeps a bounded queue of accepted descriptors and parks the callers on the
//! entry itself.
//!
//! A kernel without the multishot form rejects the entry with `EINVAL`; the
//! entry is then retired and every caller falls back to the single-shot accept
//! of its own protocol layer, which keeps older kernels fully functional.

use std::{
  cell::{Cell, RefCell},
  collections::VecDeque,
  future::Future,
  os::fd::{FromRawFd, OwnedFd},
  pin::Pin,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_slab::{GenSlab, ReadyKey};
use libc::{EINVAL, SOCK_CLOEXEC, SOCK_NONBLOCK};

use crate::{
  net::SharedFd,
  uring::{
    DriverInner, MULTI_READY_MAX,
    abi::{Cqe, IORING_CQE_F_MORE, Sqe},
  },
  waiter::{MultiWaker, defer_parked_accept_drop, release_parked},
};

/// First completion identifier a multishot accept entry may carry.
///
/// The identifier lives below `2^32`, a range no operation slot key can reach
/// because every live slot carries a generation of at least one in its upper
/// word. The low range is split into a 20-bit slot index and a 12-bit
/// generation, so a recycled slot never accepts a stale completion. A listener
/// that exhausts either field falls back to single-shot accept instead of
/// folding onto another identifier.
pub(crate) const UDATA_ACCEPT_BASE: u64 = 1 << 20;

/// Highest completion identifier a multishot accept entry may carry.
pub(crate) const UDATA_ACCEPT_MAX: u64 = u32::MAX as u64;

/// Bits an accept identifier reserves for the slot index.
const ACCEPT_IDX_BIT: u32 = 20;

/// Slot index field mask of an accept identifier.
const ACCEPT_IDX_MAX: u32 = (1 << ACCEPT_IDX_BIT) - 1;

/// Generation field mask of an accept identifier.
const ACCEPT_GEN_MAX: u32 = (1 << (u32::BITS - ACCEPT_IDX_BIT)) - 1;

/// Packs one slot key into the accept identifier range.
///
/// Reports `None` when the slot index or generation outgrew its field; the
/// caller then retires the entry and lets the listener use single-shot accept.
#[inline]
fn accept_udata(key: ReadyKey) -> Option<u64> {
  (key.idx <= ACCEPT_IDX_MAX && key.r#gen <= ACCEPT_GEN_MAX && key.r#gen != 0)
    .then(|| (u64::from(key.r#gen) << ACCEPT_IDX_BIT) | u64::from(key.idx))
}

/// Unpacks an accept identifier written by [`accept_udata`].
#[inline]
fn accept_key(user_data: u64) -> ReadyKey {
  ReadyKey::new(
    (user_data as u32) & ACCEPT_IDX_MAX,
    ((user_data >> ACCEPT_IDX_BIT) as u32) & ACCEPT_GEN_MAX,
  )
}

/// One multishot accept entry owned by a listener.
pub(crate) struct MultiAccept {
  /// Listening descriptor, kept open for as long as the entry is live.
  pub(crate) fd: SharedFd,
  /// Fixed-table index of the listener, when it owns one.
  fixed_idx: Option<u32>,
  /// Connections the kernel accepted that no caller has taken yet.
  ready_li: VecDeque<OwnedFd>,
  /// Callers parked for the next connection.
  pub(crate) waker: MultiWaker,
  /// Whether the multishot entry is currently in the ring.
  pub(crate) armed: bool,
  /// Whether the kernel rejected the multishot form for this listener.
  pub(crate) retired: bool,
  /// Whether the entry is waiting for the completion of our own cancel.
  cancelling: bool,
}

impl MultiAccept {
  /// Whether the entry still needs an arm entry in the ring.
  #[inline]
  fn wants_arm(&self) -> bool {
    !self.armed && !self.retired && !self.cancelling && self.ready_li.len() < MULTI_READY_MAX
  }
}

/// What one parked accept caller observed.
pub(crate) enum MultiAcceptOutcome {
  /// The kernel accepted one connection.
  Conn(OwnedFd),
  /// This listener has no multishot accept; the caller uses single-shot.
  Unsupported,
  /// The listener closed while the caller was parked.
  Closed,
}

impl DriverInner {
  /// Stores a multishot entry for `fd` and queues its arm.
  fn open_multi_accept(&mut self, fd: SharedFd, fixed_idx: Option<u32>) -> Option<(ReadyKey, u64)> {
    let key = self.accept_slab.insert(MultiAccept {
      fd,
      fixed_idx,
      ready_li: VecDeque::new(),
      waker: MultiWaker::new(),
      armed: false,
      retired: false,
      cancelling: false,
    });
    let Some(user_data) = accept_udata(key) else {
      // The index or generation outgrew the identifier; a single-shot accept
      // stays correct, while folding two listeners onto one tag would not.
      if let Some(entry) = self.accept_slab.remove(key) {
        drop(entry.fd.release_in(&mut self.fd_slab));
      }
      return None;
    };
    self.accept_need_arm_li.push(key);
    Some((key, user_data))
  }

  /// Removes the entry of `fd`, cancels its kernel operation and hands back its
  /// parked wakers so the caller wakes them outside this borrow.
  pub(crate) fn drop_multi_accept(&mut self, slot: u32) -> Vec<Waker> {
    if self.accept_slab.is_empty() {
      return Vec::new();
    }
    let Some(key) = self
      .accept_slab
      .iter()
      .find_map(|(key, entry)| entry.fd.eq_slot(slot).then_some(key))
    else {
      return Vec::new();
    };
    let Some(entry) = self.accept_slab.remove(key) else {
      return Vec::new();
    };
    if entry.armed {
      // The identifier names no other live entry, and the generation in its
      // key rejects the completion once the slot is reused, so it can only
      // reach this one.
      self
        .cancel_li
        .push(accept_udata(key).expect("live accept entry fits its identifier"));
    }
    // The entry leaves the slab, so its reference is released into the driver
    // table here instead of dropping a value that would borrow it again.
    let MultiAccept { fd, mut waker, .. } = entry;
    let mut out = Vec::new();
    waker.drain(&mut out);
    drop(fd.release_in(&mut self.fd_slab));
    out
  }

  /// Arms every multishot entry the dirty queue still names.
  ///
  /// The kernel only accepts a listener once, so the pump skips an entry that
  /// is already armed or paused and stages at most one entry per listener.
  pub(crate) fn pump_multi_accept(&mut self) {
    if self.accept_need_arm_li.is_empty() {
      return;
    }
    if self.ring.sq_free() == 0 {
      let _ = self.ring.submit_and_wait(0, Some(Duration::ZERO));
    }
    let DriverInner {
      accept_slab,
      accept_need_arm_li,
      ring,
      ..
    } = self;
    while !accept_need_arm_li.is_empty() {
      let key = accept_need_arm_li[0];
      let Some(entry) = accept_slab.get(key) else {
        accept_need_arm_li.swap_remove(0);
        continue;
      };
      if !entry.wants_arm() {
        accept_need_arm_li.swap_remove(0);
        continue;
      }
      if ring.sq_free() == 0 {
        break;
      }
      let sqe = Sqe::prep_accept_multi(
        entry.fd.as_raw_fd(),
        SOCK_NONBLOCK | SOCK_CLOEXEC,
        accept_udata(key).expect("live accept entry fits its identifier"),
      )
      .with_maybe_fixed(entry.fixed_idx);
      if ring.push_sqe(sqe).is_err() {
        break;
      }
      if let Some(entry) = accept_slab.get_mut(key) {
        entry.armed = true;
      }
      accept_need_arm_li.swap_remove(0);
    }
  }
}

/// Applies one multishot accept completion to its entry.
///
/// Reports whether the completion named a live entry, so the loop counts it as
/// harvested work. An entry removed by a close still receives its final
/// completions; a landed descriptor then has no owner and closes here instead
/// of leaking.
pub(crate) fn apply_completion(
  accept_slab: &mut GenSlab<MultiAccept>,
  need_arm_li: &mut Vec<ReadyKey>,
  cancel_li: &mut Vec<u64>,
  cqe: Cqe,
  waker_li: &mut Vec<Waker>,
) -> bool {
  let key = accept_key(cqe.user_data);
  let Some(entry) = accept_slab.get_mut(key) else {
    if cqe.res >= 0 {
      // SAFETY: the completion opened this descriptor and no entry owns it, so
      // this value is its only owner.
      unsafe { drop(OwnedFd::from_raw_fd(cqe.res)) };
    }
    return false;
  };
  let was_cancelling = entry.cancelling;
  if cqe.flag & IORING_CQE_F_MORE == 0 {
    // The kernel ended this entry, so no cancel can still be outstanding, even
    // when this last completion reported an accepted connection. Clearing the
    // pause here keeps `wants_arm` recoverable instead of wedging the entry.
    entry.armed = false;
    entry.cancelling = false;
    // A caller may re-arm it once the kernel is done with the entry.
    need_arm_li.push(key);
  }
  if cqe.res >= 0 {
    // SAFETY: the completion reports a descriptor this accept just opened, and
    // the entry becomes its only owner.
    entry
      .ready_li
      .push_back(unsafe { OwnedFd::from_raw_fd(cqe.res) });
    entry.waker.drain(waker_li);
    if entry.ready_li.len() >= MULTI_READY_MAX && entry.armed {
      // Bound the queue: stop accepting until a caller drains a connection.
      entry.armed = false;
      entry.cancelling = true;
      cancel_li.push(accept_udata(key).expect("live accept entry fits its identifier"));
    }
    return true;
  }
  if -cqe.res == EINVAL {
    // This kernel has no multishot accept; every parked caller falls back.
    entry.retired = true;
    entry.waker.drain(waker_li);
  } else if was_cancelling {
    // Our own backpressure cancel ended the entry; a drained caller re-arms it.
    entry.cancelling = false;
  } else {
    // Any other terminal error means the kernel ended the entry; the
    // single-shot path reports the listener's real state.
    entry.retired = true;
    entry.waker.drain(waker_li);
  }
  true
}

/// Future that yields the next connection one listener accepts.
///
/// The first poll joins (or opens) the listener's multishot entry, every later
/// poll either takes a queued connection or parks on the entry. The entry holds
/// the only copy of the listener descriptor that outlives a close, so dropping
/// this future never leaves a descriptor open.
pub(crate) struct MultiAcceptWait<'a> {
  /// Loop that owns the listener and its entries.
  driver: &'a Rc<RefCell<DriverInner>>,
  /// Listening descriptor shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the listener, when it owns one.
  fixed_idx: Option<u32>,
  /// Handle-cached accept identifier, so a later future resolves in O(1).
  cache: &'a Cell<u64>,
  /// Whether this future already created or joined the entry.
  joined: bool,
  /// Slot key of the entry this future joined.
  key: Option<ReadyKey>,
  /// Token of this caller's waker in the entry, removed when it is dropped.
  parked: Option<u64>,
}

impl<'a> MultiAcceptWait<'a> {
  /// Builds a wait for the next connection of `fd`.
  #[inline]
  pub(crate) fn new(
    driver: &'a Rc<RefCell<DriverInner>>,
    fd: SharedFd,
    fixed_idx: Option<u32>,
    cache: &'a Cell<u64>,
  ) -> Self {
    Self {
      driver,
      fd,
      fixed_idx,
      cache,
      joined: false,
      key: None,
      parked: None,
    }
  }
}

impl Future for MultiAcceptWait<'_> {
  type Output = MultiAcceptOutcome;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // SAFETY: every field of this future is `Unpin`, so the pinned reference
    // is projected back into an ordinary mutable one.
    let this = self.get_mut();
    let mut inner = this.driver.borrow_mut();
    let key = match this.key {
      Some(key) => key,
      None => match resolve_entry(&inner, this.cache.get(), &this.fd) {
        Some(key) => key,
        None if !this.joined => {
          this.joined = true;
          let fd = this.fd.clone_in(&mut inner);
          match inner.open_multi_accept(fd, this.fixed_idx) {
            Some((key, user_data)) => {
              this.cache.set(user_data);
              key
            }
            None => return Poll::Ready(MultiAcceptOutcome::Unsupported),
          }
        }
        // A close removed the entry while this caller was parked.
        None => return Poll::Ready(MultiAcceptOutcome::Closed),
      },
    };
    this.key = Some(key);
    let mut rearm = false;
    let mut ready = None;
    {
      let Some(entry) = inner.accept_slab.get_mut(key) else {
        this.parked = None;
        return Poll::Ready(MultiAcceptOutcome::Closed);
      };
      if let Some(conn) = entry.ready_li.pop_front() {
        rearm = entry.wants_arm();
        ready = Some(conn);
      } else if entry.retired {
        this.parked = None;
        return Poll::Ready(MultiAcceptOutcome::Unsupported);
      }
    }
    if rearm {
      inner.accept_need_arm_li.push(key);
    }
    if let Some(conn) = ready {
      this.parked = None;
      return Poll::Ready(MultiAcceptOutcome::Conn(conn));
    }
    let Some(entry) = inner.accept_slab.get_mut(key) else {
      this.parked = None;
      return Poll::Ready(MultiAcceptOutcome::Closed);
    };
    entry.waker.park_next(&mut this.parked, cx.waker());
    Poll::Pending
  }
}

/// Resolves the entry of `fd`, preferring the handle's cached key.
fn resolve_entry(inner: &DriverInner, cached: u64, fd: &SharedFd) -> Option<ReadyKey> {
  if cached != 0 {
    let key = accept_key(cached);
    if inner
      .accept_slab
      .get(key)
      .is_some_and(|entry| entry.fd.eq_slot(fd.slot()))
    {
      return Some(key);
    }
  }
  inner
    .accept_slab
    .iter()
    .find_map(|(key, entry)| entry.fd.eq_slot(fd.slot()).then_some(key))
}

impl Drop for MultiAcceptWait<'_> {
  fn drop(&mut self) {
    let Some(token) = self.parked.take() else {
      return;
    };
    let Some(key) = self.key else {
      return;
    };
    release_parked(
      self.driver,
      key,
      token,
      |inner, key| inner.accept_slab.get_mut(key).map(|entry| &mut entry.waker),
      defer_parked_accept_drop,
    );
  }
}

#[cfg(all(test, not(miri)))]
#[path = "../tests/unit/accept.rs"]
mod test;
