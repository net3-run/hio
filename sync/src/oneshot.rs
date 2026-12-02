//! Single-core one-shot channel with no atomics and one `Rc` allocation.
//!
//! [`channel`] returns a [`Sender`] and a [`Receiver`] that share one
//! `Rc`-owned inner cell: a plain state byte, the value slot and one waker per
//! side. Sending writes the value slot and then publishes `STATE_VALUE`, while
//! receiving publishes `STATE_TAKEN` and then moves the value out, so neither
//! path touches an atomic.
//!
//! The receiver is the future itself, which keeps it `Unpin` and usable from
//! `select!`; [`Receiver::try_recv`] and [`Receiver::close`] cover the
//! synchronous paths. The sender can wait for the receiver to go away through
//! [`Sender::closed`]. Every transition that moves the value publishes the new
//! state first, so a re-entrant waker callback that drops either handle can
//! never read the value twice or leak it.

use alloc::rc::Rc;
use core::{
  cell::{Cell, UnsafeCell},
  fmt::{Debug, Formatter, Result as FmtResult},
  future::Future,
  mem::MaybeUninit,
  pin::Pin,
  ptr,
  task::{Context, Poll},
};

use hio_slab::WakerSlot;

use crate::error::{RecvError, TryRecvError};

/// No value has been sent and both handles are open.
const STATE_EMPTY: u8 = 0;
/// The sender stored a value the receiver has not taken yet.
const STATE_VALUE: u8 = 1;
/// The sender dropped without sending a value.
const STATE_TX_CLOSED: u8 = 2;
/// The receiver closed or dropped before a value was sent.
const STATE_RX_CLOSED: u8 = 3;
/// The receiver already moved the sent value out.
const STATE_TAKEN: u8 = 4;

/// Debug field name shared by every handle snapshot.
const FLD_STATE: &str = "state";

/// Creates a single-value channel.
///
/// The returned [`Sender`] sends at most one value, and the [`Receiver`]
/// takes it either by awaiting the receiver or through
/// [`Receiver::try_recv`]. Both handles own the same `Rc`, so neither side
/// needs an atomic.
#[inline]
pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
  let inner = Rc::new(Inner::new());
  (
    Sender {
      inner: Some(Rc::clone(&inner)),
    },
    Receiver { inner: Some(inner) },
  )
}

/// State shared by the two channel handles.
struct Inner<T> {
  /// One of the `STATE_*` values.
  state: Cell<u8>,
  /// Value slot, initialized exactly while `state` is `STATE_VALUE`.
  val: UnsafeCell<MaybeUninit<T>>,
  /// Waker of the receiver while it waits for a value.
  rx_waker: WakerSlot,
  /// Waker of the sender while it waits for the receiver to close.
  tx_waker: WakerSlot,
}

impl<T> Inner<T> {
  /// Creates an open channel with an uninitialized value slot.
  #[inline]
  fn new() -> Self {
    Self {
      state: Cell::new(STATE_EMPTY),
      val: UnsafeCell::new(MaybeUninit::uninit()),
      rx_waker: WakerSlot::new(),
      tx_waker: WakerSlot::new(),
    }
  }

  /// Marks the value as taken and moves it out of the slot.
  ///
  /// # Safety
  ///
  /// `state` must be `STATE_VALUE`. Only the receiver side calls this, and it
  /// switches the state to `STATE_TAKEN` before reading, so no later receive
  /// can read the same value again.
  unsafe fn take_value(&self) -> T {
    debug_assert_eq!(
      self.state.get(),
      STATE_VALUE,
      "a value is taken only after it was sent"
    );
    // Publish the take before reading, so a re-entrant callback that reaches
    // this slot cannot observe the value as still present.
    self.state.set(STATE_TAKEN);
    // SAFETY: `STATE_VALUE` means the sender wrote one initialized value and
    // can never touch the slot again, and `STATE_TAKEN` blocks every later
    // receive on this side.
    unsafe { ptr::read(self.val.get()).assume_init() }
  }
}

/// Moves the sent value out and releases the receiver waker.
///
/// The value stays on this stack frame while the waker drops, so a panicking
/// waker destructor still drops the value exactly once.
fn take_sent<T>(inner: &Inner<T>) -> T {
  // SAFETY: every call site first observes `STATE_VALUE` on the receiver side,
  // which is the only reader of the slot.
  let val = unsafe { inner.take_value() };
  drop(inner.rx_waker.take());
  val
}

/// Sends the single value of a [`channel`].
pub struct Sender<T> {
  /// Shared cell, taken by [`Sender::send`] so its destructor becomes a no-op.
  inner: Option<Rc<Inner<T>>>,
}

impl<T> Sender<T> {
  /// Sends `val`, returning it back when the receiver is already gone.
  ///
  /// This never waits and never allocates: the value moves into the shared
  /// slot, the state becomes `STATE_VALUE`, and a registered receiver waker is
  /// woken after the state is visible.
  pub fn send(mut self, val: T) -> Result<(), T> {
    let Some(inner) = self.inner.take() else {
      // `send` consumes the sender, so this branch is structurally unreachable.
      unreachable!("send consumes the sender, its cell is always present");
    };
    if inner.state.get() != STATE_EMPTY {
      // While this sender is alive only the receiver can change the state.
      debug_assert_eq!(
        inner.state.get(),
        STATE_RX_CLOSED,
        "a live sender sees only an open or closed receiver"
      );
      return Err(val);
    }
    // SAFETY: `STATE_EMPTY` means the receiver has not read the slot and cannot
    // until the state below becomes `STATE_VALUE`; this sender is the writer.
    unsafe { ptr::write(inner.val.get(), MaybeUninit::new(val)) };
    // Publish the value before the wake: the receiver reads the slot only
    // after it observes `STATE_VALUE`.
    inner.state.set(STATE_VALUE);
    let rx_waker = inner.rx_waker.take();
    drop(inner.tx_waker.take());
    // No borrow is alive here, so the wake may re-enter and drop either handle.
    if let Some(waker) = rx_waker {
      waker.wake();
    }
    Ok(())
  }

  /// Returns `true` when the receiver has closed or dropped.
  #[inline]
  pub fn is_closed(&self) -> bool {
    self
      .inner
      .as_ref()
      .is_none_or(|inner| inner.state.get() == STATE_RX_CLOSED)
  }

  /// Waits until the receiver closes or drops.
  ///
  /// A closed receiver stays visible as `STATE_RX_CLOSED`, so a future created
  /// after the close resolves on its first poll.
  #[inline]
  pub fn closed(&mut self) -> ClosedFut<'_, T> {
    ClosedFut {
      inner: self.inner.as_deref(),
    }
  }
}

impl<T> Debug for Sender<T> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    // Only the state byte is read; the value slot is never inspected.
    f.debug_struct("Sender")
      .field(
        FLD_STATE,
        &self.inner.as_ref().map(|inner| inner.state.get()),
      )
      .finish()
  }
}

impl<T> Drop for Sender<T> {
  fn drop(&mut self) {
    let Some(inner) = self.inner.take() else {
      // `send` already consumed the cell.
      return;
    };
    if inner.state.get() != STATE_EMPTY {
      return;
    }
    inner.state.set(STATE_TX_CLOSED);
    let rx_waker = inner.rx_waker.take();
    drop(inner.tx_waker.take());
    // No borrow is alive here, so the wake may re-enter and drop the receiver.
    if let Some(waker) = rx_waker {
      waker.wake();
    }
  }
}

/// Future returned by [`Sender::closed`].
#[must_use = "a closed future does nothing unless awaited"]
pub struct ClosedFut<'a, T> {
  /// Shared cell of the sender this future was created from.
  inner: Option<&'a Inner<T>>,
}

impl<T> Debug for ClosedFut<'_, T> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    // Only the state byte is read; the value slot is never inspected.
    f.debug_struct("ClosedFut")
      .field(FLD_STATE, &self.inner.map(|inner| inner.state.get()))
      .finish()
  }
}

impl<T> Future for ClosedFut<'_, T> {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    let this = self.get_mut();
    let Some(inner) = this.inner else {
      return Poll::Ready(());
    };
    if inner.state.get() == STATE_RX_CLOSED {
      drop(inner.tx_waker.take());
      return Poll::Ready(());
    }
    let old = inner.tx_waker.refresh(cx.waker());
    // The old waker may run a destructor that closes the channel.
    drop(old);
    // Re-check: a clone or a drop above may have re-entered and closed the
    // receiver, which also took the waker that refresh just stored.
    if inner.state.get() == STATE_RX_CLOSED {
      drop(inner.tx_waker.take());
      return Poll::Ready(());
    }
    Poll::Pending
  }
}

impl<T> Drop for ClosedFut<'_, T> {
  fn drop(&mut self) {
    if let Some(inner) = self.inner {
      drop(inner.tx_waker.take());
    }
  }
}

/// Receives the single value of a [`channel`].
pub struct Receiver<T> {
  /// Shared cell, taken by the destructor so it can drop an unread value.
  inner: Option<Rc<Inner<T>>>,
}

// The receiver holds only an `Rc`, so it is always safe to move while polled.
impl<T> Unpin for Receiver<T> {}

impl<T> Receiver<T> {
  /// Tries to take the sent value without blocking.
  ///
  /// Returns [`TryRecvError::Empty`] while the sender is still open, and
  /// [`TryRecvError::Closed`] once the sender is gone or the value was
  /// already taken.
  pub fn try_recv(&mut self) -> Result<T, TryRecvError> {
    let Some(inner) = self.inner.as_ref() else {
      return Err(TryRecvError::Closed);
    };
    match inner.state.get() {
      STATE_VALUE => Ok(take_sent(inner)),
      STATE_EMPTY => Err(TryRecvError::Empty),
      _ => Err(TryRecvError::Closed),
    }
  }

  /// Prevents a later send from succeeding.
  ///
  /// A value sent before the close stays readable, so this only closes an
  /// empty channel and wakes the sender.
  pub fn close(&mut self) {
    let Some(inner) = self.inner.as_ref() else {
      return;
    };
    if inner.state.get() != STATE_EMPTY {
      return;
    }
    inner.state.set(STATE_RX_CLOSED);
    drop(inner.rx_waker.take());
    // No borrow is alive here, so the wake may re-enter and drop the sender.
    if let Some(waker) = inner.tx_waker.take() {
      waker.wake();
    }
  }
}

impl<T> Debug for Receiver<T> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    // Only the state byte is read; the value slot is never inspected.
    f.debug_struct("Receiver")
      .field(
        FLD_STATE,
        &self.inner.as_ref().map(|inner| inner.state.get()),
      )
      .finish()
  }
}

impl<T> Future for Receiver<T> {
  type Output = Result<T, RecvError>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let Some(inner) = this.inner.as_ref() else {
      return Poll::Ready(Err(RecvError));
    };
    match inner.state.get() {
      STATE_VALUE => return Poll::Ready(Ok(take_sent(inner))),
      STATE_EMPTY => {
        let old = inner.rx_waker.refresh(cx.waker());
        // The old waker may run a destructor that sends or drops the sender.
        drop(old);
        // Re-check: a clone or a drop above may have re-entered.
        match inner.state.get() {
          STATE_VALUE => return Poll::Ready(Ok(take_sent(inner))),
          STATE_TX_CLOSED | STATE_RX_CLOSED => {
            drop(inner.rx_waker.take());
            return Poll::Ready(Err(RecvError));
          }
          _ => {}
        }
      }
      _ => {
        drop(inner.rx_waker.take());
        return Poll::Ready(Err(RecvError));
      }
    }
    Poll::Pending
  }
}

impl<T> Drop for Receiver<T> {
  fn drop(&mut self) {
    let Some(inner) = self.inner.take() else {
      return;
    };
    match inner.state.get() {
      STATE_VALUE => {
        // SAFETY: `STATE_VALUE` means exactly one initialized value is in the
        // slot, and `take_value` marks it taken before reading.
        let unread = unsafe { inner.take_value() };
        drop(inner.rx_waker.take());
        drop(unread);
      }
      STATE_EMPTY => {
        inner.state.set(STATE_RX_CLOSED);
        drop(inner.rx_waker.take());
        // No borrow is alive here, so the wake may re-enter and drop the
        // sender, which then observes the closed state instead of sending.
        if let Some(waker) = inner.tx_waker.take() {
          waker.wake();
        }
      }
      _ => {}
    }
  }
}
