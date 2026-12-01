//! Symmetric per-core `!Send` service container [`Sharded`] built on top of
//! [`SpawnHub`] and [`Executor`](hio_exec::Executor).
//!
//! Each shard constructs its `!Send` service instance on its dedicated pinned
//! OS thread inside that thread's `Executor`, handles remote closures via
//! `invoke_on` / `invoke_on_all` / `map_reduce`, rolls back cleanly if any shard
//! fails initialization, and drains gracefully on `stop().await`.

use core::{
  future::{Future, poll_fn},
  marker::PhantomData,
  ops::{AsyncFn, AsyncFnOnce},
  result::Result as CoreResult,
  sync::atomic::{AtomicBool, AtomicU64, Ordering},
  task::Poll,
};
use std::{
  rc::Rc,
  sync::{Arc, MutexGuard},
  thread::{self, Builder, JoinHandle},
};

use hio_exec::CoreState;
use hio_queue::CachePad;
use hio_trait::{ErrorKind, IoDriver, IoError, IoResult};

use crate::{
  error::{MeshError, Result},
  spawn::{RemoteJoinHandle, SpawnClient, SpawnHub},
  wake::WakeMatrix,
};

mod done;
mod slot;
mod startup;
mod wake;
mod worker;

use done::DoneSignal;
use slot::current_shard_service;
use startup::{StartupPhase, StartupState, StartupSync, StartupVerdict};
use wake::{ErasedWake, WakeSlot};
use worker::WorkerCtx;

/// Monotonic generator for [`Sharded`] container identifiers.
static NEXT_SHARDED_ID: AtomicU64 = AtomicU64::new(1);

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
