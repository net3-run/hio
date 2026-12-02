//! Stream-socket driver over the two Linux backends.

use std::net::SocketAddr;

#[cfg(feature = "fs")]
use hio_trait::SendFileDriver;
use hio_trait::{BufResult, IoBuf, IoBufMut, IoResult, IoVecBuf, IoVecBufMut, Shutdown, TcpDriver};

#[cfg(feature = "fs")]
use super::LinuxFile;
#[cfg(all(feature = "uring", feature = "poll"))]
use super::foreign_handle;
use super::{LinuxBufPool, LinuxDriver, LinuxManagedBuf, LinuxSock, UnboundSock};

impl TcpDriver for LinuxDriver {
  fn tcp_bind(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .tcp_bind(sock, addr))
  }

  fn tcp_listen(&self, sock: &Self::Sock, backlog: i32) -> IoResult<()> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .tcp_listen(sock, backlog))
  }

  fn tcp_local_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .tcp_local_addr(sock))
  }

  fn tcp_peer_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .tcp_peer_addr(sock))
  }

  fn tcp_set_nodelay(&self, sock: &Self::Sock, nodelay: bool) -> IoResult<()> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .tcp_set_nodelay(sock, nodelay))
  }

  async fn tcp_accept_unbound(
    &self,
    listener: &Self::Sock,
  ) -> IoResult<(Self::UnboundSock, SocketAddr)> {
    match (self, listener) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxSock::Uring(sock)) => driver
        .tcp_accept_unbound(sock)
        .await
        .map(|(unbound, addr)| (UnboundSock::Uring(unbound), addr)),
      #[cfg(feature = "poll")]
      (Self::Poll(driver), LinuxSock::Poll(sock)) => driver
        .tcp_accept_unbound(sock)
        .await
        .map(|(unbound, addr)| (UnboundSock::Poll(unbound), addr)),
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }

  async fn tcp_connect(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .tcp_connect(sock, addr)
      .await)
  }

  async fn tcp_connect_with<B: IoBuf>(
    &self,
    sock: &Self::Sock,
    addr: SocketAddr,
    buf: B,
  ) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.tcp_connect_with(sock, addr, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn tcp_recv<B: IoBufMut>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.tcp_recv(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn tcp_recv_managed(
    &self,
    sock: &Self::Sock,
    pool: &Self::BufPool,
  ) -> IoResult<Self::ManagedBuf> {
    forward_triple_map!(
      self,
      sock,
      LinuxSock,
      pool,
      LinuxBufPool,
      LinuxManagedBuf,
      |driver, sock, pool| driver.tcp_recv_managed(sock, pool).await
    )
  }

  async fn tcp_recv_vec<B: IoVecBufMut>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.tcp_recv_vec(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn tcp_send<B: IoBuf>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.tcp_send(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn tcp_send_zc<B: IoBuf>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.tcp_send_zc(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn tcp_send_vec<B: IoVecBuf>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.tcp_send_vec(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn tcp_shutdown(&self, sock: &Self::Sock, how: Shutdown) -> IoResult<()> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .tcp_shutdown(sock, how)
      .await)
  }

  async fn tcp_readable<'a>(&'a self, sock: &'a Self::Sock) -> IoResult<()> {
    match (self, sock) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxSock::Uring(sock)) => driver.tcp_readable(sock).await,
      #[cfg(feature = "poll")]
      (Self::Poll(driver), LinuxSock::Poll(sock)) => driver.tcp_readable(sock).await,
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }
}

#[cfg(feature = "fs")]
impl SendFileDriver for LinuxDriver {
  async fn send_file_raw(
    &self,
    file: &Self::File,
    sock: &Self::Sock,
    off: u64,
    len: u64,
  ) -> IoResult<u64> {
    forward_triple!(
      self,
      file,
      LinuxFile,
      sock,
      LinuxSock,
      |driver, file, sock| driver.send_file_raw(file, sock, off, len).await
    )
  }
}
