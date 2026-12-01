//! Zero-heap-allocation cancellation-safe async receivers (`AsyncRx`, `MAsyncRx`, `RecvFut`).

#[cfg(feature = "rt")]
use core::time::Duration;
use core::{
  cell::Cell,
  future::Future,
  marker::{PhantomData, PhantomPinned},
  mem::ManuallyDrop,
  pin::Pin,
  ptr,
  task::{Context, Poll},
};
use std::sync::{Arc, Weak};

use hio_queue::RawQueue;

use crate::{
  block_rx::{MRx, Rx, recv_batch_shared, try_recv_shared},
  error::{RecvErr, RecvTimeoutErr, TryRecvErr},
  flavor::{Flavor, FlavorMc},
  shared::{ChanShared, async_spin_try},
  stream::recv_fut_with_timer,
  wait::{WaitNode, WaitReg},
};
#[cfg(feature = "rt")]
use crate::{
  rt::{TrimSpare, register_shared_reclaim, wait_wheel},
  ui_wake::{ChanUiGate, UiWakeHook},
};

/// Stack-pinned cancellation-safe future returned by async recv calls.
#[must_use = "futures do nothing unless polled"]
pub struct RecvFut<'a, F: Flavor> {
  shared: &'a ChanShared<F>,
  node: WaitNode,
  registered: bool,
  completed: bool,
  _pin: PhantomPinned,
}

// SAFETY: `ChanShared<F>` is `Sync` and `&WaitNode` registration adheres to `WaitReg` invariants.
unsafe impl<F: Flavor> Send for RecvFut<'_, F> {}

impl<'a, F: Flavor> RecvFut<'a, F> {
  #[inline]
  pub(crate) fn new(shared: &'a ChanShared<F>) -> Self {
    Self {
      shared,
      node: WaitNode::new_async(),
      registered: false,
      completed: false,
      _pin: PhantomPinned,
    }
  }
}

impl<'a, F: Flavor> RecvFut<'a, F> {
  /// Unlinks any registration, resets the UI gate and reports the delivered item.
  #[inline]
  fn deliver(&mut self, val: F::Item) -> Poll<Result<F::Item, RecvErr>> {
    if self.registered {
      // SAFETY: `self.node` remains pinned while `RecvFut` is live.
      let was_woken = unsafe { self.shared.rx_wait.cancel_async(&self.node) };
      self.registered = false;
      if F::RxReg::HAS_MULTI_WAITER && was_woken && !self.shared.inner.queue().is_empty() {
        // Forward the baton: a peer task was woken for a slot this receiver
        // consumed, and more items are already queued.
        self.shared.rx_wait.wake_one();
      }
    }
    #[cfg(feature = "rt")]
    self.shared.rx_wait.reset_ui();
    self.completed = true;
    self.shared.on_recv();
    Poll::Ready(Ok(val))
  }
}

impl<F: Flavor> Future for RecvFut<'_, F> {
  type Output = Result<F::Item, RecvErr>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // SAFETY: only `registered` and `completed` flags are mutated; `&this.node` stays pinned.
    let this = unsafe { self.get_unchecked_mut() };

    if let Some(val) = this.shared.inner.queue().try_pop() {
      return this.deliver(val);
    }

    // Re-probe across an exponential spin ladder before paying for the
    // registry lock and `heavy_barrier`.
    if let Ok(val) = async_spin_try((), this.shared.async_spin_step(), |()| {
      this.shared.inner.queue().try_pop().ok_or(())
    }) {
      return this.deliver(val);
    }

    if this.shared.is_rx_closed() {
      if this.registered {
        // SAFETY: `this.node` stays pinned until unlinked.
        let _ = unsafe { this.shared.rx_wait.cancel_async(&this.node) };
        this.registered = false;
      }
      if let Some(val) = this.shared.inner.queue().try_pop() {
        return this.deliver(val);
      }
      this.completed = true;
      return Poll::Ready(Err(RecvErr));
    }

    // SAFETY: `this.node` remains pinned until `cancel_async` in `Drop` or completion.
    if !unsafe { this.shared.rx_wait.reg_async(&this.node, cx.waker()) } {
      this.registered = false;
      if let Some(val) = this.shared.inner.queue().try_pop() {
        return this.deliver(val);
      }
      this.completed = true;
      return Poll::Ready(Err(RecvErr));
    }
    this.registered = true;
    // Close the registration edge: SC-mode channels pair with the producer's
    // `sc_fence` (a few hardware-fence cycles), other channels pair with the
    // fence-free producer probe through a process-wide flush, and local
    // channels skip it. `reg_async` already armed any attached UI hook.
    this.shared.rx_wait.park_edge();

    if let Some(val) = this.shared.inner.queue().try_pop_final() {
      return this.deliver(val);
    }

    if this.shared.is_rx_closed() {
      // SAFETY: `this.node` remains pinned.
      let _ = unsafe { this.shared.rx_wait.cancel_async(&this.node) };
      this.registered = false;
      if let Some(val) = this.shared.inner.queue().try_pop() {
        return this.deliver(val);
      }
      this.completed = true;
      return Poll::Ready(Err(RecvErr));
    }

    Poll::Pending
  }
}

impl<F: Flavor> Drop for RecvFut<'_, F> {
  fn drop(&mut self) {
    if self.registered {
      // SAFETY: `self.node` stays pinned throughout `Drop` until unlinked.
      let was_woken = unsafe { self.shared.rx_wait.cancel_async(&self.node) };
      self.registered = false;
      if was_woken && !self.completed && !self.shared.is_empty() {
        self.shared.rx_wait.wake_one();
      }
    }
  }
}

/// Exclusive async receiver handle (`Send + !Sync + !Clone`).
pub struct AsyncRx<F: Flavor> {
  pub(crate) shared: Arc<ChanShared<F>>,
  pub(crate) _no_sync: PhantomData<Cell<()>>,
}

// SAFETY: moving exclusive receiver ownership across threads preserves single-consumer safety.
unsafe impl<F: Flavor> Send for AsyncRx<F> {}

/// Inherent methods shared by both async receiver handles.
///
/// `AsyncRx` and `MAsyncRx` differ only in their `Flavor` bound and in the
/// blocking handle they convert into, so every accessor below is written once.
macro_rules! impl_async_rx {
  ($ty:ident, $bound:path) => {
    impl<F: $bound> $ty<F> {
      /// Attempts to receive one item without awaiting.
      #[inline]
      pub fn try_recv(&self) -> Result<F::Item, TryRecvErr> {
        try_recv_shared(&self.shared)
      }

      /// Receives one item asynchronously with zero heap allocation.
      #[inline]
      pub fn recv(&self) -> RecvFut<'_, F> {
        RecvFut::new(&self.shared)
      }

      /// Receives one item racing against `timer`.
      #[inline]
      pub fn recv_with_timer<'a, TF>(
        &'a self,
        timer: TF,
      ) -> impl Future<Output = Result<F::Item, RecvTimeoutErr>> + use<'a, F, TF>
      where
        TF: Future<Output = ()> + 'a,
      {
        recv_fut_with_timer(self.recv(), timer)
      }

      /// Receives one item racing against `hio_exec`'s 4KB timing wheel (`#[cfg(feature = "rt")]`).
      #[cfg(feature = "rt")]
      #[inline]
      pub fn recv_timeout(
        &self,
        dur: Duration,
      ) -> impl Future<Output = Result<F::Item, RecvTimeoutErr>> + use<'_, F> {
        self.recv_with_timer(wait_wheel(dur))
      }

      /// Binds a coalesced UI wake adapter firing once per frame when items arrive or channel closes.
      #[cfg(feature = "rt")]
      pub fn bind_ui_wake<A: hio_trait::UiWakeAdapter + 'static>(
        &self,
        adapter: A,
      ) -> Arc<ChanUiGate> {
        let (hook, gate) = UiWakeHook::new(adapter);
        self.shared.rx_wait.set_ui_hook(hook);
        gate
      }

      /// Registers a 1 Hz idle block reclaim hook on the current `hio_exec` core.
      #[cfg(feature = "rt")]
      pub fn register_reclaim(&self) -> Result<hio_exec::ReclaimId, hio_exec::ExecError>
      where
        F: 'static,
        F::Queue: TrimSpare,
      {
        register_shared_reclaim(&self.shared)
      }

      /// Pops up to `max_cnt` available items without blocking into `out_li`; returns count popped.
      #[inline]
      pub fn try_recv_batch(&self, out_li: &mut Vec<F::Item>, max_cnt: usize) -> usize {
        recv_batch_shared(&self.shared, out_li, max_cnt)
      }

      /// Number of buffered items in the queue.
      #[inline]
      pub fn len(&self) -> usize {
        self.shared.len()
      }

      /// Logical queue capacity, or `None` for unbounded flavors.
      #[inline]
      pub fn cap(&self) -> Option<usize> {
        self.shared.cap()
      }

      /// Returns `true` when empty.
      #[inline]
      pub fn is_empty(&self) -> bool {
        self.shared.is_empty()
      }

      /// Returns `true` when bounded capacity is full.
      #[inline]
      pub fn is_full(&self) -> bool {
        self.shared.is_full()
      }

      /// Returns `true` once all senders have dropped.
      #[inline]
      pub fn is_closed(&self) -> bool {
        self.shared.is_rx_closed()
      }

      /// Current active sender count.
      #[inline]
      pub fn tx_cnt(&self) -> usize {
        self.shared.tx_cnt()
      }

      /// Current active receiver count.
      #[inline]
      pub fn rx_cnt(&self) -> usize {
        self.shared.rx_cnt()
      }
    }
  };
}

impl<F: Flavor> AsyncRx<F> {
  #[inline]
  pub(crate) fn from_shared(shared: Arc<ChanShared<F>>) -> Self {
    Self {
      shared,
      _no_sync: PhantomData,
    }
  }

  /// Zero-copy conversion back to a blocking exclusive receiver.
  #[inline]
  pub fn into_blocking(self) -> Rx<F> {
    let md = ManuallyDrop::new(self);
    // SAFETY: `md` suppresses `Drop`, preserving `rx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    Rx::from_shared(shared)
  }
}

impl_async_rx!(AsyncRx, Flavor);

impl<F: Flavor> Drop for AsyncRx<F> {
  fn drop(&mut self) {
    self.shared.dec_rx();
  }
}

impl<F: Flavor> From<Rx<F>> for AsyncRx<F> {
  #[inline]
  fn from(rx: Rx<F>) -> Self {
    rx.into_async()
  }
}

impl<F: Flavor> From<AsyncRx<F>> for Rx<F> {
  #[inline]
  fn from(rx: AsyncRx<F>) -> Self {
    rx.into_blocking()
  }
}

/// Shared cloneable async receiver handle (`Send + Sync + Clone`).
pub struct MAsyncRx<F: FlavorMc> {
  pub(crate) shared: Arc<ChanShared<F>>,
}

// SAFETY: `F: FlavorMc` supports concurrent multi-consumer dequeue and `MultiWait`.
unsafe impl<F: FlavorMc> Send for MAsyncRx<F> {}
// SAFETY: `ChanShared<F>` synchronizes all concurrent receiver operations cleanly.
unsafe impl<F: FlavorMc> Sync for MAsyncRx<F> {}

impl<F: FlavorMc> MAsyncRx<F> {
  #[inline]
  pub(crate) fn from_shared(shared: Arc<ChanShared<F>>) -> Self {
    Self { shared }
  }

  /// Zero-copy conversion back to a shared blocking receiver.
  #[inline]
  pub fn into_blocking(self) -> MRx<F> {
    let md = ManuallyDrop::new(self);
    // SAFETY: `md` suppresses `Drop`, preserving `rx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    MRx::from_shared(shared)
  }

  /// Downgrades to a non-owning weak handle.
  #[inline]
  pub fn downgrade(&self) -> WeakAsyncRx<F> {
    WeakAsyncRx {
      shared: Arc::downgrade(&self.shared),
    }
  }
}

impl_async_rx!(MAsyncRx, FlavorMc);

impl<F: FlavorMc> Clone for MAsyncRx<F> {
  #[inline]
  fn clone(&self) -> Self {
    self.shared.inc_rx();
    Self {
      shared: Arc::clone(&self.shared),
    }
  }
}

impl<F: FlavorMc> Drop for MAsyncRx<F> {
  fn drop(&mut self) {
    self.shared.dec_rx();
  }
}

impl<F: FlavorMc> From<AsyncRx<F>> for MAsyncRx<F> {
  #[inline]
  fn from(rx: AsyncRx<F>) -> Self {
    let md = ManuallyDrop::new(rx);
    // SAFETY: transfers ownership cleanly without changing `rx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    Self { shared }
  }
}

impl<F: FlavorMc> From<MRx<F>> for MAsyncRx<F> {
  #[inline]
  fn from(rx: MRx<F>) -> Self {
    rx.into_async()
  }
}

impl<F: FlavorMc> From<MAsyncRx<F>> for MRx<F> {
  #[inline]
  fn from(rx: MAsyncRx<F>) -> Self {
    rx.into_blocking()
  }
}

/// Weak non-owning handle to a shared async channel receiver.
pub struct WeakAsyncRx<F: FlavorMc> {
  shared: Weak<ChanShared<F>>,
}

impl<F: FlavorMc> WeakAsyncRx<F> {
  /// Attempts to upgrade into a strong `MAsyncRx` if `rx_cnt > 0`.
  #[inline]
  pub fn upgrade(&self) -> Option<MAsyncRx<F>> {
    let arc = self.shared.upgrade()?;
    if arc.try_inc_rx() {
      Some(MAsyncRx::from_shared(arc))
    } else {
      None
    }
  }
}

impl<F: FlavorMc> Clone for WeakAsyncRx<F> {
  #[inline]
  fn clone(&self) -> Self {
    Self {
      shared: Weak::clone(&self.shared),
    }
  }
}
