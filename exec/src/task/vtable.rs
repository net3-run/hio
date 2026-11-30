//! Type-erased task operations and the concrete cell table.

use alloc::boxed::Box;
use core::{
  any::TypeId,
  cell::UnsafeCell,
  future::Future,
  mem::{self, align_of, size_of},
  pin::Pin,
  ptr::{self, NonNull},
  task::{Context, Poll, RawWaker, Waker},
};

use hio_trait::DropTicket;

use super::{access::*, tcb::*};
use crate::{
  error::ExecError,
  portable::guard_unwind,
  queue::unlink_active_task,
  slab::TaskSlab,
  waker::{LOCAL_VTABLE, WakerRef, local_waker_hdr},
};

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
  pub(super) fn alloc(
    fut: F,
    sched: S,
    owner_id: u64,
    local_ref: u32,
    join_alive: bool,
  ) -> NonNull<TaskHdr> {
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
