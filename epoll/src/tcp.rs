#![cfg(all(target_os = "linux", feature = "tcp"))]

//! Linux TCP primitives on top of the shared readiness engine.
//!
//! The shared engine owns the retry policy, the managed receive and every
//! scatter/gather path. This module only forwards the `TcpDriver` calls and
//! supplies the Linux scatter/gather send, which folds `MSG_NOSIGNAL` into a
//! `sendmsg` instead of relying on a per-descriptor signal policy.

use std::{future::Future, mem::zeroed, net::SocketAddr, os::fd::RawFd};

use hio_buf::{ManagedBuf, ManagedBufPool};
use hio_reactor::tcp::{
  StreamVecHost, tcp_accept_unbound, tcp_bind, tcp_connect, tcp_connect_with, tcp_listen,
  tcp_local_addr, tcp_peer_addr, tcp_recv, tcp_recv_managed, tcp_recv_vec, tcp_send,
  tcp_send_plain, tcp_send_vec, tcp_set_nodelay, tcp_shutdown,
};
use hio_trait::{
  BufResult, IoBuf, IoBufMut, IoResult, IoSliceRaw, IoVecBuf, IoVecBufMut, Shutdown, TcpDriver,
};
use libc::{MSG_NOSIGNAL, iovec, msghdr, sendmsg};

use crate::{
  epoll::EpollDriver,
  net::{EpollSock, UnboundSock},
};

/// Accepts one connection and wraps the shared handle in the public type.
async fn accept_unbound<'a>(
  driver: &'a EpollDriver,
  listener: &'a EpollSock,
) -> IoResult<(UnboundSock, SocketAddr)> {
  let (unbound, peer) = tcp_accept_unbound(driver, &listener.0).await?;
  Ok((UnboundSock(unbound), peer))
}

impl TcpDriver for EpollDriver {
  fn tcp_bind(&self, sock: &EpollSock, addr: SocketAddr) -> IoResult<()> {
    tcp_bind(self, &sock.0, addr)
  }

  fn tcp_listen(&self, sock: &EpollSock, backlog: i32) -> IoResult<()> {
    tcp_listen(self, &sock.0, backlog)
  }

  fn tcp_local_addr(&self, sock: &EpollSock) -> IoResult<SocketAddr> {
    tcp_local_addr(self, &sock.0)
  }

  fn tcp_peer_addr(&self, sock: &EpollSock) -> IoResult<SocketAddr> {
    tcp_peer_addr(self, &sock.0)
  }

  fn tcp_set_nodelay(&self, sock: &EpollSock, nodelay: bool) -> IoResult<()> {
    tcp_set_nodelay(self, &sock.0, nodelay)
  }

  fn tcp_accept_unbound<'a>(
    &'a self,
    listener: &'a EpollSock,
  ) -> impl Future<Output = IoResult<(UnboundSock, SocketAddr)>> + use<'a> {
    accept_unbound(self, listener)
  }

  fn tcp_connect<'a>(
    &'a self,
    sock: &'a EpollSock,
    addr: SocketAddr,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    tcp_connect(self, &sock.0, addr)
  }

  fn tcp_connect_with<'a, B: IoBuf>(
    &'a self,
    sock: &'a EpollSock,
    addr: SocketAddr,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    // Linux has no `connectx`: the handshake goes through `connect` and the
    // payload through the ordinary send path, so the first write follows the
    // established connection instead of riding the SYN.
    tcp_connect_with(self, &sock.0, addr, buf)
  }

  fn tcp_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    tcp_recv(self, &sock.0, buf)
  }

  async fn tcp_recv_managed<'a>(
    &'a self,
    sock: &'a EpollSock,
    pool: &'a ManagedBufPool,
  ) -> IoResult<ManagedBuf> {
    tcp_recv_managed(self, &sock.0, pool).await
  }

  fn tcp_recv_vec<'a, B: IoVecBufMut>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    tcp_recv_vec(self, &sock.0, buf)
  }

  fn tcp_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    tcp_send(self, &sock.0, buf)
  }

  fn tcp_send_zc<'a, B: IoBuf>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    // No completion engine here: the trait contract degrades to a plain send.
    tcp_send_plain(self, &sock.0, buf)
  }

  fn tcp_send_vec<'a, B: IoVecBuf>(
    &'a self,
    sock: &'a EpollSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    tcp_send_vec(self, &sock.0, buf)
  }

  fn tcp_shutdown<'a>(
    &'a self,
    sock: &'a EpollSock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    tcp_shutdown(self, &sock.0, how)
  }
}

impl StreamVecHost for EpollDriver {
  fn send_vec(fd: RawFd, iov: &[IoSliceRaw]) -> isize {
    // SAFETY: `msghdr` is plain integer and pointer data with no invalid bit
    // patterns, so an all-zero value is a valid empty message. The zeroing also
    // covers the private padding fields of musl targets.
    let mut msg: msghdr = unsafe { zeroed() };
    msg.msg_iov = iov.as_ptr().cast_mut().cast::<iovec>();
    msg.msg_iovlen = iov.len() as _;
    // SAFETY: `iov` names as many entries as `msg_iovlen`, each pointing at
    // readable storage the caller keeps alive for the whole call, and `fd` is a
    // live connected socket.
    unsafe { sendmsg(fd, &raw const msg, MSG_NOSIGNAL) as isize }
  }
}
