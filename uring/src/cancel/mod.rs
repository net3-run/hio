#![cfg(target_os = "linux")]

//! Asynchronous `io_uring` operations with cancellation and orphan reclaim.
//!
//! [`OpFuture`] bridges one completion-based operation into the `Future`
//! contract: the first poll reserves a slot, hands the entry to the ring and
//! registers the task waker; later polls harvest the completion the loop stored
//! in the slot.
//!
//! Dropping the future while the kernel still owns the request hands the
//! buffer token to the slot as an orphan and queues a cancel entry, so the
//! buffer is released on this core when the completion finally arrives. A slot
//! whose completion already landed frees at once, and a dropped future never
//! blocks the loop waiting for the kernel.

#[cfg(any(feature = "tcp", feature = "udp", feature = "fs", feature = "net"))]
use std::mem::ManuallyDrop;
#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
use std::ptr::NonNull;
use std::{
  cell::RefCell,
  future::Future,
  io,
  mem::{MaybeUninit, align_of, size_of},
  os::fd::{OwnedFd, RawFd},
  pin::Pin,
  ptr,
  rc::Rc,
  task::{Context, Poll},
  time::Duration,
};

pub(crate) use hio_slab::BufRawGuard;
use hio_slab::{InFlightSlot, SlotKey, SlotState};
#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
pub(crate) use hio_slab::{VecMutRawGuard, VecRawGuard};
#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
use hio_trait::IoBufMut;
use hio_trait::{BufResult, IoBuf, IoError, IoResult};

use crate::uring::{
  DriverInner, LinkTag, TXT_RING_FULL,
  abi::{IOSQE_IO_LINK, KernelTimespec, Sqe, op_code},
  flush_cancel_li, queue_cancel_li,
};

/// Bytes in one slot context overlay.
pub(crate) const CTX_BYTE_CNT: usize = 32;

mod guard;
mod op;
mod timeout;

#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
pub(crate) use guard::BoxRawGuard;
#[cfg(any(feature = "net", feature = "fs"))]
pub(crate) use op::{CloseOp, close_recoverable};
pub(crate) use op::{NopOp, PollInOp};
pub(crate) use timeout::TimeoutOp;

/// Largest byte count a single sent or received buffer may advertise.
#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
pub(crate) const MAX_RW_LEN: usize = i32::MAX as usize;

/// Turns a kernel result into a byte count.
#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
#[inline]
pub(crate) fn res_len(res: i32) -> IoResult<usize> {
  if res < 0 {
    Err(IoError::from(io::Error::from_raw_os_error(-res)))
  } else {
    Ok(res as usize)
  }
}

/// Turns a kernel result into success or the reported errno.
#[cfg(any(feature = "tcp", feature = "uds", feature = "fs"))]
#[inline]
pub(crate) fn res_ok(res: i32) -> IoResult<()> {
  res_len(res).map(|_| ())
}

/// Finishes a receive into one contiguous buffer.
///
/// The stream and positional read paths differ only in the owner that keeps
/// the descriptor alive, so they share this tail: drop that owner, restore the
/// buffer and record the byte count the kernel reported.
///
/// # Safety
///
/// `raw` must come from one matching [`UringOp::submit`] whose request the
/// kernel has finished, and `res` must be that request's result.
#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
#[inline]
pub(crate) unsafe fn complete_recv<B: IoBufMut, F>(
  raw: (BufRawGuard<B>, F),
  res: i32,
) -> BufResult<usize, B> {
  let (guard, owner) = raw;
  // The completion proves the kernel finished with the descriptor.
  drop(owner);
  // SAFETY: forwarded from this function's contract; the token is un-restored.
  let mut buf = unsafe { guard.into_buf() };
  if res >= 0 {
    // SAFETY: the kernel initialized `res` bytes of the capacity it was
    // offered, and `res` cannot exceed the length that capacity was clamped to.
    unsafe { buf.set_len(res as usize) };
  }
  (res_len(res), buf)
}

/// Finishes a send from one contiguous buffer.
///
/// # Safety
///
/// Same contract as [`complete_recv`].
#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
#[inline]
pub(crate) unsafe fn complete_send<B: IoBuf, F>(
  raw: (BufRawGuard<B>, F),
  res: i32,
) -> BufResult<usize, B> {
  let (guard, owner) = raw;
  // The completion proves the kernel finished with the descriptor.
  drop(owner);
  // SAFETY: forwarded from this function's contract; the token is un-restored.
  let buf = unsafe { guard.into_buf() };
  (res_len(res), buf)
}

/// Error reported when the driver state closed under a parked caller.
///
/// Both multishot pumps report their closed outcome through this one helper, so
/// a caller sees the same portable closed-handle error the readiness backends
/// report instead of a cancellation it would have to decode.
#[cfg(any(feature = "tcp", feature = "uds"))]
#[inline]
pub(crate) fn closed_err() -> IoError {
  IoError::closed()
}

/// One completion-based operation the driver can run.
pub(crate) trait UringOp: 'static {
  /// Owner token that keeps the operation's buffer alive while in flight.
  type Raw: 'static;
  /// Value the future resolves to.
  type Output;

  /// Whether the submission writes a kernel-visible overlay into the slot
  /// context, which must be flushed before an orphan replaces it.
  const USES_SLOT_CTX: bool = false;

  /// Whether dropping the future should submit an asynchronous cancel.
  const CANCEL_ON_DROP: bool = true;

  /// Descriptor an abandoned request still owns, when the completion pass must
  /// close it after a recoverable error.
  ///
  /// A close is the one operation whose token is a bare descriptor: the kernel
  /// may leave it open on `EINVAL`, `EPERM` or a cancellation, and nothing else
  /// would release it once the future is gone.
  #[inline]
  fn close_orphan_fd(_raw: &Self::Raw) -> Option<RawFd> {
    None
  }

  /// Slot kind tag stored beside the entry.
  fn kind(&self) -> u8;

  /// Auxiliary tag stored beside the entry, such as a buffer group identifier.
  #[inline]
  fn aux(&self) -> u16 {
    0
  }

  /// Builds the entry and moves every buffer into the returned token.
  ///
  /// `slot_ctx_ptr` addresses the 32-byte context of the slot named by `key`,
  /// for an operation whose kernel structure lives there.
  fn submit(
    self,
    _key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw)
  where
    Self: Sized,
  {
    unreachable!("override submit or submit_in")
  }

  /// Builds the entry while the driver state is already mutably borrowed.
  ///
  /// Hot socket operations override this to retain descriptor slots inside the
  /// existing submission borrow instead of borrowing `DriverInner` per call.
  #[inline]
  fn submit_in(
    self,
    _driver: &Rc<RefCell<DriverInner>>,
    _inner: &mut DriverInner,
    key: SlotKey,
    slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw)
  where
    Self: Sized,
  {
    self.submit(key, slot_ctx_ptr)
  }

  /// Releases resources from `raw` while the driver state is mutably borrowed.
  ///
  /// Any returned descriptor must be dropped after dropping the `DriverInner` borrow.
  #[inline]
  fn release_in(_raw: &mut Self::Raw, _inner: &mut DriverInner) -> Option<OwnedFd> {
    None
  }

  /// Turns a completion into the future's value.
  ///
  /// # Safety
  ///
  /// `raw` must come from one [`UringOp::submit`] call of this operation that
  /// the kernel has finished with, and it must not be reused afterwards.
  unsafe fn complete(raw: Self::Raw, res: i32, cqe_flag: u32) -> Self::Output;

  /// Reports a submission that could not reach the ring, handing buffers back.
  fn fail(self, err: IoError) -> Self::Output;

  /// Releases an already-landed completion result when the future is dropped
  /// before harvesting.
  ///
  /// The default drops the buffer token, which is the whole obligation of an
  /// operation whose result owns nothing else.
  #[inline]
  fn drop_completed(raw: Self::Raw, _res: i32, _cqe_flag: u32) {
    drop(raw);
  }
}

/// Progress of one [`OpFuture`].
enum OpState<O: UringOp> {
  /// Not submitted yet.
  Init(Option<O>),
  /// Entry handed to the ring; the slot will carry the completion.
  InFlight {
    /// Slot reserved for this operation.
    key: SlotKey,
    /// Buffer token returned by the submission.
    raw: Option<O::Raw>,
    /// Reservation of the linked deadline entry guarding this request, if any.
    ///
    /// The generation travels with the tag so a slot the driver already reused
    /// for a newer operation is never mistaken for this request's deadline.
    link_tag: Option<LinkTag>,
  },
  /// Resolved; the future must not be polled again.
  Done,
}

/// Future backed by one driver slot.
///
/// A normal I/O future carries no optional deadline, so the common path stores
/// nothing for a feature it never uses; [`TimedOpFuture`] wraps it with the
/// deadline when one is asked for.
pub(crate) struct OpFuture<'a, O: UringOp> {
  /// Driver the operation is submitted to.
  driver: &'a Rc<RefCell<DriverInner>>,
  /// Current progress.
  state: OpState<O>,
}

impl<'a, O: UringOp> OpFuture<'a, O> {
  /// Wraps an operation that has not been submitted yet.
  #[inline]
  pub(crate) fn new(driver: &'a Rc<RefCell<DriverInner>>, op: O) -> Self {
    Self {
      driver,
      state: OpState::Init(Some(op)),
    }
  }
}

/// [`OpFuture`] guarded by an inline kernel deadline.
///
/// The deadline is linked to the request instead of keeping a user-space timer
/// node, so an expiry cancels the request in the kernel and reports
/// [`io::ErrorKind::TimedOut`] instead of leaking `-ECANCELED`.
pub(crate) struct TimedOpFuture<'a, O: UringOp> {
  /// Unguarded future carrying the slot state machine.
  inner: OpFuture<'a, O>,
  /// Relative deadline submitted as a linked `IORING_OP_LINK_TIMEOUT`.
  deadline: Duration,
}

impl<'a, O: UringOp> TimedOpFuture<'a, O> {
  /// Wraps an operation guarded by an inline kernel deadline.
  #[inline]
  pub(crate) fn new(driver: &'a Rc<RefCell<DriverInner>>, op: O, deadline: Duration) -> Self {
    Self {
      inner: OpFuture::new(driver, op),
      deadline,
    }
  }
}

/// Whether a completion is the expiry of a standalone deadline entry.
#[inline]
pub(crate) fn deadline_expired(res: i32) -> bool {
  res == -libc::ETIME
}

/// Maps the completion of a request guarded by a linked deadline.
///
/// A linked deadline that expires first cancels its request with `-ECANCELED`.
/// `timed_out` reports whether this loop observed its own deadline expire for the
/// request, so only that cancellation becomes `-ETIMEDOUT`; any other
/// cancellation keeps its own error instead of being relabelled.
#[inline]
fn linked_deadline_res(res: i32, timed_out: bool) -> i32 {
  if timed_out && res == -libc::ECANCELED {
    -libc::ETIMEDOUT
  } else {
    res
  }
}

/// Maps one standalone-deadline completion to the caller's result.
///
/// `-ETIME` is the deadline expiring, `-ECANCELED` is a `TIMEOUT_REMOVE` that
/// ended the entry early, and `-ENOENT`/`-EALREADY` name an entry that a
/// removal found already gone. All three are the normal ends of a standalone
/// wait, so the expiry surfaces as [`io::ErrorKind::TimedOut`] and the
/// cancellations resolve without an error. Any other errno is the kernel
/// failure it carries and passes through unchanged.
#[inline]
pub(crate) fn standalone_deadline_res(res: i32) -> IoResult<()> {
  if res >= 0 {
    // A pure timer never completes successfully; a defensive result keeps the
    // mapping total.
    return Ok(());
  }
  match -res {
    libc::ETIME => Err(IoError::from(io::Error::from_raw_os_error(libc::ETIMEDOUT))),
    libc::ECANCELED | libc::ENOENT | libc::EALREADY => Ok(()),
    code => Err(IoError::from(io::Error::from_raw_os_error(code))),
  }
}

impl<O: UringOp> OpFuture<'_, O> {
  /// Runs the slot state machine, linking `deadline` when one is asked for.
  fn poll_with(
    self: Pin<&mut Self>,
    cx: &mut Context<'_>,
    deadline: Option<Duration>,
  ) -> Poll<O::Output> {
    // SAFETY: the operation value and its token are never projected as pinned
    // fields. The value moves at most once, from `Init` into `submit`, and the
    // driver never hands out a reference into the future's state.
    let this = unsafe { self.get_unchecked_mut() };
    match &mut this.state {
      OpState::Init(slot) => {
        // A polled future always carries its operation; a second poll after
        // completion is rejected below, so the value can only be missing when
        // the future was already resolved.
        let Some(op) = slot.take() else {
          return Poll::Pending;
        };
        let mut inner = this.driver.borrow_mut();
        if !inner.cancel_li.is_empty() {
          queue_cancel_li(&mut inner);
        }
        // A linked deadline takes a second slot in the same submission, so the
        // reservation asks for both up front instead of leaving the queue after
        // the guarded entry already points at its buffer.
        let need = if deadline.is_some() { 2 } else { 1 };
        if inner.ring.sq_free() < need {
          // A full queue is the only reason this reservation cannot proceed;
          // flushing first keeps a busy loop from failing valid submissions.
          let _ = inner.ring.submit_and_wait(0, Some(Duration::ZERO));
        }
        if inner.ring.sq_free() < need {
          drop(inner);
          this.state = OpState::Done;
          return Poll::Ready(op.fail(IoError::from(io::Error::new(
            io::ErrorKind::WouldBlock,
            TXT_RING_FULL,
          ))));
        }
        // The allocation hands back the address it already computed, so the
        // submission never re-resolves the key it just created.
        let (key, slot_nn) = inner.slab.alloc_with_ptr(op.kind(), op.aux());
        let ctx_ptr = InFlightSlot::raw_ctx_ptr(slot_nn);
        let (mut sqe, mut raw) = op.submit_in(this.driver, &mut inner, key, ctx_ptr);
        let mut link_tag = None;
        // The driver owns the timespec until the kernel reports the tag back,
        // so a cancelled future can never free memory the kernel still reads.
        let link = deadline.map(|dur| inner.alloc_link_ts(dur));
        let pushed = if let Some((link, ts_addr)) = link {
          // The kernel ties the deadline to the entry right before it, so the
          // guarded entry carries the link bit and the timespec entry follows.
          sqe.flag |= IOSQE_IO_LINK;
          if inner.ring.push_sqe(sqe).is_err() {
            inner.free_link_ts(link.tag);
            false
          } else {
            let timeout_sqe = Sqe::prep_link_timeout(ts_addr, link.tag);
            if inner.ring.push_sqe(timeout_sqe).is_ok() {
              link_tag = Some(link);
            } else {
              // The two-slot reservation makes this unreachable; the queued
              // entry must not chain onto the next unrelated one, so the link
              // flag is stripped best effort and the deadline is released.
              inner.ring.clear_last_link_flag();
              inner.free_link_ts(link.tag);
            }
            true
          }
        } else {
          inner.ring.push_sqe(sqe).is_ok()
        };
        if !pushed {
          // The free-space check above makes this unreachable on one thread,
          // but a rejection still has to hand the buffer back. The submission
          // already consumed the operation, so the token is released through a
          // synthetic completion instead of [`UringOp::fail`]; `-EAGAIN` maps
          // onto the same `WouldBlock` kind the reservation miss reports.
          let released_fd = O::release_in(&mut raw, &mut inner);
          inner.slab.free(key);
          drop(inner);
          drop(released_fd);
          this.state = OpState::Done;
          // SAFETY: `raw` comes from the submission that just built the entry,
          // and the entry never reached the kernel.
          return Poll::Ready(unsafe { O::complete(raw, -libc::EAGAIN, 0) });
        }
        this.state = OpState::InFlight {
          key,
          raw: Some(raw),
          link_tag,
        };
        // SAFETY: `slot_nn` was resolved for `key` before the submission and
        // points into a slab-owned page, so it is never null. `op.submit` plus
        // the successful `push_sqe` above never free or reuse that slot, and
        // `inner` still holds the only mutable borrow of the slab, so this is a
        // unique reference to a live slot in `Submitted` state.
        unsafe { &mut *slot_nn.as_ptr() }.arm_waker(cx.waker());
        Poll::Pending
      }
      OpState::InFlight { key, raw, link_tag } => {
        let link_tag = *link_tag;
        let (res, timed_out, released_fd) = {
          let mut inner = this.driver.borrow_mut();
          if let Some(pair) = inner.slab.take_result_and_free(*key) {
            // The expiry record is consumed together with a harvested result; the
            // generation guards against a slot the driver already reused.
            let timed_out = match link_tag {
              Some(link) => inner.take_link_fired(link.tag, link.r#gen),
              None => false,
            };
            let released_fd = raw.as_mut().and_then(|r| O::release_in(r, &mut inner));
            (Some(pair), timed_out, released_fd)
          } else {
            if let Some(slot) = inner.slab.get_checked_mut(*key) {
              slot.register_waker(cx.waker());
            }
            (None, false, None)
          }
        };
        drop(released_fd);
        let Some((res, cqe_flag)) = res else {
          return Poll::Pending;
        };
        let Some(raw) = raw.take() else {
          return Poll::Pending;
        };
        this.state = OpState::Done;
        // The cell borrow is gone, so the completion may release a buffer whose
        // destructor re-enters the driver.
        // SAFETY: `raw` comes from the submission that armed this slot, and the
        // completion just taken proves the kernel finished with it.
        Poll::Ready(unsafe { O::complete(raw, linked_deadline_res(res, timed_out), cqe_flag) })
      }
      OpState::Done => Poll::Pending,
    }
  }
}

impl<O: UringOp> Future for OpFuture<'_, O> {
  type Output = O::Output;

  #[inline]
  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    self.poll_with(cx, None)
  }
}

impl<O: UringOp> Future for TimedOpFuture<'_, O> {
  type Output = O::Output;

  #[inline]
  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    // SAFETY: neither the wrapped future nor its slot state is projected as
    // pinned; both are `Unpin` in every field the state machine touches.
    let this = unsafe { self.get_unchecked_mut() };
    // SAFETY: the inner future lives inside this pinned outer future for the
    // whole call and is never moved by it.
    let inner = unsafe { Pin::new_unchecked(&mut this.inner) };
    inner.poll_with(cx, Some(this.deadline))
  }
}

impl<O: UringOp> Drop for OpFuture<'_, O> {
  fn drop(&mut self) {
    let OpState::InFlight { key, raw, link_tag } = &mut self.state else {
      return;
    };
    let link_tag = *link_tag;
    let Some(raw) = raw.take() else {
      return;
    };
    let mut inner = self.driver.borrow_mut();
    // The deadline entry outlives this future: the kernel still reports it, and
    // no request is left to consume that report. Handing the reservation back
    // here frees the slot on that completion instead of recording an expiry
    // nobody reads, and the generation keeps a slot the driver already reused
    // for a newer operation out of reach. The call only touches the deadline
    // table, so it may run under this borrow.
    if let Some(link) = link_tag {
      inner.link_ts.abandon(link.tag, link.r#gen);
    }
    let slot_state = inner.slab.get_checked(*key).map(InFlightSlot::state);
    // A zero-copy send that already saw its first completion only waits for the
    // kernel's notification, so cancelling it would race the notification and
    // could release the buffer before the device finished reading it.
    let is_pending_notif = slot_state == Some(SlotState::PendingNotif);
    match slot_state {
      // The key is no longer live, or another owner already reclaimed the
      // slot: the token is released here without touching the ring.
      None | Some(SlotState::Orphan | SlotState::OrphanNotif) => {
        drop(inner);
        drop(raw);
      }
      // The completion landed but was not harvested: free the slot first and
      // only then release the token, so its destructor cannot re-enter a borrow.
      Some(SlotState::Completed | SlotState::Free) => {
        let landed = inner
          .slab
          .get_checked(*key)
          .and_then(InFlightSlot::take_result);
        inner.slab.free(*key);
        drop(inner);
        match landed {
          Some((res, cqe_flag)) => {
            // A landed result may still own an operating-system resource, such
            // as the descriptor an accept opened, or a ring buffer identifier
            // the kernel selected. The token is released only after the cell
            // borrow is gone, so the release cannot re-enter a borrowed driver.
            O::drop_completed(raw, res, cqe_flag);
          }
          None => drop(raw),
        }
      }
      Some(SlotState::Submitted | SlotState::Waiting | SlotState::PendingNotif) => {
        if O::USES_SLOT_CTX && (inner.ring.sq_unflushed() > 0 || inner.ring.sq_pending() > 0) {
          // Commit the kernel-visible overlay before the orphan context
          // replaces it, so the kernel never observes a half-written slot.
          // A bounded retry absorbs an interrupted enter without spinning.
          for _ in 0..8 {
            match inner.ring.submit_and_wait(0, Some(Duration::ZERO)) {
              Ok(0) => break,
              Ok(_) if inner.ring.sq_pending() == 0 => break,
              Ok(_) => {}
              Err(err) if err.raw_os_error() == Some(libc::EINTR) => {}
              Err(_) => break,
            }
          }
        }
        if !O::CANCEL_ON_DROP && inner.ring.sq_unflushed() > 0 {
          // An operation that must finish, such as a close, reaches the kernel
          // before the orphan takes over its slot; nothing else will submit it.
          let _ = inner.ring.submit_and_wait(0, Some(Duration::ZERO));
        }
        // A close keeps its descriptor in the kernel request. A recoverable
        // error leaves it open, and the completion pass closes it then; the raw
        // token has no destructor, so the slot alone would leak it.
        let orphan_fd = O::close_orphan_fd(&raw);
        // A submission queue the kernel has not fully accepted still points at
        // the slot overlay, so the token cannot replace it.
        let keep_ctx = O::USES_SLOT_CTX && inner.ring.sq_pending() > 0;
        let mut raw_slot = Some(raw);
        let mut can_free = true;
        if let Some(slot) = inner.slab.get_checked_mut(*key) {
          if keep_ctx {
            can_free = slot.abandon_keep_ctx();
          } else if let Some(raw) = raw_slot.take() {
            can_free = slot.abandon(raw);
          }
        }
        if can_free {
          // The slot was released while this drop ran, so its completion names no
          // live slot and the tracking entry would never be consumed.
          inner.slab.free(*key);
        } else {
          if keep_ctx {
            // The kernel still reads the overlay, so the token waits beside the
            // slot and drops when the completion releases it.
            if let Some(raw) = raw_slot.take() {
              inner.defer_raw(*key, Box::new(raw));
            }
          }
          if let Some(fd) = orphan_fd {
            inner.watch_close_orphan(*key, fd);
          }
          if O::CANCEL_ON_DROP && !is_pending_notif {
            // The slot now owns the buffer and drops it when the completion
            // arrives; a cancel entry asks the kernel to finish early. A
            // two-stage request that already saw its result only waits for the
            // notification, which no cancel may replace.
            inner.cancel_li.push(key.encode());
            let threshold = (inner.ring.sq_cap() / 2).max(1) as usize;
            if inner.cancel_li.len() >= threshold {
              let _ = flush_cancel_li(&mut inner);
            }
          }
        }
        drop(inner);
        // Only present when the key vanished between the two lookups.
        drop(raw_slot);
      }
    }
  }
}

#[cfg(test)]
#[path = "../../tests/unit/cancel.rs"]
mod test;
