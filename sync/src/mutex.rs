//! Zero-allocation single-core mutual exclusion lock.
//!
//! [`Mutex::try_lock`] and the uncontended poll of [`MutexLockFut`] only read
//! and write one `Cell<bool>`, so the fast path touches no `RefCell`, allocates
//! nothing and runs no user code.
//!
//! A contended future links its stack-pinned waiter at the tail of an
//! intrusive chain. Releasing the lock hands the baton to the front waiter:
//! the lock stays owned, exactly one waker runs, and a cancelled waiter either
//! unlinks itself or passes the baton on, so `select` cancellation never leaks
//! the lock.

use core::{
  cell::{Cell, RefCell, UnsafeCell},
  fmt::{Debug, Formatter, Result as FmtResult},
  future::Future,
  ops::{Deref, DerefMut},
  pin::Pin,
  ptr::NonNull,
  task::{Context, Poll},
};

use hio_slab::IntrusiveList;

use crate::{
  IDLE_WAKER_MSG, STATE_GRANTED, STATE_IDLE, STATE_QUEUED, error::TryLockError, waiter::WaiterNode,
};

/// Single-core mutual exclusion lock.
///
/// The lock is neither `Sync` nor cross-core: `Cell` and `RefCell` forbid
/// sharing it between threads, which matches the thread-per-core runtime.
pub struct Mutex<T> {
  /// `true` while a guard, or a granted waiter that has not polled yet, owns
  /// the lock.
  locked: Cell<bool>,
  /// Waiters in FIFO order.
  waiter_li: RefCell<IntrusiveList<WaiterNode>>,
  /// Payload protected by the lock.
  val: UnsafeCell<T>,
}

impl<T> Mutex<T> {
  /// Creates an unlocked mutex holding `val`.
  #[inline]
  pub const fn new(val: T) -> Self {
    Self {
      locked: Cell::new(false),
      waiter_li: RefCell::new(IntrusiveList::new()),
      val: UnsafeCell::new(val),
    }
  }

  /// Acquires the lock without blocking.
  #[inline]
  pub fn try_lock(&self) -> Result<MutexGuard<'_, T>, TryLockError> {
    if self.try_acquire() {
      Ok(MutexGuard { lock: self })
    } else {
      Err(TryLockError::WouldBlock)
    }
  }

  /// Acquires the lock, waiting in FIFO order while it is held.
  #[inline]
  pub fn lock(&self) -> MutexLockFut<'_, T> {
    MutexLockFut {
      lock: self,
      waiter: WaiterNode::new(),
    }
  }

  /// Returns whether a guard or a granted waiter currently owns the lock.
  #[inline]
  pub fn is_locked(&self) -> bool {
    self.locked.get()
  }

  /// Returns a mutable reference to the payload without locking.
  #[inline]
  pub fn get_mut(&mut self) -> &mut T {
    self.val.get_mut()
  }

  /// Consumes the mutex and returns the payload.
  #[inline]
  pub fn into_inner(self) -> T {
    self.val.into_inner()
  }

  /// Tries to take the lock with a single `Cell<bool>` read and write.
  #[inline]
  fn try_acquire(&self) -> bool {
    if self.locked.get() {
      return false;
    }
    self.locked.set(true);
    true
  }

  /// Releases the lock and hands the baton to the front waiter.
  ///
  /// With an empty chain the lock becomes free. Otherwise the lock stays owned
  /// and the front waiter is marked granted, so exactly one task wakes and the
  /// lock is never momentarily free for a barging acquirer.
  fn unlock_handoff(&self) {
    let waker = {
      let mut waiter_li = self.waiter_li.borrow_mut();
      let Some(waiter) = waiter_li.pop_front() else {
        self.locked.set(false);
        return;
      };
      // SAFETY: a linked waiter lives in a pinned future until it unlinks or
      // its owning future is dropped, and both remove it from this chain first.
      let waiter = unsafe { waiter.as_ref() };
      waiter.state.set(STATE_GRANTED);
      waiter.waker.take()
    };
    // The chain borrow ended above, so a waker destructor may re-enter `self`.
    if let Some(waker) = waker {
      waker.wake();
    }
  }
}

impl<T: Default> Default for Mutex<T> {
  #[inline]
  fn default() -> Self {
    Self::new(T::default())
  }
}

impl<T> From<T> for Mutex<T> {
  #[inline]
  fn from(val: T) -> Self {
    Self::new(val)
  }
}

impl<T: Debug> Debug for Mutex<T> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    let mut dbg = f.debug_struct("Mutex");
    // Formatting the payload only while holding a real guard keeps any
    // re-entrant `try_lock` inside `T::fmt` on the safe `WouldBlock` path.
    match self.try_lock() {
      Ok(guard) => {
        dbg.field("locked", &false).field("val", &*guard);
      }
      Err(_) => {
        dbg.field("locked", &true);
      }
    }
    dbg.finish()
  }
}

/// RAII guard that owns the mutex until it is dropped.
pub struct MutexGuard<'a, T> {
  /// Mutex released when this guard drops.
  lock: &'a Mutex<T>,
}

impl<T> Deref for MutexGuard<'_, T> {
  type Target = T;

  #[inline]
  fn deref(&self) -> &T {
    // SAFETY: the guard is the only live owner of the lock and holds exclusive
    // access to the payload, so forming a shared reference is sound.
    unsafe { &*self.lock.val.get() }
  }
}

impl<T> DerefMut for MutexGuard<'_, T> {
  #[inline]
  fn deref_mut(&mut self) -> &mut T {
    // SAFETY: the guard is the only live owner of the lock and `&mut self`
    // proves this reference is unique.
    unsafe { &mut *self.lock.val.get() }
  }
}

impl<T: Debug> Debug for MutexGuard<'_, T> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_tuple("MutexGuard").field(&**self).finish()
  }
}

impl<T> Drop for MutexGuard<'_, T> {
  #[inline]
  fn drop(&mut self) {
    self.lock.unlock_handoff();
  }
}

/// Future returned by [`Mutex::lock`].
#[must_use = "a lock future does nothing unless awaited"]
pub struct MutexLockFut<'a, T> {
  /// Mutex this future waits on.
  lock: &'a Mutex<T>,
  /// Stack-pinned wait node.
  waiter: WaiterNode,
}

impl<'a, T> Future for MutexLockFut<'a, T> {
  type Output = MutexGuard<'a, T>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // Only shared access is taken, so no `&mut MutexLockFut` ever aliases the
    // wait-chain write into the pinned node.
    let this = self.as_ref().get_ref();
    let lock = this.lock;
    let state = this.waiter.state.get();
    if state == STATE_GRANTED {
      this.waiter.state.set(STATE_IDLE);
      return Poll::Ready(MutexGuard { lock });
    }
    if state == STATE_QUEUED {
      let old = this.waiter.waker.refresh(cx.waker());
      drop(old);
      if this.waiter.state.get() == STATE_GRANTED {
        // A re-entrant waker clone or drop released the lock and granted this
        // waiter, but the wake may have gone to a waker captured by a previous
        // poll. Returning pending here would strand the task, so take it now.
        this.waiter.state.set(STATE_IDLE);
        let guard = MutexGuard { lock };
        drop(this.waiter.waker.take());
        return Poll::Ready(guard);
      }
      return Poll::Pending;
    }
    if lock.try_acquire() {
      return Poll::Ready(MutexGuard { lock });
    }
    // Clone before queueing: cloning may run user code that drops a guard, and
    // then the re-check below observes the released lock. A panicking clone
    // also leaves the unlinked waiter idle instead of half-queued.
    let cloned = cx.waker().clone();
    this.waiter.state.set(STATE_QUEUED);
    let old = this.waiter.waker.replace(Some(cloned));
    debug_assert!(old.is_none(), "{}", IDLE_WAKER_MSG);
    drop(old);
    if lock.try_acquire() {
      this.waiter.state.set(STATE_IDLE);
      let guard = MutexGuard { lock };
      // The waker captured for the queue is not needed; dropping it may run a
      // destructor, so the guard already owns the lock and releases it if that
      // destructor panics.
      drop(this.waiter.waker.take());
      return Poll::Ready(guard);
    }
    let waiter = NonNull::from(&this.waiter);
    {
      let mut waiter_li = lock.waiter_li.borrow_mut();
      // SAFETY: the waiter is pinned inside this future for `'a` and is
      // unlinked because its state just moved from idle to queued.
      unsafe { waiter_li.push_back(waiter) };
    }
    Poll::Pending
  }
}

impl<T> Drop for MutexLockFut<'_, T> {
  fn drop(&mut self) {
    // Only shared access is taken, so the pinned node may be unlinked and its
    // `Cell` fields updated while the chain still holds its raw pointer.
    let this = &*self;
    let state = this.waiter.state.get();
    if state == STATE_QUEUED {
      let waiter = NonNull::from(&this.waiter);
      // SAFETY: the waiter is pinned inside this future and is either linked in
      // this chain or still unlinked; `remove` leaves an unlinked node alone.
      unsafe { this.lock.waiter_li.borrow_mut().remove(waiter) };
    } else if state == STATE_GRANTED {
      // The baton arrived but this future is being cancelled, so pass it on.
      this.waiter.state.set(STATE_IDLE);
      this.lock.unlock_handoff();
    }
    // Dropping a waker may run a destructor, so it happens after every chain
    // and lock update.
    drop(this.waiter.waker.take());
  }
}
