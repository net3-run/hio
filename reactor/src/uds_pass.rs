//! `SCM_RIGHTS` descriptor passing over the shared readiness handle.
//!
//! A send validates every handle before the first kernel call, so a rejected
//! request never closes a descriptor the caller still owns. A receive carries
//! the loop's receive flag, and a truncated or failed control message closes
//! every partially extracted descriptor instead of leaking it.

use std::{future::Future, io, mem::zeroed, os::fd::RawFd, ptr::null_mut};

pub use hio_posix::uds_pass::MAX_PASS_FD;
use hio_posix::{
  err::{interrupted, would_block},
  uds_pass::{CmsgPassBuf, extract_pass_fd_li, fill_pass_cmsg, validate_send_pass},
};
use hio_trait::{BufResult, IoBuf, IoBufMut, IoError};
use libc::{MSG_DONTWAIT, c_void, iovec, msghdr, recvmsg, sendmsg};

use crate::{
  host::ReactorHost,
  net::{Sock, sock_target, wait_read, wait_write},
  ready::READ_MASK,
};

/// Sends `buf` together with all handles in `handle_li` within one message.
pub fn uds_send_with_handle<'a, H: ReactorHost, B: IoBuf>(
  driver: &'a H,
  sock: &'a Sock<H>,
  buf: B,
  handle_li: &'a [RawFd],
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), buf),
    };
    if let Err(err) = validate_send_pass(buf.buf_len(), handle_li) {
      return (Err(err), buf);
    }
    let mut iov = iovec {
      iov_base: buf.buf_ptr().cast_mut().cast::<c_void>(),
      iov_len: buf.buf_len(),
    };
    let mut cbuf = CmsgPassBuf::zeroed();
    // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
    // every field the kernel reads is assigned below.
    let mut msg: msghdr = unsafe { zeroed() };
    msg.msg_name = null_mut();
    msg.msg_namelen = 0;
    msg.msg_iov = &raw mut iov;
    msg.msg_iovlen = 1 as _;
    if let Err(err) = fill_pass_cmsg(&mut msg, &mut cbuf, handle_li) {
      return (Err(err), buf);
    }

    let ready = sock.ready();
    loop {
      // A fresh socket assumes write readiness, so the first message reaches
      // the kernel directly; only a `WouldBlock` clears the bit and parks.
      if !ready.has(H::WRITE_MASK)
        && let Err(err) = wait_write(sock).await
      {
        return (Err(err), buf);
      }
      // SAFETY: `msg`, `iov` and `cbuf` stay live across `sendmsg`.
      let rc = unsafe { sendmsg(fd, &raw const msg, MSG_DONTWAIT | H::SEND_FLAG) };
      if rc >= 0 {
        return (Ok(rc as usize), buf);
      }
      let err = IoError::from(io::Error::last_os_error());
      if interrupted(&err) {
        continue;
      }
      if would_block(&err) {
        ready.clear(H::CLEAR_WRITE);
        continue;
      }
      return (Err(err), buf);
    }
  }
}

/// Receives payload bytes into `buf` and appends transferred handles.
pub fn uds_recv_with_handle<'a, H: ReactorHost, B: IoBufMut>(
  driver: &'a H,
  sock: &'a Sock<H>,
  mut buf: B,
  out_handle_li: &'a mut Vec<RawFd>,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), buf),
    };
    let cap = buf.buf_cap();
    if cap == 0 {
      return (
        Err(IoError::from(io::Error::new(
          io::ErrorKind::InvalidInput,
          "receive buffer must have positive capacity",
        ))),
        buf,
      );
    }

    let ready = sock.ready();
    loop {
      // The optimistic adoption bit lets the first receive skip a wait; a
      // `WouldBlock` clears it and parks on the handle.
      if !ready.has(READ_MASK)
        && let Err(err) = wait_read(sock, READ_MASK).await
      {
        return (Err(err), buf);
      }
      let mut cbuf = CmsgPassBuf::zeroed();
      let mut iov = iovec {
        iov_base: buf.buf_mut_ptr().cast::<c_void>(),
        iov_len: cap,
      };
      // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
      // every field the kernel reads is assigned below.
      let mut msg: msghdr = unsafe { zeroed() };
      msg.msg_name = null_mut();
      msg.msg_namelen = 0;
      msg.msg_iov = &raw mut iov;
      msg.msg_iovlen = 1 as _;
      msg.msg_control = cbuf.as_mut_ptr();
      msg.msg_controllen = CmsgPassBuf::capacity() as _;
      // SAFETY: `msg`, `iov` and `cbuf` stay live for `recvmsg`, which also
      // marks every installed descriptor close-on-exec where the loop's
      // receive flag requests it.
      let rc = unsafe { recvmsg(fd, &raw mut msg, MSG_DONTWAIT | H::RECV_FLAG) };
      if rc >= 0 {
        let n = rc as usize;
        // SAFETY: `msg` names the live `cbuf` control buffer, which stays in
        // scope for the whole call.
        let fd_li = match unsafe { extract_pass_fd_li(&msg, CmsgPassBuf::capacity()) } {
          Ok(fd_li) => fd_li,
          Err(err) => return (Err(err), buf),
        };
        out_handle_li.extend(fd_li);
        // SAFETY: the kernel initialized `n` payload bytes within capacity.
        unsafe { buf.set_len(n) };
        H::note_stream_read(ready, n, cap);
        return (Ok(n), buf);
      }
      let err = IoError::from(io::Error::last_os_error());
      if interrupted(&err) {
        continue;
      }
      if would_block(&err) {
        ready.note_eagain(H::CLEAR_READ);
        continue;
      }
      return (Err(err), buf);
    }
  }
}

/// Implements [`hio_trait::UdsHandlePassDriver`] for one readiness-backend
/// driver.
///
/// Both readiness backends name only their public socket wrapper differently,
/// so one declarative expansion keeps the forwarded contract aligned.
#[macro_export]
macro_rules! uds_pass_driver_impl {
  ($driver:ty) => {
    impl ::hio_trait::UdsHandlePassDriver for $driver {
      type RawHandle = ::core::ffi::c_int;

      fn uds_send_with_handle<'a, B: ::hio_trait::IoBuf>(
        &'a self,
        sock: &'a Self::Sock,
        buf: B,
        handle_li: &'a [Self::RawHandle],
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::uds_pass::uds_send_with_handle(self, &sock.0, buf, handle_li)
      }

      fn uds_recv_with_handle<'a, B: ::hio_trait::IoBufMut>(
        &'a self,
        sock: &'a Self::Sock,
        buf: B,
        out_handle_li: &'a mut ::std::vec::Vec<Self::RawHandle>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::uds_pass::uds_recv_with_handle(self, &sock.0, buf, out_handle_li)
      }
    }
  };
}
