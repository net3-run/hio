//! Datagram transport of the resolver.

use std::{
  mem,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

use hio_buf::{LocalBuf, LocalBufMut};
use hio_exec::timeout;
use hio_net::{SockDropGuard, SockOpt};
use hio_trait::{Clock, Domain, SockType, UdpDriver};

use super::{Lookup, Resolver, reply_to_lookup};
use crate::{
  cache::QueryKey,
  codec::{MAX_PKT_LEN, QType, decode_reply, decode_txt_li, encode_query},
  conf::normalize_name_into,
  error::{DnsError, Result},
};

/// Idle datagram sockets kept per name server before extra ones are dropped.
const UDP_IDLE_MAX: usize = 4;

/// One in this many released sockets is closed so the source port rotates.
const UDP_PORT_ROTATE_SCALE: u8 = 8;

/// Stale datagrams one released socket may drain before it is parked.
///
/// A drained socket holds no reply of an earlier exchange, so a later query
/// cannot mistake a late datagram whose transaction identifier happened to
/// collide for its own answer. The bound keeps a peer that floods the source
/// port from stalling the resolver on the return path.
const UDP_DRAIN_MAX: usize = 8;

/// UDP failures another server or round cannot fix.
fn terminal_udp(err: &DnsError) -> bool {
  matches!(
    err,
    DnsError::Truncated | DnsError::NxDomain | DnsError::NoRecord
  )
}

impl<D: UdpDriver, C: Clock + 'static> Resolver<D, C> {
  /// Runs one query against every configured name server and retry round.
  pub(super) async fn query_udp(&self, key: &QueryKey) -> Result<Lookup> {
    self
      .retry_nameserver(
        |nameserver| self.query_udp_once(key, nameserver),
        terminal_udp,
      )
      .await
  }

  /// Resolves the TXT records of `host`.
  ///
  /// TXT answers are not address answers, so they bypass the address cache and
  /// are never stored; the caller receives every chunk of every record.
  /// Concurrent TXT lookups are not coalesced.
  ///
  /// # Errors
  ///
  /// Returns [`DnsError::InvalidName`] for a malformed name, the negative and
  /// truncation outcomes of a UDP attempt, and [`DnsError::Timeout`] when every
  /// attempt expires.
  pub async fn resolve_txt(&self, host: &str) -> Result<Vec<String>> {
    let norm = normalize_name_into(host).ok_or(DnsError::InvalidName)?;
    let key = QueryKey::from_normalized(norm.name.as_ref(), QType::Txt);
    self
      .retry_nameserver(
        |nameserver| self.query_txt_once(&key, nameserver),
        terminal_udp,
      )
      .await
  }

  /// Sends one TXT question to `nameserver` and parses one reply.
  async fn query_txt_once(&self, key: &QueryKey, nameserver: SocketAddr) -> Result<Vec<String>> {
    let id = self.next_id();
    let (buf, n) = self.query_udp_exchange(key, nameserver, id).await?;
    let reply = decode_txt_li(&buf.as_slice()[..n], id)?;
    if reply.truncated {
      return Err(DnsError::Truncated);
    }
    if reply.txt_li.is_empty() {
      return Err(DnsError::NoRecord);
    }
    Ok(reply.txt_li)
  }

  /// Leases a datagram socket bound for `nameserver`.
  ///
  /// An idle socket of the same name server is reused, so a steady query rate
  /// pays neither a socket nor a bind syscall per lookup.
  fn lease_udp(&self, nameserver: SocketAddr) -> Result<SockDropGuard<D>> {
    if let Some(sock) = self
      .inner
      .udp_idle
      .borrow_mut()
      .get_mut(&nameserver)
      .and_then(Vec::pop)
    {
      return Ok(sock);
    }
    let driver = self.inner.core.driver();
    let unbound = self.inner.core.open_unbound(
      Domain::from_addr(nameserver),
      SockType::Dgram,
      &SockOpt::new(),
    )?;
    let sock = SockDropGuard::new(self.inner.core.clone(), unbound.adopt(driver)?);
    let wildcard = match nameserver {
      SocketAddr::V4(_) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
      SocketAddr::V6(_) => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
    };
    driver.udp_bind(sock.sock(), SocketAddr::new(wildcard, 0))?;
    Ok(sock)
  }

  /// Returns a socket for `nameserver` to the idle pool.
  ///
  /// One socket in [`UDP_PORT_ROTATE_SCALE`] is closed instead of parked, so
  /// the ephemeral source port rotates and an off-path attacker cannot assume
  /// one fixed port for the lifetime of the resolver.
  ///
  /// A parked socket is first drained of every datagram still queued: the reply
  /// of this exchange may be duplicated on the wire, and a late datagram whose
  /// transaction identifier collides with the next query's would otherwise be
  /// accepted as its answer. The socket is dropped instead of parked when the
  /// drain reports a hard error.
  fn release_udp(&self, nameserver: SocketAddr, sock: SockDropGuard<D>) {
    if self
      .inner
      .rng
      .borrow_mut()
      .u8(..)
      .is_multiple_of(UDP_PORT_ROTATE_SCALE)
    {
      return;
    }
    let driver = self.inner.core.driver();
    let mut scratch = [0u8; MAX_PKT_LEN];
    for _ in 0..UDP_DRAIN_MAX {
      match driver.try_recv_from(sock.sock(), &mut scratch) {
        None => break,
        Some(Ok(_)) => {}
        Some(Err(_)) => return,
      }
    }
    let mut pool = self.inner.udp_idle.borrow_mut();
    let idle = pool.entry(nameserver).or_default();
    if idle.len() < UDP_IDLE_MAX {
      idle.push(sock);
    }
  }

  /// Sends one question to `nameserver` and returns the matching reply buffer.
  ///
  /// The socket is leased from the per-server idle pool and the receive buffer
  /// is reused across stray datagrams, so the caller decodes the reply in place
  /// without allocating a socket or a fresh block per attempt.
  async fn query_udp_exchange(
    &self,
    key: &QueryKey,
    nameserver: SocketAddr,
    id: u16,
  ) -> Result<(LocalBufMut, usize)> {
    let driver = self.inner.core.driver();
    // The guard closes the socket if an error or a cancelled attempt prevents
    // it from returning to the pool.
    let sock = self.lease_udp(nameserver)?;
    let mut pkt = [0u8; MAX_PKT_LEN];
    let len = encode_query(&mut pkt, id, key.host(), key.qtype())?;
    // The send shares the attempt deadline with the receive loop, so a hung
    // send is bounded exactly like the TCP exchange.
    let exchange = async {
      let (res, _buf) = driver
        .udp_send_to(
          sock.sock(),
          LocalBuf::copy_from_slice(&pkt[..len]),
          nameserver,
        )
        .await;
      res?;
      let mut recv_buf = LocalBufMut::with_cap(MAX_PKT_LEN);
      loop {
        recv_buf.clear();
        let (res, back) = driver
          .udp_recv_from(sock.sock(), mem::take(&mut recv_buf))
          .await;
        let (n, src) = res?;
        recv_buf = back;
        let pkt = &recv_buf.as_slice()[..n];
        // A wildcard-bound socket receives whatever reaches the ephemeral port,
        // so a stray datagram must be ignored instead of failing the attempt.
        if src != nameserver || pkt.len() < 2 {
          continue;
        }
        if u16::from_be_bytes([pkt[0], pkt[1]]) != id {
          continue;
        }
        return Ok((recv_buf, n));
      }
    };
    let out = match timeout(self.inner.cfg.timeout, exchange).await {
      Ok(out) => out,
      Err(_elapsed) => Err(DnsError::Timeout),
    };
    if out.is_ok() {
      self.release_udp(nameserver, sock);
    }
    out
  }

  /// Sends one address question to `nameserver` and parses one reply.
  async fn query_udp_once(&self, key: &QueryKey, nameserver: SocketAddr) -> Result<Lookup> {
    let id = self.next_id();
    let (buf, n) = self.query_udp_exchange(key, nameserver, id).await?;
    reply_to_lookup(decode_reply(&buf.as_slice()[..n], id, key.qtype())?)
  }
}
