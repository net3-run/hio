#![cfg(all(target_os = "linux", feature = "udp"))]

//! Linux `io_uring` UDP primitives.
//!
//! Two paths serve the same socket handles. The asynchronous path submits one
//! `IORING_OP_RECVMSG` or `IORING_OP_SENDMSG` entry and parks the task until the
//! kernel finishes, which keeps every buffer alive through its owner token. The
//! non-blocking path issues one `recvfrom`, `sendto`, `recvmmsg`, `sendmmsg` or
//! `sendmsg` call and returns at once, so a reactor can drain a burst without
//! paying a wake-up per datagram.
//!
//! Both paths share the ancillary decoding: receive-side coalescing reports the
//! segment size through `SOL_UDP`/`UDP_GRO`, and the traffic-class byte arrives
//! through `IP_TOS` or `IPV6_TCLASS`. Sends coalesce through
//! `SOL_UDP`/`UDP_SEGMENT`, and a socket whose kernel rejects that offload latches
//! it off for good so later sends fall back to one datagram per segment.
//!
//! A managed receive adds a third shape on top of the asynchronous one: the
//! socket keeps one multishot `recvmsg` entry armed, the kernel selects blocks
//! from the managed pool's provided buffer ring, and every completion is parsed
//! into a pooled payload with its source address and ancillary metadata. A
//! kernel that rejects the form retires it for the whole loop, and every managed
//! receive then runs the single-shot `recvmsg` entry instead. That managed
//! shape lives in a focused submodule beside this file.

#[cfg(all(feature = "udp", feature = "tcp"))]
use std::{
  cell::Cell,
  collections::VecDeque,
  pin::Pin,
  ptr::copy_nonoverlapping,
  rc::Rc,
  sync::atomic::Ordering,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{
  cell::RefCell,
  future::Future,
  io,
  mem::{MaybeUninit, align_of, size_of, take, zeroed},
  net::{Ipv4Addr, SocketAddr, SocketAddrV4},
  os::fd::{AsRawFd, RawFd},
  ptr::{from_mut, null_mut},
  slice::from_raw_parts_mut,
};

use hio_posix::{
  net::{SockAddrBuf, is_dont_frag, set_sock_opt_int, set_sock_ttl, sock_name},
  net_ext::{
    BATCH_MAX, CTRL_BYTE_CNT, CTRL_WORD_CNT, GSO_PROBE_SEG, UDP_GRO, UDP_SEGMENT, decode_cmsg,
    is_gso_err, put_seg_cmsg, same_sock_addr, sock_peer,
  },
};
#[cfg(all(feature = "udp", feature = "tcp"))]
use hio_slab::{GenSlab, ReadyKey, Slab};
use hio_slab::{RawGuard, SlotKey};
use hio_trait::{
  BufResult, Domain, ErrorKind, IoBuf, IoBufMut, IoError, IoResult, IoSliceMutRaw, IoSliceRaw,
  NetDriver, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta,
  net_ext::{GSO_MAX_PAYLOAD_V4, GSO_MAX_PAYLOAD_V6, max_gso_payload},
  text::{TXT_BATCH_CAP, TXT_SEG_ZERO},
};
#[cfg(all(feature = "udp", feature = "tcp"))]
use libc::{EINVAL, ENOBUFS, EOPNOTSUPP};
use libc::{c_int, c_uint};

#[cfg(all(feature = "udp", feature = "tcp"))]
use crate::{
  bufring::PbufRing,
  cancel::closed_err,
  recvm::{UDATA_RECVMSG_BASE, decode_cqe},
  uring::{
    DriverInner, MULTI_READY_MAX,
    abi::{Cqe, IoUringRecvmsgOut},
  },
  waiter::{MultiWaker, defer_parked_recvmsg_drop, release_parked},
};
use crate::{
  cancel::{BoxRawGuard, BufRawGuard, CTX_BYTE_CNT, MAX_RW_LEN, OpFuture, UringOp, res_len},
  net::{GSO_OFF, GSO_OK, SharedFd, UringBufPool, UringManagedBuf, UringSock},
  uring::{
    UringDriver,
    abi::{
      Sqe,
      op_code::{OP_RECVMSG, OP_SENDMSG},
    },
  },
};

#[cfg(feature = "tcp")]
pub(crate) mod recvmsg;
#[cfg(feature = "tcp")]
use self::recvmsg::udp_recvmsg_managed;

/// Largest number of segments one coalesced send may carry.
///
/// Linux caps one `sendmsg` at `UDP_MAX_SEGMENTS` (64) segments, so this bounds
/// a send window rather than the payload size of one segment.
const GSO_MAX_SEG_CNT: usize = 64;

/// Message returned when a batched send names no destination for its packets.
const TXT_BATCH_ADDR: &str =
  "a batched send needs one destination per packet or one broadcast address";

/// Invariant message of a live message-slot guard.
const TXT_SLOT_GUARD: &str = "a live guard owns its message slot";

const _: () = assert!(align_of::<[u64; CTRL_WORD_CNT]>() >= align_of::<libc::cmsghdr>());

/// Validates a coalesced send against the one-syscall batch cap.
///
/// A wider segment table would be silently truncated and the caller would never
/// learn that its tail stayed behind, so the shape is rejected with the same
/// `InvalidInput` kind a scatter/gather table over the `IOV_MAX` reports.
fn check_gso_cap(seg_cnt: usize) -> IoResult<()> {
  if seg_cnt > BATCH_MAX {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_BATCH_CAP,
    )));
  }
  Ok(())
}

/// Borrows the initialized prefix of an uninitialized stack buffer.
///
/// # Safety
///
/// The first `len` slots of `buf` must have been written.
unsafe fn init_prefix<T>(buf: &mut [MaybeUninit<T>], len: usize) -> &mut [T] {
  // SAFETY: forwarded from this function's contract; only initialized slots are
  // exposed through the returned slice.
  unsafe { from_raw_parts_mut(buf.as_mut_ptr().cast::<T>(), len) }
}

/// Metadata of a batch slot the kernel did not fill.
const META_ZERO: UdpPktMeta = UdpPktMeta {
  addr: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)),
  len: 0,
  gso_seg: 0,
  ecn: 0,
  truncated: false,
};

/// Converts `MSG_*` flags to the type `sendmmsg` and `recvmmsg` expect.
///
/// glibc declares the flag argument as `c_int` while musl declares it as
/// `c_uint`, so the conversion is selected at compile time and disappears.
#[cfg(target_env = "musl")]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_uint {
  flag as c_uint
}

#[cfg(not(target_env = "musl"))]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_int {
  flag
}

/// Sums the payload lengths of the first `cnt` segments of a coalesced send.
fn batch_byte_cnt(seg_li: &[&[u8]], cnt: usize) -> usize {
  seg_li.iter().take(cnt).map(|seg| seg.len()).sum()
}

/// Owning guard that restores a decomposed send batch when it is orphaned.
/// Restore callback of one un-restored send batch token.
type BatchRestore<B> = fn(<B as UdpBatch>::Raw);

struct BatchRawGuard<B: UdpBatch>(RawGuard<<B as UdpBatch>::Raw, BatchRestore<B>>);

impl<B: UdpBatch> BatchRawGuard<B> {
  /// Wraps one un-restored token produced by `UdpBatch::into_raw_batch`.
  #[inline]
  fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_batch_raw::<B>))
  }

  /// Rebuilds the batch without running the drop guard.
  ///
  /// # Safety
  ///
  /// The inner token must come from one `into_raw_batch` call that has not been
  /// restored yet.
  #[inline]
  unsafe fn into_batch(self) -> B {
    // SAFETY: forwarded from this method's contract.
    unsafe { B::from_raw_batch(self.0.disarm()) }
  }
}

/// Rebuilds and drops one un-restored send batch token.
fn drop_batch_raw<B: UdpBatch>(raw: B::Raw) {
  // SAFETY: the guard restores a token from one un-restored split call.
  drop(unsafe { B::from_raw_batch(raw) });
}

/// Owning guard that restores a decomposed receive batch when it is orphaned.
/// Restore callback of one un-restored receive batch token.
type BatchMutRestore<B> = fn(<B as UdpBatchMut>::Raw);

struct BatchMutRawGuard<B: UdpBatchMut>(RawGuard<<B as UdpBatchMut>::Raw, BatchMutRestore<B>>);

impl<B: UdpBatchMut> BatchMutRawGuard<B> {
  /// Wraps one un-restored token produced by `UdpBatchMut::into_raw_mut_batch`.
  #[inline]
  fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_batch_mut_raw::<B>))
  }

  /// Rebuilds the batch without running the drop guard.
  ///
  /// # Safety
  ///
  /// The inner token must come from one `into_raw_mut_batch` call that has not
  /// been restored yet.
  #[inline]
  unsafe fn into_batch(self) -> B {
    // SAFETY: forwarded from this method's contract.
    unsafe { B::from_raw_mut_batch(self.0.disarm()) }
  }
}

/// Rebuilds and drops one un-restored receive batch token.
fn drop_batch_mut_raw<B: UdpBatchMut>(raw: B::Raw) {
  // SAFETY: the guard restores a token from one un-restored split call.
  drop(unsafe { B::from_raw_mut_batch(raw) });
}

/// Kernel-visible metadata of one in-flight datagram message.
///
/// The kernel keeps pointers into this value until its completion lands, so a
/// pooled slot hands out an address that never moves and is reused afterwards
/// instead of allocating one box per datagram.
struct MsgSlot {
  /// Header the kernel reads and updates.
  msg: libc::msghdr,
  /// Source address of a receive or destination address of a send.
  addr: SockAddrBuf,
  /// Ancillary data of a coalesced send or a coalesced receive.
  ctrl: [u64; CTRL_WORD_CNT],
  /// Single entry the header points at.
  iov: libc::iovec,
}

impl MsgSlot {
  /// Empty slot whose fields every submission overwrites.
  fn new() -> Self {
    Self {
      // SAFETY: `msghdr` and `iovec` are plain C structures that are valid when
      // zeroed, and every field the kernel reads is assigned by the submission.
      msg: unsafe { zeroed() },
      addr: SockAddrBuf::empty(),
      ctrl: [0; CTRL_WORD_CNT],
      // SAFETY: forwarded from the note above.
      iov: unsafe { zeroed() },
    }
  }

  /// Clears the kernel-visible state a finished datagram may leave behind.
  ///
  /// Only the header pointer and length fields plus the offered address length
  /// are rewritten; the payload, address storage and control words are either
  /// overwritten by the next submission or bounded by the fields cleared here,
  /// so returning a slot costs a handful of stores instead of zeroing the whole
  /// value.
  #[inline]
  fn reset(&mut self) {
    self.msg.msg_name = null_mut();
    self.msg.msg_namelen = 0;
    self.msg.msg_iov = null_mut();
    self.msg.msg_iovlen = 0;
    self.msg.msg_control = null_mut();
    self.msg.msg_controllen = 0;
    self.msg.msg_flags = 0;
    self.iov.iov_base = null_mut();
    self.iov.iov_len = 0;
    // A receive offers the whole storage again; keeping the short length the
    // kernel reported for a previous datagram would truncate a later address.
    self.addr.set_len(size_of::<libc::sockaddr_storage>() as _);
  }
}

/// Idle message slots one core keeps for its next datagrams.
const MSG_SLOT_KEEP: usize = 16;

/// Slots allocated together on a core's first datagram.
const MSG_SLOT_SEED: usize = 4;

thread_local! {
  /// Idle message slots of this core, reused by every datagram operation.
  static MSG_SLOT_LI: RefCell<Vec<BoxRawGuard<MsgSlot>>> = RefCell::new(
    (0..MSG_SLOT_SEED)
      .map(|_| BoxRawGuard::new(MsgSlot::new()))
      .collect(),
  );
}

/// Owns one pooled message slot and returns it to this core afterwards.
///
/// The slot is held through a raw pointer, so moving this guard into an
/// operation token never retags the allocation the kernel still writes into.
struct MsgSlotGuard(Option<BoxRawGuard<MsgSlot>>);

impl MsgSlotGuard {
  /// Takes an idle slot, allocating one only when every slot is in flight.
  fn new() -> Self {
    let slot = MSG_SLOT_LI
      .try_with(|li| li.borrow_mut().pop())
      .ok()
      .flatten()
      .unwrap_or_else(|| BoxRawGuard::new(MsgSlot::new()));
    Self(Some(slot))
  }

  /// Writable address of the slot, which stays fixed while the guard lives.
  #[inline]
  fn as_mut_ptr(&mut self) -> *mut MsgSlot {
    let Some(slot) = self.0.as_ref() else {
      unreachable!("{}", TXT_SLOT_GUARD);
    };
    slot.as_mut_ptr()
  }

  /// Read-only address of the slot, which stays fixed while the guard lives.
  #[inline]
  fn as_ptr(&self) -> *const MsgSlot {
    let Some(slot) = self.0.as_ref() else {
      unreachable!("{}", TXT_SLOT_GUARD);
    };
    slot.as_ptr()
  }
}

impl Drop for MsgSlotGuard {
  fn drop(&mut self) {
    let Some(slot) = self.0.take() else {
      return;
    };
    // Clear the header pointers and the offered address length so no address of
    // the finished request survives into the next one. Writing through the raw
    // pointer reuses the slot in place, so no reference to it is created and the
    // payload buffers are not rewritten.
    // SAFETY: this guard is the only handle to the slot, and the completion that
    // last named it has landed, so the kernel no longer reads it.
    unsafe { (*slot.as_mut_ptr()).reset() };
    // A core in teardown may already have released its thread-local state; the
    // slot then drops with the closure instead of returning to the pool.
    let _ = MSG_SLOT_LI.try_with(|li| {
      let mut idle_li = li.borrow_mut();
      if idle_li.len() < MSG_SLOT_KEEP {
        idle_li.push(slot);
      }
    });
  }
}

/// Idle batch table pairs one core keeps for its next batched transfers.
const BATCH_TABLE_KEEP: usize = 2;

/// Owns the pooled table of one batched receive and returns it afterwards.
///
/// The slice table carries raw payload pointers and the meta table the
/// per-datagram results, so both are cleared before they return to the core's
/// pool and no stale pointer survives into the next request. Steady-state
/// batches therefore allocate nothing, exactly like the pooled message slots.
struct BatchRecvTable {
  /// Payload slots the decomposition fills.
  slice_li: Vec<IoSliceMutRaw>,
  /// Per-datagram metadata the receive fills.
  meta_li: Vec<UdpPktMeta>,
}

impl BatchRecvTable {
  /// Takes an idle pair and stages `want` empty slots in each table.
  fn new(want: usize) -> Self {
    let pooled = BATCH_RECV_TABLE_LI
      .try_with(|li| li.borrow_mut().pop())
      .ok()
      .flatten();
    let mut this = match pooled {
      Some((slice_li, meta_li)) => Self { slice_li, meta_li },
      None => Self {
        slice_li: Vec::with_capacity(BATCH_MAX),
        meta_li: Vec::with_capacity(BATCH_MAX),
      },
    };
    this.slice_li.clear();
    this.slice_li.resize_with(want, || IoSliceMutRaw::EMPTY);
    this.meta_li.clear();
    this.meta_li.resize_with(want, || META_ZERO);
    this
  }
}

impl Drop for BatchRecvTable {
  fn drop(&mut self) {
    let mut slice_li = take(&mut self.slice_li);
    let mut meta_li = take(&mut self.meta_li);
    // Stale raw pointers never survive into a later request.
    slice_li.clear();
    meta_li.clear();
    // A core in teardown may already have released its thread-local state; the
    // table then drop with this guard instead of returning to the pool.
    let _ = BATCH_RECV_TABLE_LI.try_with(|li| {
      let mut idle_li = li.borrow_mut();
      if idle_li.len() < BATCH_TABLE_KEEP {
        idle_li.push((slice_li, meta_li));
      }
    });
  }
}

/// Owns the pooled table of one batched send and returns it afterwards.
struct BatchSendTable {
  /// Payload slots the decomposition fills.
  slice_li: Vec<IoSliceRaw>,
  /// Destination address of every datagram.
  addr_li: Vec<SocketAddr>,
}

impl BatchSendTable {
  /// Takes an idle pair and stages `want` empty slots in each table.
  fn new(want: usize) -> Self {
    let pooled = BATCH_SEND_TABLE_LI
      .try_with(|li| li.borrow_mut().pop())
      .ok()
      .flatten();
    let mut this = match pooled {
      Some((slice_li, addr_li)) => Self { slice_li, addr_li },
      None => Self {
        slice_li: Vec::with_capacity(BATCH_MAX),
        addr_li: Vec::with_capacity(BATCH_MAX),
      },
    };
    this.slice_li.clear();
    this.slice_li.resize_with(want, || IoSliceRaw::EMPTY);
    this.addr_li.clear();
    this.addr_li.resize_with(want, || META_ZERO.addr);
    this
  }
}

impl Drop for BatchSendTable {
  fn drop(&mut self) {
    let mut slice_li = take(&mut self.slice_li);
    let mut addr_li = take(&mut self.addr_li);
    // Stale payload pointers never survive into a later request.
    slice_li.clear();
    addr_li.clear();
    let _ = BATCH_SEND_TABLE_LI.try_with(|li| {
      let mut idle_li = li.borrow_mut();
      if idle_li.len() < BATCH_TABLE_KEEP {
        idle_li.push((slice_li, addr_li));
      }
    });
  }
}

/// Idle receive-side batch slice and packet-metadata table.
type RecvBatchTable = (Vec<IoSliceMutRaw>, Vec<UdpPktMeta>);
/// Idle send-side batch slice and peer-address table.
type SendBatchTable = (Vec<IoSliceRaw>, Vec<SocketAddr>);

thread_local! {
  /// Idle receive-side batch table of this core, reused by every batch.
  static BATCH_RECV_TABLE_LI: RefCell<Vec<RecvBatchTable>> =
    const { RefCell::new(Vec::new()) };
  /// Idle send-side batch table of this core, reused by every batch.
  static BATCH_SEND_TABLE_LI: RefCell<Vec<SendBatchTable>> =
    const { RefCell::new(Vec::new()) };
}

/// Completed slot raw state for pooled-slot `recvmsg` operations.
type RecvSlotRaw<B> = (MsgSlotGuard, B, SharedFd);

/// Submits one pooled-slot `recvmsg` operation, optionally arming control data.
fn prep_recv_slot<B, F>(
  target: (SharedFd, Option<u32>),
  dst: (*mut u8, usize),
  with_ctrl: bool,
  key: SlotKey,
  wrap: F,
) -> (Sqe, RecvSlotRaw<B>)
where
  F: FnOnce() -> B,
{
  let (fd, fixed_idx) = target;
  let (ptr, cap) = dst;
  let mut slot = MsgSlotGuard::new();
  let base = slot.as_mut_ptr();
  // SAFETY: `base` addresses the pooled slot, whose allocation never moves
  // while the guard is alive, so every pointer stored in the header stays
  // valid until the completion. The slot and the payload buffer are disjoint.
  unsafe {
    (*base).iov.iov_base = ptr.cast();
    (*base).iov.iov_len = cap.min(MAX_RW_LEN);
    let msg = &raw mut (*base).msg;
    (*msg).msg_name = (*base).addr.as_mut_ptr().cast();
    (*msg).msg_namelen = *(*base).addr.len_mut();
    (*msg).msg_iov = &raw mut (*base).iov;
    (*msg).msg_iovlen = 1 as _;
    if with_ctrl {
      (*msg).msg_control = (&raw mut (*base).ctrl).cast();
      (*msg).msg_controllen = CTRL_BYTE_CNT as _;
    } else {
      (*msg).msg_control = null_mut();
      (*msg).msg_controllen = 0;
    }
  }
  // SAFETY: `base` still addresses the live pooled slot.
  let msg_ptr = unsafe { &raw mut (*base).msg };
  // `MSG_TRUNC` makes the completion report the whole datagram length even when
  // the buffer is smaller, which is the only truncation signal io_uring exposes
  // for a single-shot `recvmsg`.
  let sqe = Sqe::prep_recvmsg(fd.as_raw_fd(), msg_ptr, libc::MSG_TRUNC, key.encode())
    .with_maybe_fixed(fixed_idx);
  (sqe, (slot, wrap(), fd))
}

/// Decodes one completed `recvmsg` slot and returns the slot back to the pool.
///
/// # Safety
///
/// `slot` must come from an unmatched `prep_recv_slot` completion and `res`
/// must be the kernel result of that operation.
unsafe fn finish_recv_slot(
  mut slot: MsgSlotGuard,
  fd: SharedFd,
  res: i32,
  with_ctrl: bool,
) -> IoResult<UdpPktMeta> {
  // The completion proves the kernel finished with the descriptor.
  drop(fd);
  let base = slot.as_mut_ptr();
  let out = match res_len(res) {
    // A zero-length result is a valid empty datagram, so the address is still
    // decoded instead of being treated as end of stream.
    Ok(len) => {
      // SAFETY: the completion proves the kernel finished filling the address,
      // header and optional control buffer before releasing the slot.
      unsafe {
        (*base).addr.set_len((*base).msg.msg_namelen);
        let addr = (*base).addr.to_addr()?;
        let (gso_seg, ecn) = if with_ctrl {
          decode_cmsg(&(*base).msg)
        } else {
          (0, 0)
        };
        // The reported length is the whole datagram, so anything above the
        // offered buffer means the kernel trimmed it there.
        let cap = (*base).iov.iov_len;
        Ok(UdpPktMeta {
          addr,
          len: len.min(cap),
          gso_seg,
          ecn,
          truncated: len > cap,
        })
      }
    }
    Err(err) => Err(err),
  };
  drop(slot);
  out
}

/// Receive of one datagram together with its source address.
struct RecvMsgOp<B: IoBufMut> {
  /// Datagram descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Destination buffer.
  buf: B,
}

impl<B: IoBufMut> UringOp for RecvMsgOp<B> {
  type Raw = (MsgSlotGuard, BufRawGuard<B>, SharedFd);
  type Output = BufResult<(usize, SocketAddr), B>;

  #[inline]
  fn kind(&self) -> u8 {
    OP_RECVMSG
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self { fd, fixed_idx, buf } = self;
    let (raw, ptr, cap) = buf.into_raw_mut();
    prep_recv_slot((fd, fixed_idx), (ptr, cap), false, key, || {
      // SAFETY: `raw` is the token of the matching split call and is un-restored.
      unsafe { BufRawGuard::new(raw) }
    })
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (slot, buf_guard, fd) = raw;
    // SAFETY: `buf_guard` owns the token from one un-restored `into_raw_mut`
    // call on this buffer, and this is its only restore.
    let mut buf = unsafe { buf_guard.into_buf() };
    // SAFETY: `slot` completed on `fd` with `res`.
    let out = unsafe { finish_recv_slot(slot, fd, res, false) };
    let out = match out {
      Ok(meta) => {
        // SAFETY: the kernel initialized `meta.len` bytes within `buf` capacity.
        unsafe { buf.set_len(meta.len) };
        Ok((meta.len, meta.addr))
      }
      Err(err) => Err(err),
    };
    (out, buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Receive of one datagram together with its source address and ancillary metadata.
struct RecvMsgMetaOp<B: IoBufMut> {
  /// Datagram descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Destination buffer.
  buf: B,
}

impl<B: IoBufMut> UringOp for RecvMsgMetaOp<B> {
  type Raw = (MsgSlotGuard, BufRawGuard<B>, SharedFd);
  type Output = BufResult<UdpPktMeta, B>;

  #[inline]
  fn kind(&self) -> u8 {
    OP_RECVMSG
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self { fd, fixed_idx, buf } = self;
    let (raw, ptr, cap) = buf.into_raw_mut();
    prep_recv_slot((fd, fixed_idx), (ptr, cap), true, key, || {
      // SAFETY: `raw` is the token of the matching split call and is un-restored.
      unsafe { BufRawGuard::new(raw) }
    })
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (slot, buf_guard, fd) = raw;
    // SAFETY: `buf_guard` owns the token from one un-restored `into_raw_mut`
    // call on this buffer, and this is its only restore.
    let mut buf = unsafe { buf_guard.into_buf() };
    // SAFETY: `slot` completed on `fd` with `res`.
    let out = unsafe { finish_recv_slot(slot, fd, res, true) };
    if let Ok(meta) = &out {
      // SAFETY: the kernel initialized `meta.len` bytes within `buf` capacity.
      unsafe { buf.set_len(meta.len) };
    }
    (out, buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Send of one datagram, or of one coalesced window of datagrams.
///
/// `off` and `len` select a window of the owned buffer, so the coalescing loop
/// reuses one allocation without copying its payload.
struct SendMsgOp<B: IoBuf> {
  /// Datagram descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Source buffer.
  buf: B,
  /// Destination address, or `None` on a socket already fixed to its peer.
  addr: Option<SocketAddr>,
  /// Offset of the window inside the buffer.
  off: usize,
  /// Length of the window.
  len: usize,
  /// Segment size of the window, or `None` when it travels as one datagram.
  seg: Option<u16>,
}

impl<B: IoBuf> UringOp for SendMsgOp<B> {
  type Raw = (MsgSlotGuard, BufRawGuard<B>, SharedFd);
  type Output = BufResult<usize, B>;

  #[inline]
  fn kind(&self) -> u8 {
    OP_SENDMSG
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      buf,
      addr,
      off,
      len,
      seg,
    } = self;
    let (raw, ptr, _cap) = buf.into_raw();
    // SAFETY: `off + len` never exceeds the initialized prefix, which the
    // single-datagram clamp and the coalescing windows both guarantee.
    let data = unsafe { ptr.add(off) };
    let mut slot = MsgSlotGuard::new();
    let base = slot.as_mut_ptr();
    // SAFETY: `base` addresses the pooled slot, whose allocation never moves
    // while the guard is alive, so every pointer stored in the header stays
    // valid until the completion. The slot and the payload buffer are disjoint.
    unsafe {
      // A connected socket omits the destination: the kernel already knows the
      // peer, and an explicit address would be rejected by some stacks.
      let (name, name_len) = match addr {
        Some(addr) => {
          (*base).addr = SockAddrBuf::from_addr(addr);
          (
            (*base).addr.as_ptr().cast_mut().cast(),
            (*base).addr.addr_len(),
          )
        }
        None => (null_mut(), 0),
      };
      (*base).iov.iov_base = data.cast_mut().cast();
      (*base).iov.iov_len = len;
      let msg = &raw mut (*base).msg;
      (*msg).msg_name = name;
      (*msg).msg_namelen = name_len;
    }
    let control = match seg {
      Some(seg_size) => {
        // SAFETY: `base` addresses the pooled slot and no other reference to
        // its control buffer exists yet.
        let ctrl = unsafe { &mut (*base).ctrl };
        put_seg_cmsg(ctrl, seg_size)
      }
      None => 0,
    };
    // SAFETY: `base` addresses the pooled slot, whose allocation never moves
    // while the guard is alive, so every pointer stored in the header stays
    // valid until the completion.
    unsafe {
      let msg = &raw mut (*base).msg;
      (*msg).msg_iov = &raw mut (*base).iov;
      (*msg).msg_iovlen = 1 as _;
      if control > 0 {
        (*msg).msg_control = (&raw mut (*base).ctrl).cast();
        (*msg).msg_controllen = control as _;
      } else {
        (*msg).msg_control = null_mut();
        (*msg).msg_controllen = 0;
      }
    }
    // SAFETY: the pointer still addresses the live pooled slot.
    let msg_ptr = unsafe { &raw const (*slot.as_ptr()).msg };
    // `MSG_NOSIGNAL` keeps a closed peer from raising `SIGPIPE` in the loop.
    let sqe = Sqe::prep_sendmsg(fd.as_raw_fd(), msg_ptr, libc::MSG_NOSIGNAL, key.encode())
      .with_maybe_fixed(fixed_idx);
    // SAFETY: `raw` is the token of the matching split call and is un-restored.
    (sqe, (slot, unsafe { BufRawGuard::new(raw) }, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (slot, buf_guard, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // The completion proves the kernel no longer reads the header or payload.
    drop(slot);
    // SAFETY: `buf_guard` owns the token from one un-restored `into_raw` call on
    // this buffer, and this is its only restore.
    let buf = unsafe { buf_guard.into_buf() };
    (res_len(res), buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Receive of the first datagram of a batch, cancel-safe through its guard.
struct RecvBatchFirstOp<B: UdpBatchMut> {
  /// Datagram descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Owner token of every slot in the batch.
  guard: BatchMutRawGuard<B>,
  /// Writable address of the first slot.
  ptr: *mut u8,
  /// Writable capacity of the first slot.
  len: usize,
}

impl<B: UdpBatchMut> UringOp for RecvBatchFirstOp<B> {
  type Raw = (BatchMutRawGuard<B>, MsgSlotGuard, SharedFd);
  type Output = (IoResult<(usize, UdpPktMeta)>, BatchMutRawGuard<B>);

  #[inline]
  fn kind(&self) -> u8 {
    OP_RECVMSG
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      guard,
      ptr,
      len,
    } = self;
    let (sqe, (slot, guard, fd)) = prep_recv_slot((fd, fixed_idx), (ptr, len), true, key, || guard);
    (sqe, (guard, slot, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, slot, fd) = raw;
    // SAFETY: `slot` completed on `fd` with `res`.
    let out = unsafe { finish_recv_slot(slot, fd, res, true) }.map(|meta| (meta.len, meta));
    (out, guard)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.guard)
  }
}

/// Send of the first datagram of a batch, cancel-safe through its guard.
struct SendBatchFirstOp<B: UdpBatch> {
  /// Datagram descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Owner token of every packet in the batch.
  guard: BatchRawGuard<B>,
  /// Payload of the first packet.
  pkt: IoSliceRaw,
  /// Destination of the first packet.
  addr: SocketAddr,
}

impl<B: UdpBatch> UringOp for SendBatchFirstOp<B> {
  type Raw = (BatchRawGuard<B>, MsgSlotGuard, SharedFd);
  type Output = (IoResult<usize>, BatchRawGuard<B>);

  #[inline]
  fn kind(&self) -> u8 {
    OP_SENDMSG
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      guard,
      pkt,
      addr,
    } = self;
    let mut slot = MsgSlotGuard::new();
    let base = slot.as_mut_ptr();
    // SAFETY: `base` addresses the pooled slot, whose allocation never moves,
    // so every pointer stored in the header stays valid until the completion.
    // The slot and the batch payloads are disjoint.
    unsafe {
      (*base).addr = SockAddrBuf::from_addr(addr);
      (*base).iov.iov_base = pkt.ptr.cast_mut().cast();
      (*base).iov.iov_len = pkt.len;
      let msg = &raw mut (*base).msg;
      (*msg).msg_name = (*base).addr.as_ptr().cast_mut().cast();
      (*msg).msg_namelen = (*base).addr.addr_len();
      (*msg).msg_iov = &raw mut (*base).iov;
      (*msg).msg_iovlen = 1 as _;
      (*msg).msg_control = null_mut();
      (*msg).msg_controllen = 0;
    }
    // SAFETY: the pointer still addresses the live pooled slot.
    let msg_ptr = unsafe { &raw const (*base).msg };
    let sqe = Sqe::prep_sendmsg(fd.as_raw_fd(), msg_ptr, libc::MSG_NOSIGNAL, key.encode())
      .with_maybe_fixed(fixed_idx);
    (sqe, (guard, slot, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, slot, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // The completion proves the kernel no longer reads the header or the
    // payload, so the slot can be released before the batch is rebuilt.
    drop(slot);
    (res_len(res), guard)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.guard)
  }
}

/// Fills one receive `mmsghdr` and its `iovec` entry from raw parts.
fn fill_recv_mmsg(
  hdr_slot: &mut MaybeUninit<libc::mmsghdr>,
  iov_slot: &mut MaybeUninit<libc::iovec>,
  slot: IoSliceMutRaw,
  name_slot: &mut MaybeUninit<libc::sockaddr_storage>,
  ctrl: *mut [u64; CTRL_WORD_CNT],
) {
  let iov_ptr = iov_slot.write(libc::iovec {
    iov_base: slot.ptr.cast(),
    iov_len: slot.len,
  });
  // SAFETY: `sockaddr_storage` is a plain C struct valid when zeroed.
  let name = name_slot.write(unsafe { zeroed() });
  // SAFETY: `mmsghdr` is a plain C struct valid when zeroed; every field the
  // kernel reads is assigned below.
  let mut hdr: libc::mmsghdr = unsafe { zeroed() };
  hdr.msg_hdr.msg_name = from_mut(name).cast();
  hdr.msg_hdr.msg_namelen = size_of::<libc::sockaddr_storage>() as _;
  hdr.msg_hdr.msg_iov = iov_ptr;
  hdr.msg_hdr.msg_iovlen = 1 as _;
  hdr.msg_hdr.msg_control = ctrl.cast();
  hdr.msg_hdr.msg_controllen = CTRL_BYTE_CNT as _;
  hdr_slot.write(hdr);
}

/// Fills one send `mmsghdr` and its `iovec` entry from raw parts.
fn fill_send_mmsg(
  hdr_slot: &mut MaybeUninit<libc::mmsghdr>,
  iov_slot: &mut MaybeUninit<libc::iovec>,
  pkt: IoSliceRaw,
  addr: &SockAddrBuf,
) {
  let iov_ptr = iov_slot.write(libc::iovec {
    iov_base: pkt.ptr.cast_mut().cast(),
    iov_len: pkt.len,
  });
  // SAFETY: `mmsghdr` is a plain C struct valid when zeroed; every field the
  // kernel reads is assigned below.
  let mut hdr: libc::mmsghdr = unsafe { zeroed() };
  hdr.msg_hdr.msg_name = addr.as_ptr().cast_mut().cast();
  hdr.msg_hdr.msg_namelen = addr.addr_len();
  hdr.msg_hdr.msg_iov = iov_ptr;
  hdr.msg_hdr.msg_iovlen = 1 as _;
  hdr_slot.write(hdr);
}

/// Receives up to [`BATCH_MAX`] datagrams with one `recvmmsg` call.
///
/// `None` is returned strictly when the kernel reports `WouldBlock`; every other
/// outcome, including a real error, comes back as `Some`.
fn recv_batch_raw(
  fd: RawFd,
  slice_li: &mut [IoSliceMutRaw],
  meta_li: &mut [UdpPktMeta],
) -> Option<IoResult<usize>> {
  let cnt = slice_li.len().min(meta_li.len()).min(BATCH_MAX);
  if cnt == 0 {
    return Some(Ok(0));
  }
  let mut hdr_li = [const { MaybeUninit::<libc::mmsghdr>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<libc::iovec>::uninit() }; BATCH_MAX];
  let mut name_li = [const { MaybeUninit::<libc::sockaddr_storage>::uninit() }; BATCH_MAX];
  let mut ctrl_li = [const { MaybeUninit::<[u64; CTRL_WORD_CNT]>::uninit() }; BATCH_MAX];
  for (((hdr, iov), (slot, name)), ctrl) in hdr_li
    .iter_mut()
    .zip(iov_li.iter_mut())
    .zip(slice_li.iter().copied().zip(name_li.iter_mut()))
    .zip(ctrl_li.iter_mut())
    .take(cnt)
  {
    fill_recv_mmsg(hdr, iov, slot, name, ctrl.as_mut_ptr());
  }
  let n = loop {
    // SAFETY: `hdr_li[..cnt]` is initialized and points at live `iov_li`,
    // `name_li` and `ctrl_li` entries in this frame.
    let n = unsafe {
      libc::recvmmsg(
        fd,
        hdr_li.as_mut_ptr().cast(),
        cnt as c_uint,
        mmsg_flag(libc::MSG_DONTWAIT),
        null_mut(),
      )
    };
    if n >= 0 {
      break n as usize;
    }
    let err = IoError::from(io::Error::last_os_error());
    match err.kind() {
      ErrorKind::Interrupted => continue,
      ErrorKind::WouldBlock => return None,
      _ => return Some(Err(err)),
    }
  };
  for ((meta, hdr), name) in meta_li
    .iter_mut()
    .zip(hdr_li.iter())
    .zip(name_li.iter())
    .take(n)
  {
    // SAFETY: `hdr` and `name` are inside the `0..cnt` prefix initialized before
    // `recvmmsg` and populated by the kernel.
    let hdr = unsafe { hdr.assume_init_ref() };
    // SAFETY: forwarded from the initialization guarantee above.
    let name = unsafe { name.assume_init_ref() };
    let addr = match SockAddrBuf::decode_storage(name, hdr.msg_hdr.msg_namelen) {
      Ok(addr) => addr,
      Err(err) => return Some(Err(err)),
    };
    let (gso_seg, ecn) = decode_cmsg(&hdr.msg_hdr);
    *meta = UdpPktMeta {
      addr,
      len: hdr.msg_len as usize,
      gso_seg,
      ecn,
      truncated: hdr.msg_hdr.msg_flags & libc::MSG_TRUNC != 0,
    };
  }
  Some(Ok(n))
}

/// Sends up to [`BATCH_MAX`] datagrams with one `sendmmsg` call.
///
/// A single destination address broadcasts every packet to it; otherwise the
/// addresses pair one to one with the packets. An empty queue reports zero,
/// while queued packets without any destination are rejected with
/// `InvalidInput` instead of silently disappearing. `None` is returned strictly
/// when the kernel reports `WouldBlock`.
fn send_batch_raw(
  fd: RawFd,
  pkt_li: &[IoSliceRaw],
  addr_li: &[SocketAddr],
) -> Option<IoResult<usize>> {
  if pkt_li.is_empty() {
    return Some(Ok(0));
  }
  if addr_li.is_empty() {
    return Some(Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_BATCH_ADDR,
    ))));
  }
  let broadcast = addr_li.len() == 1;
  let cnt = if broadcast {
    pkt_li.len().min(BATCH_MAX)
  } else {
    pkt_li.len().min(addr_li.len()).min(BATCH_MAX)
  };
  let mut hdr_li = [const { MaybeUninit::<libc::mmsghdr>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<libc::iovec>::uninit() }; BATCH_MAX];
  let mut sa_li = [const { MaybeUninit::<SockAddrBuf>::uninit() }; BATCH_MAX];
  if broadcast {
    // `cnt` is non-zero and `addr_li` holds the single destination.
    sa_li[0].write(SockAddrBuf::from_addr(addr_li[0]));
    // SAFETY: `sa_li[0]` was just initialized above.
    let sa = unsafe { sa_li[0].assume_init_ref() };
    for ((hdr, iov), pkt) in hdr_li
      .iter_mut()
      .zip(iov_li.iter_mut())
      .zip(pkt_li.iter().copied())
      .take(cnt)
    {
      fill_send_mmsg(hdr, iov, pkt, sa);
    }
  } else {
    for (((hdr, iov), (sa_slot, pkt)), addr) in hdr_li
      .iter_mut()
      .zip(iov_li.iter_mut())
      .zip(sa_li.iter_mut().zip(pkt_li.iter().copied()))
      .zip(addr_li.iter().copied())
      .take(cnt)
    {
      let sa = sa_slot.write(SockAddrBuf::from_addr(addr));
      fill_send_mmsg(hdr, iov, pkt, sa);
    }
  }
  loop {
    // SAFETY: `hdr_li[..cnt]` is initialized and points at live `iov_li` and
    // `sa_li` entries in this frame.
    let n = unsafe {
      libc::sendmmsg(
        fd,
        hdr_li.as_mut_ptr().cast(),
        cnt as c_uint,
        mmsg_flag(libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL),
      )
    };
    if n >= 0 {
      return Some(Ok(n as usize));
    }
    let err = IoError::from(io::Error::last_os_error());
    match err.kind() {
      ErrorKind::Interrupted => continue,
      ErrorKind::WouldBlock => return None,
      _ => return Some(Err(err)),
    }
  }
}

impl UringDriver {
  /// Sends `seg_li` as separate datagrams after segmentation offload failed.
  ///
  /// The kernel's accepted packet count is converted back to the payload byte
  /// count the caller of [`UdpDriver::try_send_gso`] expects.
  fn gso_fallback(
    &self,
    sock: &UringSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
  ) -> Option<IoResult<usize>> {
    match self.try_send_batch(sock, seg_li, &[addr]) {
      Some(Ok(cnt)) => Some(Ok(batch_byte_cnt(seg_li, cnt))),
      Some(Err(err)) => Some(Err(err)),
      None => None,
    }
  }
}

impl UdpDriver for UringDriver {
  fn udp_bind(&self, sock: &UringSock, addr: SocketAddr) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `fd` is a live socket descriptor this loop owns.
    let res = unsafe { libc::bind(fd, sa.as_ptr(), sa.addr_len()) };
    if res < 0 {
      Err(IoError::from(io::Error::last_os_error()))
    } else {
      Ok(())
    }
  }

  fn udp_connect(&self, sock: &UringSock, addr: SocketAddr) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `fd` is a live socket descriptor this loop owns.
    let res = unsafe { libc::connect(fd, sa.as_ptr(), sa.addr_len()) };
    if res < 0 {
      Err(IoError::from(io::Error::last_os_error()))
    } else {
      Ok(())
    }
  }

  fn udp_local_addr(&self, sock: &UringSock) -> IoResult<SocketAddr> {
    let (fd, _) = self.sock_target(sock)?;
    sock_name(fd, libc::getsockname)
  }

  fn set_gro(&self, sock: &UringSock, enabled: bool) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    match set_sock_opt_int(fd, libc::SOL_UDP, UDP_GRO, c_int::from(enabled)) {
      // A kernel without coalescing keeps its current behaviour, which is what
      // the contract promises to a caller that always asks.
      Err(err)
        if matches!(
          err.raw_os_error(),
          Some(libc::ENOPROTOOPT | libc::EOPNOTSUPP)
        ) =>
      {
        Ok(())
      }
      other => other,
    }
  }

  fn gso_max_seg(&self, sock: &UringSock) -> u16 {
    let Ok((fd, _)) = self.sock_target(sock) else {
      return 1;
    };
    match sock.gso_state() {
      GSO_OFF => return 1,
      GSO_OK => {}
      _ => {
        // Toggling the option is the probe: the socket layer accepts it exactly
        // when it implements segmentation offload.
        if set_sock_opt_int(fd, libc::SOL_UDP, UDP_SEGMENT, GSO_PROBE_SEG).is_err()
          || set_sock_opt_int(fd, libc::SOL_UDP, UDP_SEGMENT, 0).is_err()
        {
          sock.disable_gso();
          return 1;
        }
        sock.enable_gso();
      }
    }
    // The contract reports the payload bytes of one segment, not a segment
    // count, so an IPv4 socket advertises its whole per-packet payload budget.
    match sock.domain() {
      Domain::V4 => GSO_MAX_PAYLOAD_V4,
      Domain::V6 => GSO_MAX_PAYLOAD_V6,
    }
  }

  fn set_tos_ecn(&self, sock: &UringSock, tos: u8) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    match sock.domain() {
      Domain::V4 => set_sock_opt_int(fd, libc::IPPROTO_IP, libc::IP_TOS, c_int::from(tos)),
      Domain::V6 => {
        set_sock_opt_int(fd, libc::IPPROTO_IPV6, libc::IPV6_TCLASS, c_int::from(tos))?;
        // A dual-stack socket routes v4-mapped peers through the IPv4 option
        // too; a v6-only socket rejects it, which is why this is best effort.
        let _ = set_sock_opt_int(fd, libc::IPPROTO_IP, libc::IP_TOS, c_int::from(tos));
        Ok(())
      }
    }
  }

  fn set_ttl(&self, sock: &UringSock, ttl: u32) -> IoResult<()> {
    let (fd, _) = self.sock_target(sock)?;
    set_sock_ttl(fd, sock.domain(), ttl)
  }

  fn dont_frag_ok(&self, sock: &UringSock) -> bool {
    self
      .sock_target(sock)
      .is_ok_and(|(fd, _)| is_dont_frag(fd, sock.domain()))
  }

  fn udp_recv_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      OpFuture::new(&self.inner, RecvMsgOp { fd, fixed_idx, buf }).await
    }
  }

  fn udp_recv_meta_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
  ) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      OpFuture::new(&self.inner, RecvMsgMetaOp { fd, fixed_idx, buf }).await
    }
  }

  async fn udp_recv_managed_from<'a>(
    &'a self,
    sock: &'a UringSock,
    pool: &'a UringBufPool,
  ) -> IoResult<(UdpPktMeta, UringManagedBuf)> {
    // The multishot entry needs the provided buffer ring that the managed pool
    // owns; a pool without one, or a kernel that rejected it, keeps the
    // single-shot managed receive.
    #[cfg(feature = "tcp")]
    {
      if let Some(res) = udp_recvmsg_managed(self, sock, pool).await {
        return res;
      }
    }
    let buf = self.buf_acquire(pool)?;
    let (res, buf) = self.udp_recv_meta_from(sock, buf).await;
    res.map(|meta| (meta, buf))
  }

  fn udp_send_to<'a, B: IoBuf>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      let len = buf.buf_len().min(MAX_RW_LEN);
      OpFuture::new(
        &self.inner,
        SendMsgOp {
          fd,
          fixed_idx,
          buf,
          addr: Some(addr),
          off: 0,
          len,
          seg: None,
        },
      )
      .await
    }
  }

  fn udp_send_connected<'a, B: IoBuf>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      let len = buf.buf_len().min(MAX_RW_LEN);
      // The destination stays implicit, so the entry carries no address and a
      // connected socket never rejects it for an unexpected peer.
      OpFuture::new(
        &self.inner,
        SendMsgOp {
          fd,
          fixed_idx,
          buf,
          addr: None,
          off: 0,
          len,
          seg: None,
        },
      )
      .await
    }
  }

  fn try_send_connected(&self, sock: &UringSock, buf: &[u8]) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    loop {
      // SAFETY: `buf` owns its readable range and the socket is already fixed
      // to a peer, so no address buffer is needed.
      let n = unsafe {
        libc::send(
          fd,
          buf.as_ptr().cast(),
          buf.len(),
          libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL,
        )
      };
      if n >= 0 {
        return Some(Ok(n as usize));
      }
      let err = IoError::from(io::Error::last_os_error());
      match err.kind() {
        ErrorKind::Interrupted => continue,
        ErrorKind::WouldBlock => return None,
        _ => return Some(Err(err)),
      }
    }
  }

  fn udp_recv_batch<'a, B: UdpBatchMut>(
    &'a self,
    sock: &'a UringSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), batch),
      };
      let want = batch.batch_len().min(BATCH_MAX);
      if want == 0 {
        return (Ok(0), batch);
      }
      // The table comes from the core's pool, so a steady-state batch pays no
      // allocation; the guard returns them once the call is done.
      let mut table = BatchRecvTable::new(want);
      let (raw, cnt) = batch.into_raw_mut_batch(&mut table.slice_li);
      let guard = BatchMutRawGuard::new(raw);
      if cnt == 0 {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = unsafe { guard.into_batch() };
        return (Ok(0), batch);
      }
      // The burst is often already queued, so one non-blocking call avoids a
      // trip through the ring entirely.
      match recv_batch_raw(
        fd.as_raw_fd(),
        &mut table.slice_li[..cnt],
        &mut table.meta_li[..cnt],
      ) {
        Some(Ok(n)) => {
          // SAFETY: `guard` owns the only token produced by the decomposition.
          let mut batch = unsafe { guard.into_batch() };
          // SAFETY: `n` datagrams were written into the first `n` slots, and
          // their reported lengths cannot exceed the capacities offered.
          unsafe { batch.set_batch_len(&table.meta_li[..n]) };
          return (Ok(n), batch);
        }
        Some(Err(err)) => {
          // SAFETY: `guard` owns the only token produced by the decomposition.
          let batch = unsafe { guard.into_batch() };
          return (Err(err), batch);
        }
        None => {}
      }
      let first = RecvBatchFirstOp {
        fd: fd.clone(),
        fixed_idx,
        guard,
        ptr: table.slice_li[0].ptr,
        len: table.slice_li[0].len,
      };
      let (res, guard) = OpFuture::new(&self.inner, first).await;
      match res {
        Ok((_, meta)) => {
          table.meta_li[0] = meta;
          let mut total = 1;
          if cnt > 1 {
            // The burst is drained opportunistically; a would-block here only
            // ends the drain and leaves the first datagram counted. The drain
            // runs before the batch reclaims unique ownership, so no raw slot
            // pointer is written once `from_raw_mut_batch` rebuilt the slots.
            if let Some(Ok(extra)) = recv_batch_raw(
              fd.as_raw_fd(),
              &mut table.slice_li[1..cnt],
              &mut table.meta_li[1..cnt],
            ) {
              total += extra;
            }
          }
          // SAFETY: `guard` owns the only token produced by the decomposition,
          // and it has not been restored yet.
          let mut batch = unsafe { guard.into_batch() };
          // SAFETY: the first slot holds the datagram the completion reported
          // and the drain filled `total - 1` more with their own lengths.
          unsafe { batch.set_batch_len(&table.meta_li[..total]) };
          (Ok(total), batch)
        }
        Err(err) => {
          // SAFETY: `guard` owns the only token produced by the decomposition.
          let batch = unsafe { guard.into_batch() };
          (Err(err), batch)
        }
      }
    }
  }

  fn udp_send_batch<'a, B: UdpBatch>(
    &'a self,
    sock: &'a UringSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), batch),
      };
      let want = batch.batch_len().min(BATCH_MAX);
      if want == 0 {
        return (Ok(0), batch);
      }
      // The table comes from the core's pool, so a steady-state batch pays no
      // allocation; the guard returns them once the call is done.
      let mut table = BatchSendTable::new(want);
      let (raw, cnt) = batch.into_raw_batch(&mut table.slice_li, &mut table.addr_li);
      let guard = BatchRawGuard::new(raw);
      if cnt == 0 {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = unsafe { guard.into_batch() };
        return (Ok(0), batch);
      }
      if let Some(res) = send_batch_raw(
        fd.as_raw_fd(),
        &table.slice_li[..cnt],
        &table.addr_li[..cnt],
      ) {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = unsafe { guard.into_batch() };
        return (res, batch);
      }
      let first = SendBatchFirstOp {
        fd: fd.clone(),
        fixed_idx,
        guard,
        pkt: table.slice_li[0],
        addr: table.addr_li[0],
      };
      let (res, guard) = OpFuture::new(&self.inner, first).await;
      match res {
        Ok(_) => {
          let mut total = 1;
          if cnt > 1 {
            // A would-block here only ends the opportunistic drain; the first
            // datagram already counted as accepted. The drain runs before the
            // batch reclaims unique ownership, so no raw packet pointer is read
            // once `from_raw_batch` rebuilt the payloads.
            if let Some(Ok(extra)) = send_batch_raw(
              fd.as_raw_fd(),
              &table.slice_li[1..cnt],
              &table.addr_li[1..cnt],
            ) {
              total += extra;
            }
          }
          // SAFETY: `guard` owns the only token produced by the decomposition,
          // and it has not been restored yet.
          let batch = unsafe { guard.into_batch() };
          (Ok(total), batch)
        }
        Err(err) => {
          // SAFETY: `guard` owns the only token produced by the decomposition.
          let batch = unsafe { guard.into_batch() };
          (Err(err), batch)
        }
      }
    }
  }

  fn udp_send_gso<'a, B: IoBuf>(
    &'a self,
    sock: &'a UringSock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      if seg_size == 0 {
        return (
          Err(IoError::from(io::Error::new(
            io::ErrorKind::InvalidInput,
            TXT_SEG_ZERO,
          ))),
          buf,
        );
      }
      let total_len = buf.buf_len();
      let seg = usize::from(seg_size);
      if total_len <= seg {
        // A single segment travels as one plain datagram, offload or not.
        let len = total_len.min(MAX_RW_LEN);
        return OpFuture::new(
          &self.inner,
          SendMsgOp {
            fd,
            fixed_idx,
            buf,
            addr: Some(addr),
            off: 0,
            len,
            seg: None,
          },
        )
        .await;
      }
      let max_payload = max_gso_payload(addr);
      let mut cur = buf;
      let mut off = 0usize;
      let mut total = 0usize;
      while off < total_len {
        let gso_on = !sock.gso_disabled();
        let window = if gso_on {
          // One coalesced packet cannot exceed the IP/UDP payload budget, and a
          // segment larger than that budget degrades to one plain datagram.
          let seg_cnt = (max_payload / seg).clamp(1, GSO_MAX_SEG_CNT);
          seg.saturating_mul(seg_cnt)
        } else {
          seg
        };
        let chunk = (total_len - off).min(window).min(MAX_RW_LEN);
        let seg_opt = (gso_on && chunk > seg).then_some(seg_size);
        let op = SendMsgOp {
          fd: fd.clone(),
          fixed_idx,
          buf: cur,
          addr: Some(addr),
          off,
          len: chunk,
          seg: seg_opt,
        };
        let (res, back) = OpFuture::new(&self.inner, op).await;
        cur = back;
        match res {
          Ok(n) => {
            total += n;
            off += chunk;
          }
          // The kernel rejected the offload, so the rest of the buffer is
          // retried as one datagram per segment on the same window.
          Err(err) if seg_opt.is_some() && is_gso_err(&err) => sock.disable_gso(),
          Err(err) => return (Err(err), cur),
        }
      }
      (Ok(total), cur)
    }
  }

  fn try_recv_from(
    &self,
    sock: &UringSock,
    buf: &mut [u8],
  ) -> Option<IoResult<(usize, SocketAddr)>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    let mut sa = SockAddrBuf::empty();
    loop {
      // SAFETY: `buf` owns its writable range and `sa` owns one address buffer
      // that reports its capacity, so the kernel writes at most that much.
      let n = unsafe {
        libc::recvfrom(
          fd,
          buf.as_mut_ptr().cast(),
          buf.len(),
          libc::MSG_DONTWAIT,
          sa.as_mut_ptr(),
          sa.len_mut(),
        )
      };
      if n >= 0 {
        // An empty buffer still receives a zero-byte datagram, which is why the
        // length is not rejected up front.
        let addr = match sa.to_addr() {
          Ok(addr) => addr,
          Err(err) => return Some(Err(err)),
        };
        return Some(Ok((n as usize, addr)));
      }
      let err = IoError::from(io::Error::last_os_error());
      match err.kind() {
        ErrorKind::Interrupted => continue,
        ErrorKind::WouldBlock => return None,
        _ => return Some(Err(err)),
      }
    }
  }

  fn try_send_to(&self, sock: &UringSock, buf: &[u8], addr: SocketAddr) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    let sa = SockAddrBuf::from_addr(addr);
    loop {
      // SAFETY: `buf` owns its readable range and `sa` owns the destination
      // bytes with their exact length.
      let n = unsafe {
        libc::sendto(
          fd,
          buf.as_ptr().cast(),
          buf.len(),
          libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL,
          sa.as_ptr(),
          sa.addr_len(),
        )
      };
      if n >= 0 {
        return Some(Ok(n as usize));
      }
      let err = IoError::from(io::Error::last_os_error());
      match err.kind() {
        ErrorKind::Interrupted => continue,
        ErrorKind::WouldBlock => return None,
        _ => return Some(Err(err)),
      }
    }
  }

  fn try_recv_batch(
    &self,
    sock: &UringSock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    let cnt = buf_li.len().min(meta_li.len()).min(BATCH_MAX);
    if cnt == 0 {
      return Some(Ok(0));
    }
    // Only the used prefix of the stack table is initialized.
    let mut slice_buf = [const { MaybeUninit::<IoSliceMutRaw>::uninit() }; BATCH_MAX];
    for (slot, buf) in slice_buf[..cnt].iter_mut().zip(buf_li.iter_mut()) {
      slot.write(IoSliceMutRaw {
        ptr: buf.as_mut_ptr(),
        len: buf.len(),
      });
    }
    // SAFETY: the first `cnt` slots were just initialized.
    let slice_li = unsafe { init_prefix(&mut slice_buf, cnt) };
    recv_batch_raw(fd.as_raw_fd(), slice_li, &mut meta_li[..cnt])
  }

  fn try_send_batch(
    &self,
    sock: &UringSock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    if pkt_li.is_empty() {
      return Some(Ok(0));
    }
    // Packets without any destination would silently disappear, so the queue
    // shape is rejected instead of reporting a bogus zero-send.
    if addr_li.is_empty() {
      return Some(Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_BATCH_ADDR,
      ))));
    }
    let cnt = if addr_li.len() == 1 {
      pkt_li.len().min(BATCH_MAX)
    } else {
      pkt_li.len().min(addr_li.len()).min(BATCH_MAX)
    };
    // Only the used prefix of the stack table is initialized.
    let mut slice_buf = [const { MaybeUninit::<IoSliceRaw>::uninit() }; BATCH_MAX];
    for (slot, pkt) in slice_buf[..cnt].iter_mut().zip(pkt_li) {
      slot.write(IoSliceRaw {
        ptr: pkt.as_ptr(),
        len: pkt.len(),
      });
    }
    // SAFETY: the first `cnt` slots were just initialized.
    let slice_li = unsafe { init_prefix(&mut slice_buf, cnt) };
    send_batch_raw(fd, slice_li, addr_li)
  }

  fn try_send_gso(
    &self,
    sock: &UringSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    let (fd, _) = match self.sock_target(sock) {
      Ok(target) => target,
      Err(err) => return Some(Err(err)),
    };
    if seg_li.is_empty() {
      return Some(Ok(0));
    }
    if seg_size == 0 {
      return Some(Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_SEG_ZERO,
      ))));
    }
    // A table wider than one syscall cannot be split transparently: the caller
    // would never learn that the tail stayed behind, so the shape is rejected.
    if let Err(err) = check_gso_cap(seg_li.len()) {
      return Some(Err(err));
    }
    let max_cnt = seg_li.len();
    if sock.gso_disabled() {
      return self.gso_fallback(sock, &seg_li[..max_cnt], addr);
    }
    // One `sendmsg` may not exceed the IP/UDP payload budget, so only the
    // longest fitting prefix of the batch is coalesced; a single oversized
    // segment still travels alone through the plain datagram path.
    let max_payload = max_gso_payload(addr);
    let mut cnt = 0usize;
    let mut byte_cnt = 0usize;
    for seg in &seg_li[..max_cnt] {
      let Some(next) = byte_cnt.checked_add(seg.len()) else {
        break;
      };
      if next > max_payload && cnt > 0 {
        break;
      }
      byte_cnt = next;
      cnt += 1;
    }
    if cnt == 1 {
      return self.try_send_to(sock, seg_li[0], addr);
    }
    match sock_peer(fd) {
      Ok(Some(peer)) if !same_sock_addr(peer, addr) => {
        return Some(Err(IoError::from(io::Error::from_raw_os_error(
          libc::EISCONN,
        ))));
      }
      Ok(_) => {}
      Err(err) => return Some(Err(err)),
    }
    let sa = SockAddrBuf::from_addr(addr);
    let mut iov_li = [const { MaybeUninit::<libc::iovec>::uninit() }; BATCH_MAX];
    for (slot, seg) in iov_li.iter_mut().zip(seg_li).take(cnt) {
      slot.write(libc::iovec {
        iov_base: seg.as_ptr().cast_mut().cast(),
        iov_len: seg.len(),
      });
    }
    let mut ctrl = [0u64; CTRL_WORD_CNT];
    let control = put_seg_cmsg(&mut ctrl, seg_size);
    // SAFETY: `msghdr` is a plain C structure that is valid when zeroed; every
    // field the kernel reads is assigned below.
    let mut msg: libc::msghdr = unsafe { zeroed() };
    msg.msg_name = sa.as_ptr().cast_mut().cast();
    msg.msg_namelen = sa.addr_len();
    msg.msg_iov = iov_li.as_mut_ptr().cast();
    msg.msg_iovlen = cnt as _;
    msg.msg_control = ctrl.as_mut_ptr().cast();
    msg.msg_controllen = control as _;
    loop {
      // SAFETY: the header names `cnt` live segments and one live control
      // buffer for the duration of this call.
      let n = unsafe { libc::sendmsg(fd, &raw const msg, libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL) };
      if n >= 0 {
        return Some(Ok(n as usize));
      }
      let err = IoError::from(io::Error::last_os_error());
      match err.kind() {
        ErrorKind::Interrupted => continue,
        ErrorKind::WouldBlock => return None,
        _ => {}
      }
      if is_gso_err(&err) {
        sock.disable_gso();
        return self.gso_fallback(sock, &seg_li[..max_cnt], addr);
      }
      return Some(Err(err));
    }
  }
}
