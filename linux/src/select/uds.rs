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
    forward_pair!(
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
    forward_pair!(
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
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.uds_bind(path).map(LinuxSock::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver.uds_bind(path).map(LinuxSock::Poll),
    }
  }

  fn uds_listen(&self, sock: &Self::Sock, backlog: i32) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.uds_listen(sock, backlog),
      Err(foreign_handle())
    )
  }

  async fn uds_accept_unbound(&self, listener: &Self::Sock) -> IoResult<Self::UnboundSock> {
    match (self, listener) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxSock::Uring(sock)) => driver
        .uds_accept_unbound(sock)
        .await
        .map(UnboundSock::Uring),
      #[cfg(feature = "poll")]
      (Self::Poll(driver), LinuxSock::Poll(sock)) => {
        driver.uds_accept_unbound(sock).await.map(UnboundSock::Poll)
      }
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }

  async fn uds_connect<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<Self::Sock> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.uds_connect(path).await.map(LinuxSock::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver.uds_connect(path).await.map(LinuxSock::Poll),
    }
  }

  async fn uds_recv<B: IoBufMut>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.uds_recv(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn uds_send<B: IoBuf>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.uds_send(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn uds_shutdown(&self, sock: &Self::Sock, how: Shutdown) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.uds_shutdown(sock, how).await,
      Err(foreign_handle())
    )
  }
}
