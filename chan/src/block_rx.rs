//! Blocking channel receivers (`Rx`, `MRx`, `WeakRx`, and iterator views).

use core::{
  cell::Cell, iter::from_fn, marker::PhantomData, mem::ManuallyDrop, ptr, time::Duration,
};
use std::{
  sync::{Arc, Weak},
  time::Instant,
};

use hio_queue::{Backoff, RawQueue};

#[cfg(feature = "rt")]
use crate::rt::{TrimSpare, register_shared_reclaim};
use crate::{
  async_rx::{AsyncRx, MAsyncRx},
  error::{RecvErr, RecvTimeoutErr, TryRecvErr},
  flavor::{Flavor, FlavorMc},
  shared::{ChanShared, deadline_after, yield_window},
  wait::{BlockNode, WaitReg},
};

/// Re-probes the queue once after the sender count reached zero.
///
/// A sender publishes its final push before dropping, so a receiver that observes
/// closure must try the queue again to avoid losing that item.
#[inline]
fn pop_after_close<F: Flavor>(shared: &ChanShared<F>) -> Result<F::Item, TryRecvErr> {
  match shared.inner.queue().try_pop() {
    Some(val) => {
      shared.on_recv();
      Ok(val)
    }
    None => Err(TryRecvErr::Closed),
  }
}

#[inline]
pub(crate) fn try_recv_shared<F: Flavor>(shared: &ChanShared<F>) -> Result<F::Item, TryRecvErr> {
  if let Some(val) = shared.inner.queue().try_pop() {
    shared.on_recv();
    return Ok(val);
  }
  if shared.is_rx_closed() {
    return pop_after_close(shared);
  }
  Err(TryRecvErr::Empty)
}

#[inline]
pub(crate) fn recv_shared<F: Flavor>(
  shared: &ChanShared<F>,
  deadline: Option<Instant>,
) -> Result<F::Item, RecvTimeoutErr> {
  if let Some(val) = shared.inner.queue().try_pop() {
    shared.on_recv();
    return Ok(val);
  }
  recv_slow(shared, deadline)
}

#[cold]
#[inline(never)]
fn recv_slow<F: Flavor>(
  shared: &ChanShared<F>,
  deadline: Option<Instant>,
) -> Result<F::Item, RecvTimeoutErr> {
  if shared.is_rx_closed() {
    return pop_after_close(shared).map_err(|_| RecvTimeoutErr::Closed);
  }
  if let Some(dl) = deadline
    && Instant::now() >= dl
  {
    return Err(RecvTimeoutErr::Timeout);
  }

  let node = BlockNode::new();
  // Capture the channel's construction-time config once: the wake rounds below
  // must not re-read the process-wide configuration word each time.
  let mut backoff = Backoff::with_cfg(shared.backoff_cfg());
  loop {
    // Every round spins first, also after a wake that lost the item to a
    // spinning peer, so a lost race costs a few pauses instead of a re-park.
    backoff.reset();
    while !backoff.is_done() {
      backoff.snooze();
      if let Some(val) = shared.inner.queue().try_pop() {
        // The spin budget succeeded; no time-based hook remains.
        shared.on_recv();
        return Ok(val);
      }
      if shared.is_rx_closed() {
        return pop_after_close(shared).map_err(|_| RecvTimeoutErr::Closed);
      }
    }
    if let Some(res) = yield_window(shared.cap(), || {
      if let Some(val) = shared.inner.queue().try_pop() {
        shared.on_recv();
        return Some(Ok(val));
      }
      if shared.is_rx_closed() {
        return Some(pop_after_close(shared).map_err(|_| RecvTimeoutErr::Closed));
      }
      None
    }) {
      return res;
    }
    if let Some(dl) = deadline
      && Instant::now() >= dl
    {
      return Err(RecvTimeoutErr::Timeout);
    }
    // SAFETY: `node` stays pinned on this frame until `finish_blocking` returns.
    if !unsafe { shared.rx_wait.reg_blocking(&node) } {
      if let Some(val) = shared.inner.queue().try_pop() {
        shared.on_recv();
        return Ok(val);
      }
      return Err(RecvTimeoutErr::Closed);
    }
    // Close the Dekker edge: publish the registration, then flush every
    // thread's store buffer before the queue recheck below. This is the cold
    // heavy half of the asymmetric pair, never a per-message cost; a local end
    // skips it because one thread already orders the two steps.
    shared.rx_wait.park_edge();

    if let Some(val) = shared.inner.queue().try_pop_final() {
      // SAFETY: `node` is still pinned on this frame.
      let was_woken = unsafe { shared.rx_wait.finish_blocking(&node) };
      if was_woken && !shared.inner.queue().is_empty() {
        shared.rx_wait.wake_one();
      }
      shared.on_recv();
      return Ok(val);
    }
    if shared.is_rx_closed() {
      // SAFETY: `node` is still pinned on this frame.
      let _ = unsafe { shared.rx_wait.finish_blocking(&node) };
      return pop_after_close(shared).map_err(|_| RecvTimeoutErr::Closed);
    }

    let rem = match deadline {
      None => None,
      Some(dl) => {
        let now = Instant::now();
        if now >= dl {
          // Unlinks the slot cleanly and forwards the baton if woken just before the deadline.
          // SAFETY: `node` is still pinned on this frame.
          let was_woken = unsafe { shared.rx_wait.finish_blocking(&node) };
          if let Some(val) = shared.inner.queue().try_pop_final() {
            shared.on_recv();
            return Ok(val);
          }
          if was_woken {
            shared.rx_wait.wake_one();
          }
          return Err(RecvTimeoutErr::Timeout);
        }
        Some(dl - now)
      }
    };

    // SAFETY: `node` stays pinned across the park and the finish below.
    unsafe { shared.rx_wait.park_blocking(&node, rem) };
    // SAFETY: `node` is still pinned on this frame.
    let was_woken = unsafe { shared.rx_wait.finish_blocking(&node) };
    if let Some(val) = shared.inner.queue().try_pop_final() {
      shared.on_recv();
      return Ok(val);
    }
    if shared.is_rx_closed() {
      return pop_after_close(shared).map_err(|_| RecvTimeoutErr::Closed);
    }
    if let Some(dl) = deadline
      && Instant::now() >= dl
    {
      if was_woken {
        shared.rx_wait.wake_one();
      }
      return Err(RecvTimeoutErr::Timeout);
    }
  }
}

#[inline]
pub(crate) fn recv_batch_shared<F: Flavor>(
  shared: &ChanShared<F>,
  out_li: &mut Vec<F::Item>,
  max_cnt: usize,
) -> usize {
  let mut popped = 0usize;
  while popped < max_cnt {
    let Some(val) = shared.inner.queue().try_pop() else {
      break;
    };
    out_li.push(val);
    popped += 1;
  }
  if popped > 0 {
    // Each popped item freed one slot, so wake up to `popped` blocked senders.
    shared.on_recv_n(popped);
  }
  popped
}

/// Exclusive blocking receiver handle (`Send + !Sync + !Clone`).
///
/// Sharing `Rx` across threads via `Arc` is rejected at compile time:
///
/// ```compile_fail
/// use std::sync::Arc;
/// let (_tx, rx) = hio_chan::spsc::bounded_block::<u32>(4);
/// let arc = Arc::new(rx);
/// std::thread::spawn(move || { let _ = arc.recv(); });
/// ```
pub struct Rx<F: Flavor> {
  pub(crate) shared: Arc<ChanShared<F>>,
  pub(crate) _no_sync: PhantomData<Cell<()>>,
}

// SAFETY: moving exclusive receiver ownership across threads preserves single-consumer safety.
unsafe impl<F: Flavor> Send for Rx<F> {}

/// Inherent methods shared by both blocking receiver handles.
///
/// `Rx` and `MRx` differ only in their `Flavor` bound and in the async handle
/// they convert into, so every accessor below is written once.
macro_rules! impl_block_rx {
  ($ty:ident, $bound:path) => {
    impl<F: $bound> $ty<F> {
      /// Attempts to receive one item without blocking.
      #[inline]
      pub fn try_recv(&self) -> Result<F::Item, TryRecvErr> {
        try_recv_shared(&self.shared)
      }

      /// Receives one item, blocking until one arrives or all senders close.
      #[inline]
      pub fn recv(&self) -> Result<F::Item, RecvErr> {
        match recv_shared(&self.shared, None) {
          Ok(val) => Ok(val),
          Err(RecvTimeoutErr::Closed | RecvTimeoutErr::Timeout) => Err(RecvErr),
        }
      }

      /// Receives one item, blocking at most `dur`.
      #[inline]
      pub fn recv_timeout(&self, dur: Duration) -> Result<F::Item, RecvTimeoutErr> {
        recv_shared(&self.shared, Some(deadline_after(Instant::now(), dur)))
      }

      /// Pops up to `max_cnt` available items without blocking into `out_li`; returns count popped.
      #[inline]
      pub fn recv_batch(&self, out_li: &mut Vec<F::Item>, max_cnt: usize) -> usize {
        recv_batch_shared(&self.shared, out_li, max_cnt)
      }

      /// Returns a non-blocking iterator yielding all currently buffered items.
      #[inline]
      pub fn try_iter(&self) -> impl Iterator<Item = F::Item> + '_ {
        from_fn(|| self.try_recv().ok())
      }

      /// Returns a blocking iterator yielding items until all senders disconnect.
      #[inline]
      pub fn iter(&self) -> impl Iterator<Item = F::Item> + '_ {
        from_fn(|| self.recv().ok())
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

      /// Returns `true` if the queue is currently empty.
      #[inline]
      pub fn is_empty(&self) -> bool {
        self.shared.is_empty()
      }

      /// Returns `true` if bounded capacity is currently full.
      #[inline]
      pub fn is_full(&self) -> bool {
        self.shared.is_full()
      }

      /// Returns `true` once all senders have dropped.
      #[inline]
      pub fn is_closed(&self) -> bool {
        self.shared.is_rx_closed()
      }

      /// Current active sender handle count.
      #[inline]
      pub fn tx_cnt(&self) -> usize {
        self.shared.tx_cnt()
      }

      /// Current active receiver handle count.
      #[inline]
      pub fn rx_cnt(&self) -> usize {
        self.shared.rx_cnt()
      }
    }
  };
}

impl<F: Flavor> Rx<F> {
  #[inline]
  pub(crate) fn from_shared(shared: Arc<ChanShared<F>>) -> Self {
    Self {
      shared,
      _no_sync: PhantomData,
    }
  }

  /// Zero-copy conversion to an exclusive async receiver handle.
  #[inline]
  pub fn into_async(self) -> AsyncRx<F> {
    let md = ManuallyDrop::new(self);
    // SAFETY: `md` suppresses `Drop`, preserving `rx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    AsyncRx::from_shared(shared)
  }
}

impl_block_rx!(Rx, Flavor);

impl<F: Flavor> Drop for Rx<F> {
  fn drop(&mut self) {
    self.shared.dec_rx();
  }
}

/// Owning blocking iterator draining `Rx<F>` until channel close.
pub struct RxIter<F: Flavor>(Rx<F>);

impl<F: Flavor> Iterator for RxIter<F> {
  type Item = F::Item;

  #[inline]
  fn next(&mut self) -> Option<Self::Item> {
    self.0.recv().ok()
  }
}

impl<F: Flavor> IntoIterator for Rx<F> {
  type Item = F::Item;
  type IntoIter = RxIter<F>;

  #[inline]
  fn into_iter(self) -> Self::IntoIter {
    RxIter(self)
  }
}

/// Shared cloneable blocking receiver handle (`Send + Sync + Clone`).
pub struct MRx<F: FlavorMc> {
  pub(crate) shared: Arc<ChanShared<F>>,
}

// SAFETY: `F: FlavorMc` guarantees thread-safe multi-consumer dequeue and `MultiWait`.
unsafe impl<F: FlavorMc> Send for MRx<F> {}
// SAFETY: `MRx` shares `ChanShared<F>` cleanly across threads.
unsafe impl<F: FlavorMc> Sync for MRx<F> {}

impl<F: FlavorMc> MRx<F> {
  #[inline]
  pub(crate) fn from_shared(shared: Arc<ChanShared<F>>) -> Self {
    Self { shared }
  }

  /// Zero-copy conversion to a shared async receiver handle.
  #[inline]
  pub fn into_async(self) -> MAsyncRx<F> {
    let md = ManuallyDrop::new(self);
    // SAFETY: `md` suppresses `Drop`, preserving `rx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    MAsyncRx::from_shared(shared)
  }

  /// Downgrades to a non-owning weak handle.
  #[inline]
  pub fn downgrade(&self) -> WeakRx<F> {
    WeakRx {
      shared: Arc::downgrade(&self.shared),
    }
  }
}

impl_block_rx!(MRx, FlavorMc);

impl<F: FlavorMc> Clone for MRx<F> {
  #[inline]
  fn clone(&self) -> Self {
    self.shared.inc_rx();
    Self {
      shared: Arc::clone(&self.shared),
    }
  }
}

impl<F: FlavorMc> Drop for MRx<F> {
  fn drop(&mut self) {
    self.shared.dec_rx();
  }
}

impl<F: FlavorMc> From<Rx<F>> for MRx<F> {
  #[inline]
  fn from(rx: Rx<F>) -> Self {
    let md = ManuallyDrop::new(rx);
    // SAFETY: transfers ownership cleanly without changing `rx_cnt`.
    let shared = unsafe { ptr::read(&raw const md.shared) };
    Self { shared }
  }
}

/// Owning blocking iterator draining `MRx<F>` until channel close.
pub struct MRxIter<F: FlavorMc>(MRx<F>);

impl<F: FlavorMc> Iterator for MRxIter<F> {
  type Item = F::Item;

  #[inline]
  fn next(&mut self) -> Option<Self::Item> {
    self.0.recv().ok()
  }
}

impl<F: FlavorMc> IntoIterator for MRx<F> {
  type Item = F::Item;
  type IntoIter = MRxIter<F>;

  #[inline]
  fn into_iter(self) -> Self::IntoIter {
    MRxIter(self)
  }
}

/// Non-owning receiver handle upgradeable while at least one strong receiver exists.
pub struct WeakRx<F: FlavorMc> {
  shared: Weak<ChanShared<F>>,
}

impl<F: FlavorMc> WeakRx<F> {
  /// Attempts to upgrade into a strong `MRx` if `rx_cnt > 0`.
  #[inline]
  pub fn upgrade(&self) -> Option<MRx<F>> {
    let arc = self.shared.upgrade()?;
    if arc.try_inc_rx() {
      Some(MRx::from_shared(arc))
    } else {
      None
    }
  }
}

impl<F: FlavorMc> Clone for WeakRx<F> {
  #[inline]
  fn clone(&self) -> Self {
    Self {
      shared: Weak::clone(&self.shared),
    }
  }
}
