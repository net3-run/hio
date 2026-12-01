use std::{
  any::Any,
  cell::RefCell,
  future::Future,
  io,
  marker::PhantomData,
  mem::{self},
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
use crate::{topo::set_eco_qos, wake::WinWake};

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

/// Result and waker of one slot, written by the loop and read by its future.
struct SlotState {
  /// Outcome once the worker reported it.
  outcome: Option<JobOutcome>,
  /// Task waiting for the outcome.
  waker: Option<Waker>,
}

impl SlotState {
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
  slot_li: Vec<Option<Rc<RefCell<SlotState>>>>,
  /// Free identifiers ready for reuse.
  free_li: Vec<usize>,
  /// Payload of each cancelled future, kept alive until its completion.
  orphan_li: Vec<Option<Box<dyn Any>>>,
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
      live_cnt: 0,
      orphan_cnt: 0,
      waker_buf: Vec::new(),
      release_buf: Vec::new(),
    }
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
/// queues, so no standard mutex or channel sits on the path.
pub(crate) struct FsOffload {
  /// Jobs the loop hands to the worker.
  job_pipe: Option<Arc<JobPipe>>,
  /// Outcomes the worker reports back to the loop.
  done_rx: Arc<SpscSeg<OffloadDone>>,
  /// Slots and payloads owned by the loop.
  state: RefCell<OffloadState>,
  /// Worker thread, joined before the loop state is released.
  worker: Option<JoinHandle<()>>,
}

impl FsOffload {
  /// Starts the worker thread and returns the loop-side handle.
  pub(super) fn start(wake: WinWake) -> IoResult<Rc<Self>> {
    let job_pipe = Arc::new(JobPipe::new());
    let done_rx = Arc::new(SpscSeg::<OffloadDone>::new());
    let job_worker = Arc::clone(&job_pipe);
    let done_tx = Arc::clone(&done_rx);
    let worker = thread::Builder::new()
      .name("hio-win-fs".into())
      .spawn(move || {
        // The file worker trades throughput for power so it never competes
        // with the event loop for a performance core.
        let _ = set_eco_qos();
        worker_loop(&job_worker, &done_tx, &wake)
      })?;
    Ok(Rc::new(Self {
      job_pipe: Some(job_pipe),
      done_rx,
      state: RefCell::new(OffloadState::new()),
      worker: Some(worker),
    }))
  }

  /// Reserves one slot and reports its identifier and shared state.
  fn alloc_slot(&self) -> (usize, Rc<RefCell<SlotState>>) {
    let mut state = self.state.borrow_mut();
    let id = match state.free_li.pop() {
      Some(id) => id,
      None => {
        state.slot_li.push(None);
        state.orphan_li.push(None);
        state.slot_li.len() - 1
      }
    };
    let slot = Rc::new(RefCell::new(SlotState::new()));
    state.slot_li[id] = Some(Rc::clone(&slot));
    state.live_cnt += 1;
    (id, slot)
  }

  /// Returns `id` to the free list once its completion was harvested.
  fn release_slot(&self, id: usize) {
    let mut state = self.state.borrow_mut();
    let Some(entry) = state.slot_li.get_mut(id) else {
      return;
    };
    if entry.take().is_some() {
      state.live_cnt -= 1;
      state.free_li.push(id);
    }
  }

  /// Parks the payload of a cancelled future until its completion arrives.
  fn park_orphan<O: 'static>(&self, id: usize, owner: O) {
    let mut state = self.state.borrow_mut();
    if state.orphan_li.len() <= id {
      state.orphan_li.resize_with(id + 1, || None);
    }
    if state.orphan_li[id].is_none() {
      state.orphan_cnt += 1;
    }
    state.orphan_li[id] = Some(Box::new(owner));
  }

  /// Hands one job to the worker and returns its future.
  fn run<O: 'static, T: Send + 'static>(
    self: &Rc<Self>,
    owner: O,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> OffloadFuture<T, O> {
    let (id, slot) = self.alloc_slot();
    let run: JobRun = Box::new(move || f().map(|value| Box::new(value) as Box<dyn Any + Send>));
    if let Err(err) = self.send(OffloadJob { id, run }) {
      // The worker is already gone; the caller still observes the failure
      // through the normal slot and the identifier is released right here.
      slot.borrow_mut().outcome = Some(Err(err));
      self.release_slot(id);
    }
    OffloadFuture {
      offload: Rc::clone(self),
      id,
      slot: Some(slot),
      owner: Some(owner),
      _result: PhantomData,
    }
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

  /// Sends one job to the worker.
  #[inline]
  fn send(&self, job: OffloadJob) -> IoResult<()> {
    let pipe = self
      .job_pipe
      .as_ref()
      .ok_or_else(|| io::Error::other(TXT_WORKER_STOPPED))?;
    if pipe.closed.load(Ordering::Acquire) {
      return Err(IoError::from(io::Error::other(TXT_WORKER_STOPPED)));
    }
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
    if let Some(worker) = self.worker.take() {
      let _ = worker.join();
    }
  }
}

impl AuxDrain for FsOffload {
  fn drain(&self) -> usize {
    // Payloads and wakers leave the state borrow before they are touched: a
    // payload destructor may call back into the driver. Both lists come out of
    // the state instead of being allocated per drain, so a turn that harvests
    // nothing moves two empty vectors and a busy loop reuses the capacity it
    // already grew.
    let (mut release_li, mut waker_li, done_cnt) = {
      let mut state = self.state.borrow_mut();
      let mut release_li = mem::take(&mut state.release_buf);
      let mut waker_li = mem::take(&mut state.waker_buf);
      let mut done_cnt = 0;
      while let Some(done) = self.done_rx.try_pop() {
        done_cnt += 1;
        let Some(slot) = state.slot_li.get_mut(done.id).and_then(Option::take) else {
          continue;
        };
        let waker = {
          let mut slot = slot.borrow_mut();
          slot.outcome = Some(done.outcome);
          slot.waker.take()
        };
        if let Some(waker) = waker {
          waker_li.push(waker);
        }
        state.live_cnt -= 1;
        state.free_li.push(done.id);
        if let Some(orphan) = state.orphan_li.get_mut(done.id).and_then(Option::take) {
          state.orphan_cnt -= 1;
          release_li.push(orphan);
        }
      }
      (release_li, waker_li, done_cnt)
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
    done_cnt
  }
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
  /// Slot the completion is written into, or `None` once it was handed back.
  slot: Option<Rc<RefCell<SlotState>>>,
  /// Payload the caller keeps alive until the job completes.
  owner: Option<O>,
  /// Result type rebuilt from the type-erased outcome.
  _result: PhantomData<fn() -> T>,
}

// The future never pins its payload, so the whole value may move even after it
// was pinned.
impl<T: 'static, O: 'static> Unpin for OffloadFuture<T, O> {}

impl<T: 'static, O: 'static> Future for OffloadFuture<T, O> {
  type Output = (IoResult<T>, O);

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let slot = this
      .slot
      .as_ref()
      .expect("an offload future is not polled after it completed");
    let outcome = {
      let mut state = slot.borrow_mut();
      match state.outcome.take() {
        Some(outcome) => outcome,
        None => {
          state.waker = Some(cx.waker().clone());
          return Poll::Pending;
        }
      }
    };
    this.slot = None;
    let owner = this
      .owner
      .take()
      .expect("an offload payload is handed back exactly once");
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
    let Some(slot) = self.slot.take() else {
      return;
    };
    let pending = {
      let mut state = slot.borrow_mut();
      state.waker = None;
      state.outcome.is_none()
    };
    if pending && let Some(owner) = self.owner.take() {
      // The worker still holds the job, so the payload waits beside the slot
      // until the completion drain releases it on this thread.
      self.offload.park_orphan(self.id, owner);
    }
    // An outcome that already arrived drops with the slot; its registry entry
    // was released by the same drain that wrote it.
  }
}
