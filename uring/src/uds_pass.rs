#![cfg(all(target_os = "linux", feature = "uds"))]

//! `SCM_RIGHTS` descriptor passing on `io_uring` Unix-domain sockets.
//!
//! A send validates and serializes its handles before the ring entry is
//! submitted, so a rejected request never closes a descriptor the caller still
//! owns. A receive owns its message state through [`RecvPassState`]: if the
//! kernel finishes the `recvmsg` after the future was dropped, the state walks
//! the control buffer on drop and closes every descriptor it still names.

use std::{
  future::Future,
  io,
  mem::{ManuallyDrop, MaybeUninit, zeroed},
  os::fd::RawFd,
  ptr::null_mut,
};

use hio_posix::uds_pass::{
  CmsgPassBuf, close_pass_fd_li, extract_pass_fd_li, fill_pass_cmsg, validate_send_pass,
};
use hio_slab::SlotKey;
use hio_trait::{BufResult, IoBuf, IoBufMut, IoError, UdsHandlePassDriver};
use libc::{MSG_CMSG_CLOEXEC, MSG_NOSIGNAL, c_void, iovec, msghdr};

use crate::{
  cancel::{BoxRawGuard, BufRawGuard, CTX_BYTE_CNT, MAX_RW_LEN, OpFuture, UringOp, res_len},
  net::SharedFd,
  uring::{
    UringDriver,
    abi::{
      Sqe,
      op_code::{OP_RECVMSG, OP_SENDMSG},
    },
  },
};

/// Message returned when a receive buffer has no writable capacity.
const TXT_ZERO_CAP: &str = "receive buffer must have positive capacity";

/// Message state the kernel reads for one handle-passing send.
struct SendPassState<B: IoBuf> {
  /// Buffer the kernel reads.
  buf: BufRawGuard<B>,
  /// Header the kernel reads.
  msg: msghdr,
  /// Single readable entry the header points at.
  iov: iovec,
  /// Control buffer holding the serialized `SCM_RIGHTS` message.
  cbuf: CmsgPassBuf,
  /// Control bytes the header must announce, or zero when no handle travels.
  space: usize,
}

/// Send of one payload together with its descriptor list.
struct SendPassOp<B: IoBuf> {
  /// Local descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Source buffer.
  buf: B,
  /// Serialized control message.
  cbuf: CmsgPassBuf,
  /// Control bytes the header must announce.
  space: usize,
}

impl<B: IoBuf> UringOp for SendPassOp<B> {
  type Raw = (BoxRawGuard<SendPassState<B>>, SharedFd);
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
      cbuf,
      space,
    } = self;
    let (raw, ptr, len) = buf.into_raw();
    let state = SendPassState {
      // SAFETY: `raw` is the token of the matching split call and is un-restored.
      buf: unsafe { BufRawGuard::new(raw) },
      // SAFETY: `msghdr` and `iovec` are plain C structures that are valid when
      // zeroed, and every field the kernel reads is assigned below.
      msg: unsafe { zeroed() },
      iov: iovec {
        iov_base: null_mut(),
        iov_len: 0,
      },
      cbuf,
      space,
    };
    let state = BoxRawGuard::new(state);
    let base = state.as_mut_ptr();
    // SAFETY: `base` addresses the boxed state, whose allocation never moves
    // while the guard is alive, so every pointer stored in the header stays
    // valid until the completion.
    unsafe {
      (*base).iov.iov_base = ptr.cast_mut().cast::<c_void>();
      (*base).iov.iov_len = len.min(MAX_RW_LEN);
      let msg = &raw mut (*base).msg;
      (*msg).msg_name = null_mut();
      (*msg).msg_namelen = 0;
      (*msg).msg_iov = &raw mut (*base).iov;
      (*msg).msg_iovlen = 1 as _;
      if (*base).space == 0 {
        (*msg).msg_control = null_mut();
        (*msg).msg_controllen = 0;
      } else {
        (*msg).msg_control = (*base).cbuf.as_mut_ptr();
        (*msg).msg_controllen = (*base).space as _;
      }
    }
    // SAFETY: `base` still addresses the live boxed state.
    let msg_ptr = unsafe { &raw const (*base).msg };
    // `MSG_NOSIGNAL` keeps a closed peer from raising `SIGPIPE` in the loop.
    let sqe = Sqe::prep_sendmsg(fd.as_raw_fd(), msg_ptr, MSG_NOSIGNAL, key.encode())
      .with_maybe_fixed(fixed_idx);
    (sqe, (state, fd))
  }

  /// # Safety
  ///
  /// Inherits the contract of the corresponding trait method.
  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (state, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // SAFETY: the completion proves the kernel no longer reads the header, the
    // control buffer or the payload, so its only owner may be rebuilt.
    let SendPassState { buf, .. } = unsafe { state.into_inner() };
    // SAFETY: `buf` owns the token from one un-restored `into_raw` call, and
    // this is its only restore.
    let buf = unsafe { buf.into_buf() };
    (res_len(res), buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Message state the kernel fills for one handle-passing receive.
struct RecvPassState<B: IoBufMut> {
  /// Buffer the kernel writes into.
  buf: ManuallyDrop<BufRawGuard<B>>,
  /// Header the kernel reads and updates.
  msg: msghdr,
  /// Single writable entry the header points at.
  iov: iovec,
  /// Control buffer the kernel fills with the descriptor list.
  cbuf: CmsgPassBuf,
  /// Whether a completion already took the buffer and the descriptor list.
  harvested: bool,
}

impl<B: IoBufMut> Drop for RecvPassState<B> {
  fn drop(&mut self) {
    if self.harvested {
      return;
    }
    // The kernel may have installed descriptors after the future was dropped,
    // so the control buffer is walked again and every handle it names closes.
    // SAFETY: `self.msg` names `self.cbuf`, which is still live during its drop.
    unsafe { close_pass_fd_li(&self.msg, CmsgPassBuf::capacity()) };
    // SAFETY: no completion restored this token, so this drop is its only
    // restore.
    unsafe { ManuallyDrop::drop(&mut self.buf) };
  }
}

/// Receive of one payload together with its descriptor list.
struct RecvPassOp<B: IoBufMut> {
  /// Local descriptor, shared with the handle.
  fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  fixed_idx: Option<u32>,
  /// Destination buffer.
  buf: B,
}

impl<B: IoBufMut> UringOp for RecvPassOp<B> {
  type Raw = (BoxRawGuard<RecvPassState<B>>, SharedFd);
  type Output = (BufResult<usize, B>, Vec<RawFd>);

  #[inline]
  fn kind(&self) -> u8 {
    OP_RECVMSG
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let (raw, ptr, cap) = self.buf.into_raw_mut();
    let state = RecvPassState {
      // SAFETY: `raw` is the token of the matching split call and is un-restored.
      buf: ManuallyDrop::new(unsafe { BufRawGuard::new(raw) }),
      // SAFETY: `msghdr` and `iovec` are plain C structures that are valid when
      // zeroed, and every field the kernel reads is assigned below.
      msg: unsafe { zeroed() },
      iov: iovec {
        iov_base: ptr.cast::<c_void>(),
        iov_len: cap.min(MAX_RW_LEN),
      },
      cbuf: CmsgPassBuf::zeroed(),
      harvested: false,
    };
    let state = BoxRawGuard::new(state);
    let base = state.as_mut_ptr();
    // SAFETY: `base` addresses the boxed state, whose allocation never moves
    // while the guard is alive, so every pointer stored in the header stays
    // valid until the completion.
    unsafe {
      let msg = &raw mut (*base).msg;
      (*msg).msg_name = null_mut();
      (*msg).msg_namelen = 0;
      (*msg).msg_iov = &raw mut (*base).iov;
      (*msg).msg_iovlen = 1 as _;
      (*msg).msg_control = (*base).cbuf.as_mut_ptr();
      (*msg).msg_controllen = CmsgPassBuf::capacity() as _;
    }
    // SAFETY: `base` still addresses the live boxed state.
    let msg_ptr = unsafe { &raw mut (*base).msg };
    // `MSG_CMSG_CLOEXEC` marks every installed descriptor close-on-exec.
    let sqe = Sqe::prep_recvmsg(self.fd.as_raw_fd(), msg_ptr, MSG_CMSG_CLOEXEC, key.encode())
      .with_maybe_fixed(self.fixed_idx);
    (sqe, (state, self.fd))
  }

  /// # Safety
  ///
  /// Inherits the contract of the corresponding trait method.
  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (state, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // The header's `msg_control` points into this boxed state, so the control
    // buffer must be walked while the box is still allocated: `into_inner`
    // frees it and would leave the pointer dangling.
    // SAFETY: the completion proves the kernel no longer reads or writes the
    // message header, and `base` addresses the still-live boxed state.
    let base = state.as_mut_ptr();
    let (out, fd_li) = match res_len(res) {
      // SAFETY: the header still names the control buffer inside the live box.
      Ok(n) => match unsafe { extract_pass_fd_li(&(*base).msg, CmsgPassBuf::capacity()) } {
        Ok(fd_li) => (Ok(n), fd_li),
        Err(err) => (Err(err), Vec::new()),
      },
      Err(err) => (Err(err), Vec::new()),
    };
    // SAFETY: the completion proves the kernel is done with the state, and the
    // descriptor list was already taken, so its only owner may be rebuilt.
    let mut state = unsafe { state.into_inner() };
    // The descriptor list now belongs to this completion.
    state.harvested = true;
    // SAFETY: `buf` was armed by the submission and never restored, so this is
    // its only restore.
    let mut buf = unsafe { ManuallyDrop::take(&mut state.buf).into_buf() };
    if let Ok(n) = out {
      // SAFETY: the kernel initialized `n` payload bytes within capacity.
      unsafe { buf.set_len(n) };
    }
    ((out, buf), fd_li)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    ((Err(err), self.buf), Vec::new())
  }
}

impl UdsHandlePassDriver for UringDriver {
  type RawHandle = RawFd;

  fn uds_send_with_handle<'a, B: IoBuf>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    handle_li: &'a [Self::RawHandle],
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      let space = match validate_send_pass(buf.buf_len(), handle_li) {
        Ok(space) => space,
        Err(err) => return (Err(err), buf),
      };
      let mut cbuf = CmsgPassBuf::zeroed();
      // SAFETY: `msghdr` is a plain C structure that is valid when zeroed; the
      // serializer assigns every field it reads.
      let mut scratch: msghdr = unsafe { zeroed() };
      if let Err(err) = fill_pass_cmsg(&mut scratch, &mut cbuf, handle_li) {
        return (Err(err), buf);
      }
      OpFuture::new(
        &self.inner,
        SendPassOp {
          fd,
          fixed_idx,
          buf,
          cbuf,
          space,
        },
      )
      .await
    }
  }

  fn uds_recv_with_handle<'a, B: IoBufMut>(
    &'a self,
    sock: &'a Self::Sock,
    buf: B,
    out_handle_li: &'a mut Vec<Self::RawHandle>,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.sock_target_rc(sock);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(target) => target,
        Err(err) => return (Err(err), buf),
      };
      if buf.buf_cap() == 0 {
        return (
          Err(IoError::from(io::Error::new(
            io::ErrorKind::InvalidInput,
            TXT_ZERO_CAP,
          ))),
          buf,
        );
      }
      let (res, fd_li) = OpFuture::new(&self.inner, RecvPassOp { fd, fixed_idx, buf }).await;
      if res.0.is_ok() {
        out_handle_li.extend(fd_li);
      }
      res
    }
  }
}
