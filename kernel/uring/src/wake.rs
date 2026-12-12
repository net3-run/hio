#![cfg(target_os = "linux")]

//! Cross-thread and cross-core wake handle for one Linux loop.
//!
//! A wake usually comes from a plain operating-system thread that owns no
//! `io_uring` ring, so the always-available path writes one `eventfd` counter
//! that the target loop polls with a multishot entry. When the wake instead
//! originates on another core of this backend, the calling thread already owns
//! a driver, so [`UringWake::wake_from_core`] can post a completion straight
//! into the target ring through `IORING_OP_MSG_RING` and skip the descriptor.
//!
//! The shared [`WakeGate`] makes both paths nearly free while the target loop
//! is running: a sender only reaches the kernel when the target is about to
//! sleep, and a sender that finds the loop already awake performs no syscall.

use std::{
  cell::RefCell,
  os::fd::{AsRawFd, OwnedFd, RawFd},
  ptr::eq,
  rc::{Rc, Weak},
  sync::Arc,
  time::Duration,
};

pub(crate) use hio_linux_sys::eventfd::drain_event_fd;
use hio_linux_sys::eventfd::{new_event_fd, signal_event_fd};
use hio_queue::WakeGate;
use hio_slab::IN_FLIGHT_GEN_MAX;
use hio_trait::{CoreId, IoResult, RemoteWake};

#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::accept::UDATA_ACCEPT_MAX;
use crate::uring::{DriverInner, abi::Sqe};

/// Completion identifier of the internal multishot wake poll.
pub(crate) const UDATA_WAKE_POLL: u64 = 1;
/// Completion identifier of an internal cancel entry.
pub(crate) const UDATA_CANCEL: u64 = 2;
/// Completion identifier a `MSG_RING` message posts on the target ring.
pub(crate) const UDATA_MSG_RING_DST: u64 = 3;
/// Completion identifier a `MSG_RING` message reports on the source ring.
pub(crate) const UDATA_MSG_RING_SRC: u64 = 4;
/// First completion identifier of a linked deadline entry.
///
/// Slot keys pack a generation at or above bit 32, the accept range tops out at
/// `u32::MAX` and the multishot receive range starts at bit 63, so this range
/// between them never names any other live request.
pub(crate) const UDATA_LINK_BASE: u64 = 1 << 62;
/// Highest completion identifier of a linked deadline entry.
pub(crate) const UDATA_LINK_MAX: u64 = (1 << 63) - 1;

/// First completion identifier a multishot receive entry may carry.
///
/// A receive-table key packs a generation capped at [`IN_FLIGHT_GEN_MAX`] above
/// bit 32, so setting the top bit keeps every receive identifier in the top
/// quarter of the tag space, above the slot, accept and linked-deadline ranges.
#[cfg(feature = "tcp")]
pub(crate) const UDATA_RECV_BASE: u64 = 1 << 63;

/// First completion identifier a multishot `recvmsg` entry may carry.
///
/// A stream-receive identifier packs its generation below bit 62, so the top
/// quarter of the identifier space stays free for the datagram pump, which
/// keeps the two multishot dispatches one range test apart.
#[cfg(all(feature = "udp", feature = "tcp"))]
pub(crate) const UDATA_RECVMSG_BASE: u64 = UDATA_RECV_BASE | UDATA_LINK_BASE;

/// Highest completion identifier a multishot receive entry may carry.
///
/// The `recvmsg` range starts at [`UDATA_RECVMSG_BASE`], so this range ends one
/// below it; the in-flight generation cap keeps a key below bit 62, so no
/// stream receive identifier can ever reach the end.
#[cfg(feature = "tcp")]
pub(crate) const UDATA_RECV_MAX: u64 = UDATA_RECV_BASE | (UDATA_LINK_BASE - 1);

// Disjointness of the completion-tag space: a slot key packs `gen << 32 | idx`
// and every in-flight table caps its generation at `IN_FLIGHT_GEN_MAX`, so the
// highest key a slot can encode stays below the linked-deadline range and no
// internal range can swallow a user completion. The accept and receive ranges
// sit on either side of the deadline range, so every reap dispatch is one
// ordered comparison per range.
const _: () = assert!(
  ((IN_FLIGHT_GEN_MAX as u64) << u32::BITS) | (u32::MAX as u64) < UDATA_LINK_BASE,
  "slot keys must stay below the internal completion-tag ranges",
);
#[cfg(any(feature = "tcp", feature = "uds"))]
const _: () = assert!(
  UDATA_ACCEPT_MAX < (1 << 32),
  "the accept range must stay below any packed slot key",
);
#[cfg(feature = "tcp")]
const _: () = assert!(
  UDATA_LINK_MAX < UDATA_RECV_BASE,
  "the deadline range must stay below the multishot receive range",
);
#[cfg(feature = "tcp")]
const _: () = assert!(
  UDATA_RECV_BASE | ((IN_FLIGHT_GEN_MAX as u64) << u32::BITS) | (u32::MAX as u64) <= UDATA_RECV_MAX,
  "a receive key must stay inside the multishot receive range",
);
#[cfg(all(feature = "udp", feature = "tcp"))]
const _: () = assert!(
  UDATA_RECV_MAX < UDATA_RECVMSG_BASE,
  "the stream receive range must stay below the datagram receive range",
);
#[cfg(feature = "tcp")]
const _: () = assert!((UDATA_RECV_BASE | UDATA_LINK_BASE) == 0xC000_0000_0000_0000);

/// State shared by every clone of one wake handle.
pub(crate) struct WakeInner {
  /// Closed latch and awake state consulted by both wake paths.
  gate: WakeGate,
  /// Counter the loop polls and the external path raises.
  pub(crate) event_fd: OwnedFd,
  /// Ring descriptor `MSG_RING` addresses from another core.
  pub(crate) ring_fd: OwnedFd,
  /// Whether this kernel can deliver a cross-ring message.
  pub(crate) msg_ring_ok: bool,
}

impl WakeInner {
  /// Creates the counter beside an already open ring descriptor.
  pub(crate) fn new(ring_fd: OwnedFd, msg_ring_ok: bool) -> IoResult<Self> {
    Ok(Self {
      gate: WakeGate::new(),
      event_fd: new_event_fd()?,
      ring_fd,
      msg_ring_ok,
    })
  }

  /// Descriptor the loop polls.
  #[inline]
  pub(crate) fn event_fd(&self) -> RawFd {
    self.event_fd.as_raw_fd()
  }
}

/// Handle that interrupts one Linux loop from any thread or another core.
#[derive(Clone)]
pub struct UringWake {
  /// State shared across every clone.
  pub(crate) inner: Arc<WakeInner>,
}

impl UringWake {
  /// Wraps the state a ring already built.
  #[inline]
  pub(crate) fn from_inner(inner: Arc<WakeInner>) -> Self {
    Self { inner }
  }

  /// Marks the owning loop as gone so later wakes become no-ops.
  #[inline]
  pub(crate) fn close(&self) {
    self.inner.gate.close();
  }

  /// Descriptor the loop polls.
  #[inline]
  pub(crate) fn event_fd(&self) -> RawFd {
    self.inner.event_fd()
  }

  /// Marks the owning loop as running.
  #[inline]
  pub(crate) fn set_awake(&self) {
    self.inner.gate.set_awake();
  }

  /// Marks the owning loop idle and reports a racing notification.
  #[inline]
  pub(crate) fn reset_to_idle(&self) -> bool {
    self.inner.gate.reset_to_idle()
  }

  /// Raises the event counter, dropping the write when it is already high.
  ///
  /// Both callers reached this after claiming the notification bit, so a failed
  /// write withdraws it: otherwise a retry would read the bit as an
  /// already-delivered wake and skip the very write that has to be repeated.
  fn raise_event(&self) -> IoResult<()> {
    signal_event_fd(self.inner.event_fd()).inspect_err(|_| self.inner.gate.withdraw_wake())
  }
}

impl RemoteWake for UringWake {
  #[inline]
  fn wake(&self) -> IoResult<()> {
    if self.inner.gate.start_wake() {
      return Ok(());
    }
    self.raise_event()
  }

  fn wake_from_core(&self, _src_core: CoreId) -> IoResult<()> {
    if self.inner.gate.start_wake() {
      return Ok(());
    }
    // A ring on this thread can reach the target without a descriptor write;
    // any refusal falls back to the always-available counter.
    if try_msg_ring(&self.inner) {
      return Ok(());
    }
    self.raise_event()
  }
}

// Driver currently owned by the calling thread, if any.
thread_local! {
  static ACTIVE_RING: RefCell<Option<Weak<RefCell<DriverInner>>>> = const { RefCell::new(None) };
}

/// Records the driver the calling thread just created.
pub(crate) fn register_active(driver: &Rc<RefCell<DriverInner>>) {
  ACTIVE_RING.with(|slot| *slot.borrow_mut() = Some(Rc::downgrade(driver)));
}

/// Clears the record when it still names `driver`.
pub(crate) fn clear_active(driver: &Rc<RefCell<DriverInner>>) {
  ACTIVE_RING.with(|slot| {
    let mut slot = slot.borrow_mut();
    let mine = slot
      .as_ref()
      .is_some_and(|weak| eq(weak.as_ptr(), Rc::as_ptr(driver)));
    if mine {
      *slot = None;
    }
  });
}

/// Posts one message into `target` through the calling thread's own ring.
///
/// Returns `false` when the calling thread owns no other driver, when either
/// side lacks the message operation, or when the source ring cannot accept the
/// entry, so the caller can fall back to the event descriptor.
fn try_msg_ring(target: &Arc<WakeInner>) -> bool {
  ACTIVE_RING.with(|slot| {
    let Some(source) = slot.borrow().as_ref().and_then(Weak::upgrade) else {
      return false;
    };
    let Ok(mut inner) = source.try_borrow_mut() else {
      return false;
    };
    let source_inner = inner.ring.wake_inner();
    // The same ring cannot message itself, and both kernels must support the
    // operation for the fast path to be worth trying.
    if eq(Arc::as_ptr(source_inner), Arc::as_ptr(target))
      || !source_inner.msg_ring_ok
      || !target.msg_ring_ok
    {
      return false;
    }
    if inner.ring.sq_free() == 0 {
      // Make room for the message without blocking; a still full ring falls
      // back to the descriptor below.
      let _ = inner.ring.submit_and_wait(0, Some(Duration::ZERO));
    }
    if inner.ring.sq_free() == 0 {
      return false;
    }
    let sqe = Sqe::prep_msg_ring(
      target.ring_fd.as_raw_fd(),
      UDATA_MSG_RING_DST,
      UDATA_MSG_RING_SRC,
      inner.ring.cqe_skip(),
    );
    // A ring without submit-all may leave the entry published but unconsumed;
    // that no longer counts as a delivered message, so the caller falls back
    // to the descriptor instead of trusting a partial submit.
    inner.ring.push_sqe(sqe).is_ok()
      && inner.ring.submit_and_wait(0, Some(Duration::ZERO)).is_ok()
      && inner.ring.sq_pending() == 0
  })
}
