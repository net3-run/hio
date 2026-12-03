//! Per-core cooperative time-slice preemption and weighted fair queueing.
//!
//! Preemption deadlines live in a thread-local plain `Cell`, keeping hot checks
//! free of atomic operations across Linux, macOS and Windows. Tasks execute on
//! up to [`MAX_SCHED_GROUP`] scheduling groups per core; group `0` uses the
//! fast L1 `ReadyQueue`, while groups `1..8` use intrusive
//! FIFO/LIFO chains selected by minimum scaled virtual runtime (`vruntime`).

#[cfg(feature = "std")]
use core::time::Duration;
use core::{
  cell::Cell,
  future::Future,
  marker::PhantomData,
  pin::Pin,
  ptr::NonNull,
  task::{Context, Poll},
};
#[cfg(feature = "std")]
use std::time::Instant;

use crate::{
  exec::is_root_waker,
  queue::{chain_push, pop_lifo_first, release_queue_ref},
  task::{
    FLAG_YIELD_FIFO, TaskHdr, current_polled_task, queue_next_get, queue_next_set, slot_flag_get,
    slot_flag_set,
  },
  tls,
  waker::local_waker_hdr,
};

/// Anchor that maps an `Instant` deadline onto the scheduler timeline.
///
/// Only the host has a monotonic `Instant`; a bare target names no such type,
/// so the parameter degenerates to `()` there and the cooperative slice falls
/// back to a poll count.
#[cfg(feature = "std")]
pub(crate) type ClockAnchor = Option<(Instant, u64)>;

/// Bare counterpart of [`ClockAnchor`]: no host instant exists.
#[cfg(not(feature = "std"))]
pub(crate) type ClockAnchor = ();

/// Maximum number of scheduling groups available per core.
pub const MAX_SCHED_GROUP: usize = 8;

/// Default fair-share weight assigned to every newly initialized group.
pub const DEFAULT_SHARE: u32 = 1000;

/// Default wall-clock cooperative time slice in nanoseconds (500 microseconds).
pub const DEFAULT_PREEMPT_SLICE_NS: u64 = 500_000;

/// Base denominator used when scaling elapsed time into virtual runtime.
const BASE_SHARE: u128 = DEFAULT_SHARE as u128;

/// Fractional bits of the precomputed reciprocal share.
///
/// A charge becomes one multiply and one shift instead of a 128-bit division,
/// and the rounding error of the reciprocal stays far below one nanosecond of
/// virtual time over a full scheduling window.
const RECIP_SHIFT: u32 = 32;

/// Precomputes the fixed-point reciprocal of `share` scaled by [`BASE_SHARE`].
///
/// The hot [`SchedGroupTable::charge`] path multiplies the elapsed time by this
/// value and shifts it right, which reproduces `dt_ns * DEFAULT_SHARE / share`
/// without a division. Shares that divide `BASE_SHARE << RECIP_SHIFT` exactly,
/// such as the default `1000` and the common `100`, convert without any error.
#[inline]
const fn inv_share_of(share: u32) -> u64 {
  let share = if share == 0 { 1 } else { share };
  ((BASE_SHARE << RECIP_SHIFT) / share as u128) as u64
}

/// Virtual runtime offset triggering a rebase across active groups.
///
/// The offset only carries the inter-group debt, so rebasing it keeps the WFQ
/// ordering untouched while leaving enough headroom for the share-scaled
/// deltas: even a `1:1000` weight ratio stays `2^50` below `u64::MAX` when the
/// offset is rebased every ~18 minutes of CPU time for the least-charged group.
const REBASE_THRESHOLD: u64 = 1_u64 << 40;

/// Number of cheap counter decrements skipped before sampling the host clock.
const SAMPLE_STRIDE: u8 = 15;

/// Identifier of one per-core weighted scheduling group (`0..MAX_SCHED_GROUP`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SchedGroup(u8);

impl SchedGroup {
  /// Default scheduling group used by root tasks and plain [`crate::spawn_local`].
  pub const DEFAULT: Self = Self(0);

  /// Total number of groups supported per core.
  pub const MAX: usize = MAX_SCHED_GROUP;

  /// Converts a raw group index in `0..MAX_SCHED_GROUP` into a [`SchedGroup`].
  #[inline]
  pub const fn from_raw(id: u8) -> Option<Self> {
    if (id as usize) < MAX_SCHED_GROUP {
      Some(Self(id))
    } else {
      None
    }
  }

  /// Returns the zero-based raw group identifier.
  #[inline]
  pub const fn as_u8(self) -> u8 {
    self.0
  }

  /// Returns the zero-based table index.
  #[inline]
  pub const fn index(self) -> usize {
    self.0 as usize
  }
}

impl Default for SchedGroup {
  #[inline]
  fn default() -> Self {
    Self::DEFAULT
  }
}

/// Intrusive single-group queue for auxiliary groups `1..MAX_SCHED_GROUP`.
///
/// Mirrors the LIFO-slot streak cap and intrusive overflow FIFO chain of
/// the crate's `ReadyQueue` with zero heap allocation.
pub(crate) struct GroupQueue {
  lifo_slot: Option<NonNull<TaskHdr>>,
  lifo_streak: u8,
  head: Option<NonNull<TaskHdr>>,
  tail: Option<NonNull<TaskHdr>>,
  len: usize,
}

impl GroupQueue {
  /// Creates an empty group queue.
  pub(crate) const fn new() -> Self {
    Self {
      lifo_slot: None,
      lifo_streak: 0,
      head: None,
      tail: None,
      len: 0,
    }
  }

  /// Whether this group holds no queued tasks.
  #[inline]
  pub(crate) const fn is_empty(&self) -> bool {
    self.len == 0
  }

  /// Appends `hdr` at the FIFO tail.
  ///
  /// # Safety
  ///
  /// `hdr` must point to a live `TaskCell` owned by the current thread, carry
  /// one unqueued local reference, and not be linked into any other ready queue.
  pub(crate) unsafe fn push_fifo(&mut self, hdr: NonNull<TaskHdr>) {
    // SAFETY: forwarded from this method's contract.
    unsafe { chain_push(&mut self.head, &mut self.tail, hdr) };
    self.len += 1;
  }

  /// Places `hdr` in the LIFO slot, pushing any displaced task to FIFO.
  ///
  /// # Safety
  ///
  /// Same ownership requirements as [`Self::push_fifo`].
  pub(crate) unsafe fn push_lifo(&mut self, hdr: NonNull<TaskHdr>) {
    if let Some(prev) = self.lifo_slot.replace(hdr) {
      // SAFETY: the displaced entry is already owned by this group, so it
      // fulfils the same invariant as a new argument.
      unsafe { chain_push(&mut self.head, &mut self.tail, prev) };
    }
    self.len += 1;
  }

  /// Removes the next task while enforcing the LIFO streak cap.
  ///
  /// The arbitration lives in [`pop_lifo_first`], which Group 0 shares, so a
  /// task that keeps waking itself can never starve the FIFO end here either.
  pub(crate) fn pop(&mut self) -> Option<NonNull<TaskHdr>> {
    let Self {
      lifo_slot,
      lifo_streak,
      head,
      tail,
      len,
    } = self;
    let hdr = pop_lifo_first(lifo_slot, lifo_streak, || pop_chain_fifo(head, tail))?;
    *len -= 1;
    Some(hdr)
  }

  /// Releases every task reference queued in this group.
  pub(crate) fn clear(&mut self) {
    while let Some(hdr) = self.pop() {
      release_queue_ref(hdr);
    }
  }
}

/// Removes the oldest entry from one intrusive FIFO chain.
///
/// Free of any queue borrow so [`pop_lifo_first`] can serve the LIFO slot and
/// the chain end in one arbitration step.
#[inline]
fn pop_chain_fifo(
  head: &mut Option<NonNull<TaskHdr>>,
  tail: &mut Option<NonNull<TaskHdr>>,
) -> Option<NonNull<TaskHdr>> {
  let hdr = (*head)?;
  *head = queue_next_get(hdr);
  queue_next_set(hdr, None);
  if head.is_none() {
    *tail = None;
  }
  Some(hdr)
}

impl Drop for GroupQueue {
  fn drop(&mut self) {
    self.clear();
  }
}

/// Per-core WFQ scheduling table covering groups `0..MAX_SCHED_GROUP`.
pub(crate) struct SchedGroupTable {
  share_li: [u32; MAX_SCHED_GROUP],
  inv_share_li: [u64; MAX_SCHED_GROUP],
  vruntime_li: [u64; MAX_SCHED_GROUP],
  extra_li: [GroupQueue; MAX_SCHED_GROUP - 1],
  non_default_mask: u8,
}

impl SchedGroupTable {
  /// Creates a table with default equal shares across all groups.
  pub(crate) const fn new() -> Self {
    Self {
      share_li: [DEFAULT_SHARE; MAX_SCHED_GROUP],
      inv_share_li: [inv_share_of(DEFAULT_SHARE); MAX_SCHED_GROUP],
      vruntime_li: [0; MAX_SCHED_GROUP],
      extra_li: [const { GroupQueue::new() }; MAX_SCHED_GROUP - 1],
      non_default_mask: 0,
    }
  }

  /// Sets the scheduling share of `group` (`0` clamps to `1`).
  #[inline]
  pub(crate) fn set_share(&mut self, group: SchedGroup, share: u32) {
    let share = share.max(1);
    self.share_li[group.index()] = share;
    // The reciprocal is refreshed here alone, so `charge` never divides.
    self.inv_share_li[group.index()] = inv_share_of(share);
  }

  /// Returns the current scheduling share of `group`.
  #[inline]
  pub(crate) fn share(&self, group: SchedGroup) -> u32 {
    self.share_li[group.index()]
  }

  /// Bitmask of non-empty groups among `1..MAX_SCHED_GROUP`.
  #[inline]
  pub(crate) const fn non_default_mask(&self) -> u8 {
    self.non_default_mask
  }

  /// Minimum `vruntime` across active groups indicated by `mask`.
  ///
  /// Returns `None` for an empty mask instead of a sentinel value, so callers
  /// never confuse "no group is runnable" with a real zero-sized virtual time.
  fn min_vruntime(&self, mask: u8) -> Option<u64> {
    let mut min_v: Option<u64> = None;
    let mut rem = mask;
    while rem != 0 {
      let gid = rem.trailing_zeros() as usize;
      rem &= rem - 1;
      let v = self.vruntime_li[gid];
      min_v = Some(min_v.map_or(v, |cur| cur.min(v)));
    }
    min_v
  }

  /// Normalizes Group `0` `vruntime` when it wakes up alongside active extra groups.
  ///
  /// An idle group must not bank the virtual time the active groups spent while
  /// it had nothing to run, otherwise its first wake-up would monopolize the
  /// core until it repaid that imaginary debt. Raising it to the least-charged
  /// active extra group keeps it immediately eligible (it ties that group, and
  /// `pick_wfq` breaks the tie towards the lower index) without granting a
  /// burst.
  #[inline]
  pub(crate) fn normalize_group0_on_wake(&mut self) {
    let Some(min_other) = self.min_vruntime(self.non_default_mask) else {
      return;
    };
    if self.vruntime_li[0] < min_other {
      self.vruntime_li[0] = min_other;
    }
  }

  /// Drops every accumulated virtual runtime once the core has gone idle.
  ///
  /// An entirely idle core owes no virtual time to anyone, so carrying the debt
  /// of the previous active window forward would make a high-share group pay for
  /// time it never consumed as soon as work returns. Group 0 is reset as well,
  /// because no pairwise debt survives across an idle window either.
  #[inline]
  pub(crate) fn reset_vruntime_on_idle(&mut self) {
    self.vruntime_li.fill(0);
  }

  /// Enqueues `hdr` into extra group `gid` (`1..MAX_SCHED_GROUP`), returning the
  /// updated `non_default_mask`.
  ///
  /// # Safety
  ///
  /// `hdr` must point to a live `TaskCell` owned by the current thread and carry
  /// one unqueued local reference. `gid` must lie in `1..MAX_SCHED_GROUP`.
  pub(crate) unsafe fn push_extra(
    &mut self,
    gid: u8,
    hdr: NonNull<TaskHdr>,
    fifo: bool,
    group0_active: bool,
    self_requeue: bool,
  ) -> u8 {
    let idx = usize::from(gid) - 1;
    let bit = 1_u8 << gid;
    if (self.non_default_mask & bit) == 0 {
      // A group that was idle while others ran wakes up with a stale, too-low
      // virtual runtime. Raising it to the least-charged runnable group avoids
      // the wake-up burst that would otherwise starve every other group. A
      // self-requeue is excluded: that group never stopped being runnable, so
      // its current virtual runtime is already the fair one.
      if !self_requeue
        && let Some(floor) = self.min_vruntime(self.non_default_mask | u8::from(group0_active))
      {
        let slot = &mut self.vruntime_li[usize::from(gid)];
        if *slot < floor {
          *slot = floor;
        }
      }
      self.non_default_mask |= bit;
    }
    let q = &mut self.extra_li[idx];
    // SAFETY: caller transfers one unqueued owner-thread task reference.
    unsafe {
      if fifo {
        q.push_fifo(hdr);
      } else {
        q.push_lifo(hdr);
      }
    }
    self.non_default_mask
  }

  /// Picks the active group with the lowest virtual runtime.
  #[inline]
  pub(crate) fn pick_wfq(&self, group0_active: bool) -> Option<usize> {
    let mut rem = self.non_default_mask | u8::from(group0_active);
    if rem == 0 {
      return None;
    }
    let mut best_gid = rem.trailing_zeros() as usize;
    let mut best_v = self.vruntime_li[best_gid];
    rem &= rem - 1;
    while rem != 0 {
      let gid = rem.trailing_zeros() as usize;
      rem &= rem - 1;
      let v = self.vruntime_li[gid];
      if v < best_v {
        best_v = v;
        best_gid = gid;
      }
    }
    Some(best_gid)
  }

  /// Pops one task from extra group `gid` (`1..MAX_SCHED_GROUP`) and refreshes
  /// `non_default_mask`.
  ///
  /// The bit is cleared whenever the group ends up empty, including the
  /// defensive miss where the queue already was empty. Without that case a
  /// permanently set bit for a group with nothing to run makes [`Self::pick_wfq`]
  /// return it forever, turning the drive loop and the shutdown drain into spin
  /// loops.
  pub(crate) fn pop_extra(&mut self, gid: usize) -> Option<NonNull<TaskHdr>> {
    let q = &mut self.extra_li[gid - 1];
    let hdr = q.pop();
    if q.is_empty() {
      self.non_default_mask &= !(1_u8 << gid);
    }
    hdr
  }

  /// Pops one task from any non-empty auxiliary group during shutdown.
  pub(crate) fn pop_any_extra(&mut self) -> Option<NonNull<TaskHdr>> {
    let mask = self.non_default_mask;
    if mask == 0 {
      return None;
    }
    let gid = mask.trailing_zeros() as usize;
    self.pop_extra(gid)
  }

  /// Accounts `dt_ns` of execution time to `gid` scaled by its fair share.
  ///
  /// The scaled delta is clamped instead of truncated, so a pathological poll
  /// duration can never wrap a virtual runtime and silently invert the WFQ
  /// order; the rebase then subtracts the common offset from every group, which
  /// keeps the pair-wise debt (the only value `pick_wfq` compares) unchanged.
  /// The share scaling is one multiply and one shift by the precomputed
  /// reciprocal, so the hot path issues no integer division at all.
  #[inline]
  pub(crate) fn charge(&mut self, gid: usize, dt_ns: u64, active_mask: u8) {
    let scaled = u128::from(dt_ns.max(1)) * u128::from(self.inv_share_li[gid]);
    let delta = u64::try_from(scaled >> RECIP_SHIFT)
      .unwrap_or(u64::MAX)
      .max(1);
    self.vruntime_li[gid] = self.vruntime_li[gid].saturating_add(delta);
    let Some(min_v) = self.min_vruntime(active_mask) else {
      return;
    };
    if min_v > REBASE_THRESHOLD {
      for v in &mut self.vruntime_li {
        *v = v.saturating_sub(min_v);
      }
    }
  }
}

/// Monotonic reading of one cooperative slice on the current platform.
#[cfg(feature = "std")]
type Mono = Instant;
/// A bare target has no monotonic clock in `core`; the reading is unused.
#[cfg(not(feature = "std"))]
type Mono = u64;

/// Core-local cooperative time-slice preemption state.
pub(crate) struct PreemptState {
  /// Configured slice length in nanoseconds.
  slice_ns: Cell<u64>,
  /// Deadline of the active slice, unused on a bare target.
  deadline: Cell<Option<Mono>>,
  /// Set once the active slice expired.
  overdue: Cell<bool>,
  /// Set when the current task asked to yield.
  yielded: Cell<bool>,
  /// Cheap counter decrements left before the next expiry check.
  sample_rem: Cell<u8>,
}

impl PreemptState {
  /// Creates the state with the default slice.
  pub(crate) const fn new() -> Self {
    Self {
      slice_ns: Cell::new(DEFAULT_PREEMPT_SLICE_NS),
      deadline: Cell::new(None),
      overdue: Cell::new(false),
      yielded: Cell::new(false),
      // A bare target counts polls rather than reading a clock.
      sample_rem: Cell::new(if cfg!(feature = "std") {
        0
      } else {
        SAMPLE_STRIDE
      }),
    }
  }
}

/// Deadline of a slice armed now, in the platform monotonic reading.
#[cfg(feature = "std")]
#[inline]
fn mono_deadline(ns: u64) -> Mono {
  Instant::now() + Duration::from_nanos(ns)
}

/// Bare targets do not track a monotonic deadline.
#[cfg(not(feature = "std"))]
#[inline]
fn mono_deadline(_ns: u64) -> Mono {
  0
}

/// Sets the cooperative time slice duration in nanoseconds for future checks on
/// the current core thread.
///
/// Passing `0` requests preemption on every check. Restoring a non-zero slice
/// always clears the explicit-expiry flag, even when no deadline is armed yet,
/// so the very next check no longer reports an expansion that was already
/// withdrawn.
#[inline]
pub fn set_preempt_slice_ns(ns: u64) {
  let _ = tls::with_state(|state| {
    let st = state.preempt();
    st.slice_ns.set(ns);
    st.sample_rem.set(0);
    st.overdue.set(ns == 0);
    if ns == 0 {
      // A zero slice is driven purely by `overdue`; dropping the stale deadline
      // keeps the state readable and forces a fresh arm after restoring a slice.
      st.deadline.set(None);
    } else if st.deadline.get().is_some() {
      st.deadline.set(Some(mono_deadline(ns)));
    }
  });
}

/// Returns the cooperative time slice configured for the current core thread in nanoseconds.
#[inline]
pub fn preempt_slice_ns() -> u64 {
  tls::with_state(|state| state.preempt().slice_ns.get()).unwrap_or(DEFAULT_PREEMPT_SLICE_NS)
}

/// Forces a zero slice to report preemption on the very next check.
///
/// The deadline is cleared so a later non-zero slice re-arms from a fresh
/// reading instead of inheriting a stale one.
#[inline]
fn mark_zero_slice(st: &PreemptState) {
  st.deadline.set(None);
  st.overdue.set(true);
  st.sample_rem.set(0);
}

/// Arms the core time slice using a cached clock anchor and current tick timestamp
/// when available, avoiding an extra monotonic clock read in `block_on`.
#[cfg_attr(
  not(feature = "std"),
  expect(
    unused_variables,
    reason = "the bare build re-arms the slice by poll count"
  )
)]
#[inline]
pub(crate) fn preempt_arm_from_anchor(anchor: ClockAnchor, now_ns: u64) {
  let _ = tls::with_state(|state| {
    let st = state.preempt();
    st.yielded.set(false);
    let slice_ns = st.slice_ns.get();
    if slice_ns == 0 {
      mark_zero_slice(st);
      return;
    }
    st.overdue.set(false);
    #[cfg(feature = "std")]
    {
      let now = match anchor {
        Some((origin, anchor_ns)) => {
          origin + Duration::from_nanos(now_ns.saturating_sub(anchor_ns))
        }
        None => Instant::now(),
      };
      st.deadline.set(Some(now + Duration::from_nanos(slice_ns)));
    }
    #[cfg(not(feature = "std"))]
    {
      // No host instant exists, so the slice is re-armed by the poll counter.
      let _ = now_ns;
      st.deadline.set(None);
      st.sample_rem.set(SAMPLE_STRIDE);
    }
  });
}

/// Arms a fresh time slice from the host monotonic clock when none is active.
#[inline]
pub(crate) fn preempt_ensure_armed() {
  let _ = tls::with_state(|state| {
    let st = state.preempt();
    st.yielded.set(false);
    let slice_ns = st.slice_ns.get();
    if slice_ns == 0 {
      mark_zero_slice(st);
      return;
    }
    if st.deadline.get().is_none() || st.overdue.get() {
      st.overdue.set(false);
      st.deadline.set(Some(mono_deadline(slice_ns)));
    }
  });
}

/// Checks and resets preemption triggers after a polled task returns, returning
/// `true` if the round should yield back to I/O / WFQ selection.
#[inline]
pub(crate) fn preempt_take_trigger() -> bool {
  tls::with_state(|state| {
    let st = state.preempt();
    let triggered = st.yielded.replace(false) || st.overdue.get();
    if triggered {
      let slice_ns = st.slice_ns.get();
      st.overdue.set(slice_ns == 0);
      st.deadline.set(None);
    }
    triggered
  })
  .unwrap_or(false)
}

/// Samples the host monotonic clock and reports whether the active slice expired.
///
/// Only called once every [`SAMPLE_STRIDE`] checks, after [`preempt_need`]
/// consumed its cheap counter decrements. A bare target has no clock, so its
/// fallback treats one check per stride of polls as the expiry.
#[inline]
fn preempt_check_clock(st: &PreemptState) -> bool {
  let slice_ns = st.slice_ns.get();
  #[cfg(feature = "std")]
  {
    let now = Instant::now();
    match st.deadline.get() {
      Some(deadline) if now >= deadline => {
        st.overdue.set(true);
        true
      }
      Some(_) => {
        st.sample_rem.set(SAMPLE_STRIDE);
        false
      }
      None => {
        st.deadline.set(Some(now + Duration::from_nanos(slice_ns)));
        st.sample_rem.set(SAMPLE_STRIDE);
        false
      }
    }
  }
  #[cfg(not(feature = "std"))]
  {
    let _ = slice_ns;
    st.overdue.set(true);
    st.sample_rem.set(SAMPLE_STRIDE);
    true
  }
}

/// Shared core of every cooperative preemption check.
///
/// An explicit expiry, either a zero slice or a previously detected overrun,
/// returns `true` before the sampling counter is touched, so `need_preempt` and
/// `maybe_yield` observe the same state on their very next call. Otherwise the
/// hot path only decrements a thread-local counter and reads the monotonic clock
/// at most once every [`SAMPLE_STRIDE`] checks.
#[inline]
fn preempt_need(st: &PreemptState) -> bool {
  if st.overdue.get() {
    return true;
  }
  if st.slice_ns.get() == 0 {
    st.overdue.set(true);
    return true;
  }
  let rem = st.sample_rem.get();
  if rem > 0 {
    st.sample_rem.set(rem - 1);
    return false;
  }
  preempt_check_clock(st)
}

/// Reports whether the current core task has exhausted its cooperative time slice.
///
/// The fast path touches only thread-local cells and samples the host monotonic
/// clock every 16 calls, costing ~1 ns per invocation with zero atomic instructions.
#[inline]
pub fn need_preempt() -> bool {
  tls::with_state(|state| preempt_need(state.preempt())).unwrap_or(false)
}

/// Cooperatively yields back to the core scheduler only when the active time
/// slice has expired.
#[inline]
#[must_use = "a maybe_yield future does nothing unless awaited"]
pub fn maybe_yield() -> MaybeYield {
  MaybeYield {
    yielded: false,
    _marker: PhantomData,
  }
}

/// Future returned by [`maybe_yield`].
#[derive(Debug)]
pub struct MaybeYield {
  yielded: bool,
  _marker: PhantomData<*mut ()>,
}

impl Unpin for MaybeYield {}

impl Future for MaybeYield {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    let this = self.get_mut();
    if this.yielded {
      return Poll::Ready(());
    }
    // Reuse the sampled `need_preempt` path instead of reading the monotonic
    // clock on every poll: a pure CPU loop that awaits `maybe_yield` once per
    // iteration then pays one clock read per 16 iterations, and a zero slice
    // still short-circuits to a yield on the very first poll.
    let expired = tls::with_state(|state| preempt_need(state.preempt())).unwrap_or(false);
    if !expired {
      return Poll::Ready(());
    }
    // The trigger may only be consumed by a target that can actually yield.
    // Polling with a foreign waker (for example `Waker::noop`) must leave the
    // preemption state intact so the next real task still observes it.
    let hdr = local_waker_hdr(cx.waker()).or_else(current_polled_task);
    if hdr.is_none() && !is_root_waker(cx.waker()) {
      return Poll::Ready(());
    }
    this.yielded = true;
    let _ = tls::with_state(|state| {
      let st = state.preempt();
      st.yielded.set(true);
      st.overdue.set(false);
      st.deadline.set(None);
      st.sample_rem.set(0);
    });
    if let Some(hdr) = hdr {
      slot_flag_set(hdr, slot_flag_get(hdr) | FLAG_YIELD_FIFO);
    }
    // A root future has no task header to requeue, so waking its own waker is
    // the yield: the drive step then runs queued tasks before the root is
    // polled again, and the second poll of this future reports `Ready`.
    cx.waker().wake_by_ref();
    Poll::Pending
  }
}
