use std::{
  any::Any,
  cell::RefCell,
  future::Future,
  io,
  marker::PhantomData,
  mem,
  os::windows::io::{AsRawHandle, OwnedHandle},
  panic::{AssertUnwindSafe, catch_unwind},
  pin::Pin,
  rc::Rc,
  sync::Arc,
  task::{Context, Poll, Waker},
  thread::{self, JoinHandle},
};

use hio_queue::{RawQueue, SpscSeg, park::Doorbell};
use hio_trait::{AuxDrain, IoError, IoResult, RemoteWake};
use windows_sys::Win32::Foundation::HANDLE;

use super::*;
use crate::{topo::apply_worker_qos, wake::WinWake};

impl OffloadHandle {
  /// Raw handle value of `handle`'s owner.
  #[inline]
  pub(crate) fn new(handle: &Rc<OwnedHandle>) -> Self {
    Self(handle.as_raw_handle())
  }

  /// Raw handle value handed to the worker.
  #[inline]
  pub(crate) fn raw(self) -> HANDLE {
    self.0
  }
}

/// Result one offload job produced on the worker.
type JobOutcome = Result<Box<dyn Any + Send>, IoError>;

/// Worker-side body of one offload job.
type JobRun = Box<dyn FnOnce() -> JobOutcome + Send>;

/// One job handed to the offload worker.
struct OffloadJob {
  /// Slot the completion belongs to.
  id: usize,
  /// Work the worker runs.
  run: JobRun,
}

/// One finished job waiting for the loop to harvest it.
struct OffloadDone {
  /// Slot the completion belongs to.
  id: usize,
  /// Outcome the worker produced.
  outcome: JobOutcome,
}

/// Result and waker of one reserved slot.
struct Slot {
  /// Outcome once the job reported it.
  outcome: Option<JobOutcome>,
  /// Task waiting for the outcome.
  waker: Option<Waker>,
}

impl Slot {
  /// Creates a slot without an outcome or a waiter.
  #[inline]
  fn new() -> Self {
    Self {
      outcome: None,
      waker: None,
    }
  }
}

/// Loop-side state of the offload worker.
struct OffloadState {
  /// Slot of each identifier, empty while the identifier is free.
  slot_li: Vec<Option<Slot>>,
  /// Free identifiers ready for reuse.
  free_li: Vec<usize>,
  /// Payload of each cancelled future, kept alive until its completion.
  orphan_li: Vec<Option<Box<dyn Any>>>,
  /// Inline outcomes the loop produced, published by the next drain.
  ready_li: Vec<(usize, JobOutcome)>,
  /// Slots currently owned by a caller.
  live_cnt: usize,
  /// Payloads waiting for a completion.
  orphan_cnt: usize,
  /// Waker list of the last harvest, reused by the next one.
  waker_buf: Vec<Waker>,
  /// Payload list of the last harvest, reused by the next one.
  release_buf: Vec<Box<dyn Any>>,
}

impl OffloadState {
  /// Creates the empty loop-side state.
  #[inline]
  fn new() -> Self {
    Self {
      slot_li: Vec::new(),
      free_li: Vec::new(),
      orphan_li: Vec::new(),
      ready_li: Vec::new(),
      live_cnt: 0,
      orphan_cnt: 0,
      waker_buf: Vec::new(),
      release_buf: Vec::new(),
    }
  }

  /// Reserves one slot and reports its identifier.
  fn alloc(&mut self) -> usize {
    let id = match self.free_li.pop() {
      Some(id) => id,
      None => {
        self.slot_li.push(None);
        self.orphan_li.push(None);
        self.slot_li.len() - 1
      }
    };
    self.slot_li[id] = Some(Slot::new());
    self.live_cnt += 1;
    id
  }

  /// Returns `id` to the free list and reports whether it was live.
  fn release(&mut self, id: usize) -> bool {
    let Some(entry) = self.slot_li.get_mut(id) else {
      return false;
    };
    if entry.take().is_some() {
      self.live_cnt -= 1;
      self.free_li.push(id);
      return true;
    }
    false
  }

  /// Reports whether `id` still names a reserved slot.
  #[inline]
  fn is_live(&self, id: usize) -> bool {
    self.slot_li.get(id).is_some_and(Option::is_some)
  }

  /// Takes the outcome of `id` and releases the slot.
  fn take_outcome(&mut self, id: usize) -> Option<JobOutcome> {
    let outcome = self.slot_li.get_mut(id)?.as_mut()?.outcome.take()?;
    self.release(id);
    Some(outcome)
  }

  /// Parks `waker` until the outcome of `id` arrives.
  fn park_waker(&mut self, id: usize, waker: &Waker) {
    if let Some(slot) = self.slot_li.get_mut(id).and_then(Option::as_mut) {
      slot.waker = Some(waker.clone());
    }
  }

  /// Parks the payload of a cancelled future until its completion arrives.
  ///
  /// The future leaves its waker behind when it is dropped, so the slot is
  /// emptied here: a completion must not wake a task that already left.
  fn park_orphan<O: 'static>(&mut self, id: usize, owner: O) {
    if self.orphan_li.len() <= id {
      self.orphan_li.resize_with(id + 1, || None);
    }
    if self.orphan_li[id].is_none() {
      self.orphan_cnt += 1;
    }
    self.orphan_li[id] = Some(Box::new(owner));
    if let Some(slot) = self.slot_li.get_mut(id).and_then(Option::as_mut) {
      slot.waker = None;
    }
  }

  /// Publishes one outcome to its slot.
  ///
  /// A slot whose future was cancelled has no reader, so it returns to the free
  /// list here and both the parked payload and the produced value leave through
  /// `release_li`, which the caller drops after the borrow ends.
  fn complete(
    &mut self,
    id: usize,
    outcome: JobOutcome,
    waker_li: &mut Vec<Waker>,
    release_li: &mut Vec<Box<dyn Any>>,
  ) -> bool {
    if !self.is_live(id) {
      return false;
    }
    if let Some(orphan) = self.orphan_li.get_mut(id).and_then(Option::take) {
      self.orphan_cnt -= 1;
      self.release(id);
      release_li.push(orphan);
      if let Ok(value) = outcome {
        release_li.push(value);
      }
      return true;
    }
    let Some(slot) = self.slot_li[id].as_mut() else {
      return false;
    };
    slot.outcome = Some(outcome);
    if let Some(waker) = slot.waker.take() {
      waker_li.push(waker);
    }
    true
  }
}

/// Unbounded lock-free job queue shared with the offload worker via `hio_queue`.
struct JobPipe {
  queue: SpscSeg<OffloadJob>,
  bell: Doorbell,
  closed: AtomicBool,
}

impl JobPipe {
  fn new() -> Self {
    Self {
      queue: SpscSeg::new(),
      bell: Doorbell::new(),
      closed: AtomicBool::new(false),
    }
  }

  #[inline]
  fn push(&self, job: OffloadJob) {
    self.queue.push(job);
    self.bell.ring();
  }

  fn close(&self) {
    self.closed.store(true, Ordering::Release);
    self.bell.ring();
  }

  fn pop_wait(&self) -> Option<OffloadJob> {
    loop {
      if let Some(job) = self.queue.try_pop() {
        return Some(job);
      }
      if self.closed.load(Ordering::Acquire) {
        return self.queue.try_pop();
      }
      self.bell.arm();
      if let Some(job) = self.queue.try_pop() {
        self.bell.disarm();
        return Some(job);
      }
      if self.closed.load(Ordering::Acquire) {
        self.bell.disarm();
        return self.queue.try_pop();
      }
      self.bell.wait_if_armed();
      self.bell.disarm();
    }
  }
}

/// Lazily started single-thread worker that runs blocking file calls.
///
/// The loop owns every slot and every payload; the worker only receives a boxed
/// closure and returns its outcome through lock-free `hio_queue::SpscSeg`
/// queues, so no standard mutex or channel sits on the path. The worker thread
/// itself is created on the first job that really has to leave the loop, so an
/// inline open or a loop that only submits inline work never starts one.
pub(crate) struct FsOffload {
  /// Jobs the loop hands to the worker.
  job_pipe: Option<Arc<JobPipe>>,
  /// Outcomes the worker reports back to the loop.
  done_rx: Arc<SpscSeg<OffloadDone>>,
  /// Slots and payloads owned by the loop.
  state: RefCell<OffloadState>,
  /// Worker thread, created on demand and joined before the state is released.
  worker: RefCell<Option<JoinHandle<()>>>,
  /// Wake handle the worker rings after a job and the spawn path needs.
  wake: WinWake,
  /// Whether the worker trades execution speed for power.
  low_power: bool,
}

impl FsOffload {
  /// Creates the loop-side handle without starting the worker.
  pub(super) fn new(wake: WinWake, low_power: bool) -> Rc<Self> {
    Rc::new(Self {
      job_pipe: Some(Arc::new(JobPipe::new())),
      done_rx: Arc::new(SpscSeg::<OffloadDone>::new()),
      state: RefCell::new(OffloadState::new()),
      worker: RefCell::new(None),
      wake,
      low_power,
    })
  }

  /// Starts the worker thread when the handle owns none yet.
  fn ensure_worker(&self) -> IoResult<()> {
    let mut worker = self.worker.borrow_mut();
    if worker.is_some() {
      return Ok(());
    }
    let Some(pipe) = self.job_pipe.as_ref() else {
      return Err(offload_stopped());
    };
    let job_pipe = Arc::clone(pipe);
    let done_tx = Arc::clone(&self.done_rx);
    let wake = self.wake.clone();
    let low_power = self.low_power;
    let spawned = thread::Builder::new()
      .name("hio-win-fs".into())
      .spawn(move || {
        // A low-power process keeps its file worker off the performance cores;
        // a balanced loop leaves the worker on the same class as the loop.
        if low_power {
          let _ = apply_worker_qos();
        }
        worker_loop(&job_pipe, &done_tx, &wake);
      })?;
    *worker = Some(spawned);
    Ok(())
  }

  /// Hands one job to the worker and returns its future.
  fn run<O: 'static, T: Send + 'static>(
    self: &Rc<Self>,
    owner: O,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> OffloadFuture<T, O> {
    let id = self.state.borrow_mut().alloc();
    let run: JobRun = Box::new(move || f().map(|value| Box::new(value) as Box<dyn Any + Send>));
    if let Err(err) = self.send(OffloadJob { id, run }) {
      // The worker is already gone; the caller still observes the failure
      // through the normal slot on its first poll.
      self.stage(id, Err(err));
    }
    OffloadFuture::new(self, id, owner)
  }

  /// Stages one result the loop produced itself.
  ///
  /// The outcome joins the next drain, so an inline completion and a worker
  /// completion reach their future through exactly the same path: a pending
  /// first poll, one waker, and a cancellation that releases the payload on the
  /// loop thread.
  pub(crate) async fn complete_inline<T: Send + 'static>(
    self: &Rc<Self>,
    res: IoResult<T>,
  ) -> IoResult<T> {
    let id = self.state.borrow_mut().alloc();
    self.stage(id, res.map(|value| Box::new(value) as Box<dyn Any + Send>));
    OffloadFuture::new(self, id, ()).await.0
  }

  /// Queues one outcome for the next drain.
  fn stage(&self, id: usize, outcome: JobOutcome) {
    self.state.borrow_mut().ready_li.push((id, outcome));
  }

  /// Runs `f` on the worker while `owner` keeps its resources alive.
  pub(crate) async fn run_blocking_with<O: 'static, T: Send + 'static>(
    self: &Rc<Self>,
    owner: O,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> (IoResult<T>, O) {
    self.run(owner, f).await
  }

  /// Runs `f` on the worker and awaits its result.
  pub(crate) async fn run_blocking<T: Send + 'static>(
    self: &Rc<Self>,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> IoResult<T> {
    self.run((), f).await.0
  }

  /// Sends one job to the worker, starting it when this is the first job.
  #[inline]
  fn send(&self, job: OffloadJob) -> IoResult<()> {
    let Some(pipe) = self.job_pipe.as_ref() else {
      return Err(offload_stopped());
    };
    if pipe.closed.load(Ordering::Acquire) {
      return Err(offload_stopped());
    }
    self.ensure_worker()?;
    pipe.push(job);
    Ok(())
  }

  /// Slots currently owned by a caller.
  #[inline]
  pub(super) fn pending_cnt(&self) -> usize {
    self.state.borrow().live_cnt
  }

  /// Payloads of cancelled futures still waiting for their completion.
  #[inline]
  pub(super) fn orphan_cnt(&self) -> usize {
    self.state.borrow().orphan_cnt
  }
}

impl Drop for FsOffload {
  fn drop(&mut self) {
    // Closing the job pipe wakes the worker so it finishes any queued job and
    // exits; the join then runs on this thread before any slot is released.
    if let Some(pipe) = self.job_pipe.take() {
      pipe.close();
    }
    if let Some(worker) = self.worker.get_mut().take() {
      let _ = worker.join();
    }
  }
}

impl AuxDrain for FsOffload {
  fn drain(&self) -> usize {
    // Payloads and wakers leave the state borrow before they are touched: a
    // payload destructor may call back into the driver. Every list comes out of
    // the state instead of being allocated per drain, so a turn that harvests
    // nothing moves a few empty vectors and a busy loop reuses the capacity it
    // already grew.
    let (mut release_li, mut waker_li, ready_li, done_cnt) = {
      let mut state = self.state.borrow_mut();
      let mut release_li = mem::take(&mut state.release_buf);
      let mut waker_li = mem::take(&mut state.waker_buf);
      let mut ready_li = mem::take(&mut state.ready_li);
      let mut done_cnt = 0;
      // Inline results the loop staged become visible on this drain, before the
      // worker queue, so a single turn publishes both kinds of completion.
      for (id, outcome) in ready_li.drain(..) {
        done_cnt += usize::from(state.complete(id, outcome, &mut waker_li, &mut release_li));
      }
      while let Some(done) = self.done_rx.try_pop() {
        done_cnt +=
          usize::from(state.complete(done.id, done.outcome, &mut waker_li, &mut release_li));
      }
      (release_li, waker_li, ready_li, done_cnt)
    };
    // Dropping the list releases every payload, which may re-enter the driver.
    release_li.clear();
    // An empty harvest wakes nothing, so an idle turn costs one empty loop.
    for waker in waker_li.drain(..) {
      waker.wake();
    }
    // A destructor or waker may have drained re-entrantly and installed its own
    // buffers, so an emptied slot is the only one this turn refills.
    let mut state = self.state.borrow_mut();
    if state.release_buf.capacity() == 0 {
      state.release_buf = release_li;
    }
    if state.waker_buf.capacity() == 0 {
      state.waker_buf = waker_li;
    }
    if state.ready_li.capacity() == 0 {
      state.ready_li = ready_li;
    }
    done_cnt
  }
}

/// Error reported when the offload worker no longer accepts a job.
#[inline]
fn offload_stopped() -> IoError {
  IoError::from(io::Error::other(TXT_WORKER_STOPPED))
}

/// Polls the job queue this many times before the worker parks.
///
/// A caller that opens one file and immediately issues another hands the second
/// job over within a few hundred nanoseconds, so a short spin keeps the worker
/// from arming and disarming its doorbell once per job.
const JOB_SPIN_CNT: u32 = 64;

/// Takes a queued job, spinning briefly so a burst never parks the worker
/// between two submissions.
fn spin_job(job_pipe: &JobPipe) -> Option<OffloadJob> {
  for _ in 0..JOB_SPIN_CNT {
    if let Some(job) = job_pipe.queue.try_pop() {
      return Some(job);
    }
    if job_pipe.closed.load(Ordering::Acquire) {
      return job_pipe.queue.try_pop();
    }
    hint::spin_loop();
  }
  None
}

/// Runs one job on the worker and reports its outcome.
fn worker_loop(job_pipe: &JobPipe, done_tx: &SpscSeg<OffloadDone>, wake: &WinWake) {
  loop {
    let job = match spin_job(job_pipe) {
      Some(job) => Some(job),
      None => job_pipe.pop_wait(),
    };
    let Some(job) = job else {
      return;
    };
    // A panicking operation must still report a completion, otherwise its slot
    // and payload would never be released.
    let outcome = match catch_unwind(AssertUnwindSafe(job.run)) {
      Ok(outcome) => outcome,
      Err(_) => Err(IoError::from(io::Error::other(TXT_OFFLOAD_PANICKED))),
    };
    done_tx.push(OffloadDone {
      id: job.id,
      outcome,
    });
    let _ = wake.wake();
  }
}

/// Future of one offload job.
///
/// The payload travels with the future and, when the future is dropped before
/// the completion, with the orphan entry that the loop releases afterwards, so
/// a file handle or path the job needs stays alive across a cancellation.
#[must_use = "dropping the future leaves the job running to completion"]
struct OffloadFuture<T: 'static, O: 'static> {
  /// Worker the slot belongs to.
  offload: Rc<FsOffload>,
  /// Identifier of the reserved slot.
  id: usize,
  /// Payload the caller keeps alive until the job completes.
  owner: Option<O>,
  /// Result type rebuilt from the type-erased outcome.
  _result: PhantomData<fn() -> T>,
}

impl<T: 'static, O: 'static> OffloadFuture<T, O> {
  /// Wraps one reserved slot.
  #[inline]
  fn new(offload: &Rc<FsOffload>, id: usize, owner: O) -> Self {
    Self {
      offload: Rc::clone(offload),
      id,
      owner: Some(owner),
      _result: PhantomData,
    }
  }
}

// The future never pins its payload, so the whole value may move even after it
// was pinned.
impl<T: 'static, O: 'static> Unpin for OffloadFuture<T, O> {}

impl<T: 'static, O: 'static> Future for OffloadFuture<T, O> {
  type Output = (IoResult<T>, O);

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let outcome = {
      let mut state = this.offload.state.borrow_mut();
      match state.take_outcome(this.id) {
        Some(outcome) => Some(outcome),
        None if state.is_live(this.id) => {
          state.park_waker(this.id, cx.waker());
          return Poll::Pending;
        }
        // Only this future releases its slot, so a missing one means the
        // completion was already handed back.
        None => None,
      }
    };
    let owner = this
      .owner
      .take()
      .expect("an offload payload is handed back exactly once");
    let Some(outcome) = outcome else {
      return Poll::Ready((Err(IoError::closed()), owner));
    };
    let result = outcome.and_then(|value| {
      value
        .downcast::<T>()
        .map(|boxed| *boxed)
        .map_err(|_| IoError::from(io::Error::other(TXT_RESULT_MISMATCH)))
    });
    Poll::Ready((result, owner))
  }
}

impl<T: 'static, O: 'static> Drop for OffloadFuture<T, O> {
  fn drop(&mut self) {
    let Some(owner) = self.owner.take() else {
      return;
    };
    // An outcome that already arrived is dropped outside the borrow below; its
    // slot was released with it.
    let arrived = self.offload.state.borrow_mut().take_outcome(self.id);
    if let Some(outcome) = arrived {
      drop(outcome);
      return;
    }
    // The worker still holds the job, so the payload waits beside the slot
    // until the completion drain releases it on this thread. A slot that is
    // already gone has nothing left to wait for.
    if self.offload.state.borrow().is_live(self.id) {
      self.offload.state.borrow_mut().park_orphan(self.id, owner);
    }
  }
}
