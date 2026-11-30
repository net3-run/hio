//! Pure in-memory sockets, stream pipes, datagram fabric and buffer pool.
//!
//! Nothing here touches the operating system: a stream connection is a pair of
//! byte rings, a datagram destination is a queue on another endpoint, and a
//! managed buffer is a chunk borrowed from a fixed pool. The fabric is
//! deterministic and `!Send + !Sync`, so it runs unchanged under Miri.

use std::{
  cell::RefCell,
  collections::VecDeque,
  fmt::{Debug, Formatter, Result as FmtResult},
  io,
  marker::PhantomData,
  mem::{ManuallyDrop, MaybeUninit, take},
  net::{Ipv4Addr, Ipv6Addr, SocketAddr},
  ops::Deref,
  path::{Path, PathBuf},
  ptr::read,
  rc::Rc,
  slice::from_raw_parts_mut,
  sync::Arc,
  thread::{self, ThreadId},
  time::Duration,
};

use hio_queue::{MpscSeg, RawQueue};
use hio_trait::{
  AsKtlsFd, Domain, IoBuf, IoBufMut, IoResult, PathView, SetLen, Shutdown, SockCfg, SockKeepAlive,
  SockType, UdpPktMeta,
};
use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};

use crate::{chaos::enobufs, driver::MockInner, error::err};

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

/// Endpoints released by unbound handles dropped on any thread.
///
/// A handle may move to another thread before it is adopted, so the queue is
/// shared rather than thread-local: `Drop` only appends a bare endpoint id and
/// the owning driver reclaims it on its next loop step. This alias is the one
/// core-crossing type of the mock, so the workspace-wide ban on `Arc` is
/// lifted for it alone: the lock-free `MpscSeg` from `hio_queue` carries the
/// endpoint ids a `Send` unbound handle released on a foreign thread back to
/// the owning loop, with no lock and no allocation until the first push.
#[expect(
  clippy::disallowed_types,
  reason = "the Send unbound handle must queue its endpoint id for the owning thread"
)]
pub(crate) type ReleaseQueue = Arc<MpscSeg<u64>>;

/// Creates the release queue of one driver.
#[expect(
  clippy::disallowed_types,
  reason = "the Send unbound handle must queue its endpoint id for the owning thread"
)]
pub(crate) fn new_release_queue() -> ReleaseQueue {
  Arc::new(MpscSeg::new())
}

/// Records an accepted handle dropped before adoption.
fn note_release(queue: &ReleaseQueue, ep_id: u64) {
  queue.push(ep_id);
}

/// Takes every endpoint reported since the previous drain.
pub(crate) fn drain_released(queue: &ReleaseQueue) -> Vec<u64> {
  let mut ep_li = Vec::new();
  while let Some(ep_id) = queue.try_pop() {
    ep_li.push(ep_id);
  }
  ep_li
}

/// Owner token of a managed buffer's storage.
pub struct ManagedRaw {
  /// Owner token of the rented chunk.
  data: <Vec<u8> as IoBuf>::Raw,
  /// Initialized prefix visible to the caller.
  len: usize,
  /// Pool owning the chunk.
  pool: Rc<RefCell<MockPoolInner>>,
}

/// Storage and free list of one managed buffer pool.
struct MockPoolInner {
  /// Fixed number of chunks the pool was created with.
  buf_cap: usize,
  /// Bytes in every chunk.
  buf_len: usize,
  /// Chunks currently available for rent.
  free_li: Vec<Vec<u8>>,
}

/// Fixed-size pool of managed receive buffers.
pub struct MockBufPool {
  inner: Rc<RefCell<MockPoolInner>>,
}

impl MockBufPool {
  /// Creates a pool of `buf_cap` chunks of `buf_len` initialized bytes.
  pub(crate) fn new(buf_cap: u16, buf_len: u32) -> IoResult<Self> {
    let len =
      usize::try_from(buf_len).map_err(|_| err(io::ErrorKind::InvalidInput, TXT_TOO_LARGE))?;
    let cap = usize::from(buf_cap);
    let mut free_li = Vec::with_capacity(cap);
    for _ in 0..cap {
      free_li.push(vec![0u8; len]);
    }
    Ok(Self {
      inner: Rc::new(RefCell::new(MockPoolInner {
        buf_cap: cap,
        buf_len: len,
        free_li,
      })),
    })
  }

  /// Number of chunks the pool was created with.
  #[inline]
  pub fn total_cap(&self) -> usize {
    self.inner.borrow().buf_cap
  }

  /// Bytes in every chunk.
  #[inline]
  pub fn buf_len(&self) -> usize {
    self.inner.borrow().buf_len
  }

  /// Chunks currently available for rent.
  #[inline]
  pub fn free_cnt(&self) -> usize {
    self.inner.borrow().free_li.len()
  }

  /// Rents one chunk, or reports `ENOBUFS` when the pool is exhausted.
  pub(crate) fn alloc(&self) -> IoResult<MockManagedBuf> {
    let mut inner = self.inner.borrow_mut();
    let Some(data) = inner.free_li.pop() else {
      return Err(enobufs());
    };
    let pool = Rc::clone(&self.inner);
    Ok(MockManagedBuf { data, len: 0, pool })
  }
}

/// Buffer rented from a [`MockBufPool`] and returned on drop.
pub struct MockManagedBuf {
  data: Vec<u8>,
  len: usize,
  /// Pool owning the chunk, shared with the raw token.
  pool: Rc<RefCell<MockPoolInner>>,
}

impl MockManagedBuf {
  /// Initialized prefix visible to the caller.
  #[inline]
  pub fn as_slice(&self) -> &[u8] {
    &self.data[..self.len]
  }

  /// Total capacity of the rented chunk.
  #[inline]
  pub fn cap(&self) -> usize {
    self.data.len()
  }
}

impl Deref for MockManagedBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.as_slice()
  }
}

impl AsRef<[u8]> for MockManagedBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.as_slice()
  }
}

impl Debug for MockManagedBuf {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("MockManagedBuf")
      .field("len", &self.len)
      .field("cap", &self.data.len())
      .finish()
  }
}

// SAFETY: `into_raw` moves the whole owner into the token and the chunk address
// stays stable for the life of the value, while `from_raw` rebuilds the buffer
// from exactly those parts.
unsafe impl IoBuf for MockManagedBuf {
  type Raw = ManagedRaw;

  #[inline]
  fn as_init(&self) -> &[u8] {
    &self.data[..self.len]
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let len = self.len;
    let me = ManuallyDrop::new(self);
    // SAFETY: `me` is never dropped, so the data vector is moved out once.
    let data = unsafe { read(&raw const me.data) };
    // SAFETY: `me` is never dropped, so the pool owner is moved out once.
    let pool = unsafe { read(&raw const me.pool) };
    // The token keeps the whole chunk alive, while `len` is the visible prefix.
    let (data_raw, ptr, _full) = data.into_raw();
    (
      ManagedRaw {
        data: data_raw,
        len,
        pool,
      },
      ptr,
      len,
    )
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let ManagedRaw {
      data: data_raw,
      len,
      pool,
    } = raw;
    // SAFETY: `data_raw` came from one un-restored decomposition of this buffer.
    let data = unsafe { <Vec<u8> as IoBuf>::from_raw(data_raw) };
    Self { data, len, pool }
  }
}

// SAFETY: the visible length never exceeds the rented chunk, and the whole
// chunk was zero-initialized when the pool was created.
unsafe impl SetLen for MockManagedBuf {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    debug_assert!(len <= self.data.len(), "length exceeds the rented chunk");
    self.len = len;
  }
}

// SAFETY: `into_raw_mut` moves the whole owner into the token and reports the
// whole rented chunk as writable starting at its stable address.
unsafe impl IoBufMut for MockManagedBuf {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let cap = self.data.len();
    let head = self.data.as_mut_ptr().cast::<MaybeUninit<u8>>();
    // SAFETY: the rented chunk owns `cap` contiguous writable bytes.
    unsafe { from_raw_parts_mut(head, cap) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.data.len()
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let len = self.len;
    let me = ManuallyDrop::new(self);
    // SAFETY: `me` is never dropped, so the chunk is moved out once.
    let chunk = unsafe { read(&raw const me.data) };
    // SAFETY: `me` is never dropped, so the pool owner is moved out once.
    let pool = unsafe { read(&raw const me.pool) };
    let (data_raw, ptr, cap) = chunk.into_raw_mut();
    (
      ManagedRaw {
        data: data_raw,
        len,
        pool,
      },
      ptr,
      cap,
    )
  }
}

impl Drop for MockManagedBuf {
  #[inline]
  fn drop(&mut self) {
    let chunk = take(&mut self.data);
    // A borrow held by an in-flight `into_raw`/`from_raw` round trip makes the
    // push fail, and the chunk then leaves the pool: `free_cnt` shrinks by one
    // for the rest of the run instead of the chunk leaking silently.
    if let Ok(mut inner) = self.pool.try_borrow_mut() {
      inner.free_li.push(chunk);
    }
  }
}

/// Handle opened by a driver but not yet registered on a loop.
#[derive(Debug)]
pub struct MockUnboundSock {
  pub(crate) driver_id: u64,
  pub(crate) ep_id: Option<u64>,
  pub(crate) domain: Domain,
  pub(crate) ty: SockType,
  pub(crate) cfg: SockCfg,
  pub(crate) owner_tid: ThreadId,
  pub(crate) adopted: bool,
  /// Endpoint release queue of the owning driver, shared across threads.
  release: ReleaseQueue,
}

impl MockUnboundSock {
  /// Builds a handle for a socket that no loop owns yet.
  pub(crate) fn local(
    driver_id: u64,
    domain: Domain,
    ty: SockType,
    cfg: SockCfg,
    release: ReleaseQueue,
  ) -> Self {
    Self {
      driver_id,
      ep_id: None,
      domain,
      ty,
      cfg,
      owner_tid: thread::current().id(),
      adopted: false,
      release,
    }
  }

  /// Builds a handle around an accepted endpoint of this driver.
  pub(crate) fn accepted(
    driver_id: u64,
    ep_id: u64,
    domain: Domain,
    ty: SockType,
    cfg: SockCfg,
    release: ReleaseQueue,
  ) -> Self {
    Self {
      driver_id,
      ep_id: Some(ep_id),
      domain,
      ty,
      cfg,
      owner_tid: thread::current().id(),
      adopted: false,
      release,
    }
  }
}

impl Drop for MockUnboundSock {
  fn drop(&mut self) {
    if self.adopted {
      return;
    }
    let Some(ep_id) = self.ep_id else {
      return;
    };
    // Linear ownership crosses threads: an accepted handle dropped anywhere must
    // still release its endpoint, so the id is queued unconditionally and the
    // owning driver reclaims it on the next step.
    note_release(&self.release, ep_id);
  }
}

/// Socket handle registered on one driver.
///
/// The handle keeps the driver state alive, so dropping it releases the endpoint
/// even when no executor runs the close future, matching the platform backends
/// whose handle closes its descriptor on drop.
pub struct MockSock {
  pub(crate) ep_id: u64,
  /// State of the driver that owns the endpoint.
  owner: Rc<RefCell<MockInner>>,
  _not_send: PhantomData<*mut ()>,
}

impl MockSock {
  #[inline]
  pub(crate) fn new(ep_id: u64, owner: Rc<RefCell<MockInner>>) -> Self {
    Self {
      ep_id,
      owner,
      _not_send: PhantomData,
    }
  }
}

impl Drop for MockSock {
  fn drop(&mut self) {
    self.owner.borrow_mut().close_ep(self.ep_id);
  }
}

/// The fabric lives in memory, so it never carries a kernel TLS offload.
impl AsKtlsFd for MockSock {}

impl Debug for MockSock {
  fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
    f.debug_struct("MockSock")
      .field("ep_id", &self.ep_id)
      .finish()
  }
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

  /// Binds a stream endpoint to `addr`.
  pub(crate) fn bind_tcp(&mut self, ep_id: u64, addr: SocketAddr) -> IoResult<()> {
    let domain = {
      let ep = self
        .ep_map
        .get(&ep_id)
        .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
      let EpKind::Stream(_) = ep.kind else {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      };
      if ep.domain != Domain::from_addr(addr) {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      }
      if ep.local_addr.is_some() || self.addr_taken(addr, ep.cfg) {
        return Err(err(io::ErrorKind::AddrInUse, TXT_ADDR_IN_USE));
      }
      ep.domain
    };
    let bound = if addr.port() == 0 {
      self.next_tcp_addr(domain)
    } else {
      addr
    };
    if let Some(ep) = self.ep_map.get_mut(&ep_id) {
      ep.local_addr = Some(bound);
    }
    Ok(())
  }

  /// Starts listening on a bound stream endpoint.
  pub(crate) fn listen(&mut self, ep_id: u64, _backlog: i32) -> IoResult<()> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Stream(end) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    if ep.local_addr.is_none() {
      return Err(err(io::ErrorKind::NotConnected, TXT_NOT_BOUND));
    }
    end.listener = true;
    Ok(())
  }

  /// Local address of a bound endpoint.
  pub(crate) fn local_addr(&self, ep_id: u64) -> IoResult<SocketAddr> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    ep.local_addr
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NOT_BOUND))
  }

  /// Peer address of a connected endpoint.
  pub(crate) fn peer_addr(&self, ep_id: u64) -> IoResult<SocketAddr> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    ep.peer_addr
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_PIPE))
  }

  /// Records the Nagle setting of an endpoint.
  pub(crate) fn set_nodelay(&mut self, ep_id: u64, nodelay: bool) -> IoResult<()> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    ep.cfg.nodelay = nodelay;
    Ok(())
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

  /// Connects `ep_id` to the listener bound at `addr`.
  pub(crate) fn connect_tcp(&mut self, ep_id: u64, addr: SocketAddr) -> IoResult<()> {
    let (domain, bound) = {
      let ep = self
        .ep_map
        .get(&ep_id)
        .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
      let EpKind::Stream(_) = ep.kind else {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      };
      (ep.domain, ep.local_addr)
    };
    if bound.is_none() {
      let local = self.next_tcp_addr(domain);
      if let Some(ep) = self.ep_map.get_mut(&ep_id) {
        ep.local_addr = Some(local);
      }
    }
    let listener = self
      .find_listener(addr)
      .ok_or_else(|| err(io::ErrorKind::ConnectionRefused, TXT_REFUSED))?;
    let (listen_addr, cfg) = {
      let ep = self
        .ep_map
        .get(&listener)
        .ok_or_else(|| err(io::ErrorKind::ConnectionRefused, TXT_REFUSED))?;
      (ep.local_addr.unwrap_or_else(dummy_addr), ep.cfg)
    };
    let server = self.open_ep(domain, SockType::Stream, cfg);
    if let Some(ep) = self.ep_map.get_mut(&server) {
      ep.local_addr = Some(listen_addr);
    }
    self.link_pair(ep_id, server);
    if let Some(ep) = self.ep_map.get_mut(&listener)
      && let EpKind::Stream(end) = &mut ep.kind
    {
      end.accept_sq.push_back(server);
    }
    Ok(())
  }

  /// Whether a listening endpoint has a connection ready to accept.
  pub(crate) fn accept_ready(&self, ep_id: u64) -> bool {
    let Some(ep) = self.ep_map.get(&ep_id) else {
      return true;
    };
    let EpKind::Stream(end) = &ep.kind else {
      return true;
    };
    end.listener && end.accept_sq.iter().any(|id| self.ep_map.contains_key(id))
  }

  /// Accepts one queued connection.
  pub(crate) fn accept(&mut self, ep_id: u64) -> IoResult<(u64, SocketAddr)> {
    let listener = {
      let ep = self
        .ep_map
        .get(&ep_id)
        .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
      let EpKind::Stream(end) = &ep.kind else {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      };
      end.listener
    };
    if !listener {
      return Err(err(io::ErrorKind::InvalidInput, TXT_NOT_LISTENER));
    }
    loop {
      let front = match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
        Some(EpKind::Stream(end)) => end.accept_sq.front().copied(),
        _ => None,
      };
      let Some(server) = front else {
        return Err(err(io::ErrorKind::WouldBlock, TXT_WOULD_BLOCK));
      };
      if let Some(ep) = self.ep_map.get_mut(&ep_id)
        && let EpKind::Stream(end) = &mut ep.kind
      {
        end.accept_sq.pop_front();
      }
      if let Some(server_ep) = self.ep_map.get(&server) {
        return Ok((server, server_ep.peer_addr.unwrap_or_else(dummy_addr)));
      }
    }
  }

  /// Resolves the pipe and side of a connected stream endpoint.
  fn stream_end(&self, ep_id: u64) -> IoResult<(usize, usize)> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Stream(end) = &ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    let pid = end
      .pipe
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_PIPE))?;
    Ok((pid, usize::from(end.side)))
  }

  /// Whether a stream read can make progress without waiting.
  pub(crate) fn read_ready(&self, ep_id: u64) -> bool {
    let Ok((pid, side)) = self.stream_end(ep_id) else {
      return true;
    };
    let pipe = &self.pipe_li[pid];
    !pipe.read_open[side]
      || !pipe.live[1 - side]
      || !pipe.write_open[1 - side]
      || !pipe.ring[1 - side].is_empty()
  }

  /// Checks that a write would not fail before queueing it.
  fn write_check(&self, ep_id: u64) -> IoResult<()> {
    let (pid, side) = self.stream_end(ep_id)?;
    let pipe = &self.pipe_li[pid];
    if !pipe.write_open[side] {
      return Err(err(io::ErrorKind::BrokenPipe, TXT_WRITE_CLOSED));
    }
    if !pipe.live[1 - side] || !pipe.read_open[1 - side] {
      return Err(err(io::ErrorKind::BrokenPipe, TXT_BROKEN_PIPE));
    }
    Ok(())
  }

  /// Reads up to `dst.len()` queued bytes, returning zero on a finished stream.
  pub(crate) fn read_stream(&mut self, ep_id: u64, dst: &mut [u8]) -> IoResult<usize> {
    let (pid, side) = self.stream_end(ep_id)?;
    let pipe = &mut self.pipe_li[pid];
    if !pipe.read_open[side] {
      return Ok(0);
    }
    let ring = &mut pipe.ring[1 - side];
    let n = dst.len().min(ring.len());
    for (slot, byte) in dst.iter_mut().zip(ring.drain(..n)) {
      *slot = byte;
    }
    Ok(n)
  }

  /// Reads into a scatter/gather vector, returning the total byte count.
  pub(crate) fn read_stream_vec(
    &mut self,
    ep_id: u64,
    dst_li: &mut [&mut [u8]],
    want: usize,
  ) -> IoResult<usize> {
    let (pid, side) = self.stream_end(ep_id)?;
    let pipe = &mut self.pipe_li[pid];
    if !pipe.read_open[side] {
      return Ok(0);
    }
    let mut done = 0;
    for dst in dst_li {
      if done >= want {
        break;
      }
      let room = (want - done).min(dst.len());
      if room == 0 {
        continue;
      }
      let ring = &mut pipe.ring[1 - side];
      let n = room.min(ring.len());
      for (slot, byte) in dst.iter_mut().zip(ring.drain(..n)) {
        *slot = byte;
      }
      done += n;
      if n < room {
        break;
      }
    }
    Ok(done)
  }

  /// Queues `data` for the peer of a stream endpoint.
  ///
  /// The pipe is a plain byte ring, so a configurable high-water mark reports
  /// `WouldBlock` past it: a protocol bug that never drains its peer then
  /// fails in the mock the same way it would on a real TCP send window.
  pub(crate) fn write_stream(&mut self, ep_id: u64, data: &[u8]) -> IoResult<usize> {
    self.write_check(ep_id)?;
    let (pid, side) = self.stream_end(ep_id)?;
    let ring = &mut self.pipe_li[pid].ring[side];
    if ring.len() + data.len() > self.pipe_cap {
      return Err(err(io::ErrorKind::WouldBlock, TXT_PIPE_FULL));
    }
    ring.extend(data.iter().copied());
    Ok(data.len())
  }

  /// Queues a scatter/gather vector up to `want` bytes, under the pipe cap.
  pub(crate) fn write_stream_vec(
    &mut self,
    ep_id: u64,
    src_li: &[&[u8]],
    want: usize,
  ) -> IoResult<usize> {
    self.write_check(ep_id)?;
    let (pid, side) = self.stream_end(ep_id)?;
    // The queued total is the requested `want` clamped to the vector length,
    // so the cap applies to the bytes that would actually enter the ring.
    let mut total = 0;
    for src in src_li {
      if total >= want {
        break;
      }
      total += (want - total).min(src.len());
    }
    let ring = &mut self.pipe_li[pid].ring[side];
    if ring.len() + total > self.pipe_cap {
      return Err(err(io::ErrorKind::WouldBlock, TXT_PIPE_FULL));
    }
    let mut done = 0;
    for src in src_li {
      if done >= want {
        break;
      }
      let take = (want - done).min(src.len());
      ring.extend(src[..take].iter().copied());
      done += take;
    }
    Ok(done)
  }

  /// Applies one half-close to a stream endpoint and returns unconsumed passed handles reclaimed.
  pub(crate) fn shutdown(&mut self, ep_id: u64, how: Shutdown) -> IoResult<usize> {
    let (pid, side) = self.stream_end(ep_id)?;
    let pipe = &mut self.pipe_li[pid];
    let mut reclaimed = 0usize;
    if matches!(how, Shutdown::Read | Shutdown::Both) {
      pipe.read_open[side] = false;
      pipe.ring[1 - side].clear();
      for pkt in pipe.pass_queue[1 - side].drain(..) {
        reclaimed += pkt.handle_li.len();
      }
    }
    if matches!(how, Shutdown::Write | Shutdown::Both) {
      pipe.write_open[side] = false;
    }
    Ok(reclaimed)
  }

  /// Creates two connected loopback stream endpoints.
  pub(crate) fn tcp_pair(&mut self) -> (u64, u64) {
    let first = self.open_ep(Domain::V4, SockType::Stream, SockCfg::new());
    let second = self.open_ep(Domain::V4, SockType::Stream, SockCfg::new());
    let first_addr = self.next_tcp_addr(Domain::V4);
    let second_addr = self.next_tcp_addr(Domain::V4);
    if let Some(ep) = self.ep_map.get_mut(&first) {
      ep.local_addr = Some(first_addr);
    }
    if let Some(ep) = self.ep_map.get_mut(&second) {
      ep.local_addr = Some(second_addr);
    }
    self.link_pair(first, second);
    (first, second)
  }

  /// Creates two connected UDS stream endpoints.
  pub(crate) fn uds_pair(&mut self) -> (u64, u64) {
    let first = self.open_ep(Domain::V4, SockType::Stream, SockCfg::new());
    let second = self.open_ep(Domain::V4, SockType::Stream, SockCfg::new());
    if let Some(ep) = self.ep_map.get_mut(&first) {
      ep.local_addr = Some(dummy_addr());
    }
    if let Some(ep) = self.ep_map.get_mut(&second) {
      ep.local_addr = Some(dummy_addr());
    }
    self.link_pair(first, second);
    (first, second)
  }

  /// Creates a listening UDS endpoint at `path`.
  pub(crate) fn uds_bind(&mut self, path: PathView<'_>) -> IoResult<u64> {
    let key = path.to_path_buf();
    if self.uds_map.contains_key(&key) {
      return Err(err(io::ErrorKind::AddrInUse, TXT_ADDR_IN_USE));
    }
    let ep_id = self.open_ep(Domain::V4, SockType::Stream, SockCfg::new());
    if let Some(ep) = self.ep_map.get_mut(&ep_id) {
      ep.local_addr = Some(dummy_addr());
      if let EpKind::Stream(end) = &mut ep.kind {
        end.uds_path = Some(key.clone());
      }
    }
    self.uds_map.insert(key, ep_id);
    Ok(ep_id)
  }

  /// Connects `ep_id` to the UDS listener bound at `path`.
  pub(crate) fn connect_uds(&mut self, ep_id: u64, path: &Path) -> IoResult<()> {
    let Some(listener) = self.uds_map.get(path).copied() else {
      return Err(err(io::ErrorKind::ConnectionRefused, TXT_REFUSED));
    };
    if let Some(ep) = self.ep_map.get_mut(&ep_id) {
      ep.local_addr = Some(dummy_addr());
    }
    let cfg = self
      .ep_map
      .get(&listener)
      .map(|ep| ep.cfg)
      .ok_or_else(|| err(io::ErrorKind::ConnectionRefused, TXT_REFUSED))?;
    let server = self.open_ep(Domain::V4, SockType::Stream, cfg);
    if let Some(ep) = self.ep_map.get_mut(&server) {
      ep.local_addr = Some(dummy_addr());
    }
    self.link_pair(ep_id, server);
    if let Some(ep) = self.ep_map.get_mut(&listener)
      && let EpKind::Stream(end) = &mut ep.kind
    {
      end.accept_sq.push_back(server);
    }
    Ok(())
  }

  /// Binds a datagram endpoint to `addr`.
  pub(crate) fn udp_bind(&mut self, ep_id: u64, addr: SocketAddr) -> IoResult<()> {
    let domain = {
      let ep = self
        .ep_map
        .get(&ep_id)
        .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
      let EpKind::Udp(udp) = &ep.kind else {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      };
      if ep.domain != Domain::from_addr(addr) {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      }
      if udp.local_addr.is_some() {
        return Err(err(io::ErrorKind::AddrInUse, TXT_ADDR_IN_USE));
      }
      // A datagram endpoint keeps its bound address in its own state, so the
      // scan must read that field rather than the stream-level one.
      let taken = self.ep_map.values().any(|other| {
        let EpKind::Udp(other_udp) = &other.kind else {
          return false;
        };
        other_udp.local_addr == Some(addr) && !(ep.cfg.reuse_addr && other.cfg.reuse_addr)
      });
      if taken {
        return Err(err(io::ErrorKind::AddrInUse, TXT_ADDR_IN_USE));
      }
      ep.domain
    };
    let bound = if addr.port() == 0 {
      self.next_udp_addr(domain)
    } else {
      addr
    };
    if let Some(ep) = self.ep_map.get_mut(&ep_id)
      && let EpKind::Udp(udp) = &mut ep.kind
    {
      udp.local_addr = Some(bound);
    }
    Ok(())
  }

  /// Fixes the default destination of a datagram endpoint.
  pub(crate) fn udp_connect(&mut self, ep_id: u64, addr: SocketAddr) -> IoResult<()> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp.peer_addr = Some(addr);
    Ok(())
  }

  /// Destination a connected datagram endpoint sends to.
  pub(crate) fn udp_peer(&self, ep_id: u64) -> IoResult<SocketAddr> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp
      .peer_addr
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_PIPE))
  }

  /// Sets the IPv4 hop limit of a socket endpoint.
  pub(crate) fn set_ttl(&mut self, ep_id: u64, ttl: u32) -> IoResult<()> {
    self.ext_opt_mut(ep_id)?.ip_ttl = ttl;
    Ok(())
  }

  /// Local address of a datagram endpoint.
  pub(crate) fn udp_local_addr(&self, ep_id: u64) -> IoResult<SocketAddr> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp
      .local_addr
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NOT_BOUND))
  }

  /// Selects datagram coalescing on receive.
  pub(crate) fn set_gro(&mut self, ep_id: u64, enabled: bool) -> IoResult<()> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp.gro = enabled;
    Ok(())
  }

  /// Largest coalesced segment payload of a datagram endpoint.
  pub(crate) fn gso_max_seg(&self, ep_id: u64) -> u16 {
    match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => udp.gso_max_seg,
      _ => 0,
    }
  }

  /// Reports whether Don't Fragment was configured on a datagram endpoint.
  pub(crate) fn dont_frag_ok(&self, ep_id: u64) -> bool {
    self
      .ep_map
      .get(&ep_id)
      .is_some_and(|ep| ep.ty == SockType::Dgram && ep.cfg.dont_frag)
  }

  /// Sets the traffic-class byte carrying ECN bits.
  pub(crate) fn set_tos_ecn(&mut self, ep_id: u64, tos: u8) -> IoResult<()> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp.tos_ecn = tos;
    Ok(())
  }

  /// Whether a datagram endpoint holds a queued datagram.
  pub(crate) fn udp_recv_ready(&self, ep_id: u64) -> bool {
    match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => !udp.rx_queue.is_empty(),
      _ => true,
    }
  }

  /// Sender address of a datagram endpoint, binding it on first use.
  fn udp_src_addr(&mut self, ep_id: u64) -> IoResult<SocketAddr> {
    let (domain, bound) = {
      let ep = self
        .ep_map
        .get(&ep_id)
        .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
      let EpKind::Udp(udp) = &ep.kind else {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      };
      (ep.domain, udp.local_addr)
    };
    match bound {
      Some(addr) => Ok(addr),
      None => {
        let addr = self.next_udp_addr(domain);
        if let Some(ep) = self.ep_map.get_mut(&ep_id)
          && let EpKind::Udp(udp) = &mut ep.kind
        {
          udp.local_addr = Some(addr);
        }
        Ok(addr)
      }
    }
  }

  /// Delivers one datagram to a matching bound endpoint, or drops it.
  ///
  /// Several endpoints can match an unspecified or loopback bind, so the
  /// smallest `ep_id` wins: hash-map iteration order must not decide which
  /// receive queue takes the datagram, or repeated runs would diverge.
  fn deliver(
    &mut self,
    src: SocketAddr,
    dst: SocketAddr,
    data: &[u8],
    gso_seg: u16,
    ecn: u8,
  ) -> IoResult<usize> {
    let target = self
      .ep_map
      .iter()
      .filter(|(_, ep)| match &ep.kind {
        EpKind::Udp(udp) => udp.local_addr.is_some_and(|local| addr_match(local, dst)),
        EpKind::Stream(_) => false,
      })
      .map(|(&id, _)| id)
      .min();
    if let Some(target) = target
      && let Some(ep) = self.ep_map.get_mut(&target)
      && let EpKind::Udp(udp) = &mut ep.kind
    {
      udp.rx_queue.push_back(MockDatagram {
        data: data.to_vec(),
        src,
        gso_seg,
        ecn,
      });
    }
    Ok(data.len())
  }

  /// Sends one datagram and reports the payload byte count.
  pub(crate) fn udp_send(
    &mut self,
    ep_id: u64,
    data: &[u8],
    addr: SocketAddr,
    gso_seg: u16,
  ) -> IoResult<usize> {
    let src = self.udp_src_addr(ep_id)?;
    let ecn = match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => udp.tos_ecn,
      _ => 0,
    };
    self.deliver(src, addr, data, gso_seg, ecn)
  }

  /// Sends a batch of datagrams and reports how many were accepted.
  pub(crate) fn udp_send_batch(
    &mut self,
    ep_id: u64,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> IoResult<usize> {
    if addr_li.is_empty() {
      return Ok(0);
    }
    let src = self.udp_src_addr(ep_id)?;
    let ecn = match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => udp.tos_ecn,
      _ => 0,
    };
    let mut cnt = 0;
    if addr_li.len() == 1 {
      let addr = addr_li[0];
      for pkt in pkt_li {
        self.deliver(src, addr, pkt, 0, ecn)?;
        cnt += 1;
      }
    } else {
      for (pkt, &addr) in pkt_li.iter().zip(addr_li) {
        self.deliver(src, addr, pkt, 0, ecn)?;
        cnt += 1;
      }
    }
    Ok(cnt)
  }

  /// Sends `data` split into consecutive segments of `seg_size` bytes.
  pub(crate) fn udp_send_gso(
    &mut self,
    ep_id: u64,
    data: &[u8],
    addr: SocketAddr,
    seg_size: u16,
  ) -> IoResult<usize> {
    let src = self.udp_src_addr(ep_id)?;
    let ecn = match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => udp.tos_ecn,
      _ => 0,
    };
    if seg_size == 0 {
      self.deliver(src, addr, data, 0, ecn)?;
      return Ok(data.len());
    }
    let mut total = 0;
    for seg in data.chunks(usize::from(seg_size)) {
      self.deliver(src, addr, seg, seg_size, ecn)?;
      total += seg.len();
    }
    Ok(total)
  }

  /// Receives one datagram into `dst` and reports its kernel metadata.
  pub(crate) fn udp_recv(&mut self, ep_id: u64, dst: &mut [u8]) -> IoResult<UdpPktMeta> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    let Some(dgram) = udp.rx_queue.pop_front() else {
      return Err(err(io::ErrorKind::WouldBlock, TXT_WOULD_BLOCK));
    };
    let n = dst.len().min(dgram.data.len());
    dst[..n].copy_from_slice(&dgram.data[..n]);
    Ok(UdpPktMeta {
      addr: dgram.src,
      len: n,
      gso_seg: dgram.gso_seg,
      ecn: dgram.ecn,
      truncated: dgram.data.len() > n,
    })
  }

  /// Returns readable queued bytes without advancing the receive cursor.
  pub(crate) fn fionread(&self, ep_id: u64) -> IoResult<usize> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    match &ep.kind {
      EpKind::Stream(end) => {
        let pid = end
          .pipe
          .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_PIPE))?;
        let side = usize::from(end.side);
        Ok(self.pipe_li[pid].ring[1 - side].len())
      }
      EpKind::Udp(udp) => Ok(udp.rx_queue.front().map_or(0, |d| d.data.len())),
    }
  }

  /// Peeks incoming bytes into `dst` without removing them from the stream ring.
  pub(crate) fn peek_stream(&self, ep_id: u64, dst: &mut [u8]) -> IoResult<usize> {
    let (pid, side) = self.stream_end(ep_id)?;
    let pipe = &self.pipe_li[pid];
    if !pipe.read_open[side] {
      return Ok(0);
    }
    let ring = &pipe.ring[1 - side];
    let n = dst.len().min(ring.len());
    for (slot, byte) in dst.iter_mut().zip(ring.iter().take(n)) {
      *slot = *byte;
    }
    Ok(n)
  }

  /// Whether a pass-handle UDS receive can make progress without waiting.
  pub(crate) fn pass_ready(&self, ep_id: u64) -> bool {
    let Ok((pid, side)) = self.stream_end(ep_id) else {
      return true;
    };
    let pipe = &self.pipe_li[pid];
    !pipe.read_open[side]
      || !pipe.live[1 - side]
      || !pipe.write_open[1 - side]
      || !pipe.pass_queue[1 - side].is_empty()
  }

  /// Sends one payload and attached handle slice over a connected stream pipe.
  pub(crate) fn pass_send(
    &mut self,
    ep_id: u64,
    data: &[u8],
    handle_li: &[u64],
  ) -> IoResult<usize> {
    self.write_check(ep_id)?;
    let (pid, side) = self.stream_end(ep_id)?;
    self.pipe_li[pid].pass_queue[side].push_back(MockPassPacket {
      payload: data.to_vec(),
      handle_li: handle_li.to_vec(),
    });
    Ok(data.len())
  }

  /// Pops one passed message packet from the peer UDS endpoint.
  pub(crate) fn pass_pop(&mut self, ep_id: u64) -> IoResult<Option<MockPassPacket>> {
    let (pid, side) = self.stream_end(ep_id)?;
    let pipe = &mut self.pipe_li[pid];
    if !pipe.read_open[side] {
      return Ok(None);
    }
    if let Some(pkt) = pipe.pass_queue[1 - side].pop_front() {
      return Ok(Some(pkt));
    }
    if !pipe.live[1 - side] || !pipe.write_open[1 - side] {
      return Ok(None);
    }
    Err(err(io::ErrorKind::WouldBlock, TXT_WOULD_BLOCK))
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

  /// Receives one datagram scattered across `dst_li` and reports its metadata.
  pub(crate) fn udp_recv_vec(
    &mut self,
    ep_id: u64,
    dst_li: &mut [&mut [u8]],
  ) -> IoResult<UdpPktMeta> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    let Some(dgram) = udp.rx_queue.pop_front() else {
      return Err(err(io::ErrorKind::WouldBlock, TXT_WOULD_BLOCK));
    };
    let mut off = 0usize;
    for dst in dst_li {
      if off >= dgram.data.len() {
        break;
      }
      let take = dst.len().min(dgram.data.len() - off);
      dst[..take].copy_from_slice(&dgram.data[off..off + take]);
      off += take;
    }
    Ok(UdpPktMeta {
      addr: dgram.src,
      len: off,
      gso_seg: dgram.gso_seg,
      ecn: dgram.ecn,
      truncated: dgram.data.len() > off,
    })
  }

  /// Receives a batch of datagrams with their metadata.
  pub(crate) fn udp_recv_batch(
    &mut self,
    ep_id: u64,
    dst_li: &mut [&mut [u8]],
  ) -> IoResult<Vec<UdpPktMeta>> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    if udp.rx_queue.is_empty() {
      return Err(err(io::ErrorKind::WouldBlock, TXT_WOULD_BLOCK));
    }
    let mut meta_li = Vec::with_capacity(dst_li.len().min(udp.rx_queue.len()));
    for dst in dst_li {
      let Some(dgram) = udp.rx_queue.pop_front() else {
        break;
      };
      let n = dst.len().min(dgram.data.len());
      dst[..n].copy_from_slice(&dgram.data[..n]);
      meta_li.push(UdpPktMeta {
        addr: dgram.src,
        len: n,
        gso_seg: dgram.gso_seg,
        ecn: dgram.ecn,
        truncated: dgram.data.len() > n,
      });
    }
    Ok(meta_li)
  }
}
