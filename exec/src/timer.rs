//! Four-level bitmap timing wheel and zero-allocation timer primitives.
//!
//! The wheel keeps four levels of 64 slots resident, so every `IntrusiveList`
//! head together occupies exactly 4 KB. One `u64` bitmap per level answers
//! "which slot expires next" with a rotate and a `trailing_zeros`, which makes
//! [`TimerWheel::next_deadline_ns`] an O(1) query that skips every empty slot.
//!
//! A [`TimerNode`] lives inside the future that waits on it, so arming and
//! cancelling never allocate. Every field the wheel mutates while the node is
//! linked sits behind a `Cell` or an `UnsafeCell`, and the wheel only touches
//! the node through raw field projections. A `Sleep` that is polled, fired and
//! cancelled therefore never forms a `&mut TimerNode` that a wheel write could
//! invalidate.
//!
//! One `ReclaimHookList` rides along at 1 Hz, so a slab, a buffer pool or a
//! driver can release idle memory without owning a dedicated timer task.

use alloc::{
  rc::{Rc, Weak},
  vec::Vec,
};
use core::{
  cell::{Cell, RefCell, UnsafeCell},
  error::Error,
  fmt::{Display, Formatter, Result as FmtResult},
  future::Future,
  marker::{PhantomData, PhantomPinned},
  mem::{MaybeUninit, offset_of, take},
  pin::Pin,
  ptr::{self, NonNull},
  task::{Context, Poll, Waker},
  time::Duration,
};
#[cfg(feature = "std")]
use std::{io, time::Instant};

use hio_slab::{GenSlab, IntrusiveList, LinkNode, LinkTarget, ReadyKey};
#[cfg(not(feature = "std"))]
use hio_trait::{ErrorKind, IoError};
use hio_trait::{ReclaimHook, assert_size};

use crate::{
  error::ExecError,
  portable::guard_unwind,
  queue::{
    arm_current_sleep, current_ctx_now_ns, register_reclaim_current, unregister_reclaim_current,
  },
};

/// Number of levels of the timing wheel.
pub(crate) const LEVEL_CNT: usize = 4;
/// Number of slots in one level.
pub(crate) const SLOT_PER_LEVEL: usize = 64;
/// Total number of slots across every level.
pub const SLOT_CNT: usize = LEVEL_CNT * SLOT_PER_LEVEL;
/// Bits of a tick number that one level covers.
const BIT_PER_LEVEL: usize = 6;
/// Low bits of a tick number that select a slot inside one level.
const SLOT_MASK: u64 = SLOT_PER_LEVEL as u64 - 1;
/// One base tick of the wheel, in nanoseconds.
pub const NS_PER_TICK: u64 = 1_000_000;
/// Ticks covered by the whole wheel before a timer replays.
pub const WHEEL_SPAN: u64 = 1u64 << (BIT_PER_LEVEL * LEVEL_CNT);
/// Period of the idle-memory reclaim tick, in nanoseconds.
pub const RECLAIM_INTERVAL_NS: u64 = 1_000_000_000;
/// Slot sentinel for sub-tick deadlines tracked outside the bitmap levels.
const SUB_MS_SLOT: u16 = SLOT_CNT as u16;
/// Slot index of a node that is not linked in any slot.
const UNLINKED: u16 = u16::MAX;
/// Text shown when a wait outlived its deadline.
const TXT_ELAPSED: &str = "deadline has elapsed";

assert_size!([IntrusiveList<TimerNode>; SLOT_CNT], 4096);

/// Node a wait future embeds to link itself into the wheel.
///
/// The wheel moves the node between slots while the owning future only holds a
/// shared borrow, so every mutated field is either a `Cell` or behind an
/// `UnsafeCell`. `PhantomPinned` forbids any move once the node is linked.
#[repr(C)]
pub struct TimerNode {
  /// Intrusive links used by the slot list.
  link: LinkNode,
  /// Absolute deadline measured from the wheel origin, in nanoseconds.
  deadline_ns: Cell<u64>,
  /// Flat slot index, or [`UNLINKED`] when the node waits outside the wheel.
  slot_idx: Cell<u16>,
  /// Set once the deadline passed and the owning future may finish.
  fired: Cell<bool>,
  /// Waker of the polling task, refreshed on every re-poll.
  waker: UnsafeCell<Option<Waker>>,
  /// Keeps the node pinned while linked.
  _pin: PhantomPinned,
}

// SAFETY: `link` is a `LinkNode` field fixed at the offset reported by
// `offset_of!`, and a node is pinned for the whole time it is linked.
unsafe impl LinkTarget for TimerNode {
  const NODE_OFFSET: usize = offset_of!(TimerNode, link);
}

impl TimerNode {
  /// Creates an unlinked node whose deadline is `deadline_ns`.
  #[inline]
  pub const fn new(deadline_ns: u64) -> Self {
    Self {
      link: LinkNode::new(),
      deadline_ns: Cell::new(deadline_ns),
      slot_idx: Cell::new(UNLINKED),
      fired: Cell::new(false),
      waker: UnsafeCell::new(None),
      _pin: PhantomPinned,
    }
  }

  /// Absolute deadline of this node measured from the wheel origin.
  #[inline]
  pub fn deadline_ns(&self) -> u64 {
    self.deadline_ns.get()
  }

  /// Whether the node is linked in a wheel slot.
  #[inline]
  pub fn is_armed(&self) -> bool {
    self.slot_idx.get() != UNLINKED
  }

  /// Whether the deadline passed and the wait may finish.
  #[inline]
  pub fn is_fired(&self) -> bool {
    self.fired.get()
  }
}

/// Reads the deadline of `node`.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
#[inline]
unsafe fn node_deadline_ns(node: NonNull<TimerNode>) -> u64 {
  // SAFETY: the caller guarantees `node` is live, and the field is a `Cell`.
  unsafe { node.as_ref() }.deadline_ns.get()
}

/// Writes the deadline of `node`.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
#[inline]
pub(crate) unsafe fn node_deadline_ns_set(node: NonNull<TimerNode>, deadline_ns: u64) {
  // SAFETY: the caller guarantees `node` is live, and the field is a `Cell`.
  unsafe { node.as_ref() }.deadline_ns.set(deadline_ns);
}

/// Reads the flat slot index of `node`.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
#[inline]
unsafe fn node_slot_idx(node: NonNull<TimerNode>) -> u16 {
  // SAFETY: the caller guarantees `node` is live, and the field is a `Cell`.
  unsafe { node.as_ref() }.slot_idx.get()
}

/// Writes the flat slot index of `node`.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
#[inline]
unsafe fn node_slot_idx_set(node: NonNull<TimerNode>, idx: u16) {
  // SAFETY: the caller guarantees `node` is live, and the field is a `Cell`.
  unsafe { node.as_ref() }.slot_idx.set(idx);
}

/// Writes the fired flag of `node`.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
#[inline]
unsafe fn node_fired_set(node: NonNull<TimerNode>, fired: bool) {
  // SAFETY: the caller guarantees `node` is live, and the field is a `Cell`.
  unsafe { node.as_ref() }.fired.set(fired);
}

/// Marks `node` fired and unlinked without touching any wheel slot.
///
/// # Safety
///
/// `node` must point to a live `TimerNode` that links into no wheel slot.
#[inline]
pub(crate) unsafe fn node_mark_fired_immediate(node: NonNull<TimerNode>) {
  // SAFETY: the caller guarantees `node` is live, and both fields are `Cell`s.
  unsafe {
    node_fired_set(node, true);
    node_slot_idx_set(node, UNLINKED);
  }
}

/// Pointer to the waker slot of `node`.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
#[inline]
unsafe fn node_waker_ptr(node: NonNull<TimerNode>) -> *mut Option<Waker> {
  // SAFETY: the caller guarantees `node` is live, and only a raw pointer is
  // projected, never a reference into the node.
  unsafe { UnsafeCell::raw_get(&raw const (*node.as_ptr()).waker) }
}

/// Replaces the waker of `node` and returns the previous one.
///
/// The old waker is handed back instead of dropped, so the caller can release
/// it after the wheel borrow ended and a destructor may re-enter the wheel.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
#[inline]
unsafe fn node_replace_waker(node: NonNull<TimerNode>, waker: Option<Waker>) -> Option<Waker> {
  // SAFETY: the caller guarantees `node` is live.
  let ptr = unsafe { node_waker_ptr(node) };
  // SAFETY: `ptr` addresses the live waker slot of `node`, and the replace
  // leaves exactly one value behind.
  unsafe { ptr::replace(ptr, waker) }
}

/// Takes the waker of `node`, leaving `None` behind.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
#[inline]
pub(crate) unsafe fn node_take_waker(node: NonNull<TimerNode>) -> Option<Waker> {
  // SAFETY: the caller guarantees `node` is live.
  let ptr = unsafe { node_waker_ptr(node) };
  // SAFETY: `ptr` addresses the live waker slot of `node`.
  unsafe { ptr::replace(ptr, None) }
}

/// Replaces the waker of `node` only when it does not already target `waker`.
///
/// Returns the previous waker so the caller can drop it outside the wheel
/// borrow.
///
/// # Safety
///
/// `node` must point to a live `TimerNode`.
unsafe fn node_refresh_waker(node: NonNull<TimerNode>, waker: &Waker) -> Option<Waker> {
  // SAFETY: the caller guarantees `node` is live.
  let ptr = unsafe { node_waker_ptr(node) };
  // SAFETY: `ptr` addresses the live waker slot, and only a shared borrow is
  // formed while the stored waker is compared.
  let keep = unsafe { (&*ptr).as_ref().is_some_and(|old| old.will_wake(waker)) };
  if keep {
    return None;
  }
  // SAFETY: `ptr` is the same live slot, and the replace hands the old value
  // back so the caller owns its destructor.
  unsafe { ptr::replace(ptr, Some(waker.clone())) }
}

/// Converts a duration into nanoseconds, saturating at `u64::MAX`.
#[inline]
fn dur_to_ns(dur: Duration) -> u64 {
  u64::try_from(dur.as_nanos()).unwrap_or(u64::MAX)
}

/// Converts an `Instant` into the nanosecond timeline anchored at `anchor`.
#[cfg(feature = "std")]
fn instant_to_ns(instant: Instant, now_ns: u64, anchor: Option<(Instant, u64)>) -> u64 {
  let (base_instant, base_ns) = anchor.unwrap_or_else(|| (Instant::now(), now_ns));
  if instant >= base_instant {
    let delta = u64::try_from(instant.duration_since(base_instant).as_nanos()).unwrap_or(u64::MAX);
    base_ns.saturating_add(delta)
  } else {
    let delta = u64::try_from(base_instant.duration_since(instant).as_nanos()).unwrap_or(u64::MAX);
    base_ns.saturating_sub(delta)
  }
}

/// Deadline a wait arm should resolve to, before it is pinned to the wheel.
#[derive(Debug, Clone, Copy)]
pub(crate) enum SleepSpec {
  /// Relative delay in nanoseconds.
  RelNs(u64),
  /// Absolute nanosecond deadline on the wheel timeline.
  AbsNs(u64),
  /// Absolute `Instant` deadline, resolved through the context clock anchor.
  #[cfg(feature = "std")]
  AbsInstant(Instant),
}

impl SleepSpec {
  /// Resolves this spec against the current clock reading.
  #[cfg(not(feature = "std"))]
  pub(crate) fn resolve_ns(self, now_ns: u64) -> u64 {
    match self {
      Self::RelNs(delay) => now_ns.saturating_add(delay),
      Self::AbsNs(deadline) => deadline,
    }
  }

  /// Resolves this spec against the current clock reading and anchor.
  #[cfg(feature = "std")]
  pub(crate) fn resolve_ns(self, now_ns: u64, anchor: Option<(Instant, u64)>) -> u64 {
    match self {
      Self::RelNs(delay) => now_ns.saturating_add(delay),
      Self::AbsNs(deadline) => deadline,
      Self::AbsInstant(instant) => instant_to_ns(instant, now_ns, anchor),
    }
  }
}

/// One slot that must be processed next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Expiration {
  /// Level that owns the slot.
  pub level: usize,
  /// Slot index inside `level`.
  pub slot: usize,
  /// Tick at which the slot must be processed.
  pub deadline: u64,
}

/// Four-level bitmap timing wheel with an exact O(1) next-deadline query.
///
/// The type is `!Send + !Sync`: nodes hold wakers of tasks bound to one core,
/// so the wheel must never move across threads.
pub struct TimerWheel {
  /// Nanosecond reading that maps to tick zero.
  origin_ns: u64,
  /// Last clock reading fed into the wheel, in nanoseconds.
  now_ns: u64,
  /// Length of one tick in nanoseconds.
  tick_ns: u64,
  /// Tick the wheel has processed up to.
  elapsed_tick: u64,
  /// Bit `k` of `occupied[level]` is set while slot `k` of that level is filled.
  occupied: [u64; LEVEL_CNT],
  /// Intrusive slot lists, indexed by `level * SLOT_PER_LEVEL + slot`.
  slot_li: [IntrusiveList<TimerNode>; SLOT_CNT],
  /// Intrusive fast lane for exact nanosecond deadlines less than one tick ahead.
  sub_ms_li: IntrusiveList<TimerNode>,
  /// Earliest deadline stored inside `sub_ms_li`, or `u64::MAX` when empty.
  sub_ms_min_ns: u64,
  /// Set when a removed node may have been the earliest of `sub_ms_li`.
  ///
  /// The cache is then a safe lower bound, never above the real minimum, and
  /// the next advance recomputes it once. A bulk cancel of K nodes therefore
  /// costs one lane walk in total instead of one walk per removed minimum.
  sub_ms_dirty: bool,
  /// Keeps the wheel `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

impl TimerWheel {
  /// Creates an empty wheel whose tick zero is `origin_ns` with the default
  /// [`NS_PER_TICK`] tick.
  #[inline]
  pub const fn new(origin_ns: u64) -> Self {
    Self::with_tick_ns(origin_ns, NS_PER_TICK)
  }

  /// Creates an empty wheel with a configurable tick length.
  ///
  /// The four levels and their 64 slots each stay exactly as they are, so the
  /// resident slot array remains 4 KB. Only the nanoseconds one tick covers
  /// changes: the whole wheel spans `WHEEL_SPAN * tick_ns` nanoseconds, which
  /// is about 4.7 hours at the default 1 ms tick, 70 minutes at 250 µs and 35
  /// minutes at 125 µs. A zero `tick_ns` falls back to [`NS_PER_TICK`].
  #[inline]
  pub const fn with_tick_ns(origin_ns: u64, tick_ns: u64) -> Self {
    Self {
      origin_ns,
      now_ns: origin_ns,
      tick_ns: if tick_ns == 0 { NS_PER_TICK } else { tick_ns },
      elapsed_tick: 0,
      occupied: [0; LEVEL_CNT],
      slot_li: [const { IntrusiveList::new() }; SLOT_CNT],
      sub_ms_li: IntrusiveList::new(),
      sub_ms_min_ns: u64::MAX,
      sub_ms_dirty: false,
      _marker: PhantomData,
    }
  }

  /// Nanosecond reading that maps to tick zero.
  #[inline]
  pub const fn origin_ns(&self) -> u64 {
    self.origin_ns
  }

  /// Length of one tick of this wheel, in nanoseconds.
  #[inline]
  pub const fn tick_ns(&self) -> u64 {
    self.tick_ns
  }

  /// Longest delay the wheel represents before a timer replays, in nanoseconds.
  ///
  /// The value is [`WHEEL_SPAN`] ticks of this wheel, so it shrinks with a
  /// sub-millisecond tick while the level layout stays unchanged.
  #[inline]
  pub const fn span_ns(&self) -> u64 {
    WHEEL_SPAN.saturating_mul(self.tick_ns)
  }

  /// Last clock reading accepted by [`Self::advance_into`].
  #[inline]
  pub const fn now_ns(&self) -> u64 {
    self.now_ns
  }

  /// Moves the cached reading forward without processing a slot.
  ///
  /// The executor marks the reading stale only while the wheel holds no node, so
  /// no expiration can be skipped here. An empty wheel also moves its cursor to
  /// the new reading: a relative deadline armed afterwards is placed against that
  /// cursor, and one left more than a Level 0 span behind would land the node in
  /// a slot the wheel had already walked past. The cursor floors the reading so
  /// the next deadline tick stays strictly ahead; only the maximum reading takes
  /// the ceiling of `fire_all_into`, after which no node can be armed.
  #[inline]
  pub(crate) fn sync_now(&mut self, now_ns: u64) {
    if now_ns > self.now_ns {
      debug_assert!(self.is_empty(), "a stale reading implies an empty wheel");
      self.now_ns = now_ns;
      if self.is_empty() {
        self.elapsed_tick = if now_ns == u64::MAX {
          self.deadline_tick(u64::MAX)
        } else {
          self.now_tick(now_ns)
        };
      }
    }
  }

  /// Tick the wheel has processed up to.
  #[inline]
  pub const fn elapsed_tick(&self) -> u64 {
    self.elapsed_tick
  }

  /// Whether no node is linked in any slot or the sub-tick lane.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.sub_ms_li.is_empty() && self.occupied.iter().all(|&mask| mask == 0)
  }

  /// Links `node` into the sub-tick lane and updates `sub_ms_min_ns`.
  #[inline]
  fn insert_sub_ms(&mut self, node: NonNull<TimerNode>, deadline_ns: u64) {
    // SAFETY: the caller guarantees `node` is live, pinned, and unlinked.
    unsafe {
      node_slot_idx_set(node, SUB_MS_SLOT);
      self.sub_ms_li.push_back(node);
    }
    self.sub_ms_min_ns = self.sub_ms_min_ns.min(deadline_ns);
  }

  /// Recomputes `sub_ms_min_ns` after removing an arbitrary node from `sub_ms_li`.
  fn recompute_sub_ms_min(&mut self) {
    self.sub_ms_dirty = false;
    let mut detached = self.sub_ms_li.detach_all();
    self.sub_ms_min_ns = u64::MAX;
    while let Some(node) = detached.pop_front() {
      // SAFETY: every detached node is pinned and live.
      let d_ns = unsafe { node_deadline_ns(node) };
      self.sub_ms_min_ns = self.sub_ms_min_ns.min(d_ns);
      // SAFETY: `node` was just detached from `sub_ms_li`.
      unsafe { self.sub_ms_li.push_back(node) };
    }
  }

  /// Computes the wheel tick for `deadline_ns` so sub-tick remainders cascade on the preceding tick.
  #[inline]
  fn wheel_tick_for(&self, deadline_ns: u64) -> u64 {
    let rel = deadline_ns.saturating_sub(self.origin_ns);
    if rel.is_multiple_of(self.tick_ns) {
      rel / self.tick_ns
    } else {
      (rel / self.tick_ns).max(self.elapsed_tick.saturating_add(1))
    }
  }

  /// Tick of a deadline on this wheel's own tick, rounded up.
  #[inline]
  const fn deadline_tick(&self, deadline_ns: u64) -> u64 {
    deadline_ns
      .saturating_sub(self.origin_ns)
      .div_ceil(self.tick_ns)
  }

  /// Tick of a clock reading on this wheel's own tick, rounded down.
  #[inline]
  const fn now_tick(&self, now_ns: u64) -> u64 {
    now_ns.saturating_sub(self.origin_ns) / self.tick_ns
  }

  /// Level that stores a node due at `when`, given the current `elapsed` tick.
  ///
  /// The level is the highest bit where `elapsed` and `when` differ, so a node
  /// stays reachable with one bitmap query per level.
  #[inline]
  fn level_for(elapsed: u64, when: u64) -> usize {
    let masked = (elapsed ^ when) | SLOT_MASK;
    if masked >= WHEEL_SPAN {
      return LEVEL_CNT - 1;
    }
    (masked.ilog2() as usize) / BIT_PER_LEVEL
  }

  /// Slot index of `when` inside `level`.
  #[inline]
  fn slot_for(when: u64, level: usize) -> usize {
    ((when >> (level * BIT_PER_LEVEL)) & SLOT_MASK) as usize
  }

  /// Links `node` into the slot that covers `deadline_tick`.
  ///
  /// A tick beyond the wheel span is clamped into the last slot cycle, so the
  /// node replays on later turns instead of falling out of the wheel.
  fn insert_node(&mut self, node: NonNull<TimerNode>, deadline_tick: u64) {
    let placed = deadline_tick.min(self.elapsed_tick.saturating_add(WHEEL_SPAN - 1));
    let level = Self::level_for(self.elapsed_tick, placed);
    let slot = Self::slot_for(placed, level);
    let flat = level * SLOT_PER_LEVEL + slot;
    // SAFETY: the caller guarantees `node` is live, and the index is a plain
    // `Cell` write.
    unsafe { node_slot_idx_set(node, flat as u16) };
    // SAFETY: `node` is pinned and unlinked, so linking it only rewires raw
    // pointers into the slot list.
    unsafe { self.slot_li[flat].push_back(node) };
    self.occupied[level] |= 1u64 << slot;
  }

  /// Slot that must be processed next, ignoring every empty slot in O(1).
  pub(crate) fn next_expiration(&self) -> Option<Expiration> {
    let mut best: Option<Expiration> = None;
    for level in 0..LEVEL_CNT {
      let mask = self.occupied[level];
      if mask == 0 {
        continue;
      }
      let shift = level * BIT_PER_LEVEL;
      let cur_slot = ((self.elapsed_tick >> shift) & SLOT_MASK) as u32;
      let start = (cur_slot + 1) & SLOT_MASK as u32;
      let offset = mask.rotate_right(start).trailing_zeros();
      let slot = ((start + offset) & SLOT_MASK as u32) as usize;
      let level_range = 1u64 << ((level + 1) * BIT_PER_LEVEL);
      let slot_range = 1u64 << shift;
      let level_start = self.elapsed_tick & !(level_range - 1);
      let mut deadline = level_start + (slot as u64) * slot_range;
      if deadline <= self.elapsed_tick && level == LEVEL_CNT - 1 {
        // An insertion may clamp past the 2^24 boundary, so its last-level slot
        // index wraps behind the cursor. That occurrence belongs to the next
        // level turn, one full `level_range` later.
        deadline = deadline.saturating_add(level_range);
      }
      // Every finer slot behind the cursor was cascaded already, so the next
      // slot to process always lies strictly ahead of the cursor.
      debug_assert!(deadline > self.elapsed_tick);
      if best.is_none_or(|prev| deadline < prev.deadline) {
        best = Some(Expiration {
          level,
          slot,
          deadline,
        });
      }
    }
    best
  }

  /// Absolute nanosecond deadline of the next slot or sub-tick timer to process.
  #[inline]
  pub fn next_deadline_ns(&self) -> Option<u64> {
    let wheel = self.next_expiration().map(|exp| {
      self
        .origin_ns
        .saturating_add(exp.deadline.saturating_mul(self.tick_ns))
    });
    let sub_ms = (!self.sub_ms_li.is_empty()).then_some(self.sub_ms_min_ns);
    match (wheel, sub_ms) {
      (Some(a), Some(b)) => Some(a.min(b)),
      (a, b) => a.or(b),
    }
  }

  /// Links `node` under the owned `waker`, or fires it when already due.
  ///
  /// Returns whether the node was armed and the waker it previously stored; the
  /// caller must drop that waker outside the wheel borrow. On the already-due
  /// path the owned waker is stored in the node and released later by its owner,
  /// never while a caller holds the wheel borrow.
  ///
  /// # Safety
  ///
  /// `node` must point to a pinned node that is not linked in any wheel.
  pub unsafe fn arm(&mut self, node: NonNull<TimerNode>, waker: Waker) -> (bool, Option<Waker>) {
    // SAFETY: the caller guarantees `node` is live.
    let deadline_ns = unsafe { node_deadline_ns(node) };
    if deadline_ns <= self.now_ns {
      // SAFETY: the caller guarantees `node` is live and outside every wheel.
      unsafe { node_mark_fired_immediate(node) };
      // SAFETY: the caller guarantees `node` is live.
      return (false, unsafe { node_replace_waker(node, Some(waker)) });
    }
    // SAFETY: the caller guarantees `node` is live.
    unsafe { node_fired_set(node, false) };
    // SAFETY: the caller guarantees `node` is live.
    let old = unsafe { node_replace_waker(node, Some(waker)) };
    if deadline_ns.saturating_sub(self.now_ns) < self.tick_ns {
      self.insert_sub_ms(node, deadline_ns);
    } else {
      let tick = self.wheel_tick_for(deadline_ns);
      self.insert_node(node, tick);
    }
    (true, old)
  }

  /// Unlinks `node` from its slot in constant time.
  ///
  /// Returns the stored waker so the caller can drop it outside the wheel
  /// borrow. The fired flag is left untouched, so a cancelled wait is simply
  /// forgotten instead of being marked complete.
  ///
  /// # Safety
  ///
  /// `node` must point to a pinned node whose slot index is either `UNLINKED`,
  /// `SUB_MS_SLOT`, or the slot this wheel linked it into.
  pub unsafe fn disarm(&mut self, node: NonNull<TimerNode>) -> Option<Waker> {
    // SAFETY: the caller guarantees `node` is live.
    let flat = unsafe { node_slot_idx(node) };
    if flat == UNLINKED {
      // SAFETY: the caller guarantees `node` is live.
      return unsafe { node_take_waker(node) };
    }
    if flat == SUB_MS_SLOT {
      // SAFETY: the caller guarantees `node` is live.
      let deadline_ns = unsafe { node_deadline_ns(node) };
      // SAFETY: `node` was linked in `sub_ms_li` and stays pinned for removal.
      unsafe {
        self.sub_ms_li.remove(node);
        node_slot_idx_set(node, UNLINKED);
      }
      // Only removing the earliest sub-tick node invalidates the cached
      // minimum. A bulk cancel of K nodes therefore walks the lane at most K
      // times in the worst order and exactly once when the cache is untouched.
      if deadline_ns == self.sub_ms_min_ns {
        if self.sub_ms_li.is_empty() {
          self.sub_ms_min_ns = u64::MAX;
          self.sub_ms_dirty = false;
        } else {
          // Keep the removed deadline as a safe lower bound until the next
          // advance recomputes the lane once, so cancelling K nodes costs O(K)
          // instead of one lane walk per removed minimum.
          self.sub_ms_dirty = true;
        }
      }
      // SAFETY: the caller guarantees `node` is live.
      return unsafe { node_take_waker(node) };
    }
    let flat = flat as usize;
    let level = flat / SLOT_PER_LEVEL;
    let slot = flat % SLOT_PER_LEVEL;
    // SAFETY: `flat` names the slot this wheel linked `node` into, and the node
    // stays pinned for the whole removal.
    unsafe { self.slot_li[flat].remove(node) };
    if self.slot_li[flat].is_empty() {
      self.occupied[level] &= !(1u64 << slot);
    }
    // SAFETY: the caller guarantees `node` is live.
    unsafe { node_slot_idx_set(node, UNLINKED) };
    // SAFETY: the caller guarantees `node` is live.
    unsafe { node_take_waker(node) }
  }

  /// Advances the clock to `now_ns`, firing every due node.
  ///
  /// The wakers of fired nodes are appended to `waker_li` instead of being
  /// woken here, so a waker destructor never re-enters a borrowed wheel.
  /// Nodes whose deadline still lies ahead of the new clock are re-linked and
  /// replay on later turns.
  pub fn advance_into(&mut self, now_ns: u64, waker_li: &mut Vec<Waker>) -> usize {
    if self.sub_ms_dirty {
      // One lane walk resolves every minimum removed by a bulk cancel since the
      // previous advance, keeping the batch cancel linear in the node count.
      self.recompute_sub_ms_min();
    }
    if now_ns <= self.now_ns {
      return 0;
    }
    self.now_ns = now_ns;
    if now_ns == u64::MAX {
      // Every saturated deadline maps to the ceiling of this reading, one tick
      // past its floor, so the regular path would replay it forever. Firing the
      // whole wheel makes `sleep(Duration::MAX)` complete at the maximum clock.
      return self.fire_all_into(waker_li);
    }
    let now_tick = self.now_tick(now_ns);
    // Neither a sub-tick node nor a wheel slot can be due before the cached
    // minimum and the wheel cursor, so the lane is left linked instead of being
    // detached and relinked on every turn.
    if now_ns < self.sub_ms_min_ns && now_tick <= self.elapsed_tick {
      return 0;
    }
    let mut fired_cnt = 0;
    if !self.sub_ms_li.is_empty() {
      let mut sub_ms = self.sub_ms_li.detach_all();
      self.sub_ms_min_ns = u64::MAX;
      while let Some(node) = sub_ms.pop_front() {
        // SAFETY: every node detached from `sub_ms_li` is pinned and live.
        let d_ns = unsafe { node_deadline_ns(node) };
        if d_ns <= now_ns {
          // SAFETY: `node` is detached, pinned, and due now.
          unsafe {
            node_slot_idx_set(node, UNLINKED);
            node_fired_set(node, true);
            if let Some(waker) = node_take_waker(node) {
              waker_li.push(waker);
            }
          }
          fired_cnt += 1;
        } else {
          self.insert_sub_ms(node, d_ns);
        }
      }
      self.sub_ms_dirty = false;
    }
    if now_tick <= self.elapsed_tick {
      return fired_cnt;
    }
    if now_tick - self.elapsed_tick >= WHEEL_SPAN {
      // A jump beyond one full turn replays the whole wheel: every detached node
      // either fires or is re-inserted at its exact tick.
      let mut batch = IntrusiveList::new();
      for flat in 0..SLOT_CNT {
        let level = flat / SLOT_PER_LEVEL;
        if self.occupied[level] & (1u64 << (flat % SLOT_PER_LEVEL)) == 0 {
          continue;
        }
        let mut detached = self.slot_li[flat].detach_all();
        while let Some(node) = detached.pop_front() {
          // SAFETY: every detached node is pinned and unlinked.
          unsafe { batch.push_back(node) };
        }
      }
      self.occupied = [0; LEVEL_CNT];
      self.elapsed_tick = now_tick;
      return fired_cnt + self.drain_batch(batch, now_tick, waker_li);
    }
    while let Some(exp) = self.next_expiration() {
      if exp.deadline > now_tick {
        break;
      }
      // Only the reported slot runs. Re-deriving slots from `exp.deadline` would
      // detach the clamped last-level slot on every unrelated tick and churn
      // every ultra-long timer.
      self.elapsed_tick = exp.deadline;
      let flat = exp.level * SLOT_PER_LEVEL + exp.slot;
      let batch = self.slot_li[flat].detach_all();
      self.occupied[exp.level] &= !(1u64 << exp.slot);
      fired_cnt += self.drain_batch(batch, now_tick, waker_li);
    }
    self.elapsed_tick = now_tick;
    fired_cnt
  }

  /// Fires every linked node and leaves the wheel empty.
  fn fire_all_into(&mut self, waker_li: &mut Vec<Waker>) -> usize {
    self.elapsed_tick = self.deadline_tick(u64::MAX);
    let mut fired_cnt = 0;
    let mut sub_ms = self.sub_ms_li.detach_all();
    self.sub_ms_min_ns = u64::MAX;
    self.sub_ms_dirty = false;
    while let Some(node) = sub_ms.pop_front() {
      // SAFETY: every detached node is pinned and now unlinked.
      unsafe {
        node_slot_idx_set(node, UNLINKED);
        node_fired_set(node, true);
        if let Some(waker) = node_take_waker(node) {
          waker_li.push(waker);
        }
      }
      fired_cnt += 1;
    }
    for flat in 0..SLOT_CNT {
      if self.occupied[flat / SLOT_PER_LEVEL] & (1u64 << (flat % SLOT_PER_LEVEL)) == 0 {
        continue;
      }
      let mut detached = self.slot_li[flat].detach_all();
      while let Some(node) = detached.pop_front() {
        // SAFETY: every detached node is pinned and now unlinked.
        unsafe {
          node_slot_idx_set(node, UNLINKED);
          node_fired_set(node, true);
          if let Some(waker) = node_take_waker(node) {
            waker_li.push(waker);
          }
        }
        fired_cnt += 1;
      }
    }
    self.occupied = [0; LEVEL_CNT];
    fired_cnt
  }

  /// Fires or re-links every node of one detached slot batch.
  ///
  /// Re-insertion always lands strictly ahead of `self.elapsed_tick`, which the
  /// caller set to the slot deadline, so the cleared slot is never reused.
  fn drain_batch(
    &mut self,
    mut batch: IntrusiveList<TimerNode>,
    _now_tick: u64,
    waker_li: &mut Vec<Waker>,
  ) -> usize {
    let mut fired_cnt = 0;
    while let Some(node) = batch.pop_front() {
      // SAFETY: every batched node is pinned and unlinked.
      let d_ns = unsafe { node_deadline_ns(node) };
      if d_ns <= self.now_ns {
        // SAFETY: the node is pinned and unlinked.
        unsafe {
          node_slot_idx_set(node, UNLINKED);
          node_fired_set(node, true);
          if let Some(waker) = node_take_waker(node) {
            waker_li.push(waker);
          }
        }
        fired_cnt += 1;
      } else if d_ns.saturating_sub(self.now_ns) < self.tick_ns {
        self.insert_sub_ms(node, d_ns);
      } else {
        let tick = self.wheel_tick_for(d_ns);
        self.insert_node(node, tick);
      }
    }
    fired_cnt
  }

  /// Unlinks every node and hands the stored wakers to `waker_li`.
  ///
  /// The fired flag stays clear, so a node whose owner is gone is dropped
  /// cleanly instead of being reported as completed.
  pub fn clear(&mut self, waker_li: &mut Vec<Waker>) {
    let mut sub_ms = self.sub_ms_li.detach_all();
    self.sub_ms_min_ns = u64::MAX;
    self.sub_ms_dirty = false;
    while let Some(node) = sub_ms.pop_front() {
      // SAFETY: every detached node is pinned and now unlinked.
      unsafe {
        node_slot_idx_set(node, UNLINKED);
        if let Some(waker) = node_take_waker(node) {
          waker_li.push(waker);
        }
      }
    }
    for level in 0..LEVEL_CNT {
      if self.occupied[level] == 0 {
        continue;
      }
      for slot in 0..SLOT_PER_LEVEL {
        if self.occupied[level] & (1u64 << slot) == 0 {
          continue;
        }
        let flat = level * SLOT_PER_LEVEL + slot;
        let mut detached = self.slot_li[flat].detach_all();
        while let Some(node) = detached.pop_front() {
          // SAFETY: every detached node is pinned and now unlinked.
          unsafe {
            node_slot_idx_set(node, UNLINKED);
            if let Some(waker) = node_take_waker(node) {
              waker_li.push(waker);
            }
          }
        }
      }
      self.occupied[level] = 0;
    }
  }
}

impl Drop for TimerWheel {
  fn drop(&mut self) {
    let mut leftover = Vec::new();
    self.clear(&mut leftover);
    drop(leftover);
  }
}

/// Handle of one registered reclaim hook.
///
/// The value is the encoded [`ReadyKey`] of the hook in the generation-tagged
/// slot table, so an unregister finds the entry in O(1) and a stale handle can
/// never name a hook that reused the slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ReclaimId(u64);

/// One hook snapshot element: the key still stored and the handle it names.
type ReclaimSnap = (ReadyKey, Rc<dyn ReclaimHook>);

/// Hooks that run on the 1 Hz reclaim tick of one core.
///
/// The list is `!Send + !Sync`: a hook may hold a buffer pool or a slab bound to
/// the owning core. Callbacks run after the table borrow is released, so a hook
/// may register or unregister another hook without a re-entrant borrow panic.
/// The generation-tagged table makes liveness checks O(1), and the snapshot
/// buffer is reused across ticks, so an idle 1 Hz tick allocates nothing.
pub(crate) struct ReclaimHookList {
  /// Registered hooks in dense slot order.
  hook_tbl: RefCell<GenSlab<Rc<dyn ReclaimHook>>>,
  /// Reused snapshot buffer of one reclaim tick.
  snap_li: RefCell<Vec<ReclaimSnap>>,
  /// Clock reading of the last reclaim tick.
  last_reclaim_ns: Cell<u64>,
  /// Keeps the list `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

impl ReclaimHookList {
  /// Creates an empty list whose first tick is due one interval after `origin_ns`.
  #[inline]
  pub(crate) fn new(origin_ns: u64) -> Self {
    Self {
      hook_tbl: RefCell::new(GenSlab::new()),
      snap_li: RefCell::new(Vec::new()),
      last_reclaim_ns: Cell::new(origin_ns),
      _marker: PhantomData,
    }
  }

  /// Registers `hook` and returns its handle.
  ///
  /// Registering into an empty list starts the tick schedule at `now_ns`, so a
  /// fresh hook waits one full interval before its first callback.
  pub(crate) fn register(&self, hook: Rc<dyn ReclaimHook>, now_ns: u64) -> ReclaimId {
    let mut hook_tbl = self.hook_tbl.borrow_mut();
    if hook_tbl.is_empty() {
      self.last_reclaim_ns.set(now_ns);
    }
    ReclaimId(hook_tbl.insert(hook).encode())
  }

  /// Removes the hook named by `id`.
  ///
  /// The removed `Rc` is released after the table borrow ended, so a hook
  /// destructor may touch the list again.
  pub(crate) fn unregister(&self, id: ReclaimId) -> bool {
    let removed = self.hook_tbl.borrow_mut().remove(ReadyKey::decode(id.0));
    removed.is_some()
  }

  /// Whether no reclaim hooks are registered.
  #[inline]
  pub(crate) fn is_empty(&self) -> bool {
    self.hook_tbl.borrow().is_empty()
  }

  /// Nanosecond deadline of the next reclaim tick, or `None` when empty.
  pub(crate) fn next_reclaim_ns(&self) -> Option<u64> {
    if self.hook_tbl.borrow().is_empty() {
      return None;
    }
    Some(
      self
        .last_reclaim_ns
        .get()
        .saturating_add(RECLAIM_INTERVAL_NS),
    )
  }

  /// Runs every hook when a full interval passed since the last tick.
  ///
  /// The snapshot is taken and the table borrow released before any callback
  /// runs, so a hook may unregister a sibling (skipped in this tick) or register
  /// a new one (kept for the next tick). The buffer is taken out of its cell and
  /// put back, so a steady tick performs no heap allocation.
  pub(crate) fn run_due(&self, now_ns: u64) -> usize {
    if now_ns
      < self
        .last_reclaim_ns
        .get()
        .saturating_add(RECLAIM_INTERVAL_NS)
    {
      return 0;
    }
    self.last_reclaim_ns.set(now_ns);
    let mut snap_li = take(&mut *self.snap_li.borrow_mut());
    snap_li.clear();
    {
      let hook_tbl = self.hook_tbl.borrow();
      if hook_tbl.is_empty() {
        *self.snap_li.borrow_mut() = snap_li;
        return 0;
      }
      snap_li.extend(hook_tbl.iter().map(|(key, hook)| (key, Rc::clone(hook))));
    }
    let mut ran_cnt = 0;
    for (key, hook) in &snap_li {
      if !self.hook_tbl.borrow().contains(*key) {
        continue;
      }
      // The hook is user code: contain its panic so it cannot unwind through
      // `block_on` or `poll_step`. The tick still counts as served.
      let _ = guard_unwind(|| hook.on_reclaim(now_ns));
      ran_cnt += 1;
    }
    snap_li.clear();
    *self.snap_li.borrow_mut() = snap_li;
    ran_cnt
  }

  /// Removes every hook, releasing them after the borrow ended.
  pub(crate) fn clear(&self) {
    self.hook_tbl.borrow_mut().reset();
    take(&mut *self.snap_li.borrow_mut());
  }
}

/// Deadline accepted by the timer entry points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deadline {
  /// Absolute `Instant` deadline.
  #[cfg(feature = "std")]
  Instant(Instant),
  /// Absolute nanosecond deadline on the wheel timeline.
  Ns(u64),
}

#[cfg(feature = "std")]
impl From<Instant> for Deadline {
  #[inline]
  fn from(instant: Instant) -> Self {
    Self::Instant(instant)
  }
}

impl From<u64> for Deadline {
  #[inline]
  fn from(ns: u64) -> Self {
    Self::Ns(ns)
  }
}

/// Error returned by a wait that outlived its deadline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elapsed(());

impl Display for Elapsed {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.write_str(TXT_ELAPSED)
  }
}

impl Error for Elapsed {}

#[cfg(feature = "std")]
impl From<Elapsed> for io::Error {
  #[inline]
  fn from(_err: Elapsed) -> Self {
    Self::from(io::ErrorKind::TimedOut)
  }
}

#[cfg(not(feature = "std"))]
impl From<Elapsed> for IoError {
  #[inline]
  fn from(_err: Elapsed) -> Self {
    Self::new(ErrorKind::TimedOut)
  }
}

/// Counters reported by one [`crate::CoreContext::advance_time`] call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimerStat {
  /// Nodes that reached their deadline during the advance.
  pub fired: usize,
  /// Reclaim hooks that ran during the advance.
  pub reclaimed: usize,
}

/// Future returned by [`sleep`] and [`sleep_until`].
///
/// The future embeds its [`TimerNode`], so awaiting it never allocates. The node
/// is materialized on the first poll, so a wait that is built and dropped
/// without ever being polled (the ready side of [`timeout`]) only stores its
/// deadline description. A dropped future unlinks the node at once, which keeps
/// the wheel free of dangling entries.
#[must_use = "a sleep future does nothing unless awaited"]
pub struct Sleep {
  /// Node linked into the wheel while the wait is armed.
  ///
  /// Uninitialized until the first poll: [`Self::phase`] still holds a
  /// [`SleepPhase::Spec`] exactly while the slot is empty.
  node: UnsafeCell<MaybeUninit<TimerNode>>,
  /// Mutually exclusive deadline description or wheel handle.
  ///
  /// A wait carries an unresolved [`SleepSpec`] until its first poll and then
  /// only the weak wheel handle, so the two never coexist.
  phase: UnsafeCell<SleepPhase>,
  /// Keeps the future `!Send + !Sync`; the embedded node is `!Unpin`, and the
  /// marker states that explicitly.
  _marker: PhantomData<(*mut (), PhantomPinned)>,
}

/// State of one [`Sleep`] before, during and after its armed phase.
pub(crate) enum SleepPhase {
  /// Deadline not resolved yet.
  Spec(SleepSpec),
  /// Node linked into the wheel of this handle.
  Armed(SleepWheel),
  /// The wait fired, was cancelled or was never armed.
  Idle,
}

/// Handle of the context that owns one armed node.
pub(crate) struct SleepWheel {
  /// Wheel that owns the node while armed, held weakly so the sleep never keeps
  /// the context alive and can unlink itself after the context registry is gone.
  pub(crate) wheel: Weak<RefCell<TimerWheel>>,
}

impl Sleep {
  /// Creates a wait for `spec` with no deadline resolved yet.
  #[inline]
  fn new(spec: SleepSpec) -> Self {
    Self {
      node: UnsafeCell::new(MaybeUninit::uninit()),
      phase: UnsafeCell::new(SleepPhase::Spec(spec)),
      _marker: PhantomData,
    }
  }

  /// Node this future links into the wheel, or `None` before its first poll.
  #[inline]
  pub fn node(&self) -> Option<&TimerNode> {
    // SAFETY: only a shared read of the phase slot is taken, and the owner
    // thread is the only writer of it.
    if matches!(unsafe { &*self.phase.get() }, SleepPhase::Spec(_)) {
      return None;
    }
    // SAFETY: every non-`Spec` phase was reached by materializing the node.
    Some(unsafe { (*self.node.get()).assume_init_ref() })
  }

  /// Unlinks this node from its owning wheel when still armed.
  ///
  /// A node that was never armed, or that the wheel already fired, holds no
  /// link to remove and no waker to release eagerly: an unlinked node keeps its
  /// waker inside itself and drops it with the future. The ready-timeout path
  /// therefore costs one phase test instead of a phase replace.
  #[inline]
  fn cancel_armed(&self) {
    // SAFETY: only a shared read of the phase slot is taken, and the owner
    // thread is the only writer of it.
    match unsafe { &*self.phase.get() } {
      // The node was never materialized, so it links into no wheel.
      SleepPhase::Spec(_) | SleepPhase::Idle => {}
      SleepPhase::Armed(_) => {
        // SAFETY: an armed phase means the node slot was materialized first.
        if unsafe { (*self.node.get()).assume_init_ref() }.is_armed() {
          self.cancel_armed_slow();
        }
      }
    }
  }

  /// Removes an armed node from its wheel.
  ///
  /// The cached next deadline of the wheel is refreshed before the borrow ends,
  /// so removing the earliest node alone never leaves a stale value behind.
  /// Kept out of line: only the rare armed path pays for the upgrade and the
  /// wheel borrow.
  #[cold]
  #[inline(never)]
  fn cancel_armed_slow(&self) {
    // SAFETY: `self` owns `self.phase` on this thread and replaces it once.
    let phase = unsafe { ptr::replace(self.phase.get(), SleepPhase::Idle) };
    // SAFETY: every caller of the slow path observed a non-`Spec` phase, which
    // means the node slot was materialized before the phase changed.
    let node = unsafe { NonNull::from((*self.node.get()).assume_init_ref()) };
    let old = match &phase {
      SleepPhase::Armed(handle) => {
        let wheel = handle.wheel.upgrade();
        wheel.and_then(|wheel| {
          let old = {
            let mut guard = wheel.borrow_mut();
            // SAFETY: `node` is pinned inside `self` and linked in `wheel`.
            unsafe { guard.disarm(node) }
          };
          // Drop the strong wheel handle before releasing any waker, so a
          // waker destructor dropping the owner context does not extend it.
          drop(wheel);
          old
        })
      }
      SleepPhase::Spec(_) | SleepPhase::Idle => None,
    };
    if let Some(waker) = old {
      drop(waker);
    } else {
      // SAFETY: `node` belongs to `self`; releasing any remaining waker is safe.
      drop(unsafe { node_take_waker(node) });
    }
    drop(phase);
  }
}

impl Future for Sleep {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    // Only shared access is taken, so no `&mut Sleep` ever aliases a wheel write
    // into the node. The first poll materializes the node inside `arm_slot`.
    let this = &*self;
    // SAFETY: only a shared read of the phase slot is taken; the owner thread
    // replaced it before returning from an earlier poll.
    match unsafe { &*this.phase.get() } {
      // A wait that fired, was cancelled or stayed unarmed is done.
      SleepPhase::Idle => Poll::Ready(()),
      SleepPhase::Armed(_) => {
        // SAFETY: an armed phase implies a materialized node slot.
        let node = unsafe { (*this.node.get()).assume_init_ref() };
        if node.is_fired() {
          return Poll::Ready(());
        }
        if node.is_armed() {
          let node = NonNull::from(node);
          // SAFETY: the node is pinned inside `Sleep` and linked, so a waker
          // refresh only swaps one `Option<Waker>` slot.
          let old = unsafe { node_refresh_waker(node, cx.waker()) };
          drop(old);
          return Poll::Pending;
        }
        arm_slot(&this.node, &this.phase, cx.waker())
      }
      SleepPhase::Spec(_) => arm_slot(&this.node, &this.phase, cx.waker()),
    }
  }
}

impl Drop for Sleep {
  #[inline]
  fn drop(&mut self) {
    // SAFETY: the owner thread exclusively reads the phase slot of its own wait.
    let phase = unsafe { &*self.phase.get() };
    if matches!(phase, SleepPhase::Spec(_)) {
      // The node was never materialized, so there is no link and no waker.
      return;
    }
    // A raw pointer is kept instead of `&mut`, because disarming re-borrows the
    // same node through its `Cell` fields and would invalidate a `&mut` tag.
    let node = self.node.get().cast::<TimerNode>();
    // SAFETY: every non-`Spec` phase was reached by materializing the node.
    if unsafe { (*node).is_armed() } {
      self.cancel_armed_slow();
    }
    // SAFETY: the node is initialized and now unlinked, so dropping it in place
    // releases only its waker slot.
    unsafe { ptr::drop_in_place(node) };
  }
}

/// Resolves the deadline of the wait and links its node into the entered wheel.
///
/// A deadline that already passed leaves the node fired and unlinked, which
/// makes the wait complete immediately.
#[inline]
fn arm_slot(
  slot: &UnsafeCell<MaybeUninit<TimerNode>>,
  phase: &UnsafeCell<SleepPhase>,
  waker: &Waker,
) -> Poll<()> {
  if arm_current_sleep(slot, phase, waker) {
    Poll::Pending
  } else {
    Poll::Ready(())
  }
}

/// Future returned by [`timeout`] and [`timeout_at`].
///
/// The inner future is polled first, so a ready future completes without ever
/// arming the sleep side or allocating.
#[must_use = "a timeout future does nothing unless awaited"]
pub struct Timeout<F> {
  /// Future that must finish before the deadline.
  fut: F,
  /// Deadline side of the race.
  sleep: Sleep,
}

impl<F> Timeout<F> {
  /// Borrows the inner future.
  #[inline]
  pub fn get_ref(&self) -> &F {
    &self.fut
  }

  /// Mutably borrows the inner future.
  #[inline]
  pub fn get_mut(&mut self) -> &mut F {
    &mut self.fut
  }

  /// Consumes the timeout and returns the inner future.
  #[inline]
  pub fn into_inner(self) -> F {
    let Self { fut, sleep } = self;
    drop(sleep);
    fut
  }
}

impl<F: Future> Future for Timeout<F> {
  type Output = Result<F::Output, Elapsed>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // SAFETY: neither field is moved out of the pinned `Timeout`, so projecting
    // both as pinned is structural.
    let this = unsafe { self.get_unchecked_mut() };
    // SAFETY: `fut` stays in place for the whole poll, which pins it again.
    let mut fut = unsafe { Pin::new_unchecked(&mut this.fut) };
    if let Poll::Ready(val) = fut.as_mut().poll(cx) {
      // A sleep armed by an earlier `Pending` poll must not outlive the race,
      // otherwise the wheel would keep a deadline for a finished timeout.
      this.sleep.cancel_armed();
      return Poll::Ready(Ok(val));
    }
    // SAFETY: `sleep` stays in place for the whole poll and is never moved.
    let mut sleep = unsafe { Pin::new_unchecked(&mut this.sleep) };
    match sleep.as_mut().poll(cx) {
      Poll::Ready(()) => Poll::Ready(Err(Elapsed(()))),
      Poll::Pending => Poll::Pending,
    }
  }
}

/// Periodic timer returned by [`interval`].
pub struct Interval {
  /// Period between two ticks, in nanoseconds, at least one.
  period_ns: u64,
  /// Next deadline, or `None` before the first tick.
  next_ns: Option<u64>,
  /// Keeps the timer `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

impl Interval {
  /// Creates an interval that ticks every `period`.
  ///
  /// # Panics
  ///
  /// Panics when `period` is zero, which would busy-loop the caller.
  #[track_caller]
  pub fn new(period: Duration) -> Self {
    assert!(!period.is_zero(), "interval period must not be zero");
    Self {
      period_ns: dur_to_ns(period).max(1),
      next_ns: None,
      _marker: PhantomData,
    }
  }

  /// Period between two ticks.
  #[inline]
  pub fn period(&self) -> Duration {
    Duration::from_nanos(self.period_ns)
  }

  /// Restarts the cadence from the next tick call.
  #[inline]
  pub fn reset(&mut self) {
    self.next_ns = None;
  }

  /// Waits for the next tick and returns the clock reading after it.
  ///
  /// A stalled caller skips the missed ticks instead of burst-firing them, so
  /// the cadence stays one tick per period from the current reading.
  ///
  /// # Panics
  ///
  /// Panics when no [`crate::CoreContext`] is entered.
  pub async fn tick(&mut self) -> u64 {
    let now = current_ctx_now_ns();
    let target = *self
      .next_ns
      .get_or_insert_with(|| now.saturating_add(self.period_ns));
    sleep_until(Deadline::Ns(target)).await;
    let after = current_ctx_now_ns();
    let next = target.saturating_add(self.period_ns);
    self.next_ns = Some(if next > after {
      next
    } else {
      after.saturating_add(self.period_ns)
    });
    after
  }
}

/// Waits for `dur`.
///
/// # Panics
///
/// Polling the returned future panics with [`ExecError::NoExecutor`] when no
/// [`crate::CoreContext`] is entered.
#[inline]
pub fn sleep(dur: Duration) -> Sleep {
  Sleep::new(SleepSpec::RelNs(dur_to_ns(dur)))
}

/// Waits until `deadline`.
///
/// # Panics
///
/// Polling the returned future panics with [`ExecError::NoExecutor`] when no
/// [`crate::CoreContext`] is entered.
#[inline]
pub fn sleep_until(deadline: impl Into<Deadline>) -> Sleep {
  Sleep::new(match deadline.into() {
    #[cfg(feature = "std")]
    Deadline::Instant(instant) => SleepSpec::AbsInstant(instant),
    Deadline::Ns(ns) => SleepSpec::AbsNs(ns),
  })
}

/// Runs `fut` until it finishes or `dur` elapses.
///
/// # Panics
///
/// Polling the returned future panics with [`ExecError::NoExecutor`] when the
/// inner future is still pending and no [`crate::CoreContext`] is entered.
#[inline]
pub fn timeout<F>(dur: Duration, fut: F) -> Timeout<F> {
  Timeout {
    fut,
    sleep: sleep(dur),
  }
}

/// Runs `fut` until it finishes or `deadline` elapses.
///
/// # Panics
///
/// Polling the returned future panics with [`ExecError::NoExecutor`] when the
/// inner future is still pending and no [`crate::CoreContext`] is entered.
#[inline]
pub fn timeout_at<F>(deadline: impl Into<Deadline>, fut: F) -> Timeout<F> {
  Timeout {
    fut,
    sleep: sleep_until(deadline),
  }
}

/// Ticks once per `period`.
///
/// # Panics
///
/// Panics when `period` is zero.
#[inline]
#[track_caller]
pub fn interval(period: Duration) -> Interval {
  Interval::new(period)
}

/// Registers a reclaim hook on the entered context.
///
/// Returns [`ExecError::NoExecutor`] instead of panicking when no context is
/// entered.
pub fn try_register_reclaim(hook: Rc<dyn ReclaimHook>) -> Result<ReclaimId, ExecError> {
  register_reclaim_current(hook).ok_or(ExecError::NoExecutor)
}

/// Registers a reclaim hook on the entered context.
///
/// # Panics
///
/// Panics when no context is entered.
#[track_caller]
pub fn register_reclaim(hook: Rc<dyn ReclaimHook>) -> ReclaimId {
  match try_register_reclaim(hook) {
    Ok(id) => id,
    Err(err) => panic!("{err}"),
  }
}

/// Removes a reclaim hook from the entered context.
///
/// Returns `false` when no context is entered or the handle is unknown.
#[inline]
pub fn unregister_reclaim(id: ReclaimId) -> bool {
  unregister_reclaim_current(id)
}
