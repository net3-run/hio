//! Stream retry taken after a truncated or trimmed datagram.

use core::future::{Future, ready};
use std::net::SocketAddr;

use hio_buf::{LocalBufMut, ReadRentExt, WriteRentExt};
use hio_exec::timeout;
use hio_net::{OwnedSock, SockOpt};
use hio_trait::{
  AsyncReadRent, AsyncWriteRent, BufResult, Clock, Domain, ErrorKind, IoBuf, IoBufMut, IoError,
  IoResult, IoVecBuf, IoVecBufMut, Shutdown, SockType, TcpDriver, UdpDriver,
};

use super::{FastLookup, Lookup, Resolver, one_addr, reply_to_lookup};
use crate::{
  AddrList,
  cache::{Leg, QueryKey},
  codec::{MAX_PKT_LEN, QType, decode_reply, encode_query},
  error::{DnsError, Result},
};

/// TCP failures another server or round cannot fix.
fn terminal_tcp(err: &DnsError) -> bool {
  matches!(err, DnsError::NxDomain | DnsError::NoRecord)
}

impl<D: UdpDriver + TcpDriver, C: Clock + 'static> Resolver<D, C> {
  /// Resolves `host`, retrying over TCP when the UDP reply is truncated.
  ///
  /// This is the variant to use with a dual-protocol driver: RFC 1035 lets a
  /// server truncate a datagram that does not fit the UDP limit, and the full
  /// answer is then only reachable over the stream transport. A kernel that
  /// trims an oversized datagram to its own buffer size (a 1232-byte reply is
  /// common on macOS) leaves no `TC` bit to observe, so a reply that no longer
  /// parses retries over the stream transport for the same reason.
  ///
  /// # Errors
  ///
  /// Propagates the errors of [`Resolver::resolve`] and the TCP exchange.
  ///
  /// # Panics
  ///
  /// Polling the returned future panics when a network attempt is needed and no
  /// core context is entered.
  pub async fn resolve_auto(&self, host: &str, qtype: QType) -> Result<AddrList> {
    if let Some(addr) = self.host_map_one(host, qtype) {
      return Ok(one_addr(addr));
    }
    let key = match self.resolve_fast(host, qtype)? {
      FastLookup::List(addr_li) => return Ok(addr_li),
      FastLookup::Shared(addr_li) => return Ok(addr_li.as_ref().clone()),
      FastLookup::Miss(key) => key,
    };
    match self.lookup_udp_key(key.clone()).await {
      Err(DnsError::Truncated | DnsError::MalformedPkt) => self.lookup_tcp_key(key).await,
      other => other,
    }
  }

  /// Runs the TCP leg of [`Resolver::resolve_auto`] through the same cache.
  async fn lookup_tcp_key(&self, key: QueryKey) -> Result<AddrList> {
    self
      .lookup_with(
        key,
        Leg::Tcp,
        |key| async move { self.query_tcp(&key).await },
      )
      .await
  }

  /// Tries every name server over a length-prefixed TCP stream.
  async fn query_tcp(&self, key: &QueryKey) -> Result<Lookup> {
    self
      .retry_nameserver(
        |nameserver| self.query_tcp_once(key, nameserver),
        terminal_tcp,
      )
      .await
  }

  /// Opens one stream, sends the framed question and reads the framed reply.
  async fn query_tcp_once(&self, key: &QueryKey, nameserver: SocketAddr) -> Result<Lookup> {
    let driver = self.inner.core.driver();
    let unbound = self.inner.core.open_unbound(
      Domain::from_addr(nameserver),
      SockType::Stream,
      &SockOpt::new(),
    )?;
    // The owned wrapper closes the stream on a failed, timed-out or cancelled
    // exchange.
    let sock = OwnedSock::new(self.inner.core.clone(), unbound.adopt(driver)?);
    let mut pkt = [0u8; MAX_PKT_LEN];
    let id = self.next_id();
    let len = encode_query(&mut pkt, id, key.host(), key.qtype())?;
    let pkt_len = u16::try_from(len).map_err(|_| DnsError::InvalidName)?;
    // The length prefix and the question are staged straight into the buffer
    // that is handed to the driver, so the frame is copied once instead of
    // being built in a vector and copied again into a rented buffer.
    let mut frame = LocalBufMut::with_cap(len + 2);
    frame.put_slice(&pkt_len.to_be_bytes());
    frame.put_slice(&pkt[..len]);
    let frame = frame.freeze();
    let exchange = async {
      driver.tcp_connect(sock.sock(), nameserver).await?;
      let mut io = SockIo {
        driver,
        sock: sock.sock(),
      };
      io.write_all(frame).await.0?;
      let (res, size) = io.read_exact(LocalBufMut::with_cap(2)).await;
      res?;
      let Ok([hi, lo]) = <[u8; 2]>::try_from(size.as_slice()) else {
        return Err(IoError::new(ErrorKind::InvalidData));
      };
      let msg_len = usize::from(u16::from_be_bytes([hi, lo]));
      let (res, msg) = io.read_exact(LocalBufMut::with_cap(msg_len)).await;
      res?;
      IoResult::Ok((msg, msg_len))
    };
    let (msg, msg_len) = match timeout(self.inner.cfg.timeout, exchange).await {
      Ok(out) => out?,
      Err(_elapsed) => return Err(DnsError::Timeout),
    };
    reply_to_lookup(decode_reply(&msg.as_slice()[..msg_len], id, key.qtype())?)
  }
}

/// Borrowed stream adapted to the buffer rent traits of [`hio_buf`].
///
/// A resolver holds its driver behind a shared reference, while the rented
/// read/write loops take `&mut self`. The adapter wraps the driver pair into a
/// single mutable value, so [`ReadRentExt`] and [`WriteRentExt`] drive the
/// length-prefixed exchange instead of a hand-written loop.
struct SockIo<'a, D: TcpDriver> {
  /// Driver that owns the stream.
  driver: &'a D,
  /// Connected stream handle.
  sock: &'a D::Sock,
}

impl<'x, D: TcpDriver> AsyncReadRent for SockIo<'x, D> {
  fn read<'a, B: IoBufMut>(
    &'a mut self,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, 'x, D, B> {
    let driver: &'a D = self.driver;
    let sock: &'a D::Sock = self.sock;
    driver.tcp_recv(sock, buf)
  }

  fn read_vec<'a, B: IoVecBufMut>(
    &'a mut self,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, 'x, D, B> {
    let driver: &'a D = self.driver;
    let sock: &'a D::Sock = self.sock;
    driver.tcp_recv_vec(sock, buf)
  }
}

impl<'x, D: TcpDriver> AsyncWriteRent for SockIo<'x, D> {
  fn write<'a, B: IoBuf>(
    &'a mut self,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, 'x, D, B> {
    let driver: &'a D = self.driver;
    let sock: &'a D::Sock = self.sock;
    driver.tcp_send(sock, buf)
  }

  fn write_vec<'a, B: IoVecBuf>(
    &'a mut self,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, 'x, D, B> {
    let driver: &'a D = self.driver;
    let sock: &'a D::Sock = self.sock;
    driver.tcp_send_vec(sock, buf)
  }

  fn flush<'a>(&'a mut self) -> impl Future<Output = IoResult<()>> + use<'a, 'x, D> {
    // Every send is submitted by `tcp_send`, so the stream never holds a
    // userspace buffer to flush.
    ready(Ok(()))
  }

  fn shutdown<'a>(&'a mut self) -> impl Future<Output = IoResult<()>> + use<'a, 'x, D> {
    let driver: &'a D = self.driver;
    let sock: &'a D::Sock = self.sock;
    driver.tcp_shutdown(sock, Shutdown::Write)
  }
}
