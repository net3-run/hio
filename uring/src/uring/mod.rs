#![cfg(target_os = "linux")]

//! Linux `io_uring` event-loop driver.
//!
//! [`RawRing`] owns the kernel ABI interaction, [`PagedSlab`] owns the in-flight
//! slots, and the shared wake handle interrupts the loop from another thread or
//! another core. This module wires the three together into the portable
//! [`IoDriver`] contract; the per-core state, the completion pass, the
//! standalone deadline guard and the fixed-buffer registration each live in a
//! focused submodule.

use crate::uring::ring::ProbeMap;
pub(crate) mod abi;
mod deadline;
#[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
mod fixed;
pub(crate) mod inner;
mod link_ts;
mod reap;
pub(crate) mod ring;

#[cfg(any(feature = "tcp", feature = "fs"))]
use std::cell::Cell;
#[cfg(any(feature = "fs", feature = "watch"))]
use std::cell::OnceCell;
#[cfg(feature = "net")]
use std::ffi::c_void;
#[cfg(any(feature = "tcp", feature = "uds", feature = "fs", feature = "net"))]
use std::os::fd::FromRawFd;
#[cfg(any(feature = "net", feature = "fs"))]
use std::os::fd::OwnedFd;
#[cfg(any(feature = "tcp", feature = "fs"))]
use std::rc::Weak;
#[cfg(feature = "tcp")]
use std::sync::atomic::AtomicU32;
use std::{
  any::Any,
  cell::RefCell,
  future::Future,
  io,
  mem::{forget, size_of, take},
  os::fd::RawFd,
  pin::Pin,
  ptr,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
  },
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

#[cfg(feature = "fs")]
use hio_fsblock::FsPool;
#[cfg(feature = "signal")]
use hio_linux_sys::signal::LinuxSignalState;
use hio_linux_sys::topo::mono_now_ns;
#[cfg(feature = "watch")]
use hio_linux_sys::watch::InotifyMux;
#[cfg(feature = "signal")]
use hio_posix::signal::POSIX_SUPPORTED;
#[cfg(feature = "net")]
use hio_slab::Slab;
#[cfg(any(feature = "net", feature = "fs"))]
use hio_slab::WeakHookList;
use hio_slab::{CompleteAction, InFlightSlot, PagedSlab, SlotKey, SlotState};
#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_slab::{GenSlab, ReadyKey};
#[cfg(feature = "fs")]
use hio_trait::AuxDrain;
#[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
use hio_trait::IoSliceRaw;
#[cfg(feature = "net")]
use hio_trait::PollMode;
#[cfg(feature = "net")]
use hio_trait::ReclaimHook;
use hio_trait::{
  BufResult, Cap, DriverCfg, IoBuf, IoDriver, IoError, IoResult, ReactorKind, SignalSet,
};
pub(crate) use link_ts::LinkTag;
use link_ts::LinkTs;
#[cfg(any(feature = "tcp", feature = "uds"))]
use op_code::OP_ACCEPT;
#[cfg(any(feature = "net", feature = "fs"))]
use op_code::OP_CLOSE;
#[cfg(feature = "fs")]
use op_code::OP_OPENAT;
#[cfg(feature = "tcp")]
use op_code::OP_RECV;
use op_code::{OP_NOP, OP_POLL_ADD, OP_TIMEOUT};

#[cfg(feature = "net")]
use self::abi::{
  IO_URING_NAPI_REGISTER_OP, IORING_REGISTER_NAPI, IORING_UNREGISTER_NAPI, IoUringNapi,
};
#[cfg(feature = "tcp")]
use self::abi::{IORING_CQE_BUFFER_SHIFT, IORING_CQE_F_BUF_MORE, IORING_CQE_F_BUFFER};
#[cfg(feature = "signal")]
use self::reap::drain_signal;
pub use self::{abi::op_code, deadline::StandaloneTimeoutWait};
use self::{
  abi::{
    Cqe, IORING_CQE_F_MORE, IORING_CQE_F_NOTIF, IORING_SETUP_IOPOLL, IORING_SETUP_SQPOLL,
    KernelTimespec, Sqe,
  },
  reap::{
    push_cancel_any, queue_timeout_remove_li, reap, recycle_buf, shrink_scratch, submit_wait_inner,
    wake_task_li,
  },
  ring::RawRing,
};
pub(crate) use self::{
  inner::DriverInner,
  reap::{flush_cancel_li, queue_cancel_li},
};
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::accept::{MultiAccept, UDATA_ACCEPT_BASE, UDATA_ACCEPT_MAX, apply_completion};
#[cfg(feature = "tcp")]
use crate::bufring::PbufRing;
#[cfg(any(feature = "net", feature = "fs"))]
use crate::cancel::close_recoverable;
#[cfg(any(feature = "net", feature = "fs"))]
use crate::fixedfd::{FixedFdTable, drain_pending_fixed_release};
#[cfg(feature = "net")]
use crate::net::{UringSock, drain_pending_fd_release};
#[cfg(feature = "tcp")]
use crate::recvm::{MultiRecv, UDATA_RECV_BASE, UDATA_RECV_MAX, apply_recv_completion};
#[cfg(all(feature = "udp", feature = "tcp"))]
use crate::recvm::{UDATA_RECVMSG_BASE, UDATA_RECVMSG_MAX};
#[cfg(any(feature = "fs", feature = "tcp"))]
use crate::scratch::{PoolRef, ScratchPool};
#[cfg(all(feature = "udp", feature = "tcp"))]
use crate::udp::recvmsg::{MultiRecvMsg, RecvmsgQueue, apply_recvmsg_completion};
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::waiter::drain_parked_waker_li;
use crate::{
  cancel::{self, NopOp, OpFuture, PollInOp, TimedOpFuture, TimeoutOp, deadline_expired},
  wake::{
    UDATA_CANCEL, UDATA_LINK_BASE, UDATA_LINK_MAX, UDATA_MSG_RING_DST, UDATA_MSG_RING_SRC,
    UDATA_WAKE_POLL, UringWake, clear_active, drain_event_fd, register_active,
  },
};

/// Message returned when the submission queue has no room for a new entry.
pub(crate) const TXT_RING_FULL: &str = "submission queue is full";

/// Message returned when a socket handle belongs to another driver.
#[cfg(feature = "net")]
pub(crate) const TXT_FOREIGN_SOCK: &str = "socket belongs to another driver";

/// How long teardown waits for canceled requests to complete.
const DROP_WAIT: Duration = Duration::from_millis(100);

/// One bounded teardown wait.
const DROP_POLL: Duration = Duration::from_millis(5);

/// Consecutive slow inline opens after which the loop stops opening inline.
///
/// One cold or delayed lookup must not retire a fast path that serves every
/// later open, so only a streak moves the loop back to the ring. The bound the
/// file layer measures against is wide enough that a preempted lookup does not
/// count, so a streak means the lookup now waits on something else.
#[cfg(feature = "fs")]
const SLOW_OPEN_STREAK: u8 = 2;

/// Loops whose slot table had to be leaked at teardown.
///
/// The counter is process-wide because the driver that incremented it is gone by
/// the time a caller reads it. A non-zero value reports a kernel request that
/// outlived its driver past the bounded wait, so its slot pages and payloads were
/// left mapped instead of being freed under the kernel.
static TEARDOWN_LEAK_CNT: AtomicU64 = AtomicU64::new(0);

/// Number of loops whose slot table was deliberately leaked at teardown.
///
/// The counter counts leaks, not slots: one abandoned slot table or one
/// kernel-held provided buffer ring adds one. A leak happens only when a
/// bounded teardown still finds kernel-shared memory it cannot release, because
/// the kernel may then still read through the pages, so freeing them would be a
/// use-after-free. An armed multishot receive keeps the teardown loop alive but
/// owns no slot table memory, so it never counts. The pages and their payloads
/// stay mapped for the life of the process, and this counter makes the trade
/// observable.
#[inline]
pub fn teardown_leak_cnt() -> u64 {
  TEARDOWN_LEAK_CNT.load(Ordering::Relaxed)
}

/// Records one deliberate teardown leak of kernel-shared memory.
#[inline]
pub(crate) fn note_teardown_leak() {
  TEARDOWN_LEAK_CNT.fetch_add(1, Ordering::Relaxed);
}

/// Scratch-buffer capacity above which idle reclamation releases the allocation.
pub(crate) const SCRATCH_KEEP: usize = 64;

/// Signals the compiled completion backend can deliver.
#[cfg(feature = "signal")]
const CAP_SIGNAL: SignalSet = POSIX_SUPPORTED;

/// Signals the compiled completion backend can deliver.
#[cfg(not(feature = "signal"))]
const CAP_SIGNAL: SignalSet = SignalSet::EMPTY;

/// Outcome entries one multishot accept or receive entry may queue before its
/// entry pauses.
///
/// The kernel keeps producing after submit, so an application that stops
/// draining would otherwise queue descriptors or blocks without bound. The
/// shared bound keeps both pumps and their bounded-queue cancels in lockstep.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) const MULTI_READY_MAX: usize = 64;

/// Deferred slot tokens whose kernel overlay is still live, indexed by slot
/// index so releasing a completed slot is one direct store instead of a scan.
pub(crate) type DeferredRaw = Vec<Option<Box<dyn Any>>>;

/// Event loop driver backed by a raw `io_uring` ring.
pub struct UringDriver {
  /// Ring, slots and wake handle of this loop.
  pub(crate) inner: Rc<RefCell<DriverInner>>,
  /// Setup flags the kernel accepted, fixed for the life of the ring.
  setup_flag: u32,
  /// Feature bits the kernel reported, fixed for the life of the ring.
  feat_flag: u32,
  /// Operation support table built at registration, fixed for the ring's life.
  probe: ProbeMap,
  /// Whether the ring reports `IORING_FEAT_NO_IOWAIT`, fixed for its life.
  no_iowait: bool,
  /// Whether a file open may run in the submitting thread.
  #[cfg(feature = "fs")]
  pub(crate) inline_open: bool,
  /// Whether a buffered transfer may complete in the submitting thread.
  #[cfg(feature = "fs")]
  pub(crate) inline_probe: bool,
  /// Set once an inline open blocked long enough to look like a slow lookup.
  ///
  /// A local lookup answers in a few microseconds, so the loop keeps opening
  /// paths inline and saves the ring round trip. A lookup that took longer than
  /// the file layer's slow bound may have waited on a network file system, and
  /// later opens return to the ring so the loop is not parked on the next one.
  #[cfg(feature = "fs")]
  pub(crate) open_inline_off: Cell<bool>,
  /// Consecutive inline opens that took longer than the file layer's bound.
  #[cfg(feature = "fs")]
  open_slow_streak: Cell<u8>,
  /// Whether the kernel rejected multishot receive, fixed for the ring's life.
  #[cfg(feature = "tcp")]
  pub(crate) recv_multi_off: Cell<bool>,
  /// Disk pool for blocking file operations, started on demand.
  #[cfg(feature = "fs")]
  fs_pool: OnceCell<Rc<FsPool>>,
  /// Shared `inotify` multiplexer for directory watches on this loop.
  #[cfg(feature = "watch")]
  inotify: OnceCell<Rc<InotifyMux>>,
}

impl UringDriver {
  /// Creates a driver and a matching wake handle.
  pub fn new(cfg: &DriverCfg) -> IoResult<(Rc<Self>, UringWake)> {
    let ring = RawRing::new(cfg)?;
    let setup_flag = ring.setup_flag;
    let feat_flag = ring.feat_flag;
    let probe = ring.probe;
    let no_iowait = ring.no_iowait;
    let link_cap = ring.sq_cap() as usize;
    // The driver reports the geometry, tier and wait policy the kernel really
    // accepted instead of the request, so the runtime profile reads back the
    // effective values after a fallback.
    let mut actual = *cfg;
    actual.sq_cap = ring.sq_cap();
    actual.cq_mult = ring.cq_mult();
    actual.setup_tier = ring.setup_tier();
    actual.poll_mode = ring.effective_poll_mode(cfg.poll_mode);
    // NAPI is opt-in and only becomes effective after the kernel accepts the
    // registration below, which also records the network poll budget. Unlike
    // the readiness backend, this loop never applies `SO_BUSY_POLL` to adopted
    // sockets, so an unaccepted registration leaves no budget in force.
    actual.napi = false;
    actual.net_busy_poll_us = 0;
    let wake = UringWake::from_inner(Arc::clone(ring.wake_inner()));
    let inner = DriverInner {
      ring,
      slab: PagedSlab::with_min_keep_page(0),
      #[cfg(feature = "signal")]
      signal: LinuxSignalState::new(wake.event_fd()),
      #[cfg(feature = "signal")]
      signal_armed: false,
      wake: wake.clone(),
      cfg: actual,
      cancel_li: Vec::new(),
      timeout_remove_li: Vec::new(),
      deferred_raw_li: Vec::new(),
      deferred_live_cnt: 0,
      waker_buf_li: Vec::new(),
      release_raw_buf_li: Vec::new(),
      #[cfg(any(feature = "fs", feature = "tcp"))]
      scratch: ScratchPool::new(),
      wake_armed: false,
      wake_poll_multi: true,
      msg_wake_cnt: 0,
      event_wake_cnt: 0,
      #[cfg(any(feature = "net", feature = "fs"))]
      fixed_fd: FixedFdTable::new(cfg.fixed_fd_cap),
      #[cfg(feature = "net")]
      fd_slab: Slab::new(),
      #[cfg(any(feature = "net", feature = "fs"))]
      release_fd_li: Vec::new(),
      #[cfg(feature = "fs")]
      aux_li: WeakHookList::new(),
      #[cfg(feature = "fs")]
      aux_live_li: Vec::new(),
      #[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
      fixed_buf_registered: false,
      #[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
      fixed_buf_range_li: Vec::new(),
      #[cfg(feature = "net")]
      reclaim_li: WeakHookList::new(),
      #[cfg(feature = "tcp")]
      next_bgid: 1,
      #[cfg(feature = "tcp")]
      pbuf_ring_li: Vec::new(),
      #[cfg(feature = "tcp")]
      pbuf_tail_dirty: Arc::new(AtomicU32::new(0)),
      #[cfg(all(feature = "fs", feature = "tcp"))]
      splice_pipe_li: Vec::new(),
      #[cfg(any(feature = "tcp", feature = "uds"))]
      accept_slab: GenSlab::new(),
      #[cfg(any(feature = "tcp", feature = "uds"))]
      accept_need_arm_li: Vec::new(),
      #[cfg(feature = "tcp")]
      recv_slab: GenSlab::new(),
      #[cfg(feature = "tcp")]
      recv_need_arm_li: Vec::new(),
      #[cfg(all(feature = "udp", feature = "tcp"))]
      recvmsg_slab: GenSlab::new(),
      #[cfg(all(feature = "udp", feature = "tcp"))]
      recvmsg_need_arm_li: Vec::new(),
      #[cfg(all(feature = "udp", feature = "tcp"))]
      recvmsg_multi_off: false,
      link_ts: LinkTs::new(link_cap),
      #[cfg(any(feature = "net", feature = "fs"))]
      close_orphan_li: Vec::new(),
      #[cfg(feature = "net")]
      napi_reg: None,
    };
    let driver = Rc::new(Self {
      inner: Rc::new(RefCell::new(inner)),
      setup_flag,
      feat_flag,
      probe,
      no_iowait,
      #[cfg(feature = "fs")]
      inline_open: cfg.inline_open,
      #[cfg(feature = "fs")]
      inline_probe: cfg.inline_probe,
      #[cfg(feature = "tcp")]
      recv_multi_off: Cell::new(false),
      #[cfg(feature = "fs")]
      open_inline_off: Cell::new(false),
      #[cfg(feature = "fs")]
      open_slow_streak: Cell::new(0),
      #[cfg(feature = "fs")]
      fs_pool: OnceCell::new(),
      #[cfg(feature = "watch")]
      inotify: OnceCell::new(),
    });
    // A busy-poll request implies NAPI, and an explicit `napi` flag registers
    // it on its own. A kernel that rejects the command leaves the loop on the
    // interrupt path; construction never fails because of this opt-in.
    #[cfg(feature = "net")]
    if cfg.napi || cfg.poll_mode.is_busy_poll() {
      let busy_poll_to = match cfg.poll_mode {
        PollMode::BusyPoll { us } => us,
        _ => cfg.net_busy_poll_us,
      };
      // The registration records the effective flag itself; an unexpected
      // error leaves it false and keeps the interrupt path.
      let _ = driver.register_napi(busy_poll_to);
    }
    // Cross-core wakes find this ring through the calling thread's registration.
    register_active(&driver.inner);
    Ok((driver, wake))
  }

  /// Setup flags the kernel accepted.
  #[inline]
  pub fn setup_flag(&self) -> u32 {
    self.setup_flag
  }

  /// Feature bits the kernel reported.
  #[inline]
  pub fn feat_flag(&self) -> u32 {
    self.feat_flag
  }

  /// Whether the kernel advertised feature bit `bit`.
  #[cfg(any(feature = "tcp", feature = "fs"))]
  #[inline]
  pub(crate) fn has_feat(&self, bit: u32) -> bool {
    self.feat_flag & bit != 0
  }

  /// Reports whether the kernel advertises `op`.
  #[inline]
  pub fn supports_op(&self, op: u8) -> bool {
    self.probe.has(op)
  }

  /// Reports whether the ring descriptor was registered with itself.
  #[inline]
  pub fn ring_registered(&self) -> bool {
    self.inner.borrow().ring.ring_registered
  }

  /// Reports whether blocking waits can skip the iowait accounting.
  #[inline]
  pub fn no_iowait(&self) -> bool {
    self.no_iowait
  }

  /// Number of slots currently owned by an operation.
  #[inline]
  pub fn live_slot_cnt(&self) -> usize {
    self.inner.borrow().slab.live_slot_cnt()
  }

  /// Number of live slot pages.
  #[inline]
  pub fn live_page_cnt(&self) -> usize {
    self.inner.borrow().slab.live_page_cnt()
  }

  /// Cross-core `MSG_RING` wakes this loop reaped.
  #[inline]
  pub fn msg_wake_cnt(&self) -> u64 {
    self.inner.borrow().msg_wake_cnt
  }

  /// Event-descriptor wake polls this loop reaped.
  #[inline]
  pub fn event_wake_cnt(&self) -> u64 {
    self.inner.borrow().event_wake_cnt
  }

  /// Geometry this driver was built with.
  #[inline]
  pub fn cfg(&self) -> DriverCfg {
    self.inner.borrow().cfg
  }

  /// Submits one no-op operation.
  pub fn submit_nop(&self) -> IoResult<SlotKey> {
    self.submit_slot(OP_NOP, |key| Sqe::prep_nop(key.encode()))
  }

  /// Submits one readable poll on `fd`.
  pub fn submit_poll_in(&self, fd: RawFd) -> IoResult<SlotKey> {
    self.submit_slot(OP_POLL_ADD, |key| Sqe::prep_poll_in(fd, key.encode()))
  }

  /// Reserves a slot, builds its entry and pushes the entry into the ring.
  fn submit_slot(&self, kind: u8, build: impl FnOnce(SlotKey) -> Sqe) -> IoResult<SlotKey> {
    let mut inner = self.inner.borrow_mut();
    let key = inner.slab.alloc(kind, 0);
    match inner.ring.push_sqe(build(key)) {
      Ok(()) => Ok(key),
      Err(_) => {
        inner.slab.free(key);
        Err(IoError::from(io::Error::new(
          io::ErrorKind::WouldBlock,
          TXT_RING_FULL,
        )))
      }
    }
  }

  /// Takes the result of a completed operation and frees its slot.
  ///
  /// Returns `None` while the kernel has not completed the operation yet, or
  /// when `key` no longer names a live slot.
  pub fn take_slot_res(&self, key: SlotKey) -> Option<(i32, u32)> {
    let mut inner = self.inner.borrow_mut();
    let res = inner.slab.get_checked(key)?.take_result()?;
    inner.slab.free(key);
    Some(res)
  }

  /// Runs one no-op and resolves when the kernel completes it.
  ///
  /// Kept public for the workspace integration tests, which pin the entry and
  /// its cancellation behaviour on a live kernel.
  #[inline]
  pub fn nop(&self) -> impl Future<Output = IoResult<()>> + use<'_> {
    OpFuture::new(&self.inner, NopOp)
  }

  /// Waits for readable data on `fd` under an inline kernel deadline.
  ///
  /// The deadline rides on `IORING_OP_LINK_TIMEOUT` instead of a user-space
  /// timer node, so an expiry cancels the poll in the kernel and resolves as
  /// [`io::ErrorKind::TimedOut`] rather than surfacing `-ECANCELED`.
  ///
  /// Kept public for the workspace integration tests, which pin the linked
  /// deadline expiry on a live kernel.
  #[inline]
  pub fn poll_in_timeout(
    &self,
    fd: RawFd,
    dur: Duration,
  ) -> impl Future<Output = IoResult<()>> + use<'_> {
    TimedOpFuture::new(&self.inner, PollInOp::new(fd), dur)
  }

  /// Waits for `dur`, keeping `buf` alive and handing it back afterwards.
  #[inline]
  pub fn timeout_with_buf<B: IoBuf>(
    &self,
    dur: Duration,
    buf: B,
  ) -> impl Future<Output = BufResult<(), B>> + use<'_, B> {
    OpFuture::new(&self.inner, TimeoutOp::new(dur, buf))
  }

  /// Arms `dur` as a standalone deadline the caller can end early.
  ///
  /// The default wait deadline rides the extended `io_uring_enter` argument and
  /// a per-operation deadline rides `IORING_OP_LINK_TIMEOUT`; this third mode
  /// submits an independent `IORING_OP_TIMEOUT` entry for a batch wait instead.
  /// The future resolves as [`io::ErrorKind::TimedOut`] when the deadline
  /// expires and as `Ok` when the entry was removed (or already gone) through
  /// [`UringDriver::timeout_remove`]; dropping the wait queues the removal, so
  /// a batch that finished early never pays a user-space timer node.
  #[inline]
  pub fn timeout_standalone(&self, dur: Duration) -> StandaloneTimeoutWait<'_> {
    StandaloneTimeoutWait::new(&self.inner, dur)
  }

  /// Removes the armed standalone deadline named by `tag`.
  ///
  /// The removal is queued and flushed like a cancel; a kernel that reports the
  /// entry already gone (`-ENOENT`/`-EALREADY`) is the normal end of a wait
  /// that finished first, so neither surfaces as an error. A tag taken from a
  /// wait that already resolved removes nothing.
  pub fn timeout_remove(&self, tag: u64) -> IoResult<()> {
    let mut inner = self.inner.borrow_mut();
    inner.timeout_remove_li.push(tag);
    queue_timeout_remove_li(&mut inner);
    if inner.timeout_remove_li.is_empty() {
      // The queued removals fit the ring; one submit puts them and every staged
      // entry into the kernel so the deadline stops at once.
      inner.ring.submit_and_wait(0, Some(Duration::ZERO))?;
    }
    Ok(())
  }

  /// Re-arms the armed standalone deadline named by `tag` to `dur`.
  ///
  /// The new deadline rides `IORING_OP_TIMEOUT_REMOVE` with
  /// `IORING_TIMEOUT_UPDATE`; its timespec is owned by the driver until the
  /// kernel reports the tag back, exactly like a linked deadline. A kernel
  /// without the update form rejects the entry, which keeps the old deadline in
  /// force instead of cancelling the wait.
  pub fn timeout_update(&self, tag: u64, dur: Duration) -> IoResult<()> {
    let mut inner = self.inner.borrow_mut();
    let (new_tag, addr) = inner.alloc_link_ts(dur);
    if inner.ring.sq_free() == 0 {
      let _ = inner.ring.submit_and_wait(0, Some(Duration::ZERO));
    }
    if inner
      .ring
      .push_sqe(Sqe::prep_timeout_update(addr, tag, new_tag.tag))
      .is_err()
    {
      // The deadline never reached the kernel, so the driver keeps it.
      inner.free_link_ts(new_tag.tag);
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::WouldBlock,
        TXT_RING_FULL,
      )));
    }
    // No request future owns this reservation: the caller re-arms a standalone
    // wait and only keeps the tag it already had. Once the entry is accepted, an
    // abandoned reservation is released by its own completion, expired or not,
    // instead of recording an expiry nobody would consume.
    inner.ring.submit_and_wait(0, Some(Duration::ZERO))?;
    inner.link_ts.abandon(new_tag.tag, new_tag.r#gen);
    Ok(())
  }

  /// Runs the wakers and releases deferred tokens outside the cell borrow,
  /// then recycles both emptied scratch buffers for the next turn.
  fn settle_turn(&self, mut waker_li: Vec<Waker>, mut release_raw_li: Vec<Box<dyn Any>>) {
    // An orphan reclaim inside the completion pass may have queued a socket
    // descriptor reference, a fixed-table index or a parked multishot waiter
    // until this borrow ended; the three drains settle all of them here.
    #[cfg(feature = "net")]
    drain_pending_fd_release();
    #[cfg(any(feature = "net", feature = "fs"))]
    drain_pending_fixed_release();
    #[cfg(any(feature = "tcp", feature = "uds"))]
    drain_parked_waker_li();
    // Wakers run only after the cell borrow is gone, so a woken task can enter
    // the driver again immediately.
    wake_task_li(&mut waker_li);
    release_raw_li.clear();
    let mut inner = self.inner.borrow_mut();
    recycle_buf(&mut inner.waker_buf_li, waker_li);
    recycle_buf(&mut inner.release_raw_buf_li, release_raw_li);
  }
}

#[cfg(any(feature = "net", feature = "fs"))]
impl UringDriver {
  /// Registered fixed-descriptor slots this driver was built with.
  #[inline]
  pub fn fixed_fd_cap(&self) -> u32 {
    self.inner.borrow().fixed_fd.cap()
  }

  /// Fixed-descriptor slots currently bound to a live descriptor.
  #[inline]
  pub fn fixed_fd_live_cnt(&self) -> u32 {
    self.inner.borrow().fixed_fd.live_cnt()
  }

  /// Whether the sparse table was registered with the kernel.
  #[inline]
  pub fn fixed_fd_active(&self) -> bool {
    self.inner.borrow().fixed_fd.is_active()
  }
}

#[cfg(feature = "fs")]
impl UringDriver {
  /// Disk pool of this loop, started on demand for blocking file operations.
  pub(crate) fn fs_pool(&self) -> IoResult<&Rc<FsPool>> {
    if let Some(pool) = self.fs_pool.get() {
      return Ok(pool);
    }
    let wake = self.inner.borrow().wake.clone();
    let pool = FsPool::start(wake, "hio-uring-fs")?;
    self
      .inner
      .borrow_mut()
      .aux_li
      .register(Rc::downgrade(&pool) as Weak<dyn AuxDrain>);
    let _ = self.fs_pool.set(pool);
    Ok(self.fs_pool.get().expect("the disk pool was just stored"))
  }

  /// Drains auxiliary completion hooks outside the driver borrow.
  fn drain_aux(&self) -> usize {
    let mut live_li = {
      let mut inner = self.inner.borrow_mut();
      if inner.aux_li.is_empty() {
        return 0;
      }
      let mut scratch = take(&mut inner.aux_live_li);
      inner.aux_li.upgrade_into(&mut scratch);
      scratch
    };
    let cnt: usize = live_li.iter().map(|hook| hook.drain()).sum();
    live_li.clear();
    let mut inner = self.inner.borrow_mut();
    if inner.aux_live_li.is_empty() {
      inner.aux_live_li = live_li;
    }
    cnt
  }

  /// Records how long one inline open took.
  ///
  /// A fast open clears the streak; a slow one retires the inline path after
  /// [`SLOW_OPEN_STREAK`] of them, on the assumption that the lookup now waits
  /// on something the loop must not wait on itself.
  #[cfg(feature = "fs")]
  pub(crate) fn note_open_slow(&self, slow: bool) {
    if !slow {
      self.open_slow_streak.set(0);
      return;
    }
    let streak = self.open_slow_streak.get().saturating_add(1);
    self.open_slow_streak.set(streak);
    if streak >= SLOW_OPEN_STREAK {
      self.open_inline_off.set(true);
    }
  }
}

#[cfg(feature = "watch")]
impl UringDriver {
  /// Shared `inotify` multiplexer of this loop, opened on first watch.
  pub(crate) fn inotify_mux(&self) -> IoResult<&Rc<InotifyMux>> {
    hio_linux_sys::watch::inotify_mux(&self.inotify)
  }
}

#[cfg(feature = "tcp")]
impl UringDriver {
  /// Multishot receive entries currently armed in the kernel.
  #[inline]
  pub fn recv_multi_armed_cnt(&self) -> usize {
    self
      .inner
      .borrow()
      .recv_slab
      .iter()
      .filter(|(_, entry)| entry.is_armed())
      .count()
  }
}

#[cfg(feature = "net")]
impl UringDriver {
  /// Enables NAPI busy polling on this ring for `busy_poll_to` microseconds.
  ///
  /// Registration is opt-in and best effort: a kernel without the command
  /// reports `false` and the loop keeps its interrupt-driven completion path,
  /// while a real failure is returned unchanged. The reported network poll
  /// budget follows the accepted registration and returns to zero whenever the
  /// kernel rejects or fails the command, since this loop has no `SO_BUSY_POLL`
  /// fallback of its own.
  pub fn register_napi(&self, busy_poll_to: u32) -> IoResult<bool> {
    let mut inner = self.inner.borrow_mut();
    if let Some(reg) = inner.napi_reg {
      // A later request keeps the registration the ring really holds, so the
      // reported budget never claims a poll timeout the kernel is not using.
      inner.cfg.napi = true;
      inner.cfg.net_busy_poll_us = reg.busy_poll_to;
      return Ok(true);
    }
    let arg = IoUringNapi {
      busy_poll_to,
      // Busy polling is the point of this opt-in, so it is preferred whenever
      // the network stack can poll.
      prefer_busy_poll: 1,
      opcode: IO_URING_NAPI_REGISTER_OP,
      ..IoUringNapi::default()
    };
    match inner
      .ring
      .register(IORING_REGISTER_NAPI, (&raw const arg).cast::<c_void>(), 1)
    {
      Ok(_) => {
        inner.napi_reg = Some(arg);
        inner.cfg.napi = true;
        inner.cfg.net_busy_poll_us = busy_poll_to;
        Ok(true)
      }
      // An older kernel does not know the command; the caller stays on the
      // interrupt path exactly as if it had never asked.
      Err(err)
        if matches!(
          err.raw_os_error(),
          Some(libc::EINVAL | libc::EOPNOTSUPP | libc::ENOSYS | libc::EPERM | libc::EACCES)
        ) =>
      {
        inner.cfg.napi = false;
        inner.cfg.net_busy_poll_us = 0;
        Ok(false)
      }
      Err(err) => {
        inner.cfg.napi = false;
        inner.cfg.net_busy_poll_us = 0;
        Err(err)
      }
    }
  }

  /// Submits one poll that reports `mask` events on `sock`.
  ///
  /// The entry addresses the registered index when the socket owns one and the
  /// raw descriptor otherwise, so a full table degrades transparently and a
  /// socket that never proved long-lived stays unregistered. The entry carries
  /// no reference of its own, so the caller must keep the handle alive until
  /// the poll completes.
  pub fn submit_poll_sock(&self, sock: &UringSock, mask: u32) -> IoResult<SlotKey> {
    let (fd, _) = self.sock_target(sock)?;
    let fixed_idx = self.promote_fixed(sock);
    self.submit_slot(OP_POLL_ADD, |key| {
      Sqe::prep_poll_add(fd, mask, key.encode()).with_maybe_fixed(fixed_idx)
    })
  }
}

#[cfg(any(feature = "fs", feature = "tcp"))]
impl UringDriver {
  /// Idle short-path buffers held by the scratch pool.
  #[inline]
  #[cfg(feature = "fs")]
  pub fn path_scratch_idle_cnt(&self) -> usize {
    self.inner.borrow().scratch.borrow().path_idle_cnt()
  }

  /// Idle read-side scatter/gather tables held by the scratch pool.
  #[inline]
  pub fn iov_mut_scratch_idle_cnt(&self) -> usize {
    self.inner.borrow().scratch.borrow().iov_mut_idle_cnt()
  }

  /// Idle write-side scatter/gather tables held by the scratch pool.
  #[inline]
  pub fn iov_scratch_idle_cnt(&self) -> usize {
    self.inner.borrow().scratch.borrow().iov_idle_cnt()
  }
}

impl Drop for UringDriver {
  fn drop(&mut self) {
    // A wake from this thread must no longer find the loop being torn down.
    clear_active(&self.inner);
    // Declared before the borrow so the wakers it collects are woken after it.
    #[cfg(feature = "signal")]
    let mut sig_waker_li = Vec::new();
    let mut inner = self.inner.borrow_mut();
    // The handler must stop touching this loop's event descriptor before the
    // wake handle or the driver state is released.
    #[cfg(feature = "signal")]
    inner.signal.borrow_mut().shutdown(&mut sig_waker_li);
    inner.wake.close();
    // Submit everything already queued, then ask the kernel to drop whatever
    // remains so orphaned buffers still get their final completion.
    let _ = inner.ring.submit_and_wait(0, Some(Duration::ZERO));
    queue_timeout_remove_li(&mut inner);
    let _ = flush_cancel_li(&mut inner);
    let deadline = Instant::now() + DROP_WAIT;
    let mut waker_li = Vec::new();
    let mut release_raw_li = Vec::new();
    // Harvest whatever already completed before deciding to cancel anything,
    // so a finished request does not keep the teardown loop alive.
    reap(&mut inner, &mut waker_li, &mut release_raw_li);
    // A multishot receive owns no slot but still holds kernel blocks, so it
    // keeps the teardown loop alive exactly like a live slot does.
    let pending = |inner: &DriverInner| inner.slab.live_slot_cnt() > 0 || inner.has_armed_recv();
    let mut cancel_any_sent = false;
    if pending(&inner) {
      cancel_any_sent = push_cancel_any(&mut inner);
    }
    while pending(&inner) && Instant::now() < deadline {
      let _ = inner.ring.submit_and_wait(1, Some(DROP_POLL));
      reap(&mut inner, &mut waker_li, &mut release_raw_li);
      // An unsent per-key cancel or timeout removal still has to reach the
      // kernel, but the blanket cancel is submitted once: repeating it after
      // every CQE would spin on the same pending requests.
      if !inner.cancel_li.is_empty() || !inner.timeout_remove_li.is_empty() {
        queue_timeout_remove_li(&mut inner);
        let _ = flush_cancel_li(&mut inner);
      }
      if pending(&inner) && !cancel_any_sent {
        cancel_any_sent = push_cancel_any(&mut inner);
      }
    }
    // The ring registrations always leave the kernel. Slot pages are different:
    // a request the kernel refused to cancel may still read through its inline
    // iovec table, and the ring descriptor stays open past this driver when a
    // wake handle cloned from it is still alive. Freeing those pages under the
    // kernel would be a use-after-free, so a table that still owns a slot is
    // leaked deliberately instead, like the Windows backend does; the
    // process-wide counter makes the sacrifice observable. An empty table holds
    // no kernel-visible memory, so an armed multishot receive alone no longer
    // leaks it.
    let live_cnt = inner.slab.live_slot_cnt();
    let mut leaked_waker_li = Vec::new();
    let leak_slab = if live_cnt > 0 {
      note_teardown_leak();
      // The parked wakers are owner-side state: they leave the leaked pages here
      // and are dropped outside the borrow, so the tasks they name are released
      // even though the pages survive for the kernel.
      inner.slab.take_waker_li(&mut leaked_waker_li);
      // The replacement table keeps the drop path free of a fresh allocation.
      let slab = take(&mut inner.slab);
      inner.slab = PagedSlab::with_min_keep_page(0);
      Some(slab)
    } else {
      None
    };
    // A token parked beside a leaked slot belongs to the same kernel-visible
    // memory, so it survives with the table instead of dropping here. A table
    // with no live slot is released normally even when an armed multishot
    // receive kept the teardown loop alive: it owns no deferred token. The
    // deadline timespec table is never leaked, because the kernel copies the
    // relative timespec while it accepts the submission, so no slot page here
    // is kernel-visible after the entry left the queue.
    let leak_raw = (live_cnt > 0).then(|| take(&mut inner.deferred_raw_li));
    drop(inner);
    if let Some(slab) = leak_slab {
      forget(slab);
    }
    if let Some(raw_li) = leak_raw {
      forget(raw_li);
    }
    // Descriptor references, fixed-table indices and parked waiters queued by a
    // reclaim under the teardown borrow are settled now, while the descriptor
    // tables are still alive.
    #[cfg(feature = "net")]
    drain_pending_fd_release();
    #[cfg(any(feature = "net", feature = "fs"))]
    drain_pending_fixed_release();
    #[cfg(any(feature = "tcp", feature = "uds"))]
    drain_parked_waker_li();
    // The tasks these wakers belong to are being torn down with the loop, so
    // the handles are dropped rather than scheduled, and only after the cell
    // borrow is gone so a waker destructor cannot re-enter it.
    drop(waker_li);
    drop(leaked_waker_li);
    drop(release_raw_li);
    // A signal waiter is different: its waker was parked on a watch this
    // teardown released, so it is woken to observe that release instead of being
    // left parked forever. The borrow above ended, so a woken task may re-enter
    // the loop safely.
    #[cfg(feature = "signal")]
    for waker in sig_waker_li {
      waker.wake();
    }
  }
}

impl IoDriver for UringDriver {
  type Wake = UringWake;

  /// Completion backend: every capability the compiled feature set promises.
  ///
  /// [`IoDriver::cap`] downgrades the entries the kernel probe rejects, so this
  /// value is the upper bound the loop can ever advertise.
  const CAP: Cap = Cap::new(ReactorKind::IoUring)
    .with_direct_io(cfg!(feature = "fs"))
    .with_fixed_fd(cfg!(any(feature = "net", feature = "fs")))
    .with_fixed_buf(cfg!(feature = "fs"))
    .with_zc_send(cfg!(feature = "tcp"))
    .with_udp_gso(cfg!(feature = "udp"))
    .with_udp_gro(cfg!(feature = "udp"))
    .with_ktls(cfg!(all(feature = "tcp", feature = "ktls")))
    .with_send_file(cfg!(all(feature = "fs", feature = "tcp")))
    .with_uds_pass(cfg!(feature = "uds"))
    .with_shm(cfg!(feature = "shm"))
    .with_watch(cfg!(feature = "watch"))
    .with_mount_watch(cfg!(feature = "watch"))
    .with_proc_spawn(cfg!(feature = "proc"))
    .with_tty(cfg!(feature = "tty"))
    .with_sqpoll(true)
    .with_iopoll(cfg!(feature = "fs"))
    .with_napi(cfg!(feature = "net"))
    .with_signal(CAP_SIGNAL);

  /// Effective capabilities after the ring probe.
  ///
  /// An entry can be missing for four reasons: the kernel does not advertise
  /// the opcode through its operation table, it refused the corresponding setup
  /// flag, it rejected the NAPI registration, or the fixed-descriptor table was
  /// never registered. Each degrades only its own flag instead of leaving the
  /// caller to discover it later.
  fn cap(&self) -> Cap {
    let signal = CAP_SIGNAL;
    let direct_io = Self::CAP.direct_io;
    // The accepted setup flags and the live NAPI registration decide which
    // polled capabilities are in force; a rejected request reports `false`,
    // and the compile-time promise stays the upper bound.
    let sqpoll = Self::CAP.sqpoll && self.setup_flag & IORING_SETUP_SQPOLL != 0;
    let iopoll = Self::CAP.iopoll && self.setup_flag & IORING_SETUP_IOPOLL != 0;
    #[cfg(feature = "net")]
    let napi = Self::CAP.napi
      && self
        .inner
        .try_borrow()
        .is_ok_and(|inner| inner.napi_reg.is_some());
    #[cfg(not(feature = "net"))]
    let napi = false;

    // The fixed-descriptor fast path is only in force once the sparse table was
    // actually registered with the kernel; a zero capacity or a rejected
    // registration leaves every entry on the raw-descriptor form.
    #[cfg(any(feature = "net", feature = "fs"))]
    let fixed_fd = Self::CAP.fixed_fd
      && self
        .inner
        .try_borrow()
        .is_ok_and(|inner| inner.fixed_fd.is_active());
    #[cfg(not(any(feature = "net", feature = "fs")))]
    let fixed_fd = false;

    #[cfg(feature = "fs")]
    // Fixed buffers are usable only when the kernel implements both fixed
    // transfer opcodes the file layer submits.
    let fixed_buf =
      self.supports_op(op_code::OP_READ_FIXED) && self.supports_op(op_code::OP_WRITE_FIXED);
    #[cfg(not(feature = "fs"))]
    let fixed_buf = Self::CAP.fixed_buf;

    #[cfg(feature = "tcp")]
    let zc_send = self.supports_op(op_code::OP_SEND_ZC);
    #[cfg(not(feature = "tcp"))]
    let zc_send = Self::CAP.zc_send;

    #[cfg(all(feature = "fs", feature = "tcp"))]
    // The file-to-socket transfer runs through `IORING_OP_SPLICE`.
    let send_file = self.supports_op(op_code::OP_SPLICE);
    #[cfg(not(all(feature = "fs", feature = "tcp")))]
    let send_file = Self::CAP.send_file;

    Cap {
      signal,
      direct_io,
      fixed_fd,
      fixed_buf,
      zc_send,
      send_file,
      sqpoll,
      iopoll,
      napi,
      ..Self::CAP
    }
  }

  fn flush_submit(&self) -> IoResult<usize> {
    let mut waker_li;
    let mut release_raw_li;
    let res = {
      let mut inner = self.inner.borrow_mut();
      waker_li = take(&mut inner.waker_buf_li);
      release_raw_li = take(&mut inner.release_raw_buf_li);
      // A listener or managed pool that parked since the last turn leaves its
      // multishot entry staged; pumping before the flush lets one enter publish
      // it together with every cancel and every staged user entry.
      #[cfg(any(feature = "tcp", feature = "uds"))]
      inner.pump_multi_accept();
      #[cfg(feature = "tcp")]
      inner.pump_multi_recv();
      #[cfg(all(feature = "udp", feature = "tcp"))]
      inner.pump_multi_recvmsg(&mut waker_li);
      // This queues every pending cancel and removal and submits them together
      // with the staged user entries, so nothing survives this call in
      // userspace.
      queue_timeout_remove_li(&mut inner);
      let submitted = flush_cancel_li(&mut inner);
      inner.drain_release_fd_li();
      reap(&mut inner, &mut waker_li, &mut release_raw_li);
      #[cfg(feature = "signal")]
      drain_signal(&mut inner, &mut waker_li);
      submitted
    };
    self.settle_turn(waker_li, release_raw_li);
    #[cfg(feature = "fs")]
    let aux_cnt = self.drain_aux();
    #[cfg(not(feature = "fs"))]
    let aux_cnt = 0usize;
    res.map(|n| n + aux_cnt)
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    #[cfg(feature = "fs")]
    let aux_before = self.drain_aux();
    #[cfg(not(feature = "fs"))]
    let aux_before = 0usize;
    let wait_timeout = if aux_before != 0 {
      Some(Duration::ZERO)
    } else {
      timeout
    };
    let mut waker_li;
    let mut release_raw_li;
    let res = {
      let mut inner = self.inner.borrow_mut();
      waker_li = take(&mut inner.waker_buf_li);
      release_raw_li = take(&mut inner.release_raw_buf_li);
      let out = submit_wait_inner(&mut inner, wait_timeout, &mut waker_li, &mut release_raw_li);
      inner.drain_release_fd_li();
      out
    };
    self.settle_turn(waker_li, release_raw_li);
    #[cfg(feature = "fs")]
    let aux_after = self.drain_aux();
    #[cfg(not(feature = "fs"))]
    let aux_after = 0usize;
    res.map(|n| n + aux_before + aux_after)
  }

  fn reclaim_idle(&self) {
    let now_ns = mono_now_ns();
    #[cfg(not(feature = "net"))]
    {
      let mut inner = self.inner.borrow_mut();
      inner.slab.reclaim_idle(now_ns);
      shrink_scratch(&mut inner);
    }
    #[cfg(feature = "net")]
    {
      // Dead hooks are pruned while the cell is borrowed, but every callback
      // runs after the borrow ends so a hook may re-enter the driver.
      let hook_li = {
        let mut inner = self.inner.borrow_mut();
        inner.slab.reclaim_idle(now_ns);
        shrink_scratch(&mut inner);
        let hook_li = inner.reclaim_li.upgrade_all();
        inner.reclaim_li.reclaim_idle(SCRATCH_KEEP);
        hook_li
      };
      for hook in &hook_li {
        hook.on_reclaim(now_ns);
      }
    }
  }

  fn has_dirty_reclaim(&self) -> bool {
    let inner = self.inner.borrow();
    // A page is only reclaimable above the keep floor the live slots and the
    // configured minimum imply; an idle table whose pages are all kept reports
    // clean, so a loop without timers may sleep unbounded.
    let slab_dirty = inner.slab.has_reclaimable();
    #[cfg(feature = "net")]
    let hook_dirty = inner.reclaim_li.has_reclaim();
    #[cfg(not(feature = "net"))]
    let hook_dirty = false;
    #[cfg(any(feature = "fs", feature = "tcp"))]
    let scratch_dirty = inner.scratch.borrow().is_dirty();
    #[cfg(not(any(feature = "fs", feature = "tcp")))]
    let scratch_dirty = false;
    #[cfg(feature = "fs")]
    let aux_dirty = inner.aux_live_li.capacity() > SCRATCH_KEEP;
    #[cfg(not(feature = "fs"))]
    let aux_dirty = false;
    // The deferral table grows to the highest slot index ever used; once no
    // token waits in it, the idle pass can release the allocation.
    let deferred_dirty =
      inner.deferred_raw_li.capacity() > SCRATCH_KEEP && inner.deferred_live_cnt == 0;
    slab_dirty
      || hook_dirty
      || scratch_dirty
      || aux_dirty
      || deferred_dirty
      || inner.waker_buf_li.capacity() > SCRATCH_KEEP
      || inner.release_raw_buf_li.capacity() > SCRATCH_KEEP
  }

  fn local_wake(&self) -> Self::Wake {
    self.inner.borrow().wake.clone()
  }
}
