//! Portable socket and managed-buffer handles over the two Linux backends.
//!
//! Every type here is an enum over the backends compiled into this build, and
//! the `NetDriver` family forwards to the loop that actually owns the handle.

#[cfg(all(feature = "tcp", feature = "ktls"))]
use std::io;
#[cfg(feature = "poll")]
use std::rc::Rc;
use std::{
  mem::{MaybeUninit, size_of},
  net::{Ipv4Addr, SocketAddr, TcpStream, UdpSocket},
  ops::Deref,
  os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, RawFd},
  time::Duration,
};

#[cfg(feature = "poll")]
use hio_epoll::{EpollBufPool, EpollManagedBuf, EpollSock, UnboundSock as EpollUnboundSock};
#[cfg(all(feature = "tcp", feature = "ktls"))]
use hio_linux_sys::ktls::install_ktls_key;
use hio_slab::SlotKey;
#[cfg(all(feature = "tcp", not(feature = "ktls")))]
use hio_trait::AsKtlsFd;
#[cfg(all(feature = "tcp", feature = "ktls"))]
use hio_trait::{AsKtlsFd, IoError, KtlsKey};
use hio_trait::{
  BufResult, Domain, IoBuf, IoBufMut, IoResult, IoVecBuf, IoVecBufMut, NetDriver, NetExtDriver,
  NetStdDriver, SetLen, SockCfg, SockKeepAlive, SockType,
};
#[cfg(feature = "uring")]
use hio_uring::{UringBufPool, UringManagedBuf, UringSock, UringUnboundSock};

use super::LinuxDriver;
#[cfg(all(feature = "uring", feature = "poll"))]
use super::foreign_handle;
#[cfg(feature = "poll")]
use super::{TXT_NO_SLOT, unsupported};

/// Message reported when a handle no longer owns a descriptor.
#[cfg(all(feature = "tcp", feature = "ktls"))]
const TXT_CLOSED: &str = "socket already closed";

/// Message reported when kernel TLS is requested on a datagram socket.
#[cfg(all(feature = "tcp", feature = "ktls"))]
const TXT_KTLS_STREAM: &str = "kernel TLS is only supported on stream sockets";

/// Configured socket that no loop owns yet.
pub enum UnboundSock {
  /// Socket opened by the `io_uring` backend.
  #[cfg(feature = "uring")]
  Uring(UringUnboundSock),
  /// Socket opened by the `epoll` backend.
  #[cfg(feature = "poll")]
  Poll(EpollUnboundSock),
}

/// Socket handle adopted by one loop.
pub enum LinuxSock {
  /// Socket driven by an `io_uring` loop.
  #[cfg(feature = "uring")]
  Uring(UringSock),
  /// Socket driven by an `epoll` loop.
  #[cfg(feature = "poll")]
  Poll(EpollSock),
}

/// Handle to one managed buffer pool owned by a loop.
#[derive(Clone)]
pub enum LinuxBufPool {
  /// Pool of the `io_uring` backend.
  #[cfg(feature = "uring")]
  Uring(UringBufPool),
  /// Pool of the `epoll` backend.
  ///
  /// Wrapped in an `Rc` because the shared pool handle carries no `Clone` of
  /// its own while the selector handle does.
  #[cfg(feature = "poll")]
  Poll(Rc<EpollBufPool>),
}

/// Buffer rented from a [`LinuxBufPool`] and returned on drop.
pub enum LinuxManagedBuf {
  /// Buffer of the `io_uring` pool.
  #[cfg(feature = "uring")]
  Uring(UringManagedBuf),
  /// Buffer of the `epoll` pool.
  #[cfg(feature = "poll")]
  Poll(EpollManagedBuf),
}

/// A handle stays within 32 bytes and a rented buffer within 48, so an idle
/// `hio_tcp::TcpStream<LinuxDriver>` stays below the 128-byte budget.
const _: () = assert!(size_of::<LinuxSock>() <= 32);
const _: () = assert!(size_of::<LinuxManagedBuf>() <= 48);

/// Owner token of one [`LinuxManagedBuf`] handed to the kernel.
pub enum LinuxManagedBufRaw {
  /// Token of an `io_uring` buffer.
  #[cfg(feature = "uring")]
  Uring(<UringManagedBuf as IoBuf>::Raw),
  /// Token of an `epoll` buffer.
  #[cfg(feature = "poll")]
  Poll(<EpollManagedBuf as IoBuf>::Raw),
}

impl UnboundSock {
  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.domain(),
      #[cfg(feature = "poll")]
      Self::Poll(sock) => sock.domain(),
    }
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.sock_type(),
      #[cfg(feature = "poll")]
      Self::Poll(sock) => sock.sock_type(),
    }
  }
}

impl AsRawFd for UnboundSock {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.as_raw_fd(),
      #[cfg(feature = "poll")]
      Self::Poll(sock) => sock.as_raw_fd(),
    }
  }
}

impl AsFd for UnboundSock {
  #[inline]
  fn as_fd(&self) -> BorrowedFd<'_> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.as_fd(),
      #[cfg(feature = "poll")]
      Self::Poll(sock) => sock.as_fd(),
    }
  }
}

impl LinuxSock {
  /// Raw descriptor, or `-1` once a close took ownership.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.raw_fd(),
      #[cfg(feature = "poll")]
      Self::Poll(sock) => sock.raw_fd(),
    }
  }

  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.domain(),
      #[cfg(feature = "poll")]
      Self::Poll(sock) => sock.domain(),
    }
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.sock_type(),
      #[cfg(feature = "poll")]
      Self::Poll(sock) => sock.sock_type(),
    }
  }

  /// Index in the fixed-descriptor table, when the backend keeps one.
  ///
  /// A completion backend reserves the index at adoption and registers it in
  /// the kernel only once the handle proved long-lived, so the value may name
  /// a slot the kernel does not know yet; it is informational, not a token a
  /// caller may submit.
  #[inline]
  pub fn fixed_idx(&self) -> Option<u32> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.fixed_idx(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => None,
    }
  }

  /// Detaches the descriptor, leaving this handle closed.
  ///
  /// Only the completion backend can hand the descriptor to another owner
  /// without closing it; the readiness backend keeps its registration and so
  /// reports that no descriptor was detached.
  pub fn detach_fd(&mut self) -> Option<OwnedFd> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(sock) => sock.detach_fd(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => None,
    }
  }
}

impl AsRawFd for LinuxSock {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.raw_fd()
  }
}

#[cfg(all(feature = "tcp", feature = "ktls"))]
impl AsKtlsFd for LinuxSock {
  #[inline]
  fn ktls_raw_fd(&self) -> Option<i32> {
    if self.sock_type() != SockType::Stream {
      return None;
    }
    let fd = self.raw_fd();
    (fd >= 0).then_some(fd)
  }

  #[inline]
  fn install_ktls(&self, tx: &KtlsKey, rx: &KtlsKey) -> IoResult<()> {
    if self.sock_type() != SockType::Stream {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::Unsupported,
        TXT_KTLS_STREAM,
      )));
    }
    let fd = self.raw_fd();
    if fd < 0 {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_CLOSED,
      )));
    }
    install_ktls_key(fd, tx, rx)
  }
}

#[cfg(all(feature = "tcp", not(feature = "ktls")))]
impl AsKtlsFd for LinuxSock {}

impl LinuxBufPool {
  /// Buffers the pool may hand out at once.
  #[inline]
  pub fn buf_cap(&self) -> u16 {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.buf_cap(),
      #[cfg(feature = "poll")]
      Self::Poll(pool) => pool.buf_cap(),
    }
  }

  /// Requested visible length of every buffer.
  #[inline]
  pub fn buf_len(&self) -> u32 {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.buf_len(),
      #[cfg(feature = "poll")]
      Self::Poll(pool) => pool.buf_len(),
    }
  }

  /// Buffers currently rented.
  ///
  /// The readiness pool does not count rentals in the shared pool handle and
  /// reports zero.
  #[inline]
  pub fn live_buf_cnt(&self) -> usize {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.live_buf_cnt(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => 0,
    }
  }

  /// Arenas currently mapped by the backing pool.
  #[inline]
  pub fn live_arena_cnt(&self) -> usize {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.live_arena_cnt(),
      #[cfg(feature = "poll")]
      Self::Poll(pool) => pool.total_arena_cnt(),
    }
  }

  /// Bytes currently mapped by the backing pool.
  #[inline]
  pub fn mapped_byte_cnt(&self) -> usize {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.mapped_byte_cnt(),
      #[cfg(feature = "poll")]
      Self::Poll(pool) => pool.mapped_byte_cnt(),
    }
  }

  /// Rents one buffer, or reports `None` when the pool is exhausted.
  ///
  /// The readiness backend rents blocks only through the managed receive path,
  /// which sizes a block from the kernel byte hint, so a direct rental reports
  /// `None` instead of guessing a size class.
  pub fn alloc(&self) -> Option<LinuxManagedBuf> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.alloc().map(LinuxManagedBuf::Uring),
      // The readiness pool rents buffers only through the managed receive
      // path, which sizes the block from a kernel byte hint.
      #[cfg(feature = "poll")]
      Self::Poll(_) => None,
    }
  }

  /// Whether a provided buffer ring is active for this pool.
  #[cfg(feature = "tcp")]
  #[inline]
  pub fn pbuf_active(&self) -> bool {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.pbuf_active(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => false,
    }
  }

  /// Whether the ring lets the kernel consume blocks incrementally.
  #[cfg(feature = "tcp")]
  #[inline]
  pub fn pbuf_inc(&self) -> bool {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.pbuf_inc(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => false,
    }
  }

  /// Bursts the kernel rejected with `-ENOBUFS` that the ring tried to absorb.
  #[cfg(feature = "tcp")]
  #[inline]
  pub fn enobuf_cnt(&self) -> u64 {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(pool) => pool.enobuf_cnt(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => 0,
    }
  }
}

impl Deref for LinuxManagedBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &[u8] {
    self.as_ref()
  }
}

impl AsRef<[u8]> for LinuxManagedBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(buf) => buf.as_ref(),
      #[cfg(feature = "poll")]
      Self::Poll(buf) => buf.as_ref(),
    }
  }
}

// SAFETY: every variant delegates to a buffer whose token owns exactly the
// allocation the kernel was offered, so the wrapper never changes the contract.
unsafe impl IoBuf for LinuxManagedBuf {
  type Raw = LinuxManagedBufRaw;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.as_ref()
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(buf) => {
        let (raw, ptr, len) = IoBuf::into_raw(buf);
        (LinuxManagedBufRaw::Uring(raw), ptr, len)
      }
      #[cfg(feature = "poll")]
      Self::Poll(buf) => {
        let (raw, ptr, len) = IoBuf::into_raw(buf);
        (LinuxManagedBufRaw::Poll(raw), ptr, len)
      }
    }
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    match raw {
      #[cfg(feature = "uring")]
      LinuxManagedBufRaw::Uring(raw) => {
        // SAFETY: the token came from one decomposition of this same variant.
        Self::Uring(unsafe { <UringManagedBuf as IoBuf>::from_raw(raw) })
      }
      #[cfg(feature = "poll")]
      LinuxManagedBufRaw::Poll(raw) => {
        // SAFETY: the token came from one decomposition of this same variant.
        Self::Poll(unsafe { <EpollManagedBuf as IoBuf>::from_raw(raw) })
      }
    }
  }
}

// SAFETY: any prefix up to the backing block capacity is representable, and the
// caller guarantees that every byte below the new length is initialized.
unsafe impl SetLen for LinuxManagedBuf {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  unsafe fn set_len(&mut self, len: usize) {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(buf) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { SetLen::set_len(buf, len) };
      }
      #[cfg(feature = "poll")]
      Self::Poll(buf) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { SetLen::set_len(buf, len) };
      }
    }
  }
}

// SAFETY: `as_uninit` exposes the backing block from the owner's own base
// address, and every decomposition hands the owner's token to the kernel.
unsafe impl IoBufMut for LinuxManagedBuf {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(buf) => IoBufMut::as_uninit(buf),
      #[cfg(feature = "poll")]
      Self::Poll(buf) => IoBufMut::as_uninit(buf),
    }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(buf) => IoBufMut::buf_cap(buf),
      #[cfg(feature = "poll")]
      Self::Poll(buf) => IoBufMut::buf_cap(buf),
    }
  }

  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(buf) => {
        let (raw, ptr, cap) = IoBufMut::into_raw_mut(buf);
        (LinuxManagedBufRaw::Uring(raw), ptr, cap)
      }
      #[cfg(feature = "poll")]
      Self::Poll(buf) => {
        let (raw, ptr, cap) = IoBufMut::into_raw_mut(buf);
        (LinuxManagedBufRaw::Poll(raw), ptr, cap)
      }
    }
  }
}

impl LinuxDriver {
  /// Submits one poll that reports `mask` events on `sock`.
  pub fn submit_poll_sock(&self, sock: &LinuxSock, mask: u32) -> IoResult<SlotKey> {
    match (self, sock) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxSock::Uring(sock)) => driver.submit_poll_sock(sock, mask),
      #[cfg(feature = "poll")]
      (Self::Poll(_), LinuxSock::Poll(_)) => {
        let _ = mask;
        Err(unsupported(TXT_NO_SLOT))
      }
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }

  /// Registered fixed-descriptor slots this driver was built with.
  #[inline]
  pub fn fixed_fd_cap(&self) -> u32 {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.fixed_fd_cap(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => 0,
    }
  }

  /// Fixed-descriptor slots currently bound to a socket.
  #[inline]
  pub fn fixed_fd_live_cnt(&self) -> u32 {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.fixed_fd_live_cnt(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => 0,
    }
  }

  /// Whether the sparse table was registered with the kernel.
  #[inline]
  pub fn fixed_fd_active(&self) -> bool {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.fixed_fd_active(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => false,
    }
  }
}

impl NetDriver for LinuxDriver {
  type UnboundSock = UnboundSock;
  type Sock = LinuxSock;
  type BufPool = LinuxBufPool;
  type ManagedBuf = LinuxManagedBuf;

  fn sock_open(&self, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<Self::UnboundSock> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.sock_open(domain, ty, cfg).map(UnboundSock::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver.sock_open(domain, ty, cfg).map(UnboundSock::Poll),
    }
  }

  fn sock_adopt(&self, unbound: Self::UnboundSock) -> IoResult<Self::Sock> {
    match (self, unbound) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), UnboundSock::Uring(sock)) => {
        driver.sock_adopt(sock).map(LinuxSock::Uring)
      }
      #[cfg(feature = "poll")]
      (Self::Poll(driver), UnboundSock::Poll(sock)) => driver.sock_adopt(sock).map(LinuxSock::Poll),
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }

  fn buf_pool_new(&self, buf_cap: u16, buf_len: u32) -> IoResult<Self::BufPool> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver
        .buf_pool_new(buf_cap, buf_len)
        .map(LinuxBufPool::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver
        .buf_pool_new(buf_cap, buf_len)
        .map(|pool| LinuxBufPool::Poll(Rc::new(pool))),
    }
  }

  fn buf_acquire(&self, pool: &LinuxBufPool) -> IoResult<LinuxManagedBuf> {
    match pool {
      #[cfg(feature = "uring")]
      LinuxBufPool::Uring(pool) => pool.acquire().map(LinuxManagedBuf::Uring),
      #[cfg(feature = "poll")]
      LinuxBufPool::Poll(pool) => pool.acquire().map(LinuxManagedBuf::Poll),
    }
  }

  async fn sock_close(&self, sock: Self::Sock) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_close(sock).await,
      Err(foreign_handle())
    )
  }
}

impl NetStdDriver for LinuxDriver {
  fn sock_from_std_tcp(&self, sock: TcpStream) -> IoResult<Self::Sock> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.sock_from_std_tcp(sock).map(LinuxSock::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver.sock_from_std_tcp(sock).map(LinuxSock::Poll),
    }
  }

  fn sock_from_std_udp(&self, sock: UdpSocket) -> IoResult<Self::Sock> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.sock_from_std_udp(sock).map(LinuxSock::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver.sock_from_std_udp(sock).map(LinuxSock::Poll),
    }
  }

  fn sock_from_std_udp_with_cfg(&self, sock: UdpSocket, cfg: &SockCfg) -> IoResult<Self::Sock> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver
        .sock_from_std_udp_with_cfg(sock, cfg)
        .map(LinuxSock::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver
        .sock_from_std_udp_with_cfg(sock, cfg)
        .map(LinuxSock::Poll),
    }
  }
}

impl NetExtDriver for LinuxDriver {
  fn sock_keepalive(&self, sock: &Self::Sock) -> IoResult<SockKeepAlive> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_keepalive(sock),
      Err(foreign_handle())
    )
  }

  fn set_keepalive(&self, sock: &Self::Sock, cfg: SockKeepAlive) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.set_keepalive(sock, cfg),
      Err(foreign_handle())
    )
  }

  fn sock_linger(&self, sock: &Self::Sock) -> IoResult<Option<Duration>> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_linger(sock),
      Err(foreign_handle())
    )
  }

  fn set_linger(&self, sock: &Self::Sock, dur: Option<Duration>) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.set_linger(sock, dur),
      Err(foreign_handle())
    )
  }

  fn sock_broadcast(&self, sock: &Self::Sock) -> IoResult<bool> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_broadcast(sock),
      Err(foreign_handle())
    )
  }

  fn set_broadcast(&self, sock: &Self::Sock, enabled: bool) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.set_broadcast(sock, enabled),
      Err(foreign_handle())
    )
  }

  fn sock_ip_ttl(&self, sock: &Self::Sock) -> IoResult<u32> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_ip_ttl(sock),
      Err(foreign_handle())
    )
  }

  fn set_ip_ttl(&self, sock: &Self::Sock, ttl: u32) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.set_ip_ttl(sock, ttl),
      Err(foreign_handle())
    )
  }

  fn sock_join_multicast_v4(
    &self,
    sock: &Self::Sock,
    group: Ipv4Addr,
    iface: Ipv4Addr,
  ) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_join_multicast_v4(sock, group, iface),
      Err(foreign_handle())
    )
  }

  fn sock_leave_multicast_v4(
    &self,
    sock: &Self::Sock,
    group: Ipv4Addr,
    iface: Ipv4Addr,
  ) -> IoResult<()> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_leave_multicast_v4(sock, group, iface),
      Err(foreign_handle())
    )
  }

  fn sock_fionread(&self, sock: &Self::Sock) -> IoResult<usize> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_fionread(sock),
      Err(foreign_handle())
    )
  }

  async fn sock_recv_peek<B: IoBufMut>(&self, sock: &Self::Sock, buf: B) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.sock_recv_peek(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn udp_recv_vec_from<B: IoVecBufMut>(
    &self,
    sock: &Self::Sock,
    buf: B,
  ) -> BufResult<(usize, SocketAddr), B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_recv_vec_from(sock, buf).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn udp_send_vec_to<B: IoVecBuf>(
    &self,
    sock: &Self::Sock,
    buf: B,
    addr: SocketAddr,
  ) -> BufResult<usize, B> {
    forward_pair!(
      self,
      sock,
      LinuxSock,
      |driver, sock| driver.udp_send_vec_to(sock, buf, addr).await,
      (Err(foreign_handle()), buf)
    )
  }
}
