//! Datagram-socket driver over the two Linux backends.

use std::net::SocketAddr;

use hio_trait::{
  BufResult, IoBuf, IoBufMut, IoResult, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta,
};

#[cfg(all(feature = "uring", feature = "poll"))]
use super::foreign_handle;
use super::{LinuxBufPool, LinuxDriver, LinuxManagedBuf, LinuxSock};

impl UdpDriver for LinuxDriver {
  fn udp_bind(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_bind(sock, addr),
      Err(foreign_handle())
    )
  }

  fn udp_connect(&self, sock: &Self::Sock, addr: SocketAddr) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_connect(sock, addr),
      Err(foreign_handle())
    )
  }

  fn udp_local_addr(&self, sock: &Self::Sock) -> IoResult<SocketAddr> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_local_addr(sock),
      Err(foreign_handle())
    )
  }

  fn set_gro(&self, sock: &Self::Sock, enabled: bool) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.set_gro(sock, enabled),
      Err(foreign_handle())
    )
  }

  /// A handle of the other backend answers the neutral default `1`: it names
  /// no segmentation support, which is the only answer a caller can act on
  /// without knowing the loop that owns the socket.
  fn gso_max_seg(&self, sock: &Self::Sock) -> u16 {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.gso_max_seg(sock),
      1
    )
  }

  fn set_tos_ecn(&self, sock: &Self::Sock, tos: u8) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.set_tos_ecn(sock, tos),
      Err(foreign_handle())
    )
  }

  fn set_ttl(&self, sock: &Self::Sock, ttl: u32) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.set_ttl(sock, ttl),
      Err(foreign_handle())
    )
  }

  /// A handle of the other backend answers the conservative default `false`,
  /// so a caller never assumes datagram semantics the owning loop cannot
  /// confirm.
  fn dont_frag_ok(&self, sock: &Self::Sock) -> bool {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.dont_frag_ok(sock),
      false
    )
  }

  async fn udp_recv_from<B: IoBufMut>(
    &self,
    sock: &Self::Sock,
    buf: B,
  ) -> BufResult<(usize, SocketAddr), B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_recv_from(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn udp_recv_meta_from<B: IoBufMut>(
    &self,
    sock: &Self::Sock,
    buf: B,
  ) -> BufResult<UdpPktMeta, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_recv_meta_from(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  /// Forwards to the owning loop, which reaches the multishot `recvmsg` entry
  /// of the completion backend and the single-shot receive of the readiness one.
  async fn udp_recv_managed_from(
    &self,
    sock: &Self::Sock,
    pool: &Self::BufPool,
  ) -> IoResult<(UdpPktMeta, Self::ManagedBuf)>
  where
    Self::ManagedBuf: IoBufMut,
  {
    match (self, sock, pool) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxSock::Uring(sock), LinuxBufPool::Uring(pool)) => driver
        .udp_recv_managed_from(sock, pool)
        .await
        .map(|(meta, buf)| (meta, LinuxManagedBuf::Uring(buf))),
      #[cfg(feature = "poll")]
      (Self::Poll(driver), LinuxSock::Poll(sock), LinuxBufPool::Poll(pool)) => driver
        .udp_recv_managed_from(sock, pool)
        .await
        .map(|(meta, buf)| (meta, LinuxManagedBuf::Poll(buf))),
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }

  async fn udp_send_to<B: IoBuf>(
    &self,
    sock: &Self::Sock,
    buf: B,
    addr: SocketAddr,
  ) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_send_to(sock, buf, addr).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn udp_send_connected<B: IoBuf>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_send_connected(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  fn try_send_connected(&self, sock: &Self::Sock, buf: &[u8]) -> Option<IoResult<usize>> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.try_send_connected(sock, buf),
      Some(Err(foreign_handle()))
    )
  }

  async fn udp_recv_batch<B: UdpBatchMut>(
    &self,
    sock: &Self::Sock,
    batch: B,
  ) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_recv_batch(sock, batch).await,
      (Err(foreign_handle()), batch)
    )
  }

  async fn udp_send_batch<B: UdpBatch>(&self, sock: &Self::Sock, batch: B) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_send_batch(sock, batch).await,
      (Err(foreign_handle()), batch)
    )
  }

  async fn udp_send_gso<B: IoBuf>(
    &self,
    sock: &Self::Sock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_send_gso(sock, buf, addr, seg_size).await,
      (Err(foreign_handle()), buf)
    )
  }

  fn try_recv_from(
    &self,
    sock: &Self::Sock,
    buf: &mut [u8],
  ) -> Option<IoResult<(usize, SocketAddr)>> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.try_recv_from(sock, buf),
      Some(Err(foreign_handle()))
    )
  }

  fn try_send_to(
    &self,
    sock: &Self::Sock,
    buf: &[u8],
    addr: SocketAddr,
  ) -> Option<IoResult<usize>> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.try_send_to(sock, buf, addr),
      Some(Err(foreign_handle()))
    )
  }

  fn try_recv_batch(
    &self,
    sock: &Self::Sock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.try_recv_batch(sock, buf_li, meta_li),
      Some(Err(foreign_handle()))
    )
  }

  fn try_send_batch(
    &self,
    sock: &Self::Sock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.try_send_batch(sock, pkt_li, addr_li),
      Some(Err(foreign_handle()))
    )
  }

  fn try_send_gso(
    &self,
    sock: &Self::Sock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.try_send_gso(sock, seg_li, addr, seg_size),
      Some(Err(foreign_handle()))
    )
  }
}
