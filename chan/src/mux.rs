//! Weighted batch-draining homogeneous `Multiplex` / `Mux` stream backed by `SelState`.

use core::{
  future::{Future, poll_fn},
  task::Poll,
  time::Duration,
};
use std::{sync::Arc, time::Instant};

use hio_queue::{Backoff, RawQueue};

use crate::{
  block_tx::MTx,
  error::{RecvErr, RecvTimeoutErr, TryRecvErr},
  flavor::{FlavorMp, FlavorNew, FlavorSelect},
  sel_state::{SelArmed, SelArmedGuard, SelAsyncGuard, SelHandle, SelState},
  shared::{ChanShared, async_sc_cap, deadline_after},
  stream::race_timer,
  wait::WaitReg,
};
#[cfg(feature = "rt")]
use crate::{rt::wait_wheel, ui_wake::ChanUiGate};

/// Default batch drain quota per selected channel before rotating to the next ready stream.
///
/// Above the common bounded capacity (`100`), so one turn drains a full ring
/// through the cached pop path and only the final empty probe reads a
/// producer-owned line. Shorter quotas re-scan every stream several times per
/// ring, and each scan costs a remote cursor load: on the four-stream
/// `multiplex4` scene a quota of 128 measures about 10ns per message against
/// 12-13ns at 32, matching `crossfire`'s default.
pub const DEFAULT_WEIGHT: usize = 128;

struct MuxChan<F: FlavorSelect> {
  shared: Arc<ChanShared<F>>,
  weight: usize,
  closed: bool,
}

/// Homogeneous multi-channel multiplexer draining cached bursts sequentially in O(1) switches.
pub struct Multiplex<F: FlavorSelect> {
  state: Arc<SelState>,
  chan_li: Vec<MuxChan<F>>,
  cur_idx: usize,
  cur_quota: usize,
  /// Streams not latched closed yet, so `try_recv` settles closure in O(1).
  open_cnt: usize,
  /// Set between [`SelArmed::arm_all`] calls, while senders mark the bitmap.
  armed: bool,
  /// Whether every attached stream uses the SC wake protocol, i.e. whether the
  /// selector's own arm edge may use a hardware fence instead of the
  /// process-wide flush. One asymmetric stream forces the flush, which is sound
  /// for both kinds.
  sc_all: bool,
}

/// Concise alias for [`Multiplex`].
pub type Mux<F> = Multiplex<F>;

impl<F: FlavorSelect> Default for Multiplex<F> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<F: FlavorSelect> Multiplex<F> {
  /// Constructs an empty multiplexer with `DEFAULT_WEIGHT` batch affinity.
  pub fn new() -> Self {
    Self {
      state: SelState::new(),
      chan_li: Vec::new(),
      cur_idx: 0,
      cur_quota: 0,
      open_cnt: 0,
      armed: false,
      sc_all: true,
    }
  }

  /// Creates and attaches a new bounded stream sender with `DEFAULT_WEIGHT`.
  #[inline]
  pub fn bounded_tx(&mut self, cap: usize) -> MTx<F>
  where
    F: FlavorNew + FlavorMp,
  {
    self.bounded_tx_with_weight(cap, DEFAULT_WEIGHT)
  }

  /// Creates and attaches a new stream sender configured with per-turn drain weight `weight.max(1)`.
  pub fn bounded_tx_with_weight(&mut self, cap: usize, weight: usize) -> MTx<F>
  where
    F: FlavorNew + FlavorMp,
  {
    let slot_idx = self.chan_li.len();
    // A flavor may ignore the requested bound (unbounded queues) or fix it
    // (`One`), so the stream's protocol follows the constructed queue's own
    // capacity. The selector keeps the strictest edge any attached stream needs.
    let flavor = F::new(cap);
    let sc = async_sc_cap(flavor.queue().cap());
    self.sc_all &= sc;
    let shared = ChanShared::new_sc(flavor, sc, false);
    let handle = SelHandle::new(Arc::clone(&self.state), slot_idx);
    shared.rx_wait.add_sel(handle);
    self.chan_li.push(MuxChan {
      shared: Arc::clone(&shared),
      weight: weight.max(1),
      closed: false,
    });
    self.open_cnt += 1;
    MTx::from_shared(shared)
  }

  #[inline(always)]
  fn pop_cached_slot(chan_li: &[MuxChan<F>], idx: usize) -> Option<F::Item> {
    // SAFETY: callers validate `idx < chan_li.len()`.
    let ch = unsafe { chan_li.get_unchecked(idx) };
    if ch.closed {
      return None;
    }
    if let Some(val) = ch.shared.inner.queue().try_pop_cached() {
      ch.shared.on_recv();
      return Some(val);
    }
    None
  }

  #[inline]
  fn pop_on_bit_slot(state: &SelState, chan_li: &mut [MuxChan<F>], idx: usize) -> Option<F::Item> {
    let ch = chan_li.get_mut(idx)?;
    if ch.closed {
      state.clear_bit(idx);
      return None;
    }
    // Clear the readiness bit *before* probing: a sender that pushes afterwards
    // sets the bit again, so its edge is never wiped by this clear.
    state.clear_bit(idx);
    if let Some(val) = ch.shared.inner.queue().try_pop_cached() {
      ch.shared.on_recv();
      return Some(val);
    }
    if let Some(val) = ch.shared.inner.queue().try_pop() {
      ch.shared.on_recv();
      return Some(val);
    }
    if ch.shared.is_rx_closed() && ch.shared.inner.queue().is_empty() {
      ch.closed = true;
    }
    None
  }

  /// One linear-sweep probe: a single pop attempt that touches no producer-owned line.
  ///
  /// A miss reads only the head slot: probing the sender count or the queue
  /// length would pull the line the producer writes on every push, which
  /// stalls the sweep on multi-cluster chips.
  #[inline]
  fn pop_scan_slot(chan_li: &[MuxChan<F>], idx: usize) -> Option<F::Item> {
    // SAFETY: callers validate `idx < chan_li.len()`.
    let ch = unsafe { chan_li.get_unchecked(idx) };
    if ch.closed {
      return None;
    }
    if let Some(val) = ch.shared.inner.queue().try_pop() {
      ch.shared.on_recv();
      return Some(val);
    }
    None
  }

  /// Latches every closed stream, `true` while at least one stream stays open.
  #[cold]
  #[inline(never)]
  fn settle_closed(&mut self) -> bool {
    for ch in &mut self.chan_li {
      if ch.closed {
        continue;
      }
      if ch.shared.is_rx_closed() && ch.shared.inner.queue().is_empty() {
        ch.closed = true;
        self.open_cnt -= 1;
      }
    }
    self.open_cnt != 0
  }

  /// Scans set bitmap words once without barriers, full close sweep, or `Arc` clones.
  ///
  /// Senders mark the bitmap only while this multiplexer is armed, so a
  /// polling (unarmed) consumer falls through to a linear sweep from the
  /// stream after the last one drained.
  #[inline]
  fn try_recv_fast(&mut self) -> Option<F::Item> {
    let n = self.chan_li.len();
    let mut scan_cnt = n;
    if self.cur_quota > 0 && self.cur_idx < n {
      if let Some(val) = Self::pop_cached_slot(&self.chan_li, self.cur_idx) {
        self.cur_quota -= 1;
        return Some(val);
      }
      self.cur_quota = 0;
      scan_cnt = n - 1;
    }

    if n == 0 {
      return None;
    }
    let next = self.cur_idx + 1;
    let start_idx = if next >= n { 0 } else { next };
    if self.armed {
      let state = &self.state;
      let chan_li = &mut self.chan_li;
      let cur_idx = &mut self.cur_idx;
      let cur_quota = &mut self.cur_quota;
      let open_cnt = &mut self.open_cnt;
      let found = state.find_ready_from(start_idx, |idx| {
        let was_open = chan_li.get(idx).is_some_and(|ch| !ch.closed);
        let val = Self::pop_on_bit_slot(state, chan_li, idx);
        if was_open && chan_li[idx].closed {
          *open_cnt -= 1;
        }
        let val = val?;
        *cur_idx = idx;
        *cur_quota = chan_li[idx].weight.saturating_sub(1);
        Some(val)
      });
      if found.is_some() {
        return found;
      }
    }
    for off in 0..scan_cnt {
      // `start_idx + off` stays below `2 * n`, so a compare wraps it.
      let idx = start_idx + off;
      let idx = if idx >= n { idx - n } else { idx };
      if let Some(val) = Self::pop_scan_slot(&self.chan_li, idx) {
        self.cur_idx = idx;
        self.cur_quota = self.chan_li[idx].weight.saturating_sub(1);
        return Some(val);
      }
    }
    None
  }

  /// Checks after a park fence whether any non-closed stream has buffered data or closed.
  fn has_ready_post_barrier(&mut self) -> bool {
    if self.state.any_ready() {
      return true;
    }
    for (idx, ch) in self.chan_li.iter_mut().enumerate() {
      if ch.closed {
        continue;
      }
      if !ch.shared.inner.queue().is_empty() || ch.shared.is_rx_closed() {
        self.state.notify(idx);
        return true;
      }
    }
    false
  }

  /// Attempts to pop one item across streams cleanly with weighted batch affinity.
  #[inline]
  pub fn try_recv(&mut self) -> Result<F::Item, TryRecvErr> {
    if self.open_cnt == 0 {
      return Err(TryRecvErr::Closed);
    }
    // Only a full miss settles which streams closed: a hit stays off the
    // sender counts and queue lengths.
    match self.try_recv_fast() {
      Some(val) => Ok(val),
      None if self.settle_closed() => Err(TryRecvErr::Empty),
      None => Err(TryRecvErr::Closed),
    }
  }

  /// Blocks until an item arrives from any stream or all streams close.
  pub fn recv(&mut self) -> Result<F::Item, RecvErr> {
    match self.recv_deadline(None) {
      Ok(val) => Ok(val),
      Err(RecvTimeoutErr::Closed | RecvTimeoutErr::Timeout) => Err(RecvErr),
    }
  }

  /// Blocks for at most `dur` until an item arrives or all streams close.
  pub fn recv_timeout(&mut self, dur: Duration) -> Result<F::Item, RecvTimeoutErr> {
    self.recv_deadline(Some(deadline_after(Instant::now(), dur)))
  }

  fn recv_deadline(&mut self, deadline: Option<Instant>) -> Result<F::Item, RecvTimeoutErr> {
    if let Some(val) = self.try_recv_fast() {
      return Ok(val);
    }
    let mut backoff = Backoff::for_selector_wait();
    while !backoff.is_done() {
      backoff.snooze();
      if let Some(val) = self.try_recv_fast() {
        // The spin budget succeeded; no time-based hook remains.
        return Ok(val);
      }
    }

    let state = Arc::clone(&self.state);
    let mut armed = false;
    let res = loop {
      match self.try_recv() {
        Ok(v) => break Ok(v),
        Err(TryRecvErr::Closed) => break Err(RecvTimeoutErr::Closed),
        Err(TryRecvErr::Empty) => {}
      }
      let rem = match deadline {
        None => None,
        Some(dl) => {
          let now = Instant::now();
          if now >= dl {
            break Err(RecvTimeoutErr::Timeout);
          }
          Some(dl - now)
        }
      };
      self.arm_all(true);
      armed = true;
      let _woke = state.wait_blocking(rem, || self.has_ready_post_barrier());
    };
    if armed {
      self.arm_all(false);
    }
    res
  }

  /// Asynchronously pops next ready item across all multiplexed streams.
  pub async fn recv_async(&mut self) -> Result<F::Item, RecvErr> {
    // An immediately ready pop must not pay the two `Arc` clones and drops
    // that the arm/disarm guards below need.
    match self.try_recv() {
      Ok(val) => return Ok(val),
      Err(TryRecvErr::Closed) => return Err(RecvErr),
      Err(TryRecvErr::Empty) => {}
    }
    let state = Arc::clone(&self.state);
    let _disarm = SelAsyncGuard::new(Arc::clone(&state));
    let mut mux = SelArmedGuard::new(self);
    poll_fn(|cx| match mux.get().try_recv() {
      Ok(val) => Poll::Ready(Ok(val)),
      Err(TryRecvErr::Closed) => Poll::Ready(Err(RecvErr)),
      Err(TryRecvErr::Empty) => {
        mux.set_armed(true);
        // The arm edge must cover every attached stream: one asymmetric stream
        // forces the process-wide flush, which also pairs with the SC streams'
        // per-message fence.
        let sc_all = mux.get().sc_all;
        if state.arm_async(cx.waker(), sc_all, || mux.get().has_ready_post_barrier()) {
          cx.waker().wake_by_ref();
        }
        Poll::Pending
      }
    })
    .await
  }

  /// Asynchronously pops racing against `timer`.
  pub async fn recv_with_timer<'t, TF>(&mut self, timer: TF) -> Result<F::Item, RecvTimeoutErr>
  where
    TF: Future<Output = ()> + 't,
  {
    let state = Arc::clone(&self.state);
    race_timer(
      self.recv_async(),
      timer,
      |res| res.map_err(|RecvErr| RecvTimeoutErr::Closed),
      |_| {
        // The raced future drops with this call, and its guard disarms every
        // stream; disarm here too so the timeout path never leaves them armed.
        state.disarm_async();
        Err(RecvTimeoutErr::Timeout)
      },
    )
    .await
  }

  /// Asynchronously pops racing against `hio_exec`'s 4KB timing wheel (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  pub async fn recv_timeout_async(&mut self, dur: Duration) -> Result<F::Item, RecvTimeoutErr> {
    self.recv_with_timer(wait_wheel(dur)).await
  }

  /// Binds a coalesced UI wake adapter firing once per frame across all streams (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  pub fn bind_ui_wake<A: hio_trait::UiWakeAdapter + 'static>(&self, adapter: A) -> Arc<ChanUiGate> {
    self.state.bind_ui(adapter)
  }
}

impl<F: FlavorSelect> SelArmed for Multiplex<F> {
  /// Senders pay nothing for a bound multiplexer until it is armed, so
  /// callers arm right before sleeping and disarm as soon as they poll again.
  fn arm_all(&mut self, armed: bool) {
    // A wake clears the per-registry armed bit so later senders in the same
    // burst stay on the fast path. Re-arming must therefore restore every
    // registry even when the local flag already reads armed; only a redundant
    // disarm can be skipped.
    if !armed && !self.armed {
      return;
    }
    self.armed = armed;
    // Published first: every registry derives its armed flag from it.
    self.state.set_armed(armed);
    for ch in &self.chan_li {
      if armed {
        if !ch.closed {
          ch.shared.rx_wait.arm_sel();
        }
      } else {
        ch.shared.rx_wait.disarm_sel();
      }
    }
  }
}

impl<F: FlavorSelect> Drop for Multiplex<F> {
  fn drop(&mut self) {
    let state_ptr = Arc::as_ptr(&self.state);
    for ch in &self.chan_li {
      ch.shared.rx_wait.remove_sel(state_ptr);
      // The multiplexer is the sole receiver of every attached stream, so
      // releasing that endpoint unblocks senders that would otherwise park on
      // a full ring forever.
      ch.shared.dec_rx();
    }
    self.state.disarm_async();
  }
}
