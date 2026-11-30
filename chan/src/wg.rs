//! Single-word packed Futex + async `WaitGroup` and zero-allocation `InlineWaitGroup`.

use core::{
  cell::Cell,
  future::poll_fn,
  mem,
  ops::Deref,
  ptr::NonNull,
  sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering},
  task::{Poll, Waker},
  time::Duration,
};
#[cfg(feature = "rt")]
use std::sync::Arc;
use std::time::Instant;

use hio_queue::{Backoff, barrier, park};

#[cfg(feature = "rt")]
use crate::rt::wait_wheel;
#[cfg(feature = "rt")]
use crate::stream::race_timer;
#[cfg(feature = "rt")]
use crate::ui_wake::{ChanUiGate, UiWakeHook};
use crate::{shared::deadline_after, wait::WaitHandle};

/// Mutex used by the wait-group waker lists.
///
/// Native builds use the parking-lot lock. Miri rejects the parking-lot slow
/// path under strict provenance, and a contended registration list would reach
/// it, so the interpreter uses a tiny spin lock with the same API instead.
#[cfg(not(miri))]
type WgMutex<T> = parking_lot::Mutex<T>;

#[cfg(miri)]
struct WgMutex<T> {
  locked: core::sync::atomic::AtomicBool,
  value: core::cell::UnsafeCell<T>,
}

#[cfg(miri)]
// SAFETY: the spin lock grants one mutable borrow of `value` at a time.
unsafe impl<T: Send> Sync for WgMutex<T> {}

#[cfg(miri)]
impl<T> WgMutex<T> {
  #[inline]
  const fn new(value: T) -> Self {
    Self {
      locked: core::sync::atomic::AtomicBool::new(false),
      value: core::cell::UnsafeCell::new(value),
    }
  }

  #[inline]
  fn lock(&self) -> WgGuard<'_, T> {
    while self
      .locked
      .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
      .is_err()
    {
      core::hint::spin_loop();
    }
    WgGuard { owner: self }
  }
}

#[cfg(miri)]
struct WgGuard<'a, T> {
  owner: &'a WgMutex<T>,
}

#[cfg(miri)]
impl<T> Deref for WgGuard<'_, T> {
  type Target = T;

  #[inline]
  fn deref(&self) -> &T {
    // SAFETY: the guard holds the spin lock, so no other borrow exists.
    unsafe { &*self.owner.value.get() }
  }
}

#[cfg(miri)]
impl<T> core::ops::DerefMut for WgGuard<'_, T> {
  #[inline]
  fn deref_mut(&mut self) -> &mut T {
    // SAFETY: the guard holds the spin lock, so this is the only borrow.
    unsafe { &mut *self.owner.value.get() }
  }
}

#[cfg(miri)]
impl<T> Drop for WgGuard<'_, T> {
  #[inline]
  fn drop(&mut self) {
    self.owner.locked.store(false, Ordering::Release);
  }
}

const WG_SHIFT: u32 = 3;
const WG_UNIT: usize = 1 << WG_SHIFT;
const WG_FUTEX_BIT: usize = 1 << 0;
const WG_ASYNC_BIT: usize = 1 << 1;
const WG_WAIT_MASK: usize = WG_FUTEX_BIT | WG_ASYNC_BIT;

const WGI_GUARD_SHIFT: u32 = 3;
const WGI_GUARD_UNIT: u64 = 1 << WGI_GUARD_SHIFT;
const WGI_OWNER_SHIFT: u32 = 33;
const WGI_OWNER_UNIT: u64 = 1 << WGI_OWNER_SHIFT;
const WGI_GUARD_MASK: u64 = (WGI_OWNER_UNIT - 1) & !((1u64 << WGI_GUARD_SHIFT) - 1);
const WGI_FUTEX_BIT: u64 = 1 << 0;
const WGI_ASYNC_BIT: u64 = 1 << 1;
const WGI_UI_BIT: u64 = 1 << 2;
const WGI_WAIT_MASK: u64 = WGI_FUTEX_BIT | WGI_ASYNC_BIT;
const WGI_ANY_WAIT_MASK: u64 = WGI_WAIT_MASK | WGI_UI_BIT;

/// Owns exactly one entry in a shared wait list for the lifetime of one future.
///
/// A cancelled async wait must not leave a stale waker behind: the list is
/// shared by every waiter, so a later `wake_all_waiter` would otherwise wake a
/// task that no longer waits. Re-registration first drops the guard's previous
/// entry, so at most one handle per future exists even when the executor hands
/// out a different waker on each poll.
struct WgWaiter<'a> {
  waker_li: &'a WgMutex<Vec<WaitHandle>>,
  waker: Cell<Option<Waker>>,
}

impl<'a> WgWaiter<'a> {
  #[inline]
  fn new(waker_li: &'a WgMutex<Vec<WaitHandle>>) -> Self {
    Self {
      waker_li,
      waker: Cell::new(None),
    }
  }

  /// Replaces this guard's list entry with `waker`; call under the list lock.
  #[inline]
  fn remember(&self, waker_li: &mut Vec<WaitHandle>, waker: &Waker) {
    if let Some(prev) = self.waker.take()
      && let Some(pos) = waker_li.iter().position(|handle| handle.will_wake(&prev))
    {
      waker_li.swap_remove(pos);
    }
    waker_li.push(WaitHandle::from_waker(waker));
    self.waker.set(Some(waker.clone()));
  }
}

impl Drop for WgWaiter<'_> {
  fn drop(&mut self) {
    if let Some(waker) = self.waker.take() {
      let mut guard = self.waker_li.lock();
      if let Some(pos) = guard.iter().position(|handle| handle.will_wake(&waker)) {
        guard.swap_remove(pos);
      }
    }
  }
}

/// Zero-heap-allocation embeddable wait group waking waiters once `active <= THRESHOLD`.
pub struct InlineWaitGroup<const THRESHOLD: usize = 0> {
  state: AtomicUsize,
  futex: AtomicU32,
  waker_li: WgMutex<Vec<WaitHandle>>,
}

impl<const THRESHOLD: usize> Default for InlineWaitGroup<THRESHOLD> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<const THRESHOLD: usize> InlineWaitGroup<THRESHOLD> {
  /// Constructs an empty inline wait group with zero active guards.
  #[inline]
  pub const fn new() -> Self {
    Self {
      state: AtomicUsize::new(0),
      futex: AtomicU32::new(0),
      waker_li: WgMutex::new(Vec::new()),
    }
  }

  /// Increments the active count by `delta`.
  #[inline]
  pub fn add(&self, delta: usize) {
    if delta == 0 {
      return;
    }
    self.state.fetch_add(delta * WG_UNIT, Ordering::Relaxed);
  }

  /// Decrements the active count by `1`, waking waiters if count reaches `<= THRESHOLD`.
  #[inline]
  pub fn done(&self) {
    self.done_many(1);
  }

  /// Decrements the active count by `delta`, waking waiters if remaining count `<= THRESHOLD`.
  #[inline]
  pub fn done_many(&self, delta: usize) {
    if delta == 0 {
      return;
    }
    let prev = self.state.fetch_sub(delta * WG_UNIT, Ordering::AcqRel);
    let prev_cnt = prev >> WG_SHIFT;
    debug_assert!(prev_cnt >= delta, "WaitGroup count underflow");
    if prev_cnt - delta <= THRESHOLD {
      // Count and waiter bits share `state`, so coherence alone closes the wake
      // edge: a waiter that missed this decrement is ordered after it, and its
      // own readiness recheck then observes the new count. No fence is needed.
      if (self.state.load(Ordering::Acquire) & WG_WAIT_MASK) != 0 {
        self.wake_all_waiter();
      }
    }
  }

  /// Current active guard count.
  #[inline]
  pub fn cnt(&self) -> usize {
    self.state.load(Ordering::Acquire) >> WG_SHIFT
  }

  /// Returns `true` when active count is already `<= THRESHOLD`.
  #[inline]
  pub fn is_ready(&self) -> bool {
    self.cnt() <= THRESHOLD
  }

  fn wake_all_waiter(&self) {
    let mut guard = self.waker_li.lock();
    let prev = self.state.fetch_and(!WG_WAIT_MASK, Ordering::AcqRel);
    let wake_li = if (prev & WG_ASYNC_BIT) != 0 {
      mem::take(&mut *guard)
    } else {
      Vec::new()
    };
    drop(guard);

    if (prev & WG_FUTEX_BIT) != 0 {
      self.futex.store(1, Ordering::Release);
      park::wake_all(&self.futex);
    }
    for w in wake_li {
      w.wake();
    }
  }

  /// Blocks the calling thread until active count falls to `<= THRESHOLD`.
  pub fn wait(&self) {
    let _ = self.wait_deadline(None);
  }

  /// Blocks for at most `dur` until active count falls to `<= THRESHOLD`; returns `false` on timeout.
  pub fn wait_timeout(&self, dur: Duration) -> bool {
    self.wait_deadline(Some(deadline_after(Instant::now(), dur)))
  }

  fn wait_deadline(&self, deadline: Option<Instant>) -> bool {
    if self.is_ready() {
      return true;
    }
    let mut backoff = Backoff::new();
    while !backoff.is_done() {
      backoff.snooze();
      if self.is_ready() {
        return true;
      }
    }

    loop {
      if let Some(dl) = deadline
        && Instant::now() >= dl
      {
        return self.is_ready();
      }
      self.futex.store(0, Ordering::Release);
      self.state.fetch_or(WG_FUTEX_BIT, Ordering::AcqRel);
      // Cold parking edge: order the registration before the recheck.
      barrier::park_fence();
      if self.is_ready() {
        // Leave `WG_FUTEX_BIT` to `wake_all_waiter`: other threads may still be
        // parked, and clearing the shared bit here would make every later
        // `done_many` skip their wake.
        return true;
      }
      match deadline {
        None => park::wait(&self.futex, 0),
        Some(dl) => {
          let now = Instant::now();
          if now >= dl {
            // Same rule on timeout: the bit is shared by every waiter.
            return self.is_ready();
          }
          let _ = park::wait_timeout(&self.futex, 0, dl - now);
        }
      }
      if self.is_ready() {
        return true;
      }
    }
  }

  /// Awaits asynchronously with zero heap allocation when uncontended until active count falls to `<= THRESHOLD`.
  pub async fn wait_async(&self) {
    let waiter = WgWaiter::new(&self.waker_li);
    poll_fn(|cx| {
      if self.is_ready() {
        return Poll::Ready(());
      }
      {
        let mut guard = self.waker_li.lock();
        waiter.remember(&mut guard, cx.waker());
        self.state.fetch_or(WG_ASYNC_BIT, Ordering::AcqRel);
      }
      // Cold parking edge: order the registration before the recheck.
      barrier::park_fence();
      if self.is_ready() {
        // The count already dropped, so every queued waiter is runnable: wake
        // them instead of dropping their wakers. `WG_ASYNC_BIT` stays set until
        // `wake_all_waiter` clears it, because peers may still be registered.
        let wake_li = mem::take(&mut *self.waker_li.lock());
        for w in wake_li {
          w.wake();
        }
        return Poll::Ready(());
      }
      Poll::Pending
    })
    .await;
  }

  /// Races async completion against `hio_exec`'s timing wheel (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  pub async fn wait_timeout_async(&self, dur: Duration) -> bool {
    race_timer(
      self.wait_async(),
      wait_wheel(dur),
      |()| true,
      |_| self.is_ready(),
    )
    .await
  }
}

struct WaitGroupInner<T> {
  state: AtomicU64,
  threshold: AtomicUsize,
  futex: AtomicU32,
  waker_li: WgMutex<Vec<WaitHandle>>,
  #[cfg(feature = "rt")]
  ui_hook: WgMutex<Option<UiWakeHook>>,
  data: T,
}

impl<T> WaitGroupInner<T> {
  #[cold]
  #[inline(never)]
  fn wake_if_ready(&self, cnt: usize) {
    if cnt <= self.threshold.load(Ordering::Acquire) {
      // `SeqCst` probe: the threshold update publishes with `SeqCst`, and the
      // waiter's registration is a `SeqCst` RMW on `state`, so the pair closes
      // the wake edge without a standalone fence.
      if (self.state.load(Ordering::SeqCst) & WGI_ANY_WAIT_MASK) == 0 {
        return;
      }
      let (prev, wake_li) = {
        let mut guard = self.waker_li.lock();
        let prev = self.state.fetch_and(!WGI_WAIT_MASK, Ordering::AcqRel);
        let wake_li = if (prev & WGI_ASYNC_BIT) != 0 {
          mem::take(&mut *guard)
        } else {
          Vec::new()
        };
        (prev, wake_li)
      };
      if (prev & WGI_FUTEX_BIT) != 0 {
        self.futex.store(1, Ordering::Release);
        park::wake_all(&self.futex);
      }
      for w in wake_li {
        w.wake();
      }
      #[cfg(feature = "rt")]
      if (prev & WGI_UI_BIT) != 0 {
        let adapter = self
          .ui_hook
          .lock()
          .as_ref()
          .and_then(UiWakeHook::try_take_wake);
        if let Some(a) = adapter {
          a.wake_ui();
        }
      }
    }
  }
}

/// Shareable blocking and async wait group with shared context `T` and dynamic threshold control.
///
/// Packs wait bits, guard count, and owner count in a single `AtomicU64`, so [`WaitGroup::guard`]
/// and guard drops execute one atomic update without separate `Arc` refcount RMWs.
pub struct WaitGroup<T = ()> {
  ptr: NonNull<WaitGroupInner<T>>,
}

// SAFETY: `WaitGroupInner<T>` synchronizes shared references across threads via `AtomicU64` and `Mutex`.
unsafe impl<T: Send + Sync> Send for WaitGroup<T> {}
// SAFETY: `&WaitGroup<T>` only touches synchronization primitives and shared `&T`.
unsafe impl<T: Send + Sync> Sync for WaitGroup<T> {}

impl WaitGroup<()> {
  /// Creates a wait group with unit context and threshold `0`.
  #[inline]
  pub fn new() -> Self {
    Self::with_threshold((), 0)
  }
}

impl Default for WaitGroup<()> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<T> WaitGroup<T> {
  /// Creates a wait group carrying shared state `data` with threshold `0`.
  #[inline]
  pub fn with_data(data: T) -> Self {
    Self::with_threshold(data, 0)
  }

  /// Creates a wait group carrying `data` that wakes when active count drops to `<= threshold`.
  pub fn with_threshold(data: T, threshold: usize) -> Self {
    // SAFETY: `Box::into_raw` transfers ownership to the pointer, which the
    // group's Drop later reconstructs; the box never aliases.
    let ptr = unsafe {
      NonNull::new_unchecked(Box::into_raw(Box::new(WaitGroupInner {
        state: AtomicU64::new(WGI_OWNER_UNIT),
        threshold: AtomicUsize::new(threshold),
        futex: AtomicU32::new(0),
        waker_li: WgMutex::new(Vec::new()),
        #[cfg(feature = "rt")]
        ui_hook: WgMutex::new(None),
        data,
      })))
    };
    Self { ptr }
  }

  #[inline(always)]
  fn inner(&self) -> &WaitGroupInner<T> {
    // SAFETY: live `WaitGroup` contributes `WGI_OWNER_UNIT` keeping `self.ptr` valid.
    unsafe { self.ptr.as_ref() }
  }

  /// Spawns an RAII [`WaitGuard`] incrementing active count by `1`.
  #[inline]
  pub fn guard(&self) -> WaitGuard<T> {
    self
      .inner()
      .state
      .fetch_add(WGI_GUARD_UNIT, Ordering::Relaxed);
    WaitGuard { ptr: self.ptr }
  }

  /// Dynamically adjusts the concurrency threshold, waking waiters immediately if newly satisfied.
  #[inline]
  pub fn set_threshold(&self, threshold: usize) {
    let inner = self.inner();
    // `SeqCst`: the threshold change is the publication paired with the wake probe.
    inner.threshold.store(threshold, Ordering::SeqCst);
    inner.wake_if_ready(self.cnt());
  }

  /// Current dynamic threshold value.
  #[inline]
  pub fn threshold(&self) -> usize {
    self.inner().threshold.load(Ordering::Acquire)
  }

  /// Current active guard count.
  #[inline]
  pub fn cnt(&self) -> usize {
    ((self.inner().state.load(Ordering::Acquire) & WGI_GUARD_MASK) >> WGI_GUARD_SHIFT) as usize
  }

  /// Returns `true` when active count is already `<= threshold`.
  #[inline]
  pub fn is_ready(&self) -> bool {
    self.cnt() <= self.threshold()
  }

  /// Shared reference to embedded context `T`.
  #[inline]
  pub fn data(&self) -> &T {
    &self.inner().data
  }

  /// Blocks until active count drops to `<= threshold`.
  pub fn wait(&self) {
    let _ = self.wait_deadline(None);
  }

  /// Blocks for at most `dur` until active count drops to `<= threshold`.
  pub fn wait_timeout(&self, dur: Duration) -> bool {
    self.wait_deadline(Some(deadline_after(Instant::now(), dur)))
  }

  fn wait_deadline(&self, deadline: Option<Instant>) -> bool {
    if self.is_ready() {
      return true;
    }
    let inner = self.inner();
    loop {
      if let Some(dl) = deadline
        && Instant::now() >= dl
      {
        return self.is_ready();
      }
      inner.futex.store(0, Ordering::Release);
      // `SeqCst`: the wait registration paired with the `SeqCst` wake probe.
      inner.state.fetch_or(WGI_FUTEX_BIT, Ordering::SeqCst);
      // Cold parking edge: order the registration before the recheck.
      barrier::park_fence();
      if self.is_ready() {
        // Never clear the shared `WGI_FUTEX_BIT` here: peers may still be
        // parked, and only `wake_if_ready`/`wake_all_waiter` may drop the bit
        // after waking them.
        return true;
      }
      match deadline {
        None => park::wait(&inner.futex, 0),
        Some(dl) => {
          let now = Instant::now();
          if now >= dl {
            return self.is_ready();
          }
          let _ = park::wait_timeout(&inner.futex, 0, dl - now);
        }
      }
      if self.is_ready() {
        return true;
      }
    }
  }

  /// Awaits asynchronously until active count falls to `<= threshold`.
  pub async fn wait_async(&self) {
    let inner = self.inner();
    let waiter = WgWaiter::new(&inner.waker_li);
    poll_fn(|cx| {
      if self.is_ready() {
        #[cfg(feature = "rt")]
        if (inner.state.load(Ordering::Acquire) & WGI_UI_BIT) != 0
          && let Some(hook) = inner.ui_hook.lock().as_ref()
        {
          hook.reset_idle();
        }
        return Poll::Ready(());
      }
      {
        let mut guard = inner.waker_li.lock();
        waiter.remember(&mut guard, cx.waker());
        #[cfg(feature = "rt")]
        if (inner.state.load(Ordering::Acquire) & WGI_UI_BIT) != 0
          && let Some(hook) = inner.ui_hook.lock().as_ref()
        {
          hook.arm();
        }
        // `SeqCst`: the wait registration paired with the `SeqCst` wake probe.
        inner.state.fetch_or(WGI_ASYNC_BIT, Ordering::SeqCst);
      }
      // Cold parking edge: order the registration before the recheck.
      barrier::park_fence();
      if self.is_ready() {
        // The count already dropped: wake every registered waiter instead of
        // dropping its waker. The shared `WGI_ASYNC_BIT` stays set because
        // peers may still be registered; `wake_if_ready` clears it.
        let wake_li = mem::take(&mut *inner.waker_li.lock());
        for w in wake_li {
          w.wake();
        }
        #[cfg(feature = "rt")]
        if (inner.state.load(Ordering::Acquire) & WGI_UI_BIT) != 0
          && let Some(hook) = inner.ui_hook.lock().as_ref()
        {
          hook.reset_idle();
        }
        return Poll::Ready(());
      }
      Poll::Pending
    })
    .await;
  }

  /// Races async wait against `hio_exec`'s timing wheel (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  pub async fn wait_timeout_async(&self, dur: Duration) -> bool {
    race_timer(
      self.wait_async(),
      wait_wheel(dur),
      |()| true,
      |_| self.is_ready(),
    )
    .await
  }

  /// Binds a coalesced UI wake adapter notified once active count drops to `<= threshold`.
  #[cfg(feature = "rt")]
  pub fn bind_ui_wake<A: hio_trait::UiWakeAdapter + 'static>(&self, adapter: A) -> Arc<ChanUiGate> {
    let (hook, gate) = UiWakeHook::new(adapter);
    let wake_now = if self.is_ready() {
      hook.try_take_wake()
    } else {
      None
    };
    let inner = self.inner();
    *inner.ui_hook.lock() = Some(hook);
    inner.state.fetch_or(WGI_UI_BIT, Ordering::Release);
    if let Some(a) = wake_now {
      a.wake_ui();
    }
    gate
  }
}

impl<T> Clone for WaitGroup<T> {
  #[inline]
  fn clone(&self) -> Self {
    self
      .inner()
      .state
      .fetch_add(WGI_OWNER_UNIT, Ordering::Relaxed);
    Self { ptr: self.ptr }
  }
}

impl<T> Drop for WaitGroup<T> {
  #[inline]
  fn drop(&mut self) {
    let prev = self
      .inner()
      .state
      .fetch_sub(WGI_OWNER_UNIT, Ordering::AcqRel);
    if (prev >> WGI_OWNER_SHIFT) == 1 && (prev & WGI_GUARD_MASK) == 0 {
      // SAFETY: this was the last `WaitGroup` owner and zero `WaitGuard`s exist.
      unsafe { drop(Box::from_raw(self.ptr.as_ptr())) };
    }
  }
}

/// RAII active task guard tied to a [`WaitGroup<T>`].
pub struct WaitGuard<T = ()> {
  ptr: NonNull<WaitGroupInner<T>>,
}

// SAFETY: `WaitGuard` keeps `WaitGroupInner<T>` alive via `WGI_GUARD_UNIT` and accesses `&T`.
unsafe impl<T: Send + Sync> Send for WaitGuard<T> {}
// SAFETY: `&WaitGuard<T>` only reads shared `&T`.
unsafe impl<T: Send + Sync> Sync for WaitGuard<T> {}

impl<T> WaitGuard<T> {
  #[inline(always)]
  fn inner(&self) -> &WaitGroupInner<T> {
    // SAFETY: live `WaitGuard` contributes `WGI_GUARD_UNIT` keeping `self.ptr` valid.
    unsafe { self.ptr.as_ref() }
  }

  /// Shared reference to embedded context `T`.
  #[inline]
  pub fn data(&self) -> &T {
    &self.inner().data
  }

  #[cold]
  #[inline(never)]
  unsafe fn drop_slow(ptr: NonNull<WaitGroupInner<T>>, prev: u64) {
    // SAFETY: caller held `WGI_GUARD_UNIT` prior to `fetch_sub`, so either waiters exist while
    // `&WaitGroup` holds an owner ref or `owners == 0 && new_guards == 0` makes this last owner.
    let inner = unsafe { ptr.as_ref() };
    let new_cnt = ((prev & WGI_GUARD_MASK) >> WGI_GUARD_SHIFT) as usize - 1;
    if (prev & WGI_ANY_WAIT_MASK) != 0 {
      inner.wake_if_ready(new_cnt);
    }
    if new_cnt == 0 && (prev >> WGI_OWNER_SHIFT) == 0 {
      // SAFETY: all owners and guards have exited.
      unsafe { drop(Box::from_raw(ptr.as_ptr())) };
    }
  }
}

impl<T> Deref for WaitGuard<T> {
  type Target = T;

  #[inline]
  fn deref(&self) -> &T {
    &self.inner().data
  }
}

impl<T> Clone for WaitGuard<T> {
  #[inline]
  fn clone(&self) -> Self {
    self
      .inner()
      .state
      .fetch_add(WGI_GUARD_UNIT, Ordering::Relaxed);
    Self { ptr: self.ptr }
  }
}

impl<T> Drop for WaitGuard<T> {
  #[inline]
  fn drop(&mut self) {
    let prev = self
      .inner()
      .state
      .fetch_sub(WGI_GUARD_UNIT, Ordering::AcqRel);
    if (prev & WGI_ANY_WAIT_MASK) == 0 && prev >= WGI_OWNER_UNIT {
      return;
    }
    // SAFETY: `prev` indicates active waiters or last reference cleanup.
    unsafe { Self::drop_slow(self.ptr, prev) };
  }
}
