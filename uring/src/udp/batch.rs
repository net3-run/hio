//! from the managed pool's provided buffer ring, and every completion is parsed
//! into a pooled payload with its source address and ancillary metadata. A
//! kernel that rejects the form retires it for the whole loop, and every managed
//! receive then runs the single-shot `recvmsg` entry instead. That managed
//! shape lives in a focused submodule beside this file.

use std::{
  io,
  mem::{MaybeUninit, size_of, zeroed},
  net::SocketAddr,
  os::fd::RawFd,
  ptr::{from_mut, null_mut},
};

use hio_posix::{
  net::SockAddrBuf,
  net_ext::{BATCH_MAX, CTRL_BYTE_CNT, CTRL_WORD_CNT, decode_cmsg},
};
use hio_slab::SlotKey;
use hio_trait::{
  ErrorKind, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, UdpBatch, UdpBatchMut, UdpPktMeta,
};
use libc::c_uint;

use super::{
  guard::{BatchMutRawGuard, BatchRawGuard, MsgSlotGuard},
  op::{finish_recv_slot, prep_recv_slot},
  *,
};
use crate::{
  cancel::{CTX_BYTE_CNT, UringOp, res_len},
  net::SharedFd,
  uring::abi::{
    Sqe,
    op_code::{OP_RECVMSG, OP_SENDMSG},
  },
};

pub(super) struct RecvBatchFirstOp<B: UdpBatchMut> {
  /// Datagram descriptor, shared with the handle.
  pub(super) fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  pub(super) fixed_idx: Option<u32>,
  /// Owner token of every slot in the batch.
  pub(super) guard: BatchMutRawGuard<B>,
  /// Writable address of the first slot.
  pub(super) ptr: *mut u8,
  /// Writable capacity of the first slot.
  pub(super) len: usize,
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
pub(super) struct SendBatchFirstOp<B: UdpBatch> {
  /// Datagram descriptor, shared with the handle.
  pub(super) fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  pub(super) fixed_idx: Option<u32>,
  /// Owner token of every packet in the batch.
  pub(super) guard: BatchRawGuard<B>,
  /// Payload of the first packet.
  pub(super) pkt: IoSliceRaw,
  /// Destination of the first packet.
  pub(super) addr: SocketAddr,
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
pub(super) fn recv_batch_raw(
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
pub(super) fn send_batch_raw(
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
