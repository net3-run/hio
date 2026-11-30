//! Lean lock-free single-value handoff shared by blocking jobs and spawns.
//!
//! The sender publishes the value with one `fetch_or` and wakes exactly one
//! parked receiver; the receiver takes the value with one `fetch_or` and never
//! needs a lock. The waker slot is an `AtomicPtr<Waker>` holding a boxed waker,
//! so a poll installs or replaces it without a mutex. A cancel bit turns the
//! unused half of the pair into a closed handoff instead of a lost wake.

use alloc::boxed::Box;
use core::{
  cell::UnsafeCell,
  fmt::{self, Debug, Formatter},
  future::Future,
  mem::MaybeUninit,
  pin::Pin,
  ptr,
  sync::atomic::{AtomicPtr, AtomicU8, AtomicU32, Ordering},
  task::{Context, Poll, Waker},
};
use std::sync::Arc;
#[cfg(feature = "std")]
use std::time::{Duration, Instant};

use crate::{barrier, park};

/// Receiver may read the published value.
const OS_READY: u8 = 1 << 0;
/// Sender or receiver cancelled the handoff.
const OS_CLOSED: u8 = 1 << 1;
/// The value was moved out or dropped by exactly one side.
const OS_TAKEN: u8 = 1 << 2;
/// The receiver handle is gone.
const OS_RX_GONE: u8 = 1 << 3;

/// Shared kernel of one single-value handoff.
pub struct Oneshot<T> {
  state: AtomicU8,
  /// Futex word for a blocking receiver, zero while nobody parked.
  futex: AtomicU32,
  /// Boxed waker installed by an async receiver.
  waker: AtomicPtr<Waker>,
  val: UnsafeCell<MaybeUninit<T>>,
}

// SAFETY: the value is written by the single sender before `OS_READY`
// (`Release`) and read by the single receiver after observing it (`Acquire`);
// `OS_TAKEN` makes the move out happen exactly once.
unsafe impl<T: Send> Send for Oneshot<T> {}
// SAFETY: every cross-thread transition serializes through `state`, and the
// waker slot is an atomic pointer.
unsafe impl<T: Send> Sync for Oneshot<T> {}

impl<T> Oneshot<T> {
  /// Creates an empty kernel.
  #[inline]
  fn new() -> Self {
    Self {
      state: AtomicU8::new(0),
      // Start at `1` (no parked waiter), so uncontended sends skip `wake_all`.
      futex: AtomicU32::new(1),
      waker: AtomicPtr::new(ptr::null_mut()),
      val: UnsafeCell::new(MaybeUninit::uninit()),
    }
  }

  /// Wakes the parked receiver and the installed async waker.
  fn wake(&self) {
    // Asymmetric Dekker edge paired with `recv_deadline`'s
    // `futex.store(0, Release); heavy_barrier()`: an uncontended send skips
    // both the swap RMW and `futex(WAKE)`.
    barrier::light_barrier();
    if self.futex.load(Ordering::Acquire) == 0 && self.futex.swap(1, Ordering::AcqRel) == 0 {
      park::wake_all(&self.futex);
    }
    let raw = self.waker.swap(ptr::null_mut(), Ordering::AcqRel);
    if !raw.is_null() {
      // SAFETY: the pointer came from `Box::into_raw` in `install_waker` and the
      // swap above gave this call the only handle.
      let waker = unsafe { Box::from_raw(raw) };
      waker.wake();
    }
  }

  /// Installs or replaces the async waker.
  fn install_waker(&self, waker: &Waker) {
    let fresh = Box::into_raw(Box::new(waker.clone()));
    let old = self.waker.swap(fresh, Ordering::AcqRel);
    if !old.is_null() {
      // SAFETY: the swap above gave this call the only handle.
      drop(unsafe { Box::from_raw(old) });
    }
  }

  /// Moves the published value out, or `None` when another side already did.
  ///
  /// # Safety
  ///
  /// `OS_READY` was observed and the caller won the `OS_TAKEN` transition.
  unsafe fn take(&self) -> Option<T> {
    if self.state.fetch_or(OS_TAKEN, Ordering::AcqRel) & OS_TAKEN != 0 {
      return None;
    }
    // SAFETY: the sender initialized the value before `OS_READY`, and this call
    // owns the one `OS_TAKEN` transition.
    Some(unsafe { (*self.val.get()).assume_init_read() })
  }
}

impl<T> Drop for Oneshot<T> {
  fn drop(&mut self) {
    // SAFETY: `&mut self` means no other side can touch the kernel, so an
    // unconsumed value is dropped here.
    if *self.state.get_mut() & OS_READY != 0 && *self.state.get_mut() & OS_TAKEN == 0 {
      // SAFETY: `&mut self` excludes every other side, and the value was
      // published but never taken.
      unsafe { (*self.val.get_mut()).assume_init_drop() };
    }
    let raw = *self.waker.get_mut();
    if !raw.is_null() {
      // SAFETY: the boxed waker was leaked by `install_waker` once.
      drop(unsafe { Box::from_raw(raw) });
    }
  }
}

impl<T> Debug for Oneshot<T> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("Oneshot")
      .field("state", &self.state.load(Ordering::Relaxed))
      .finish()
  }
}

/// Single-use sender of a [`Oneshot`] pair.
pub struct OneshotTx<T: Send> {
  /// Kernel handle; `None` once `send` or `cancel` consumed the sender.
  inner: Option<Arc<Oneshot<T>>>,
}

impl<T: Send> OneshotTx<T> {
  /// Publishes `val` and wakes the receiver.
  ///
  /// Returns `Err(val)` when the receiver already dropped or cancelled.
  pub fn send(mut self, val: T) -> Result<(), T> {
    // Taking the handle leaves the generic `Drop` with nothing to cancel.
    let inner = self.inner.take().expect("a live sender owns its kernel");
    let inner = &inner;
    // SAFETY: `send` consumes the only sender handle, so no other sender writes
    // the value.
    unsafe { (*inner.val.get()).write(val) };
    let prev = inner.state.fetch_or(OS_READY, Ordering::AcqRel);
    if prev & (OS_CLOSED | OS_RX_GONE) != 0 {
      // The receiver cannot take the published value; reclaim it so the caller
      // still owns exactly the value it passed in.
      let taken = inner.state.fetch_or(OS_TAKEN, Ordering::AcqRel);
      if taken & OS_TAKEN == 0 {
        // SAFETY: this call owns the single `OS_TAKEN` transition.
        let val = unsafe { (*inner.val.get()).assume_init_read() };
        return Err(val);
      }
      return Ok(());
    }
    inner.wake();
    Ok(())
  }

  /// Cancels the handoff without a value.
  pub fn cancel(mut self) {
    let inner = self.inner.take().expect("a live sender owns its kernel");
    inner.state.fetch_or(OS_CLOSED, Ordering::AcqRel);
    inner.wake();
  }

  /// Returns `true` when the receiver already dropped or cancelled.
  #[inline]
  pub fn is_closed(&self) -> bool {
    self
      .inner
      .as_ref()
      .is_some_and(|inner| inner.state.load(Ordering::Acquire) & (OS_CLOSED | OS_RX_GONE) != 0)
  }
}

impl<T: Send> Drop for OneshotTx<T> {
  fn drop(&mut self) {
    if let Some(inner) = self.inner.take() {
      inner.state.fetch_or(OS_CLOSED, Ordering::AcqRel);
      inner.wake();
    }
  }
}

/// Single-use receiver of a [`Oneshot`] pair.
pub struct OneshotRx<T: Send> {
  inner: Arc<Oneshot<T>>,
}

impl<T: Send> OneshotRx<T> {
  /// Non-blocking receive attempt.
  pub fn try_recv(&self) -> Result<T, TryRecvErr> {
    let s = self.inner.state.load(Ordering::Acquire);
    if s & OS_READY != 0 {
      // SAFETY: `OS_READY` was observed; `take` wins the single move.
      return match unsafe { self.inner.take() } {
        Some(val) => Ok(val),
        None => Err(TryRecvErr::Closed),
      };
    }
    if s & OS_CLOSED != 0 {
      Err(TryRecvErr::Closed)
    } else {
      Err(TryRecvErr::Empty)
    }
  }

  /// Cancels the handoff, waking a blocked sender if one exists.
  pub fn cancel(&self) {
    self.inner.state.fetch_or(OS_CLOSED, Ordering::AcqRel);
    self.inner.wake();
  }

  /// Returns `true` once the sender published, cancelled or dropped.
  #[inline]
  pub fn is_ready(&self) -> bool {
    self.inner.state.load(Ordering::Acquire) & (OS_READY | OS_CLOSED) != 0
  }

  /// Blocks until the value arrives or the sender cancels.
  #[cfg(feature = "std")]
  pub fn recv(self) -> Result<T, RecvErr> {
    self.recv_deadline(None).map_err(|_| RecvErr::Closed)
  }

  /// Blocks at most `dur` for the value.
  #[cfg(feature = "std")]
  pub fn recv_timeout(self, dur: Duration) -> Result<T, RecvTimeoutErr> {
    let deadline = Instant::now().checked_add(dur);
    self.recv_deadline(deadline)
  }

  #[cfg(feature = "std")]
  fn recv_deadline(self, deadline: Option<Instant>) -> Result<T, RecvTimeoutErr> {
    loop {
      match self.try_recv() {
        Ok(val) => return Ok(val),
        Err(TryRecvErr::Closed) => return Err(RecvTimeoutErr::Closed),
        Err(TryRecvErr::Empty) => {}
      }
      let s = self.inner.state.load(Ordering::Acquire);
      if s & (OS_READY | OS_CLOSED) != 0 {
        continue;
      }
      self.inner.futex.store(0, Ordering::Release);
      // Cold parking edge: publish the park word, then flush every thread's
      // store buffer before the recheck. Blocking is never the hot path.
      barrier::heavy_barrier();
      let s = self.inner.state.load(Ordering::Acquire);
      if s & (OS_READY | OS_CLOSED) != 0 {
        continue;
      }
      match deadline {
        None => park::wait(&self.inner.futex, 0),
        Some(dl) => {
          let now = Instant::now();
          if now >= dl {
            return Err(RecvTimeoutErr::Timeout);
          }
          let _ = park::wait_timeout(&self.inner.futex, 0, dl - now);
        }
      }
    }
  }
}

impl<T: Send> Future for OneshotRx<T> {
  type Output = Result<T, RecvErr>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    match self.try_recv() {
      Ok(val) => return Poll::Ready(Ok(val)),
      Err(TryRecvErr::Closed) => return Poll::Ready(Err(RecvErr::Closed)),
      Err(TryRecvErr::Empty) => {}
    }
    self.inner.install_waker(cx.waker());
    // Cold recheck after publishing the waker: the sender's `Release` publish
    // pairs with this `Acquire` load, so a wake racing the install is seen.
    barrier::heavy_barrier();
    match self.try_recv() {
      Ok(val) => Poll::Ready(Ok(val)),
      Err(TryRecvErr::Closed) => Poll::Ready(Err(RecvErr::Closed)),
      Err(TryRecvErr::Empty) => Poll::Pending,
    }
  }
}

impl<T: Send> Drop for OneshotRx<T> {
  fn drop(&mut self) {
    let prev = self.inner.state.fetch_or(OS_RX_GONE, Ordering::AcqRel);
    if prev & OS_READY != 0 && prev & (OS_TAKEN | OS_CLOSED) == 0 {
      // The receiver never took a published value; drop it exactly once.
      if self.inner.state.fetch_or(OS_TAKEN, Ordering::AcqRel) & OS_TAKEN == 0 {
        // SAFETY: this call owns the single `OS_TAKEN` transition.
        unsafe { (*self.inner.val.get()).assume_init_drop() };
      }
    }
    // A waker installed by an earlier poll stays valid while the `Oneshot`
    // lives; a later send may wake it harmlessly, and the kernel frees the box.
  }
}

/// Creates a single-value handoff pair.
#[inline]
pub fn oneshot<T: Send>() -> (OneshotTx<T>, OneshotRx<T>) {
  let inner = Arc::new(Oneshot::new());
  (
    OneshotTx {
      inner: Some(Arc::clone(&inner)),
    },
    OneshotRx { inner },
  )
}

/// Non-blocking receive failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TryRecvErr {
  /// No value and no cancellation yet.
  Empty,
  /// The sender cancelled or dropped without a value.
  Closed,
}

/// Blocking receive failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecvErr {
  /// The sender cancelled or dropped without a value.
  Closed,
}

/// Timed receive failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecvTimeoutErr {
  /// The sender cancelled or dropped without a value.
  Closed,
  /// The deadline elapsed first.
  Timeout,
}
