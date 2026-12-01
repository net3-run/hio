//! Zero-heap-allocation cancellation-safe async channel senders (`AsyncTx`, `MAsyncTx`, `SendFut`).

#[cfg(feature = "rt")]
use core::time::Duration;
use core::{
  cell::Cell,
  future::Future,
  hint::spin_loop,
  marker::{PhantomData, PhantomPinned},
  mem::ManuallyDrop,
  pin::Pin,
  ptr,
  task::{Context, Poll},
};
use std::sync::{Arc, Weak};

use hio_queue::RawQueue;

#[cfg(feature = "rt")]
use crate::rt::{TrimSpare, register_shared_reclaim, wait_wheel};
use crate::{
  block_tx::{MTx, Tx, send_batch_iter, try_send_shared},
  error::{SendErr, SendTimeoutErr, TrySendErr},
  flavor::{Flavor, FlavorMp},
  shared::ChanShared,
  stream::send_fut_with_timer,
  wait::{WaitNode, WaitReg},
};

/// Unlinks a finished send registration, forwarding a baton it still holds.
///
/// A waker hands the wake token to exactly one blocked sender. If this sender
/// then pushed successfully while capacity remains, the token is passed on
/// instead of being silently consumed.
///
/// # Safety
///
/// `node` must stay pinned until `cancel_async` returns.
#[inline]
unsafe fn cancel_send<F: Flavor>(shared: &ChanShared<F>, node: &WaitNode) -> bool {
  // SAFETY: forwarded from this function's contract.
  let was_woken = unsafe { shared.tx_wait.cancel_async(node) };
  if F::TxReg::HAS_MULTI_WAITER && was_woken && !shared.inner.queue().is_full() {
    shared.tx_wait.wake_one();
  }
  was_woken
}

/// Single-probe enqueue: `SendFut` owns its wait budget (a few pauses, then a
/// registered park), so it must not inherit the queue's blocking-side grace
/// ladder. See [`RawQueue::try_push_one`] for the contract.
#[inline]
fn try_push_one<F: Flavor>(shared: &ChanShared<F>, item: F::Item) -> Result<(), F::Item> {
  shared.inner.queue().try_push_one(item)
}

/// Stack-pinned cancellation-safe future returned by async send calls.
#[must_use = "futures do nothing unless polled"]
pub struct SendFut<'a, F: Flavor> {
  shared: &'a ChanShared<F>,
  item: Option<F::Item>,
  node: WaitNode,
  registered: bool,
  _pin: PhantomPinned,
}

// SAFETY: `ChanShared<F>` is `Sync`, `F::Item: Send`, and `&WaitNode` coordination follows `WaitReg`.
unsafe impl<F: Flavor> Send for SendFut<'_, F> {}

impl<'a, F: Flavor> SendFut<'a, F> {
  #[inline]
  pub(crate) fn new(shared: &'a ChanShared<F>, item: F::Item) -> Self {
    Self {
      shared,
      item: Some(item),
      node: WaitNode::new_async(),
      registered: false,
      _pin: PhantomPinned,
    }
  }

  /// Extracts the unsent payload if a timeout future expires before send completes.
  #[inline]
  pub(crate) fn take_unsent(self: Pin<&mut Self>) -> Option<F::Item> {
    // SAFETY: `item` is structurally unpinned and never moved after pin except by taking on cancel.
    unsafe { self.get_unchecked_mut() }.item.take()
  }
}

impl<F: Flavor> Future for SendFut<'_, F> {
  type Output = Result<(), SendErr<F::Item>>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // SAFETY: only unpinned metadata fields `item` and `registered` are mutated; `&this.node` stays pinned.
    let this = unsafe { self.get_unchecked_mut() };
    let val = this.item.take().expect("SendFut polled after completion");

    if this.shared.is_tx_closed() {
      if this.registered {
        // SAFETY: `this.node` stays pinned while `SendFut` is live.
        let _ = unsafe { this.shared.tx_wait.cancel_async(&this.node) };
        this.registered = false;
      }
      return Poll::Ready(Err(SendErr(val)));
    }

    match try_push_one(this.shared, val) {
      Ok(()) => {
        if this.registered {
          // SAFETY: `this.node` stays pinned until `cancel_async` completes.
          let _ = unsafe { cancel_send(this.shared, &this.node) };
          this.registered = false;
        }
        this.shared.on_send();
        Poll::Ready(Ok(()))
      }
      Err(v) => {
        // A full ring cannot gain space while this task keeps the only thread,
        // and a cross-thread consumer publishes free space through `on_recv`,
        // which wakes a parked sender. Only the narrow window where the
        // consumer already claimed its head but has not published the advance
        // is worth a few pauses; anything longer burns the CPU that the
        // consumer needs to drain the ring.
        let mut slot = Some(v);
        let mut pushed = false;
        for _ in 0..this.shared.send_full_spin_step() {
          spin_loop();
          let Some(item) = slot.take() else { break };
          match try_push_one(this.shared, item) {
            Ok(()) => {
              pushed = true;
              break;
            }
            Err(returned) => slot = Some(returned),
          }
        }
        if pushed {
          if this.registered {
            // SAFETY: `this.node` stays pinned while `SendFut` is live.
            let _ = unsafe { cancel_send(this.shared, &this.node) };
            this.registered = false;
          }
          this.shared.on_send();
          return Poll::Ready(Ok(()));
        }
        let mut v = slot.expect("the item is back after a failed probe");
        // SAFETY: `this.node` stays pinned throughout `SendFut` lifetime until `Drop`/`cancel_async`.
        if !unsafe { this.shared.tx_wait.reg_async(&this.node, cx.waker()) } {
          this.registered = false;
          return Poll::Ready(Err(SendErr(v)));
        }
        this.registered = true;
        // Close the registration edge: SC-mode channels pair with the
        // consumer's `sc_fence`, other channels with the fence-free consumer
        // probe through a process-wide flush, and local channels skip it.
        this.shared.tx_wait.park_edge();

        if this.shared.is_tx_closed() {
          // SAFETY: unlinks `this.node` cleanly while pinned.
          let _ = unsafe { this.shared.tx_wait.cancel_async(&this.node) };
          this.registered = false;
          return Poll::Ready(Err(SendErr(v)));
        }

        match try_push_one(this.shared, v) {
          Ok(()) => {
            // SAFETY: unlinks `this.node` cleanly while pinned.
            let _ = unsafe { cancel_send(this.shared, &this.node) };
            this.registered = false;
            this.shared.on_send();
            Poll::Ready(Ok(()))
          }
          Err(returned) => {
            v = returned;
            this.item = Some(v);
            Poll::Pending
          }
        }
      }
    }
  }
}

impl<F: Flavor> Drop for SendFut<'_, F> {
  fn drop(&mut self) {
    if self.registered {
      // SAFETY: `self.node` stays pinned throughout `Drop` until unlinked.
      let was_woken = unsafe { self.shared.tx_wait.cancel_async(&self.node) };
      self.registered = false;
      if was_woken && self.item.is_some() {
        self.shared.tx_wait.wake_one();
      }
    }
  }
}

/// Exclusive async sender handle (`Send + !Sync + !Clone`).
pub struct AsyncTx<F: Flavor> {
  pub(crate) shared: Arc<ChanShared<F>>,
  pub(crate) _no_sync: PhantomData<Cell<()>>,
}

// SAFETY: moving exclusive sender ownership across threads preserves single-producer exclusivity.
unsafe impl<F: Flavor> Send for AsyncTx<F> {}

/// Inherent methods shared by both async sender handles.
///
/// `AsyncTx` and `MAsyncTx` differ only in their `Flavor` bound and in the
/// blocking handle they convert into, so every accessor below is written once.
macro_rules! impl_async_tx {
  ($ty:ident, $bound:path) => {
    impl<F: $bound> $ty<F> {
      /// Attempts to send `item` immediately without awaiting.
      #[inline]
      pub fn try_send(&self, item: F::Item) -> Result<(), TrySendErr<F::Item>> {
        try_send_shared(&self.shared, item)
      }

      /// Sends `item` asynchronously with zero heap allocation.
      #[inline]
      pub fn send(&self, item: F::Item) -> SendFut<'_, F> {
        SendFut::new(&self.shared, item)
      }

      /// Sends `item` racing against `timer`, recovering original `item` atomically on timeout.
      #[inline]
      pub fn send_with_timer<'a, TF>(
        &'a self,
        item: F::Item,
        timer: TF,
      ) -> impl Future<Output = Result<(), SendTimeoutErr<F::Item>>> + use<'a, F, TF>
      where
        TF: Future<Output = ()> + 'a,
      {
        send_fut_with_timer(self.send(item), timer)
      }

      /// Sends `item` racing against `hio_exec`'s 4KB timing wheel (`#[cfg(feature = "rt")]`).
      #[cfg(feature = "rt")]
      #[inline]
      pub fn send_timeout(
        &self,
        item: F::Item,
        dur: Duration,
      ) -> impl Future<Output = Result<(), SendTimeoutErr<F::Item>>> + use<'_, F> {
        self.send_with_timer(item, wait_wheel(dur))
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

      /// Attempts to push a batch without blocking; returns count pushed.
      #[inline]
      pub fn try_send_batch<I: IntoIterator<Item = F::Item>>(&self, item_li: I) -> usize {
        send_batch_iter(&self.shared, item_li)
      }

      /// Number of items buffered in the queue.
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

      /// Returns `true` once all receivers have dropped.
      #[inline]
      pub fn is_closed(&self) -> bool {
        self.shared.is_tx_closed()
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

impl<F: Flavor> AsyncTx<F> {
  #[inline]
  pub(crate) fn from_shared(shared: Arc<ChanShared<F>>) -> Self {
    Self {
      shared,
      _no_sync: PhantomData,
    }
  }

  /// Zero-copy conversion back to a blocking exclusive sender.
  #[inline]
  pub fn into_blocking(self) -> Tx<F> {
    let md = ManuallyDrop::new(self);
    // SAFETY: `md` suppresses `Drop`, preserving `tx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    Tx::from_shared(shared)
  }
}

impl_async_tx!(AsyncTx, Flavor);

impl<F: Flavor> Drop for AsyncTx<F> {
  fn drop(&mut self) {
    self.shared.dec_tx();
  }
}

impl<F: Flavor> From<Tx<F>> for AsyncTx<F> {
  #[inline]
  fn from(tx: Tx<F>) -> Self {
    tx.into_async()
  }
}

impl<F: Flavor> From<AsyncTx<F>> for Tx<F> {
  #[inline]
  fn from(tx: AsyncTx<F>) -> Self {
    tx.into_blocking()
  }
}

/// Shared cloneable async sender handle (`Send + Sync + Clone`).
pub struct MAsyncTx<F: FlavorMp> {
  pub(crate) shared: Arc<ChanShared<F>>,
}

// SAFETY: `F: FlavorMp` supports concurrent multi-producer enqueue and `MultiWait`.
unsafe impl<F: FlavorMp> Send for MAsyncTx<F> {}
// SAFETY: `ChanShared<F>` synchronizes all concurrent sender operations cleanly.
unsafe impl<F: FlavorMp> Sync for MAsyncTx<F> {}

impl<F: FlavorMp> MAsyncTx<F> {
  #[inline]
  pub(crate) fn from_shared(shared: Arc<ChanShared<F>>) -> Self {
    Self { shared }
  }

  /// Zero-copy conversion back to a shared blocking sender.
  #[inline]
  pub fn into_blocking(self) -> MTx<F> {
    let md = ManuallyDrop::new(self);
    // SAFETY: `md` suppresses `Drop`, preserving `tx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    MTx::from_shared(shared)
  }

  /// Downgrades to a non-owning weak handle.
  #[inline]
  pub fn downgrade(&self) -> WeakAsyncTx<F> {
    WeakAsyncTx {
      shared: Arc::downgrade(&self.shared),
    }
  }
}

impl_async_tx!(MAsyncTx, FlavorMp);

impl<F: FlavorMp> Clone for MAsyncTx<F> {
  #[inline]
  fn clone(&self) -> Self {
    self.shared.inc_tx();
    Self {
      shared: Arc::clone(&self.shared),
    }
  }
}

impl<F: FlavorMp> Drop for MAsyncTx<F> {
  fn drop(&mut self) {
    self.shared.dec_tx();
  }
}

impl<F: FlavorMp> From<AsyncTx<F>> for MAsyncTx<F> {
  #[inline]
  fn from(tx: AsyncTx<F>) -> Self {
    let md = ManuallyDrop::new(tx);
    // SAFETY: transfers ownership cleanly without changing `tx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    Self { shared }
  }
}

impl<F: FlavorMp> From<MTx<F>> for MAsyncTx<F> {
  #[inline]
  fn from(tx: MTx<F>) -> Self {
    tx.into_async()
  }
}

impl<F: FlavorMp> From<MAsyncTx<F>> for MTx<F> {
  #[inline]
  fn from(tx: MAsyncTx<F>) -> Self {
    tx.into_blocking()
  }
}

/// Weak non-owning handle to a shared async channel sender.
pub struct WeakAsyncTx<F: FlavorMp> {
  shared: Weak<ChanShared<F>>,
}

impl<F: FlavorMp> WeakAsyncTx<F> {
  /// Attempts to upgrade into a strong `MAsyncTx` if `tx_cnt > 0`.
  #[inline]
  pub fn upgrade(&self) -> Option<MAsyncTx<F>> {
    let arc = self.shared.upgrade()?;
    if arc.try_inc_tx() {
      Some(MAsyncTx::from_shared(arc))
    } else {
      None
    }
  }
}

impl<F: FlavorMp> Clone for WeakAsyncTx<F> {
  #[inline]
  fn clone(&self) -> Self {
    Self {
      shared: Weak::clone(&self.shared),
    }
  }
}
