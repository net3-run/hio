//! Zero-residue ready queue, cooperative drive budget and core-local context.
//!
//! The queue keeps one 2 KB ring resident in L1, one LIFO slot for self-waking
//! tasks and an intrusive overflow chain that reuses the `queue_next` field of
//! the task header. No path allocates, so a burst of a hundred thousand tiny
//! tasks leaves the queue at its fixed 2 KB footprint once it drains.
//!
//! A [`CoreContext`] owns one queue, one active task list and one remote ticket
//! inbox. Every value is single-core state built from `Cell` and `RefCell`: the
//! module never names an atomic type, because nothing here crosses a thread
//! boundary. Cross-core wake-ups arrive as tickets through
//! [`crate::WakeDrainQueue`], which performs the cross-thread handoff itself.

use alloc::{boxed::Box, rc::Rc, vec::Vec};
#[cfg(feature = "std")]
use core::cell::OnceCell;
use core::{
  cell::{Cell, RefCell, UnsafeCell},
  future::Future,
  marker::PhantomData,
  mem::{MaybeUninit, forget, take},
  pin::Pin,
  ptr::{self, NonNull},
  task::{Context, Poll, Waker},
};
#[cfg(feature = "std")]
use std::time::Instant;

use hio_slab::IntrusiveList;
use hio_trait::{Clock, DropTicket, LocalSpawn, ReclaimHook, RemoteWake, WakeSink, assert_size};

#[cfg(feature = "std")]
use crate::blocking::{BlockingCfg, BlockingHandle, BlockingPool};
use crate::{
  error::ExecError,
  exec::is_root_waker,
  join::JoinHandle,
  sched::{
    SchedGroup, SchedGroupTable, preempt_arm_from_anchor, preempt_ensure_armed, preempt_slice_ns,
    preempt_take_trigger,
  },
  slab::{TASK_SLAB_RECLAIM, TaskSlab},
  task::{
    FLAG_OVERFLOW, FLAG_YIELD_FIFO, RawTask, STATE_ACTIVE_LINKED, STATE_COMPLETED,
    STATE_REMOTE_CLEANUP, STATE_SCHEDULED, TaskHdr, TaskSched, current_owner_id,
    current_polled_task, local_dec, local_inc, owner_of, queue_next_get, queue_next_set,
    sched_group_get, sched_group_set, slot_flag_get, slot_flag_set, state_and, state_get, state_or,
    vtable_of,
  },
  timer::{
    NS_PER_TICK, RECLAIM_INTERVAL_NS, ReclaimHookList, ReclaimId, SleepPhase, SleepWheel,
    TimerNode, TimerStat, TimerWheel, node_deadline_ns_set, node_mark_fired_immediate,
    node_take_waker,
  },
  tls::{self, ExecTlsState},
  waker::{WakeDrainQueue, WakeHook, WakeInbox, local_waker_hdr},
};

/// Number of task slots in the fixed L1 ring.
pub const L1_RING_CAP: usize = 256;
/// Mask turning the `u16` cursors into a ring index.
const L1_RING_MASK: usize = L1_RING_CAP - 1;
/// Consecutive LIFO picks allowed before the FIFO end must run.
pub const LIFO_STREAK_MAX: u8 = 3;
/// Tasks polled per drive round before the loop harvests I/O and timers.
///
/// Tuned empirically: a prime deliberately kept below the 256-entry
/// [`L1_RING_CAP`], large enough to amortize the poll overhead over a useful
/// batch, yet small enough that a self-waking root cannot keep I/O and timer
/// harvests waiting for long.
pub const COOP_BUDGET: u8 = 61;

assert_size!([Option<NonNull<TaskHdr>>; L1_RING_CAP], 2048);

/// Hybrid ready queue with no heap allocation at any point.
///
/// Entries are served from the ring in FIFO order while the LIFO slot serves one
/// recently woken task for at most [`LIFO_STREAK_MAX`] consecutive picks. Once
/// the ring is full, later entries chain through the task header itself, so a
/// burst never grows an array.
pub struct ReadyQueue {
  /// Fixed ring of task slots, resident in L1.
  ring: [Option<NonNull<TaskHdr>>; L1_RING_CAP],
  /// Index of the oldest ring entry.
  head: u16,
  /// Index one past the newest ring entry.
  tail: u16,
  /// Consecutive picks taken from [`Self::lifo_slot`].
  lifo_streak: u8,
  /// Task woken last, served before older entries within the streak cap.
  lifo_slot: Option<NonNull<TaskHdr>>,
  /// First task of the intrusive overflow chain.
  overflow_head: Option<NonNull<TaskHdr>>,
  /// Last task of the intrusive overflow chain.
  overflow_tail: Option<NonNull<TaskHdr>>,
  /// Number of tasks currently linked in the overflow chain.
  overflow_len: usize,
  /// Keeps the queue `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

impl ReadyQueue {
  /// Creates an empty queue.
  #[inline]
  pub const fn new() -> Self {
    Self {
      ring: [None; L1_RING_CAP],
      head: 0,
      tail: 0,
      lifo_streak: 0,
      lifo_slot: None,
      overflow_head: None,
      overflow_tail: None,
      overflow_len: 0,
      _marker: PhantomData,
    }
  }

  /// Total number of queued tasks, including the LIFO slot.
  #[inline]
  pub fn len(&self) -> usize {
    self.ring_len() + self.overflow_len + usize::from(self.lifo_slot.is_some())
  }

  /// Whether no task is queued.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }

  /// Number of tasks held in the fixed ring.
  #[inline]
  pub fn ring_len(&self) -> usize {
    self.tail.wrapping_sub(self.head) as usize
  }

  /// Number of tasks linked in the overflow chain.
  #[inline]
  pub fn overflow_len(&self) -> usize {
    self.overflow_len
  }

  /// Appends `hdr` at the FIFO end.
  ///
  /// The ring accepts entries only while the overflow chain is empty, so the
  /// order across ring and chain stays strictly FIFO.
  ///
  /// # Safety
  ///
  /// `hdr` must point to a live `TaskCell` owned by the current thread, must
  /// carry one unqueued local reference that the queue takes over, and must not
  /// already be queued.
  pub unsafe fn push_fifo(&mut self, hdr: NonNull<TaskHdr>) {
    if self.overflow_head.is_none() && self.ring_len() < L1_RING_CAP {
      let idx = usize::from(self.tail) & L1_RING_MASK;
      self.ring[idx] = Some(hdr);
      self.tail = self.tail.wrapping_add(1);
      return;
    }
    slot_flag_set(hdr, slot_flag_get(hdr) | FLAG_OVERFLOW);
    // SAFETY: forwarded from this method's contract.
    unsafe { chain_push(&mut self.overflow_head, &mut self.overflow_tail, hdr) };
    self.overflow_len += 1;
  }

  /// Stores `hdr` in the LIFO slot, pushing the displaced entry to the FIFO end.
  ///
  /// # Safety
  ///
  /// `hdr` must point to a live `TaskCell` owned by the current thread, must
  /// carry one unqueued local reference that the queue takes over, and must not
  /// already be queued.
  pub unsafe fn push_lifo(&mut self, hdr: NonNull<TaskHdr>) {
    if let Some(prev) = self.lifo_slot.replace(hdr) {
      // SAFETY: the displaced entry is already owned by this queue, so it still
      // fulfils the same invariant as the new argument.
      unsafe { self.push_fifo(prev) };
    }
  }

  /// Removes the oldest task in strict FIFO order.
  pub fn pop_fifo(&mut self) -> Option<NonNull<TaskHdr>> {
    pop_ring_fifo(
      &mut self.ring,
      &mut self.head,
      &mut self.tail,
      &mut self.overflow_head,
      &mut self.overflow_tail,
      &mut self.overflow_len,
    )
  }

  /// Removes the next task, preferring the LIFO slot within the streak cap.
  pub fn pop(&mut self) -> Option<NonNull<TaskHdr>> {
    let Self {
      ring,
      head,
      tail,
      lifo_slot,
      lifo_streak,
      overflow_head,
      overflow_tail,
      overflow_len,
      ..
    } = self;
    pop_lifo_first(lifo_slot, lifo_streak, || {
      pop_ring_fifo(ring, head, tail, overflow_head, overflow_tail, overflow_len)
    })
  }

  /// Drops every queued task and releases the queue reference each entry owns.
  pub fn clear(&mut self) {
    while let Some(hdr) = self.pop() {
      release_queue_ref(hdr);
    }
  }
}

/// Appends `hdr` at the tail of one intrusive FIFO chain.
///
/// The intrusive chain is the overflow end of [`ReadyQueue`] and the whole FIFO
/// end of `GroupQueue`, so the link update lives in one place.
///
/// # Safety
///
/// `hdr` must point to a live `TaskCell` owned by the current thread, carry one
/// unqueued local reference the caller transfers to the chain, and not already
/// be linked into any queue.
#[inline]
pub(crate) unsafe fn chain_push(
  head: &mut Option<NonNull<TaskHdr>>,
  tail: &mut Option<NonNull<TaskHdr>>,
  hdr: NonNull<TaskHdr>,
) {
  queue_next_set(hdr, None);
  match *tail {
    Some(t) => queue_next_set(t, Some(hdr)),
    None => *head = Some(hdr),
  }
  *tail = Some(hdr);
}

/// Pops the next task from a LIFO slot under the [`LIFO_STREAK_MAX`] cap.
///
/// `fifo_pop` reports the FIFO end of the owning queue. The slot is served first
/// while its streak is below the cap, then one FIFO entry, which resets the
/// streak. A slot skipped only by the cap is served last and starts a fresh
/// streak of one, so neither a self-waking task nor an empty slot can starve the
/// FIFO end. Group 0's ring and every auxiliary group share this arbitration.
#[inline]
pub(crate) fn pop_lifo_first(
  lifo_slot: &mut Option<NonNull<TaskHdr>>,
  lifo_streak: &mut u8,
  fifo_pop: impl FnOnce() -> Option<NonNull<TaskHdr>>,
) -> Option<NonNull<TaskHdr>> {
  if *lifo_streak < LIFO_STREAK_MAX
    && let Some(hdr) = lifo_slot.take()
  {
    *lifo_streak += 1;
    return Some(hdr);
  }
  if let Some(hdr) = fifo_pop() {
    *lifo_streak = 0;
    return Some(hdr);
  }
  let hdr = lifo_slot.take()?;
  *lifo_streak = 1;
  Some(hdr)
}

/// Removes the oldest task from the L1 ring, then from its overflow chain.
///
/// The fields are taken one by one so [`pop_lifo_first`] can borrow the LIFO slot
/// and this FIFO end at the same time.
#[inline]
fn pop_ring_fifo(
  ring: &mut [Option<NonNull<TaskHdr>>; L1_RING_CAP],
  head: &mut u16,
  tail: &mut u16,
  overflow_head: &mut Option<NonNull<TaskHdr>>,
  overflow_tail: &mut Option<NonNull<TaskHdr>>,
  overflow_len: &mut usize,
) -> Option<NonNull<TaskHdr>> {
  let ring_len = (*tail).wrapping_sub(*head) as usize;
  if ring_len > 0 {
    let idx = usize::from(*head) & L1_RING_MASK;
    let hdr = ring[idx].take();
    *head = (*head).wrapping_add(1);
    return hdr;
  }
  let hdr = (*overflow_head)?;
  *overflow_head = queue_next_get(hdr);
  queue_next_set(hdr, None);
  slot_flag_set(hdr, slot_flag_get(hdr) & !FLAG_OVERFLOW);
  *overflow_len -= 1;
  if *overflow_len == 0 {
    *overflow_tail = None;
  }
  Some(hdr)
}

/// Clears the scheduled marker and releases one queued local reference.
///
/// Every queued entry owns exactly one local reference. The marker is cleared
/// before the release because a destructor may wake the task again; a stale
/// marker would then swallow that wake-up.
pub(crate) fn release_queue_ref(hdr: NonNull<TaskHdr>) {
  let state = state_get(hdr);
  if state & (STATE_COMPLETED | STATE_REMOTE_CLEANUP) == 0 {
    state_and(hdr, !STATE_SCHEDULED);
  }
  // The FIFO hint only describes an entry that is actually queued, so it must
  // not survive a release that never reached the ready queue.
  slot_flag_set(hdr, slot_flag_get(hdr) & !FLAG_YIELD_FIFO);
  // SAFETY: the caller transfers the single local reference owned by the queue
  // entry, and the drop releases exactly that reference.
  drop(unsafe { RawTask::from_raw(hdr) });
}

impl Default for ReadyQueue {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for ReadyQueue {
  fn drop(&mut self) {
    self.clear();
  }
}

/// Outcome of one bounded drive round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DriveStat {
  /// Tasks polled during the round.
  pub polled: usize,
  /// Whether the queue still holds work after the round.
  pub has_more: bool,
}

/// Per-context mutable runtime state, allocated once on the heap.
///
/// The public handle only stores a pointer to this block. Moving the handle
/// therefore never moves the state, so every thread-local registration keeps
/// addressing the same allocation with the same provenance tag.
pub(crate) struct CoreInner {
  /// Identifier unique among the contexts of this thread.
  ctx_id: u64,
  /// Owner thread that allocated every task of this context.
  owner_id: u64,
  /// Set while the context drains its tasks and rejects new queue entries.
  shutting_down: Cell<bool>,
  /// Ready queue driven by Group 0 of this context.
  ready: RefCell<ReadyQueue>,
  /// Bitmask of non-empty auxiliary groups `1..MAX_SCHED_GROUP`.
  non_default_mask: Cell<u8>,
  /// Set once an auxiliary group was configured or used on this context.
  ///
  /// While it stays clear the WFQ table of a single-group core is forever idle,
  /// so the idle reset returns without borrowing the table or clearing its
  /// `vruntime` array.
  multi_group_active: Cell<bool>,
  /// Scheduling group currently executing on this core, if inside WFQ poll.
  running_gid: Cell<Option<u8>>,
  /// WFQ weights and queues for auxiliary groups `1..MAX_SCHED_GROUP`.
  sched_group: RefCell<SchedGroupTable>,
  /// Every live task spawned through this context.
  active_li: RefCell<IntrusiveList<TaskHdr>>,
  /// Inbox of destructor tickets returned by remote threads.
  wake_sink: WakeDrainQueue,
  /// Timing wheel driven by this context, shared with every armed `Sleep`.
  ///
  /// The wheel owns its own next-deadline query, so a sleep holds only this
  /// handle and no second shared cell.
  timer: Rc<RefCell<TimerWheel>>,
  /// Scratch buffer of fired wakers, reused across advances.
  waker_scratch: RefCell<Vec<Waker>>,
  /// 1 Hz idle-memory reclaim hooks of this context.
  reclaim: ReclaimHookList,
  /// Clock reading of the last built-in task-cell reclaim tick.
  slab_reclaim_ns: Cell<u64>,
  /// Anchor that maps an `Instant` deadline onto the wheel timeline.
  #[cfg(feature = "std")]
  clock_anchor: Cell<Option<(Instant, u64)>>,
  /// Clock of the executor driving this context, once one installed it.
  ///
  /// A relative deadline resolves against the wheel reading, so a turn that
  /// skipped its clock read hands the context the means to refresh that reading
  /// before anything is placed on the wheel. A standalone context keeps `None`
  /// and never marks the reading stale.
  time_src: RefCell<Option<Rc<dyn Clock>>>,
  /// Set while the wheel reading may lag the timeline of [`Self::time_src`].
  time_stale: Cell<bool>,
  /// Configuration applied when the blocking pool is first created.
  #[cfg(feature = "std")]
  blocking_cfg: Cell<BlockingCfg>,
  /// Off-core worker pool, allocated on the first `spawn_blocking`.
  #[cfg(feature = "std")]
  blocking: OnceCell<BlockingPool>,
  /// Loop wake source forwarded to the inbox and to a future pool.
  wake_hook: RefCell<Option<WakeHook>>,
}

/// Refreshes the cached innermost context from the entry stack.
fn sync_top(state: &ExecTlsState) {
  let top = state
    .entry_stack()
    .try_borrow()
    .ok()
    .and_then(|stack| stack.last().map(|&(_, ptr)| ptr));
  state.core_ctx().set(top);
}

/// Pushes one entry guard and caches its context as the current one.
fn push_enter(inner: NonNull<CoreInner>) -> u64 {
  let Some(guard_id) = tls::with_state(|state| {
    let guard_id = state.next_guard_id();
    if let Ok(mut stack) = state.entry_stack().try_borrow_mut() {
      stack.push((guard_id, inner));
    }
    state.core_ctx().set(Some(inner));
    guard_id
  }) else {
    return 0;
  };
  guard_id
}

/// Removes one entry guard from the entry stack and refreshes the cache.
fn pop_enter(guard_id: u64) {
  let _ = tls::with_state(|state| {
    if let Ok(mut stack) = state.entry_stack().try_borrow_mut() {
      if stack.last().is_some_and(|&(id, _)| id == guard_id) {
        stack.pop();
      } else if let Some(pos) = stack.iter().position(|&(id, _)| id == guard_id) {
        stack.remove(pos);
      }
    }
    sync_top(state);
  });
}

/// Owner-core execution state exposed as one handle.
///
/// A context is created on the core thread that drives it and is never shared:
/// the type is `!Send + !Sync`, so every field stays plain single-thread state.
pub struct CoreContext {
  /// Heap block holding every mutable field.
  inner: NonNull<CoreInner>,
  /// Keeps the context `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

impl CoreContext {
  /// Creates an empty context on the calling thread and registers it.
  pub fn new() -> Self {
    Self::with_now_ns(0)
  }

  /// Creates a context whose clock already reads `now_ns`.
  ///
  /// The value becomes tick zero, so a deterministic test can start the wheel
  /// at any offset without touching the host clock.
  pub fn with_now_ns(now_ns: u64) -> Self {
    Self::with_now_and_tick_ns(now_ns, NS_PER_TICK)
  }

  /// Creates a context whose clock already reads `now_ns` with timer-wheel tick length `tick_ns`.
  ///
  /// A zero `tick_ns` falls back to the default millisecond tick.
  pub fn with_now_and_tick_ns(now_ns: u64, tick_ns: u64) -> Self {
    let ctx_id = tls::with_state(ExecTlsState::next_ctx_id).unwrap_or(0);
    // Degenerate-context contract: identifier 0 names no context and is only
    // produced once the thread-local state is gone; `take_next` skips it, so
    // `unlink_active_task` and `lookup_ctx` may treat 0 as a sentinel.
    debug_assert!(
      ctx_id != 0 || tls::with_state(|_| ()).is_none(),
      "context identifier 0 reserved for the torn-down TLS fallback was reused",
    );
    let owner_id = current_owner_id();
    let raw = Box::into_raw(Box::new(CoreInner {
      ctx_id,
      owner_id,
      shutting_down: Cell::new(false),
      ready: RefCell::new(ReadyQueue::new()),
      non_default_mask: Cell::new(0),
      multi_group_active: Cell::new(false),
      running_gid: Cell::new(None),
      sched_group: RefCell::new(SchedGroupTable::new()),
      active_li: RefCell::new(IntrusiveList::new()),
      wake_sink: WakeDrainQueue::new(),
      timer: Rc::new(RefCell::new(TimerWheel::with_tick_ns(now_ns, tick_ns))),
      waker_scratch: RefCell::new(Vec::new()),
      reclaim: ReclaimHookList::new(now_ns),
      slab_reclaim_ns: Cell::new(now_ns),
      #[cfg(feature = "std")]
      clock_anchor: Cell::new(None),
      time_src: RefCell::new(None),
      time_stale: Cell::new(false),
      #[cfg(feature = "std")]
      blocking_cfg: Cell::new(BlockingCfg::new()),
      #[cfg(feature = "std")]
      blocking: OnceCell::new(),
      wake_hook: RefCell::new(None),
    }));
    // SAFETY: `Box::into_raw` never returns a null pointer.
    let inner = unsafe { NonNull::new_unchecked(raw) };
    let _ = tls::with_state(|state| {
      if let Ok(mut map) = state.core_map().try_borrow_mut() {
        map.push((ctx_id, inner));
      }
    });
    Self {
      inner,
      _marker: PhantomData,
    }
  }

  /// Borrows the heap state of this context.
  #[inline]
  fn inner(&self) -> &CoreInner {
    // SAFETY: the block is allocated in `new` and freed once in `Drop`, after
    // every method that reaches this borrow has returned.
    unsafe { self.inner.as_ref() }
  }

  /// Borrows the active task list of this context.
  #[inline]
  fn active(&self) -> &RefCell<IntrusiveList<TaskHdr>> {
    &self.inner().active_li
  }

  /// Enters this context until the returned guard drops.
  pub fn enter(&self) -> CoreGuard<'_> {
    CoreGuard::new(self.inner)
  }

  /// Ready queue of this context (Group 0).
  #[inline]
  pub fn ready(&self) -> &RefCell<ReadyQueue> {
    &self.inner().ready
  }

  /// Whether any group on this context currently holds queued tasks.
  #[inline]
  pub fn has_queued(&self) -> bool {
    let inner = self.inner();
    !inner.ready.borrow().is_empty() || inner.non_default_mask.get() != 0
  }

  /// Arms the per-core preemption slice from the cached anchor and current tick.
  #[inline]
  pub(crate) fn arm_preempt(&self, now_ns: u64) {
    #[cfg(feature = "std")]
    let anchor = self.inner().clock_anchor.get();
    #[cfg(not(feature = "std"))]
    let anchor = ();
    preempt_arm_from_anchor(anchor, now_ns);
  }

  /// Sets the WFQ fair share of `group` on this context (`0` clamps to `1`).
  #[inline]
  pub fn set_group_share(&self, group: SchedGroup, share: u32) {
    let inner = self.inner();
    if group != SchedGroup::DEFAULT {
      inner.multi_group_active.set(true);
    }
    inner.sched_group.borrow_mut().set_share(group, share);
  }

  /// Returns the current WFQ fair share of `group` on this context.
  #[inline]
  pub fn group_share(&self, group: SchedGroup) -> u32 {
    self.inner().sched_group.borrow().share(group)
  }

  /// Remote ticket inbox of this context.
  #[inline]
  pub fn wake_sink(&self) -> &WakeDrainQueue {
    &self.inner().wake_sink
  }

  /// Current clock reading of this context, in nanoseconds.
  ///
  /// The reading is the wheel timeline, refreshed from the driving clock when a
  /// turn that skipped its clock read left it behind, so a caller never observes
  /// a value older than the last turn that needed time.
  #[inline]
  pub fn now_ns(&self) -> u64 {
    fresh_now_ns(self.inner())
  }

  /// Wheel reading of this context without refreshing it.
  ///
  /// The turn loop compares this reading with deadlines of the same timeline, so
  /// it needs no clock read of its own.
  #[inline]
  pub(crate) fn wheel_now_ns(&self) -> u64 {
    self.inner().timer.borrow().now_ns()
  }

  /// Installs the clock of the executor that drives this context.
  ///
  /// The context resolves a relative deadline against its wheel reading, so it
  /// needs the driving clock to refresh that reading after a turn that skipped
  /// the clock read. A standalone context keeps no source and never marks the
  /// reading stale.
  #[inline]
  pub(crate) fn set_time_src(&self, clock: Rc<dyn Clock>) {
    *self.inner().time_src.borrow_mut() = Some(clock);
  }

  /// Marks the wheel reading as lagging the timeline of the installed clock.
  ///
  /// The executor calls this after a turn that skipped its clock read while
  /// nothing was armed; the next caller that needs the current time refreshes
  /// the reading through [`Self::set_time_src`]'s clock first.
  #[inline]
  pub(crate) fn mark_time_stale(&self) {
    self.inner().time_stale.set(true);
  }

  /// Anchors `instant` to the current clock reading `now_ns`.
  ///
  /// A deadline expressed as an `Instant` is then resolved on the same
  /// deterministic timeline as every nanosecond deadline.
  #[cfg(feature = "std")]
  pub fn set_clock_anchor(&self, instant: Instant, now_ns: u64) {
    self.inner().clock_anchor.set(Some((instant, now_ns)));
  }

  /// Absolute nanosecond deadline of the next node the wheel will fire.
  ///
  /// The value is the cache maintained by every arm, cancel and advance, so the
  /// turn loop reads one `Cell` without borrowing the wheel.
  #[inline]
  pub fn next_deadline_ns(&self) -> Option<u64> {
    self.inner().timer.borrow().next_deadline_ns()
  }

  /// Nanosecond deadline of the next registered context reclaim tick, or `None`.
  #[inline]
  pub fn next_reclaim_ns(&self) -> Option<u64> {
    self.inner().reclaim.next_reclaim_ns()
  }

  /// Nanosecond deadline of the built-in task-cell reclaim tick, or `None`.
  ///
  /// The tick only exists while the core thread caches free task blocks, so an
  /// idle executor without cached blocks parks unbounded instead of waking once
  /// per second for nothing.
  #[inline]
  pub fn next_slab_reclaim_ns(&self) -> Option<u64> {
    TaskSlab::has_cached().then(|| {
      self
        .inner()
        .slab_reclaim_ns
        .get()
        .saturating_add(RECLAIM_INTERVAL_NS)
    })
  }

  /// Whether the context currently holds idle memory worth reclaiming.
  #[inline]
  pub fn has_dirty_reclaim(&self) -> bool {
    !self.inner().reclaim.is_empty() || TaskSlab::has_cached()
  }

  /// Earliest of the next timer deadline, context reclaim tick and slab tick.
  pub fn next_wakeup_ns(&self) -> Option<u64> {
    let deadline = self.next_deadline_ns();
    let reclaim = self.inner().reclaim.next_reclaim_ns();
    let slab = self.next_slab_reclaim_ns();
    [deadline, reclaim, slab].into_iter().flatten().min()
  }

  /// Advances the clock to `now_ns`, fires due timers and runs the reclaim tick.
  ///
  /// The wheel borrow is released before any fired waker is woken, so a waker
  /// destructor may re-enter the timer without panicking.
  pub fn advance_time(&self, now_ns: u64) -> TimerStat {
    let _guard = self.enter();
    self.advance_time_entered(now_ns)
  }

  /// Advances the clock to `now_ns` on an already entered context.
  ///
  /// The executor loop enters the context once per turn, so this sibling skips
  /// the thread-local entry push and pop that [`Self::advance_time`] performs.
  pub(crate) fn advance_time_entered(&self, now_ns: u64) -> TimerStat {
    let inner = self.inner();
    // The scratch buffer is declared before the wheel borrow, so an unwind drops
    // the borrow first and only then the wakers it produced.
    let mut waker_li = take(&mut *inner.waker_scratch.borrow_mut());
    let fired = {
      let mut timer = inner.timer.borrow_mut();
      // The wheel now holds this reading, so nothing is left to refresh.
      inner.time_stale.set(false);
      timer.advance_into(now_ns, &mut waker_li)
    };
    for waker in waker_li.drain(..) {
      waker.wake();
    }
    *inner.waker_scratch.borrow_mut() = waker_li;
    let now_ns = self.now_ns();
    let reclaimed = inner.reclaim.run_due(now_ns);
    self.run_slab_reclaim(now_ns);
    TimerStat { fired, reclaimed }
  }

  /// Runs the built-in task-cell reclaim tick when one full interval elapsed.
  ///
  /// The tick rides on the same 1 Hz cadence as the registered hooks but is not
  /// part of the user-visible hook list, so it neither inflates the reported
  /// reclamation count of a user hook nor keeps a clean executor from parking.
  fn run_slab_reclaim(&self, now_ns: u64) {
    let inner = self.inner();
    let Some(due) = inner.slab_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS) else {
      return;
    };
    if now_ns < due {
      return;
    }
    inner.slab_reclaim_ns.set(now_ns);
    TASK_SLAB_RECLAIM.on_reclaim(now_ns);
  }

  /// Registers a reclaim hook on this context.
  pub fn register_reclaim(&self, hook: Rc<dyn ReclaimHook>) -> ReclaimId {
    let now_ns = self.now_ns();
    self.inner().reclaim.register(hook, now_ns)
  }

  /// Removes a reclaim hook from this context.
  #[inline]
  pub fn unregister_reclaim(&self, id: ReclaimId) -> bool {
    self.inner().reclaim.unregister(id)
  }

  /// Installs the wake source used by remote tickets and job completions.
  ///
  /// The hook is remembered for a blocking pool created later, and forwarded to
  /// the pool when one already exists.
  pub fn set_remote_wake<W: RemoteWake>(&self, wake: W) {
    let hook = WakeHook::new(wake);
    let inner = self.inner();
    // Record the hook before forwarding it, so a completion raised by either
    // setter already finds the new hook.
    let old = inner.wake_hook.borrow_mut().replace(hook.clone());
    inner.wake_sink.set_wake_hook(hook.clone());
    #[cfg(feature = "std")]
    if let Some(pool) = inner.blocking.get() {
      pool.set_wake_hook(hook);
    }
    #[cfg(not(feature = "std"))]
    drop(hook);
    // A replaced hook drops outside the borrow, so its destructor may re-enter.
    drop(old);
  }

  /// Sets the blocking pool configuration.
  ///
  /// Returns `false` once the pool exists, because the worker bound of a live
  /// pool is not rewritten.
  #[cfg(feature = "std")]
  pub fn set_blocking_cfg(&self, cfg: BlockingCfg) -> bool {
    let inner = self.inner();
    if inner.blocking.get().is_some() {
      return false;
    }
    inner.blocking_cfg.set(cfg);
    true
  }

  /// Whether a blocking pool was already created on this context.
  #[cfg(feature = "std")]
  #[inline]
  pub fn has_blocking_pool(&self) -> bool {
    self.inner().blocking.get().is_some()
  }

  /// Number of live blocking workers, zero before the first job.
  #[cfg(feature = "std")]
  pub fn blocking_worker_cnt(&self) -> usize {
    self
      .inner()
      .blocking
      .get()
      .map_or(0, BlockingPool::worker_cnt)
  }

  /// Offloads `f` to the blocking pool, creating it on first use.
  #[cfg(feature = "std")]
  pub fn spawn_blocking<F, R>(&self, f: F) -> BlockingHandle<R>
  where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
  {
    self.inner().spawn_blocking(f)
  }

  /// Whether at least one task spawned here is still alive.
  #[inline]
  pub fn has_active(&self) -> bool {
    !self.active().borrow().is_empty()
  }

  /// Executes every ticket returned by a remote thread and reports how many ran.
  ///
  /// The call stays out of line so the drive round keeps one compact body: the
  /// ticket path, including its out-of-line `drain_pending`, never expands into
  /// the loop that spawn and poll code inlines.
  #[inline(never)]
  pub fn drain_remote(&self) -> usize {
    let _guard = self.enter();
    self.drain_remote_entered()
  }

  /// Executes every remote ticket on an already entered context.
  ///
  /// The executor loop enters the context once per turn, so this sibling skips
  /// the thread-local entry push and pop of [`Self::drain_remote`]. The
  /// out-of-line body also keeps the cold ticket drain out of the spawn and
  /// drive symbols that a zero-atomic audit walks.
  #[inline(never)]
  pub(crate) fn drain_remote_entered(&self) -> usize {
    self.wake_sink().drain_ticket_li(|ticket| {
      // SAFETY: the sink only lives on the thread that created the tasks the
      // tickets release.
      unsafe { ticket.exec_on_owner() };
    })
  }

  /// Harvests remote tickets and polls at most `budget` tasks across active groups.
  ///
  /// The body stays out of line so a hot benchmark symbol only carries the
  /// call, and the cold ticket drain sits one level below the audited graph.
  #[inline(never)]
  pub fn drive_budget(&self, budget: usize) -> DriveStat {
    let _guard = self.enter();
    self.drain_remote_entered();
    self.drive_budget_entered(budget)
  }

  /// Polls at most `budget` ready tasks on an already entered context.
  ///
  /// Remote tickets are left to the caller, which lets the executor loop drain
  /// them exactly once per turn instead of twice.
  pub(crate) fn drive_budget_entered(&self, budget: usize) -> DriveStat {
    self.inner().drive_budget(budget)
  }

  /// Drives the queue until no task and no remote ticket remains.
  pub fn drive_until_idle(&self) -> usize {
    let _guard = self.enter();
    let mut total = 0;
    loop {
      self.drain_remote_entered();
      total += self.drive_budget_entered(COOP_BUDGET as usize).polled;
      if !self.has_queued() && !self.wake_sink().has_pending() {
        return total;
      }
    }
  }

  /// Cancels every live task and drains every queued entry.
  ///
  /// New queue entries are rejected for the duration of the drain, so a wake-up
  /// raised by a destructor cannot revive a task that is being shut down. Every
  /// borrow is released before a task is dropped or completed, so a re-entrant
  /// destructor never panics on a borrowed `RefCell`.
  pub fn shutdown_active(&self) {
    let inner = self.inner();
    let prev = inner.shutting_down.replace(true);
    let _restore = RestoreShutdown {
      cell: &inner.shutting_down,
      prev,
    };
    let mut pending = Vec::new();
    loop {
      // Unlink every active node before any queue reference is released: a
      // released reference may free its task, and a freed node must never stay
      // reachable from the list. The temporary reference keeps each task alive
      // even when the ready drain below releases its queue reference, and it
      // does not depend on the thread-local context map, which a thread-exit
      // destructor may already have torn down.
      while let Some(hdr) = { inner.active_li.borrow_mut().pop_front() } {
        state_and(hdr, !STATE_ACTIVE_LINKED);
        local_inc(hdr);
        pending.push(hdr);
      }

      while let Some(hdr) = inner.pop_any() {
        release_queue_ref(hdr);
      }

      inner.wake_sink.drain_ticket_li(|ticket| {
        // SAFETY: the sink only lives on the thread that created the tasks the
        // tickets release.
        unsafe { ticket.exec_on_owner() };
      });

      if pending.is_empty()
        && inner.ready.borrow().is_empty()
        && inner.non_default_mask.get() == 0
        && inner.active_li.borrow().is_empty()
        && !inner.wake_sink.has_pending()
      {
        return;
      }

      // Cancel the tasks unlinked above. Their destructors may wake or spawn
      // further work, which the next round drains and cancels.
      for hdr in pending.drain(..) {
        let vtable = vtable_of(hdr);
        // SAFETY: the loop holds one temporary reference to `hdr`, so the cell
        // is live even if its queue reference is already gone.
        unsafe { (vtable.cancel_immediate)(hdr) };
        local_dec(hdr);
      }
    }
  }
}

/// Restores the `shutting_down` flag when an explicit shutdown drain finishes.
struct RestoreShutdown<'a> {
  /// Flag cell of the drained context.
  cell: &'a Cell<bool>,
  /// Value the flag held before the drain.
  prev: bool,
}

impl Drop for RestoreShutdown<'_> {
  fn drop(&mut self) {
    self.cell.set(self.prev);
  }
}

impl Default for CoreContext {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for CoreContext {
  fn drop(&mut self) {
    let inner = self.inner();
    let ptr = self.inner;
    // Block every new queue entry before draining what is left.
    inner.shutting_down.set(true);
    // Leave the entry stack before any destructor runs, so even a forgotten
    // guard cannot hand a dying context to `current_ctx` during the teardown.
    let _ = tls::with_state(|state| {
      if let Ok(mut stack) = state.entry_stack().try_borrow_mut() {
        stack.retain(|&(_, p)| p != ptr);
      }
      sync_top(state);
    });
    // Release every reclaim hook, unlink the tasks, then unlink the timers a
    // surviving `Sleep` may still own. The leftover wakers drop after the wheel
    // borrow ended, so their destructors may re-enter this context.
    inner.reclaim.clear();
    drain_active_and_timer(inner);
    self.shutdown_active();
    // Joining the workers here guarantees that every completion they raise has
    // reached the inbox before the final sweep, so no remote thread outlives the
    // sink that would have to receive its ticket.
    #[cfg(feature = "std")]
    if let Some(pool) = inner.blocking.get() {
      pool.shutdown();
    }
    // A waker or hook destructor above may have spawned work or armed a timer,
    // so sweep once more.
    inner.reclaim.clear();
    drain_active_and_timer(inner);
    self.shutdown_active();
    let hook = inner.wake_hook.borrow_mut().take();
    // The hook drops outside the borrow, so its destructor may re-enter.
    drop(hook);
    let _ = tls::with_state(|state| {
      if let Ok(mut map) = state.core_map().try_borrow_mut() {
        map.retain(|&(_, p)| p != ptr);
      }
    });
    // SAFETY: the block came from `Box::into_raw` in `new`; no entry of the
    // thread-local context map, no inbox registration, no entry guard and no
    // timer node addresses it any more, and `shutdown_active` emptied it.
    unsafe { drop(Box::from_raw(ptr.as_ptr())) };
  }
}

/// Unlinks every active task and timer of `inner`, then cancels the tasks.
///
/// Active nodes detach before any timer waker drops, so a task released by a
/// waker is already unlinked; its release path short-circuits before consulting
/// the thread-local context map, which a thread-exit destructor may already
/// have torn down.
fn drain_active_and_timer(inner: &CoreInner) {
  let mut pending = Vec::new();
  while let Some(hdr) = { inner.active_li.borrow_mut().pop_front() } {
    state_and(hdr, !STATE_ACTIVE_LINKED);
    local_inc(hdr);
    pending.push(hdr);
  }
  clear_timer(inner);
  for hdr in pending.drain(..) {
    let vtable = vtable_of(hdr);
    // SAFETY: the loop holds one temporary reference to `hdr`, so the cell is
    // live even when a waker drop already released its last queue reference.
    unsafe { (vtable.cancel_immediate)(hdr) };
    local_dec(hdr);
  }
}

/// Unlinks every timer of `inner` and drops the released wakers afterwards.
fn clear_timer(inner: &CoreInner) {
  let mut leftover = Vec::new();
  {
    let mut timer = inner.timer.borrow_mut();
    timer.clear(&mut leftover);
  }
  drop(leftover);
}

impl CoreContext {
  /// Allocates one task on this context (in the inherited or default group),
  /// links it into the active list and schedules it.
  ///
  /// The returned handle owns one local reference, so awaiting it yields the
  /// output of `fut` and dropping it detaches the task instead of cancelling it.
  #[inline]
  pub fn spawn<F: Future + 'static>(&self, fut: F) -> JoinHandle<F::Output> {
    self.spawn_in(sched_group(), fut)
  }

  /// Allocates one task in `group` on this context, links it into the active
  /// list and schedules it.
  #[inline]
  pub fn spawn_in<F: Future + 'static>(&self, group: SchedGroup, fut: F) -> JoinHandle<F::Output> {
    spawn_task_in(self.inner, group, fut)
  }
}

/// Allocates one task in `group` on `inner`, links it into its active list and
/// schedules it.
fn spawn_task_in<F: Future + 'static>(
  inner: NonNull<CoreInner>,
  group: SchedGroup,
  fut: F,
) -> JoinHandle<F::Output> {
  // A context that is already entered needs no new entry guard: the guard only
  // makes `inner` the current context, and the common spawn runs from the body
  // of that very context.
  if current_ctx() == Some(inner) {
    return spawn_entered_in(inner, group, fut);
  }
  let _guard = CoreGuard::new(inner);
  spawn_entered_in(inner, group, fut)
}

/// Allocates one task in `group` on the entered context `inner`.
fn spawn_entered_in<F: Future + 'static>(
  inner: NonNull<CoreInner>,
  group: SchedGroup,
  fut: F,
) -> JoinHandle<F::Output> {
  // SAFETY: the block stays live for the whole call, and the caller entered
  // this context (or the fast enqueue path below) before touching its queue.
  let this = unsafe { inner.as_ref() };
  let sched = CoreSched {
    ctx_id: this.ctx_id as u32,
    inbox: this.wake_sink.inbox(),
    epoch: this.wake_sink.generation(),
  };
  let (run, join) = RawTask::new_on(fut, sched, this.owner_id);
  let hdr = run.hdr_ptr();
  if group != SchedGroup::DEFAULT {
    sched_group_set(hdr, group.as_u8());
  }
  this.attach_active(hdr);
  // A fresh task in the default group on a context that runs no auxiliary group
  // is enqueued directly: no state bit is pending, no context lookup is needed
  // and the header already carries group zero. Anything else keeps the generic
  // schedule path, which handles yield hints, group queues and shutdown.
  if group == SchedGroup::DEFAULT && this.non_default_mask.get() == 0 && !this.shutting_down.get() {
    state_or(hdr, STATE_SCHEDULED);
    // SAFETY: `run` transfers its queue reference to the queue entry.
    unsafe { this.ready.borrow_mut().push_lifo(hdr) };
    forget(run);
  } else {
    run.schedule();
  }
  JoinHandle::new(join)
}

/// Reads the elapsed nanoseconds since `start` with a single clock sample.
#[cfg(feature = "std")]
#[inline]
fn sample_elapsed(start: &mut Instant) -> u64 {
  let now = Instant::now();
  let raw_ns = now.saturating_duration_since(*start).as_nanos();
  *start = now;
  u64::try_from(raw_ns).unwrap_or(u64::MAX).max(1)
}

impl CoreInner {
  /// Polls up to `budget` ready tasks, staying on the fast Group-0 L1 ring
  /// whenever no auxiliary scheduling group has queued work.
  fn drive_budget(&self, budget: usize) -> DriveStat {
    preempt_ensure_armed();
    let mut polled = 0;
    while polled < budget {
      if self.non_default_mask.get() != 0 {
        return self.drive_wfq_budget(budget, polled);
      }
      let Some(hdr) = ({ self.ready.borrow_mut().pop() }) else {
        break;
      };
      // SAFETY: the queue entry owns one reference and transfers it to the poll.
      unsafe { RawTask::from_raw(hdr) }.poll_once();
      polled += 1;
      if preempt_take_trigger() {
        break;
      }
    }
    self.finish_drive(polled)
  }

  /// Polls remaining budget across active scheduling groups by minimum vruntime.
  fn drive_wfq_budget(&self, budget: usize, mut polled: usize) -> DriveStat {
    let slice_ns = preempt_slice_ns();
    let mut round_elapsed_ns: u64 = 0;
    #[cfg(feature = "std")]
    let mut last_sample = Instant::now();
    while polled < budget {
      let g0_active = !self.ready.borrow().is_empty();
      let Some(gid) = ({ self.sched_group.borrow().pick_wfq(g0_active) }) else {
        break;
      };
      let hdr = if gid == 0 {
        self.ready.borrow_mut().pop()
      } else {
        let mut tbl = self.sched_group.borrow_mut();
        let hdr = tbl.pop_extra(gid);
        self.non_default_mask.set(tbl.non_default_mask());
        hdr
      };
      let Some(hdr) = hdr else {
        continue;
      };
      self.running_gid.set(Some(gid as u8));
      // SAFETY: the queue entry owns one reference and transfers it to the poll.
      unsafe { RawTask::from_raw(hdr) }.poll_once();
      self.running_gid.set(None);
      // A bare target has no monotonic source inside the scheduler kernel, so
      // one poll is charged the minimum unit of virtual time; the poll-count
      // preemption fallback of `sched` still guarantees that a group yields.
      #[cfg(feature = "std")]
      let dt_ns = sample_elapsed(&mut last_sample);
      #[cfg(not(feature = "std"))]
      let dt_ns = 1;
      round_elapsed_ns = round_elapsed_ns.saturating_add(dt_ns);
      let g0_now = !self.ready.borrow().is_empty();
      let active_mask = self.non_default_mask.get() | u8::from(g0_now);
      self
        .sched_group
        .borrow_mut()
        .charge(gid, dt_ns, active_mask);
      polled += 1;
      if preempt_take_trigger() || (slice_ns > 0 && round_elapsed_ns >= slice_ns) {
        break;
      }
    }
    self.finish_drive(polled)
  }

  /// Closes one drive round: reports what remains and drops idle vruntime debt.
  fn finish_drive(&self, polled: usize) -> DriveStat {
    let has_more = !self.ready.borrow().is_empty() || self.non_default_mask.get() != 0;
    if !has_more {
      self.reset_vruntime_on_idle();
    }
    DriveStat { polled, has_more }
  }

  /// Drops the accumulated WFQ debt once the core has nothing runnable.
  ///
  /// An idle core owes no virtual time, so keeping the debt of the previous
  /// active window would make a high-share group pay for time it never consumed
  /// as soon as work returns. A group that is only mid-poll keeps its history,
  /// because it did consume time in this window.
  ///
  /// A core that never configured or ran an auxiliary group owns an untouched
  /// table, so the call returns after one `Cell` read without borrowing the
  /// table, checking the queue or clearing the virtual-runtime array.
  #[inline]
  fn reset_vruntime_on_idle(&self) {
    if !self.multi_group_active.get() {
      return;
    }
    if self.running_gid.get().is_some() {
      return;
    }
    if !self.ready.borrow().is_empty() || self.non_default_mask.get() != 0 {
      return;
    }
    self.sched_group.borrow_mut().reset_vruntime_on_idle();
  }

  /// Pops one task from any scheduling group during teardown.
  fn pop_any(&self) -> Option<NonNull<TaskHdr>> {
    if let Some(hdr) = self.ready.borrow_mut().pop() {
      return Some(hdr);
    }
    if self.non_default_mask.get() == 0 {
      return None;
    }
    let mut tbl = self.sched_group.borrow_mut();
    let hdr = tbl.pop_any_extra();
    self.non_default_mask.set(tbl.non_default_mask());
    hdr
  }

  /// Links `hdr` into the active task list of this context.
  fn attach_active(&self, hdr: NonNull<TaskHdr>) {
    state_or(hdr, STATE_ACTIVE_LINKED);
    // SAFETY: the task cell is boxed and pinned for its whole life, and this
    // context owns the list the node is linked into.
    unsafe { self.active_li.borrow_mut().push_back(hdr) };
  }

  /// Blocking pool of this context, created on first use.
  #[cfg(feature = "std")]
  fn blocking_pool(&self) -> &BlockingPool {
    self.blocking.get_or_init(|| {
      // The wake hook is copied out before the pool exists, so a completion
      // raised after this point always reaches the loop.
      BlockingPool::with_wake_hook(self.blocking_cfg.get(), self.wake_hook.borrow().clone())
    })
  }

  /// Offloads `f`, or returns a closed handle once the context is shutting down.
  #[cfg(feature = "std")]
  fn spawn_blocking<F, R>(&self, f: F) -> BlockingHandle<R>
  where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
  {
    if self.shutting_down.get() {
      return BlockingHandle::closed();
    }
    self.blocking_pool().spawn(f)
  }
}

impl Clock for CoreContext {
  #[inline]
  fn now_ns(&self) -> u64 {
    Self::now_ns(self)
  }
}

impl LocalSpawn for CoreContext {
  fn spawn_boxed(&self, fut: Pin<Box<dyn Future<Output = ()>>>) {
    self.spawn(fut).detach();
  }
}

/// Scoped activation of one [`CoreContext`] on the calling thread.
///
/// The guard only removes its own stack entry, so nested contexts, a forgotten
/// guard and a context dropped before an outer guard all stay safe.
pub struct CoreGuard<'a> {
  /// Identifier of this entry in the thread-local entry stack.
  guard_id: u64,
  /// Ties the guard to the context borrow it came from.
  _marker: PhantomData<&'a CoreContext>,
}

impl<'a> CoreGuard<'a> {
  /// Registers one entry of `inner`.
  fn new(inner: NonNull<CoreInner>) -> Self {
    Self {
      guard_id: push_enter(inner),
      _marker: PhantomData,
    }
  }
}

impl Drop for CoreGuard<'_> {
  fn drop(&mut self) {
    pop_enter(self.guard_id);
  }
}

/// Unlinks `hdr` from the active task list of its owner context.
///
/// The call does nothing for a task that was never linked, which is every task
/// driven by a scheduler that does not belong to a [`CoreContext`]. The fast
/// path reaches the list through the entered context; the fallback reaches it
/// through the thread-local context map, so a task or waker that outlives its
/// guard can still unlink itself.
#[inline]
pub(crate) fn unlink_active_task(hdr: NonNull<TaskHdr>, ctx_id_fn: impl FnOnce() -> u64) {
  if state_get(hdr) & STATE_ACTIVE_LINKED == 0 {
    return;
  }
  state_and(hdr, !STATE_ACTIVE_LINKED);
  let ctx_id = ctx_id_fn();
  if ctx_id == 0 {
    // Zero is the degraded identifier produced while the thread-local state is
    // being torn down (`CoreContext::with_now_and_tick_ns` falls back to it), so
    // no registry on this thread can resolve the owner any more. Leaving the
    // node linked is safe only because cells are released after the active
    // table is fully popped: a context drop drains the whole list while holding
    // one temporary reference per node (`drain_active_and_timer`) and releases
    // the popped cells afterwards, so the release path never frees a linked
    // node.
    return;
  }
  // The task normally belongs to the context entered right now, so the common
  // path compares one identifier and removes the node. Only a wake from an
  // outer or other context pays for the registry walk.
  if let Some(ptr) = current_ctx() {
    // SAFETY: every cached pointer addresses a live context block.
    let inner = unsafe { ptr.as_ref() };
    if inner.ctx_id == ctx_id {
      // SAFETY: the node is embedded in the pinned task and linked in this
      // list, so removing it only rewires live raw pointers.
      unsafe { inner.active_li.borrow_mut().remove(hdr) };
      return;
    }
  }
  unlink_active_task_slow(hdr, ctx_id);
}

/// Unlinks `hdr` through the thread-local context registry.
///
/// Kept out of line: a task that outlives its entry guard is the rare case.
#[cold]
#[inline(never)]
fn unlink_active_task_slow(hdr: NonNull<TaskHdr>, ctx_id: u64) {
  let Some(ptr) = lookup_ctx(ctx_id) else {
    return;
  };
  // SAFETY: the identifier lookup found a live context on this thread.
  let inner = unsafe { ptr.as_ref() };
  // SAFETY: the node is embedded in the pinned task and linked in this list, so
  // removing it only rewires live raw pointers.
  unsafe { inner.active_li.borrow_mut().remove(hdr) };
}

/// Resolves a context identifier registered on this thread.
fn lookup_ctx(ctx_id: u64) -> Option<NonNull<CoreInner>> {
  tls::with_state(|state| {
    state.core_map().try_borrow().ok().and_then(|map| {
      map
        .iter()
        .find(|(id, _)| *id == ctx_id)
        .map(|&(_, ptr)| ptr)
    })
  })
  .flatten()
}

/// Innermost context entered on this thread, if any.
#[inline]
fn current_ctx() -> Option<NonNull<CoreInner>> {
  tls::with_state(|state| state.core_ctx().get()).flatten()
}

/// Clock reading of the entered context.
///
/// # Panics
///
/// Panics when no context is entered, which is a programming error for a timer
/// primitive that needs a wheel.
pub(crate) fn current_ctx_now_ns() -> u64 {
  let Some(ptr) = current_ctx() else {
    panic!("{}", ExecError::NoExecutor);
  };
  // SAFETY: an entered context block stays live until its guard or the context
  // itself drops, and both are excluded while this call runs.
  fresh_now_ns(unsafe { ptr.as_ref() })
}

/// Wheel reading of `inner`, refreshed from the installed clock when a previous
/// turn skipped its clock read.
///
/// A relative deadline and an interval tick both start from this reading, so a
/// reading left behind by an idle or timer-free turn would resolve them into the
/// past. The refresh costs one clock read, and only after such a turn.
fn fresh_now_ns(inner: &CoreInner) -> u64 {
  // The clock is read outside the wheel borrow, so a source that re-enters the
  // context never meets a borrowed wheel.
  let fresh = if inner.time_stale.replace(false) {
    let src = inner.time_src.borrow().clone();
    src.map(|src| src.now_ns())
  } else {
    None
  };
  let mut timer = inner.timer.borrow_mut();
  if let Some(now_ns) = fresh {
    timer.sync_now(now_ns);
  }
  timer.now_ns()
}

/// Resolves and arms the sleep node on the entered context.
///
/// Returns `true` when the node is linked and `false` when the deadline already
/// passed. The phase slot of the owning `Sleep` receives the weak wheel handle
/// once, so the sleep can unlink itself later without reaching the thread-local
/// context map.
///
/// The node slot is empty exactly while the phase is a [`SleepPhase::Spec`], so
/// the first poll materializes it here instead of in the `Sleep` constructor.
pub(crate) fn arm_current_sleep(
  slot: &UnsafeCell<MaybeUninit<TimerNode>>,
  phase: &UnsafeCell<SleepPhase>,
  waker: &Waker,
) -> bool {
  let Some(ptr) = current_ctx() else {
    panic!("{}", ExecError::NoExecutor);
  };
  // SAFETY: an entered context block stays live until its guard or the context
  // itself drops, and both are excluded while this call runs.
  let inner = unsafe { ptr.as_ref() };
  // A relative deadline resolves against this reading, so it is refreshed when
  // the driving turn skipped its clock read.
  let now_ns = fresh_now_ns(inner);
  let node_p = slot.get().cast::<TimerNode>();
  // Resolve the deadline before touching the node: a `Spec` carries it, while
  // an armed phase implies the node was materialized by an earlier poll.
  // SAFETY: only a shared read of the phase slot is taken; the owner thread is
  // the only writer of it.
  let deadline_ns = match unsafe { &*phase.get() } {
    SleepPhase::Spec(spec) => {
      #[cfg(feature = "std")]
      let deadline_ns = spec.resolve_ns(now_ns, inner.clock_anchor.get());
      #[cfg(not(feature = "std"))]
      let deadline_ns = spec.resolve_ns(now_ns);
      deadline_ns
    }
    // A node a previous context unlinked keeps its already resolved absolute
    // deadline, so re-arming on another context resumes the same wait.
    // SAFETY: an armed phase implies a materialized node.
    SleepPhase::Armed(_) => unsafe { (*node_p).deadline_ns() },
    SleepPhase::Idle => return false,
  };
  if deadline_ns <= now_ns {
    // SAFETY: `slot` and `phase` belong to the same wait.
    let node_ptr = unsafe { NonNull::new_unchecked(materialize_if_spec(slot, phase)) };
    // SAFETY: the node is pinned inside its `Sleep` and links into no slot.
    unsafe { node_deadline_ns_set(node_ptr, deadline_ns) };
    // SAFETY: `node` is pinned inside its `Sleep` and links into no slot.
    unsafe { node_mark_fired_immediate(node_ptr) };
    // SAFETY: the sleep owns `phase` on this thread and replaces it once.
    let old_phase = unsafe { ptr::replace(phase.get(), SleepPhase::Idle) };
    // The previous spec holds no resource, but it drops outside any borrow.
    drop(old_phase);
    // SAFETY: `node` is pinned inside its `Sleep` and links into no slot.
    drop(unsafe { node_take_waker(node_ptr) });
    return false;
  }
  // Clone before the node exists, so a panicking clone never leaves an
  // initialized node behind an unresolved phase.
  let cloned_waker = waker.clone();
  // SAFETY: `slot` and `phase` belong to the same wait.
  let node = unsafe { &*materialize_if_spec(slot, phase) };
  let node_ptr = NonNull::from(node);
  // SAFETY: `node` is borrowed from its pinned `Sleep` for the whole call.
  unsafe { node_deadline_ns_set(node_ptr, deadline_ns) };
  // Build the weak handle outside the wheel borrow, so a waker destructor that
  // drops this sleep cannot re-enter a borrowed wheel.
  let handle = SleepWheel {
    wheel: Rc::downgrade(&inner.timer),
  };
  // SAFETY: the sleep owns `phase` on this thread and replaces it once.
  let old_phase = unsafe { ptr::replace(phase.get(), SleepPhase::Armed(handle)) };
  // Drop the previous spec outside any wheel borrow.
  drop(old_phase);
  let (armed, old) = {
    let mut timer = inner.timer.borrow_mut();
    // SAFETY: `node` is pinned inside its `Sleep` and links into no other
    // wheel; `arm` fires it when the deadline is already due.
    unsafe { timer.arm(node_ptr, cloned_waker) }
  };
  // The borrow ended above, so an old waker destructor may re-enter the wheel.
  drop(old);
  armed
}

/// Materializes the node slot of a wait that has not been polled yet.
///
/// # Safety
///
/// `slot` and `phase` must belong to the same [`Sleep`], and a non-`Spec` phase
/// must already have materialized the slot.
unsafe fn materialize_if_spec(
  slot: &UnsafeCell<MaybeUninit<TimerNode>>,
  phase: &UnsafeCell<SleepPhase>,
) -> *mut TimerNode {
  let node = slot.get().cast::<TimerNode>();
  // SAFETY: only a shared read of the phase slot is taken, and the owner thread
  // is the only writer of it.
  if matches!(unsafe { &*phase.get() }, SleepPhase::Spec(_)) {
    // SAFETY: the slot is empty exactly while the phase is a `Spec`, and it is
    // pinned inside the owning `Sleep`.
    unsafe { node.write(TimerNode::new(0)) };
  }
  node
}

/// Registers a reclaim hook on the entered context.
pub(crate) fn register_reclaim_current(hook: Rc<dyn ReclaimHook>) -> Option<ReclaimId> {
  let ptr = current_ctx()?;
  // SAFETY: an entered context block stays live until its guard or the context
  // itself drops.
  let inner = unsafe { ptr.as_ref() };
  let now_ns = fresh_now_ns(inner);
  Some(inner.reclaim.register(hook, now_ns))
}

/// Removes a reclaim hook from the entered context.
pub(crate) fn unregister_reclaim_current(id: ReclaimId) -> bool {
  let Some(ptr) = current_ctx() else {
    return false;
  };
  // SAFETY: an entered context block stays live until its guard or the context
  // itself drops.
  let inner = unsafe { ptr.as_ref() };
  inner.reclaim.unregister(id)
}

/// Scheduler stored in tasks spawned through a [`CoreContext`].
///
/// The handle is `Copy + Send + Sync` because a remote thread only ever calls
/// [`TaskSched::send_remote_ticket`]; the queue itself is reached through the
/// entered context on the owning thread, while the ticket path names the
/// immortal inbox directly. A task therefore pays no reference count for
/// either.
#[derive(Clone, Copy)]
pub(crate) struct CoreSched {
  /// Context that owns the ready queue.
  ///
  /// The owner thread is not stored: a task header already carries it, and the
  /// schedule path compares that field against the calling thread, so every
  /// task cell saves eight bytes. The identifier is truncated to 32 bits, which
  /// keeps the whole scheduler at sixteen bytes and no thread ever creates
  /// anywhere near four billion contexts.
  ctx_id: u32,
  /// Inbox of that context, reached without a registry lookup.
  inbox: &'static WakeInbox,
  /// Generation of the owner that currently holds the inbox.
  epoch: u32,
}

impl TaskSched for CoreSched {
  fn schedule_local(&self, hdr: NonNull<TaskHdr>) {
    // The entered context is the fast path; a wake-up raised while none is
    // entered, or while another context is entered, falls back to the
    // thread-local context map.
    let ctx_id = u64::from(self.ctx_id);
    let target = current_ctx()
      .filter(|&ptr| {
        // SAFETY: every cached pointer addresses a live context block.
        unsafe { ptr.as_ref() }.ctx_id == ctx_id
      })
      .or_else(|| lookup_ctx(ctx_id));
    let Some(ptr) = target else {
      // The owner context is gone; release the queue reference without leaving
      // the task marked as scheduled.
      release_queue_ref(hdr);
      return;
    };
    // SAFETY: the identifier lookup found a live context on this thread.
    let inner = unsafe { ptr.as_ref() };
    if inner.owner_id != owner_of(hdr) || inner.shutting_down.get() {
      release_queue_ref(hdr);
      return;
    }
    let flag = slot_flag_get(hdr);
    let fifo = flag & FLAG_YIELD_FIFO != 0;
    if fifo {
      slot_flag_set(hdr, flag & !FLAG_YIELD_FIFO);
    }
    let gid = sched_group_get(hdr);
    if gid == 0 {
      let mut ready = inner.ready.borrow_mut();
      if inner.non_default_mask.get() != 0 && ready.is_empty() {
        // A group-0 task being polled right now is runnable even though the
        // queue no longer holds it, so the wake-up floor must count it. The
        // probe only matters when an auxiliary group is active, which the mask
        // already rules out on a plain single-group core.
        let self_requeue = inner.running_gid.get() == Some(gid)
          || current_polled_task().is_some_and(|cur| sched_group_get(cur) == gid);
        if !self_requeue {
          inner.sched_group.borrow_mut().normalize_group0_on_wake();
        }
      }
      // SAFETY: the caller transfers exactly one unqueued local reference, and the
      // task belongs to this thread and to this queue.
      unsafe {
        if fifo {
          ready.push_fifo(hdr);
        } else {
          ready.push_lifo(hdr);
        }
      }
    } else {
      // From this point on the table carries virtual time, so the idle reset
      // must keep clearing it.
      inner.multi_group_active.set(true);
      let self_requeue = inner.running_gid.get() == Some(gid)
        || current_polled_task().is_some_and(|cur| sched_group_get(cur) == gid);
      // A group-0 task that is being polled right now is runnable even though
      // the ready queue no longer holds it, so counting it in the wake-up floor
      // prevents a newly woken auxiliary group from being pushed behind an
      // already-running group 0 and stalling for a whole extra slice.
      let group0_active = inner.running_gid.get() == Some(0) || !inner.ready.borrow().is_empty();
      let mut tbl = inner.sched_group.borrow_mut();
      // SAFETY: `gid` is in `1..MAX_SCHED_GROUP` and `hdr` carries one local ref.
      let mask = unsafe { tbl.push_extra(gid, hdr, fifo, group0_active, self_requeue) };
      inner.non_default_mask.set(mask);
    }
  }

  fn send_remote_ticket(&self, ticket: DropTicket) -> Result<(), DropTicket> {
    // The task names its owner inbox directly, so a cross-core ticket never
    // walks the registry or takes a lock to find it. A recycled inbox reports a
    // generation mismatch and hands the ticket back to the caller.
    self.inbox.send_ticket(self.epoch, ticket)
  }

  #[inline]
  fn core_ctx_id(&self) -> u64 {
    u64::from(self.ctx_id)
  }
}

/// Returns the [`SchedGroup`] of the currently executing task, or
/// [`SchedGroup::DEFAULT`] outside a scheduled task.
#[inline]
pub fn sched_group() -> SchedGroup {
  current_polled_task()
    .and_then(|hdr| SchedGroup::from_raw(sched_group_get(hdr)))
    .unwrap_or(SchedGroup::DEFAULT)
}

/// Spawns `fut` in `group` on the context entered on this thread.
///
/// Returns [`ExecError::NoExecutor`] when no context is entered.
pub fn try_spawn_local_in<F: Future + 'static>(
  group: SchedGroup,
  fut: F,
) -> Result<JoinHandle<F::Output>, ExecError> {
  match current_ctx() {
    Some(inner) => Ok(spawn_entered_in(inner, group, fut)),
    None => Err(ExecError::NoExecutor),
  }
}

/// Spawns `fut` in `group` on the context entered on this thread.
///
/// # Panics
///
/// Panics when no context is entered.
#[track_caller]
pub fn spawn_local_in<F: Future + 'static>(group: SchedGroup, fut: F) -> JoinHandle<F::Output> {
  match try_spawn_local_in(group, fut) {
    Ok(join) => join,
    Err(err) => panic!("{err}"),
  }
}

/// Sets the fair share of `group` on the context entered on this thread.
pub fn try_set_group_share(group: SchedGroup, share: u32) -> Result<(), ExecError> {
  let Some(ptr) = current_ctx() else {
    return Err(ExecError::NoExecutor);
  };
  // SAFETY: an entered context block stays live for the call duration.
  let inner = unsafe { ptr.as_ref() };
  if group != SchedGroup::DEFAULT {
    inner.multi_group_active.set(true);
  }
  inner.sched_group.borrow_mut().set_share(group, share);
  Ok(())
}

/// Sets the fair share of `group` on the context entered on this thread.
///
/// # Panics
///
/// Panics when no context is entered.
#[track_caller]
pub fn set_group_share(group: SchedGroup, share: u32) {
  if let Err(err) = try_set_group_share(group, share) {
    panic!("{err}");
  }
}

/// Reads the fair share of `group` on the context entered on this thread.
pub fn try_group_share(group: SchedGroup) -> Result<u32, ExecError> {
  let Some(ptr) = current_ctx() else {
    return Err(ExecError::NoExecutor);
  };
  // SAFETY: an entered context block stays live for the call duration.
  let inner = unsafe { ptr.as_ref() };
  Ok(inner.sched_group.borrow().share(group))
}

/// Reads the fair share of `group` on the context entered on this thread.
///
/// # Panics
///
/// Panics when no context is entered.
#[track_caller]
pub fn group_share(group: SchedGroup) -> u32 {
  match try_group_share(group) {
    Ok(share) => share,
    Err(err) => panic!("{err}"),
  }
}

/// Spawns `fut` on the context entered on this thread, inheriting the current
/// task's scheduling group or [`SchedGroup::DEFAULT`] on the root future.
///
/// Returns [`ExecError::NoExecutor`] instead of panicking when no context is
/// entered, so a library can fall back to its own driver.
pub fn try_spawn_local<F: Future + 'static>(fut: F) -> Result<JoinHandle<F::Output>, ExecError> {
  // One thread-local pass resolves both the entered context and the group the
  // calling task inherits, which is the whole spawn path except the allocation.
  let found = tls::with_state(|state| {
    state.core_ctx().get().map(|ptr| {
      let group = state
        .cur_task()
        .get()
        .and_then(|hdr| SchedGroup::from_raw(sched_group_get(hdr)))
        .unwrap_or(SchedGroup::DEFAULT);
      (ptr, group)
    })
  })
  .flatten();
  let Some((ptr, group)) = found else {
    return Err(ExecError::NoExecutor);
  };
  Ok(spawn_entered_in(ptr, group, fut))
}

/// Spawns `fut` on the context entered on this thread.
///
/// # Panics
///
/// Panics when no context is entered, which is a programming error on the same
/// level as waking with a foreign waker. Use [`try_spawn_local`] to handle the
/// missing executor.
#[track_caller]
pub fn spawn_local<F: Future + 'static>(fut: F) -> JoinHandle<F::Output> {
  match try_spawn_local(fut) {
    Ok(join) => join,
    Err(err) => panic!("{err}"),
  }
}

/// Offloads `f` to the blocking pool of the context entered on this thread.
///
/// Returns [`ExecError::NoExecutor`] when no context is entered and
/// [`ExecError::Closed`] when that context began shutting down, so a library can
/// fall back instead of panicking.
#[cfg(feature = "std")]
pub(crate) fn spawn_blocking_current<F, R>(f: F) -> Result<BlockingHandle<R>, ExecError>
where
  F: FnOnce() -> R + Send + 'static,
  R: Send + 'static,
{
  let Some(ptr) = current_ctx() else {
    return Err(ExecError::NoExecutor);
  };
  // SAFETY: an entered context block stays live until its guard or the context
  // itself drops, and both are excluded while this call runs.
  let inner = unsafe { ptr.as_ref() };
  if inner.shutting_down.get() {
    return Err(ExecError::Closed);
  }
  Ok(inner.spawn_blocking(f))
}

/// Yields the current task back to its core while routing its re-queue to the
/// FIFO end, so siblings get a turn before it runs again.
#[inline]
#[must_use = "a yield future does nothing unless awaited"]
pub fn yield_now() -> YieldNow {
  YieldNow {
    yielded: false,
    _marker: PhantomData,
  }
}

/// Future returned by [`yield_now`].
///
/// The future is `!Send`: it only marks a task header on the thread that polls
/// it. It reports `Pending` exactly once, so the task is re-polled after the
/// scheduler ran its siblings. When no task owns the polling waker, it reports
/// `Ready` immediately and touches no state.
#[derive(Debug)]
pub struct YieldNow {
  /// Set after the first poll, which is the one that yields.
  yielded: bool,
  /// Keeps the future `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

impl Unpin for YieldNow {}

impl Future for YieldNow {
  type Output = ();

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    let this = self.get_mut();
    if this.yielded {
      return Poll::Ready(());
    }
    this.yielded = true;
    let Some(hdr) = local_waker_hdr(cx.waker()).or_else(current_polled_task) else {
      if is_root_waker(cx.waker()) {
        cx.waker().wake_by_ref();
        return Poll::Pending;
      }
      // Polled outside any task, for example with `Waker::noop`.
      return Poll::Ready(());
    };
    // The flag survives the poll on purpose: the task is re-queued by the
    // scheduler after this method returned `Pending`, and that re-queue is the
    // moment the FIFO end must be chosen.
    slot_flag_set(hdr, slot_flag_get(hdr) | FLAG_YIELD_FIFO);
    cx.waker().wake_by_ref();
    Poll::Pending
  }
}

#[cfg(test)]
#[path = "../tests/unit/queue.rs"]
mod test;
