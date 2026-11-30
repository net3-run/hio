use super::{
  ctx::{pop_enter, push_enter},
  sched::fresh_now_ns,
  *,
};

impl<'a> CoreGuard<'a> {
  /// Registers one entry of `inner`.
  pub(super) fn new(inner: NonNull<CoreInner>) -> Self {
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
pub(crate) fn lookup_ctx(ctx_id: u64) -> Option<NonNull<CoreInner>> {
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
pub(crate) fn current_ctx() -> Option<NonNull<CoreInner>> {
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
