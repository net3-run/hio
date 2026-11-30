#![cfg(all(target_os = "macos", feature = "tcp"))]

//! macOS TCP primitives on top of the shared readiness engine.
//!
//! The shared engine owns the retry policy, the managed receive and every
//! scatter/gather path. Darwin adds two offloads on top: `connectx` folds the
//! first payload into the SYN, and `sendfile` moves a file range without
//! copying it through user space. Both degrade to the plain connect or send
//! path when the kernel refuses them.

use std::{
  future::Future,
  io,
  mem::{align_of, offset_of, size_of},
  net::SocketAddr,
  os::fd::RawFd,
  ptr,
};

use hio_buf::{ManagedBuf, ManagedBufPool};
#[cfg(feature = "fs")]
use hio_posix::err::would_block;
use hio_posix::{
  err::interrupted,
  net::{SockAddrBuf, connect_in_progress},
};
#[cfg(feature = "fs")]
use hio_reactor::ReactorHost;
#[cfg(feature = "fs")]
use hio_reactor::net::wait_write;
use hio_reactor::{
  net::{finish_pending_connect, sock_target},
  tcp::{
    StreamVecHost, tcp_accept_unbound, tcp_bind, tcp_connect, tcp_listen, tcp_local_addr,
    tcp_peer_addr, tcp_recv, tcp_recv_managed, tcp_recv_vec, tcp_send, tcp_send_plain,
    tcp_send_vec, tcp_set_nodelay, tcp_shutdown,
  },
};
#[cfg(feature = "fs")]
use hio_trait::SockType;
use hio_trait::{
  BufResult, IoBuf, IoBufMut, IoError, IoResult, IoSliceRaw, IoVecBuf, IoVecBufMut, Shutdown,
  TcpDriver,
};
use libc::{
  CONNECT_DATA_IDEMPOTENT, EINVAL, ENOSYS, ENOTSUP, EOPNOTSUPP, SAE_ASSOCID_ANY, c_int, connectx,
  iovec, sa_endpoints_t, writev,
};
#[cfg(feature = "fs")]
use libc::{off_t, sendfile};

use crate::{
  kqueue::MacDriver,
  net::{MacSock, UnboundSock},
};

const _: () = assert!(size_of::<IoSliceRaw>() == size_of::<iovec>());
const _: () = assert!(align_of::<IoSliceRaw>() == align_of::<iovec>());
const _: () = assert!(offset_of!(IoSliceRaw, ptr) == offset_of!(iovec, iov_base));
const _: () = assert!(offset_of!(IoSliceRaw, len) == offset_of!(iovec, iov_len));

/// Whether a `connectx` failure means the kernel does not offer the call or the
/// options it was given.
#[inline]
fn connectx_unsupported(err: &IoError) -> bool {
  err
    .raw_os_error()
    .is_some_and(|code| code == EOPNOTSUPP || code == EINVAL || code == ENOSYS || code == ENOTSUP)
}

/// Accepts one connection and wraps the shared handle in the public type.
async fn accept_unbound<'a>(
  driver: &'a MacDriver,
  listener: &'a MacSock,
) -> IoResult<(UnboundSock, SocketAddr)> {
  let (unbound, peer) = tcp_accept_unbound(driver, &listener.0).await?;
  Ok((UnboundSock(unbound), peer))
}

impl TcpDriver for MacDriver {
  fn tcp_bind(&self, sock: &MacSock, addr: SocketAddr) -> IoResult<()> {
    tcp_bind(self, &sock.0, addr)
  }

  fn tcp_listen(&self, sock: &MacSock, backlog: i32) -> IoResult<()> {
    tcp_listen(self, &sock.0, backlog)
  }

  fn tcp_local_addr(&self, sock: &MacSock) -> IoResult<SocketAddr> {
    tcp_local_addr(self, &sock.0)
  }

  fn tcp_peer_addr(&self, sock: &MacSock) -> IoResult<SocketAddr> {
    tcp_peer_addr(self, &sock.0)
  }

  fn tcp_set_nodelay(&self, sock: &MacSock, nodelay: bool) -> IoResult<()> {
    tcp_set_nodelay(self, &sock.0, nodelay)
  }

  fn tcp_accept_unbound<'a>(
    &'a self,
    listener: &'a MacSock,
  ) -> impl Future<Output = IoResult<(UnboundSock, SocketAddr)>> + use<'a> {
    accept_unbound(self, listener)
  }

  fn tcp_connect<'a>(
    &'a self,
    sock: &'a MacSock,
    addr: SocketAddr,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    tcp_connect(self, &sock.0, addr)
  }

  fn tcp_connect_with<'a, B: IoBuf>(
    &'a self,
    sock: &'a MacSock,
    addr: SocketAddr,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, &sock.0);
    async move {
      let fd = match target {
        Ok(fd) => fd,
        Err(err) => return (Err(err), buf),
      };
      if buf.buf_len() == 0 {
        return match self.tcp_connect(sock, addr).await {
          Ok(()) => (Ok(0), buf),
          Err(err) => (Err(err), buf),
        };
      }
      let ep = SockAddrBuf::from_addr(addr);
      let sa_ep = sa_endpoints_t {
        sae_srcif: 0,
        sae_srcaddr: ptr::null(),
        sae_srcaddrlen: 0,
        sae_dstaddr: ep.as_ptr(),
        sae_dstaddrlen: ep.addr_len(),
      };
      // `buf` keeps its storage alive for the whole call, so the pointer stays
      // valid across the non-blocking syscall and every later await.
      let iov = iovec {
        iov_base: buf.buf_ptr().cast_mut().cast(),
        iov_len: buf.buf_len(),
      };
      let mut sent = 0usize;
      loop {
        // SAFETY: `fd` is a live socket, `sa_ep` names the destination address
        // owned by `ep`, `iov` describes the live payload owned by `buf`, and
        // `sent` receives the byte count the kernel queued.
        let rc = unsafe {
          connectx(
            fd,
            &raw const sa_ep,
            SAE_ASSOCID_ANY,
            CONNECT_DATA_IDEMPOTENT,
            &raw const iov,
            1,
            &raw mut sent,
            ptr::null_mut(),
          )
        };
        if rc == 0 {
          if sent > 0 {
            return (Ok(sent), buf);
          }
          return self.tcp_send(sock, buf).await;
        }
        let err = IoError::from(io::Error::last_os_error());
        if interrupted(&err) {
          // Defensive: XNU copies `bytes_written` out even when a signal
          // interrupts `connectx`, so a positive count proves the handshake
          // already started with those bytes queued. Retrying would answer
          // `EALREADY` and zero the count, losing the queued prefix.
          if sent == 0 {
            continue;
          }
          return match finish_pending_connect(&sock.0, fd).await {
            Ok(()) => (Ok(sent), buf),
            Err(err) => (Err(err), buf),
          };
        }
        if connect_in_progress(&err) {
          if let Err(err) = finish_pending_connect(&sock.0, fd).await {
            return (Err(err), buf);
          }
          if sent > 0 {
            return (Ok(sent), buf);
          }
          return self.tcp_send(sock, buf).await;
        }
        if connectx_unsupported(&err) {
          return match self.tcp_connect(sock, addr).await {
            Ok(()) => self.tcp_send(sock, buf).await,
            Err(err) => (Err(err), buf),
          };
        }
        return (Err(err), buf);
      }
    }
  }

  fn tcp_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    tcp_recv(self, &sock.0, buf)
  }

  async fn tcp_recv_managed<'a>(
    &'a self,
    sock: &'a MacSock,
    pool: &'a ManagedBufPool,
  ) -> IoResult<ManagedBuf> {
    tcp_recv_managed(self, &sock.0, pool).await
  }

  fn tcp_recv_vec<'a, B: IoVecBufMut>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    tcp_recv_vec(self, &sock.0, buf)
  }

  fn tcp_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    tcp_send(self, &sock.0, buf)
  }

  fn tcp_send_zc<'a, B: IoBuf>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    // No completion engine here: the trait contract degrades to a plain send.
    tcp_send_plain(self, &sock.0, buf)
  }

  fn tcp_send_vec<'a, B: IoVecBuf>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    tcp_send_vec(self, &sock.0, buf)
  }

  fn tcp_shutdown<'a>(
    &'a self,
    sock: &'a MacSock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    tcp_shutdown(self, &sock.0, how)
  }
}

impl StreamVecHost for MacDriver {
  fn send_vec(fd: RawFd, iov: &[IoSliceRaw]) -> isize {
    // SAFETY: `iov` names as many entries as its length, each pointing at
    // readable storage the caller keeps alive for the whole call, and `fd` is a
    // live connected socket.
    unsafe { writev(fd, iov.as_ptr().cast::<iovec>(), iov.len() as c_int) as isize }
  }
}

#[cfg(all(feature = "fs", feature = "tcp"))]
impl MacDriver {
  /// Transfers `len` bytes of the file at `file_fd` from `off` to `sock`.
  ///
  /// Darwin `sendfile` writes the byte count it moved into `byte_cnt` before it
  /// returns, including on `EAGAIN` and `EINTR`, so the offset advances by the
  /// reported amount even when the call ends in an error. A zero `len` is
  /// rejected before the kernel call, because `sendfile` treats it as "send to
  /// end of file" instead of "send nothing".
  pub async fn send_file_fd(
    &self,
    file_fd: RawFd,
    sock: &MacSock,
    off: u64,
    len: u64,
  ) -> IoResult<u64> {
    let sock_fd = sock_target(self, &sock.0)?;
    // `sendfile` only writes to a stream socket; a datagram handle would either
    // fail at the kernel with a less useful error or silently mishandle the
    // file range.
    if sock.sock_type() != SockType::Stream {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        "send_file requires a stream socket",
      )));
    }
    if len == 0 {
      return Ok(0);
    }
    if off > i64::MAX as u64 {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        "file offset exceeds the range of off_t",
      )));
    }
    let mut sent = 0u64;
    let mut cur_off = off;
    let mut remain = len;
    let ready = sock.0.ready();
    // A partially accepted range leaves the cached write bit set, and an
    // interrupted call consumed nothing, so those retries go straight back to
    // the kernel; only a `WouldBlock` clears the bit and parks.
    while remain > 0 {
      if !ready.has(MacDriver::WRITE_MASK) {
        wait_write(&sock.0).await?;
      }
      let mut byte_cnt = remain.min(i64::MAX as u64) as off_t;
      // SAFETY: `file_fd` is a live file descriptor the caller owns, `sock_fd`
      // is a live socket this loop owns, and `byte_cnt` is a writable slot that
      // receives the byte count.
      let res = unsafe {
        sendfile(
          file_fd,
          sock_fd,
          cur_off as off_t,
          &raw mut byte_cnt,
          ptr::null_mut(),
          0,
        )
      };
      let advanced = if byte_cnt > 0 {
        (byte_cnt as u64).min(remain)
      } else {
        0
      };
      sent += advanced;
      cur_off += advanced;
      remain -= advanced;
      if remain == 0 {
        break;
      }
      if res == 0 {
        if advanced == 0 {
          // The file ended before the requested range was produced.
          break;
        }
        continue;
      }
      let err = IoError::from(io::Error::last_os_error());
      if interrupted(&err) {
        continue;
      }
      if would_block(&err) {
        ready.clear(MacDriver::CLEAR_WRITE);
        continue;
      }
      return Err(err);
    }
    Ok(sent)
  }
}
