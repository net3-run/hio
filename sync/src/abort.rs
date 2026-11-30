//! Single-core cooperative cancellation broadcast (`AbortSource` / `AbortToken`).
//!
//! Sharing within a single core uses plain `Rc` and `Cell` state with zero atomic
//! instructions. Awaiting cancellation links a stack-pinned wait node into an
//! intrusive list so awaiting and dropping cancelled futures allocate zero heap
//! memory.

use alloc::rc::Rc;
use core::{
  cell::{Cell, RefCell},
  fmt::{Debug, Formatter, Result as FmtResult},
  future::Future,
  pin::Pin,
  ptr::NonNull,
  task::{Context, Poll},
};

use hio_slab::IntrusiveList;

use crate::{
  STATE_GRANTED, STATE_IDLE, STATE_QUEUED,
  error::AbortedError,
  waiter::{WaiterNode, grant_all},
};

/// Shared single-core state behind [`AbortSource`] and [`AbortToken`].
struct AbortInner {
  aborted: Cell<bool>,
  waiter_li: RefCell<IntrusiveList<WaiterNode>>,
}

impl AbortInner {
  #[inline]
  fn new() -> Self {
    Self {
      aborted: Cell::new(false),
      waiter_li: RefCell::new(IntrusiveList::new()),
    }
  }

  /// Marks the source aborted and wakes every linked listener.
  ///
  /// The flag is set before the drain so a listener polled from a wake callback
  /// already observes the abort, and the drain stays resumable instead of being
  /// guarded by the flag: a waker that panics leaves the remaining listeners
  /// linked, and the next `abort` call finishes waking them.
  ///
  /// Each node is popped and marked granted before its waker runs, so a
  /// re-entrant `abort` from a wake callback drains the following nodes and the
  /// outer drain never touches a node twice. The chain borrow ends before the
  /// wake, so a waker destructor may re-enter this source.
  fn trigger(&self) {
    self.aborted.set(true);
    grant_all(&self.waiter_li);
  }
}

/// Signal emitter that cancels all associated [`AbortToken`] listeners on one core.
pub struct AbortSource {
  inner: Rc<AbortInner>,
}

impl AbortSource {
  /// Creates a new un-aborted cancellation source.
  #[inline]
  pub fn new() -> Self {
    Self {
      inner: Rc::new(AbortInner::new()),
    }
  }

  /// Creates a lightweight single-core cloneable listener token.
  #[inline]
  pub fn token(&self) -> AbortToken {
    AbortToken {
      inner: Rc::clone(&self.inner),
    }
  }

  /// Triggers abort immediately and wakes all currently registered listeners.
  #[inline]
  pub fn abort(&self) {
    self.inner.trigger();
  }

  /// Whether abort has already been requested.
  #[inline]
  pub fn is_aborted(&self) -> bool {
    self.inner.aborted.get()
  }

  /// Returns `Err(AbortedError)` once aborted, or `Ok(())` while active.
  #[inline]
  pub fn check(&self) -> Result<(), AbortedError> {
    if self.is_aborted() {
      Err(AbortedError)
    } else {
      Ok(())
    }
  }

  /// Waits until [`Self::abort`] is invoked.
  #[inline]
  pub fn aborted(&self) -> AbortFut<'_> {
    AbortFut {
      inner: &self.inner,
      waiter: WaiterNode::new(),
    }
  }
}

impl Default for AbortSource {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Debug for AbortSource {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("AbortSource")
      .field("aborted", &self.is_aborted())
      .finish()
  }
}

/// Cloneable single-core abort observer produced by [`AbortSource::token`].
#[derive(Clone)]
pub struct AbortToken {
  inner: Rc<AbortInner>,
}

impl AbortToken {
  /// Whether the owning [`AbortSource`] has triggered abort.
  #[inline]
  pub fn is_aborted(&self) -> bool {
    self.inner.aborted.get()
  }

  /// Returns `Err(AbortedError)` once aborted, or `Ok(())` while active.
  #[inline]
  pub fn check(&self) -> Result<(), AbortedError> {
    if self.is_aborted() {
      Err(AbortedError)
    } else {
      Ok(())
    }
  }

  /// Waits until the owning [`AbortSource`] triggers abort.
  #[inline]
  pub fn aborted(&self) -> AbortFut<'_> {
    AbortFut {
      inner: &self.inner,
      waiter: WaiterNode::new(),
    }
  }
}

impl Debug for AbortToken {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("AbortToken")
      .field("aborted", &self.is_aborted())
      .finish()
  }
}

/// Zero-allocation future returned by [`AbortSource::aborted`] and [`AbortToken::aborted`].
#[must_use = "an abort future does nothing unless awaited"]
pub struct AbortFut<'a> {
  inner: &'a AbortInner,
  waiter: WaiterNode,
}

impl Debug for AbortFut<'_> {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("AbortFut")
      .field("aborted", &self.inner.aborted.get())
      .field("state", &self.waiter.state.get())
      .finish()
  }
}

impl Future for AbortFut<'_> {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    let this = self.as_ref().get_ref();
    let inner = this.inner;
    if inner.aborted.get() || this.waiter.state.get() == STATE_GRANTED {
      this.finish(inner);
      return Poll::Ready(());
    }
    // SAFETY: the waiter is pinned inside this future until the future drops.
    let ready = unsafe {
      this.waiter.poll_linked(&inner.waiter_li, cx, || {
        inner.aborted.get() || this.waiter.state.get() == STATE_GRANTED
      })
    };
    if ready {
      this.finish(inner);
      return Poll::Ready(());
    }
    Poll::Pending
  }
}

impl AbortFut<'_> {
  /// Unlinks a queued waiter, marks it idle and releases its waker.
  ///
  /// Shared access is enough: the link rewires raw pointers and the state and
  /// waker are interior-mutable, so no `&mut AbortFut` is formed.
  fn finish(&self, inner: &AbortInner) {
    let queued = self.waiter.state.get() == STATE_QUEUED;
    self.waiter.state.set(STATE_IDLE);
    if queued {
      let waiter = NonNull::from(&self.waiter);
      // SAFETY: node is pinned inside this future and is either linked in this
      // chain or already unlinked; `remove` leaves an unlinked node alone.
      unsafe { inner.waiter_li.borrow_mut().remove(waiter) };
    }
    drop(self.waiter.waker.take());
  }
}

impl Drop for AbortFut<'_> {
  fn drop(&mut self) {
    let this = &*self;
    if this.waiter.state.get() == STATE_QUEUED {
      this.waiter.state.set(STATE_IDLE);
      let waiter = NonNull::from(&this.waiter);
      // SAFETY: waiter is pinned and currently linked in this chain or popped.
      unsafe { this.inner.waiter_li.borrow_mut().remove(waiter) };
    }
    drop(this.waiter.waker.take());
  }
}
