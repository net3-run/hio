//! Datagram socket with a fixed peer.

use core::ops::Deref;
use std::{
  fmt::{self, Debug, Formatter},
  net::SocketAddr,
  rc::Rc,
};

use hio_trait::{AsDriverSock, BufResult, IoBuf, IoBufMut, IoResult, UdpDriver};

use super::UdpSock;
use crate::error::Result;

/// Datagram socket with a fixed peer.
///
/// The wrapper saves the address argument on every call and matches the shape a
/// multiplexed path uses: one connected socket per link, so the kernel may take
/// the connected-datagram fast path.
pub struct ConnectedUdp<D: UdpDriver> {
  /// Socket that owns the connected handle.
  sock: UdpSock<D>,
  /// Fixed peer of the connection.
  peer: SocketAddr,
}

impl<D: UdpDriver> ConnectedUdp<D> {
  /// Wraps a connected socket around its peer address.
  #[inline]
  pub(super) fn new(sock: UdpSock<D>, peer: SocketAddr) -> Self {
    Self { sock, peer }
  }

  /// Sends one datagram to the peer.
  ///
  /// # Errors
  ///
  /// Returns the transport failure beside the untouched buffer.
  #[inline]
  pub async fn send<B: IoBuf>(&self, buf: B) -> BufResult<usize, B> {
    self.sock.send_connected(buf).await
  }

  /// Receives one datagram together with its source address.
  ///
  /// # Errors
  ///
  /// Returns the transport failure beside the untouched buffer.
  #[inline]
  pub async fn recv<B: IoBufMut>(&self, buf: B) -> BufResult<(usize, SocketAddr), B> {
    self.sock.recv_from(buf).await
  }

  /// Tries one send without waiting.
  #[inline]
  pub fn try_send(&self, buf: &[u8]) -> Option<IoResult<usize>> {
    self.sock.try_send_connected(buf)
  }

  /// Tries one receive without waiting.
  #[inline]
  pub fn try_recv(&self, buf: &mut [u8]) -> Option<IoResult<(usize, SocketAddr)>> {
    self.sock.try_recv_from(buf)
  }

  /// Sends `buf` as consecutive `seg_size`-byte segments to the peer.
  ///
  /// # Errors
  ///
  /// Returns [`crate::UdpError::InvalidSegSize`] beside the untouched buffer
  /// when `seg_size` is zero, and the transport failure otherwise.
  #[inline]
  pub async fn send_gso<B: IoBuf>(&self, buf: B, seg_size: u16) -> (Result<usize>, B) {
    self.sock.send_gso(buf, self.peer, seg_size).await
  }

  /// Tries one coalesced send to the peer without waiting.
  ///
  /// `None` means the socket could not take the segments without waiting.
  #[inline]
  pub fn try_send_gso(&self, buf: &[u8], seg_size: u16) -> Option<Result<usize>> {
    self.sock.try_send_gso(buf, self.peer, seg_size)
  }

  /// Fixed peer of the connection.
  #[inline]
  pub fn peer_addr(&self) -> SocketAddr {
    self.peer
  }

  /// Returns the underlying bound socket, keeping the connection in place.
  #[inline]
  pub fn into_sock(self) -> UdpSock<D> {
    self.sock
  }

  /// Closes the handle and waits for the completion.
  ///
  /// # Errors
  ///
  /// Reports a failed close; the handle is released either way.
  #[inline]
  pub async fn close(self) -> IoResult<()> {
    self.sock.close().await
  }
}

/// Borrows the connected socket as its plain bound socket.
///
/// Every operation that does not depend on the fixed peer is reached through
/// this view, so the wrapper adds only its own send paths and does not repeat
/// the tuning, address and batch methods of [`UdpSock`].
impl<D: UdpDriver> Deref for ConnectedUdp<D> {
  type Target = UdpSock<D>;

  #[inline]
  fn deref(&self) -> &Self::Target {
    &self.sock
  }
}

impl<D: UdpDriver> Debug for ConnectedUdp<D> {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("ConnectedUdp")
      .field("peer", &self.peer)
      .finish_non_exhaustive()
  }
}

impl<D: UdpDriver> AsDriverSock<D> for ConnectedUdp<D> {
  #[inline]
  fn driver(&self) -> &Rc<D> {
    AsDriverSock::driver(&self.sock)
  }

  #[inline]
  fn driver_sock(&self) -> &D::Sock {
    AsDriverSock::driver_sock(&self.sock)
  }
}
