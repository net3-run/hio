#![cfg(all(target_os = "linux", any(feature = "tcp", feature = "uds")))]

//! Inline-first waker list for the multishot entries.
//!
//! A multishot accept or receive entry usually serves one caller, so its waker
//! lives inline and the heap vector is only allocated when a second caller
//! parks on the same entry. Draining appends straight into the loop's reused
//! scratch buffer, so a completion never allocates a fresh waker list.

use std::{
  cell::{Cell, RefCell},
  rc::Rc,
  task::Waker,
};

use hio_slab::ReadyKey;

use crate::uring::DriverInner;

/// Wakers of the callers parked on one multishot entry.
pub(crate) struct MultiWaker {
  /// Waker of the first parked caller, stored without an allocation.
  pub(crate) first: Option<(u64, Waker)>,
  /// Additional callers; empty for the common single-waiter entry.
  pub(crate) rest_li: Vec<(u64, Waker)>,
  /// Next per-entry token handed to a newly parked caller.
  next_token: u64,
}

impl MultiWaker {
  /// Creates an empty list without allocating.
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      first: None,
      rest_li: Vec::new(),
      next_token: 0,
    }
  }

  /// Parks a caller that keeps one token for its whole life in this entry.
  ///
  /// The first call hands out the entry's next token; a repoll replaces this
  /// caller's own waker and never disturbs another parked caller, even when
  /// both futures share the same task waker.
  pub(crate) fn park_next(&mut self, slot: &mut Option<u64>, waker: &Waker) {
    let token = match *slot {
      Some(token) => token,
      None => {
        let token = self.next_token;
        self.next_token = self.next_token.wrapping_add(1);
        *slot = Some(token);
        token
      }
    };
    self.park(token, waker);
  }

  /// Registers `waker` for `token`, keeping an existing waker that targets it.
  pub(crate) fn park(&mut self, token: u64, waker: &Waker) {
    if let Some((id, slot)) = self.first.as_mut()
      && *id == token
    {
      if !slot.will_wake(waker) {
        *slot = waker.clone();
      }
      return;
    }
    if let Some((_, slot)) = self.rest_li.iter_mut().find(|(id, _)| *id == token) {
      if !slot.will_wake(waker) {
        *slot = waker.clone();
      }
      return;
    }
    if self.first.is_none() {
      self.first = Some((token, waker.clone()));
    } else {
      self.rest_li.push((token, waker.clone()));
    }
  }

  /// Moves every waker into `out`, leaving no allocation behind.
  pub(crate) fn drain(&mut self, out: &mut Vec<Waker>) {
    if let Some((_, waker)) = self.first.take() {
      out.push(waker);
    }
    out.extend(self.rest_li.drain(..).map(|(_, waker)| waker));
  }

  /// Removes the waiter `token`, promoting a spilled caller into the inline slot.
  pub(crate) fn remove(&mut self, token: u64) {
    if self.first.as_ref().is_some_and(|(id, _)| *id == token) {
      self.first = None;
      if !self.rest_li.is_empty() {
        self.first = Some(self.rest_li.swap_remove(0));
      }
      return;
    }
    if let Some(pos) = self.rest_li.iter().position(|(id, _)| *id == token) {
      self.rest_li.swap_remove(pos);
    }
  }
}

impl Default for MultiWaker {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Accessor that resolves a multishot entry to its waker list.
type WakerEntryOf = fn(&mut DriverInner, ReadyKey) -> Option<&mut MultiWaker>;

/// Queues one parked-caller removal for the next drain outside the borrow.
type ParkDropDefer = fn(Rc<RefCell<DriverInner>>, ReadyKey, u64);

/// Removes one parked caller outside the driver borrow, or defers the removal.
///
/// A future dropped while the driver is borrowed, as the completion pass does,
/// cannot take the cell again; the waiter leaves its entry on the next drain
/// outside that borrow instead of leaking a fake wake.
pub(crate) fn release_parked(
  driver: &Rc<RefCell<DriverInner>>,
  key: ReadyKey,
  token: u64,
  entry_of: WakerEntryOf,
  defer: ParkDropDefer,
) {
  if let Ok(mut inner) = driver.try_borrow_mut() {
    if let Some(entry) = entry_of(&mut inner, key) {
      entry.remove(token);
    }
    return;
  }
  defer(Rc::clone(driver), key, token);
}

/// Slab and key of the entry a dropped caller parked on.
#[derive(Clone, Copy)]
enum ParkedWakerSpot {
  /// Multishot accept entry of a listener.
  Accept(ReadyKey),
  /// Multishot receive entry of a connection.
  #[cfg(feature = "tcp")]
  Recv(ReadyKey),
  /// Multishot `recvmsg` entry of a datagram socket.
  #[cfg(all(feature = "udp", feature = "tcp"))]
  Recvmsg(ReadyKey),
}

/// One parked caller whose waker removal landed while the driver was borrowed.
struct ParkedWakerDrop {
  /// Loop that owns the multishot entry.
  driver: Rc<RefCell<DriverInner>>,
  /// Entry the caller parked on.
  spot: ParkedWakerSpot,
  /// Token the caller parked under.
  token: u64,
}

thread_local! {
  /// Fast thread-local flag skipping `PARKED_WAKER_DROP_LI.borrow_mut()` when empty.
  static HAS_PARKED_WAKER_DROP: Cell<bool> = const { Cell::new(false) };
  /// Parked waiters whose removal landed while the driver was borrowed.
  ///
  /// A future dropped inside the completion pass cannot take the driver cell
  /// again, so its waiter token waits here and leaves the entry on the next
  /// drain outside that borrow instead of leaking as a fake wake.
  static PARKED_WAKER_DROP_LI: RefCell<Vec<ParkedWakerDrop>> =
    const { RefCell::new(Vec::new()) };
}

/// Records one deferred waiter removal and marks the fast thread-local flag.
fn defer_parked_drop(driver: Rc<RefCell<DriverInner>>, spot: ParkedWakerSpot, token: u64) {
  HAS_PARKED_WAKER_DROP.with(|flag| flag.set(true));
  PARKED_WAKER_DROP_LI.with(|li| {
    li.borrow_mut().push(ParkedWakerDrop {
      driver,
      spot,
      token,
    });
  });
}

/// Queues the waker removal of one dropped accept caller for the next drain.
pub(crate) fn defer_parked_accept_drop(
  driver: Rc<RefCell<DriverInner>>,
  key: ReadyKey,
  token: u64,
) {
  defer_parked_drop(driver, ParkedWakerSpot::Accept(key), token);
}

/// Queues the waker removal of one dropped receive caller for the next drain.
#[cfg(feature = "tcp")]
pub(crate) fn defer_parked_recv_drop(driver: Rc<RefCell<DriverInner>>, key: ReadyKey, token: u64) {
  defer_parked_drop(driver, ParkedWakerSpot::Recv(key), token);
}

/// Queues the waker removal of one dropped datagram caller for the next drain.
#[cfg(all(feature = "udp", feature = "tcp"))]
pub(crate) fn defer_parked_recvmsg_drop(
  driver: Rc<RefCell<DriverInner>>,
  key: ReadyKey,
  token: u64,
) {
  defer_parked_drop(driver, ParkedWakerSpot::Recvmsg(key), token);
}

/// Removes every queued waiter whose driver is no longer borrowed.
///
/// The owner calls this after it drops its driver borrow, so a future dropped
/// inside the completion pass still leaves its entry before the next turn
/// sleeps on a stale waker.
pub(crate) fn drain_parked_waker_li() {
  if !HAS_PARKED_WAKER_DROP.with(Cell::get) {
    return;
  }
  PARKED_WAKER_DROP_LI.with(|li| {
    let mut li = li.borrow_mut();
    let mut idx = 0;
    while idx < li.len() {
      // The handle is cloned so the removal below never holds a borrow of the
      // queue while the driver cell is taken.
      let (driver, spot, token) = {
        let item = &li[idx];
        (Rc::clone(&item.driver), item.spot, item.token)
      };
      let Ok(mut inner) = driver.try_borrow_mut() else {
        // A driver that is still borrowed keeps its waiter for a later drain.
        idx += 1;
        continue;
      };
      match spot {
        ParkedWakerSpot::Accept(key) => {
          if let Some(entry) = inner.accept_slab.get_mut(key) {
            entry.waker.remove(token);
          }
        }
        #[cfg(feature = "tcp")]
        ParkedWakerSpot::Recv(key) => {
          if let Some(entry) = inner.recv_slab.get_mut(key) {
            entry.waker.remove(token);
          }
        }
        #[cfg(all(feature = "udp", feature = "tcp"))]
        ParkedWakerSpot::Recvmsg(key) => {
          if let Some(entry) = inner.recvmsg_slab.get_mut(key) {
            entry.waker.remove(token);
          }
        }
      }
      // The borrow ends before the queue is mutated again.
      drop(inner);
      li.swap_remove(idx);
    }
    HAS_PARKED_WAKER_DROP.with(|flag| flag.set(!li.is_empty()));
  });
}

#[cfg(all(test, not(miri)))]
#[path = "../tests/unit/waiter.rs"]
mod test;
