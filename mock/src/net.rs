//! Pure in-memory sockets, stream pipes, datagram fabric and buffer pool.
//!
//! Nothing here touches the operating system: a stream connection is a pair of
//! byte rings, a datagram destination is a queue on another endpoint, and a
//! managed buffer is a chunk borrowed from a fixed pool. The fabric is
//! deterministic and `!Send + !Sync`, so it runs unchanged under Miri.

use std::{
  collections::VecDeque,
  io,
  net::{Ipv4Addr, Ipv6Addr, SocketAddr},
  path::PathBuf,
  time::Duration,
};

use hio_trait::{Domain, IoResult, SockCfg, SockKeepAlive, SockType};
use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};

use crate::error::err;

/// First ephemeral port handed out by a `:0` datagram bind.
const UDP_PORT_BASE: u16 = 50000;
/// First ephemeral port handed out by a `:0` stream bind.
const TCP_PORT_BASE: u16 = 40000;
/// Default segment payload of a coalesced datagram send.
const GSO_SEG_MAX: u16 = 1472;

/// Endpoint was closed or never existed.
const TXT_NO_EP: &str = "socket endpoint is closed";
/// A stream operation ran on a socket that never connected.
const TXT_NO_PIPE: &str = "socket is not connected";
/// A stream operation ran on a datagram socket, or the reverse.
const TXT_WRONG_TYPE: &str = "socket transport mismatch";
/// The address is bound by another socket without reuse.
const TXT_ADDR_IN_USE: &str = "address already in use";
/// No listener accepted the connect request.
const TXT_REFUSED: &str = "connection refused";
/// No operation is queued for the endpoint.
const TXT_WOULD_BLOCK: &str = "no operation is queued";
/// The socket was not bound before an address lookup.
const TXT_NOT_BOUND: &str = "socket is not bound";
/// The socket was not put into listen mode.
const TXT_NOT_LISTENER: &str = "socket is not listening";
/// The peer closed its write direction.
const TXT_BROKEN_PIPE: &str = "peer closed the connection";
/// The local endpoint shut its write direction.
const TXT_WRITE_CLOSED: &str = "write direction is closed";
/// The length does not fit the address space.
const TXT_TOO_LARGE: &str = "buffer does not fit the address space";
/// A write exceeded the pipe high-water mark.
const TXT_PIPE_FULL: &str = "stream pipe high-water mark exceeded";
/// A locally created unbound handle belongs to another driver.
pub(crate) const TXT_FOREIGN_UNBOUND: &str = "unbound socket belongs to another driver";

/// Address reported for a UDS endpoint, which has no network address.
pub(crate) fn dummy_addr() -> SocketAddr {
  SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))
}

/// Loopback address of `domain` at `port`.
fn loopback_addr(domain: Domain, port: u16) -> SocketAddr {
  match domain {
    Domain::V4 => SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
    Domain::V6 => SocketAddr::from((Ipv6Addr::LOCALHOST, port)),
  }
}

/// Whether a socket bound to `bound` receives datagrams sent to `dst`.
///
/// An unspecified address matches every local address of its family, and two
/// loopback addresses of the same family match each other.
fn addr_match(bound: SocketAddr, dst: SocketAddr) -> bool {
  if bound.port() != dst.port() || bound.is_ipv4() != dst.is_ipv4() {
    return false;
  }
  let bound_ip = bound.ip();
  bound_ip.is_unspecified()
    || bound_ip == dst.ip()
    || (bound_ip.is_loopback() && dst.ip().is_loopback())
}

/// One datagram waiting in a receive queue.
struct MockDatagram {
  data: Vec<u8>,
  src: SocketAddr,
  gso_seg: u16,
  ecn: u8,
}

/// Datagram socket state.
struct MockUdpState {
  local_addr: Option<SocketAddr>,
  peer_addr: Option<SocketAddr>,
  gro: bool,
  gso_max_seg: u16,
  tos_ecn: u8,
  rx_queue: VecDeque<MockDatagram>,
}

impl MockUdpState {
  fn new() -> Self {
    Self {
      local_addr: None,
      peer_addr: None,
      gro: false,
      gso_max_seg: GSO_SEG_MAX,
      tos_ecn: 0,
      rx_queue: VecDeque::new(),
    }
  }
}

/// Default IPv4 hop limit reported by `sock_ip_ttl`.
const DEFAULT_IP_TTL: u32 = 64;

/// Extended socket options tracked per endpoint.
#[derive(Clone)]
pub(crate) struct MockSockExtOpt {
  pub(crate) keepalive: SockKeepAlive,
  pub(crate) linger: Option<Duration>,
  pub(crate) broadcast: bool,
  pub(crate) ip_ttl: u32,
  pub(crate) multicast_v4: HashSet<(Ipv4Addr, Ipv4Addr)>,
}

impl Default for MockSockExtOpt {
  fn default() -> Self {
    Self {
      keepalive: SockKeepAlive::default(),
      linger: None,
      broadcast: false,
      ip_ttl: DEFAULT_IP_TTL,
      multicast_v4: HashSet::new(),
    }
  }
}

/// Control message packet carrying payload and transferred handles across UDS.
pub(crate) struct MockPassPacket {
  pub(crate) payload: Vec<u8>,
  pub(crate) handle_li: Vec<u64>,
}

/// One directional pair of byte rings shared by the two ends of a stream.
struct StreamPipe {
  /// `ring[s]` holds bytes written by end `s` for end `1 - s`.
  ring: [VecDeque<u8>; 2],
  /// `pass_queue[s]` holds handle-carrying messages sent by end `s` for end `1 - s`.
  pass_queue: [VecDeque<MockPassPacket>; 2],
  /// `read_open[s]` is false once end `s` shut its read direction.
  read_open: [bool; 2],
  /// `write_open[s]` is false once end `s` shut its write direction.
  write_open: [bool; 2],
  /// `live[s]` is false once end `s` was closed.
  live: [bool; 2],
}

impl StreamPipe {
  fn new() -> Self {
    Self {
      ring: [VecDeque::new(), VecDeque::new()],
      pass_queue: [VecDeque::new(), VecDeque::new()],
      read_open: [true; 2],
      write_open: [true; 2],
      live: [true; 2],
    }
  }
}

/// Stream endpoint state.
struct StreamEnd {
  pipe: Option<usize>,
  side: u8,
  listener: bool,
  accept_sq: VecDeque<u64>,
  uds_path: Option<PathBuf>,
}

impl StreamEnd {
  fn new() -> Self {
    Self {
      pipe: None,
      side: 0,
      listener: false,
      accept_sq: VecDeque::new(),
      uds_path: None,
    }
  }
}

/// Transport-specific state of one endpoint.
enum EpKind {
  Stream(StreamEnd),
  Udp(MockUdpState),
}

/// One endpoint of the in-memory fabric.
struct MockEp {
  domain: Domain,
  ty: SockType,
  cfg: SockCfg,
  ext_opt: MockSockExtOpt,
  local_addr: Option<SocketAddr>,
  peer_addr: Option<SocketAddr>,
  kind: EpKind,
}

/// Deterministic in-memory network fabric.
pub(crate) struct MockNet {
  ep_map: HashMap<u64, MockEp>,
  next_ep_id: u64,
  pipe_li: Vec<StreamPipe>,
  vacant_pipe_li: Vec<usize>,
  tcp_port: u16,
  udp_port: u16,
  uds_map: HashMap<PathBuf, u64>,
  /// High-water mark of one stream pipe direction, in bytes.
  pipe_cap: usize,
}

impl MockNet {
  /// Creates a fabric holding no endpoint.
  pub(crate) fn new(pipe_cap: usize) -> Self {
    Self {
      ep_map: HashMap::new(),
      next_ep_id: 1,
      pipe_li: Vec::new(),
      vacant_pipe_li: Vec::new(),
      tcp_port: TCP_PORT_BASE,
      udp_port: UDP_PORT_BASE,
      uds_map: HashMap::new(),
      pipe_cap,
    }
  }

  /// Number of endpoints currently registered in the fabric.
  pub(crate) fn live_ep_cnt(&self) -> usize {
    self.ep_map.len()
  }

  /// Creates one endpoint and returns its identifier.
  pub(crate) fn open_ep(&mut self, domain: Domain, ty: SockType, cfg: SockCfg) -> u64 {
    let ep_id = self.next_ep_id;
    self.next_ep_id = self.next_ep_id.wrapping_add(1);
    let kind = match ty {
      SockType::Stream => EpKind::Stream(StreamEnd::new()),
      SockType::Dgram => EpKind::Udp(MockUdpState::new()),
    };
    self.ep_map.insert(
      ep_id,
      MockEp {
        domain,
        ty,
        cfg,
        ext_opt: MockSockExtOpt::default(),
        local_addr: None,
        peer_addr: None,
        kind,
      },
    );
    ep_id
  }

  /// Transport kind and configuration of an endpoint.
  pub(crate) fn ep_spec(&self, ep_id: u64) -> IoResult<(Domain, SockType, SockCfg)> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    Ok((ep.domain, ep.ty, ep.cfg))
  }

  /// Releases an endpoint and notifies its peer.
  ///
  /// Returns how many unconsumed passed handles were dropped from closed pipes
  /// so extended chaos counters remain exact.
  pub(crate) fn close_ep_reclaim(&mut self, ep_id: u64) -> (bool, usize) {
    let Some(ep) = self.ep_map.remove(&ep_id) else {
      return (false, 0);
    };
    let EpKind::Stream(end) = ep.kind else {
      return (true, 0);
    };
    if let Some(path) = end.uds_path {
      self.uds_map.remove(&path);
    }
    let Some(pid) = end.pipe else {
      return (true, 0);
    };
    let side = usize::from(end.side);
    let pipe = &mut self.pipe_li[pid];
    pipe.live[side] = false;
    pipe.read_open[side] = false;
    pipe.write_open[side] = false;
    let mut reclaimed = 0usize;
    for pkt in pipe.pass_queue[1 - side].drain(..) {
      reclaimed += pkt.handle_li.len();
    }
    if !pipe.live[0] && !pipe.live[1] {
      for pkt in pipe.pass_queue[side].drain(..) {
        reclaimed += pkt.handle_li.len();
      }
      self.vacant_pipe_li.push(pid);
    }
    (true, reclaimed)
  }

  /// Releases an endpoint and notifies its peer.
  pub(crate) fn close_ep(&mut self, ep_id: u64) -> bool {
    self.close_ep_reclaim(ep_id).0
  }

  /// Creates an empty pipe, reusing a released slot when possible.
  fn new_pipe(&mut self) -> usize {
    match self.vacant_pipe_li.pop() {
      Some(pid) => {
        self.pipe_li[pid] = StreamPipe::new();
        pid
      }
      None => {
        self.pipe_li.push(StreamPipe::new());
        self.pipe_li.len() - 1
      }
    }
  }

  /// Whether a stream address is already bound without address reuse.
  fn addr_taken(&self, addr: SocketAddr, cfg: SockCfg) -> bool {
    self.ep_map.values().any(|ep| {
      ep.local_addr == Some(addr)
        && matches!(&ep.kind, EpKind::Stream(_))
        && !(cfg.reuse_addr && ep.cfg.reuse_addr)
    })
  }

  /// Picks a free loopback stream address of `domain`.
  fn next_tcp_addr(&mut self, domain: Domain) -> SocketAddr {
    for _ in 0..u16::MAX {
      let port = self.tcp_port;
      self.tcp_port = if port == u16::MAX {
        TCP_PORT_BASE
      } else {
        port.wrapping_add(1)
      };
      let addr = loopback_addr(domain, port);
      if !self.addr_taken(addr, SockCfg::new()) {
        return addr;
      }
    }
    loopback_addr(domain, 0)
  }

  /// Picks a free loopback datagram address of `domain`.
  fn next_udp_addr(&mut self, domain: Domain) -> SocketAddr {
    for _ in 0..u16::MAX {
      let port = self.udp_port;
      self.udp_port = if port == u16::MAX {
        UDP_PORT_BASE
      } else {
        port.wrapping_add(1)
      };
      let addr = loopback_addr(domain, port);
      // A datagram endpoint keeps its bound address in its own state, so the
      // scan must read that field rather than the stream-level one.
      let taken = self.ep_map.values().any(|ep| match &ep.kind {
        EpKind::Udp(udp) => udp.local_addr == Some(addr),
        EpKind::Stream(_) => false,
      });
      if !taken {
        return addr;
      }
    }
    loopback_addr(domain, 0)
  }

  /// Finds a listening endpoint that accepts connections to `addr`.
  ///
  /// Several endpoints can match when address reuse or an unspecified bind is
  /// involved, so the smallest `ep_id` wins: hash-map iteration order must not
  /// leak into which listener accepts a connection, or repeated runs would
  /// diverge.
  fn find_listener(&self, addr: SocketAddr) -> Option<u64> {
    self
      .ep_map
      .iter()
      .filter(|(_, ep)| match &ep.kind {
        EpKind::Stream(end) => end.listener,
        EpKind::Udp(_) => false,
      })
      .filter(|(_, ep)| ep.local_addr.is_some_and(|local| addr_match(local, addr)))
      .map(|(&id, _)| id)
      .min()
  }

  /// Links two endpoints over one fresh pipe.
  fn link_pair(&mut self, first_id: u64, second_id: u64) {
    let pid = self.new_pipe();
    let first_addr = self.ep_map.get(&first_id).and_then(|ep| ep.local_addr);
    let second_addr = self.ep_map.get(&second_id).and_then(|ep| ep.local_addr);
    if let Some(ep) = self.ep_map.get_mut(&first_id) {
      ep.peer_addr = second_addr;
      if let EpKind::Stream(end) = &mut ep.kind {
        end.pipe = Some(pid);
        end.side = 0;
      }
    }
    if let Some(ep) = self.ep_map.get_mut(&second_id) {
      ep.peer_addr = first_addr;
      if let EpKind::Stream(end) = &mut ep.kind {
        end.pipe = Some(pid);
        end.side = 1;
      }
    }
  }

  /// Sets the IPv4 hop limit of a socket endpoint.
  pub(crate) fn set_ttl(&mut self, ep_id: u64, ttl: u32) -> IoResult<()> {
    self.ext_opt_mut(ep_id)?.ip_ttl = ttl;
    Ok(())
  }

  /// Reads extended socket option state on `ep_id`.
  pub(crate) fn ext_opt(&self, ep_id: u64) -> IoResult<&MockSockExtOpt> {
    self
      .ep_map
      .get(&ep_id)
      .map(|ep| &ep.ext_opt)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))
  }

  /// Mutates extended socket option state on `ep_id`.
  pub(crate) fn ext_opt_mut(&mut self, ep_id: u64) -> IoResult<&mut MockSockExtOpt> {
    self
      .ep_map
      .get_mut(&ep_id)
      .map(|ep| &mut ep.ext_opt)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))
  }
}

mod pool;
mod sock;
mod stream;
mod udp;

pub use pool::{MockBufPool, MockManagedBuf};
pub use sock::{MockSock, MockUnboundSock};
pub(crate) use sock::{ReleaseQueue, drain_released, new_release_queue};
