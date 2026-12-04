//! Directory, process-exit and raw-handle watch driver.
//!
//! Process exit and raw readiness are ordinary network-ring descriptors. A
//! directory watch is fed by the board: the loop thread forwards each change
//! through [`BareDriver::inject_dir_event`], which latches the event and wakes
//! the task waiting on that watch. No interrupt handler allocates or mutates the
//! queue directly.

use alloc::{rc::Weak, vec::Vec};
use core::{
  cell::Cell,
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
};

#[cfg(feature = "proc")]
use hio_trait::ErrorKind;
use hio_trait::{
  DirEvent, DirEventKind, IoResult, PathOwned, PathView, ProcExitStatus, RawPollKind, RawPollReady,
  WatchDriver, WatchFilter,
};

use crate::{
  driver::{BareDriver, BareInner, BareQueue, BareReq},
  error::{BareError, device_err},
  event_queue::EventQueue,
  future::BareDecodeFuture,
  op,
};

/// Non-socket descriptor or handle suitable for readiness polling.
pub type BareRawHandle = u64;

/// Directory watch handle.
///
/// It owns the path bytes so the board can identify the watch after the caller's
/// buffer is gone; the filter is kept for the board side registration. The
/// handle keeps a weak link to its driver so a drop without an explicit close
/// releases the waiter, which makes it belong to the loop thread like the
/// driver itself.
pub struct BareDirWatch {
  id: u64,
  /// Identity of the driver that owns the slot, so a handle presented to a
  /// second driver is rejected instead of touching an unrelated slot whose
  /// per-driver key happens to match.
  driver_id: u64,
  path: Vec<u8>,
  filter: WatchFilter,
  /// Set when the handle is closed, so a stale event is dropped instead of
  /// growing a retired-id list in the driver.
  closed: Cell<bool>,
  /// Loop that owns the event and waiter of this id.
  driver: Weak<BareInner>,
}

impl PartialEq for BareDirWatch {
  fn eq(&self, other: &Self) -> bool {
    self.id == other.id
      && self.driver_id == other.driver_id
      && self.path == other.path
      && self.filter == other.filter
  }
}

impl Eq for BareDirWatch {}

impl Drop for BareDirWatch {
  fn drop(&mut self) {
    if self.closed.get() {
      return;
    }
    self.closed.set(true);
    // A handle dropped without an explicit close must not leave its waiter or
    // queued events behind. The cell is borrowed only for the length of one
    // poll, so a busy cell simply leaves the state to the driver shutdown.
    let Some(inner) = self.driver.upgrade() else {
      return;
    };
    let Ok(mut state) = inner.watch.try_borrow_mut() else {
      return;
    };
    let (event_li, stale_waker) = state.close(self.id);
    drop(state);
    drop(event_li);
    // A bare drop must wake the parked waiter like the explicit close does,
    // or a task parked in `dir_watch_next` would hang forever.
    if let Some(stale_waker) = stale_waker {
      stale_waker.wake();
    }
  }
}

impl BareDirWatch {
  /// Identifier the board uses when it forwards an event.
  ///
  /// It is the packed slot key of the owning driver, not a small dense integer.
  #[inline]
  pub fn id(&self) -> u64 {
    self.id
  }

  /// Whether [`WatchDriver::dir_watch_close`] already consumed this handle.
  #[inline]
  fn is_closed(&self) -> bool {
    self.closed.get()
  }

  /// Marks the handle closed exactly once.
  #[inline]
  fn close(&self) {
    self.closed.set(true);
  }

  /// Watched path bytes.
  #[inline]
  pub fn path(&self) -> &[u8] {
    &self.path
  }

  /// Requested event classes.
  #[inline]
  pub fn filter(&self) -> WatchFilter {
    self.filter
  }
}

/// Events and waiters of the directory watches owned by one driver.
pub(crate) struct BareWatchState {
  event_q: EventQueue<DirEvent>,
}

impl BareWatchState {
  pub(crate) fn new() -> Self {
    Self {
      event_q: EventQueue::new(),
    }
  }

  /// Opens one watch slot and returns the id that names it.
  fn open(&mut self) -> u64 {
    self.event_q.open()
  }

  fn take_event_li(&mut self, id: u64, out_li: &mut Vec<DirEvent>) -> usize {
    self.event_q.drain(id, out_li)
  }

  fn push_event(&mut self, id: u64, event: DirEvent) -> Option<Waker> {
    self.event_q.push(id, event).0
  }

  /// Parks `waker` for `id` and returns the waker it replaced.
  ///
  /// The replaced waker leaves the borrow with its caller, because waking or
  /// dropping a waker may re-enter the driver.
  fn set_waker(&mut self, id: u64, waker: &Waker) -> Option<Waker> {
    self.event_q.set_waker(id, waker)
  }

  /// Removes the waker `own` of `id` and hands it back to the caller.
  fn clear_waker(&mut self, id: u64, own: &Waker) -> Option<Waker> {
    self.event_q.clear_waker(id, own)
  }

  /// Releases every event and waiter of `id`.
  ///
  /// The displaced events are handed back for the caller to drop, and the
  /// parked waiter for the caller to wake, both after the state borrow ends.
  fn close(&mut self, id: u64) -> (Vec<DirEvent>, Option<Waker>) {
    self.event_q.close(id)
  }
}

/// Decodes a child exit completion.
fn decode_proc(res: i32, flag: u32) -> IoResult<ProcExitStatus> {
  if res < 0 {
    return Err(device_err(res));
  }
  if flag & op::EXIT_SIGNALED != 0 {
    Ok(ProcExitStatus::Signaled(res))
  } else {
    Ok(ProcExitStatus::Exited(res))
  }
}

/// Decodes a raw readiness completion.
fn decode_raw(res: i32, flag: u32) -> IoResult<RawPollReady> {
  if res < 0 {
    return Err(device_err(res));
  }
  Ok(RawPollReady {
    readable: flag & op::READY_READ != 0,
    writable: flag & op::READY_WRITE != 0,
    hup: flag & op::READY_HUP != 0,
    err: flag & op::READY_ERR != 0,
  })
}

/// Maps a readiness direction to its descriptor bit.
fn raw_flag(kind: RawPollKind) -> u16 {
  match kind {
    RawPollKind::Read => op::RAW_READ,
    RawPollKind::Write => op::RAW_WRITE,
    RawPollKind::ReadWrite => op::RAW_READ | op::RAW_WRITE,
  }
}

impl BareDriver {
  /// Latches one directory event and wakes the task waiting on `watch`.
  ///
  /// The board calls this on the loop thread after it reaped a hardware or
  /// firmware notification. Calling it for a closed watch or a handle owned by
  /// another driver is ignored.
  pub fn inject_dir_event(&self, watch: &BareDirWatch, kind: DirEventKind, name: PathOwned) {
    if watch.is_closed() || watch.driver_id != self.id() {
      return;
    }
    let waker = {
      let event = DirEvent { kind, name };
      let mut state = self.watch_state().borrow_mut();
      state.push_event(watch.id(), event)
    };
    if let Some(waker) = waker {
      waker.wake();
    }
  }

  /// Polls the event queue and waiter of one watch.
  pub(crate) fn poll_watch(
    &self,
    watch: &BareDirWatch,
    out_li: &mut Vec<DirEvent>,
    waker: &Waker,
  ) -> Poll<IoResult<usize>> {
    if watch.driver_id != self.id() {
      return Poll::Ready(Err(BareError::InvalidInput.into()));
    }
    let id = watch.id();
    if watch.is_closed() {
      return Poll::Ready(Err(BareError::Closed.into()));
    }
    let stale_waker = {
      let mut state = self.watch_state().borrow_mut();
      let n = state.take_event_li(id, out_li);
      if n > 0 {
        return Poll::Ready(Ok(n));
      }
      state.set_waker(id, waker)
    };
    // The replaced waker may re-enter the driver, so it leaves the borrow.
    drop(stale_waker);
    Poll::Pending
  }

  /// Drops the waiter of a cancelled [`WatchDriver::dir_watch_next`] call.
  pub(crate) fn clear_watch_waker(&self, id: u64, own: &Waker) {
    let stale_waker = self.watch_state().borrow_mut().clear_waker(id, own);
    drop(stale_waker);
  }
}

/// Future returned by [`WatchDriver::dir_watch_next`].
pub(crate) struct BareWatchNext<'a> {
  driver: &'a BareDriver,
  watch: &'a BareDirWatch,
  out_li: &'a mut Vec<DirEvent>,
  own: Option<Waker>,
}

impl<'a> BareWatchNext<'a> {
  fn new(driver: &'a BareDriver, watch: &'a BareDirWatch, out_li: &'a mut Vec<DirEvent>) -> Self {
    Self {
      driver,
      watch,
      out_li,
      own: None,
    }
  }
}

impl Future for BareWatchNext<'_> {
  type Output = IoResult<usize>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let poll = this.driver.poll_watch(this.watch, this.out_li, cx.waker());
    if poll.is_pending() {
      // Keep the parked waker when it would wake the same task, so an idle
      // re-poll neither clones nor drops one.
      let same = this
        .own
        .as_ref()
        .is_some_and(|own| own.will_wake(cx.waker()));
      if !same {
        this.own = Some(cx.waker().clone());
      }
    } else {
      // The wait ended, so the drop must not clear a waker the driver no
      // longer holds.
      this.own = None;
    }
    poll
  }
}

impl Drop for BareWatchNext<'_> {
  fn drop(&mut self) {
    if let Some(own) = self.own.take() {
      self.driver.clear_watch_waker(self.watch.id(), &own);
    }
  }
}

impl WatchDriver for BareDriver {
  type DirWatch = BareDirWatch;
  type WatchRawHandle = BareRawHandle;

  fn dir_watch_open(&self, path: PathView<'_>, filter: WatchFilter) -> IoResult<Self::DirWatch> {
    if filter.is_empty() {
      return Err(BareError::InvalidInput.into());
    }
    let id = self.watch_state().borrow_mut().open();
    Ok(BareDirWatch {
      id,
      driver_id: self.id(),
      path: path.as_bytes().to_vec(),
      filter,
      closed: Cell::new(false),
      driver: self.inner_weak(),
    })
  }

  async fn dir_watch_next(
    &self,
    watch: &Self::DirWatch,
    out_li: &mut Vec<DirEvent>,
  ) -> IoResult<usize> {
    BareWatchNext::new(self, watch, out_li).await
  }

  fn dir_watch_close(&self, watch: Self::DirWatch) -> IoResult<()> {
    if watch.driver_id != self.id() {
      // The handle still owns a slot of the driver that created it, so its
      // destructor releases that slot even though this driver refuses it.
      return Err(BareError::InvalidInput.into());
    }
    watch.close();
    let (event_li, stale_waker) = self.watch_state().borrow_mut().close(watch.id());
    drop(event_li);
    // Closing must release the task parked in `dir_watch_next`, the same way
    // the sibling mount and signal closes do, or the parked await would hang
    // forever after the slot it waits on is gone.
    if let Some(stale_waker) = stale_waker {
      stale_waker.wake();
    }
    Ok(())
  }

  async fn proc_wait_exit(&self, pid: u32) -> IoResult<ProcExitStatus> {
    // A mounted process hook reports the status synchronously; a board that
    // does not implement the query keeps the network-ring completion path.
    #[cfg(feature = "proc")]
    if let Some(hook) = self.ext_hook().proc_task {
      match hook.wait_exit(pid) {
        Ok(status) => return Ok(status),
        // The board may report that it cannot answer synchronously; the
        // network completion ring remains the fallback for those two classes.
        Err(err) if matches!(err.kind(), ErrorKind::Unsupported | ErrorKind::BrokenPipe) => {}
        Err(err) => return Err(err),
      }
    }
    let req = BareReq {
      op: op::PROC_WAIT,
      handle: u64::from(pid),
      ..BareReq::default()
    };
    BareDecodeFuture::new(self, BareQueue::Net, req, decode_proc, None).await
  }

  async fn raw_fd_wait(
    &self,
    handle: Self::WatchRawHandle,
    kind: RawPollKind,
  ) -> IoResult<RawPollReady> {
    let req = BareReq {
      op: op::RAW_POLL,
      flag: raw_flag(kind),
      handle,
      ..BareReq::default()
    };
    BareDecodeFuture::new(self, BareQueue::Net, req, decode_raw, None).await
  }
}
