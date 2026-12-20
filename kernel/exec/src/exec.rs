//! Minimal single-core executor that closes the loop over an [`IoDriver`].
//!
//! The executor couples one [`CoreContext`] with one driver: the context owns
//! the ready queue, the time wheel, the remote ticket inbox and the blocking
//! pool, while the driver turns submissions into completions and can park the
//! loop. Nothing here names a platform, a network type or a file type, so a
//! program that only needs the scheduler links exactly this module.
//!
//! The root future is woken through a hand-built waker stored beside an
//! [`IoDriver::Wake`] handle: a local wake only sets a flag, a wake raised by a
//! remote thread or a blocking worker also signals the loop so a parked
//! `submit_wait` returns at once. Every atomic, lock and shared allocation of
//! that waker lives in the private [`cold_root`] module, which keeps the loop
//! itself free of synchronization types.
//!
//! Shutdown is strictly ordered. The driver field is declared last, so the
//! context drops first: it cancels every live task, clears the wheel, joins the
//! blocking workers and drains every remaining ticket before the driver is
//! released. A late waker that outlived the executor therefore points at a
//! closed root signal instead of freed loop state.

use alloc::{boxed::Box, rc::Rc};
use core::{
  cell::{Cell, RefCell},
  future::Future,
  hint::spin_loop,
  marker::PhantomData,
  num::{NonZeroU8, NonZeroU32, NonZeroU64},
  pin::{Pin, pin},
  task::{Context, Poll},
  time::Duration,
};
#[cfg(feature = "std")]
use std::time::Instant;

use hio_queue::backoff::{BackoffCfg, set_cfg};
use hio_trait::{
  Clock, ErrorKind, HardwareProfile, IoDriver, IoResult, LocalSpawn, PollMode, ReclaimHook,
  UiWakeAdapter, WakeSink,
};

use self::cold_root::RootWake;

/// Non-zero form of the default cooperative budget.
const COOP_BUDGET_NZ: NonZeroU8 = NonZeroU8::new(COOP_BUDGET).unwrap();
pub(crate) use self::cold_root::is_root_waker;
#[cfg(feature = "std")]
use crate::blocking::{BlockingCfg, BlockingHandle};
use crate::{
  fast_wake::CoreState,
  join::JoinHandle,
  queue::{COOP_BUDGET, CoreContext, CoreGuard},
  sched::SchedGroup,
  task::current_owner_id,
  timer::{NS_PER_TICK_NZ, RECLAIM_INTERVAL_NS, ReclaimId, WakeHookId},
  ui_wake::{CompositeWake, UiDisarmFlag, UiWakeBridge},
};

/// Longest spin the loop spends looking for a follow-up remote wake before it
/// parks.
///
/// The budget is refreshed to this value only when a ticket or a root wake
/// actually crossed a core boundary, then halves after every fruitless spin.
/// A pure single-core I/O loop never earns it, so it reaches the kernel wait
/// with zero spins and an idle core burns no CPU.
const SHORT_SPIN_CNT: usize = 16;

/// Largest user-space busy-poll budget a [`PollBudget`] keeps, in microseconds.
///
/// The issue that introduced busy polling caps it at a tenth of a scheduling
/// slice, so a latency preset never starves the other cores on the machine.
pub const MAX_BUSY_POLL_US: u32 = 50;

/// Upper bound of zero-timeout harvest rounds one busy-poll turn performs.
///
/// A deterministic clock may not advance inside a zero-timeout wait, so the
/// round bound keeps a busy-poll turn finite even when the budget never
/// elapses.
const BUSY_POLL_ROUND_MAX: u32 = 64;

/// Nanoseconds in one microsecond.
const NS_PER_US: u64 = 1_000;

/// Mask of the reclaim-sample counter, so a timer-free loop reads the clock for
/// the 1 Hz reclaim tick on one turn in 64.
const RECLAIM_SAMPLE_MASK: u8 = 63;

/// Single `submit_wait` park duration that triggers wall-clock resynchronization.
#[cfg(feature = "std")]
const WALL_RESYNC_PARK_NS: u64 = 10_000_000;

/// Accepts `Ok` and `ErrorKind::Interrupted`, propagating every other driver error.
#[inline]
fn ignore_interrupted<T>(res: IoResult<T>) -> IoResult<()> {
  match res {
    Ok(_) => Ok(()),
    Err(err) if err.kind() == ErrorKind::Interrupted => Ok(()),
    Err(err) => Err(err),
  }
}

/// Applies a hardware profile's spin and yield depths to the process-wide backoff.
///
/// Every [`hio_queue::Backoff::new`] in the executor and queue hot paths reads one
/// [`hio_queue`] configuration word, so writing it once per
/// `RuntimeBuilder::build` is cheaper than threading a per-core copy through
/// every call site. That word is process-wide rather than per-core, and the last
/// writer wins: a later build or a direct [`hio_queue::backoff::set_cfg`] call
/// replaces these depths. A caller that deliberately needs a different depth on
/// one core can build [`hio_queue::Backoff::with_profile`] at that call site
/// instead.
///
/// A process that never builds a runtime never calls this function, so
/// [`hio_queue::Backoff::new`] keeps the measured default its lazy probe installs
/// on first use.
#[inline]
pub fn set_backoff_from_profile(profile: &HardwareProfile) {
  set_cfg(BackoffCfg::with_profile(
    profile.spin_limit,
    profile.yield_limit,
  ));
}

/// Polling budget of one executor loop.
///
/// The cooperative task budget and the user-space busy-poll budget are separate
/// on purpose: [`hio_trait::PollMode`] derives the busy-poll part, while the
/// cooperative part keeps the scheduler fair under a root future that always
/// wakes itself. [`PollBudget::from_mode`] is a pure mapping so a backend can
/// install a policy without touching the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PollBudget {
  /// Ready tasks polled per cooperative turn.
  pub coop: NonZeroU8,
  /// User-space busy-poll budget in microseconds before the loop parks.
  pub spin_us: u32,
}

impl PollBudget {
  /// Builds a budget with an explicit cooperative count and busy-poll budget.
  #[inline]
  pub const fn new(coop: NonZeroU8, spin_us: u32) -> Self {
    Self { coop, spin_us }
  }

  /// Builds the conservative budget: the default cooperative slice, no spin.
  #[inline]
  pub const fn interrupt() -> Self {
    Self::new(COOP_BUDGET_NZ, 0)
  }

  /// Maps a wait policy to the loop budget it implies.
  ///
  /// `BusyPoll` contributes its microsecond budget, clamped to
  /// [`MAX_BUSY_POLL_US`]; `SqPoll` and `IoPoll` are reaped by the kernel, so
  /// the loop keeps the interrupt budget.
  #[inline]
  pub const fn from_mode(mode: PollMode) -> Self {
    match mode {
      PollMode::BusyPoll { us } => Self::new(
        COOP_BUDGET_NZ,
        if us > MAX_BUSY_POLL_US {
          MAX_BUSY_POLL_US
        } else {
          us
        },
      ),
      PollMode::Interrupt | PollMode::SqPoll { .. } | PollMode::IoPoll => Self::interrupt(),
    }
  }

  /// Sets the cooperative task budget of one turn.
  #[inline]
  pub const fn with_coop(mut self, coop: NonZeroU8) -> Self {
    self.coop = coop;
    self
  }

  /// Sets the user-space busy-poll budget in microseconds.
  #[inline]
  pub const fn with_spin_us(mut self, spin_us: u32) -> Self {
    self.spin_us = spin_us;
    self
  }
}

impl Default for PollBudget {
  #[inline]
  fn default() -> Self {
    Self::interrupt()
  }
}

/// Monotonic clock read straight from the operating system.
///
/// The origin is captured once, so every reading counts nanoseconds elapsed
/// since the executor using this clock was built. [`Instant`] is used on
/// purpose: it is monotonic and excludes the time the machine spends suspended.
#[cfg(feature = "std")]
#[derive(Debug, Clone, Copy)]
pub struct SystemClock {
  /// Instant that maps to the zero reading of the produced timeline.
  origin: Instant,
}

#[cfg(feature = "std")]
impl SystemClock {
  /// Starts the timeline at the current instant.
  #[inline]
  pub fn new() -> Self {
    Self {
      origin: Instant::now(),
    }
  }

  /// Instant mapped to the zero reading.
  #[inline]
  pub fn origin(&self) -> Instant {
    self.origin
  }
}

#[cfg(feature = "std")]
impl Default for SystemClock {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

#[cfg(feature = "std")]
impl Clock for SystemClock {
  #[inline]
  fn now_ns(&self) -> u64 {
    u64::try_from(self.origin.elapsed().as_nanos()).unwrap_or(u64::MAX)
  }
}

/// Cross-thread signalling of the root future.
///
/// The module is the only place in the crate that shares executor state across
/// threads, so every `Arc`, lock and atomic of the root waker stays visible
/// next to the operation it enables. A root waker created, cloned, woken and
/// dropped on its owner thread keeps its reference count and its wake bit in
/// plain cells and never touches an atomic; only a waker that crosses a thread
/// boundary upgrades to a strong `Arc` count and signals through the atomic
/// fields.
mod cold_root;

/// Single-core executor driving one [`IoDriver`].
///
/// The field order is part of the shutdown contract: `ctx` drops before
/// `driver`, so every task, timer and blocking worker is released while the
/// driver that produced their completions is still alive.
pub struct ExecutorWithClock<D: IoDriver, C: Clock> {
  /// Ready queue, wheel, ticket inbox and blocking pool of this core.
  pub(crate) ctx: CoreContext,
  /// Signal of the future passed to [`Self::block_on`].
  root: RootWake,
  /// Clock that advances the context timeline.
  ///
  /// It is shared with the context, which refreshes its wheel reading through it
  /// when a turn that skipped the clock read armed a relative deadline.
  pub(crate) clock: Rc<C>,
  /// Context reading of the last 1 Hz idle reclamation.
  pub(crate) last_reclaim_ns: Cell<u64>,
  /// Set while a root future or non-blocking step is being driven, to reject re-entrant calls.
  pub(crate) in_block_on: Cell<bool>,
  /// Optional concrete UI wakeup disarm handle installed by [`Self::set_ui_wake`].
  pub(crate) ui_disarm: RefCell<Option<UiDisarmFlag>>,
  /// Three-state sleep-edge gate allowing remote producers to suppress redundant wakeups.
  pub(crate) core_state: CoreState,
  /// Polling budget of the loop.
  pub(crate) poll_budget: Cell<PollBudget>,
  /// Event loop driver, released after the context shut down.
  pub(crate) driver: Rc<D>,
  /// Keeps the executor `!Send + !Sync`.
  _marker: PhantomData<*mut ()>,
}

/// Executor whose timeline is the host monotonic clock.
///
/// The alias keeps the familiar `Executor<D>` spelling on the host while a bare
/// target, which has no [`SystemClock`], must name its clock explicitly:
/// `Executor<D, C>`. One generic struct backs both, so the loop, the context and
/// the shutdown order are written once.
#[cfg(feature = "std")]
pub type Executor<D, C = SystemClock> = ExecutorWithClock<D, C>;

/// Bare alias requiring an explicit clock, since no system clock exists.
#[cfg(not(feature = "std"))]
pub type Executor<D, C> = ExecutorWithClock<D, C>;

#[cfg(feature = "std")]
impl<D: IoDriver> ExecutorWithClock<D, SystemClock> {
  /// Builds an executor whose timeline starts at [`SystemClock::new`].
  pub fn new(driver: Rc<D>) -> Self {
    Self::with_tick_ns(driver, NS_PER_TICK_NZ)
  }

  /// Builds an executor whose timeline starts at [`SystemClock::new`] with timer-wheel tick length `tick_ns`.
  pub fn with_tick_ns(driver: Rc<D>, tick_ns: NonZeroU64) -> Self {
    let clock = Rc::new(SystemClock::new());
    let ctx = CoreContext::with_now_and_tick_ns(0, tick_ns);
    ctx.set_time_src(Rc::clone(&clock) as Rc<dyn Clock>);
    ctx.set_clock_anchor(clock.origin(), 0);
    let wake = driver.local_wake();
    ctx.set_remote_wake(wake.clone());
    let root = RootWake::new(current_owner_id(), wake);
    Self {
      ctx,
      root,
      clock,
      last_reclaim_ns: Cell::new(0),
      in_block_on: Cell::new(false),
      ui_disarm: RefCell::new(None),
      core_state: CoreState::new(),
      poll_budget: Cell::new(PollBudget::interrupt()),
      driver,
      _marker: PhantomData,
    }
  }
}

impl<D: IoDriver + Clock + 'static> ExecutorWithClock<D, Rc<D>> {
  /// Builds an executor whose timeline is the clock of its own driver.
  ///
  /// A deterministic backend then advances its simulated clock inside
  /// `submit_wait`, so timers fire on the backend timeline instead of the host
  /// one.
  pub fn with_driver_clock(driver: Rc<D>) -> Self {
    let clock = Rc::clone(&driver);
    Self::with_clock(driver, clock)
  }
}

impl<D: IoDriver, C: Clock> ExecutorWithClock<D, C> {
  /// Builds an executor whose timeline starts at the reading of `clock`.
  ///
  /// Unlike [`Executor::new`], no `Instant` anchor is installed, because an
  /// arbitrary clock has no host instant to anchor. A caller that also awaits
  /// `Instant` deadlines installs its own anchor through
  /// [`CoreContext::set_clock_anchor`].
  pub fn with_clock(driver: Rc<D>, clock: C) -> Self
  where
    C: 'static,
  {
    Self::with_clock_and_tick_ns(driver, clock, NS_PER_TICK_NZ)
  }

  /// Builds an executor whose timeline starts at `clock` with timer-wheel tick length `tick_ns`.
  pub fn with_clock_and_tick_ns(driver: Rc<D>, clock: C, tick_ns: NonZeroU64) -> Self
  where
    C: 'static,
  {
    let clock = Rc::new(clock);
    let init_ns = clock.now_ns();
    let ctx = CoreContext::with_now_and_tick_ns(init_ns, tick_ns);
    ctx.set_time_src(Rc::clone(&clock) as Rc<dyn Clock>);
    let wake = driver.local_wake();
    ctx.set_remote_wake(wake.clone());
    let root = RootWake::new(current_owner_id(), wake);
    Self {
      ctx,
      root,
      clock,
      last_reclaim_ns: Cell::new(init_ns),
      in_block_on: Cell::new(false),
      ui_disarm: RefCell::new(None),
      core_state: CoreState::new(),
      poll_budget: Cell::new(PollBudget::interrupt()),
      driver,
      _marker: PhantomData,
    }
  }

  /// Returns a handle to this core's sleep-edge gate.
  #[inline]
  pub fn core_state(&self) -> &CoreState {
    &self.core_state
  }

  /// Replaces the polling budget of this loop.
  ///
  /// The value takes effect on the next turn, so a builder installs it before
  /// the first [`Self::block_on`] call.
  #[inline]
  pub fn set_poll_budget(&self, budget: PollBudget) {
    self.poll_budget.set(budget);
  }

  /// Polling budget currently installed on this loop.
  #[inline]
  pub fn poll_budget(&self) -> PollBudget {
    self.poll_budget.get()
  }

  /// Installs an edge-coalescing UI wake bridge notified on remote wakeups.
  ///
  /// Both the underlying I/O driver and `bridge` are signalled on remote
  /// wakes, and `bridge`'s latch is automatically re-armed at the start of
  /// each [`Self::poll_step`] turn.
  pub fn set_ui_wake<A: UiWakeAdapter>(&self, bridge: UiWakeBridge<A>) {
    let flag = bridge.disarm_flag();
    let composite = CompositeWake {
      driver: self.driver.local_wake(),
      ui: bridge,
    };
    self.ctx.set_remote_wake(composite.clone());
    self.root.set_wake(composite);
    let prev = self.ui_disarm.borrow_mut().replace(flag);
    drop(prev);
  }

  /// Detaches any previously installed [`UiWakeBridge`] and restores direct driver wakes.
  pub fn clear_ui_wake(&self) {
    let prev = self.ui_disarm.borrow_mut().take();
    drop(prev);
    let wake = self.driver.local_wake();
    self.ctx.set_remote_wake(wake.clone());
    self.root.set_wake(wake);
  }

  /// Driver owned by this executor.
  #[inline]
  pub fn driver(&self) -> &Rc<D> {
    &self.driver
  }

  /// Core context that owns the queue, wheel and ticket inbox.
  #[inline]
  pub fn ctx(&self) -> &CoreContext {
    &self.ctx
  }

  /// Fresh wake handle of this executor's loop.
  #[inline]
  pub fn local_wake(&self) -> D::Wake {
    self.driver.local_wake()
  }

  /// Enters the core context until the returned guard drops.
  #[inline]
  pub fn enter(&self) -> CoreGuard<'_> {
    self.ctx.enter()
  }

  /// Spawns `fut` on this executor and returns its join handle.
  #[inline]
  pub fn spawn<F: Future + 'static>(&self, fut: F) -> JoinHandle<F::Output> {
    self.ctx.spawn(fut)
  }

  /// Spawns `fut` into `group` on this executor and returns its join handle.
  #[inline]
  pub fn spawn_in<F: Future + 'static>(&self, group: SchedGroup, fut: F) -> JoinHandle<F::Output> {
    self.ctx.spawn_in(group, fut)
  }

  /// Sets the fair scheduling share of `group` on this executor.
  #[inline]
  pub fn set_group_share(&self, group: SchedGroup, share: NonZeroU32) {
    self.ctx.set_group_share(group, share);
  }

  /// Returns the fair scheduling share of `group` on this executor.
  #[inline]
  pub fn group_share(&self, group: SchedGroup) -> u32 {
    self.ctx.group_share(group)
  }

  /// Offloads `f` to the blocking pool of this executor.
  #[cfg(feature = "std")]
  #[inline]
  pub fn spawn_blocking<F, R>(&self, f: F) -> BlockingHandle<R>
  where
    F: FnOnce() -> R + Send + 'static,
    R: Send + 'static,
  {
    self.ctx.spawn_blocking(f)
  }

  /// Sets the blocking pool configuration; `false` once the pool exists.
  #[cfg(feature = "std")]
  #[inline]
  pub fn set_blocking_cfg(&self, cfg: BlockingCfg) -> bool {
    self.ctx.set_blocking_cfg(cfg)
  }

  /// Registers an idle-memory reclaim hook on this executor.
  ///
  /// The hook is taken as an erased `Rc<dyn ReclaimHook>`, so a concrete
  /// `Rc<H>` coerces into the call and an already-erased hook is accepted
  /// without a second box.
  #[inline]
  pub fn register_reclaim(&self, hook: Rc<dyn ReclaimHook>) -> ReclaimId {
    self.ctx.register_reclaim(hook)
  }

  /// Removes a reclaim hook from this executor.
  ///
  /// # Panics
  ///
  /// Panics when `id` was registered on another context.
  #[inline]
  #[track_caller]
  pub fn unregister_reclaim(&self, id: ReclaimId) -> bool {
    self.ctx.unregister_reclaim(id)
  }

  /// Registers a post-park callback invoked immediately after `submit_wait` returns.
  #[inline]
  pub fn register_wake_hook(&self, hook: Rc<dyn Fn()>) -> WakeHookId {
    self.ctx.register_wake_hook(hook)
  }

  /// Removes a post-park callback from this executor.
  ///
  /// # Panics
  ///
  /// Panics when `id` was registered on another context.
  #[inline]
  #[track_caller]
  pub fn unregister_wake_hook(&self, id: WakeHookId) -> bool {
    self.ctx.unregister_wake_hook(id)
  }

  /// Whether a queued task, a pending remote ticket or a woken root still owes
  /// the loop one turn before it may park.
  #[inline]
  fn has_wake_work(&self) -> bool {
    self.ctx.has_queued() || self.ctx.wake_sink().has_pending() || self.root.is_woken()
  }

  /// Polls the root future once when a wake mark is pending.
  ///
  /// Returns the output when the future completes. The pre-drive and post-drive
  /// root polls share this path, so a remote mark refreshes the spin budget the
  /// same way on both and neither copy can drift from the other.
  #[inline]
  fn poll_root<F: Future>(
    &self,
    mut fut: Pin<&mut F>,
    cx: &mut Context<'_>,
    spin_budget: &mut usize,
    remote_spin_budget: &mut u8,
  ) -> Option<F::Output> {
    let taken = self.root.take_woken();
    if taken.remote {
      *remote_spin_budget = SHORT_SPIN_CNT as u8;
    }
    if taken.woken {
      *spin_budget = (*spin_budget).saturating_sub(1);
      if let Poll::Ready(out) = fut.as_mut().poll(cx) {
        return Some(out);
      }
    }
    None
  }

  /// Advances the wheel to the current reading before one turn, or marks the
  /// reading stale when nothing on this turn needs time.
  ///
  /// A turn with no armed timer and no reclaim work cannot advance anything, so
  /// it skips the clock read. The reading it leaves behind then lags the
  /// timeline, and the next relative deadline or interval tick refreshes it
  /// through the context's clock before resolving against it.
  #[inline]
  pub(crate) fn advance_turn_time(&self, dirty: bool) {
    // An armed timer makes every turn resolve against a fresh reading. A
    // timer-free loop only touches the clock when reclaim work exists, which the
    // caller samples once per throttle window, so an idle or timerless hot loop
    // issues no `clock.now_ns()` call at all.
    if self.ctx.next_deadline_ns().is_some() || dirty {
      let now_ns = self.clock.now_ns();
      self.ctx.advance_time_entered(now_ns);
      self.ctx.arm_preempt(now_ns);
    } else {
      self.ctx.mark_time_stale();
    }
  }

  /// Advances the wheel and runs the 1 Hz idle reclaim when its deadline passed.
  ///
  /// `dirty` reports whether the context or the driver holds reclaimable state.
  /// A clean turn with `anchor_when_clean` moves the anchor forward, so a later
  /// transition to dirty schedules the next tick one interval away instead of
  /// reclaiming on the very next turn.
  #[inline]
  pub(crate) fn advance_and_reclaim(&self, dirty: bool, anchor_when_clean: bool) {
    self.advance_turn_time(dirty);
    let now = self.ctx.wheel_now_ns();
    if dirty {
      // A clock at `u64::MAX` has no next interval, so a checked add turns the
      // overflow into "never due" instead of wrapping.
      if let Some(reclaim_due) = self.last_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS)
        && now >= reclaim_due
      {
        self.last_reclaim_ns.set(now);
        self.driver.reclaim_idle();
        self.ctx.wake_sink().trim_spare();
      }
    } else if anchor_when_clean {
      self.last_reclaim_ns.set(now);
    }
  }

  /// Runs `fut` on the calling thread until it finishes.
  ///
  /// # Panics
  ///
  /// Panics on nested calls or when the underlying driver returns a fatal error
  /// other than [`ErrorKind::Interrupted`].
  pub fn block_on<F: Future>(&self, fut: F) -> F::Output {
    self.try_block_on(fut).expect("executor driver failed")
  }

  /// Runs `fut` on the calling thread until it finishes, propagating driver errors.
  ///
  /// One round drains remote tickets, advances the wheel and the 1 Hz reclaim
  /// tick, polls at most [`COOP_BUDGET`] queued tasks, harvests I/O when that
  /// budget was reached or the root keeps waking itself, and finally parks in
  /// `submit_wait` only when no local work and no pending ticket remain. A wake
  /// that crossed a core boundary earns a short, halving spin before the park; a
  /// turn without one parks immediately. Only [`ErrorKind::Interrupted`] is
  /// retried; any other driver error is returned immediately.
  ///
  /// # Errors
  ///
  /// Returns the driver error from `submit_wait` or `flush_submit` whenever it
  /// is not [`ErrorKind::Interrupted`].
  ///
  /// # Panics
  ///
  /// Panics when called from inside a future already driven by this executor,
  /// which would otherwise recurse into the same loop on one thread.
  pub fn try_block_on<F: Future>(&self, fut: F) -> IoResult<F::Output> {
    assert!(
      !self.in_block_on.replace(true),
      "nested block_on on the same executor"
    );
    let _reset = BlockOnGuard {
      flag: &self.in_block_on,
    };
    let _enter = self.ctx.enter();
    let mut fut = pin!(fut);
    let root_waker = self.root.waker();
    let mut cx = Context::from_waker(&root_waker);
    self.root.mark_woken();
    // Polls left before the loop harvests I/O even while the root future keeps
    // waking itself. Without this bound an always-waking root never lets the
    // loop park, so a queued completion would never be delivered. The budget is
    // read again on every turn, so a caller may retune a running loop.
    let mut spin_budget = usize::from(self.poll_budget.get().coop.get());
    // Spins left before the loop parks, refreshed only by a wake that actually
    // crossed a core boundary. A pure single-core I/O loop therefore never spins,
    // while a producer that just handed a ticket back earns a short look for the
    // follow-up wake it is about to raise. The budget decays by half after every
    // spin that found nothing, so a burst converges to a kernel wait.
    let mut remote_spin_budget: u8 = 0;
    // Turns left before the timer-free loop samples the clock for the 1 Hz
    // reclaim tick. The first turn and every turn right after an I/O harvest
    // sample at once, so a parked loop reclaims promptly while a busy timerless
    // loop reads the clock once per 64 turns instead of once per turn.
    let mut reclaim_turn: u8 = 0;
    loop {
      let budget = self.poll_budget.get();
      let coop = usize::from(budget.coop.get());
      // Step 1: drain the wake-ups and destructor tickets of remote threads.
      if self.ctx.drain_remote_entered() > 0 {
        remote_spin_budget = SHORT_SPIN_CNT as u8;
      }
      // Step 2: advance the wheel to the current reading and run the 1 Hz
      // reclamation of the driver. A clock at `u64::MAX` has no next interval,
      // so the overflow is simply treated as "never due" instead of wrapping.
      // A loop with no armed timer and no reclaim work cannot advance time, so
      // it skips the clock read and leaves the cooperative slice armed by the
      // last real reading; `need_preempt` rebuilds that slice from the monotonic
      // clock as soon as it expires. On the 1/64 sample turn a timer-free loop
      // still refreshes `cached_now_ns` once so readers never stall at zero.
      let dirty =
        reclaim_turn == 0 && (self.ctx.has_dirty_reclaim() || self.driver.has_dirty_reclaim());
      self.advance_and_reclaim(dirty, false);
      if reclaim_turn == 0 && !dirty && self.ctx.next_deadline_ns().is_none() {
        self.ctx.set_cached_now_ns(self.clock.now_ns());
      }
      reclaim_turn = reclaim_turn.wrapping_add(1) & RECLAIM_SAMPLE_MASK;
      // Step 3: poll the root future, then one cooperative budget of tasks.
      if let Some(out) = self.poll_root(
        fut.as_mut(),
        &mut cx,
        &mut spin_budget,
        &mut remote_spin_budget,
      ) {
        return Ok(out);
      }
      let stat = self.ctx.drive_budget_entered(coop);
      spin_budget = spin_budget.saturating_sub(stat.polled);
      if stat.has_more || stat.polled == coop || spin_budget == 0 {
        // The budget ran out mid-burst or the spin bound was reached, so
        // completions may already wait. The driver contract only submits in
        // `flush_submit`, so harvest with a zero-bounded wait; otherwise the
        // root future or a task that always re-queues itself would keep the
        // loop busy and starve every I/O completion.
        ignore_interrupted(self.driver.submit_wait(Some(Duration::ZERO)))?;
        spin_budget = coop;
        // A completion harvest is the moment the driver may have released
        // reclaimable memory, so the next turn samples the clock at once.
        reclaim_turn = 0;
      }
      if let Some(out) = self.poll_root(
        fut.as_mut(),
        &mut cx,
        &mut spin_budget,
        &mut remote_spin_budget,
      ) {
        return Ok(out);
      }
      // Step 4: spin while local work is queued, otherwise park the loop.
      // Ready local tasks keep their SQEs queued for the zero-bounded harvest
      // above or for the park below, so a whole burst amortizes into one submit.
      if self.has_wake_work() {
        continue;
      }
      // Step 4b: a producer that just woke this core often raises its next wake
      // within a few hundred nanoseconds, and a park/unpark round trip costs far
      // more. Only a remote wake refreshed the budget, so a pure single-core I/O
      // loop reaches this point with `remote_spin_budget == 0` and spins no time
      // before the kernel wait. A spin that finds a pending ticket or root wake
      // refreshes the budget for the next turn; a spin that finds nothing halves
      // it, so a stale producer converges to the kernel wait instead of polling
      // forever.
      if remote_spin_budget > 0 {
        let mut spun = 0u8;
        while spun < remote_spin_budget {
          if self.has_wake_work() {
            break;
          }
          spin_loop();
          spun += 1;
        }
        if self.has_wake_work() {
          remote_spin_budget = SHORT_SPIN_CNT as u8;
          continue;
        }
        remote_spin_budget >>= 1;
      }
      // A busy-poll budget keeps the core in user space for a bounded window
      // before it hands the core back to the kernel. Every round harvests with
      // a zero-bounded wait, so a completion that lands inside the window is
      // delivered without a park/wake round trip. The round bound keeps the
      // window finite when the clock does not advance (a deterministic mock).
      if budget.spin_us > 0 {
        let deadline_ns = u64::from(budget.spin_us) * NS_PER_US;
        let start_ns = self.clock.now_ns();
        let mut round = 0u32;
        while round < BUSY_POLL_ROUND_MAX {
          ignore_interrupted(self.driver.submit_wait(Some(Duration::ZERO)))?;
          if self.has_wake_work() {
            break;
          }
          if self.clock.now_ns() - start_ns >= deadline_ns {
            break;
          }
          spin_loop();
          round += 1;
        }
        // The busy-poll harvest just touched the driver, so the next turn
        // samples the reclaim clock instead of waiting for the stride.
        reclaim_turn = 0;
        if self.has_wake_work() {
          continue;
        }
      }
      // The clock is read right before sleeping, so a timer armed during the
      // round above yields an exact remaining timeout instead of a stale one.
      // Only a driver that holds reclaimable caches bounds the wait with the
      // next 1 Hz tick, otherwise an empty loop would park for nothing; the
      // context reclaim hooks are already part of `next_wakeup_ns`. A clock at
      // `u64::MAX` has no next interval, so that deadline is dropped.
      let wakeup_ns = if self.driver.has_dirty_reclaim() {
        let reclaim_due = self.last_reclaim_ns.get().checked_add(RECLAIM_INTERVAL_NS);
        match (self.ctx.next_wakeup_ns(), reclaim_due) {
          (Some(timer), Some(reclaim)) => Some(timer.min(reclaim)),
          (timer, reclaim) => timer.or(reclaim),
        }
      } else {
        self.ctx.next_wakeup_ns()
      };
      // An unbounded park needs no clock reading and hands `submit_wait` a
      // plain `None`. When bounded, reuse `now_before_park` for park duration.
      let (now_before_park, timeout) = match wakeup_ns {
        Some(due) => {
          let now_ns = self.clock.now_ns();
          (
            Some(now_ns),
            Some(Duration::from_nanos(due.saturating_sub(now_ns))),
          )
        }
        None => (None, None),
      };
      if timeout == Some(Duration::ZERO) {
        // A deadline is already due but this turn skipped its clock read, so the
        // wheel and the reclaim ticks lag the timeline. Catching them up now
        // costs one clock read instead of an empty zero-timeout harvest on every
        // skipped turn until the 1/64 sampling turn. The driver-side 1 Hz tick
        // keeps its own gate, so a clean driver still reclaims nothing.
        let dirty = self.ctx.has_dirty_reclaim() || self.driver.has_dirty_reclaim();
        self.advance_and_reclaim(dirty, false);
        ignore_interrupted(self.driver.flush_submit())?;
        continue;
      }
      // Every producer that could satisfy this wait signals the root before it
      // parks: a remote ticket sets `wake_hook`, and a driver completion wakes
      // the root waker. A wake-up therefore never lands in a lost window.
      spin_budget = coop;
      // The sleep-edge handshake is only observable while another handle keeps
      // the gate shared. A standalone executor has no such producer, and its
      // inbox hook already wakes the driver, so the handshake is skipped.
      let shared = self.core_state.is_shared();
      if shared {
        // `enter_sleep` arms the shared gate and flushes every store buffer, so
        // the queue recheck below closes the lost-wakeup window.
        self.core_state.enter_sleep();
        if self.has_wake_work() {
          self.core_state.leave_sleep();
          ignore_interrupted(self.driver.flush_submit())?;
          continue;
        }
      }
      #[cfg(feature = "std")]
      let park_start_ns = match now_before_park {
        Some(ns) => ns,
        None => self.clock.now_ns(),
      };
      #[cfg(not(feature = "std"))]
      let _ = now_before_park;
      let wait_res = ignore_interrupted(self.driver.submit_wait(timeout));
      if shared {
        self.core_state.leave_sleep();
      }
      wait_res?;
      let park_end_ns = self.clock.now_ns();
      self.ctx.set_cached_now_ns(park_end_ns);
      #[cfg(feature = "std")]
      {
        let park_ns = park_end_ns.saturating_sub(park_start_ns);
        if park_ns >= WALL_RESYNC_PARK_NS
          || self.ctx.wall_elapsed_ge(park_end_ns, RECLAIM_INTERVAL_NS)
        {
          self.ctx.mark_wall_stale();
        }
      }
      self.ctx.fire_wake_hooks();
      // A park may last arbitrarily long, so the turn after it samples the
      // reclaim clock before deciding whether idle memory is due.
      reclaim_turn = 0;
    }
  }
}

impl<D: IoDriver, C: Clock> Clock for ExecutorWithClock<D, C> {
  /// Reports the context timeline, refreshing the wheel reading when a skipped
  /// turn left it behind.
  #[inline]
  fn now_ns(&self) -> u64 {
    self.ctx.now_ns()
  }
}

impl<D: IoDriver, C: Clock> LocalSpawn for ExecutorWithClock<D, C> {
  #[inline]
  fn spawn_boxed(&self, fut: Pin<Box<dyn Future<Output = ()>>>) {
    self.ctx.spawn_boxed(fut);
  }
}

impl<D: IoDriver, C: Clock> Drop for ExecutorWithClock<D, C> {
  fn drop(&mut self) {
    let prev = self.ui_disarm.borrow_mut().take();
    drop(prev);
    // Late wakers must find a closed signal instead of a loop that is gone.
    self.root.close();
    {
      let _guard = self.ctx.enter();
      self.ctx.shutdown_active();
    }
    // Keep Drop non-panicking: ignore interrupts and already-closed driver errors,
    // and surface any unexpected flush error in debug builds.
    if let Err(err) = self.driver.flush_submit() {
      debug_assert!(
        matches!(
          err.kind(),
          ErrorKind::Interrupted
            | ErrorKind::BrokenPipe
            | ErrorKind::NotConnected
            | ErrorKind::ConnectionReset
        ),
        "unexpected driver flush error during executor drop: {err:?}"
      );
    }
    self.driver.reclaim_idle();
    // The `ctx` field then drops, shutting down the timers, the reclaim hooks,
    // the remaining tasks and the blocking workers, before `driver` is released.
  }
}

/// Clears the re-entrancy flag of [`Executor::block_on`] and [`Executor::poll_step`] on
/// normal return and on unwind.
pub(crate) struct BlockOnGuard<'a> {
  /// Flag of the executor that entered the loop.
  pub(crate) flag: &'a Cell<bool>,
}

impl Drop for BlockOnGuard<'_> {
  fn drop(&mut self) {
    self.flag.set(false);
  }
}
