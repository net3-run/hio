//! Streaming signal watch over a board interrupt bitmap.
//!
//! The interrupt handler only sets bits in the board's atomic pending word.
//! [`BareSignalHook::take_pending`] drains that word on the loop core, and the
//! driver latches each requested kind on every watch before waking its task, so
//! a transient interrupt cannot be lost between two awaits.
//!
//! A watch handle carries the identity of its owner: presenting it to a second
//! driver is rejected with [`BareError::InvalidInput`].

use alloc::{rc::Weak, vec::Vec};
use core::{
  cell::Cell,
  fmt,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
};

use hio_slab::{SignalPoll, SignalTable};
use hio_trait::{IoResult, SignalDriver, SignalKind, SignalSet};

use crate::{
  driver::{BareDriver, BareInner},
  error::BareError,
};

/// Open watches of one driver.
pub(crate) struct BareSignalState {
  /// Generation-guarded slots, pending bitmaps and waker replacement.
  table: SignalTable<()>,
  /// Live watch count, kept beside the slab because the slab exposes only the
  /// union of armed kinds and not the number of slots.
  watch_cnt: usize,
  /// Watches subscribed per kind, so one delivery reports the same progress
  /// count as the per-slot scan it replaced.
  kind_cnt: [usize; SignalKind::COUNT],
}

impl BareSignalState {
  pub(crate) fn new() -> Self {
    Self {
      table: SignalTable::new(),
      watch_cnt: 0,
      kind_cnt: [0; SignalKind::COUNT],
    }
  }

  fn open(&mut self, set: SignalSet) -> (usize, u64) {
    for kind in set {
      self.kind_cnt[kind.index()] += 1;
    }
    self.watch_cnt += 1;
    self.table.open(set)
  }

  /// Releases one watch and reports the kinds that lost their last waiter and
  /// the waker for the caller to drop after the borrow ends.
  fn close(&mut self, slot_idx: usize, gen_tag: u64, set: SignalSet) -> (SignalSet, Option<Waker>) {
    for kind in set {
      let cnt = &mut self.kind_cnt[kind.index()];
      *cnt = cnt.saturating_sub(1);
    }
    self.watch_cnt = self.watch_cnt.saturating_sub(1);
    self.table.release(slot_idx, gen_tag)
  }

  /// Latches `kind` on every watch that requested it and takes its waker.
  ///
  /// Returns how many watches latched the kind, so the caller can treat the
  /// delivery as progress instead of parking the loop again.
  fn deliver(&mut self, kind: SignalKind, waker_li: &mut Vec<Waker>) -> usize {
    self.table.deliver_signal(kind, waker_li);
    self.kind_cnt[kind.index()]
  }

  /// Number of watches currently open on this driver.
  fn slot_cnt(&self) -> usize {
    self.watch_cnt
  }

  /// Polls one watch, registering `waker` when neither a kind nor a fault is
  /// queued.
  fn poll(
    &mut self,
    slot_idx: usize,
    gen_tag: u64,
    waker: &Waker,
  ) -> (SignalPoll<()>, Option<Waker>) {
    self.table.poll_next(slot_idx, gen_tag, waker)
  }

  fn clear_waker(&mut self, slot_idx: usize, gen_tag: u64, own: &Waker) -> Option<Waker> {
    self.table.clear_waker(slot_idx, gen_tag, own)
  }
}

/// Persistent signal watch owned by a driver.
///
/// The handle keeps only a weak reference to its owner, so dropping it without
/// [`SignalDriver::signal_close`] still releases the watch slot, and a handle
/// rejected by a foreign driver releases the slot of the driver that created it.
pub struct BareSignal {
  /// Index of the watch slot inside its driver.
  slot_idx: usize,
  /// Generation that rejects a stale handle after the index was recycled.
  gen_tag: u64,
  set: SignalSet,
  driver_id: u64,
  owner: Weak<BareInner>,
  /// Set once the slot has been released, so an explicit close followed by the
  /// destructor releases it exactly once.
  closed: Cell<bool>,
}

impl BareSignal {
  /// Generation tag that uniquely names this watch on its driver.
  #[inline]
  pub fn id(&self) -> u64 {
    self.gen_tag
  }

  /// Signal kinds requested when the watch was opened.
  #[inline]
  pub fn set(&self) -> SignalSet {
    self.set
  }

  /// Releases the watch slot when the owner is still alive.
  ///
  /// A borrow can only be active while a driver callback runs, which never
  /// drops a watch handle; failing to borrow at worst keeps the slot armed
  /// until the driver itself is dropped.
  fn release(&self) {
    if self.closed.replace(true) {
      return;
    }
    let Some(inner) = self.owner.upgrade() else {
      return;
    };
    let waker = match inner.signal_state().try_borrow_mut() {
      Ok(mut state) => state.close(self.slot_idx, self.gen_tag, self.set).1,
      Err(_) => None,
    };
    // A waker may own the task that is dropping this handle, so the borrowed
    // state is released before the waker runs.
    if let Some(waker) = waker {
      waker.wake();
    }
  }
}

impl fmt::Debug for BareSignal {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("BareSignal")
      .field("id", &self.id())
      .field("driver_id", &self.driver_id)
      .field("set", &self.set)
      .finish()
  }
}

impl Drop for BareSignal {
  fn drop(&mut self) {
    self.release();
  }
}

impl BareDriver {
  /// Latches one kind, the common case for a single interrupt line.
  #[inline]
  pub fn inject_signal(&self, kind: SignalKind) {
    self.deliver_set(SignalSet::from_kind(kind));
  }

  /// Number of signal watches currently open on this driver.
  ///
  /// The count returns to zero once every handle has been closed or dropped,
  /// which lets a board assert that it leaks no watch slot.
  #[inline]
  pub fn signal_watch_cnt(&self) -> usize {
    self.signal_state().borrow().slot_cnt()
  }

  /// Latches `set` on the matching watches and raises their wakers.
  ///
  /// The state borrow ends before any waker runs, so a waker that polls the
  /// driver cannot re-enter the borrowed signal state.
  fn deliver_set(&self, set: SignalSet) -> usize {
    let mut waker_li = Vec::new();
    let hit = {
      let mut state = self.signal_state().borrow_mut();
      let mut hit = 0usize;
      for kind in set.iter() {
        hit += state.deliver(kind, &mut waker_li);
      }
      hit
    };
    for waker in waker_li {
      waker.wake();
    }
    hit
  }

  /// Drains the board interrupt bitmap into the open watches.
  ///
  /// Returns how many watches latched a pending kind. A non-zero count is
  /// progress for the submit loop: the task parked on `signal_next` has been
  /// woken and must be polled again instead of leaving the core asleep.
  pub(crate) fn drain_signal_hook(&self) -> usize {
    let Some(hook) = self.ext_hook().signal else {
      return 0;
    };
    let pending = hook.take_pending();
    if pending.is_empty() {
      return 0;
    }
    self.deliver_set(pending)
  }

  fn poll_signal(&self, sig: &BareSignal, waker: &Waker) -> Poll<IoResult<SignalKind>> {
    if sig.driver_id != self.id() {
      return Poll::Ready(Err(BareError::InvalidInput.into()));
    }
    if self.ext_hook().signal.is_none() {
      return Poll::Ready(Err(BareError::Unsupported.into()));
    }
    self.drain_signal_hook();
    let (outcome, stale) = {
      let mut state = self.signal_state().borrow_mut();
      state.poll(sig.slot_idx, sig.gen_tag, waker)
    };
    drop(stale);
    match outcome {
      SignalPoll::Ready(kind) => Poll::Ready(Ok(kind)),
      // The driver never delivers a board fault, so this arm only keeps the
      // shared outcome exhaustive.
      SignalPoll::Err(()) => Poll::Ready(Err(BareError::Unsupported.into())),
      SignalPoll::Pending => Poll::Pending,
      SignalPoll::Closed => Poll::Ready(Err(BareError::Closed.into())),
    }
  }
}

/// Future returned by [`SignalDriver::signal_next`].
struct BareSignalNext<'a> {
  driver: &'a BareDriver,
  sig: &'a BareSignal,
  own: Option<Waker>,
}

impl<'a> BareSignalNext<'a> {
  fn new(driver: &'a BareDriver, sig: &'a BareSignal) -> Self {
    Self {
      driver,
      sig,
      own: None,
    }
  }
}

impl Future for BareSignalNext<'_> {
  type Output = IoResult<SignalKind>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let poll = this.driver.poll_signal(this.sig, cx.waker());
    if poll.is_pending() {
      this.own = Some(cx.waker().clone());
    } else {
      this.own = None;
    }
    poll
  }
}

impl Drop for BareSignalNext<'_> {
  fn drop(&mut self) {
    let Some(own) = self.own.take() else {
      return;
    };
    let stale = {
      let mut state = self.driver.signal_state().borrow_mut();
      state.clear_waker(self.sig.slot_idx, self.sig.gen_tag, &own)
    };
    drop(stale);
  }
}

impl SignalDriver for BareDriver {
  type Signal = BareSignal;

  fn signal_open(&self, set: SignalSet) -> IoResult<Self::Signal> {
    let Some(hook) = self.ext_hook().signal else {
      return Err(BareError::Unsupported.into());
    };
    if set.is_empty() {
      return Err(BareError::InvalidInput.into());
    }
    if !set.difference(hook.supported()).is_empty() {
      return Err(BareError::Unsupported.into());
    }
    let (slot_idx, gen_tag) = self.signal_state().borrow_mut().open(set);
    Ok(BareSignal {
      slot_idx,
      gen_tag,
      set,
      driver_id: self.id(),
      owner: self.inner_weak(),
      closed: Cell::new(false),
    })
  }

  fn signal_next<'a>(
    &'a self,
    sig: &'a Self::Signal,
  ) -> impl Future<Output = IoResult<SignalKind>> + use<'a> {
    BareSignalNext::new(self, sig)
  }

  fn signal_close(&self, sig: Self::Signal) -> IoResult<()> {
    if sig.driver_id != self.id() {
      // The handle still owns a slot of the driver that created it, so its
      // destructor releases that slot even though this driver refuses it.
      return Err(BareError::InvalidInput.into());
    }
    sig.closed.set(true);
    let waker = self
      .signal_state()
      .borrow_mut()
      .close(sig.slot_idx, sig.gen_tag, sig.set)
      .1;
    if let Some(waker) = waker {
      waker.wake();
    }
    Ok(())
  }
}
