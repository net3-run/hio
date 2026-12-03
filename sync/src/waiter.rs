//! Shared stack-pinned wait node and batch grant used by every primitive.
//!
//! The mutex, reader/writer lock, notification, gate, abort source and mpsc
//! sender all wait on the same shape: an intrusive link, one state byte and a
//! refreshable waker slot. Sharing the node keeps one `LinkTarget` layout and
//! one wake-all loop instead of one copy per primitive.

use core::{
  cell::{Cell, RefCell},
  mem::offset_of,
  ptr::NonNull,
  task::Context,
};

use hio_slab::{IntrusiveList, LinkNode, LinkTarget, WakerSlot};

use crate::{IDLE_WAKER_MSG, STATE_GRANTED, STATE_IDLE, STATE_QUEUED};

/// Stack-pinned wait node shared by the single-core primitives.
///
/// The primitive owning the wait chain moves the node between states while the
/// future only holds a shared borrow, so every mutated field is a `Cell` or
/// behind an `UnsafeCell`. `LinkNode` keeps the node `!Unpin` while linked.
#[repr(C)]
pub(crate) struct WaiterNode {
  /// Intrusive links used by a wait chain.
  pub(crate) link: LinkNode,
  /// One of `STATE_IDLE`, `STATE_QUEUED`, `STATE_GRANTED` or a primitive state.
  pub(crate) state: Cell<u8>,
  /// Waker of the polling task, refreshed on every re-poll.
  pub(crate) waker: WakerSlot,
}

// SAFETY: `link` is the sole `LinkNode` of `WaiterNode`, its offset is exactly
// `NODE_OFFSET`, and a waiter is pinned inside its future for as long as it can
// be linked.
unsafe impl LinkTarget for WaiterNode {
  const NODE_OFFSET: usize = offset_of!(WaiterNode, link);
}

impl WaiterNode {
  /// Creates an unlinked waiter in `STATE_IDLE`.
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      link: LinkNode::new(),
      state: Cell::new(crate::STATE_IDLE),
      waker: WakerSlot::new(),
    }
  }

  /// Re-polls a linked waiter or enrolls this idle waiter into `waiter_li`.
  ///
  /// Returns `true` when `is_ready` reports completion; the caller still owns
  /// the unlinking and waker release. Returns `false` after linking the node,
  /// so the caller returns `Poll::Pending`.
  ///
  /// A queued node refreshes its waker and rechecks readiness, because the
  /// resource may have been granted between the previous poll and this one. An
  /// idle node checks readiness twice: once before cloning its waker, and once
  /// after, so a grant that raced the clone is not lost.
  ///
  /// # Safety
  ///
  /// `self` must stay pinned for as long as it can remain linked, which holds
  /// while the caller borrows it from a pinned future.
  #[inline]
  pub(crate) unsafe fn poll_linked(
    &self,
    waiter_li: &RefCell<IntrusiveList<WaiterNode>>,
    cx: &Context<'_>,
    is_ready: impl Fn() -> bool,
  ) -> bool {
    if self.state.get() == STATE_QUEUED {
      let old = self.waker.refresh(cx.waker());
      drop(old);
      return is_ready();
    }
    if is_ready() {
      return true;
    }
    let cloned = cx.waker().clone();
    if is_ready() {
      drop(cloned);
      return true;
    }
    self.state.set(STATE_QUEUED);
    let old = self.waker.replace(Some(cloned));
    debug_assert!(old.is_none(), "{}", IDLE_WAKER_MSG);
    drop(old);
    let waiter = NonNull::from(self);
    // SAFETY: the caller guarantees the node stays pinned while it is linked.
    unsafe { waiter_li.borrow_mut().push_back(waiter) };
    false
  }

  /// Marks the waiter idle and releases its stored waker.
  ///
  /// The caller must have ended any chain borrow, so a waker destructor may
  /// re-enter the owning primitive.
  #[inline]
  pub(crate) fn settle(&self) {
    self.state.set(STATE_IDLE);
    drop(self.waker.take());
  }

  /// Unlinks the waiter from `waiter_li` when it is queued.
  ///
  /// Returns whether the link was removed; a granted or idle waiter is left
  /// untouched. The state moves to idle before the removal, so a re-entrant
  /// callback never observes a node that is leaving the chain.
  ///
  /// # Safety
  ///
  /// `self` must stay pinned for as long as it can remain linked.
  #[inline]
  pub(crate) unsafe fn unlink(&self, waiter_li: &RefCell<IntrusiveList<WaiterNode>>) -> bool {
    if self.state.get() != STATE_QUEUED {
      return false;
    }
    self.state.set(STATE_IDLE);
    let waiter = NonNull::from(self);
    // SAFETY: forwarded from this method's contract.
    unsafe { waiter_li.borrow_mut().remove(waiter) }
  }
}

/// Grants every waiter currently linked in `waiter_li`.
///
/// Each node is popped and marked granted before its waker runs, so a re-entrant
/// call from a wake callback drains the following nodes and the outer loop
/// never touches a node twice. A waker that panics leaves the remaining nodes
/// linked for the next call to finish, and the chain borrow ends before the
/// wake, so a waker destructor may re-enter the owning primitive.
pub(crate) fn grant_all(waiter_li: &RefCell<IntrusiveList<WaiterNode>>) {
  loop {
    let waiter = waiter_li.borrow_mut().pop_front();
    let Some(waiter) = waiter else {
      break;
    };
    // SAFETY: a linked waiter lives in a pinned future until it unlinks or its
    // owning future is dropped, and both remove it from this chain first.
    let waiter = unsafe { waiter.as_ref() };
    waiter.state.set(STATE_GRANTED);
    if let Some(waker) = waiter.waker.take() {
      waker.wake();
    }
  }
}
