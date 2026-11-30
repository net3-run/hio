//! Zero-allocation single-core one-shot and broadcast notification.
//!
//! [`Notify::notify_one`] wakes the front waiter, or stores one permit when no
//! waiter is registered, so a notification sent before the first poll is never
//! lost. [`Notify::notify_waiter_li`] wakes every waiter queued at the time of
//! the call through a [`DrainGuard`] cursor, which keeps waiters queued by a
//! re-entrant callback out of the current round instead of looping forever.
//!
//! Every waiter is a stack-pinned node inside its [`Notified`] future, so
//! registration and cancellation never allocate. All state is `Cell` based, and
//! a [`RefCell`] borrow never spans a user waker call.

use core::{
  cell::{Cell, RefCell},
  fmt::{Debug, Formatter, Result as FmtResult},
  future::Future,
  pin::{Pin, pin},
  ptr::NonNull,
  task::{Context, Poll},
};

use hio_slab::{DrainGuard, IntrusiveList, LinkNode};

use crate::{IDLE_WAKER_MSG, STATE_IDLE, STATE_QUEUED, waiter::WaiterNode};

/// Waiter state of a [`Notified`] that received one notification.
const STATE_NOTIFIED_ONE: u8 = 3;
/// Waiter state of a [`Notified`] that a broadcast drained.
const STATE_NOTIFIED_ALL: u8 = 4;

/// Single-core notification primitive.
///
/// The notifier is neither `Sync` nor cross-core: `Cell` and `RefCell` forbid
/// sharing it between threads, which matches the thread-per-core runtime.
pub struct Notify {
  /// A one-shot permit sent while no waiter was registered.
  stored_permit: Cell<bool>,
  /// `true` while [`Notify::notify_waiter_li`] holds a drain cursor.
  drain_active: Cell<bool>,
  /// A broadcast arrived during a drain and needs another round.
  pending_broadcast: Cell<bool>,
  /// Waiters in FIFO order.
  waiter_li: RefCell<IntrusiveList<WaiterNode>>,
}

impl Notify {
  /// Creates a notifier with no stored permit and no waiter.
  #[inline]
  pub const fn new() -> Self {
    Self {
      stored_permit: Cell::new(false),
      drain_active: Cell::new(false),
      pending_broadcast: Cell::new(false),
      waiter_li: RefCell::new(IntrusiveList::new()),
    }
  }

  /// Creates a [`Notified`] future waiting for this notifier.
  #[inline]
  pub fn notified(&self) -> Notified<'_> {
    Notified {
      notify: self,
      waiter: WaiterNode::new(),
    }
  }

  /// Notifies the front waiter, or stores one permit when none is queued.
  ///
  /// A broadcast drain owns the wait chain, so the cursor must never be popped
  /// from under it. During a drain this only stores the permit, and the drain
  /// relays it once the cursor is gone.
  pub fn notify_one(&self) {
    if self.drain_active.get() {
      self.stored_permit.set(true);
      return;
    }
    let waker = {
      let mut waiter_li = self.waiter_li.borrow_mut();
      let Some(waiter) = waiter_li.pop_front() else {
        self.stored_permit.set(true);
        return;
      };
      // SAFETY: a linked waiter lives in a pinned future until it unlinks or
      // its owning future is dropped, and both remove it from this chain first.
      let waiter = unsafe { waiter.as_ref() };
      waiter.state.set(STATE_NOTIFIED_ONE);
      waiter.waker.take()
    };
    // The chain borrow ended above, so a waker destructor may re-enter `self`.
    if let Some(waker) = waker {
      waker.wake();
    }
  }

  /// Notifies every waiter queued at the time of the call.
  ///
  /// Waiters linked by a callback while the cursor is active land behind the
  /// sentinel, so they are not drained by the current round. A callback that
  /// broadcasts again sets `pending_broadcast`, and the outer loop starts a
  /// fresh round for those newly linked waiters instead of recursing.
  pub fn notify_waiter_li(&self) {
    if self.drain_active.get() {
      // Never create a second cursor, and never pop from the chain that the
      // active cursor owns.
      self.pending_broadcast.set(true);
      return;
    }
    // A previous drain that unwound may have left a stale retry request whose
    // waiters are already gone, so start from a clean round.
    self.pending_broadcast.set(false);
    loop {
      self.drain_active.set(true);
      {
        // Declared first, so it drops last: the cursor must unlink its sentinel
        // before `drain_active` is cleared for a re-entrant broadcast.
        let mut reset = DrainReset {
          notify: self,
          done: false,
        };
        let mut sentinel = pin!(LinkNode::new());
        // SAFETY: `sentinel` is pinned for the guard lifetime and starts
        // unlinked, and only one guard exists because `drain_active` guards the
        // entry. The cursor unlinks the sentinel in its destructor, including
        // while a waker panics below.
        let mut guard = unsafe { DrainGuard::new(&self.waiter_li, sentinel.as_mut()) };
        while let Some(waiter) = guard.pop_next() {
          // SAFETY: `pop_next` unlinked the waiter but the owning pinned future
          // is still alive; every waiter is woken once and stays linked out.
          let waiter = unsafe { waiter.as_ref() };
          waiter.state.set(STATE_NOTIFIED_ALL);
          let waker = waiter.waker.take();
          // `pop_next` released the chain borrow, so a waker destructor may
          // re-enter `self` and push, remove or broadcast.
          if let Some(waker) = waker {
            waker.wake();
          }
        }
        drop(guard);
        reset.done = true;
      }
      if !self.pending_broadcast.replace(false) {
        break;
      }
    }
    // A `notify_one` fired during a drain only stored its permit. Relay it now
    // that the cursor is gone, so a waiter queued behind the sentinel is woken
    // or the permit stays stored for a later poll.
    if self.stored_permit.replace(false) {
      self.notify_one();
    }
  }
}

impl Default for Notify {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Debug for Notify {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    // Every field is a plain cell, so the snapshot reads no wait chain.
    f.debug_struct("Notify")
      .field("stored_permit", &self.stored_permit.get())
      .field("drain_active", &self.drain_active.get())
      .field("pending_broadcast", &self.pending_broadcast.get())
      .finish()
  }
}

/// Clears the drain flag even when a waker panics out of a broadcast.
struct DrainReset<'a> {
  /// Notifier whose drain flag this guard owns.
  notify: &'a Notify,
  /// Set once the drain loop finished without unwinding.
  done: bool,
}

impl Drop for DrainReset<'_> {
  #[inline]
  fn drop(&mut self) {
    self.notify.drain_active.set(false);
    if !self.done {
      // A waker panicked out of the drain, so a broadcast requested during this
      // round never reached its retry check. Drop that request instead of
      // leaving a stale flag that would grant an extra round and drain a waiter
      // linked after the unwind.
      self.notify.pending_broadcast.set(false);
    }
  }
}

/// Future returned by [`Notify::notified`].
#[must_use = "a notified future does nothing unless awaited"]
pub struct Notified<'a> {
  /// Notifier this future waits on.
  notify: &'a Notify,
  /// Stack-pinned wait node.
  waiter: WaiterNode,
}

impl Debug for Notified<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    // Only the plain state cell is read; the intrusive link is never inspected.
    f.debug_struct("Notified")
      .field("state", &self.waiter.state.get())
      .finish()
  }
}

impl Notified<'_> {
  /// Registers this future before it is polled, without a waker.
  ///
  /// Returns `true` when the future is already ready. A stored `notify_one`
  /// permit becomes the one-shot notified state, so dropping the future without
  /// polling it relays the permit to the next waiter instead of losing it.
  pub fn enable(self: Pin<&mut Self>) -> bool {
    // Only shared access is taken, so no `&mut Notified` ever aliases the
    // wait-chain write into the pinned node.
    let this = self.as_ref().get_ref();
    let notify = this.notify;
    match this.waiter.state.get() {
      STATE_IDLE => {}
      STATE_QUEUED => return false,
      _ => return true,
    }
    if notify.stored_permit.replace(false) {
      this.waiter.state.set(STATE_NOTIFIED_ONE);
      return true;
    }
    this.waiter.state.set(STATE_QUEUED);
    let old = this.waiter.waker.replace(None);
    debug_assert!(old.is_none(), "{}", IDLE_WAKER_MSG);
    drop(old);
    let waiter = NonNull::from(&this.waiter);
    {
      let mut waiter_li = notify.waiter_li.borrow_mut();
      // SAFETY: the waiter is pinned inside this future and is unlinked because
      // its state just moved from idle to queued.
      unsafe { waiter_li.push_back(waiter) };
    }
    false
  }
}

impl Future for Notified<'_> {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    // Only shared access is taken, so no `&mut Notified` ever aliases the
    // wait-chain write into the pinned node.
    let this = self.as_ref().get_ref();
    let notify = this.notify;
    match this.waiter.state.get() {
      STATE_NOTIFIED_ONE | STATE_NOTIFIED_ALL => {
        this.waiter.state.set(STATE_IDLE);
        drop(this.waiter.waker.take());
        return Poll::Ready(());
      }
      STATE_QUEUED => {
        let old = this.waiter.waker.refresh(cx.waker());
        drop(old);
        match this.waiter.state.get() {
          STATE_NOTIFIED_ONE | STATE_NOTIFIED_ALL => {
            // A re-entrant waker clone or drop already notified this waiter.
            // Returning pending here would strand the task, so take it now.
            this.waiter.state.set(STATE_IDLE);
            drop(this.waiter.waker.take());
            return Poll::Ready(());
          }
          _ => return Poll::Pending,
        }
      }
      _ => {}
    }
    // Idle: consume a stored one-shot permit if one is waiting.
    if notify.stored_permit.replace(false) {
      return Poll::Ready(());
    }
    // Clone before queueing: cloning may run user code that calls `notify_one`,
    // and then the re-check below observes the stored permit. A panicking clone
    // also leaves the unlinked waiter idle instead of half-queued.
    let cloned = cx.waker().clone();
    if notify.stored_permit.replace(false) {
      // Consume the permit before dropping the redundant waker so a panicking
      // destructor cannot make the same permit wake this future twice.
      drop(cloned);
      return Poll::Ready(());
    }
    this.waiter.state.set(STATE_QUEUED);
    let old = this.waiter.waker.replace(Some(cloned));
    debug_assert!(old.is_none(), "{}", IDLE_WAKER_MSG);
    drop(old);
    let waiter = NonNull::from(&this.waiter);
    {
      let mut waiter_li = notify.waiter_li.borrow_mut();
      // SAFETY: the waiter is pinned inside this future and is unlinked because
      // its state just moved from idle to queued.
      unsafe { waiter_li.push_back(waiter) };
    }
    Poll::Pending
  }
}

impl Drop for Notified<'_> {
  fn drop(&mut self) {
    // Only shared access is taken, so the pinned node may be unlinked and its
    // `Cell` fields updated while the chain still holds its raw pointer.
    let this = &*self;
    let notify = this.notify;
    match this.waiter.state.get() {
      STATE_QUEUED => {
        let waiter = NonNull::from(&this.waiter);
        this.waiter.state.set(STATE_IDLE);
        // SAFETY: the waiter is pinned inside this future and is either linked
        // in this chain or already unlinked; `remove` leaves an unlinked node
        // alone. It is also the only chain operation a broadcast callback may
        // run while a drain cursor is active.
        unsafe { notify.waiter_li.borrow_mut().remove(waiter) };
      }
      STATE_NOTIFIED_ONE => {
        // A one-shot notification was granted but not consumed, so pass the
        // baton on instead of losing it. A broadcast needs no relay.
        this.waiter.state.set(STATE_IDLE);
        notify.notify_one();
      }
      _ => {}
    }
    // Dropping a waker may run a destructor, so it happens after every chain
    // and notify update and outside any borrow.
    drop(this.waiter.waker.take());
  }
}
