//! Task control block, biased reference counters and owner-confined handles.
//!
//! A task is one heap allocation holding a fixed 56-byte [`TaskHdr`] followed by
//! the scheduler, the future stage and the join awaiter. The header carries two
//! counters: `local_ref` is a plain `Cell<u32>` touched only by the
//! owning core, and `remote_ref` is a cross-core counter used only by
//! references that crossed a core boundary. The hot path therefore never issues
//! an atomic instruction while a waker captured by another thread still keeps
//! the allocation sound.

use alloc::boxed::Box;
use core::{
  any::TypeId,
  cell::{Cell, UnsafeCell},
  future::{Future, Ready},
  mem::{self, align_of, offset_of, size_of},
  pin::Pin,
  ptr::{self, NonNull},
  task::{Context, Poll, RawWaker, Waker},
};

use hio_slab::{LinkNode, LinkTarget};
use hio_trait::{DropTicket, assert_align, assert_size};

use crate::{
  error::ExecError,
  portable::{abort_on_overflow, guard_unwind},
  queue::unlink_active_task,
  slab::TaskSlab,
  tls,
  waker::{LOCAL_VTABLE, WakerRef, local_waker_hdr},
};

/// Task is being polled right now.
pub(crate) const STATE_RUNNING: u8 = 1 << 0;
/// A queue entry already owns one local reference.
pub(crate) const STATE_SCHEDULED: u8 = 1 << 1;
/// The stage holds its final value or nothing at all.
pub(crate) const STATE_COMPLETED: u8 = 1 << 2;
/// Cancellation was requested before the task finished.
pub(crate) const STATE_CANCELLED: u8 = 1 << 3;
/// A join reference still exists, so the output must be retained.
pub(crate) const STATE_JOIN_ALIVE: u8 = 1 << 4;
/// The stage currently holds a live future or output.
pub(crate) const STATE_STAGE_ALIVE: u8 = 1 << 5;
/// The embedded node is linked into the owner core's active task table.
pub(crate) const STATE_ACTIVE_LINKED: u8 = 1 << 6;
/// The owner released every local reference and left cleanup to remote refs.
pub(crate) const STATE_REMOTE_CLEANUP: u8 = 1 << 7;

/// No slot flag is set.
const FLAG_NONE: u8 = 0;
/// The mixed queue overflowed its inline capacity.
pub(crate) const FLAG_OVERFLOW: u8 = 1 << 0;
/// The task yielded and must be re-queued at the FIFO end.
pub(crate) const FLAG_YIELD_FIFO: u8 = 1 << 1;
/// The stage payload of the task is being dropped in place right now.
///
/// The bit lives in the header hint byte instead of a separate `Cell<bool>`,
/// which keeps the task cell eight bytes smaller without another field.
pub(crate) const FLAG_STAGE_BUSY: u8 = 1 << 2;

/// Forwards a destructor ticket to a scheduler, returning it when refused.
type SendRemoteTicket = unsafe fn(NonNull<TaskHdr>, DropTicket) -> Result<(), DropTicket>;

/// Bit set once the owner core can no longer touch the task.
///
/// The bit is monotonic: the owner sets it exactly once, when its last local
/// reference goes away, and no path ever clears it.
pub(crate) const REMOTE_LOCAL_DEAD: u32 = 1 << 31;
/// Bits of the header remote counter that count live remote references.
const REMOTE_CNT_MASK: u32 = !REMOTE_LOCAL_DEAD;
/// Highest remote reference count this design admits.
const REMOTE_CNT_MAX: u32 = (1 << 30) - 1;
/// Highest local reference count this design admits.
const LOCAL_REF_MAX: u32 = (1 << 30) - 1;

/// Cross-core identifier and reference count, confined to one cold module.
///
/// The module is the only place in the crate that spells an atomic type, so the
/// hot task code never sees an `Atomic*` name and the single allowed exception
/// stays visible next to the operation it enables.
mod cold_remote {
  use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

  /// Source of the next owner identifier, advanced once per observed OS thread.
  #[expect(
    clippy::disallowed_types,
    reason = "one cold counter shared by every OS thread"
  )]
  static NEXT_OWNER_ID: AtomicU64 = AtomicU64::new(1);

  /// Allocates the owner identifier of a newly observed OS thread.
  ///
  /// The call runs once per OS thread, so it stays out of line and out of the
  /// spawn path that its caller otherwise inlines into.
  #[cold]
  #[inline(never)]
  pub(crate) fn alloc_owner_id() -> u64 {
    NEXT_OWNER_ID.fetch_add(1, Ordering::Relaxed)
  }

  /// Remote reference counter of one task.
  ///
  /// The newtype keeps the single cross-core counter out of every hot signature
  /// while preserving the header layout of a plain `u32`.
  #[repr(transparent)]
  pub(crate) struct RemoteWord(
    #[expect(
      clippy::disallowed_types,
      reason = "the only counter that crosses a core boundary"
    )]
    AtomicU32,
  );

  impl RemoteWord {
    /// Builds a counter holding `val`.
    #[expect(
      clippy::disallowed_types,
      reason = "the only counter that crosses a core boundary"
    )]
    pub(crate) const fn new(val: u32) -> Self {
      Self(AtomicU32::new(val))
    }

    /// Acquire-loads the whole counter word.
    pub(crate) fn load_acquire(&self) -> u32 {
      self.0.load(Ordering::Acquire)
    }

    /// Adds one reference without ordering constraints.
    pub(crate) fn inc_relaxed(&self) -> u32 {
      self.0.fetch_add(1, Ordering::Relaxed)
    }

    /// Removes one reference, publishing it before the release.
    pub(crate) fn dec_acqrel(&self) -> u32 {
      self.0.fetch_sub(1, Ordering::AcqRel)
    }

    /// Sets `flag` and publishes it before the release.
    pub(crate) fn flag_acqrel(&self, flag: u32) -> u32 {
      self.0.fetch_or(flag, Ordering::AcqRel)
    }
  }
}

/// Allocates the owner identifier of a newly observed OS thread.
///
/// Runs once per core thread, so later lookups read the plain `Cell` kept by the
/// thread-local state and issue no atomic instruction.
#[inline]
pub(crate) fn next_owner_id() -> u64 {
  cold_remote::alloc_owner_id()
}

/// Identifier of the calling OS thread, unique for the life of the process.
///
/// The value is resolved once per thread, so later calls read a thread-local
/// plain `u64` and issue no atomic instruction.
#[inline]
pub fn current_owner_id() -> u64 {
  tls::current_owner_id()
}

/// Identifier of the calling OS thread, or `None` once its locals are gone.
///
/// A root waker may fire from a thread-exit destructor, when the thread-local
/// owner identifier is already destroyed; the fallible form keeps that path
/// from panicking.
#[inline]
pub(crate) fn try_current_owner_id() -> Option<u64> {
  tls::try_current_owner_id()
}

/// Task currently polled on this thread, if any.
#[inline]
pub(crate) fn current_polled_task() -> Option<NonNull<TaskHdr>> {
  tls::current_polled_task()
}

/// Restores the previously polled task when a poll returns or unwinds.
struct CurTaskGuard {
  /// Task that was marked as current before this poll.
  prev: Option<NonNull<TaskHdr>>,
}

impl CurTaskGuard {
  /// Marks `hdr` as the task currently polled on this thread.
  fn new(hdr: NonNull<TaskHdr>) -> Self {
    let prev = tls::with_state(|state| state.cur_task().replace(Some(hdr))).flatten();
    Self { prev }
  }
}

impl Drop for CurTaskGuard {
  fn drop(&mut self) {
    let prev = self.prev;
    let _ = tls::with_state(|state| state.cur_task().set(prev));
  }
}

/// Fixed 56-byte control block placed at offset zero of every task cell.
///
/// Every mutating field sits behind a `Cell` or an atomic, so the owner reads
/// and writes its fields through raw projections without ever forming a
/// `&TaskHdr` that would alias a concurrent remote update.
#[repr(C)]
pub struct TaskHdr {
  /// Type-erased operations of the concrete future and scheduler.
  pub(crate) vtable: &'static TaskVtable,
  /// Owner thread of the task; every local access compares against it.
  pub(crate) owner_id: u64,
  /// Overflow chain of the owner core's mixed queue.
  pub(crate) queue_next: Cell<Option<NonNull<TaskHdr>>>,
  /// Intrusive node linking the task into the owner core's active table.
  pub active_node: LinkNode,
  /// Owner-thread reference count; every hot clone and drop touches only this.
  pub(crate) local_ref: Cell<u32>,
  /// Remote reference count in `REMOTE_CNT_MASK` plus the death bias bit.
  remote_ref: cold_remote::RemoteWord,
  /// State bits such as `STATE_RUNNING` and `STATE_COMPLETED`.
  pub(crate) state: Cell<u8>,
  /// Slots for queue and scheduler hints such as `FLAG_OVERFLOW`.
  pub(crate) slot_flag: Cell<u8>,
  /// Zero-based scheduling group (`0..MAX_SCHED_GROUP`).
  pub(crate) sched_group: Cell<u8>,
  _pad: [u8; 5],
}

assert_size!(TaskHdr, 56);
assert_align!(TaskHdr, 8);

// SAFETY: `active_node` is a `LinkNode` field fixed at the offset reported by
// `offset_of!` for the whole life of the value, and a boxed task never moves.
unsafe impl LinkTarget for TaskHdr {
  const NODE_OFFSET: usize = offset_of!(TaskHdr, active_node);
}

impl TaskHdr {
  /// Builds a header whose stage is live and whose local count is `local_ref`.
  fn new(vtable: &'static TaskVtable, owner_id: u64, local_ref: u32, join_alive: bool) -> Self {
    let mut state = STATE_STAGE_ALIVE;
    if join_alive {
      state |= STATE_JOIN_ALIVE;
    }
    Self {
      vtable,
      owner_id,
      queue_next: Cell::new(None),
      active_node: LinkNode::new(),
      local_ref: Cell::new(local_ref),
      remote_ref: cold_remote::RemoteWord::new(0),
      state: Cell::new(state),
      slot_flag: Cell::new(FLAG_NONE),
      sched_group: Cell::new(0),
      _pad: [0; 5],
    }
  }
}

/// Scheduler owned by the task and driven from the owner core.
///
/// `schedule_local` is only ever called on the owner thread, while
/// `send_remote_ticket` may run on any thread and must therefore be safe to
/// share. The ticket returned by `send_remote_ticket` must reach the very
/// thread that allocated the task: it runs `local_dec` and `schedule_local` in
/// that thread's context, so forwarding it to another core would touch a
/// `Cell` from two threads and break the non-atomic reference count.
pub trait TaskSched: Clone + Send + Sync + 'static {
  /// Pushes a task that already owns one queue reference onto the ready queue.
  fn schedule_local(&self, hdr: NonNull<TaskHdr>);

  /// Returns a destructor ticket to the owner core.
  ///
  /// On failure the ticket comes back so the caller can free immediately or keep
  /// it for a later attempt.
  fn send_remote_ticket(&self, ticket: DropTicket) -> Result<(), DropTicket>;

  /// Identifier of the core context that owns this scheduler.
  ///
  /// The default `0` marks a scheduler that is not attached to a
  /// [`crate::CoreContext`], so a task spawned through it is never linked into
  /// an active task list.
  #[inline]
  fn core_ctx_id(&self) -> u64 {
    0
  }
}

/// Type-erased operations of one concrete `TaskCell<F, S>`.
///
/// The table lives in static memory, so the header only stores a reference and
/// keeps its pinned 56-byte layout.
pub(crate) struct TaskVtable {
  /// Polls the future once, consuming the queue reference that scheduled it.
  pub(crate) poll: unsafe fn(NonNull<TaskHdr>),
  /// Requests cancellation of a not yet completed task.
  pub(crate) cancel: unsafe fn(NonNull<TaskHdr>),
  /// Drops every owner-thread value and frees when no remote reference is left.
  pub(crate) release_local_last: unsafe fn(NonNull<TaskHdr>),
  /// Drops the scheduler and frees the allocation.
  pub(crate) dealloc: unsafe fn(NonNull<TaskHdr>),
  /// Forwards a scheduled task to the stored scheduler.
  pub(crate) schedule_local: unsafe fn(NonNull<TaskHdr>),
  /// Forwards a destructor ticket to the stored scheduler.
  pub(crate) send_remote_ticket: SendRemoteTicket,
  /// Stores or refreshes the join awaiter.
  pub(crate) set_awaiter: unsafe fn(NonNull<TaskHdr>, &Waker),
  /// Moves the finished output into a caller-provided slot.
  pub(crate) take_output: unsafe fn(NonNull<TaskHdr>, *mut ()),
  /// Drops the finished output retained for a join handle.
  pub(crate) consume_stage: unsafe fn(NonNull<TaskHdr>),
  /// Completes a task without ever re-queueing it, used during core shutdown.
  pub(crate) cancel_immediate: unsafe fn(NonNull<TaskHdr>),
  /// Reads the core context identifier of the stored scheduler.
  pub(crate) core_ctx_id: unsafe fn(NonNull<TaskHdr>) -> u64,
  /// Concrete output type of the task, used to reject a mismatched join poll.
  pub(crate) out_type: TypeId,
}

/// Either the live future or the value it produced.
pub(crate) enum TaskStage<F: Future> {
  /// The future is still being polled.
  Running(F),
  /// The future finished, with its output or the panic that stopped it.
  Finished(Result<F::Output, ExecError>),
  /// Nothing is stored; the slot is safe to overwrite.
  Consumed,
}

/// One task allocation: header, scheduler, stage and join awaiter.
///
/// The header is the first field of a `#[repr(C)]` cell, so a `NonNull<TaskHdr>`
/// produced from `Box::into_raw` addresses the whole allocation.
#[repr(C)]
pub(crate) struct TaskCell<F: Future + 'static, S> {
  hdr: TaskHdr,
  sched: S,
  stage: UnsafeCell<TaskStage<F>>,
  awaiter: UnsafeCell<Option<Waker>>,
}

const _: () = assert!(offset_of!(TaskCell<Ready<()>, ()>, hdr) == 0);

/// Reads the vtable reference stored in `hdr`.
#[inline]
pub(crate) fn vtable_of(hdr: NonNull<TaskHdr>) -> &'static TaskVtable {
  // SAFETY: `hdr` addresses a live header and `vtable` is immutable, so this
  // place read copies the static reference without forming `&TaskHdr`.
  unsafe { (*hdr.as_ptr()).vtable }
}

/// Reads the owner identifier stored in `hdr`.
#[inline]
pub(crate) fn owner_of(hdr: NonNull<TaskHdr>) -> u64 {
  // SAFETY: `hdr` addresses a live header and `owner_id` is immutable.
  unsafe { (*hdr.as_ptr()).owner_id }
}

/// Whether the calling thread owns `hdr` (returns `false` during TLS teardown).
#[inline]
pub(crate) fn is_owner(hdr: NonNull<TaskHdr>) -> bool {
  try_current_owner_id() == Some(owner_of(hdr))
}

/// Reads the state byte of `hdr`.
#[inline]
pub(crate) fn state_get(hdr: NonNull<TaskHdr>) -> u8 {
  // SAFETY: `hdr` is live and `state` is a `Cell`, so the field place is
  // independent of every other header field.
  unsafe { (*hdr.as_ptr()).state.get() }
}

/// Writes the state byte of `hdr`.
#[inline]
fn state_set(hdr: NonNull<TaskHdr>, state: u8) {
  // SAFETY: `hdr` is live and only the owner thread writes `state`.
  unsafe { (*hdr.as_ptr()).state.set(state) };
}

/// Sets every bit of `mask` in the state byte of `hdr`.
#[inline]
pub(crate) fn state_or(hdr: NonNull<TaskHdr>, mask: u8) {
  state_set(hdr, state_get(hdr) | mask);
}

/// Clears every state bit outside `mask`.
#[inline]
pub(crate) fn state_and(hdr: NonNull<TaskHdr>, mask: u8) {
  state_set(hdr, state_get(hdr) & mask);
}

/// Reads the overflow-chain link of `hdr`.
#[inline]
pub(crate) fn queue_next_get(hdr: NonNull<TaskHdr>) -> Option<NonNull<TaskHdr>> {
  // SAFETY: `hdr` is live and `queue_next` is a `Cell`.
  unsafe { (*hdr.as_ptr()).queue_next.get() }
}

/// Writes the overflow-chain link of `hdr`.
#[inline]
pub(crate) fn queue_next_set(hdr: NonNull<TaskHdr>, next: Option<NonNull<TaskHdr>>) {
  // SAFETY: `hdr` is live and only the owner thread writes `queue_next`.
  unsafe { (*hdr.as_ptr()).queue_next.set(next) };
}

/// Reads the queue hint byte of `hdr`.
#[inline]
pub(crate) fn slot_flag_get(hdr: NonNull<TaskHdr>) -> u8 {
  // SAFETY: `hdr` is live and `slot_flag` is a `Cell`.
  unsafe { (*hdr.as_ptr()).slot_flag.get() }
}

/// Writes the queue hint byte of `hdr`.
#[inline]
pub(crate) fn slot_flag_set(hdr: NonNull<TaskHdr>, flag: u8) {
  // SAFETY: `hdr` is live and only the owner thread writes `slot_flag`.
  unsafe { (*hdr.as_ptr()).slot_flag.set(flag) };
}

/// Reads the zero-based scheduling group stored in `hdr`.
#[inline]
pub(crate) fn sched_group_get(hdr: NonNull<TaskHdr>) -> u8 {
  // SAFETY: `hdr` is live and `sched_group` is a `Cell`.
  unsafe { (*hdr.as_ptr()).sched_group.get() }
}

/// Writes the zero-based scheduling group stored in `hdr`.
#[inline]
pub(crate) fn sched_group_set(hdr: NonNull<TaskHdr>, group: u8) {
  // SAFETY: `hdr` is live and only the owner thread writes `sched_group`.
  unsafe { (*hdr.as_ptr()).sched_group.set(group) };
}

/// Clears the FIFO yield hint of `hdr`, leaving every other slot flag intact.
#[inline]
fn clear_yield_fifo(hdr: NonNull<TaskHdr>) {
  slot_flag_set(hdr, slot_flag_get(hdr) & !FLAG_YIELD_FIFO);
}

/// Reads the local reference count of `hdr`.
#[inline]
fn local_ref_get(hdr: NonNull<TaskHdr>) -> u32 {
  // SAFETY: `hdr` is live and `local_ref` is a `Cell`.
  unsafe { (*hdr.as_ptr()).local_ref.get() }
}

/// Writes the local reference count of `hdr`.
#[inline]
fn local_ref_set(hdr: NonNull<TaskHdr>, val: u32) {
  // SAFETY: `hdr` is live and only the owner thread writes `local_ref`.
  unsafe { (*hdr.as_ptr()).local_ref.set(val) };
}

/// Raw pointer to the remote word of `hdr`.
#[inline]
fn remote_atom(hdr: NonNull<TaskHdr>) -> *const cold_remote::RemoteWord {
  // SAFETY: `hdr` is live; the projection only forms a raw pointer.
  unsafe { &raw const (*hdr.as_ptr()).remote_ref }
}

/// Acquire-loads the remote counter.
#[inline]
fn remote_load(hdr: NonNull<TaskHdr>) -> u32 {
  // SAFETY: `remote_atom` points at the live counter of `hdr`.
  unsafe { (*remote_atom(hdr)).load_acquire() }
}

/// Whether the owner is still allowed to schedule the task.
#[inline]
pub(crate) fn remote_alive(hdr: NonNull<TaskHdr>) -> bool {
  remote_load(hdr) & REMOTE_LOCAL_DEAD == 0
}

/// Adds one remote reference and returns the previous counter word.
#[inline]
pub(crate) fn remote_inc(hdr: NonNull<TaskHdr>) -> u32 {
  // SAFETY: `remote_atom` points at the live counter of `hdr`.
  let prev = unsafe { (*remote_atom(hdr)).inc_relaxed() };
  if prev & REMOTE_CNT_MASK == REMOTE_CNT_MAX {
    abort_on_overflow();
  }
  prev
}

/// Removes one remote reference and returns the previous counter word.
#[inline]
pub(crate) fn remote_sub(hdr: NonNull<TaskHdr>) -> u32 {
  // SAFETY: `remote_atom` points at the live counter of `hdr`.
  unsafe { (*remote_atom(hdr)).dec_acqrel() }
}

/// Sets the death flag in the remote counter and returns the previous word.
#[inline]
fn remote_set_dead(hdr: NonNull<TaskHdr>) -> u32 {
  // SAFETY: `remote_atom` points at the live counter of `hdr`.
  unsafe { (*remote_atom(hdr)).flag_acqrel(REMOTE_LOCAL_DEAD) }
}

/// Adds one owner-thread reference.
///
/// The call touches only the thread-local `Cell<u32>` and never an atomic.
#[inline]
pub(crate) fn local_inc(hdr: NonNull<TaskHdr>) {
  let cur = local_ref_get(hdr);
  if cur == LOCAL_REF_MAX {
    abort_on_overflow();
  }
  local_ref_set(hdr, cur + 1);
}

/// Releases one owner-thread reference.
///
/// The last reference hands control to the concrete
/// `TaskVtable::release_local_last`, which is the only place that may touch a
/// cold atomic helper.
#[inline]
pub(crate) fn local_dec(hdr: NonNull<TaskHdr>) {
  let cur = local_ref_get(hdr);
  debug_assert!(cur > 0, "local reference count underflow");
  let next = cur - 1;
  local_ref_set(hdr, next);
  if next == 0 {
    let vtable = vtable_of(hdr);
    // SAFETY: this call owns the final local reference, so the header and the
    // concrete cell are still live for the whole release.
    unsafe { (vtable.release_local_last)(hdr) };
  }
}

/// Schedules `hdr` from the owner thread without consuming a caller reference.
///
/// A reference is added to fund the queue entry only when the task is neither
/// scheduled, running, nor completed.
pub(crate) fn schedule_from_owner(hdr: NonNull<TaskHdr>) {
  let state = state_get(hdr);
  // A remote waker may return to the owner thread after `release_local_last`
  // consumed the stage, so the cleanup bit forbids any new queue entry.
  if state & (STATE_COMPLETED | STATE_SCHEDULED | STATE_REMOTE_CLEANUP) != 0 {
    return;
  }
  state_set(hdr, state | STATE_SCHEDULED);
  if state & STATE_RUNNING != 0 {
    return;
  }
  local_inc(hdr);
  let vtable = vtable_of(hdr);
  // SAFETY: the owner thread just added the reference the queue entry owns.
  unsafe { (vtable.schedule_local)(hdr) };
}

/// Schedules `hdr` from the owner thread, consuming one caller reference.
///
/// When the task can be queued, the caller reference becomes the queue
/// reference, so the whole call is a single counter write and no atomic.
pub(crate) fn wake_consume_local_on_owner(hdr: NonNull<TaskHdr>) {
  let state = state_get(hdr);
  if state & (STATE_COMPLETED | STATE_SCHEDULED | STATE_REMOTE_CLEANUP) != 0 {
    local_dec(hdr);
    return;
  }
  state_set(hdr, state | STATE_SCHEDULED);
  if state & STATE_RUNNING != 0 {
    local_dec(hdr);
    return;
  }
  let vtable = vtable_of(hdr);
  // SAFETY: the consumed caller reference now funds the queue entry.
  unsafe { (vtable.schedule_local)(hdr) };
}

/// Returns the concrete cell pointer that owns `hdr`.
#[inline]
fn cell_ptr<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) -> *mut TaskCell<F, S> {
  hdr.as_ptr().cast::<TaskCell<F, S>>()
}

/// Raw pointer to the stage of `hdr`.
#[inline]
fn stage_ptr<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) -> *mut TaskStage<F> {
  // SAFETY: the caller guarantees `hdr` addresses a live `TaskCell<F, S>`, and
  // the projection only forms a raw pointer.
  unsafe { UnsafeCell::raw_get(&raw mut (*cell_ptr::<F, S>(hdr)).stage) }
}

/// Whether the stage payload of `hdr` is being dropped in place right now.
#[inline]
fn stage_busy(hdr: NonNull<TaskHdr>) -> bool {
  slot_flag_get(hdr) & FLAG_STAGE_BUSY != 0
}

/// Sets or clears the stage-busy hint of `hdr`.
#[inline]
fn stage_busy_set(hdr: NonNull<TaskHdr>, busy: bool) {
  let flag = slot_flag_get(hdr);
  slot_flag_set(
    hdr,
    if busy {
      flag | FLAG_STAGE_BUSY
    } else {
      flag & !FLAG_STAGE_BUSY
    },
  );
}

/// Raw pointer to the join awaiter of `hdr`.
#[inline]
fn awaiter_ptr<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) -> *mut Option<Waker> {
  // SAFETY: the caller guarantees a live `TaskCell<F, S>`, and the projection
  // only forms a raw pointer.
  unsafe { UnsafeCell::raw_get(&raw mut (*cell_ptr::<F, S>(hdr)).awaiter) }
}

/// Pointer to the scheduler stored beside `hdr`.
#[inline]
fn sched_ptr<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) -> *const S {
  // SAFETY: the caller guarantees a live `TaskCell<F, S>`, and the projection
  // only forms a raw pointer.
  unsafe { &raw const (*cell_ptr::<F, S>(hdr)).sched }
}

/// Overwrites the stage with `Consumed` after dropping what it held in place.
///
/// The payload is dropped where it is pinned: moving a polled future into a
/// temporary would invalidate every address it recorded while polled, such as a
/// timer node linked into a wheel. The busy flag hides the stage during the
/// drop, so a re-entrant poll or release observes the same empty slot a previous
/// replace produced. A destructor panic is contained so the reference release
/// still completes.
fn consume_stage<F, S>(hdr: NonNull<TaskHdr>)
where
  F: Future + 'static,
{
  // A task whose future and output need no destructor cannot re-enter the task
  // from a drop, so the stage is overwritten in place without the busy dance.
  if !mem::needs_drop::<F>() && !mem::needs_drop::<F::Output>() {
    let stage = stage_ptr::<F, S>(hdr);
    // SAFETY: nothing in the stage needs dropping, and no destructor exists that
    // could observe it half written.
    unsafe { stage.write(TaskStage::Consumed) };
    return;
  }
  if stage_busy(hdr) {
    return;
  }
  stage_busy_set(hdr, true);
  let stage = stage_ptr::<F, S>(hdr);
  // SAFETY: the owner thread exclusively owns the live stage; every payload is
  // dropped in place and the slot is overwritten with `Consumed` before the
  // flag clears, so a re-entrant access never observes a dropped value.
  unsafe {
    match &mut *stage {
      TaskStage::Running(fut) => {
        let payload: *mut F = &raw mut *fut;
        let _ = guard_unwind(|| ptr::drop_in_place(payload));
      }
      TaskStage::Finished(res) => {
        let payload: *mut Result<F::Output, ExecError> = &raw mut *res;
        let _ = guard_unwind(|| ptr::drop_in_place(payload));
      }
      TaskStage::Consumed => {}
    }
    stage.write(TaskStage::Consumed);
  }
  stage_busy_set(hdr, false);
}

/// Drops the stored join awaiter after waking it.
///
/// A same-core task that is already queued or finished needs no second wake, so
/// the common case of many tasks completing under one awaiter only pays for the
/// phase test instead of an indirect vtable call. A running awaiter is marked
/// scheduled directly, which is exactly what the generic wake would do before
/// returning.
///
/// The awaiter is queued at the FIFO tail, not in the LIFO slot: the task that
/// just finished usually has siblings that finish within the same round, and
/// running the awaiter immediately would only block it again on the next join.
fn wake_awaiter<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) {
  let awaiter = awaiter_ptr::<F, S>(hdr);
  // SAFETY: the owner thread exclusively owns the awaiter slot.
  let waker = unsafe { ptr::replace(awaiter, None) };
  let Some(waker) = waker else {
    return;
  };
  if let Some(target) = local_waker_hdr(&waker) {
    let state = state_get(target);
    if state & (STATE_SCHEDULED | STATE_COMPLETED) != 0 {
      // A queue entry (or the final state) already covers this task, so the
      // owned reference is released without touching the scheduler.
      mem::forget(waker);
      let _ = guard_unwind(|| local_dec(target));
      return;
    }
    if state & STATE_RUNNING != 0 {
      // The poll already in flight re-queues the task, so only the pending bit
      // has to be recorded.
      state_set(target, state | STATE_SCHEDULED);
      mem::forget(waker);
      let _ = guard_unwind(|| local_dec(target));
      return;
    }
    // Hand the waker's local reference to the ready queue as its queue entry.
    let flag = slot_flag_get(target);
    slot_flag_set(target, flag | FLAG_YIELD_FIFO);
    mem::forget(waker);
    let _ = guard_unwind(|| wake_consume_local_on_owner(target));
    return;
  }
  let _ = guard_unwind(|| waker.wake());
}

/// Polls the future once with a borrowed waker.
fn poll_future<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) -> Poll<Option<F::Output>> {
  let stage = stage_ptr::<F, S>(hdr);
  // SAFETY: the owner thread set `STATE_RUNNING`, so it exclusively borrows the
  // stage for the duration of the poll.
  let fut = unsafe {
    match &mut *stage {
      TaskStage::Running(fut) => fut,
      _ => return Poll::Ready(None),
    }
  };
  let waker = WakerRef::new(hdr);
  let mut cx = Context::from_waker(&waker);
  // SAFETY: the future was pinned inside the cell before its first poll and no
  // path moves it out while it is still running.
  unsafe { Pin::new_unchecked(fut) }.poll(&mut cx).map(Some)
}

/// Removes `hdr` from the active task list of its owner core.
///
/// The call is a cheap no-op for a task that was never linked, which is every
/// task driven by a scheduler outside [`crate::CoreContext`].
#[inline]
fn unlink_from_owner(hdr: NonNull<TaskHdr>) {
  if state_get(hdr) & STATE_ACTIVE_LINKED == 0 {
    return;
  }
  unlink_active_task(hdr, || {
    let vtable = vtable_of(hdr);
    // SAFETY: `hdr` addresses a live cell whose scheduler answers with its own
    // context identifier.
    unsafe { (vtable.core_ctx_id)(hdr) }
  });
}

/// Completes `hdr` after a ready output arrived.
fn complete_ready<F: Future + 'static, S>(hdr: NonNull<TaskHdr>, val: F::Output) {
  unlink_from_owner(hdr);
  clear_yield_fifo(hdr);
  // Drop the running future where it was pinned before deciding whether the
  // output keeps an owner: `F::drop` may itself drop or cancel the join handle
  // of this very task, which clears `STATE_JOIN_ALIVE` or sets `STATE_CANCELLED`.
  consume_stage::<F, S>(hdr);
  let state = state_get(hdr);
  if state & STATE_JOIN_ALIVE != 0 && state & STATE_CANCELLED == 0 {
    let stage = stage_ptr::<F, S>(hdr);
    // SAFETY: the stage is `Consumed`, so writing the output keeps one value.
    unsafe { stage.write(TaskStage::Finished(Ok(val))) };
    state_set(
      hdr,
      (state & !(STATE_RUNNING | STATE_SCHEDULED)) | STATE_COMPLETED,
    );
  } else {
    state_set(
      hdr,
      (state & !(STATE_RUNNING | STATE_SCHEDULED | STATE_STAGE_ALIVE)) | STATE_COMPLETED,
    );
    // The output has no owner left, so contain its destructor panic as well.
    let _ = guard_unwind(|| drop(val));
  }
  wake_awaiter::<F, S>(hdr);
  local_dec(hdr);
}

/// Completes `hdr` after the stage turned out not to hold a running future.
fn complete_empty<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) {
  unlink_from_owner(hdr);
  clear_yield_fifo(hdr);
  let state = state_get(hdr);
  state_set(
    hdr,
    (state & !(STATE_RUNNING | STATE_SCHEDULED)) | STATE_COMPLETED,
  );
  wake_awaiter::<F, S>(hdr);
  local_dec(hdr);
}

/// Completes `hdr` after its future panicked.
fn complete_panic<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) {
  unlink_from_owner(hdr);
  clear_yield_fifo(hdr);
  // The panicking future is dropped before the state is read, because its
  // destructor may drop or cancel the join handle of this same task.
  consume_stage::<F, S>(hdr);
  let state = state_get(hdr);
  if state & STATE_JOIN_ALIVE != 0 && state & STATE_CANCELLED == 0 {
    let stage = stage_ptr::<F, S>(hdr);
    // SAFETY: the stage is `Consumed`, so writing the panic result keeps one
    // live value.
    unsafe { stage.write(TaskStage::Finished(Err(ExecError::Panicked))) };
    state_set(
      hdr,
      (state & !(STATE_RUNNING | STATE_SCHEDULED)) | STATE_COMPLETED,
    );
  } else {
    state_set(
      hdr,
      (state & !(STATE_RUNNING | STATE_SCHEDULED | STATE_STAGE_ALIVE)) | STATE_COMPLETED,
    );
  }
  wake_awaiter::<F, S>(hdr);
  local_dec(hdr);
}

/// Finishes the state transition after the future returned pending.
fn complete_pending<F: Future + 'static, S>(hdr: NonNull<TaskHdr>) {
  let state = state_get(hdr);
  if state & STATE_CANCELLED != 0 {
    unlink_from_owner(hdr);
    clear_yield_fifo(hdr);
    consume_stage::<F, S>(hdr);
    let state = state_get(hdr);
    state_set(
      hdr,
      (state & !(STATE_RUNNING | STATE_SCHEDULED | STATE_STAGE_ALIVE)) | STATE_COMPLETED,
    );
    wake_awaiter::<F, S>(hdr);
    local_dec(hdr);
    return;
  }
  if state & STATE_SCHEDULED != 0 {
    state_set(hdr, state & !STATE_RUNNING);
    let vtable = vtable_of(hdr);
    // SAFETY: the in-flight queue reference becomes the new queue reference, so
    // the task stays scheduled with no counter change.
    unsafe { (vtable.schedule_local)(hdr) };
    return;
  }
  clear_yield_fifo(hdr);
  state_set(hdr, state & !STATE_RUNNING);
  local_dec(hdr);
}

/// Guard that keeps the header consistent if polling unwinds unexpectedly.
struct RunGuard {
  hdr: NonNull<TaskHdr>,
}

impl Drop for RunGuard {
  fn drop(&mut self) {
    unlink_from_owner(self.hdr);
    clear_yield_fifo(self.hdr);
    let state = state_get(self.hdr);
    state_set(
      self.hdr,
      (state & !(STATE_RUNNING | STATE_SCHEDULED)) | STATE_COMPLETED,
    );
    // The live stage is consumed by `release_local_last` once the last owner
    // reference goes away, so this guard only releases the queue reference.
    local_dec(self.hdr);
  }
}

/// Polls the concrete future behind `hdr`.
///
/// # Safety
///
/// Must run on the owner thread and owns the queue reference that scheduled the
/// task.
unsafe fn poll_task<F, S>(hdr: NonNull<TaskHdr>)
where
  F: Future + 'static,
  S: TaskSched,
{
  // A destructor may re-enter the loop while this very stage is dropping. The
  // outer frame still owns the stage and the completion of the task, so this
  // queue reference is released without polling a half-dropped future or
  // marking the task complete a second time.
  if stage_busy(hdr) {
    local_dec(hdr);
    return;
  }
  let state = state_get(hdr);
  if state & STATE_CANCELLED != 0 {
    unlink_from_owner(hdr);
    clear_yield_fifo(hdr);
    consume_stage::<F, S>(hdr);
    // The dropped future may have re-entered; take the state again.
    let state = state_get(hdr);
    state_set(
      hdr,
      (state & !(STATE_SCHEDULED | STATE_RUNNING | STATE_STAGE_ALIVE)) | STATE_COMPLETED,
    );
    wake_awaiter::<F, S>(hdr);
    local_dec(hdr);
    return;
  }
  state_set(hdr, (state & !STATE_SCHEDULED) | STATE_RUNNING);
  let guard = RunGuard { hdr };
  let polled = guard_unwind(|| {
    let _cur = CurTaskGuard::new(hdr);
    poll_future::<F, S>(hdr)
  });
  mem::forget(guard);
  match polled {
    Ok(Poll::Ready(Some(val))) => complete_ready::<F, S>(hdr, val),
    Ok(Poll::Ready(None)) => complete_empty::<F, S>(hdr),
    Ok(Poll::Pending) => complete_pending::<F, S>(hdr),
    Err(_panic) => complete_panic::<F, S>(hdr),
  }
}

/// Requests cancellation of the task behind `hdr`.
///
/// # Safety
///
/// Must run on the owner thread.
unsafe fn cancel_task(hdr: NonNull<TaskHdr>) {
  let state = state_get(hdr);
  if state & (STATE_COMPLETED | STATE_CANCELLED) != 0 {
    return;
  }
  let new = state | STATE_CANCELLED;
  state_set(hdr, new);
  if state & (STATE_SCHEDULED | STATE_RUNNING) != 0 {
    return;
  }
  state_set(hdr, new | STATE_SCHEDULED);
  local_inc(hdr);
  let vtable = vtable_of(hdr);
  // SAFETY: the owner thread added the reference the queue entry owns.
  unsafe { (vtable.schedule_local)(hdr) };
}

/// Drops every owner-thread value and frees the allocation.
///
/// # Safety
///
/// Must run on the owner thread and must be called exactly once, when the local
/// reference count reached zero.
unsafe fn release_local_last<F, S>(hdr: NonNull<TaskHdr>)
where
  F: Future + 'static,
  S: TaskSched,
{
  // A remote waker may be dropped or woken by the destructors below and return
  // to this owner thread. Cleanup therefore starts before the stage and the
  // awaiter are dropped: `schedule_from_owner` then rejects any new queue entry,
  // so a returning `REMOTE_VTABLE` waker can neither revive this dying cell nor
  // deallocate it recursively while the last owner reference is being released.
  state_or(hdr, STATE_REMOTE_CLEANUP);
  // The task is about to lose its last owner reference, so its embedded node
  // must leave the active task list before the cell is freed.
  unlink_from_owner(hdr);
  // Golden invariant G1, step 1: drop every owner-thread value first. A stage a
  // join handle already took is gone, so the destructor has nothing left to do.
  if state_get(hdr) & STATE_STAGE_ALIVE != 0 {
    consume_stage::<F, S>(hdr);
  }
  let awaiter = awaiter_ptr::<F, S>(hdr);
  // SAFETY: the owner thread exclusively owns the awaiter slot.
  let old = unsafe { ptr::replace(awaiter, None) };
  let _ = guard_unwind(|| drop(old));
  state_set(hdr, state_get(hdr) & !STATE_STAGE_ALIVE);
  // Golden invariant G1, step 2: the pure single-core case is atomic free.
  if remote_load(hdr) == 0 {
    // SAFETY: no remote reference exists, so this is the last one, and the cell
    // is the concrete `TaskCell<F, S>` this generic frame was instantiated for.
    unsafe { dealloc_task::<F, S>(hdr) };
    return;
  }
  let prev = remote_set_dead(hdr);
  if prev & REMOTE_CNT_MASK == 0 {
    // SAFETY: every remote reference already dropped, so this is the last one.
    unsafe { dealloc_task::<F, S>(hdr) };
  }
}

/// Drops the scheduler and frees the whole cell.
///
/// # Safety
///
/// Must be called exactly once, after `release_local_last` consumed the live
/// stage and awaiter.
unsafe fn dealloc_task<F, S>(hdr: NonNull<TaskHdr>)
where
  F: Future + 'static,
{
  let cell = cell_ptr::<F, S>(hdr);
  let Some(class) = TaskSlab::class_of(size_of::<TaskCell<F, S>>(), align_of::<TaskCell<F, S>>())
  else {
    // SAFETY: `hdr` came from `Box::into_raw` of this cell and this is the last
    // reference; the stage is `Consumed` and the awaiter is `None`, so the drop
    // only releases the (cross-core safe) scheduler and the memory.
    unsafe { drop(Box::from_raw(cell)) };
    return;
  };
  // SAFETY: the cell came from the class pool and this is the last reference; the
  // stage is `Consumed` and the awaiter is `None`, so only the cross-core safe
  // scheduler still holds a value to drop.
  unsafe { ptr::drop_in_place(&raw mut (*cell).sched) };
  // SAFETY: the block starts at `cell` and stays live until the release below.
  let block = unsafe { NonNull::new_unchecked(cell.cast::<u8>()) };
  if is_owner(hdr) {
    // The common path: the ticket bounced back, so the owner thread caches the
    // block in its own free list without an atomic instruction.
    TaskSlab::free(class, block);
  } else {
    // A waker outlived its executor, so the last reference is released here.
    // The block returns to the thread-safe global allocator instead of a pool
    // this thread does not own.
    TaskSlab::release(class, block);
  }
}

/// Forwards a scheduled task to the stored scheduler.
///
/// # Safety
///
/// Must run on the owner thread with a live cell.
unsafe fn schedule_local_task<F: Future + 'static, S: TaskSched>(hdr: NonNull<TaskHdr>) {
  // SAFETY: the cell stores a live `S` and the owner thread owns the queue
  // reference this call passes on.
  unsafe { (&*sched_ptr::<F, S>(hdr)).schedule_local(hdr) };
}

/// Forwards a destructor ticket to the stored scheduler.
///
/// # Safety
///
/// The cell must stay alive until the ticket is executed or returned.
unsafe fn send_remote_ticket_task<F, S>(
  hdr: NonNull<TaskHdr>,
  ticket: DropTicket,
) -> Result<(), DropTicket>
where
  F: Future + 'static,
  S: TaskSched,
{
  // SAFETY: the cell stores a live `S`, and the scheduler accepts tickets from
  // any thread. Cloning it ends the borrow of the cell right here, so once the
  // ticket is queued no reference into `TaskCell` stays live on this thread,
  // even if the owner drains it and frees the cell immediately.
  let sched = unsafe { (&*sched_ptr::<F, S>(hdr)).clone() };
  sched.send_remote_ticket(ticket)
}

/// Stores or refreshes the join awaiter.
///
/// # Safety
///
/// Must run on the owner thread with a live cell.
unsafe fn set_awaiter_task<F: Future + 'static, S>(hdr: NonNull<TaskHdr>, waker: &Waker) {
  let awaiter = awaiter_ptr::<F, S>(hdr);
  // SAFETY: the owner thread exclusively owns the awaiter slot.
  let keep = unsafe { (*awaiter).as_ref().is_some_and(|old| old.will_wake(waker)) };
  if keep {
    return;
  }
  // A local task waker clones by bumping one plain counter, so the common
  // same-core join never takes the indirect vtable call a foreign waker needs.
  let new = match local_waker_hdr(waker) {
    Some(target) => {
      local_inc(target);
      // SAFETY: the caller's waker keeps `target` alive and the extra local
      // reference funds the returned waker.
      unsafe { Waker::from_raw(RawWaker::new(target.cast::<()>().as_ptr(), &LOCAL_VTABLE)) }
    }
    None => waker.clone(),
  };
  // SAFETY: the stored waker is replaced exactly once by its clone.
  let old = unsafe { ptr::replace(awaiter, Some(new)) };
  let _ = guard_unwind(|| drop(old));
}

/// Moves the finished output into `dst`.
///
/// # Safety
///
/// `dst` must address a `Poll<Result<F::Output, ExecError>>` of the same task.
unsafe fn take_output_task<F: Future + 'static, S>(hdr: NonNull<TaskHdr>, dst: *mut ()) {
  let stage = stage_ptr::<F, S>(hdr);
  // SAFETY: the owner thread exclusively owns the stage after completion.
  let taken = unsafe { stage.read() };
  // SAFETY: the slot is still the same live stage and its old value is gone.
  unsafe { stage.write(TaskStage::Consumed) };
  let out = match taken {
    TaskStage::Finished(res) => Poll::Ready(res),
    _ => Poll::Ready(Err(ExecError::Closed)),
  };
  // SAFETY: the caller checked that `dst` has the concrete output type.
  unsafe { dst.cast::<Poll<Result<F::Output, ExecError>>>().write(out) };
  state_set(
    hdr,
    state_get(hdr) & !(STATE_JOIN_ALIVE | STATE_STAGE_ALIVE),
  );
}

/// Drops the output retained for a join handle.
///
/// # Safety
///
/// Must run on the owner thread with a live cell.
unsafe fn consume_stage_task<F, S>(hdr: NonNull<TaskHdr>)
where
  F: Future + 'static,
{
  consume_stage::<F, S>(hdr);
}

/// Completes a task during core shutdown without re-queueing it.
///
/// # Safety
///
/// Must run on the owner thread with a live cell, and the caller must have
/// unlinked the task from the active list before the call, or accept the
/// unlink performed here.
unsafe fn cancel_immediate_task<F, S>(hdr: NonNull<TaskHdr>)
where
  F: Future + 'static,
  S: TaskSched,
{
  let state = state_get(hdr);
  if state & STATE_RUNNING != 0 {
    // A running task owns its stage until it returns; only mark the request.
    state_or(hdr, STATE_CANCELLED);
    return;
  }
  if state & STATE_COMPLETED != 0 {
    return;
  }
  // Mark the cancellation before the stage destructor runs, so a re-entrant
  // wake or cancellation raised by `F::drop` observes the final state of this
  // cell instead of queueing it again.
  state_or(hdr, STATE_CANCELLED);
  // The caller may already have released the queue reference, so the stage
  // destructor could drop the last reference of this very task; the temporary
  // reference keeps every field access below valid.
  local_inc(hdr);
  consume_stage::<F, S>(hdr);
  // The dropped future may have re-entered; take the state again.
  let state = state_get(hdr);
  state_set(
    hdr,
    (state & !(STATE_SCHEDULED | STATE_STAGE_ALIVE)) | STATE_COMPLETED | STATE_CANCELLED,
  );
  wake_awaiter::<F, S>(hdr);
  let vtable = vtable_of(hdr);
  unlink_active_task(hdr, || {
    // SAFETY: `hdr` is live and the scheduler answers with its context id.
    unsafe { (vtable.core_ctx_id)(hdr) }
  });
  local_dec(hdr);
}

/// Reads the core context identifier of the stored scheduler.
///
/// # Safety
///
/// Must run on the owner thread with a live cell.
unsafe fn core_ctx_id_task<F, S>(hdr: NonNull<TaskHdr>) -> u64
where
  F: Future + 'static,
  S: TaskSched,
{
  // SAFETY: the cell stores a live `S`.
  unsafe { (&*sched_ptr::<F, S>(hdr)).core_ctx_id() }
}

impl<F, S> TaskCell<F, S>
where
  F: Future + 'static,
  S: TaskSched,
{
  /// One static table per concrete `(F, S)` pair.
  const VTABLE: TaskVtable = TaskVtable {
    poll: poll_task::<F, S>,
    cancel: cancel_task,
    release_local_last: release_local_last::<F, S>,
    dealloc: dealloc_task::<F, S>,
    schedule_local: schedule_local_task::<F, S>,
    send_remote_ticket: send_remote_ticket_task::<F, S>,
    set_awaiter: set_awaiter_task::<F, S>,
    take_output: take_output_task::<F, S>,
    consume_stage: consume_stage_task::<F, S>,
    cancel_immediate: cancel_immediate_task::<F, S>,
    core_ctx_id: core_ctx_id_task::<F, S>,
    out_type: TypeId::of::<F::Output>(),
  };

  /// Allocates one cell on `owner_id` and returns the header pointer at offset
  /// zero.
  ///
  /// A cell that fits a size class comes from the owner thread's zero-atomic
  /// free list; only an oversized or over-aligned cell gets a dedicated `Box`.
  fn alloc(fut: F, sched: S, owner_id: u64, local_ref: u32, join_alive: bool) -> NonNull<TaskHdr> {
    let cell = Self {
      hdr: TaskHdr::new(&Self::VTABLE, owner_id, local_ref, join_alive),
      sched,
      stage: UnsafeCell::new(TaskStage::Running(fut)),
      awaiter: UnsafeCell::new(None),
    };
    let Some(class) = TaskSlab::class_of(size_of::<Self>(), align_of::<Self>()) else {
      let raw = Box::into_raw(Box::new(cell));
      // SAFETY: `raw` is a non-null pointer to the first field of the cell, so
      // the cast keeps the whole-allocation provenance.
      return unsafe { NonNull::new_unchecked(raw.cast::<TaskHdr>()) };
    };
    let block = TaskSlab::alloc(class);
    let raw = block.as_ptr().cast::<Self>();
    // SAFETY: the class block holds at least `size_of::<Self>()` bytes and is
    // aligned to a multiple of `align_of::<Self>()`, and no other value lives
    // there.
    unsafe { raw.write(cell) };
    // SAFETY: the header is the first field, so the cast keeps the block
    // provenance of the whole allocation.
    unsafe { NonNull::new_unchecked(raw.cast::<TaskHdr>()) }
  }
}

/// Owner-confined handle owning one local reference to a task.
pub struct RawTask {
  hdr: NonNull<TaskHdr>,
  join: bool,
}

impl RawTask {
  /// Allocates a task and returns its queue reference and its join reference.
  pub fn new<F, S>(fut: F, sched: S) -> (Self, Self)
  where
    F: Future + 'static,
    S: TaskSched,
  {
    Self::new_on(fut, sched, current_owner_id())
  }

  /// Allocates a task owned by `owner_id` and returns its queue reference and
  /// its join reference.
  ///
  /// A caller that already knows the owner thread, such as a
  /// [`crate::CoreContext`], skips the thread-local owner probe and stores the
  /// identifier directly.
  pub(crate) fn new_on<F, S>(fut: F, sched: S, owner_id: u64) -> (Self, Self)
  where
    F: Future + 'static,
    S: TaskSched,
  {
    let hdr = TaskCell::<F, S>::alloc(fut, sched, owner_id, 2, true);
    (Self { hdr, join: false }, Self { hdr, join: true })
  }

  /// Allocates a task with no join reference.
  pub fn new_detached<F, S>(fut: F, sched: S) -> Self
  where
    F: Future + 'static,
    S: TaskSched,
  {
    Self {
      hdr: TaskCell::<F, S>::alloc(fut, sched, current_owner_id(), 1, false),
      join: false,
    }
  }

  /// Wraps an existing header pointer as a plain reference.
  ///
  /// # Safety
  ///
  /// `hdr` must address a live task cell, and the caller must transfer one
  /// reference to the returned handle.
  pub unsafe fn from_raw(hdr: NonNull<TaskHdr>) -> Self {
    Self { hdr, join: false }
  }

  /// Returns the header pointer of the task.
  #[inline]
  pub fn hdr_ptr(&self) -> NonNull<TaskHdr> {
    self.hdr
  }

  /// Releases the handle without decrementing the reference count.
  #[inline]
  pub fn into_raw(self) -> NonNull<TaskHdr> {
    if self.join {
      state_set(self.hdr, state_get(self.hdr) & !STATE_JOIN_ALIVE);
    }
    let hdr = self.hdr;
    mem::forget(self);
    hdr
  }

  /// Schedules the task, consuming this handle as the queue reference.
  ///
  /// The handle reference funds the queue entry one to one, so a task that is
  /// already scheduled, running or completed releases it without enqueuing a
  /// second time.
  pub fn schedule(self) {
    if self.join {
      state_set(self.hdr, state_get(self.hdr) & !STATE_JOIN_ALIVE);
    }
    let hdr = self.hdr;
    mem::forget(self);
    wake_consume_local_on_owner(hdr);
  }

  /// Polls the task once, consuming the queue reference it owns.
  #[inline]
  pub fn poll_once(self) {
    if self.join {
      state_set(self.hdr, state_get(self.hdr) & !STATE_JOIN_ALIVE);
    }
    let hdr = self.hdr;
    mem::forget(self);
    let vtable = vtable_of(hdr);
    // SAFETY: the handle transfers its queue reference to the poll.
    unsafe { (vtable.poll)(hdr) };
  }

  /// Requests cancellation of the task.
  pub fn cancel(&self) {
    let vtable = vtable_of(self.hdr);
    // SAFETY: the handle proves the owner-thread context of the cell.
    unsafe { (vtable.cancel)(self.hdr) };
  }

  /// Drops the handle, clearing the join marker first when it is a join ref.
  #[inline]
  pub fn detach(self) {
    drop(self);
  }

  /// Whether the task already completed.
  #[inline]
  pub fn is_done(&self) -> bool {
    state_get(self.hdr) & STATE_COMPLETED != 0
  }

  /// Clones the task waker on the owner thread.
  pub fn waker(&self) -> Waker {
    local_inc(self.hdr);
    // SAFETY: the extra local reference funds the returned waker, whose data
    // pointer keeps the whole-allocation provenance.
    unsafe { Waker::from_raw(RawWaker::new(self.hdr.cast::<()>().as_ptr(), &LOCAL_VTABLE)) }
  }

  /// Polls the join side of the task.
  ///
  /// Returns `Pending` after registering the waker until the task completes,
  /// then the output, the panic marker or [`ExecError::Cancelled`].
  pub fn poll_output<T: 'static>(&self, cx: &mut Context<'_>) -> Poll<Result<T, ExecError>> {
    if !self.join {
      return Poll::Ready(Err(ExecError::Closed));
    }
    let hdr = self.hdr;
    let vtable = vtable_of(hdr);
    let state = state_get(hdr);
    if state & STATE_COMPLETED == 0 {
      // SAFETY: the owner thread registers the awaiter of its own task.
      unsafe { (vtable.set_awaiter)(hdr, cx.waker()) };
      return Poll::Pending;
    }
    if state & STATE_CANCELLED != 0 {
      // Cancellation consumed the stage, so no output was ever stored.
      return Poll::Ready(Err(ExecError::Cancelled));
    }
    if vtable.out_type != TypeId::of::<T>() {
      return Poll::Ready(Err(ExecError::Closed));
    }
    let mut out: Poll<Result<T, ExecError>> = Poll::Pending;
    // SAFETY: the type check above proved the stored output is a `T`.
    unsafe { (vtable.take_output)(hdr, (&raw mut out).cast::<()>()) };
    out
  }
}

impl Drop for RawTask {
  #[inline]
  fn drop(&mut self) {
    if self.join {
      let state = state_get(self.hdr);
      if state & (STATE_COMPLETED | STATE_STAGE_ALIVE) == (STATE_COMPLETED | STATE_STAGE_ALIVE) {
        let vtable = vtable_of(self.hdr);
        // SAFETY: the join handle owns a local reference, so the cell is live
        // and this thread may drop the retained output right now, even while a
        // local waker or wake handle still keeps the allocation alive.
        unsafe { (vtable.consume_stage)(self.hdr) };
        let state = state_get(self.hdr);
        state_set(self.hdr, state & !(STATE_JOIN_ALIVE | STATE_STAGE_ALIVE));
      } else {
        state_set(self.hdr, state & !STATE_JOIN_ALIVE);
      }
    }
    local_dec(self.hdr);
  }
}
