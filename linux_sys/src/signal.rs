//! Backend-neutral Linux signal engine shared by every Linux loop.
//!
//! A `sigaction` handler runs on an arbitrary thread inside the process, so it
//! only bumps a lock-free generation counter and writes one `u64` into every
//! registered event descriptor. The owning loop turns the existing wake poll
//! into a signal wake with no extra descriptor, submission entry or thread.
//!
//! The registration table behind `REG_LOCK` installs the handler on the
//! `0 -> 1` reference transition of each kind and restores the previous
//! disposition on `1 -> 0`, so loops of different drivers share one process
//! disposition per signal.
//!
//! [`LinuxSignal`] handles live on the loop thread, so the handler shares only
//! atomics and the registered event descriptors with the loops.
//! [`LinuxSignalState`] latches every generation it has not seen yet into the
//! pending bit set of each matching handle, which keeps a delivery from being
//! lost between two awaits.

#![expect(
  clippy::disallowed_types,
  reason = "the handler thread crosses to the loops through lock-free atomics only; the registration lock is a parking_lot mutex, which is not on the banned list"
)]

use core::convert::Infallible;
use std::{
  cell::{Cell, RefCell},
  future::poll_fn,
  hint::spin_loop,
  io,
  mem::{MaybeUninit, size_of, take},
  os::fd::RawFd,
  ptr::null_mut,
  rc::{Rc, Weak},
  sync::atomic::{AtomicI32, AtomicU64, AtomicUsize, Ordering},
  task::{Context, Poll, Waker},
};

use hio_posix::signal::{POSIX_SUPPORTED, kind_to_sig, sig_to_kind};
use hio_slab::{SignalPoll, SignalTable};
use hio_trait::{ErrorKind, IoError, IoResult, SignalKind, SignalSet};
use libc::{c_int, c_void, sigaction, sigset_t};
use parking_lot::{Mutex, MutexGuard};

/// Largest number of loops that may watch signals at the same time.
const MAX_WAKE_FD: usize = 128;

/// Bytes written into an event descriptor to raise its counter.
const WAKE_BYTE_CNT: usize = size_of::<u64>();

/// Slot value of a free wake descriptor slot.
const WAKE_FD_FREE: RawFd = -1;

/// Slot value held while a wake descriptor is being published.
///
/// The handler only writes into `fd >= 0`, so the sentinel keeps a half
/// published slot from being mistaken for a live descriptor.
const WAKE_FD_PENDING: RawFd = -2;

/// Per-signal delivery generation, bumped by the handler and read by every loop.
static SIGNAL_GEN: [AtomicU64; SignalKind::COUNT] =
  [const { AtomicU64::new(0) }; SignalKind::COUNT];

/// Number of handlers currently running in this process.
///
/// An unregistering loop clears its descriptor slot and then waits for this
/// counter to reach zero, so a handler never writes into a closed descriptor.
static HANDLER_ACTIVE: AtomicUsize = AtomicUsize::new(0);

/// Event descriptors the handler raises, one slot per watching loop.
static WAKE_FD_SLOT: [AtomicI32; MAX_WAKE_FD] = [const { AtomicI32::new(-1) }; MAX_WAKE_FD];

/// One past the highest wake descriptor slot ever used.
static WAKE_FD_HIGH: AtomicUsize = AtomicUsize::new(0);

/// Registration state of every signal kind across all loops.
struct RegState {
  /// Number of live handles watching each kind.
  ref_cnt: [usize; SignalKind::COUNT],
  /// Disposition saved by the `0 -> 1` transition of each kind.
  prev_action: [Option<sigaction>; SignalKind::COUNT],
}

impl RegState {
  /// Empty registration state.
  const fn new() -> Self {
    Self {
      ref_cnt: [0; SignalKind::COUNT],
      prev_action: [None; SignalKind::COUNT],
    }
  }
}

/// Serializes the `0 -> 1` install and the `1 -> 0` restore of each kind.
static REG_LOCK: Mutex<RegState> = Mutex::new(RegState::new());

/// Locks the registration state.
///
/// The guarded state is plain counters and dispositions, so a panic in another
/// thread leaves nothing inconsistent behind, and `parking_lot` keeps the
/// handler thread free of poison bookkeeping.
fn reg_lock() -> MutexGuard<'static, RegState> {
  REG_LOCK.lock()
}

/// Empty signal mask, the mask a handler runs with.
fn empty_mask() -> sigset_t {
  let mut mask = MaybeUninit::<sigset_t>::uninit();
  // SAFETY: `sigemptyset` writes one set through this pointer and has no other
  // precondition.
  let _ = unsafe { libc::sigemptyset(mask.as_mut_ptr()) };
  // SAFETY: a successful `sigemptyset` initialises every byte of the set.
  unsafe { mask.assume_init() }
}

/// Disposition that routes every supported signal into [`sig_handler`].
fn handler_action() -> sigaction {
  sigaction {
    sa_sigaction: sig_handler as *const () as libc::sighandler_t,
    sa_mask: empty_mask(),
    sa_flags: libc::SA_RESTART,
    sa_restorer: None,
  }
}

/// Installs [`sig_handler`] on `sig` and returns the previous disposition.
fn install(sig: c_int) -> IoResult<sigaction> {
  let action = handler_action();
  let mut prev = MaybeUninit::<sigaction>::uninit();
  // SAFETY: `action` is fully initialised, and `prev` receives exactly one
  // previous disposition when the call succeeds.
  if unsafe { libc::sigaction(sig, &raw const action, prev.as_mut_ptr()) } < 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // SAFETY: the successful call above initialised `prev`.
  Ok(unsafe { prev.assume_init() })
}

/// Restores one previously saved disposition.
fn restore(sig: c_int, prev: &sigaction) {
  // SAFETY: `prev` came from a `sigaction` call on the same signal number, and
  // a null destination only means the old disposition is discarded.
  let _ = unsafe { libc::sigaction(sig, prev, null_mut()) };
}

/// Handler shared by every watched signal.
///
/// Only atomics and `write` run here, so the function is async-signal-safe and
/// never allocates, locks or recurses into a driver.
extern "C" fn sig_handler(sig: c_int) {
  // SAFETY: `__errno_location` returns this thread's live errno cell.
  let errno = unsafe { libc::__errno_location() };
  // SAFETY: the pointer above addresses a live cell owned by this thread.
  let saved = unsafe { *errno };
  if let Some(kind) = sig_to_kind(sig) {
    HANDLER_ACTIVE.fetch_add(1, Ordering::SeqCst);
    SIGNAL_GEN[kind.index()].fetch_add(1, Ordering::Release);
    let high = WAKE_FD_HIGH.load(Ordering::SeqCst).min(MAX_WAKE_FD);
    let one = 1u64;
    for slot in &WAKE_FD_SLOT[..high] {
      let fd = slot.load(Ordering::SeqCst);
      if fd >= 0 {
        // SAFETY: the slot holds a descriptor registered by a live loop, and
        // the unregister path waits for active handlers before it closes.
        unsafe { libc::write(fd, (&raw const one).cast::<c_void>(), WAKE_BYTE_CNT) };
      }
    }
    HANDLER_ACTIVE.fetch_sub(1, Ordering::Release);
  }
  // SAFETY: restores the errno value saved on entry.
  unsafe { *errno = saved };
}

/// Claims one wake descriptor slot, publishing it to the handler.
///
/// The descriptor is staged behind [`WAKE_FD_PENDING`] and the high-water mark
/// is raised before the live value lands, so the handler never scans past a
/// slot that still holds the sentinel and never misses a published one.
fn attach_wake_fd(fd: RawFd) -> IoResult<usize> {
  for (idx, slot) in WAKE_FD_SLOT.iter().enumerate() {
    if slot
      .compare_exchange(
        WAKE_FD_FREE,
        WAKE_FD_PENDING,
        Ordering::SeqCst,
        Ordering::SeqCst,
      )
      .is_ok()
    {
      WAKE_FD_HIGH.fetch_max(idx + 1, Ordering::SeqCst);
      slot.store(fd, Ordering::SeqCst);
      return Ok(idx);
    }
  }
  Err(IoError::new(ErrorKind::OutOfMemory))
}

/// Releases one wake descriptor slot and waits until no handler can see it.
fn detach_wake_fd(idx: usize) {
  // Every operation below is `SeqCst`: with the slot cleared before the active
  // count is read, a handler that already loaded this slot is still counted
  // here, and one that starts later observes the cleared slot. Polling until
  // the count reaches zero therefore closes the store-buffering window.
  WAKE_FD_SLOT[idx].store(WAKE_FD_FREE, Ordering::SeqCst);
  while HANDLER_ACTIVE.load(Ordering::SeqCst) != 0 {
    spin_loop();
  }
}

/// Registers the global handler for `kind`.
fn register_kind(kind: SignalKind) -> IoResult<()> {
  let Some(sig) = kind_to_sig(kind) else {
    return Err(IoError::new(ErrorKind::Unsupported));
  };
  let idx = kind.index();
  let mut state = reg_lock();
  if state.ref_cnt[idx] == 0 {
    let prev = install(sig)?;
    state.prev_action[idx] = Some(prev);
  }
  state.ref_cnt[idx] += 1;
  Ok(())
}

/// Drops one reference to the global handler of `kind`.
fn unregister_kind(kind: SignalKind) {
  let Some(sig) = kind_to_sig(kind) else {
    return;
  };
  let idx = kind.index();
  let mut state = reg_lock();
  if state.ref_cnt[idx] == 0 {
    return;
  }
  state.ref_cnt[idx] -= 1;
  if state.ref_cnt[idx] == 0
    && let Some(prev) = state.prev_action[idx].take()
  {
    restore(sig, &prev);
  }
}

/// Registers every kind of `set`, rolling back a partial install.
fn register_set(set: SignalSet) -> IoResult<()> {
  let mut done = SignalSet::EMPTY;
  for kind in set {
    if let Err(err) = register_kind(kind) {
      unregister_set(done);
      return Err(err);
    }
    done = done.with(kind);
  }
  Ok(())
}

/// Drops one reference for every kind of `set`.
fn unregister_set(set: SignalSet) {
  for kind in set {
    unregister_kind(kind);
  }
}

/// Error reported by a handle whose loop is gone.
fn closed_error() -> IoError {
  IoError::new(ErrorKind::BrokenPipe)
}

/// Error reported when a loop touches another loop's handle.
fn foreign_error() -> IoError {
  IoError::new(ErrorKind::InvalidInput)
}

/// Signal watch state owned by one loop.
pub struct LinuxSignalState {
  /// Event descriptor the handler raises for this loop.
  wake_fd: RawFd,
  /// Slot this loop holds in `WAKE_FD_SLOT`, when any handle is open.
  wake_slot: Option<usize>,
  /// Last delivery generation this loop has latched.
  last_gen: [u64; SignalKind::COUNT],
  /// Live registrations per kind, kept because `close_all` only reports kinds.
  reg_cnt: [usize; SignalKind::COUNT],
  /// Whether `shutdown` already released every handle.
  shut: bool,
  /// Handle slots, generations, pending sets and wakers.
  table: SignalTable<Infallible>,
}

impl LinuxSignalState {
  /// Builds the state of one loop around its event descriptor.
  pub fn new(wake_fd: RawFd) -> Rc<RefCell<Self>> {
    let mut last_gen = [0u64; SignalKind::COUNT];
    for (idx, last) in last_gen.iter_mut().enumerate() {
      // A fresh loop must not replay deliveries raised before it existed.
      *last = SIGNAL_GEN[idx].load(Ordering::Acquire);
    }
    Rc::new(RefCell::new(Self {
      wake_fd,
      wake_slot: None,
      last_gen,
      reg_cnt: [0; SignalKind::COUNT],
      shut: false,
      table: SignalTable::new(),
    }))
  }

  /// Publishes this loop's wake descriptor to the handler.
  fn attach_wake(&mut self) -> IoResult<()> {
    if self.wake_slot.is_some() {
      return Ok(());
    }
    self.wake_slot = Some(attach_wake_fd(self.wake_fd)?);
    Ok(())
  }

  /// Clears the wake descriptor slot and waits for running handlers.
  fn detach_wake(&mut self) {
    if let Some(idx) = self.wake_slot.take() {
      detach_wake_fd(idx);
    }
  }

  /// Drops one handle and reports whether its slot was still live.
  ///
  /// The caller unregisters the returned set and drops the returned waker
  /// after leaving the state borrow, so neither can re-enter the loop.
  fn release(&mut self, idx: usize, r#gen: u64, set: SignalSet) -> (bool, Option<Waker>) {
    if self.shut {
      return (false, None);
    }
    let (_zero_li, waker) = self.table.release(idx, r#gen);
    for kind in set {
      let cnt = &mut self.reg_cnt[kind.index()];
      *cnt = cnt.saturating_sub(1);
    }
    if self.table.armed_set().is_empty() {
      self.detach_wake();
    }
    (true, waker)
  }

  /// Whether any handle currently watches a signal.
  ///
  /// A loop without watches has no slot for the handler to raise and no
  /// pending bit to latch, so a turn can skip the drain scan entirely.
  #[inline]
  pub fn is_armed(&self) -> bool {
    !self.table.armed_set().is_empty()
  }

  /// Latches every unseen delivery into the matching handles.
  ///
  /// Returns how many kinds were newly delivered, so a blocking wait can turn
  /// into a non-blocking turn.
  pub fn drain(&mut self, out_waker_li: &mut Vec<Waker>) -> usize {
    let mut hit = 0usize;
    for (idx, last) in self.last_gen.iter_mut().enumerate() {
      let cur = SIGNAL_GEN[idx].load(Ordering::Acquire);
      if cur == *last {
        continue;
      }
      *last = cur;
      let Some(kind) = SignalKind::from_index(idx) else {
        continue;
      };
      self.table.deliver_signal(kind, out_waker_li);
      hit += 1;
    }
    hit
  }

  /// Polls one handle for its next latched delivery.
  ///
  /// The loop may be idle, so what arrived since the last turn is latched
  /// before the waker is registered; otherwise a delivery would wait for a
  /// wake that this same poll is about to make unnecessary.
  fn poll_handle(
    &mut self,
    idx: usize,
    r#gen: u64,
    waker: &Waker,
    out_waker_li: &mut Vec<Waker>,
    out_stale: &mut Option<Waker>,
  ) -> Poll<IoResult<SignalKind>> {
    self.drain(out_waker_li);
    let (outcome, stale) = self.table.poll_next(idx, r#gen, waker);
    // A replaced waker leaves the borrow here and drops in the caller, so its
    // destructor cannot re-enter a loop that is still borrowed.
    *out_stale = stale;
    match outcome {
      SignalPoll::Ready(kind) => Poll::Ready(Ok(kind)),
      SignalPoll::Pending => Poll::Pending,
      SignalPoll::Closed => Poll::Ready(Err(closed_error())),
      // The table is typed with `Infallible`, so a backend fault cannot exist.
      SignalPoll::Err(err) => match err {},
    }
  }

  /// Releases every handle and unregisters the loop from the handler.
  ///
  /// Wakers leave through `out_waker_li` so the caller can drop them outside
  /// the state borrow.
  pub fn shutdown(&mut self, out_waker_li: &mut Vec<Waker>) {
    self.shut = true;
    let _ = self.table.close_all(out_waker_li);
    // `close_all` reports each armed kind once, so the per-kind registration
    // counts restore the multiplicity of `register_set` calls.
    for (idx, cnt) in self.reg_cnt.iter_mut().enumerate() {
      let n = take(cnt);
      let Some(kind) = SignalKind::from_index(idx) else {
        continue;
      };
      for _ in 0..n {
        unregister_kind(kind);
      }
    }
    self.detach_wake();
  }
}

impl Drop for LinuxSignalState {
  fn drop(&mut self) {
    // The loop shuts down before the event descriptor closes, so this is a
    // safety net for a state dropped on any other path. Wakers leave after
    // `shutdown` released every slot, so their destructors see an empty state;
    // they are woken rather than dropped, because a dropped handle leaves its
    // waiting task parked forever while a wake lets the poll observe the
    // released slot.
    let mut waker_li = Vec::new();
    self.shutdown(&mut waker_li);
    for waker in waker_li {
      waker.wake();
    }
  }
}

/// Clears the slot waker when a wait is dropped before it delivers.
struct WaitGuard {
  /// Signal state of the loop owning the slot.
  state: Weak<RefCell<LinuxSignalState>>,
  /// Slot index of the watched handle.
  slot_idx: usize,
  /// Generation of the watched handle.
  r#gen: u64,
  /// Waker this wait installed, if any.
  waker: Option<Waker>,
}

impl Drop for WaitGuard {
  fn drop(&mut self) {
    let Some(own) = self.waker.as_ref() else {
      return;
    };
    let Some(state) = self.state.upgrade() else {
      return;
    };
    let Ok(mut watch) = state.try_borrow_mut() else {
      return;
    };
    // Only a waker this wait installed is cleared, and the old one leaves the
    // borrow before it drops so its destructor may re-enter the loop.
    let stale = watch.table.clear_waker(self.slot_idx, self.r#gen, own);
    drop(watch);
    drop(stale);
  }
}

/// Stream of process signal deliveries for one loop.
pub struct LinuxSignal {
  /// Signal state of the loop owning this handle.
  inner: Weak<RefCell<LinuxSignalState>>,
  /// Slot index inside the loop's signal state.
  slot_idx: usize,
  /// Generation identifying this handle inside the slot.
  r#gen: u64,
  /// Signals this handle watches.
  set: SignalSet,
  /// Whether the handle was already released.
  closed: Cell<bool>,
}

impl LinuxSignal {
  /// Opens a handle watching every kind of `set`.
  pub fn open(state: &Rc<RefCell<LinuxSignalState>>, set: SignalSet) -> IoResult<Self> {
    if set.is_empty() {
      return Err(IoError::new(ErrorKind::InvalidInput));
    }
    if !set.difference(POSIX_SUPPORTED).is_empty() {
      return Err(IoError::new(ErrorKind::Unsupported));
    }
    // The handler is installed before the wake descriptor is published, so a
    // delivery during setup is still visible through the generation counter.
    register_set(set)?;
    let ((slot_idx, r#gen), waker_li) = {
      let mut watch = state.borrow_mut();
      if watch.wake_slot.is_none()
        && let Err(err) = watch.attach_wake()
      {
        drop(watch);
        unregister_set(set);
        return Err(err);
      }
      // Advance the delivery baseline before the new slot exists, so a signal
      // raised before this open still reaches the handles that were already
      // open but never reaches the new one.
      let mut waker_li = Vec::new();
      watch.drain(&mut waker_li);
      for kind in set {
        watch.reg_cnt[kind.index()] += 1;
      }
      (watch.table.open(set), waker_li)
    };
    // Running the older handles' wakers needs the state borrow gone.
    for waker in waker_li {
      waker.wake();
    }
    Ok(Self {
      inner: Rc::downgrade(state),
      slot_idx,
      r#gen,
      set,
      closed: Cell::new(false),
    })
  }

  /// Polls the next queued delivery, recording the waker in `wait`.
  fn poll_next(
    &self,
    state: &Rc<RefCell<LinuxSignalState>>,
    cx: &mut Context<'_>,
    wait: &mut WaitGuard,
  ) -> Poll<IoResult<SignalKind>> {
    if self.closed.get() {
      return Poll::Ready(Err(closed_error()));
    }
    let mut waker_li = Vec::new();
    let mut stale = None;
    let res = {
      let mut watch = state.borrow_mut();
      watch.poll_handle(
        self.slot_idx,
        self.r#gen,
        cx.waker(),
        &mut waker_li,
        &mut stale,
      )
    };
    if res.is_pending() {
      // Remember the waker this wait installed so a cancel can clear the slot
      // only when it still holds this wait's waker.
      let same = wait
        .waker
        .as_ref()
        .is_some_and(|waker| waker.will_wake(cx.waker()));
      if !same {
        wait.waker = Some(cx.waker().clone());
      }
    }
    // Other handles latched by the same delivery run after the state borrow
    // ends, so a woken task may enter the loop again immediately. Replaced
    // wakers are only dropped here for the same reason.
    for waker in waker_li {
      waker.wake();
    }
    drop(stale);
    res
  }

  /// Awaits the next delivery of `sig`.
  ///
  /// Rejects a handle owned by another loop so one driver can never latch or
  /// release another driver's slot.
  pub async fn next(state: &Rc<RefCell<LinuxSignalState>>, sig: &Self) -> IoResult<SignalKind> {
    if sig.closed.get() {
      return Err(closed_error());
    }
    let Some(owner) = sig.inner.upgrade() else {
      sig.closed.set(true);
      return Err(closed_error());
    };
    if !Rc::ptr_eq(&owner, state) {
      return Err(foreign_error());
    }
    drop(owner);
    let mut wait = WaitGuard {
      state: Weak::clone(&sig.inner),
      slot_idx: sig.slot_idx,
      r#gen: sig.r#gen,
      waker: None,
    };
    poll_fn(|cx| sig.poll_next(state, cx, &mut wait)).await
  }

  /// Idempotently releases the slot, its waker and its registrations.
  fn close_inner(&self) {
    if self.closed.get() {
      return;
    }
    let Some(state) = self.inner.upgrade() else {
      // The loop shut down first and already released every registration.
      self.closed.set(true);
      return;
    };
    let (released, waker) = {
      let Ok(mut watch) = state.try_borrow_mut() else {
        // A re-entrant close keeps the handle open, so the next close or the
        // drop retries once the state borrow is gone instead of leaking the
        // slot and its registration.
        return;
      };
      self.closed.set(true);
      watch.release(self.slot_idx, self.r#gen, self.set)
    };
    if released {
      // The slot still named this handle, so its registration is the one this
      // handle made at open time.
      unregister_set(self.set);
    }
    // The state borrow is gone, so dropping the waker cannot re-enter it.
    drop(waker);
  }

  /// Releases `sig`, refusing a handle owned by another loop.
  pub fn close(state: &Rc<RefCell<LinuxSignalState>>, sig: Self) -> IoResult<()> {
    if let Some(owner) = sig.inner.upgrade()
      && !Rc::ptr_eq(&owner, state)
    {
      // The handle is left untouched here; its own `Drop` releases the slot
      // from the loop that really owns it.
      return Err(foreign_error());
    }
    sig.close_inner();
    Ok(())
  }
}

impl Drop for LinuxSignal {
  fn drop(&mut self) {
    self.close_inner();
  }
}

/// Implements [`hio_trait::SignalDriver`] for a Linux event loop driver.
///
/// Both the `io_uring` and `epoll` drivers store one shared [`LinuxSignalState`]
/// handle and track an armed boolean to skip polling when idle, so the trait
/// implementation is identical up to state lookup and armed-flag updates.
#[macro_export]
macro_rules! signal_driver_impl {
  ($driver:ty, |$this:ident| $state:expr, |$armed_self:ident, $val:ident| $set_armed:expr) => {
    impl ::hio_trait::SignalDriver for $driver {
      type Signal = $crate::signal::LinuxSignal;

      fn signal_open(&self, set: ::hio_trait::SignalSet) -> ::hio_trait::IoResult<Self::Signal> {
        let $this = self;
        let state = $state;
        let sig = $crate::signal::LinuxSignal::open(&state, set)?;
        let $armed_self = self;
        let $val = true;
        $set_armed;
        Ok(sig)
      }

      async fn signal_next(
        &self,
        sig: &Self::Signal,
      ) -> ::hio_trait::IoResult<::hio_trait::SignalKind> {
        let $this = self;
        let state = $state;
        $crate::signal::LinuxSignal::next(&state, sig).await
      }

      fn signal_close(&self, sig: Self::Signal) -> ::hio_trait::IoResult<()> {
        let $this = self;
        let state = $state;
        $crate::signal::LinuxSignal::close(&state, sig)?;
        let armed = state.borrow().is_armed();
        let $armed_self = self;
        let $val = armed;
        $set_armed;
        Ok(())
      }
    }
  };
}
