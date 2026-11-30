//! Dual-path waker and the cold cross-core ticket inbox.
//!
//! A waker cloned on the owner thread keeps a plain thread-local reference and
//! resolves every later operation without an atomic instruction. A waker cloned
//! on another thread counts with the header remote counter and marks itself with
//! a sticky vtable, so it never turns back into a local waker: the allocation
//! must stay reachable from the core that produced it until the owner releases
//! every local value.
//!
//! One case cannot be closed: a waker that owns a local reference and is dropped
//! on another thread after its owner inbox closed. The local count is a
//! `Cell<u32>` only the owner thread may touch, so the foreign dropper can
//! neither decrement it nor decide whether it holds the last reference, and the
//! cell is abandoned instead. See [`drop_local_hdr`] for the full argument;
//! converting the reference to the remote counter only prevents losing the
//! count, it cannot free anything.

use core::{
  marker::PhantomData,
  mem::ManuallyDrop,
  ops::Deref,
  ptr::{self, NonNull},
  task::{RawWaker, RawWakerVTable, Waker},
};

use hio_trait::DropTicket;

use crate::task::{
  REMOTE_LOCAL_DEAD, STATE_REMOTE_CLEANUP, TaskHdr, is_owner, local_dec, local_inc, remote_alive,
  remote_inc, remote_sub, schedule_from_owner, state_get, vtable_of, wake_consume_local_on_owner,
};

/// Rebuilds the header pointer stored in a waker payload.
///
/// # Safety
///
/// `data` must be a header pointer produced by a live task cell.
#[inline]
unsafe fn hdr_of(data: *const ()) -> NonNull<TaskHdr> {
  // SAFETY: the caller guarantees a live header pointer, which is never null.
  unsafe { NonNull::new_unchecked(data.cast_mut().cast::<TaskHdr>()) }
}

/// Sends a destructor ticket to the owner core of `hdr`.
///
/// # Safety
///
/// The caller must own a reference that keeps `hdr` alive until the ticket is
/// executed or returned.
unsafe fn send_ticket(
  hdr: NonNull<TaskHdr>,
  on_owner: unsafe fn(NonNull<()>),
) -> Result<(), DropTicket> {
  let vtable = vtable_of(hdr);
  // SAFETY: the caller keeps the allocation alive for the ticket lifetime.
  let ticket = unsafe { DropTicket::new(hdr.cast::<()>(), on_owner) };
  // SAFETY: the scheduler is the only path that hands work back to the owner.
  unsafe { (vtable.send_remote_ticket)(hdr, ticket) }
}

/// Releases one local reference that was handed back through the inbox.
///
/// # Safety
///
/// Runs on the owner thread through a [`DropTicket`].
unsafe fn on_remote_drop_local(ptr: NonNull<()>) {
  local_dec(ptr.cast::<TaskHdr>());
}

/// Schedules a woken task and consumes the local reference its waker owned.
///
/// # Safety
///
/// Runs on the owner thread through a [`DropTicket`].
unsafe fn on_remote_wake_consume_local(ptr: NonNull<()>) {
  let hdr = ptr.cast::<TaskHdr>();
  if state_get(hdr) & STATE_REMOTE_CLEANUP == 0 {
    // The waker reference becomes the queue reference one to one, so no extra
    // counter write is needed.
    wake_consume_local_on_owner(hdr);
  } else {
    local_dec(hdr);
  }
}

/// Schedules a woken task and releases the remote reference its waker owned.
///
/// # Safety
///
/// Runs on the owner thread through a [`DropTicket`].
unsafe fn on_remote_wake_consume_remote(ptr: NonNull<()>) {
  let hdr = ptr.cast::<TaskHdr>();
  if state_get(hdr) & STATE_REMOTE_CLEANUP == 0 {
    schedule_from_owner(hdr);
  }
  remote_drop_on_owner(hdr);
}

/// Frees a task whose last remote reference just went away.
///
/// # Safety
///
/// Runs through a [`DropTicket`], or directly on a remote thread when the owner
/// inbox is closed. The owner already consumed the stage and awaiter, so only
/// the cross-core safe scheduler and the allocation remain.
unsafe fn on_final_dealloc(ptr: NonNull<()>) {
  let hdr = ptr.cast::<TaskHdr>();
  let vtable = vtable_of(hdr);
  // SAFETY: this is the last reference to the whole cell.
  unsafe { (vtable.dealloc)(hdr) };
}

/// Drops one remote reference from any thread.
pub(crate) fn remote_drop_impl(hdr: NonNull<TaskHdr>) {
  let prev = remote_sub(hdr);
  if prev == (1 | REMOTE_LOCAL_DEAD) {
    let vtable = vtable_of(hdr);
    // SAFETY: the caller owns the last remote reference, which keeps the cell
    // alive until the ticket executes or fails.
    let ticket = unsafe { DropTicket::new(hdr.cast::<()>(), on_final_dealloc) };
    // SAFETY: the scheduler accepts a ticket from any thread and keeps the
    // owner-side obligation recorded in it.
    match unsafe { (vtable.send_remote_ticket)(hdr, ticket) } {
      Ok(()) => {}
      // SAFETY: the owner inbox is closed, so the last reference frees here.
      // The stage and awaiter were consumed on the owner thread already, so the
      // drop only releases the cross-core safe scheduler and the memory.
      Err(_ticket) => unsafe { (vtable.dealloc)(hdr) },
    }
  }
}

/// Drops one remote reference on the owner thread.
pub(crate) fn remote_drop_on_owner(hdr: NonNull<TaskHdr>) {
  let prev = remote_sub(hdr);
  if prev == (1 | REMOTE_LOCAL_DEAD) {
    let vtable = vtable_of(hdr);
    // SAFETY: this is the last reference and it is released on the owner.
    unsafe { (vtable.dealloc)(hdr) };
  }
}

/// Clones a waker that started on the owner thread.
unsafe fn local_clone(data: *const ()) -> RawWaker {
  // SAFETY: every vtable payload is a live header pointer.
  let hdr = unsafe { hdr_of(data) };
  if is_owner(hdr) {
    local_inc(hdr);
    RawWaker::new(data, &LOCAL_VTABLE)
  } else {
    remote_inc(hdr);
    RawWaker::new(data, &REMOTE_VTABLE)
  }
}

/// Wakes a local task header from owner core (0 atomics) or dispatches a remote ticket.
///
/// When the owner inbox already closed, the ticket comes back and the local
/// reference it was meant to consume is abandoned: see [`drop_local_hdr`].
#[inline]
pub(crate) fn wake_local_hdr(hdr: NonNull<TaskHdr>) {
  if is_owner(hdr) {
    wake_consume_local_on_owner(hdr);
    return;
  }
  // The ref owns one local reference, which only the owner may release.
  // SAFETY: caller owns a local reference keeping `hdr` alive until the ticket runs.
  if unsafe { send_ticket(hdr, on_remote_wake_consume_local) }.is_err() {
    // Owner inbox closed; the local reference is abandoned, because releasing it
    // from this thread would touch non-atomic owner state. See `drop_local_hdr`.
  }
}

/// Drops a local task header reference from owner core (0 atomics) or dispatches a remote ticket.
///
/// # Abandoned reference
///
/// A local reference belongs to the non-atomic `Cell<u32>` of the header, which
/// only the owner core may read or write. When this call runs on another thread
/// and the owner inbox already closed (its [`crate::WakeDrainQueue`] dropped,
/// which happens only after every task the owner could still reach was
/// cancelled), the reference cannot be released:
///
/// - Transferring it to the remote counter (`remote_inc` followed by a remote
///   release) frees nothing. It keeps the count from vanishing, but the local
///   count that gates `release_local_last` stays above zero, so the owner path
///   that consumes the stage never runs, and deallocating from here would race
///   the other local references that no counter tracks.
/// - Decrementing the cell here is a data race with the owner thread dropping its
///   own local wakers, and a last decrement would run the stage destructor and
///   the join-awake path off the owner core, which the whole design forbids.
/// - Deferring the release to the owner thread needs a delivery channel that
///   outlives the context, and the inbox cannot stay out of the recycle pool for
///   an unbounded time: a later generation would execute a ticket against state
///   it does not own.
///
/// The cell is therefore left allocated, and any local reference abandoned this
/// way keeps it allocated for the rest of the process: the leak is not limited
/// to the last reference. Shutdown already released the live stage and the awaiter
/// of every task it could reach, so what the leak keeps is the task allocation
/// together with its scheduler; nothing user-facing stays alive. The leak is
/// bounded by the number of tasks whose waker outlived its executor and was then
/// dropped on another thread, and a waker dropped on the owner thread keeps the
/// `is_owner` path: it releases the cell normally even after the context is gone.
#[inline]
pub(crate) fn drop_local_hdr(hdr: NonNull<TaskHdr>) {
  if is_owner(hdr) {
    local_dec(hdr);
    return;
  }
  // SAFETY: caller owns a local reference keeping `hdr` alive until the ticket runs.
  if unsafe { send_ticket(hdr, on_remote_drop_local) }.is_err() {
    // Owner inbox closed: the reference is abandoned on purpose, as documented
    // above.
  }
}

/// Wakes a waker that started on the owner thread, consuming it.
unsafe fn local_wake(data: *const ()) {
  // SAFETY: every vtable payload is a live header pointer.
  let hdr = unsafe { hdr_of(data) };
  wake_local_hdr(hdr);
}

/// Wakes a waker that started on the owner thread without consuming it.
unsafe fn local_wake_by_ref(data: *const ()) {
  // SAFETY: every vtable payload is a live header pointer.
  let hdr = unsafe { hdr_of(data) };
  if is_owner(hdr) {
    schedule_from_owner(hdr);
    return;
  }
  if !remote_alive(hdr) {
    return;
  }
  remote_inc(hdr);
  // SAFETY: the reference just added keeps `hdr` alive until the ticket runs.
  if unsafe { send_ticket(hdr, on_remote_wake_consume_remote) }.is_err() {
    remote_drop_impl(hdr);
  }
}

/// Drops a waker that started on the owner thread.
unsafe fn local_drop(data: *const ()) {
  // SAFETY: every vtable payload is a live header pointer.
  let hdr = unsafe { hdr_of(data) };
  drop_local_hdr(hdr);
}

/// Clones a waker that already crossed a core boundary.
unsafe fn remote_clone(data: *const ()) -> RawWaker {
  // SAFETY: every vtable payload is a live header pointer.
  let hdr = unsafe { hdr_of(data) };
  remote_inc(hdr);
  RawWaker::new(data, &REMOTE_VTABLE)
}

/// Wakes a remote waker, consuming it.
unsafe fn remote_wake(data: *const ()) {
  // SAFETY: every vtable payload is a live header pointer.
  let hdr = unsafe { hdr_of(data) };
  if is_owner(hdr) {
    schedule_from_owner(hdr);
    remote_drop_on_owner(hdr);
    return;
  }
  if !remote_alive(hdr) {
    remote_drop_impl(hdr);
    return;
  }
  // SAFETY: the waker reference is only released once the owner consumed it.
  if unsafe { send_ticket(hdr, on_remote_wake_consume_remote) }.is_err() {
    remote_drop_impl(hdr);
  }
}

/// Wakes a remote waker without consuming it.
unsafe fn remote_wake_by_ref(data: *const ()) {
  // SAFETY: every vtable payload is a live header pointer.
  let hdr = unsafe { hdr_of(data) };
  if is_owner(hdr) {
    schedule_from_owner(hdr);
    return;
  }
  if !remote_alive(hdr) {
    return;
  }
  remote_inc(hdr);
  // SAFETY: the reference just added keeps `hdr` alive until the ticket runs.
  if unsafe { send_ticket(hdr, on_remote_wake_consume_remote) }.is_err() {
    remote_drop_impl(hdr);
  }
}

/// Drops a remote waker.
unsafe fn remote_drop(data: *const ()) {
  // SAFETY: every vtable payload is a live header pointer.
  let hdr = unsafe { hdr_of(data) };
  if is_owner(hdr) {
    remote_drop_on_owner(hdr);
  } else {
    remote_drop_impl(hdr);
  }
}

/// Vtable of a waker that owns one owner-thread reference.
pub(crate) static LOCAL_VTABLE: RawWakerVTable =
  RawWakerVTable::new(local_clone, local_wake, local_wake_by_ref, local_drop);

/// Header carried by a waker that still owns an owner-thread reference.
///
/// Returns `None` for a foreign waker, a waker whose task already handed cleanup
/// to remote references, or a payload produced on another thread.
pub(crate) fn local_waker_hdr(waker: &Waker) -> Option<NonNull<TaskHdr>> {
  if !ptr::eq(waker.vtable(), &raw const LOCAL_VTABLE) {
    return None;
  }
  // SAFETY: every payload registered with `LOCAL_VTABLE` is a live header
  // pointer, and the borrowed waker keeps it alive for this call.
  let hdr = unsafe { NonNull::new_unchecked(waker.data().cast_mut().cast::<TaskHdr>()) };
  (is_owner(hdr) && state_get(hdr) & STATE_REMOTE_CLEANUP == 0).then_some(hdr)
}

/// Vtable of a waker that owns one remote reference.
///
/// The choice is sticky: a remote waker never turns back into a local one, even
/// when it returns to the owner thread.
pub(crate) static REMOTE_VTABLE: RawWakerVTable =
  RawWakerVTable::new(remote_clone, remote_wake, remote_wake_by_ref, remote_drop);

/// Borrowed waker that owns no reference.
///
/// The type is `!Send + !Sync`, so it can only be used on the thread that
/// created it. It exists to poll a task without bumping a counter.
pub(crate) struct WakerRef<'a> {
  waker: ManuallyDrop<Waker>,
  _marker: PhantomData<(&'a TaskHdr, *mut ())>,
}

impl<'a> WakerRef<'a> {
  /// Borrows `hdr` without adding a reference.
  pub(crate) fn new(hdr: NonNull<TaskHdr>) -> Self {
    // SAFETY: the borrowed waker never owns a reference, so the counters are
    // untouched; the caller keeps the task alive for `'a`.
    let waker = unsafe {
      ManuallyDrop::new(Waker::from_raw(RawWaker::new(
        hdr.cast::<()>().as_ptr(),
        &LOCAL_VTABLE,
      )))
    };
    Self {
      waker,
      _marker: PhantomData,
    }
  }
}

impl Deref for WakerRef<'_> {
  type Target = Waker;

  #[inline]
  fn deref(&self) -> &Waker {
    &self.waker
  }
}

/// Cold ticket inbox shared with remote producers.
///
/// Everything that needs a lock, an atomic flag or a shared owner is confined to
/// this module, so the waker hot path above never names a synchronization type.
mod cold_inbox {
  #![expect(
    clippy::disallowed_types,
    reason = "the ticket inbox, its recycled pool and retired hooks are the only state shared across cores"
  )]

  use alloc::{boxed::Box, sync::Arc, vec::Vec};
  use core::{
    marker::PhantomData,
    mem::take,
    ptr,
    ptr::NonNull,
    sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering},
  };

  use hio_queue::{Backoff, MpscSeg, RawQueue, barrier};
  use hio_trait::{DropReturn, DropTicket, RemoteWake, WakeSink};

  use crate::{cold_mutex::ColdMutex, portable::guard_unwind};

  /// Operations of one concrete [`RemoteWake`] type.
  struct WakeHookVtable {
    /// Signals the owner loop.
    wake: unsafe fn(NonNull<()>),
    /// Adds one strong reference to the payload.
    clone: unsafe fn(NonNull<()>) -> NonNull<()>,
    /// Releases one strong reference of the payload.
    drop: unsafe fn(NonNull<()>),
  }

  /// Signals the loop of `W`.
  ///
  /// # Safety
  ///
  /// `data` must be a payload produced by `WakeHook::new::<W>` whose strong
  /// reference is still alive.
  unsafe fn hook_wake<W: RemoteWake>(data: NonNull<()>) {
    // SAFETY: the payload is a live `W`; the hook owns one strong reference.
    let wake = unsafe { &*data.as_ptr().cast::<W>() };
    let _ = wake.wake();
  }

  /// Adds one strong reference to the payload of `W`.
  ///
  /// # Safety
  ///
  /// `data` must be a live payload produced by `WakeHook::new::<W>`.
  unsafe fn hook_clone<W: RemoteWake>(data: NonNull<()>) -> NonNull<()> {
    // SAFETY: the payload is a live `W` behind an `Arc`, and the new hook takes
    // over the strong reference added here.
    unsafe { Arc::increment_strong_count(data.as_ptr().cast::<W>()) };
    data
  }

  /// Releases one strong reference of the payload of `W`.
  ///
  /// # Safety
  ///
  /// `data` must be a payload produced by `WakeHook::new::<W>`, and the caller
  /// must own exactly one strong reference of it.
  unsafe fn hook_drop<W: RemoteWake>(data: NonNull<()>) {
    // SAFETY: the hook owned one strong reference of the payload.
    drop(unsafe { Arc::from_raw(data.as_ptr().cast::<W>()) });
  }

  /// Monomorphized operation table, one static per `RemoteWake` type.
  struct HookTable<W>(PhantomData<fn() -> W>);

  impl<W: RemoteWake> HookTable<W> {
    /// Operations of `W`.
    const TABLE: &'static WakeHookVtable = &WakeHookVtable {
      wake: hook_wake::<W>,
      clone: hook_clone::<W>,
      drop: hook_drop::<W>,
    };
  }

  /// Shared wake source of one owner loop, erased without `dyn`.
  ///
  /// The hook owns one strong reference of the wrapped value, so it can be
  /// cloned into every producer and dropped on any thread. Blocking workers
  /// keep a copy to signal the loop that a result is ready.
  pub(crate) struct WakeHook {
    /// Payload of the concrete `RemoteWake` value.
    data: NonNull<()>,
    /// Operations of that concrete type.
    vtable: &'static WakeHookVtable,
  }

  impl WakeHook {
    /// Wraps `wake` into a hook usable from any thread.
    pub(crate) fn new<W: RemoteWake>(wake: W) -> Self {
      let raw = Arc::into_raw(Arc::new(wake));
      Self {
        // SAFETY: `Arc::into_raw` never returns a null pointer.
        data: unsafe { NonNull::new_unchecked(raw.cast_mut()).cast::<()>() },
        vtable: HookTable::<W>::TABLE,
      }
    }

    /// Signals the owner loop.
    pub(crate) fn wake(&self) {
      // SAFETY: the hook owns one strong reference of its payload.
      unsafe { (self.vtable.wake)(self.data) };
    }
  }

  impl Clone for WakeHook {
    fn clone(&self) -> Self {
      Self {
        // SAFETY: the clone owns the strong reference added by the table.
        data: unsafe { (self.vtable.clone)(self.data) },
        vtable: self.vtable,
      }
    }
  }

  impl Drop for WakeHook {
    fn drop(&mut self) {
      // SAFETY: the hook owns exactly one strong reference of its payload.
      unsafe { (self.vtable.drop)(self.data) };
    }
  }

  // SAFETY: the payload is an `Arc` of a `RemoteWake`, which is `Send + Sync`,
  // and the table is a shared static of function pointers.
  unsafe impl Send for WakeHook {}

  // SAFETY: every operation reaches the payload through the `Arc` that the
  // `RemoteWake` contract makes thread safe.
  unsafe impl Sync for WakeHook {}

  /// Replaceable wake hook with retire-then-free lifetime management.
  ///
  /// A replaced hook stays boxed until the owner closes the slot, because a
  /// remote thread may already hold its pointer. [`Self::wake`] counts itself
  /// in `user`, so [`Self::close`] waits for every caller before unboxing the
  /// hooks it returns.
  pub(crate) struct WakeHookSlot {
    /// Current hook, or null before the owner installs one.
    current: AtomicPtr<WakeHook>,
    /// Hooks replaced by [`Self::replace`] and still reachable from a caller
    /// that loaded them before the replacement.
    ///
    /// Every element is boxed so its address stays stable while the list grows.
    #[expect(
      clippy::vec_box,
      reason = "a retired hook keeps a stable address for a concurrent caller"
    )]
    retired: ColdMutex<Vec<Box<WakeHook>>>,
    /// Set once the slot refuses new hook calls.
    closed: AtomicBool,
    /// Threads currently inside [`Self::wake`].
    user: AtomicUsize,
  }

  impl WakeHookSlot {
    /// Builds an empty slot that refuses nothing and signals nothing.
    pub(crate) fn empty() -> Self {
      Self {
        current: AtomicPtr::new(ptr::null_mut()),
        retired: ColdMutex::new(Vec::new()),
        closed: AtomicBool::new(false),
        user: AtomicUsize::new(0),
      }
    }

    /// Builds an open slot owning `hook`.
    pub(crate) fn new(hook: WakeHook) -> Self {
      let slot = Self::empty();
      slot
        .current
        .store(Box::into_raw(Box::new(hook)), Ordering::Relaxed);
      slot
    }

    /// Publishes `hook`, retires the replaced one, and returns the new pointer.
    pub(crate) fn replace(&self, hook: WakeHook) -> *mut WakeHook {
      let fresh = Box::into_raw(Box::new(hook));
      let old = self.current.swap(fresh, Ordering::AcqRel);
      if !old.is_null() {
        // SAFETY: the swap gave this call the only handle to the retired box.
        self.retired.lock().push(unsafe { Box::from_raw(old) });
      }
      fresh
    }

    /// Signals the current hook if this call must wake the loop.
    ///
    /// The user counter keeps the box alive while this call reads its pointer:
    /// the increment precedes the closed check and both use `SeqCst`, so a
    /// close either observes this call and waits for the decrement, or this
    /// call sees the closed flag and never touches the hook. A panicking hook
    /// must not unwind through a raw waker vtable, so it is contained.
    pub(crate) fn wake(&self) {
      self.user.fetch_add(1, Ordering::SeqCst);
      if self.closed.load(Ordering::SeqCst) {
        self.user.fetch_sub(1, Ordering::SeqCst);
        return;
      }
      let hook = self.current.load(Ordering::SeqCst);
      if !hook.is_null() {
        // SAFETY: the slot keeps the box alive until every user left.
        let hook = unsafe { &*hook };
        let _ = guard_unwind(|| hook.wake());
      }
      self.user.fetch_sub(1, Ordering::SeqCst);
    }

    /// Signals the current hook when the caller already keeps its box alive.
    ///
    /// The ticket inbox holds a counted sender slot over this call, so the
    /// owner cannot close and free the box until that sender releases. The call
    /// therefore skips the `user` counter and the closed check that
    /// [`Self::wake`] needs for a foreign thread without such a guarantee, and
    /// keeps the producer-side probe a single `Acquire` load.
    ///
    /// # Safety
    ///
    /// The caller must hold a lifetime guarantee that keeps the slot open and
    /// the current hook box allocated for the whole call.
    pub(crate) unsafe fn wake_unguarded(&self) {
      let hook = self.current.load(Ordering::Acquire);
      if !hook.is_null() {
        // SAFETY: forwarded from this function's contract.
        let hook = unsafe { &*hook };
        let _ = guard_unwind(|| hook.wake());
      }
    }

    /// Closes the slot and returns every hook still reachable from a caller.
    ///
    /// The hooks leave their boxes here: the boxes only existed to keep the
    /// addresses stable while a caller could still load them, so this waits for
    /// every caller already inside [`Self::wake`] before unboxing.
    pub(crate) fn close(&self) -> Vec<WakeHook> {
      self.closed.store(true, Ordering::SeqCst);
      let current = self.current.swap(ptr::null_mut(), Ordering::SeqCst);
      let mut retired = take(&mut *self.retired.lock());
      if !current.is_null() {
        // SAFETY: the swap gave this call the only handle to the current box.
        retired.push(unsafe { Box::from_raw(current) });
      }
      self.wait_idle();
      retired.into_iter().map(|hook| *hook).collect()
    }

    /// Waits until every caller inside [`Self::wake`] returned.
    fn wait_idle(&self) {
      let mut backoff = Backoff::new();
      while self.user.load(Ordering::SeqCst) != 0 {
        backoff.snooze();
      }
    }

    /// Reopens a closed slot for a recycled owner generation.
    pub(crate) fn reuse(&self) {
      debug_assert!(self.current.load(Ordering::Relaxed).is_null());
      debug_assert!(self.retired.lock().is_empty());
      self.closed.store(false, Ordering::Release);
    }
  }

  /// Bit marking that the owner sink has dropped and refuses new tickets.
  const CLOSED_BIT: usize = 1 << 0;

  /// Bit marking that at least one remote ticket or wake edge is pending.
  const PENDING_BIT: usize = 1 << 1;

  /// Mask of state flag bits inside [`WakeInbox::state`].
  const STATE_FLAG_MASK: usize = CLOSED_BIT | PENDING_BIT;

  /// Unit added per active remote producer inside `send_ticket`.
  const SENDER_UNIT: usize = 1 << 2;

  /// Snooze steps [`WakeDrainQueue::drop`] grants a straggling producer.
  ///
  /// A producer counts itself in `WakeInbox::state` around the push and the hook
  /// call, so teardown normally observes zero on its first probe. Each step spins
  /// first and then yields the thread, so the budget only matters for a producer
  /// that was descheduled inside a user wake hook; it is finite so that a stuck
  /// hook cannot block the teardown of the whole executor.
  const SENDER_WAIT_STEP: u32 = 1 << 10;

  /// Cold lock-free ticket queue shared by the owner and remote producers.
  ///
  /// An inbox is handed out from [`INBOX_POOL`] and returned there when its
  /// context drops, so the allocation is immortal: a task or waker that outlives
  /// its context keeps a pointer into memory that stays valid and only finds a
  /// newer generation, which makes its ticket come back as an error instead of
  /// reaching a recycled owner. This keeps a spawned task free of any reference
  /// count while removing the registry lookup from the ticket path.
  pub(crate) struct WakeInbox {
    /// Bitflags (`CLOSED_BIT`, `PENDING_BIT`) plus shifted active-sender count.
    state: AtomicUsize,
    /// Generation of the current owner, bumped on every recycle.
    epoch: AtomicU32,
    /// Lock-free MPSC segmented ticket queue drained only on the owner thread.
    ticket_queue: MpscSeg<DropTicket>,
    /// Loop wake hook signalled on empty-to-pending transitions.
    ///
    /// A producer loads it without a lock and never races the owner's
    /// replacement; the slot retires a replaced hook until the inbox closes.
    hook: WakeHookSlot,
  }

  // SAFETY: every field is either atomic, a lock-free queue or a cold lock, and
  // a `&'static WakeInbox` only grants the shared operations those types
  // already permit.
  unsafe impl Sync for WakeInbox {}

  impl WakeInbox {
    /// Builds an empty inbox of generation one.
    fn new() -> Self {
      Self {
        state: AtomicUsize::new(0),
        epoch: AtomicU32::new(1),
        ticket_queue: MpscSeg::new(),
        hook: WakeHookSlot::empty(),
      }
    }

    /// Sends one ticket on behalf of the owner generation `epoch`.
    pub(crate) fn send_ticket(&self, epoch: u32, ticket: DropTicket) -> Result<(), DropTicket> {
      let prev = self.state.fetch_add(SENDER_UNIT, Ordering::Acquire);
      if (prev & CLOSED_BIT) != 0 || self.epoch.load(Ordering::Acquire) != epoch {
        self.state.fetch_sub(SENDER_UNIT, Ordering::Release);
        return Err(ticket);
      }
      self.ticket_queue.push(ticket);
      // Publish the pushed ticket with one sequentially consistent RMW. The
      // owner clears `PENDING_BIT` with the matching SeqCst RMW before it pops,
      // so whichever of the two runs second in the SeqCst total order observes
      // the other: either the owner sees this ticket or this call sees the bit
      // clear and fires the wake hook itself. No process-wide barrier and no
      // `SYS_membarrier` IPI is involved, so a cross-core wakeup costs no kernel
      // call at all.
      let prev_state = self.state.fetch_or(PENDING_BIT, Ordering::SeqCst);
      // The sender stays counted until the hook call returned, so the owner
      // never frees the hook box this call is about to invoke.
      if (prev_state & PENDING_BIT) == 0 && (prev_state & CLOSED_BIT) == 0 {
        // SAFETY: this producer stays counted in `state` until the call
        // returns, and the owner closes the slot only after it observed the
        // sender count reach zero.
        unsafe { self.hook.wake_unguarded() };
      }
      self.state.fetch_sub(SENDER_UNIT, Ordering::Release);
      Ok(())
    }
  }

  /// Free list of recycled inboxes, reachable from a static root.
  ///
  /// The pool never returns an inbox to the allocator, which is what makes a
  /// stale task pointer safe to inspect: it either names a live owner generation
  /// or a generation that no longer matches. The amount retained is bounded by
  /// the peak number of live contexts, not by the number of contexts created.
  struct InboxPool {
    /// Inboxes waiting for their next owner.
    free_li: ColdMutex<Vec<&'static WakeInbox>>,
  }

  /// Recycled inboxes of every thread.
  static INBOX_POOL: InboxPool = InboxPool {
    free_li: ColdMutex::new(Vec::new()),
  };

  /// Takes one inbox from the pool, or leaks a fresh one, and returns its
  /// generation.
  fn inbox_acquire() -> (&'static WakeInbox, u32) {
    let recycled = INBOX_POOL.free_li.lock().pop();
    let inbox = match recycled {
      Some(inbox) => inbox,
      // SAFETY: the pool owns every inbox for the life of the process, so the
      // static reference never dangles.
      None => Box::leak(Box::new(WakeInbox::new())),
    };
    let epoch = inbox.epoch.load(Ordering::Acquire);
    debug_assert_ne!(epoch, 0, "an inbox generation is never zero");
    (inbox, epoch)
  }

  /// Retires `inbox` and makes room for a new owner generation.
  fn inbox_recycle(inbox: &'static WakeInbox) {
    // A wrapping generation skips zero, which is reserved for "no owner".
    if inbox.epoch.fetch_add(1, Ordering::AcqRel) == u32::MAX {
      inbox.epoch.store(1, Ordering::Release);
    }
    inbox.state.store(0, Ordering::Release);
    inbox.hook.reuse();
    INBOX_POOL.free_li.lock().push(inbox);
  }

  /// Producer handle used by a remote thread to return a ticket.
  #[derive(Clone, Copy)]
  pub struct WakeReturn {
    /// Immortal inbox of the owner generation.
    inbox: &'static WakeInbox,
    /// Generation of that owner.
    epoch: u32,
  }

  impl DropReturn for WakeReturn {
    #[inline]
    fn send_ticket(&self, ticket: DropTicket) -> Result<(), DropTicket> {
      self.inbox.send_ticket(self.epoch, ticket)
    }
  }

  /// Owner-side sink that drains the tickets produced by remote threads.
  ///
  /// The sink is `!Send`: it executes remote destructors in the owner thread
  /// context, so it must never move to another core.
  pub struct WakeDrainQueue {
    /// Immortal inbox of this owner generation.
    inbox: &'static WakeInbox,
    /// Generation that owns this sink.
    epoch: u32,
    /// Keeps the sink `!Send`: draining runs owner-thread destructors.
    _marker: PhantomData<*const ()>,
  }

  impl WakeDrainQueue {
    /// Creates an empty sink on the calling thread.
    pub fn new() -> Self {
      let (inbox, epoch) = inbox_acquire();
      Self {
        inbox,
        epoch,
        _marker: PhantomData,
      }
    }

    /// Inbox this sink owns, shared with the schedulers of its tasks.
    #[inline]
    pub(crate) fn inbox(&self) -> &'static WakeInbox {
      self.inbox
    }

    /// Generation of the owner that currently holds the inbox.
    #[inline]
    pub(crate) fn generation(&self) -> u32 {
      self.epoch
    }

    /// Releases cached spare segments held by the lock-free ticket queue.
    pub(crate) fn trim_spare(&self) {
      let _ = self.inbox.ticket_queue.trim_spare();
    }

    /// Installs the hook signalled when a remote ticket becomes pending.
    ///
    /// A ticket that arrived before the hook is installed still wakes the loop,
    /// so the owner never sleeps on work it already queued. The replaced hook is
    /// retired instead of dropped, because a producer may already hold its
    /// pointer; it is released only when the inbox is recycled.
    pub(crate) fn set_wake_hook(&self, hook: WakeHook) {
      self.inbox.hook.replace(hook);
      barrier::heavy_barrier();
      if self.has_pending() || self.inbox.ticket_queue.len() > 0 {
        // SAFETY: only the owner thread replaces or closes this slot, and it is
        // inside this very method, so the fresh box outlives the call.
        unsafe { self.inbox.hook.wake_unguarded() };
      }
    }

    /// Installs `wake` as the hook signalled when a remote ticket is pending.
    pub fn set_remote_wake<W: RemoteWake>(&self, wake: W) {
      self.set_wake_hook(WakeHook::new(wake));
    }

    /// Clears the published flag and executes every queued ticket.
    ///
    /// The drain stays out of line so the fast path of
    /// [`WakeSink::drain_ticket_li`], and with it every drive round of an idle or
    /// busy core, carries no ticket-queue instruction and no lock prefix.
    ///
    /// The clear is the sequential-consistent half of the Dekker pair completed
    /// by `WakeReturn::send_ticket`: both act on the same word with a SeqCst
    /// read-modify-write, so one of them observes the other and neither needs a
    /// process-wide barrier. A ticket pushed before the producer's RMW is
    /// therefore visible to the `try_pop` loop whenever this clear reads the
    /// producer's publication.
    #[cold]
    #[inline(never)]
    fn drain_pending(&self, f: &mut impl FnMut(DropTicket)) -> usize {
      self.inbox.state.fetch_and(!PENDING_BIT, Ordering::SeqCst);
      let mut cnt = 0;
      while let Some(ticket) = self.inbox.ticket_queue.try_pop() {
        cnt += 1;
        f(ticket);
      }
      cnt
    }
  }

  impl Default for WakeDrainQueue {
    #[inline]
    fn default() -> Self {
      Self::new()
    }
  }

  impl WakeSink for WakeDrainQueue {
    type Return = WakeReturn;

    #[inline]
    fn drop_return(&self) -> WakeReturn {
      WakeReturn {
        inbox: self.inbox,
        epoch: self.epoch,
      }
    }

    fn drain_ticket_li(&self, mut f: impl FnMut(DropTicket)) -> usize {
      // Fast path: no producer has published a ticket since the last clear, so
      // the queue cannot hold anything and the clearing RMW can be skipped.
      // `WakeReturn::send_ticket` pushes into `ticket_queue`, then sets
      // `PENDING_BIT` with a SeqCst `fetch_or`; only the producer that flips the
      // bit 0 -> 1 wakes the hook. A clear reading here therefore means the
      // producer either has not set the bit yet (it will, and wake us) or was
      // already drained.
      if !self.has_pending() {
        return 0;
      }
      self.drain_pending(&mut f)
    }

    #[inline]
    fn has_pending(&self) -> bool {
      (self.inbox.state.load(Ordering::Acquire) & PENDING_BIT) != 0
    }
  }

  impl Drop for WakeDrainQueue {
    fn drop(&mut self) {
      self.inbox.state.fetch_or(CLOSED_BIT, Ordering::SeqCst);
      // Wait until every producer that observed the open generation finished,
      // including the hook call it was about to make. Only then is it safe to
      // release the retired hooks and recycle the inbox. The wait yields the
      // thread past the spin budget and is bounded: a producer stuck in user code
      // inside `hook.wake()` must not hang executor teardown forever.
      let mut backoff = Backoff::new();
      let mut settled = false;
      for _ in 0..SENDER_WAIT_STEP {
        if (self.inbox.state.load(Ordering::Acquire) & !STATE_FLAG_MASK) == 0 {
          settled = true;
          break;
        }
        backoff.snooze();
      }
      if settled {
        self.inbox.state.fetch_and(!PENDING_BIT, Ordering::Release);
        let retired = self.inbox.hook.close();
        // No sender holds a hook pointer any more, so the hooks drop safely. Each
        // destructor is contained on its own, so one panicking hook cannot leak
        // the rest of the list or unwind through `Executor::drop`.
        for hook in retired {
          let _ = guard_unwind(|| drop(hook));
        }
      }
      // A straggling producer may still be reading a hook box or counting itself
      // in `state`, so the retired hooks are leaked rather than freed and the
      // inbox stays out of the recycle pool in that case. Keeping it closed for
      // this generation is what stops a ticket that arrives later from landing in
      // the queue of a newer owner: the generation check refuses it, and the
      // sender releases what it owns.
      while let Some(ticket) = self.inbox.ticket_queue.try_pop() {
        // SAFETY: the sink only exists on the owner core thread, and a producer
        // that is still mid-push only appends to the same lock-free queue.
        unsafe { ticket.exec_on_owner() };
      }
      let _ = self.inbox.ticket_queue.trim_spare();
      if settled {
        inbox_recycle(self.inbox);
      }
    }
  }
}

pub use cold_inbox::{WakeDrainQueue, WakeReturn};
pub(crate) use cold_inbox::{WakeHook, WakeHookSlot, WakeInbox};
