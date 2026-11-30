//! Symmetric per-core `!Send` service container [`Sharded`] built on top of
//! [`SpawnHub`] and [`Executor`](hio_exec::Executor).
//!
//! Each shard constructs its `!Send` service instance on its dedicated pinned
//! OS thread inside that thread's `Executor`, handles remote closures via
//! `invoke_on` / `invoke_on_all` / `map_reduce`, rolls back cleanly if any shard
//! fails initialization, and drains gracefully on `stop().await`.

use core::{
  any::{Any, type_name},
  cell::RefCell,
  future::{Future, poll_fn},
  marker::PhantomData,
  ops::{AsyncFn, AsyncFnOnce},
  ptr,
  result::Result as CoreResult,
  sync::atomic::{AtomicBool, AtomicPtr, AtomicU64, Ordering},
  task::{Poll, Waker},
};
use std::{
  rc::Rc,
  sync::{Arc, Condvar, Mutex, MutexGuard},
  thread::{self, Builder, JoinHandle},
};

use hio_exec::{CoreState, Executor};
use hio_queue::CachePad;
use hio_trait::{CoreId, ErrorKind, IoDriver, IoError, IoResult, RemoteWake};

use crate::{
  error::{MeshError, Result},
  spawn::{RemoteJoinHandle, SpawnClient, SpawnHub, SpawnWorker},
  wake::WakeMatrix,
};

/// Monotonic generator for [`Sharded`] container identifiers.
static NEXT_SHARDED_ID: AtomicU64 = AtomicU64::new(1);

/// Per-worker lookup table mapping `sharded_id` to its thread-local `!Send` service.
type ShardSlotLi = RefCell<Vec<(u64, Rc<dyn Any>)>>;

thread_local! {
  /// Per-worker lookup table mapping `sharded_id` to its thread-local `!Send`
  /// service `Rc<dyn Any>`. Entries are always removed before thread exit.
  static SHARD_SLOT_LI: ShardSlotLi = const { RefCell::new(Vec::new()) };
}

/// Inserts `(id, svc)` on worker start and removes it on drop before executor exit.
struct ShardSlotGuard {
  id: u64,
}

impl ShardSlotGuard {
  fn enter(id: u64, svc: Rc<dyn Any>) -> Self {
    SHARD_SLOT_LI.with(|li| li.borrow_mut().push((id, svc)));
    Self { id }
  }
}

impl Drop for ShardSlotGuard {
  fn drop(&mut self) {
    let _ = SHARD_SLOT_LI.try_with(|li| {
      if let Ok(mut li) = li.try_borrow_mut() {
        li.retain(|(k, _)| *k != self.id);
      }
    });
  }
}

/// Resolves the typed `!Send` service registered on the current worker thread.
fn current_shard_service<T: 'static>(id: u64) -> Option<Rc<T>> {
  SHARD_SLOT_LI
    .try_with(|li| {
      li.try_borrow()
        .ok()?
        .iter()
        .find(|(k, _)| *k == id)
        .and_then(|(_, any)| Rc::clone(any).downcast::<T>().ok())
    })
    .ok()
    .flatten()
}

/// Object-safe wrapper around [`RemoteWake`].
trait WakeFn: Send + Sync {
  fn wake(&self) -> IoResult<()>;
  fn wake_from_core(&self, core: CoreId) -> IoResult<()>;
}

impl<W: RemoteWake> WakeFn for W {
  fn wake(&self) -> IoResult<()> {
    RemoteWake::wake(self)
  }

  fn wake_from_core(&self, core: CoreId) -> IoResult<()> {
    RemoteWake::wake_from_core(self, core)
  }
}

/// Erased [`RemoteWake`] avoiding extra type parameters on [`Sharded`].
#[derive(Clone)]
struct ErasedWake(Arc<dyn WakeFn>);

impl ErasedWake {
  fn new<W: RemoteWake>(wake: W) -> Self {
    Self(Arc::new(wake))
  }
}

impl RemoteWake for ErasedWake {
  fn wake(&self) -> IoResult<()> {
    self.0.wake()
  }

  fn wake_from_core(&self, core: CoreId) -> IoResult<()> {
    self.0.wake_from_core(core)
  }
}

/// One retired waker box waiting for the slot to drop.
struct RetiredWake {
  /// Waker box no producer reads any more.
  waker: *mut Waker,
  /// Next retired box.
  next: *mut RetiredWake,
}

/// Cross-thread waker slot shared between producers and one shard worker loop.
///
/// The shard registers its loop waker before it reports phase-2 readiness and
/// re-registers on every poll, so every `invoke_on`, `invoke_on_all` or `stop`
/// issued after [`Sharded::start_with_arg`] returns finds a live waker. A wake
/// clones the stored waker instead of taking it, which keeps it registered for
/// every later round and avoids a take/re-register dance between polls.
///
/// Publishing and waking are lock-free: the current waker is an atomic pointer
/// and a replaced box is retired on an atomic list, freed only when the slot
/// itself drops. A producer holding a retired pointer therefore always reads a
/// live waker, and a registration racing a take either stores a box the waiter
/// clears or observes the completion on its second check.
struct WakeSlot {
  /// Current waker box, or null before the first registration.
  current: AtomicPtr<Waker>,
  /// Head of the retired waker boxes, freed with the slot.
  retired: AtomicPtr<RetiredWake>,
}

impl WakeSlot {
  fn new() -> Self {
    Self {
      current: AtomicPtr::new(ptr::null_mut()),
      retired: AtomicPtr::new(ptr::null_mut()),
    }
  }

  /// Retires `waker` until the slot drops.
  fn retire(&self, waker: *mut Waker) {
    let node = Box::into_raw(Box::new(RetiredWake {
      waker,
      next: ptr::null_mut(),
    }));
    let mut head = self.retired.load(Ordering::Relaxed);
    loop {
      // SAFETY: `node` is a fresh box this call owns until the compare-exchange
      // publishes it.
      unsafe { (*node).next = head };
      match self
        .retired
        .compare_exchange_weak(head, node, Ordering::Release, Ordering::Relaxed)
      {
        Ok(_) => return,
        Err(cur) => head = cur,
      }
    }
  }

  fn set_waker(&self, waker: &Waker) {
    let cur = self.current.load(Ordering::Acquire);
    if !cur.is_null() {
      // SAFETY: the current box stays alive until the slot drops, and this is
      // the only writer that replaces it.
      if unsafe { (*cur).will_wake(waker) } {
        return;
      }
    }
    // Cloned only after the `will_wake` check, so a re-poll that targets the
    // already stored waker costs no allocation.
    let fresh = Box::into_raw(Box::new(waker.clone()));
    let old = self.current.swap(fresh, Ordering::AcqRel);
    if !old.is_null() {
      self.retire(old);
    }
  }

  fn clear(&self) {
    let old = self.current.swap(ptr::null_mut(), Ordering::AcqRel);
    if !old.is_null() {
      self.retire(old);
    }
  }

  fn wake(&self) {
    let ptr = self.current.load(Ordering::Acquire);
    if !ptr.is_null() {
      // SAFETY: a retired box is freed only when the slot drops, and a live
      // caller holds the slot.
      let waker = unsafe { (*ptr).clone() };
      waker.wake();
    }
  }

  fn wake_take(&self) {
    let old = self.current.swap(ptr::null_mut(), Ordering::AcqRel);
    if !old.is_null() {
      // SAFETY: the swap gave this call the only handle to the box.
      let waker = unsafe { (*old).clone() };
      self.retire(old);
      waker.wake();
    }
  }
}

impl Drop for WakeSlot {
  fn drop(&mut self) {
    let current = *self.current.get_mut();
    if !current.is_null() {
      // SAFETY: the slot owns the current box and no other thread reaches it.
      drop(unsafe { Box::from_raw(current) });
    }
    let mut node = *self.retired.get_mut();
    while !node.is_null() {
      // SAFETY: every retired node comes from `Box::into_raw` in `retire`.
      let boxed = unsafe { Box::from_raw(node) };
      node = boxed.next;
      // SAFETY: the retired node owned exactly one waker box.
      drop(unsafe { Box::from_raw(boxed.waker) });
    }
  }
}

/// One worker's shutdown completion signal observed by [`Sharded::stop`].
///
/// `done` is published before the waiter is taken, and a poll rechecks it after
/// storing its waker, so a completion that lands between the two reads either
/// wakes the stored waker or is observed by the second read. Re-polling the
/// same signal is therefore always safe.
struct DoneSignal {
  done: AtomicBool,
  /// Waker registered by the poll that is still waiting, shared with the
  /// [`WakeSlot`] adapter used by the shard loops.
  waiter: WakeSlot,
}

impl DoneSignal {
  fn new() -> Self {
    Self {
      done: AtomicBool::new(false),
      waiter: WakeSlot::new(),
    }
  }

  fn mark_done(&self) {
    self.done.store(true, Ordering::Release);
    self.waiter.wake_take();
  }

  fn poll_done(&self, waker: &Waker) -> Poll<()> {
    if self.done.load(Ordering::Acquire) {
      return Poll::Ready(());
    }
    self.waiter.set_waker(waker);
    if self.done.load(Ordering::Acquire) {
      self.waiter.clear();
      return Poll::Ready(());
    }
    Poll::Pending
  }
}

/// Marks its shard's [`DoneSignal`] when the worker thread leaves.
///
/// Living longer than the executor and the service, it runs on the normal path
/// and during an unwind, so `stop` can never wait on a thread that already left.
struct DoneGuard<'a> {
  sig: &'a DoneSignal,
}

impl<'a> DoneGuard<'a> {
  fn new(sig: &'a DoneSignal) -> Self {
    Self { sig }
  }
}

impl Drop for DoneGuard<'_> {
  fn drop(&mut self) {
    self.sig.mark_done();
  }
}

/// Startup stage a shard failed in, used to report the failure upstream.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StartupPhase {
  /// Driver construction never completed.
  Driver,
  /// Driver succeeded but the `!Send` service constructor failed.
  Service,
}

/// Coordinator verdict handed to every shard loop.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StartupVerdict {
  /// The coordinator still waits for its siblings.
  Pending,
  /// Every shard initialized; enter the run loop.
  Run,
  /// Startup failed; leave without running.
  Abort,
}

/// Shared rendezvous coordinating two-phase startup and rollback across N shards.
struct StartupSync {
  state: Mutex<StartupState>,
  cond: Condvar,
}

struct StartupState {
  phase1_li: Vec<Option<(ErasedWake, CoreState)>>,
  phase1_ready: usize,
  phase1_failed: bool,
  spawn_li: Option<Vec<Option<SpawnWorker<ErasedWake>>>>,
  phase2_ready: usize,
  phase2_failed: bool,
  verdict: StartupVerdict,
  /// Display of the first failure recorded during startup; the coordinator
  /// reports it instead of a bare failure flag.
  first_err: Option<String>,
  /// Portable classification of the first failure.
  first_kind: ErrorKind,
  /// Backend failure behind the first one, when the reporter had an `IoError`.
  first_src: Option<IoError>,
}

impl StartupSync {
  #[expect(
    clippy::disallowed_methods,
    reason = "the shard startup rendezvous blocks the spawning thread until every core reports"
  )]
  fn new(core_cnt: usize) -> Self {
    Self {
      state: Mutex::new(StartupState {
        phase1_li: (0..core_cnt).map(|_| None).collect(),
        phase1_ready: 0,
        phase1_failed: false,
        spawn_li: None,
        phase2_ready: 0,
        phase2_failed: false,
        verdict: StartupVerdict::Pending,
        first_err: None,
        first_kind: ErrorKind::Other,
        first_src: None,
      }),
      cond: Condvar::new(),
    }
  }

  fn lock(&self) -> MutexGuard<'_, StartupState> {
    self
      .state
      .lock()
      .unwrap_or_else(|poison| poison.into_inner())
  }

  fn wait<'a>(&self, state: MutexGuard<'a, StartupState>) -> MutexGuard<'a, StartupState> {
    self
      .cond
      .wait(state)
      .unwrap_or_else(|poison| poison.into_inner())
  }

  /// Records why startup failed; the first reason wins and later ones keep it.
  fn record_err(&self, reason: String) {
    self.record_failure(reason, ErrorKind::Other, None);
  }

  /// Records a driver failure together with its portable classification.
  fn record_io_err(&self, reason: String, err: IoError) {
    self.record_failure(reason, err.kind(), Some(err));
  }

  /// Stores the first failure with the classification and source that describe it.
  fn record_failure(&self, reason: String, kind: ErrorKind, source: Option<IoError>) {
    let mut state = self.lock();
    if state.first_err.is_none() {
      state.first_err = Some(reason);
      state.first_kind = kind;
      state.first_src = source;
    }
  }

  /// Takes the recorded failure as the startup error.
  ///
  /// A shard that left without reporting one (an unwind, for example) still
  /// produces a classified error with a generic reason.
  fn take_failure(&self) -> MeshError {
    let mut state = self.lock();
    let reason = state
      .first_err
      .take()
      .unwrap_or_else(|| "no cause reported".to_owned());
    MeshError::InitFailed {
      reason,
      kind: state.first_kind,
      source: state.first_src.take(),
    }
  }

  /// Records `phase` as failed and rejects every shard still blocked here.
  fn fail(&self, phase: StartupPhase) {
    let mut state = self.lock();
    if phase == StartupPhase::Driver {
      state.phase1_failed = true;
    }
    state.phase2_failed = true;
    state.verdict = StartupVerdict::Abort;
    self.cond.notify_all();
  }

  /// Same as [`Self::fail`] for a coordinator that already holds the lock.
  fn fail_locked(&self, state: &mut StartupState) {
    state.phase1_failed = true;
    state.phase2_failed = true;
    state.verdict = StartupVerdict::Abort;
    self.cond.notify_all();
  }
}

/// Aborts a shard unless it reached the run loop, including during an unwind.
///
/// Holding its own [`Arc`] keeps the guard movable alongside the shard locals;
/// a borrowed guard could not be moved into the worker future while `startup`
/// moved with it.
struct FailGuard {
  startup: Arc<StartupSync>,
  phase: StartupPhase,
  armed: bool,
}

impl FailGuard {
  fn new(startup: &Arc<StartupSync>, phase: StartupPhase) -> Self {
    Self {
      startup: Arc::clone(startup),
      phase,
      armed: true,
    }
  }

  fn disarm(&mut self) {
    self.armed = false;
  }
}

impl Drop for FailGuard {
  fn drop(&mut self) {
    if self.armed {
      self.startup.fail(self.phase);
    }
  }
}

/// Everything one shard thread needs.
///
/// Grouping the startup handles keeps the thread entry point to one argument and
/// makes the ownership transfer across the thread boundary explicit.
struct WorkerCtx<A, DF, En, Init> {
  /// Identifier shared by every shard of one [`Sharded`] container.
  sharded_id: u64,
  /// Dense index of the owning core.
  core_idx: usize,
  /// Core argument moved onto the owning thread.
  arg: A,
  /// Driver factory shared with the sibling shards.
  driver_fn: Arc<DF>,
  /// Guard installer shared with the sibling shards.
  enter_fn: Arc<En>,
  /// Shard constructor shared with the sibling shards.
  init: Arc<Init>,
  /// Two-phase startup rendezvous shared with the coordinator.
  startup: Arc<StartupSync>,
  /// Shutdown flag shared by every shard thread.
  stop_flag: Arc<AtomicBool>,
  /// Waker slots used to re-poll the shard loops, padded so cross-core wakes
  /// never share a cache line between adjacent slots.
  wake_li: Arc<[CachePad<WakeSlot>]>,
  /// Shutdown completion signals observed by `stop`, padded for the same
  /// false-sharing reason as [`WorkerCtx::wake_li`].
  done_li: Arc<[CachePad<DoneSignal>]>,
  /// Timer-wheel tick every shard executor uses.
  tick_ns: u64,
}

impl<A, DF, En, Init> WorkerCtx<A, DF, En, Init> {
  /// Runs one shard thread from driver construction to loop exit.
  fn run<D, E, T, G>(self)
  where
    A: Send + 'static,
    D: IoDriver + 'static,
    DF: Fn(usize, A) -> IoResult<Rc<D>> + Send + Sync + 'static,
    En: Fn(&Rc<D>) -> G + Send + Sync + 'static,
    G: 'static,
    Init: Fn(usize) -> CoreResult<T, E> + Send + Sync + 'static,
    E: Send + 'static,
    T: 'static,
  {
    let WorkerCtx {
      sharded_id,
      core_idx,
      arg,
      driver_fn,
      enter_fn,
      init,
      startup,
      stop_flag,
      wake_li,
      done_li,
      tick_ns,
    } = self;

    // Declared first so it drops last: `done` then means the service and the
    // executor are already released, and an unwind still publishes it.
    let _done = DoneGuard::new(&done_li[core_idx]);

    let mut driver_guard = FailGuard::new(&startup, StartupPhase::Driver);
    let driver = match driver_fn(core_idx, arg) {
      Ok(driver) => driver,
      // Leaving now drops `driver_guard`, which aborts the rendezvous and wakes
      // the coordinator and every sibling still waiting on it.
      Err(e) => {
        // The driver error is an `IoError`, so its kind and value are kept as
        // the classified cause of the startup failure.
        startup.record_io_err(format!("driver init failed on core {core_idx}: {e}"), e);
        return;
      }
    };
    // Installed before the executor exists and dropped after it, so the guard
    // covers `init`, every `invoke_on` and the teardown that follows them.
    let _enter_guard = enter_fn(&driver);
    let exec = Executor::with_tick_ns(driver, tick_ns);
    let erased_wake = ErasedWake::new(exec.local_wake());
    let core_state = exec.core_state().clone();

    // Phase 1: publish the loop wake handle and wait for the coordinator's split.
    let spawn_worker = {
      let mut state = startup.lock();
      state.phase1_li[core_idx] = Some((erased_wake, core_state));
      state.phase1_ready += 1;
      startup.cond.notify_all();
      while state.spawn_li.is_none() && !state.phase1_failed {
        state = startup.wait(state);
      }
      state
        .spawn_li
        .as_mut()
        .and_then(|spawn_li| spawn_li.get_mut(core_idx))
        .and_then(Option::take)
    };
    let Some(spawn_worker) = spawn_worker else {
      return;
    };
    driver_guard.disarm();

    // Phase 2: build the `!Send` service on this thread and run until stopped.
    let mut settle_guard = FailGuard::new(&startup, StartupPhase::Service);
    exec.block_on(async move {
      let svc = match init(core_idx) {
        Ok(svc) => svc,
        // Leaving now drops `settle_guard`, which aborts the rendezvous and
        // wakes the coordinator and every sibling still waiting on it. The
        // error type carries no `Display` bound, so only its type is reported.
        Err(_) => {
          startup.record_err(format!(
            "service init failed on core {core_idx}: {}",
            type_name::<E>()
          ));
          return;
        }
      };
      let svc = Rc::new(svc);
      let _slot = ShardSlotGuard::enter(sharded_id, svc);

      let mut announced = false;
      let worker_fut = poll_fn(|cx| {
        // Re-register on every poll; `set_waker` short-circuits on `will_wake`,
        // so the steady poll costs no clone or store.
        wake_li[core_idx].set_waker(cx.waker());
        if !announced {
          announced = true;
          // The registration above precedes the readiness publish, so a wake
          // issued once `start_with_arg` returns always reaches this loop.
          let mut state = startup.lock();
          state.phase2_ready += 1;
          startup.cond.notify_all();
          while state.verdict == StartupVerdict::Pending {
            state = startup.wait(state);
          }
          if state.verdict != StartupVerdict::Run {
            return Poll::Ready(());
          }
          settle_guard.disarm();
        }
        // `stop` owns the container, so no producer can enqueue after the flag
        // is published and one exhaustive drain empties every earlier job.
        spawn_worker.drain_on_core(usize::MAX);
        if stop_flag.load(Ordering::Acquire) {
          return Poll::Ready(());
        }
        Poll::Pending
      });
      worker_fut.await;
    });
  }
}

/// Symmetric container owning one `!Send` service instance `T` on each worker core.
pub struct Sharded<T: 'static> {
  id: u64,
  client: SpawnClient<ErasedWake>,
  wake_li: Arc<[CachePad<WakeSlot>]>,
  done_li: Arc<[CachePad<DoneSignal>]>,
  stop_flag: Arc<AtomicBool>,
  thread_li: Vec<Option<JoinHandle<()>>>,
  stop_requested: bool,
  _marker: PhantomData<fn() -> T>,
}

impl<T: 'static> Sharded<T> {
  /// Starts `core_cnt` dedicated shard threads with default unit core arguments.
  pub fn start_with<D, DF, Init, E>(core_cnt: usize, driver_fn: DF, init: Init) -> Result<Self>
  where
    D: IoDriver + 'static,
    DF: Fn(usize) -> IoResult<Rc<D>> + Send + Sync + 'static,
    Init: Fn(usize) -> CoreResult<T, E> + Send + Sync + 'static,
    E: Send + 'static,
  {
    let arg_li = vec![(); core_cnt];
    Self::start_with_arg(arg_li, move |core, ()| driver_fn(core), init)
  }

  /// Starts one dedicated shard thread per element of `arg_li`, moving each element
  /// onto its owning worker thread to pin CPU / build its [`IoDriver`], and
  /// running `init(core_idx)` on each worker to build `!Send` shard state `T`.
  ///
  /// If any thread spawn, driver initialization or shard constructor fails, every
  /// already-initialized shard is rolled back cleanly before returning
  /// [`MeshError::InitFailed`], carrying the first failure a shard reported. A
  /// panic inside a shard aborts the process under the release
  /// `panic = "immediate-abort"` profile; in an unwinding build the same
  /// rendezvous reports the failure and the coordinator joins the thread.
  pub fn start_with_arg<A, D, DF, Init, E>(
    arg_li: Vec<A>,
    driver_fn: DF,
    init: Init,
  ) -> Result<Self>
  where
    A: Send + 'static,
    D: IoDriver + 'static,
    DF: Fn(usize, A) -> IoResult<Rc<D>> + Send + Sync + 'static,
    Init: Fn(usize) -> CoreResult<T, E> + Send + Sync + 'static,
    E: Send + 'static,
  {
    Self::start_with_enter_tick(arg_li, driver_fn, |_| (), init, hio_exec::NS_PER_TICK)
  }

  /// Starts one shard thread per element of `arg_li` and installs a per-worker
  /// enter guard that lives for the whole shard.
  ///
  /// `enter_fn` runs on its own worker thread as soon as the driver exists. The
  /// returned guard is dropped only after that thread's executor and `!Send`
  /// service are gone, so it covers `init` and every `invoke_on` call. A guard
  /// that installs a thread-local driver context therefore makes free functions
  /// such as `hio::current_driver` valid inside shard calls.
  #[inline]
  pub fn start_with_enter<A, D, DF, En, G, Init, E>(
    arg_li: Vec<A>,
    driver_fn: DF,
    enter_fn: En,
    init: Init,
  ) -> Result<Self>
  where
    A: Send + 'static,
    D: IoDriver + 'static,
    DF: Fn(usize, A) -> IoResult<Rc<D>> + Send + Sync + 'static,
    En: Fn(&Rc<D>) -> G + Send + Sync + 'static,
    G: 'static,
    Init: Fn(usize) -> CoreResult<T, E> + Send + Sync + 'static,
    E: Send + 'static,
  {
    Self::start_with_enter_tick(arg_li, driver_fn, enter_fn, init, hio_exec::NS_PER_TICK)
  }

  /// Starts one shard thread per element of `arg_li` with an explicit timer tick.
  ///
  /// Every shard executor is built with `tick_ns`, so a runtime tuned through its
  /// hardware profile hands the same wheel resolution to the shard loops it
  /// spawns instead of the fixed default.
  pub fn start_with_enter_tick<A, D, DF, En, G, Init, E>(
    arg_li: Vec<A>,
    driver_fn: DF,
    enter_fn: En,
    init: Init,
    tick_ns: u64,
  ) -> Result<Self>
  where
    A: Send + 'static,
    D: IoDriver + 'static,
    DF: Fn(usize, A) -> IoResult<Rc<D>> + Send + Sync + 'static,
    En: Fn(&Rc<D>) -> G + Send + Sync + 'static,
    G: 'static,
    Init: Fn(usize) -> CoreResult<T, E> + Send + Sync + 'static,
    E: Send + 'static,
  {
    let core_cnt = arg_li.len();
    if core_cnt == 0 {
      return Err(MeshError::ZeroCore);
    }

    let id = NEXT_SHARDED_ID.fetch_add(1, Ordering::Relaxed);
    let driver_fn = Arc::new(driver_fn);
    let enter_fn = Arc::new(enter_fn);
    let init = Arc::new(init);
    let sync = Arc::new(StartupSync::new(core_cnt));
    let stop_flag = Arc::new(AtomicBool::new(false));
    let wake_li: Arc<[CachePad<WakeSlot>]> = (0..core_cnt)
      .map(|_| CachePad::new(WakeSlot::new()))
      .collect();
    let done_li: Arc<[CachePad<DoneSignal>]> = (0..core_cnt)
      .map(|_| CachePad::new(DoneSignal::new()))
      .collect();

    let mut thread_li = Vec::with_capacity(core_cnt);
    for (core_idx, arg) in arg_li.into_iter().enumerate() {
      let ctx = WorkerCtx {
        sharded_id: id,
        core_idx,
        arg,
        driver_fn: Arc::clone(&driver_fn),
        enter_fn: Arc::clone(&enter_fn),
        init: Arc::clone(&init),
        startup: Arc::clone(&sync),
        stop_flag: Arc::clone(&stop_flag),
        wake_li: Arc::clone(&wake_li),
        done_li: Arc::clone(&done_li),
        tick_ns,
      };
      let jh = Builder::new()
        .name(format!("hio-shard-{core_idx}"))
        .spawn(move || ctx.run::<D, E, T, G>());
      match jh {
        Ok(handle) => thread_li.push(Some(handle)),
        Err(e) => {
          let err = IoError::from(e);
          sync.record_io_err(format!("shard thread {core_idx} spawn failed: {err}"), err);
          sync.fail(StartupPhase::Driver);
          join_all_handle_li(&mut thread_li);
          return Err(sync.take_failure());
        }
      }
    }

    // Phase 1: wait for every thread to construct its `IoDriver` and `Executor`.
    let client = {
      let mut state = sync.lock();
      while state.phase1_ready < core_cnt && !state.phase1_failed {
        state = sync.wait(state);
      }
      if state.phase1_failed {
        abort_start(&sync, state, &mut thread_li);
        return Err(sync.take_failure());
      }
      let pair_li: Vec<(ErasedWake, CoreState)> = state
        .phase1_li
        .iter_mut()
        .filter_map(Option::take)
        .collect();
      if pair_li.len() != core_cnt {
        abort_start(&sync, state, &mut thread_li);
        return Err(MeshError::InitFailed {
          reason: format!(
            "only {}/{} shards published a wake handle",
            pair_li.len(),
            core_cnt
          ),
          kind: ErrorKind::Other,
          source: None,
        });
      }
      let Ok(wake_matrix) = WakeMatrix::new_with_state(pair_li) else {
        abort_start(&sync, state, &mut thread_li);
        return Err(sync.take_failure());
      };
      let (spawn_li, client) = SpawnHub::new(wake_matrix).split();
      state.spawn_li = Some(spawn_li.into_iter().map(Some).collect());
      sync.cond.notify_all();
      client
    };

    // Phase 2: wait for every core to construct `T`, install its loop waker and report outcome.
    {
      let mut state = sync.lock();
      while state.phase2_ready < core_cnt && !state.phase2_failed {
        state = sync.wait(state);
      }
      if state.phase2_failed {
        abort_start(&sync, state, &mut thread_li);
        return Err(sync.take_failure());
      }
      state.verdict = StartupVerdict::Run;
      sync.cond.notify_all();
    }

    Ok(Self {
      id,
      client,
      wake_li,
      done_li,
      stop_flag,
      thread_li,
      stop_requested: false,
      _marker: PhantomData,
    })
  }

  /// Number of shards managed by this container.
  #[inline]
  pub fn core_cnt(&self) -> usize {
    self.client.core_cnt()
  }

  /// Runs `f(&shard)` on `core` (even when the returned future is `!Send`) and returns `R`.
  pub fn invoke_on<F, R>(&self, core: usize, f: F) -> impl Future<Output = Result<R>> + use<T, F, R>
  where
    F: AsyncFnOnce(&T) -> R + Send + 'static,
    R: Send + 'static,
  {
    let handle = self.spawn_shard_call(core, f);
    async move { handle?.await? }
  }

  /// Invokes `f(&shard)` concurrently across every core `0..core_cnt` and gathers their outputs.
  pub async fn invoke_on_all<F, R>(&self, f: F) -> Result<Vec<R>>
  where
    F: AsyncFn(&T) -> R + Clone + Send + Sync + 'static,
    R: Send + 'static,
  {
    let n = self.core_cnt();
    let mut handle_li = Vec::with_capacity(n);
    for core in 0..n {
      handle_li.push(self.spawn_shard_call(core, f.clone())?);
    }
    let mut out_li = Vec::with_capacity(n);
    for handle in handle_li {
      out_li.push(handle.await??);
    }
    Ok(out_li)
  }

  /// Executes `f(&shard)` concurrently on all shards and folds every result with `reduce`.
  pub async fn map_reduce<F, R, Acc, RF>(&self, f: F, mut init: Acc, mut reduce: RF) -> Result<Acc>
  where
    F: AsyncFn(&T) -> R + Clone + Send + Sync + 'static,
    R: Send + 'static,
    RF: FnMut(Acc, R) -> Acc,
  {
    let res_li = self.invoke_on_all(f).await?;
    for val in res_li {
      init = reduce(init, val);
    }
    Ok(init)
  }

  /// Schedules one typed shard call and wakes the target loop exactly once.
  ///
  /// The job is queued without claiming the target gate, then the shard's own
  /// root waker is raised: it marks the destination root future and signals the
  /// loop, so the single wake both schedules the drain and returns from the
  /// park. A gate notify on top would only raise a second cross-core wake for
  /// the same job.
  ///
  /// A missing service on the target thread can only mean that its loop already
  /// left the run phase, so it surfaces as [`MeshError::ChannelClosed`] instead
  /// of a panic.
  fn spawn_shard_call<F, R>(&self, core: usize, f: F) -> Result<RemoteJoinHandle<Result<R>>>
  where
    F: AsyncFnOnce(&T) -> R + Send + 'static,
    R: Send + 'static,
  {
    let id = self.id;
    let handle = self.client.spawn_on_quiet(core, move || async move {
      let Some(svc) = current_shard_service::<T>(id) else {
        return Err(MeshError::ChannelClosed);
      };
      Ok(f(&*svc).await)
    })?;
    self.wake_li[core].wake();
    Ok(handle)
  }

  /// Signals every shard thread to drain pending jobs and tear down its service
  /// on the owning core thread, then awaits the done signals without blocking
  /// the caller loop. Once every shard reported done, the remaining thread join
  /// runs synchronously but stays short: each thread exits right after
  /// publishing its done signal.
  ///
  /// Must not be awaited from inside one of this grid's shard jobs: the future
  /// is dropped with the executor that runs the job, so its waiter never
  /// observes the done signals and the shard surfaces as [`MeshError::ChannelClosed`].
  pub async fn stop(mut self) -> Result<()> {
    self.request_stop();
    let done_li = Arc::clone(&self.done_li);
    poll_fn(|cx| {
      for sig in done_li.iter() {
        if sig.poll_done(cx.waker()).is_pending() {
          return Poll::Pending;
        }
      }
      Poll::Ready(())
    })
    .await;
    join_all_handle_li(&mut self.thread_li);
    Ok(())
  }

  /// Synchronously requests shutdown and joins all shard worker threads.
  pub fn stop_blocking(mut self) {
    self.shutdown_sync();
  }

  /// Publishes the shutdown flag once, before any wake.
  ///
  /// The release store precedes every [`WakeSlot::wake`], so a worker that
  /// re-checks the flag after its drain observes the request and a worker that
  /// already parked is woken into a fresh poll.
  fn request_stop(&mut self) {
    if self.stop_requested {
      return;
    }
    self.stop_requested = true;
    self.stop_flag.store(true, Ordering::Release);
    for slot in self.wake_li.iter() {
      slot.wake();
    }
  }

  fn shutdown_sync(&mut self) {
    self.request_stop();
    // A container dropped from inside one of its own shard callbacks cannot join
    // that shard thread. The stop flag is already published, so every thread
    // drains and leaves on its next turn; the remaining handles then detach.
    let cur = thread::current().id();
    let self_join = self
      .thread_li
      .iter()
      .flatten()
      .any(|handle| handle.thread().id() == cur);
    if self_join {
      return;
    }
    join_all_handle_li(&mut self.thread_li);
  }
}

impl<T: 'static> Drop for Sharded<T> {
  fn drop(&mut self) {
    self.shutdown_sync();
  }
}

fn join_all_handle_li(handle_li: &mut [Option<JoinHandle<()>>]) {
  for slot in handle_li.iter_mut() {
    if let Some(jh) = slot.take() {
      let _ = jh.join();
    }
  }
}

/// Rejects every waiting shard, then joins the coordinator's existing threads.
///
/// The guard is released before joining so a shard blocked in the rendezvous can
/// wake, observe the abort verdict and leave.
fn abort_start(
  sync: &StartupSync,
  mut state: MutexGuard<'_, StartupState>,
  thread_li: &mut [Option<JoinHandle<()>>],
) {
  sync.fail_locked(&mut state);
  drop(state);
  join_all_handle_li(thread_li);
}
