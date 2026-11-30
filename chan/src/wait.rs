//! Wait registries: stack-pinned async and blocking nodes, plus inline `SingleWait`.

use core::{
  cell::{Cell, UnsafeCell},
  marker::PhantomPinned,
  mem::offset_of,
  ptr::{self, NonNull},
  sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering},
  task::Waker,
};
use std::{
  thread::{self, Thread},
  thread_local,
  time::Duration,
};

use hio_queue::{CachePad, barrier, park};

#[cfg(feature = "rt")]
use crate::ui_wake::UiWakeHook;
pub use crate::wait_multi::MultiWait;
use crate::{
  bit_lock,
  sel_state::{SelHandle, SelState},
};

pub(crate) const NODE_INIT: u8 = 0;
pub(crate) const NODE_WAIT: u8 = 1;
pub(crate) const NODE_WOKEN: u8 = 2;
pub(crate) const NODE_CLOSED: u8 = 3;

/// Process-unique non-zero thread identifier cached in TLS for same-core wake detection.
#[inline]
pub(crate) fn current_tid() -> u64 {
  static NEXT_TID: AtomicU64 = AtomicU64::new(1);
  thread_local! {
    static LOCAL_TID: Cell<u64> = const { Cell::new(0) };
  }
  LOCAL_TID.with(|cell| {
    let tid = cell.get();
    if tid != 0 {
      return tid;
    }
    let next = NEXT_TID.fetch_add(1, Ordering::Relaxed);
    cell.set(next);
    next
  })
}

pub(crate) const FUTEX_PARKED: u32 = 0;
pub(crate) const FUTEX_DONE: u32 = 2;
pub(crate) const FUTEX_INIT: u32 = 3;

/// Owner still parked: a waker may still hand it the wake token.
pub(crate) const BLOCK_WAITING: u8 = 0;
/// Waker handed the token over: the owner must pass it on unless it consumes an item.
pub(crate) const BLOCK_WOKEN: u8 = 1;

/// Intrusive doubly-linked list header embedded at offset zero of every node
/// that joins a registry list.
///
/// Keeping one layout shared by async and blocking nodes lets [`LinkList`] walk
/// either node type through a single implementation.
#[repr(C)]
pub(crate) struct Link {
  pub(crate) prev: *mut Link,
  pub(crate) next: *mut Link,
  pub(crate) linked: bool,
}

impl Link {
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      prev: ptr::null_mut(),
      next: ptr::null_mut(),
      linked: false,
    }
  }
}

/// Stack-pinned blocking waiter node handed to a registry.
///
/// The waker copies the thread handle out under the registry mutex and then only
/// stores `BLOCK_WOKEN`, so no reference to this node survives that lock: the
/// owner may return as soon as it observes the state, with no second handshake.
#[repr(C)]
pub struct BlockNode {
  /// Intrusive links, touched only while the registry mutex is held.
  pub(crate) link: UnsafeCell<Link>,
  /// `BLOCK_WAITING` until a waker publishes `BLOCK_WOKEN`.
  pub(crate) state: AtomicU8,
  /// Handle unparked by the waker; copied out under the registry mutex.
  pub(crate) wake: Thread,
  _pin: PhantomPinned,
}

// SAFETY: links are mutated only under the registry mutex; `state` is atomic and
// `wake` is copied out under that mutex before the owner may leave.
unsafe impl Send for BlockNode {}
// SAFETY: concurrent access follows the registry mutex plus the `BLOCK_WOKEN`
// publish handshake above.
unsafe impl Sync for BlockNode {}

impl BlockNode {
  /// Builds an unregistered node bound to the calling thread.
  #[inline]
  pub fn new() -> Self {
    Self {
      link: UnsafeCell::new(Link::new()),
      state: AtomicU8::new(BLOCK_WAITING),
      wake: thread::current(),
      _pin: PhantomPinned,
    }
  }

  /// Prepares the node for a fresh registration; call under the registry mutex.
  #[inline]
  pub(crate) fn reset(&self) {
    self.state.store(BLOCK_WAITING, Ordering::Release);
    // SAFETY: the registry mutex is held, so no waker touches the links.
    unsafe { *self.link.get() = Link::new() };
  }

  /// `true` once a waker claimed the handoff.
  #[inline]
  pub(crate) fn woken(&self) -> bool {
    self.state.load(Ordering::Acquire) == BLOCK_WOKEN
  }

  /// Publishes the handoff a waker prepared under the registry mutex.
  #[inline]
  pub(crate) fn publish_wake(&self) {
    self.state.store(BLOCK_WOKEN, Ordering::Release);
  }
}

impl Default for BlockNode {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Uniform wake handle routing `hio_exec` tasks to 0-atomic LIFO push when on home core.
pub(crate) enum WaitHandle {
  Std(Waker),
  #[cfg(feature = "rt")]
  Hio(hio_exec::TaskWakeRef),
}

impl WaitHandle {
  #[inline]
  pub(crate) fn from_waker(waker: &Waker) -> Self {
    #[cfg(feature = "rt")]
    if let Some(twr) = hio_exec::TaskWakeRef::try_from_waker(waker) {
      return Self::Hio(twr);
    }
    Self::Std(waker.clone())
  }

  #[inline]
  pub(crate) fn will_wake(&self, waker: &Waker) -> bool {
    match self {
      Self::Std(w) => w.will_wake(waker),
      #[cfg(feature = "rt")]
      Self::Hio(twr) => twr.will_wake(waker),
    }
  }

  #[inline]
  pub(crate) fn wake(self) {
    match self {
      Self::Std(w) => w.wake(),
      #[cfg(feature = "rt")]
      Self::Hio(twr) => twr.wake(),
    }
  }
}

#[inline]
pub(crate) fn replace_wait_handle(
  slot: &mut Option<WaitHandle>,
  waker: &Waker,
) -> Option<WaitHandle> {
  match slot.as_ref() {
    Some(existing) if existing.will_wake(waker) => None,
    _ => slot.replace(WaitHandle::from_waker(waker)),
  }
}

#[inline]
pub(crate) unsafe fn node_waker(node: *mut WaitNode) -> *mut Option<WaitHandle> {
  // SAFETY: caller holds `MultiWait`'s mutex cleanly while `node` is pinned.
  unsafe { (*node).waker.get() }
}

/// Stack-pinned or future-pinned intrusive async wait node requiring zero heap allocation.
#[repr(C)]
pub struct WaitNode {
  pub(crate) link: UnsafeCell<Link>,
  pub(crate) state: AtomicU8,
  waker: UnsafeCell<Option<WaitHandle>>,
  /// Thread that registered this node, valid while it stays linked under the
  /// registry mutex.
  pub(crate) tid: Cell<u64>,
  _pin: PhantomPinned,
}

// SAFETY: `link`, `waker` and the non-atomic `tid` cell are touched only under
// `MultiWait::inner`'s mutex: `reg_async` writes `tid`, `wake_one` reads it, and
// both hold that lock; `state` uses atomic synchronization across threads.
unsafe impl Send for WaitNode {}
// SAFETY: shared access is serialized by `MultiWait::inner`'s mutex for `link`,
// `waker` and `tid`, while `state` is atomic and the `NODE_WOKEN` / `NODE_CLOSED`
// handoff is published under that mutex before the pinned owner may drop the node.
unsafe impl Sync for WaitNode {}

impl WaitNode {
  /// Creates an unlinked wait node for stack-pinned async `Future` registration.
  #[inline]
  pub const fn new_async() -> Self {
    Self {
      link: UnsafeCell::new(Link::new()),
      state: AtomicU8::new(NODE_INIT),
      waker: UnsafeCell::new(None),
      tid: Cell::new(0),
      _pin: PhantomPinned,
    }
  }

  /// Reads the current node state (`NODE_INIT`, `NODE_WAIT`, `NODE_WOKEN`, `NODE_CLOSED`).
  #[inline]
  pub fn status(&self) -> u8 {
    self.state.load(Ordering::Acquire)
  }
}

/// Node type accepted by [`LinkList`].
pub(crate) trait LinkNode: Sized {
  /// Returns the intrusive header embedded at offset zero of `node`.
  ///
  /// # Safety
  ///
  /// `node` must point to a live node that is pinned until it leaves the list.
  unsafe fn link(node: *mut Self) -> *mut Link;
}

impl LinkNode for WaitNode {
  #[inline]
  unsafe fn link(node: *mut Self) -> *mut Link {
    // SAFETY: forwarded from the trait contract.
    unsafe { (*node).link.get() }
  }
}

impl LinkNode for BlockNode {
  #[inline]
  unsafe fn link(node: *mut Self) -> *mut Link {
    // SAFETY: forwarded from the trait contract.
    unsafe { (*node).link.get() }
  }
}

// `LinkList` casts a node pointer to its intrusive `Link` header, so the header
// must sit at offset zero of every node type the list stores.
const _: () = assert!(offset_of!(WaitNode, link) == 0);
const _: () = assert!(offset_of!(BlockNode, link) == 0);

/// Doubly-linked FIFO of stack-pinned nodes.
///
/// Every operation is unsafe and requires the owning registry mutex: the nodes
/// live on caller stacks, so their addresses stay stable but their links are
/// only coherent while that one lock is held.
pub(crate) struct LinkList<N: LinkNode> {
  head: *mut N,
  tail: *mut N,
  len: usize,
}

impl<N: LinkNode> LinkList<N> {
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      head: ptr::null_mut(),
      tail: ptr::null_mut(),
      len: 0,
    }
  }

  /// Whether the list holds no node.
  #[inline]
  pub(crate) fn is_empty(&self) -> bool {
    self.len == 0
  }

  /// Appends `node` at the FIFO tail.
  ///
  /// # Safety
  ///
  /// The caller holds the registry mutex, `node` is pinned, and it is not
  /// linked into any list.
  pub(crate) unsafe fn push_back(&mut self, node: *mut N) {
    // SAFETY: the caller holds the mutex and `node` is pinned.
    let link = unsafe { N::link(node) };
    // SAFETY: the caller guarantees `node` is unlinked and pinned.
    unsafe {
      debug_assert!(!(*link).linked);
      (*link).prev = self.tail.cast::<Link>();
      (*link).next = ptr::null_mut();
      (*link).linked = true;
      if self.tail.is_null() {
        self.head = node;
      } else {
        // SAFETY: `tail` is linked and pinned while the mutex is held.
        (*N::link(self.tail)).next = link;
      }
    }
    self.tail = node;
    self.len += 1;
  }

  /// Removes and returns the oldest node.
  ///
  /// # Safety
  ///
  /// The caller holds the registry mutex and every linked node is pinned.
  pub(crate) unsafe fn pop_front(&mut self) -> Option<NonNull<N>> {
    let head = NonNull::new(self.head)?;
    // SAFETY: `head` is linked and pinned under the mutex.
    unsafe {
      let link = N::link(head.as_ptr());
      let next = (*link).next.cast::<N>();
      (*link).prev = ptr::null_mut();
      (*link).next = ptr::null_mut();
      (*link).linked = false;
      self.head = next;
      if next.is_null() {
        self.tail = ptr::null_mut();
      } else {
        // SAFETY: `next` is linked and pinned under the mutex.
        (*N::link(next)).prev = ptr::null_mut();
      }
    }
    self.len -= 1;
    Some(head)
  }

  /// Unlinks `node`; returns `false` when it was not linked.
  ///
  /// # Safety
  ///
  /// The caller holds the registry mutex and `node` is pinned.
  pub(crate) unsafe fn unlink(&mut self, node: *mut N) -> bool {
    // SAFETY: the caller holds the mutex and `node` is pinned.
    let link = unsafe { N::link(node) };
    // SAFETY: the caller guarantees `node` is pinned.
    unsafe {
      if !(*link).linked {
        return false;
      }
      let prev = (*link).prev.cast::<N>();
      let next = (*link).next.cast::<N>();
      if prev.is_null() {
        self.head = next;
      } else {
        // SAFETY: `prev` is linked and pinned under the mutex.
        (*N::link(prev)).next = next.cast::<Link>();
      }
      if next.is_null() {
        self.tail = prev;
      } else {
        // SAFETY: `next` is linked and pinned under the mutex.
        (*N::link(next)).prev = prev.cast::<Link>();
      }
      (*link).prev = ptr::null_mut();
      (*link).next = ptr::null_mut();
      (*link).linked = false;
    }
    self.len -= 1;
    true
  }
}

/// Abstraction over single-waiter, multi-waiter, and no-op wait registries.
pub trait WaitReg: Send + Sync + Default {
  /// Registers an async `waker` on stack-pinned `node`, replacing if already registered.
  ///
  /// Returns `false` if the registry is already closed.
  ///
  /// # Safety
  ///
  /// `node` must remain pinned and valid until unlinked via `cancel_async` or woken by this registry.
  unsafe fn reg_async(&self, node: &WaitNode, waker: &Waker) -> bool;

  /// Cancels an async wait on `node`, returning `true` if `node` was already woken and needs baton-pass.
  ///
  /// # Safety
  ///
  /// `node` must point to the `WaitNode` previously passed to `reg_async`.
  unsafe fn cancel_async(&self, node: &WaitNode) -> bool;

  /// Registers the calling thread on `node` as a blocking waiter.
  ///
  /// Returns `false` once the registry is closed.
  ///
  /// # Safety
  ///
  /// `node` must stay pinned until [`Self::finish_blocking`] returns.
  unsafe fn reg_blocking(&self, node: &BlockNode) -> bool;

  /// Parks until a wake token is handed over or `timeout` elapses.
  ///
  /// # Safety
  ///
  /// `node` must stay pinned until [`Self::finish_blocking`] returns.
  unsafe fn park_blocking(&self, node: &BlockNode, timeout: Option<Duration>);

  /// Releases the registration, `true` when a wake token must be passed on.
  ///
  /// # Safety
  ///
  /// `node` must be the one passed to [`Self::reg_blocking`] and stay pinned.
  unsafe fn finish_blocking(&self, node: &BlockNode) -> bool;

  /// Whether this registry tracks waiters (`false` for `DummyWait` unbounded TX ends).
  const TRACK_WAITER: bool;

  /// Whether this end uses the SC wake protocol (fixed at channel construction).
  ///
  /// SC mode pairs `hio_queue::barrier::sc_fence` on both sides: the hot producer
  /// fences between publishing the item and probing this registry, and the cold
  /// async waiter fences between publishing its registration and rechecking the
  /// queue. This costs a few hardware-fence cycles per message instead of the
  /// asymmetric protocol's process-wide `membarrier` / `FlushProcessWriteBuffers`
  /// flush on the waiter side, which every async park would otherwise pay.
  /// Blocking endpoints keep the asymmetric protocol. `set_sc` runs only on a
  /// fresh channel before any handle is shared.
  fn sc(&self) -> bool;

  /// Selects the wake protocol of a fresh, uniquely owned registry.
  fn set_sc(&mut self, sc: bool);

  /// Whether this end is pinned to its creating thread by a `!Send` handle.
  ///
  /// Both ends of a local channel only ever run on one thread, so program order
  /// already orders the item publish against the wait-state probe and the
  /// registration against the queue recheck. Every cross-core fence on the wake
  /// edge is then dead weight and is skipped. The flag is fixed at construction,
  /// like [`Self::sc`].
  fn local(&self) -> bool;

  /// Marks a fresh, uniquely owned registry as same-thread-only.
  fn set_local(&mut self, local: bool);

  /// Runs the producer-side fence of this end's wake protocol before a probe.
  ///
  /// Nothing to do under the asymmetric protocol, where the parked waiter pays
  /// the heavy half, and nothing for a local end, which has no peer thread.
  #[inline]
  fn wake_fence(&self) {
    if self.sc() && !self.local() {
      barrier::sc_fence();
    }
  }

  /// Closes the park registration edge before the queue recheck.
  ///
  /// SC-mode ends pair a hardware fence with the producer's `wake_fence`, the
  /// asymmetric protocol pairs a process-wide flush with the producer's
  /// `light_barrier`, and a local end skips the edge: its registration and
  /// recheck already run in program order on one thread.
  #[inline]
  fn park_edge(&self) {
    if self.local() {
      return;
    }
    if self.sc() {
      barrier::sc_fence();
    } else {
      barrier::heavy_barrier();
    }
  }

  /// Returns `true` if a waiting thread, task, or selector may be present (unlocked fast check).
  ///
  /// Implementations run `light_barrier` and load the state with `Acquire`. The
  /// caller has just published its item, and the parked waiter closes the
  /// Dekker edge with a `heavy_barrier`, so the hot probe needs no `mfence`.
  fn has_waiter(&self) -> bool;

  /// Wakes at most one waiter and notifies registered selectors.
  ///
  /// Returns `None` when nothing was waiting, `Some(true)` when a home-core
  /// task was woken, or `Some(false)` for any remote, blocking, or selector wake.
  fn wake_one(&self) -> Option<bool>;

  /// Wakes up to `cnt` waiters after a batch freed or delivered that many slots.
  ///
  /// The fan-out is capped: each woken peer re-probes the queue and forwards
  /// the baton on its next miss, so waking more than a handful per batch would
  /// only add lock acquisitions and syscalls.
  #[inline]
  fn wake_many(&self, cnt: usize) {
    for _ in 0..cnt.min(WAKE_FANOUT_MAX) {
      let _ = self.wake_one();
    }
  }

  /// Installs a `Select` / `Multiplex` readiness hook.
  ///
  /// A bound hook costs its senders nothing until [`Self::arm_sel`].
  fn add_sel(&self, sel: SelHandle);

  /// Removes any selector hooks matching `state_ptr`.
  fn remove_sel(&self, state_ptr: *const SelState);

  /// Marks the bound selector as about to wait, so `has_waiter` reports it.
  fn arm_sel(&self);

  /// Marks the bound selector as polling again, the mirror of [`Self::arm_sel`].
  fn disarm_sel(&self);

  /// Marks this end closed and wakes every waiter and selector.
  fn close(&self);

  /// Returns `true` once `close` has been called on this registry.
  fn is_closed(&self) -> bool;

  /// Binds a coalesced UI wake hook onto this registry (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  fn set_ui_hook(&self, hook: UiWakeHook);

  /// Arms the bound UI gate before the park fence and queue recheck (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  fn arm_ui(&self);

  /// Resets the bound UI gate back to `UI_IDLE` when draining (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  fn reset_ui(&self);
}

/// Upper bound on peers woken by one batch operation.
const WAKE_FANOUT_MAX: usize = 8;

const SW_KIND_MASK: u8 = 0b0000_0011;
const SW_EMPTY: u8 = 0;
const SW_FUTEX: u8 = 1;
const SW_ASYNC: u8 = 2;
const SW_SEL_BIT: u8 = 0b0000_0100;
const SW_CLOSED_BIT: u8 = 0b0000_1000;
const SW_UI_BIT: u8 = 0b0001_0000;
/// A waker already consumed the current async registration.
///
/// `wake_one` publishes it together with the cleared kind bits, so the woken
/// owner can cancel without taking [`SW_LOCK_BIT`]: the slot it would empty is
/// already empty and the state it would publish is already published. Mirrors
/// `MultiWait`'s `NODE_WOKEN` fast path.
///
/// The token is sticky: no path clears it, because clearing it would need a
/// lock-free read-modify-write on the hot word of every woken cancel. It never
/// reports a stale wake because the fast path also requires the kind bits, the
/// closed bit and the lock bit to be clear, and the only transition that
/// empties those under this registry is a `wake_one` that took this
/// registration's waker out of the slot. A block that assumes the token was
/// cleared on re-registration, and drops that kind check, re-reports a wake.
const SW_WOKEN_BIT: u8 = 0b0010_0000;
const SW_LOCK_BIT: u8 = 0b1000_0000;

/// Cold half of [`SingleWait`]: park word, async waker, selector and UI hooks.
///
/// Only a parked waiter, a waking producer, or an armed selector touches these
/// slots, so they sit on a line of their own behind the hot `state` probe.
struct SingleWaitWake {
  futex: AtomicU32,
  waker: UnsafeCell<Option<WaitHandle>>,
  tid: UnsafeCell<u64>,
  sel: UnsafeCell<Option<SelHandle>>,
  #[cfg(feature = "rt")]
  ui_hook: UnsafeCell<Option<UiWakeHook>>,
}

/// Hot line of [`SingleWait`]: the probe word and the wake-protocol mode.
///
/// Both fields share one padded line so the per-message probe never touches a
/// second line just to learn the protocol mode.
#[repr(C)]
struct SwHot {
  st: AtomicU8,
  sc: bool,
  local: bool,
}

/// Zero-heap-allocation registry specialized for single-producer / single-consumer ends.
///
/// # One waiter at a time
///
/// The registry holds a single waker slot, so it is only correct while at most
/// one async waiter is registered at a time. The end types carry that: a
/// channel end converts between its blocking and async halves by value
/// (`into_async` / `into_blocking`), so a `SendFut` and a blocked `send` can
/// never share this registry.
///
/// `AsyncTx::send(&self)` / `AsyncRx::recv(&self)` only borrow the end, though,
/// so two futures on the same end (`join!(tx.send(a), tx.send(b))`) would have
/// the second registration overwrite the first waker. That was already true of
/// the register/replace path and is not made worse by the woken-cancel token:
/// the slot only ever holds the latest waker, and a wake is delivered to it.
/// A caller multiplexing one end over several futures must use the multi-waiter
/// registry (`MultiWait`) instead.
#[repr(C, align(128))]
pub struct SingleWait {
  /// Hot wait-state probe read by every sender, on its own cache line.
  state: CachePad<SwHot>,
  /// Cold park word and waiter slots, on the following cache line.
  wake: CachePad<SingleWaitWake>,
}

// SAFETY: `wake` slots are serialized by `SW_LOCK_BIT` in `state`; `futex` and `state` are atomic.
unsafe impl Send for SingleWait {}
// SAFETY: `SW_LOCK_BIT` grants mutual exclusion over slots without allocation.
unsafe impl Sync for SingleWait {}

impl Default for SingleWait {
  fn default() -> Self {
    Self::new()
  }
}

impl SingleWait {
  /// Constructs an empty single-waiter registry.
  #[inline]
  pub const fn new() -> Self {
    Self {
      state: CachePad::new(SwHot {
        st: AtomicU8::new(SW_EMPTY),
        sc: false,
        local: false,
      }),
      wake: CachePad::new(SingleWaitWake {
        futex: AtomicU32::new(FUTEX_INIT),
        waker: UnsafeCell::new(None),
        tid: UnsafeCell::new(0),
        sel: UnsafeCell::new(None),
        #[cfg(feature = "rt")]
        ui_hook: UnsafeCell::new(None),
      }),
    }
  }

  #[inline]
  fn lock_state(&self) -> u8 {
    bit_lock::lock_bit(&self.state.st, SW_LOCK_BIT)
  }

  /// Drops the lock and publishes an ordinary state transition.
  #[inline]
  fn unlock_state(&self, val: u8) {
    bit_lock::unlock_store(&self.state.st, SW_LOCK_BIT, val);
  }

  /// Drops the lock and publishes a registration a waker must see before it rechecks.
  ///
  /// `Release`, paired with the waiter-side closing edge: `sc_fence` on SC-mode
  /// channels (where the producer runs the matching `sc_fence`) or `heavy_barrier`
  /// under the asymmetric membarrier protocol with the producer's `light_barrier`.
  #[inline]
  fn publish_state(&self, val: u8) {
    self.state.st.store(val & !SW_LOCK_BIT, Ordering::Release);
  }
}

impl WaitReg for SingleWait {
  unsafe fn reg_async(&self, node: &WaitNode, waker: &Waker) -> bool {
    let prev = self.lock_state();
    if (prev & SW_CLOSED_BIT) != 0 {
      self.unlock_state(prev);
      node.state.store(NODE_CLOSED, Ordering::Release);
      return false;
    }
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    let slot = unsafe { &mut *self.wake.waker.get() };
    let old = replace_wait_handle(slot, waker);
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    unsafe { *self.wake.tid.get() = current_tid() };
    node.state.store(NODE_WAIT, Ordering::Release);
    // `SW_WOKEN_BIT` is deliberately left as it is: it stays set after the woken
    // waiter cancels, and it never misleads the next cancel because the guard
    // below also requires the kind bits to be empty. Keeping the token sticky
    // means `cancel_async` needs no lock-free read-modify-write to clear it, and
    // it keeps the guard the single load-bearing condition.
    let next = (prev & !SW_KIND_MASK) | SW_ASYNC;
    self.publish_state(next);
    drop(old);
    true
  }

  unsafe fn cancel_async(&self, node: &WaitNode) -> bool {
    // A waker already consumed this registration: `wake_one` took the handle
    // out of the slot and published the cleared kind bits together with
    // `SW_WOKEN_BIT` before waking, so there is no slot to empty and no state
    // to publish. Skipping the lock here is the park-dense steady state: the
    // waiter is only ever cancelled after it was woken.
    //
    // The token is left in place: clearing it would need a lock-free RMW on the
    // hot word on every woken cancel. A sticky token never misleads, because
    // the guard below also requires the kind bits to be empty, and the only
    // transition that empties them under this registry (with `SW_CLOSED_BIT`
    // clear and no lock held) is a `wake_one` that took this registration's
    // waker out of the slot. `close` clears the kind too, hence its own check.
    let st = self.state.st.load(Ordering::Acquire);
    if (st & SW_WOKEN_BIT) != 0 && (st & (SW_LOCK_BIT | SW_KIND_MASK | SW_CLOSED_BIT)) == 0 {
      node.state.store(NODE_INIT, Ordering::Release);
      return true;
    }
    let was_armed = node.status() == NODE_WAIT;
    node.state.store(NODE_INIT, Ordering::Release);
    let prev = self.lock_state();
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    let old = unsafe { (*self.wake.waker.get()).take() };
    let next = prev & !SW_KIND_MASK;
    self.unlock_state(next);
    drop(old);
    was_armed && (prev & SW_KIND_MASK) == SW_EMPTY && (prev & SW_CLOSED_BIT) == 0
  }

  unsafe fn reg_blocking(&self, _node: &BlockNode) -> bool {
    let prev = self.lock_state();
    if (prev & SW_CLOSED_BIT) != 0 {
      self.unlock_state(prev);
      return false;
    }
    self.wake.futex.store(FUTEX_INIT, Ordering::Release);
    // A previous async wake leaves `SW_WOKEN_BIT` behind so its owner can cancel
    // without the lock. A blocking registration has no async owner to observe
    // it, and leaving it set would keep `wake_one` off the lockless
    // `fast == SW_FUTEX` path forever after a single async wake.
    let next = (prev & !(SW_KIND_MASK | SW_WOKEN_BIT)) | SW_FUTEX;
    self.publish_state(next);
    true
  }

  unsafe fn park_blocking(&self, _node: &BlockNode, timeout: Option<Duration>) {
    if self
      .wake
      .futex
      .compare_exchange(
        FUTEX_INIT,
        FUTEX_PARKED,
        Ordering::AcqRel,
        Ordering::Acquire,
      )
      .is_ok()
    {
      match timeout {
        None => park::wait(&self.wake.futex, FUTEX_PARKED),
        Some(dur) => {
          let _ = park::wait_timeout(&self.wake.futex, FUTEX_PARKED, dur);
        }
      }
    }
  }

  unsafe fn finish_blocking(&self, _node: &BlockNode) -> bool {
    let prev = self.lock_state();
    let was_woken = (prev & SW_KIND_MASK) == SW_EMPTY;
    let next = prev & !SW_KIND_MASK;
    self.unlock_state(next);
    was_woken && (prev & SW_CLOSED_BIT) == 0
  }

  const TRACK_WAITER: bool = true;

  #[inline]
  fn sc(&self) -> bool {
    self.state.sc
  }

  #[inline]
  fn set_sc(&mut self, sc: bool) {
    self.state.sc = sc;
  }

  #[inline]
  fn local(&self) -> bool {
    self.state.local
  }

  #[inline]
  fn set_local(&mut self, local: bool) {
    self.state.local = local;
  }

  #[inline]
  fn has_waiter(&self) -> bool {
    // Light half of the Dekker pair: order the caller's publish before this
    // `Acquire` probe. On SC-mode channels the caller runs `sc_fence` instead,
    // and the waiter's registration edge pairs with that same fence; under the
    // asymmetric protocol the waiter's `heavy_barrier` flushes the other half.
    // A local end has no peer thread to order against.
    if !self.state.local {
      barrier::light_barrier();
    }
    let st = self.state.st.load(Ordering::Acquire);
    (st & (SW_KIND_MASK | SW_SEL_BIT | SW_UI_BIT)) != 0
  }

  #[inline]
  fn wake_one(&self) -> Option<bool> {
    let sc = self.sc();
    let fast = self.state.st.load(Ordering::Acquire);
    if (fast & (SW_KIND_MASK | SW_SEL_BIT | SW_UI_BIT)) == 0 {
      return None;
    }
    // Lockless claim of a lone futex waiter, the common MPSC case: no selector
    // or UI hook is bound, so a single `compare_exchange` consumes the wait
    // token instead of serializing every waking producer on `SW_LOCK_BIT`.
    if fast == SW_FUTEX
      && self
        .state
        .st
        .compare_exchange(SW_FUTEX, SW_EMPTY, Ordering::AcqRel, Ordering::Acquire)
        .is_ok()
    {
      if self.wake.futex.swap(FUTEX_DONE, Ordering::AcqRel) == FUTEX_PARKED {
        park::wake_one(&self.wake.futex);
      }
      return Some(false);
    }
    let prev = self.lock_state();
    let kind = prev & SW_KIND_MASK;
    let (waker, waiter_tid) = if kind == SW_ASYNC {
      // SAFETY: `SW_LOCK_BIT` held exclusively.
      unsafe { ((*self.wake.waker.get()).take(), *self.wake.tid.get()) }
    } else {
      (None, 0)
    };
    // Take the bound selector out to notify after the unlock: `SelState::notify`
    // publishes a bit, wakes a futex and, under `rt`, runs a user wake hook, none
    // of which may run under this lock.
    let mut notify_sel = None;
    // Preserve the armed bit only when the locked state actually carried it, so
    // waking a selector-free state lands back on `SW_EMPTY` instead of leaving a
    // phantom `SW_SEL_BIT` that pins `has_waiter` on the slow path forever.
    let mut keep_sel = prev & SW_SEL_BIT;
    if (prev & SW_SEL_BIT) != 0 {
      // SAFETY: `SW_LOCK_BIT` held exclusively; the bit implies a stored handle.
      if let Some(s) = unsafe { (*self.wake.sel.get()).as_ref() } {
        if s.is_waiting() {
          notify_sel = Some(s.clone());
        }
        // Keep the armed bit while the selector is explicitly armed. `arm_all(true)`
        // sets it before `wait_blocking` / `arm_async` publish the wait state, so a
        // sender in that window must not clear it: doing so would permanently lose
        // every later wake. The selector's own `arm_all(false)` clears it.
        if !s.is_armed() {
          keep_sel = 0;
        }
      } else {
        keep_sel = 0;
      }
    }
    #[cfg(feature = "rt")]
    let ui_wake = if (prev & SW_UI_BIT) != 0 {
      // SAFETY: `SW_LOCK_BIT` held exclusively.
      unsafe {
        (*self.wake.ui_hook.get())
          .as_ref()
          .and_then(UiWakeHook::try_take_wake)
      }
    } else {
      None
    };
    let need_wake =
      kind == SW_FUTEX && self.wake.futex.swap(FUTEX_DONE, Ordering::AcqRel) == FUTEX_PARKED;
    // Leave the consumed-wake token for the woken async owner to observe. A
    // futex waiter has no node to cancel, so it must not set the bit.
    let woken = if kind == SW_ASYNC { SW_WOKEN_BIT } else { 0 };
    let next = (prev & !(SW_KIND_MASK | SW_SEL_BIT)) | keep_sel | woken;
    self.unlock_state(next);

    let mut all_local = !need_wake;
    let mut woke = need_wake;
    if need_wake {
      park::wake_one(&self.wake.futex);
    }
    if let Some(s) = notify_sel {
      all_local &= s.waiter_is_local();
      s.notify_sc(sc);
      woke = true;
    }
    if let Some(w) = waker {
      w.wake();
      all_local &= waiter_tid != 0 && waiter_tid == current_tid();
      woke = true;
    }
    #[cfg(feature = "rt")]
    if let Some(adapter) = ui_wake {
      adapter.wake_ui();
      all_local = false;
      woke = true;
    }
    woke.then_some(all_local)
  }

  /// A single-waiter registry needs one wake whatever the batch size.
  #[inline]
  fn wake_many(&self, _cnt: usize) {
    let _ = self.wake_one();
  }

  fn add_sel(&self, sel: SelHandle) {
    let sc = self.sc();
    let prev = self.lock_state();
    let closed = (prev & SW_CLOSED_BIT) != 0;
    let notify_now = if closed { Some(sel.clone()) } else { None };
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    let old = unsafe { (*self.wake.sel.get()).replace(sel) };
    // The selector stays invisible to senders until it arms itself.
    self.unlock_state(prev & !SW_SEL_BIT);
    drop(old);
    if let Some(s) = notify_now {
      s.notify_sc(sc);
    }
  }

  fn remove_sel(&self, state_ptr: *const SelState) {
    let prev = self.lock_state();
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    let old = unsafe {
      let slot = &mut *self.wake.sel.get();
      if slot.as_ref().is_some_and(|s| s.state_ptr() == state_ptr) {
        slot.take()
      } else {
        None
      }
    };
    let next = prev & !SW_SEL_BIT;
    self.unlock_state(next);
    drop(old);
  }

  fn arm_sel(&self) {
    let prev = self.lock_state();
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    let bound = unsafe { (*self.wake.sel.get()).is_some() };
    if bound {
      self.publish_state(prev | SW_SEL_BIT);
    } else {
      self.unlock_state(prev);
    }
  }

  fn disarm_sel(&self) {
    let prev = self.lock_state();
    self.unlock_state(prev & !SW_SEL_BIT);
  }

  fn close(&self) {
    let prev = self.lock_state();
    let kind = prev & SW_KIND_MASK;
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    let waker = unsafe { (*self.wake.waker.get()).take() };
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    let sel = unsafe { (*self.wake.sel.get()).clone() };
    #[cfg(feature = "rt")]
    let ui_wake = if (prev & SW_UI_BIT) != 0 {
      // SAFETY: `SW_LOCK_BIT` held exclusively.
      unsafe {
        (*self.wake.ui_hook.get())
          .as_ref()
          .and_then(UiWakeHook::try_take_wake)
      }
    } else {
      None
    };
    let need_wake =
      kind == SW_FUTEX && self.wake.futex.swap(FUTEX_DONE, Ordering::AcqRel) == FUTEX_PARKED;
    let next = (prev & !SW_KIND_MASK) | SW_CLOSED_BIT;
    self.unlock_state(next);

    if need_wake {
      park::wake_all(&self.wake.futex);
    }
    if let Some(w) = waker {
      w.wake();
    }
    if let Some(s) = sel {
      s.notify_sc(self.sc());
    }
    #[cfg(feature = "rt")]
    if let Some(adapter) = ui_wake {
      adapter.wake_ui();
    }
  }

  #[inline]
  fn is_closed(&self) -> bool {
    (self.state.st.load(Ordering::Acquire) & SW_CLOSED_BIT) != 0
  }

  #[cfg(feature = "rt")]
  fn set_ui_hook(&self, hook: UiWakeHook) {
    let prev = self.lock_state();
    let closed = (prev & SW_CLOSED_BIT) != 0;
    let notify_now = if closed { hook.try_take_wake() } else { None };
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    let old = unsafe { (*self.wake.ui_hook.get()).replace(hook) };
    self.unlock_state(prev | SW_UI_BIT);
    drop(old);
    if let Some(adapter) = notify_now {
      adapter.wake_ui();
    }
  }

  #[cfg(feature = "rt")]
  #[inline]
  fn arm_ui(&self) {
    if (self.state.st.load(Ordering::Acquire) & SW_UI_BIT) == 0 {
      return;
    }
    let prev = self.lock_state();
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    if let Some(hook) = unsafe { (*self.wake.ui_hook.get()).as_ref() } {
      hook.arm();
    }
    self.unlock_state(prev);
  }

  #[cfg(feature = "rt")]
  #[inline]
  fn reset_ui(&self) {
    if (self.state.st.load(Ordering::Acquire) & SW_UI_BIT) == 0 {
      return;
    }
    let prev = self.lock_state();
    // SAFETY: `SW_LOCK_BIT` held exclusively.
    if let Some(hook) = unsafe { (*self.wake.ui_hook.get()).as_ref() } {
      hook.reset_idle();
    }
    self.unlock_state(prev);
  }
}

/// Zero-waiter registry for unbounded channel senders that never block on capacity.
#[derive(Default)]
pub struct DummyWait {
  closed: AtomicBool,
}

impl DummyWait {
  /// Constructs an open dummy registry.
  #[inline]
  pub const fn new() -> Self {
    Self {
      closed: AtomicBool::new(false),
    }
  }
}

impl WaitReg for DummyWait {
  unsafe fn reg_async(&self, node: &WaitNode, _waker: &Waker) -> bool {
    !self.is_closed() || {
      node.state.store(NODE_CLOSED, Ordering::Release);
      false
    }
  }

  unsafe fn cancel_async(&self, _node: &WaitNode) -> bool {
    false
  }

  unsafe fn reg_blocking(&self, _node: &BlockNode) -> bool {
    !self.is_closed()
  }

  unsafe fn park_blocking(&self, _node: &BlockNode, _timeout: Option<Duration>) {}

  unsafe fn finish_blocking(&self, _node: &BlockNode) -> bool {
    false
  }

  const TRACK_WAITER: bool = false;

  #[inline]
  fn sc(&self) -> bool {
    false
  }

  #[inline]
  fn set_sc(&mut self, _sc: bool) {}

  #[inline]
  fn local(&self) -> bool {
    false
  }

  #[inline]
  fn set_local(&mut self, _local: bool) {}

  #[inline]
  fn has_waiter(&self) -> bool {
    false
  }

  #[inline]
  fn wake_one(&self) -> Option<bool> {
    None
  }

  #[inline]
  fn wake_many(&self, _cnt: usize) {}

  #[inline]
  fn add_sel(&self, _sel: SelHandle) {}

  #[inline]
  fn remove_sel(&self, _state_ptr: *const SelState) {}

  #[inline]
  fn arm_sel(&self) {}

  #[inline]
  fn disarm_sel(&self) {}

  #[inline]
  fn close(&self) {
    self.closed.store(true, Ordering::Release);
  }

  #[inline]
  fn is_closed(&self) -> bool {
    self.closed.load(Ordering::Acquire)
  }

  #[cfg(feature = "rt")]
  #[inline]
  fn set_ui_hook(&self, _hook: UiWakeHook) {}

  #[cfg(feature = "rt")]
  #[inline]
  fn arm_ui(&self) {}

  #[cfg(feature = "rt")]
  #[inline]
  fn reset_ui(&self) {}
}

#[cfg(test)]
mod test {
  use core::task::Waker;

  use super::*;

  /// A blocking registration must clear the async wake token, otherwise the
  /// lockless `fast == SW_FUTEX` path stays off for the rest of the channel.
  #[test]
  fn blocking_registration_clears_stale_async_token() {
    let reg = SingleWait::new();
    let wait = WaitNode::new_async();
    // SAFETY: both nodes live on this stack frame until the test returns.
    unsafe {
      assert!(reg.reg_async(&wait, Waker::noop()));
      assert!(reg.wake_one().is_some());
      let _ = reg.cancel_async(&wait);
      let block = BlockNode::new();
      assert!(reg.reg_blocking(&block));
      assert_eq!(
        reg.state.st.load(Ordering::Acquire),
        SW_FUTEX,
        "the stale SW_WOKEN_BIT must not survive a blocking registration"
      );
      assert_eq!(reg.wake_one(), Some(false));
      assert_eq!(reg.state.st.load(Ordering::Acquire), SW_EMPTY);
    }
  }
}
