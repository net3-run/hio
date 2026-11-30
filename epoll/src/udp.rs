#![cfg(all(target_os = "linux", feature = "udp"))]

//! Linux datagram primitives on top of the shared readiness engine.
//!
//! Batched transfers use `recvmmsg` and `sendmmsg` directly and fall back to
//! per-message calls only when the kernel answers `ENOSYS`. Ancillary data
//! decodes `UDP_GRO` and ECN bits while sends negotiate `UDP_SEGMENT` per
//! socket.

use std::{future::Future, io, net::SocketAddr, os::fd::RawFd, ptr::null_mut};

use hio_posix::err::{interrupted, would_block};
use hio_reactor::udp::{
  MsghdrX, UdpBatchHost, dont_frag_ok, gso_max_seg, recv_msg_loop, send_msg_loop, set_gro,
  set_tos_ecn, set_ttl, try_recv_batch, try_recv_from, try_send_batch, try_send_connected,
  try_send_gso, try_send_to, udp_bind, udp_connect, udp_local_addr, udp_recv_batch, udp_recv_from,
  udp_recv_meta_from, udp_send_batch, udp_send_connected, udp_send_gso, udp_send_to,
};
use hio_trait::{
  BufResult, IoBuf, IoBufMut, IoError, IoResult, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta,
};
use libc::{ENOSYS, MSG_DONTWAIT, c_int, c_uint, recvmmsg, sendmmsg};

use crate::{epoll::EpollDriver, net::EpollSock};

/// Converts `MSG_*` flags to the platform `recvmmsg`/`sendmmsg` parameter type.
#[cfg(target_env = "musl")]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_uint {
  flag as c_uint
}

/// Converts `MSG_*` flags to the platform `recvmmsg`/`sendmmsg` parameter type.
#[cfg(not(target_env = "musl"))]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_int {
  flag
}

impl UdpBatchHost for EpollDriver {
  fn recv_batch(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>> {
    loop {
      // SAFETY: `hdr_li` holds `hdr_li.len()` initialized headers with live
      // iovecs, address storage and control buffers, and `fd` is a live socket.
      let n = unsafe {
        recvmmsg(
          fd,
          hdr_li.as_mut_ptr().cast(),
          hdr_li.len() as c_uint,
          mmsg_flag(MSG_DONTWAIT),
          null_mut(),
        )
      };
      if n >= 0 {
        return Some(Ok(n as usize));
      }
      let err = IoError::from(io::Error::last_os_error());
      if interrupted(&err) {
        continue;
      }
      if would_block(&err) {
        return None;
      }
      if err.raw_os_error() == Some(ENOSYS) {
        return recv_msg_loop(fd, hdr_li);
      }
      return Some(Err(err));
    }
  }

  fn send_batch(fd: RawFd, hdr_li: &[MsghdrX]) -> Option<IoResult<usize>> {
    loop {
      // SAFETY: `hdr_li` holds `hdr_li.len()` initialized headers with live
      // iovecs and destination addresses, and `fd` is a live socket.
      let n = unsafe {
        sendmmsg(
          fd,
          hdr_li.as_ptr().cast_mut().cast(),
          hdr_li.len() as c_uint,
          mmsg_flag(MSG_DONTWAIT | libc::MSG_NOSIGNAL),
        )
      };
      if n >= 0 {
        return Some(Ok(n as usize));
      }
      let err = IoError::from(io::Error::last_os_error());
      if interrupted(&err) {
        continue;
      }
      if would_block(&err) {
        return None;
      }
      if err.raw_os_error() == Some(ENOSYS) {
        return send_msg_loop::<Self>(fd, hdr_li);
      }
      return Some(Err(err));
    }
  }
}

impl UdpDriver for EpollDriver {
  fn udp_bind(&self, sock: &EpollSock, addr: SocketAddr) -> IoResult<()> {
    udp_bind(self, &sock.0, addr)
  }

  fn udp_connect(&self, sock: &EpollSock, addr: SocketAddr) -> IoResult<()> {
    udp_connect(self, &sock.0, addr)
  }

  fn udp_local_addr(&self, sock: &EpollSock) -> IoResult<SocketAddr> {
    udp_local_addr(self, &sock.0)
  }

  fn set_gro(&self, sock: &EpollSock, enabled: bool) -> IoResult<()> {
    set_gro(self, &sock.0, enabled)
  }

  fn gso_max_seg(&self, sock: &EpollSock) -> u16 {
    gso_max_seg(self, &sock.0)
  }

  fn set_tos_ecn(&self, sock: &EpollSock, tos: u8) -> IoResult<()> {
    set_tos_ecn(self, &sock.0, tos)
  }

  fn set_ttl(&self, sock: &EpollSock, ttl: u32) -> IoResult<()> {
    set_ttl(self, &sock.0, ttl)
  }

  fn dont_frag_ok(&self, sock: &EpollSock) -> bool {
    dont_frag_ok(self, &sock.0)
  }

  fn udp_recv_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, B> {
    udp_recv_from(self, &sock.0, buf)
  }

  fn udp_recv_meta_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
  ) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, B> {
    udp_recv_meta_from(self, &sock.0, buf)
  }

  fn udp_send_to<'a, B: IoBuf>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_send_to(self, &sock.0, buf, addr)
  }

  fn udp_send_connected<'a, B: IoBuf>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_send_connected(self, &sock.0, buf)
  }

  fn try_send_connected(&self, sock: &EpollSock, buf: &[u8]) -> Option<IoResult<usize>> {
    try_send_connected(self, &sock.0, buf)
  }

  fn udp_recv_batch<'a, B: UdpBatchMut>(
    &'a self,
    sock: &'a EpollSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_recv_batch(self, &sock.0, batch)
  }

  fn udp_send_batch<'a, B: UdpBatch>(
    &'a self,
    sock: &'a EpollSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_send_batch(self, &sock.0, batch)
  }

  fn udp_send_gso<'a, B: IoBuf>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_send_gso(self, &sock.0, buf, addr, seg_size)
  }

  fn try_recv_from(
    &self,
    sock: &EpollSock,
    buf: &mut [u8],
  ) -> Option<IoResult<(usize, SocketAddr)>> {
    try_recv_from(self, &sock.0, buf)
  }

  fn try_send_to(&self, sock: &EpollSock, buf: &[u8], addr: SocketAddr) -> Option<IoResult<usize>> {
    try_send_to(self, &sock.0, buf, addr)
  }

  fn try_recv_batch(
    &self,
    sock: &EpollSock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    try_recv_batch(self, &sock.0, buf_li, meta_li)
  }

  fn try_send_batch(
    &self,
    sock: &EpollSock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    try_send_batch(self, &sock.0, pkt_li, addr_li)
  }

  fn try_send_gso(
    &self,
    sock: &EpollSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    try_send_gso(self, &sock.0, seg_li, addr, seg_size)
  }
}
