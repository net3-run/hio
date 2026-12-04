//! Unix-domain-socket driver over the two Linux backends.

use std::os::fd::RawFd;

use hio_trait::{
  BufResult, IoBuf, IoBufMut, IoResult, PathView, Shutdown, UdsDriver, UdsHandlePassDriver,
};

#[cfg(all(feature = "uring", feature = "poll"))]
use super::foreign_handle;
use super::{LinuxDriver, LinuxSock, UnboundSock};

impl UdsHandlePassDriver for LinuxDriver {
  type RawHandle = RawFd;

  async fn uds_send_with_handle<B: IoBuf>(
    &self,
    sock: &Self::Sock,
    buf: B,
    handle_li: &[Self::RawHandle],
  ) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.uds_send_with_handle(sock, buf, handle_li).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn uds_recv_with_handle<B: IoBufMut>(
    &self,
    sock: &Self::Sock,
    buf: B,
    out_handle_li: &mut Vec<Self::RawHandle>,
  ) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.uds_recv_with_handle(sock, buf, out_handle_li).await,
      (Err(foreign_handle()), buf)
    )
  }
}

impl UdsDriver for LinuxDriver {
  fn uds_bind(&self, path: PathView<'_>) -> IoResult<Self::Sock> {
    forward_map!(self, LinuxSock, |driver| driver.uds_bind(path))
  }

  fn uds_listen(&self, sock: &Self::Sock, backlog: i32) -> IoResult<()> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .uds_listen(sock, backlog))
  }

  async fn uds_accept_unbound(&self, listener: &Self::Sock) -> IoResult<Self::UnboundSock> {
    forward_pair_map!(self, listener, LinuxSock, UnboundSock, |driver, sock| {
      driver.uds_accept_unbound(sock).await
    })
  }

  async fn uds_connect<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<Self::Sock> {
    forward_map!(self, LinuxSock, |driver| driver.uds_connect(path).await)
  }

  async fn uds_recv<B: IoBufMut>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.uds_recv(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn uds_send<B: IoBuf>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair_or!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.uds_send(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn uds_shutdown(&self, sock: &Self::Sock, how: Shutdown) -> IoResult<()> {
    forward_pair!(self, sock, LinuxSock, |driver, sock| driver
      .uds_shutdown(sock, how)
      .await)
  }
}
