#![cfg(all(target_os = "linux", feature = "tcp"))]

//! Shared state machine of the multishot managed receive pumps.
//!
//! A stream receive and a datagram `recvmsg` queue different payloads -- one
//! hands out blocks the kernel selected from a provided ring, the other copies
//! every datagram into a pooled rental -- but they park callers on one kernel
//! entry, join or open that entry on the first poll, and retire it through the
//! same bookkeeping. This module owns that skeleton; [`crate::recvm`] and
//! [`crate::udp::recvmsg`] supply the entry and the caller outcome through
//! [`MultiShotEntry`] and [`MultiShotPump`].

use std::{
  cell::{Cell, RefCell},
  future::Future,
  marker::PhantomData,
  pin::Pin,
  rc::{Rc, Weak},
  sync::atomic::{AtomicU32, Ordering},
  task::{Context, Poll, Waker},
  time::Duration,
};

use hio_slab::{GenSlab, ReadyKey, Slab};

use crate::{
  bufring::PbufRing,
  net::SharedFd,
  uring::{DriverInner, abi::Sqe, inner::FdEntry, ring::RawRing},
  waiter::MultiWaker,
};

/// Action the close path takes on one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropState {
  /// Nothing is in the kernel, so the entry retires immediately.
  Retire,
  /// The kernel still owns the entry, so one cancel must be queued.
  Cancel,
  /// The kernel still owns the entry and a cancel is already in flight.
  Wait,
}

/// Classifies the entry for the close path and records a queued cancel.
#[inline]
pub(crate) fn close_state(armed: bool, cancelling: &mut bool) -> DropState {
  if !armed {
    DropState::Retire
  } else if *cancelling {
    DropState::Wait
  } else {
    *cancelling = true;
    DropState::Cancel
  }
}

/// One protocol's multishot entry, as the shared skeleton sees it.
///
/// The implementation keeps its own payload, ready queue and extra flags; the
/// skeleton only names the operations it drives.
pub(crate) trait MultiShotEntry: 'static {
  /// One queued outcome a caller may take.
  type Item;
  /// Value the caller's future resolves to.
  type Outcome;

  /// Whether this entry serves `fd` and `pbuf`.
  fn entry_serves(&self, fd: &SharedFd, pbuf: &Rc<PbufRing>) -> bool;

  /// Whether this entry is bound to descriptor slot `slot`.
  fn entry_owns_slot(&self, slot: u32) -> bool;

  /// Whether the connection closed and the entry waits for its last completion.
  fn entry_closing(&self) -> bool;

  /// Takes the next queued item, if a caller has not taken it yet.
  fn take_item(&mut self) -> Option<Self::Item>;

  /// Outcome an idle poll reports, or `None` to park.
  fn idle(&self) -> Option<Self::Outcome>;

  /// Whether the entry needs an arm entry in the ring.
  fn arm_wanted(&self) -> bool;

  /// Waker list of the callers parked on this entry.
  fn parked_waker(&mut self) -> &mut MultiWaker;

  /// Marks the entry as closed and takes its descriptor reference.
  fn begin_close(&mut self) -> Option<SharedFd>;

  /// Drops the queued items and moves every parked waker into `out`.
  fn clear_ready(&mut self, out: &mut Vec<Waker>);

  /// Classifies the entry for the close path.
  fn close_state(&mut self) -> DropState;

  /// Builds the arm entry, or `None` when the descriptor is already gone.
  fn build_arm(&mut self, key: ReadyKey) -> Option<Sqe>;

  /// Records that the arm entry reached the ring.
  fn set_armed(&mut self);

  /// Wraps one queued item into the caller outcome.
  fn wrap_item(item: Self::Item) -> Self::Outcome;
}

/// One protocol's driver-side operations the shared skeleton drives.
pub(crate) trait MultiShotPump: 'static {
  /// Entry type owned by the protocol.
  type Entry: MultiShotEntry<Outcome = Self::Outcome>;
  /// Value the caller's future resolves to.
  type Outcome;

  /// Whether the loop retired the multishot form for every handle.
  fn form_off(inner: &DriverInner) -> bool;

  /// Outcome a caller observes when the form is off and no entry can open.
  fn off_outcome() -> Option<Self::Outcome>;

  /// Resolves the entry of `fd` and `pbuf`, preferring the handle cache.
  fn resolve(
    inner: &DriverInner,
    cached: u64,
    fd: &SharedFd,
    pbuf: &Rc<PbufRing>,
  ) -> Option<ReadyKey>;

  /// Whether another pool already owns an entry of `fd`.
  fn entry_holds(inner: &DriverInner, fd: &SharedFd) -> bool;

  /// Stores a new entry and queues its arm.
  fn open(
    inner: &mut DriverInner,
    fd: SharedFd,
    fixed_idx: Option<u32>,
    pbuf: Rc<PbufRing>,
  ) -> ReadyKey;

  /// Queues the arm of `key` for the next pump.
  fn queue_arm(inner: &mut DriverInner, key: ReadyKey);

  /// Looks up one entry under the driver borrow.
  fn entry_mut(inner: &mut DriverInner, key: ReadyKey) -> Option<&mut Self::Entry>;

  /// Packs `key` into the identifier a handle caches.
  fn pack(key: ReadyKey) -> u64;

  /// Whether a queued item lets the entry arm again.
  fn arm_on_pop(entry: &Self::Entry, off: bool) -> bool;

  /// Arm decision and optional outcome when nothing is queued.
  fn empty(entry: &mut Self::Entry, off: bool) -> (bool, Option<Self::Outcome>);

  /// Outcome reported when another pool owns the entry.
  fn busy_outcome() -> Self::Outcome;

  /// Outcome reported when the entry disappeared under the caller.
  fn closed_outcome() -> Self::Outcome;

  /// Removes one parked caller from its entry, outside the driver borrow.
  fn unpark(driver: &Rc<RefCell<DriverInner>>, key: ReadyKey, token: u64);
}

/// Future that yields the next outcome of one handle's multishot entry.
///
/// The first poll joins (or opens) the entry, every later poll either takes a
/// queued outcome or parks on the entry. Dropping this future leaves the armed
/// entry alive, so data the kernel already selected still reaches the next
/// caller instead of being lost.
pub(crate) struct MultiShotWait<'a, P: MultiShotPump> {
  /// Loop that owns the handle and its entries.
  driver: &'a Rc<RefCell<DriverInner>>,
  /// Descriptor shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the handle, when it owns one.
  fixed_idx: Option<u32>,
  /// Ring the kernel selects blocks from.
  pbuf: Rc<PbufRing>,
  /// Handle-cached entry identifier, so a later future resolves in O(1).
  cache: &'a Cell<u64>,
  /// Whether this future already created or joined the entry.
  joined: bool,
  /// Slot key of the entry this future joined.
  key: Option<ReadyKey>,
  /// Token of this caller's waker in the entry, removed when it is dropped.
  parked: Option<u64>,
  /// Protocol marker; both markers are zero-sized and never pinned themselves.
  protocol: PhantomData<fn() -> P>,
}

impl<'a, P: MultiShotPump> MultiShotWait<'a, P> {
  /// Builds a wait for the next outcome of `fd`.
  #[inline]
  pub(crate) fn new(
    driver: &'a Rc<RefCell<DriverInner>>,
    fd: SharedFd,
    fixed_idx: Option<u32>,
    pbuf: Rc<PbufRing>,
    cache: &'a Cell<u64>,
  ) -> Self {
    Self {
      driver,
      fd,
      fixed_idx,
      pbuf,
      cache,
      joined: false,
      key: None,
      parked: None,
      protocol: PhantomData,
    }
  }
}

impl<P: MultiShotPump> Future for MultiShotWait<'_, P> {
  type Output = P::Outcome;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let mut inner = this.driver.borrow_mut();
    let off = P::form_off(&inner);
    let key = match this.key {
      Some(key) => key,
      None => {
        // No entry is opened once the loop retired the form; the caller falls
        // back to the single-shot path for this call and every later one.
        if off && let Some(out) = P::off_outcome() {
          return Poll::Ready(out);
        }
        match P::resolve(&inner, this.cache.get(), &this.fd, &this.pbuf) {
          Some(key) => key,
          None if !this.joined => {
            // A second pool may already have armed this handle; two multishot
            // entries on one descriptor would compete for the same stream.
            if P::entry_holds(&inner, &this.fd) {
              return Poll::Ready(P::busy_outcome());
            }
            this.joined = true;
            let fd = this.fd.clone_in(&mut inner);
            let key = P::open(&mut inner, fd, this.fixed_idx, Rc::clone(&this.pbuf));
            this.cache.set(P::pack(key));
            key
          }
          // A close removed the entry while this caller was parked.
          None => return Poll::Ready(P::closed_outcome()),
        }
      }
    };
    this.key = Some(key);
    let (arm, ready) = {
      let Some(entry) = P::entry_mut(&mut inner, key) else {
        this.parked = None;
        return Poll::Ready(P::closed_outcome());
      };
      if entry.entry_closing() {
        this.parked = None;
        return Poll::Ready(P::closed_outcome());
      }
      match entry.take_item() {
        Some(item) => (
          P::arm_on_pop(entry, off),
          Some(<P::Entry as MultiShotEntry>::wrap_item(item)),
        ),
        None => match entry.idle() {
          Some(out) => (false, Some(out)),
          None => P::empty(entry, off),
        },
      }
    };
    if arm {
      P::queue_arm(&mut inner, key);
    }
    if let Some(out) = ready {
      this.parked = None;
      return Poll::Ready(out);
    }
    let Some(entry) = P::entry_mut(&mut inner, key) else {
      this.parked = None;
      return Poll::Ready(P::closed_outcome());
    };
    entry.parked_waker().park_next(&mut this.parked, cx.waker());
    Poll::Pending
  }
}

impl<P: MultiShotPump> Drop for MultiShotWait<'_, P> {
  fn drop(&mut self) {
    let Some(token) = self.parked.take() else {
      return;
    };
    let Some(key) = self.key else {
      return;
    };
    P::unpark(self.driver, key, token);
  }
}

/// Resolves the entry of `fd` and `pbuf` in `slab`, preferring the cached key.
#[inline]
pub(crate) fn resolve_entries<E: MultiShotEntry>(
  slab: &GenSlab<E>,
  cached: u64,
  base: u64,
  fd: &SharedFd,
  pbuf: &Rc<PbufRing>,
) -> Option<ReadyKey> {
  if cached != 0 {
    let key = ReadyKey::decode(cached & !base);
    if slab
      .get(key)
      .is_some_and(|entry| entry.entry_serves(fd, pbuf))
    {
      return Some(key);
    }
  }
  slab
    .iter()
    .find_map(|(key, entry)| entry.entry_serves(fd, pbuf).then_some(key))
}

/// Stores a new entry and queues its arm.
#[inline]
pub(crate) fn open_entry<E>(
  slab: &mut GenSlab<E>,
  need_arm_li: &mut Vec<ReadyKey>,
  entry: E,
) -> ReadyKey {
  let key = slab.insert(entry);
  need_arm_li.push(key);
  key
}

/// Removes every entry bound to `slot` and hands back its parked wakers.
///
/// An armed entry stays listed until the kernel reports its last completion, so
/// teardown never unregisters the provided ring under a live request. A disarmed
/// entry retires at once, because no completion can arrive to retire it.
pub(crate) fn drop_entries<E: MultiShotEntry>(
  slab: &mut GenSlab<E>,
  fd_slab: &mut Slab<FdEntry>,
  cancel_li: &mut Vec<u64>,
  slot: u32,
  cancel_key: impl Fn(ReadyKey) -> u64,
) -> Vec<Waker> {
  let key_li: Vec<ReadyKey> = slab
    .iter()
    .filter(|(_, entry)| entry.entry_owns_slot(slot))
    .map(|(key, _)| key)
    .collect();
  let mut out = Vec::new();
  for key in key_li {
    let Some(entry) = slab.get_mut(key) else {
      continue;
    };
    if let Some(fd) = entry.begin_close() {
      // The reference leaves the entry here, inside the driver borrow, so it is
      // released into the slot table instead of dropping re-entrantly.
      drop(fd.release_in(fd_slab));
    }
    entry.clear_ready(&mut out);
    match entry.close_state() {
      DropState::Cancel => cancel_li.push(cancel_key(key)),
      DropState::Retire => {
        slab.remove(key);
      }
      DropState::Wait => {}
    }
  }
  out
}

/// Arms every entry the dirty queue still names.
pub(crate) fn pump_entries<E: MultiShotEntry>(
  slab: &mut GenSlab<E>,
  need_arm_li: &mut Vec<ReadyKey>,
  ring: &mut RawRing,
  pbuf_tail_dirty: &AtomicU32,
  pbuf_ring_li: &[Weak<PbufRing>],
) {
  // Blocks returned by dropped managed buffers may still be unpublished; one
  // tail store per turn covers the whole burst before the next submission. A
  // loop without a pending tail pays no weak-upgrade walk at all.
  if pbuf_tail_dirty.load(Ordering::Relaxed) > 0 {
    for weak in pbuf_ring_li {
      if let Some(pbuf) = weak.upgrade() {
        pbuf.flush_tail();
      }
    }
  }
  if need_arm_li.is_empty() {
    return;
  }
  if ring.sq_free() == 0 {
    let _ = ring.submit_and_wait(0, Some(Duration::ZERO));
  }
  while !need_arm_li.is_empty() {
    let key = need_arm_li[0];
    let Some(entry) = slab.get_mut(key) else {
      need_arm_li.swap_remove(0);
      continue;
    };
    if !entry.arm_wanted() {
      need_arm_li.swap_remove(0);
      continue;
    }
    if ring.sq_free() == 0 {
      // The remaining dirty entries stay queued for the next turn.
      break;
    }
    let Some(sqe) = entry.build_arm(key) else {
      need_arm_li.swap_remove(0);
      continue;
    };
    if ring.push_sqe(sqe).is_err() {
      break;
    }
    entry.set_armed();
    need_arm_li.swap_remove(0);
  }
}
