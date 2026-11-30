#![cfg(all(target_os = "linux", feature = "net"))]

//! Linux socket handles on top of the shared readiness engine.
//!
//! A socket registers its read interest once when it is adopted. The read side
//! is edge-triggered (`EPOLLIN | EPOLLET | EPOLLRDHUP`) unless the loop was
//! built with `HIO_EPOLL_ET=0`, which falls back to level triggering. The
//! writable interest stays level-triggered `EPOLLOUT` and is armed only while
//! a writer parks, because a level-triggered `EPOLLOUT` is true for almost
//! every socket and would stop the loop from ever sleeping. The shared engine
//! owns the cached readiness, the slot table and every stream, datagram and
//! Unix-domain operation; this module supplies the `epoll` registration calls,
//! the public handle types and the read-side cache gating.
//!
//! ## Edge-triggered read invariant
//!
//! An edge is reported once per readiness transition, so a consumer must
//! either drain the socket to `EAGAIN` or carry the "may still hold data"
//! knowledge back to the next wait:
//!
//! - a plain single read that returns fewer bytes than its capacity proved the
//!   queue empty, so it clears the cached read bits and the next receive may
//!   park;
//! - a read that filled the whole capacity may leave bytes queued and keeps
//!   the cached bits, so the next receive reuses them and never waits for an
//!   edge the kernel will not repeat;
//! - a zero-byte read is end of stream, whose cached bits keep answering.
//!
//! `EPOLL_CTL_MOD` runs only when the registered interest mode changes, and a
//! rejected change clears the cached ready bits and is reported to the next
//! wait instead of being treated as readiness.

use std::{
  cell::RefCell,
  future::Future,
  mem::size_of,
  net::{TcpStream, UdpSocket},
  os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, RawFd},
  rc::{Rc, Weak},
};

use hio_buf::{ManagedBuf, ManagedBufPool};
use hio_linux_sys::topo::current_cpu;
use hio_reactor::{
  RD_ASSUMED, RD_ERR, RD_READY, ReactorHost, ReadyEvent, Sock as ReactorSock, SockReady,
  UnboundSock as ReactorUnbound, WR_READY,
  net::{
    buf_pool_new, sock_adopt, sock_close, sock_from_std_tcp, sock_from_std_udp,
    sock_from_std_udp_with_cfg, sock_open,
  },
};
use hio_slab::ReadyKey;
#[cfg(feature = "tcp")]
use hio_trait::AsKtlsFd;
use hio_trait::{Domain, IoResult, NetDriver, NetStdDriver, ReclaimHook, SockCfg, SockType};
use libc::{
  EPOLLERR, EPOLLHUP, EPOLLIN, EPOLLOUT, EPOLLRDHUP, EPOLLRDNORM, MSG_CMSG_CLOEXEC, MSG_NOSIGNAL,
  SOL_SOCKET, c_int, c_void,
};

use crate::epoll::{DriverInner, EpollDriver, defer_release, defer_write_interest};

/// Largest size of the `EpollSock` handle body.
///
/// The 128-byte budget of one parked stream is shared between this 24-byte
/// handle, its readiness slot and the parked waiter state; the constant only
/// pins the handle's own share of that budget.
const SOCK_BYTE_MAX: usize = 24;

/// `SO_BUSY_POLL`: microseconds the network stack may poll before sleeping.
///
/// The `libc` crate omits this Linux option, so it carries the value from
/// `<asm-generic/socket.h>`, except on sparc whose socket options use its own
/// numbering.
#[cfg(not(target_arch = "sparc64"))]
const SO_BUSY_POLL: c_int = 46;
/// `SO_BUSY_POLL` on sparc, from `<asm/socket.h>`.
#[cfg(target_arch = "sparc64")]
const SO_BUSY_POLL: c_int = 0x30;

/// `SO_INCOMING_CPU`: CPU the socket expects its incoming packets on.
///
/// Declared here for the same reason as [`SO_BUSY_POLL`].
#[cfg(not(target_arch = "sparc64"))]
const SO_INCOMING_CPU: c_int = 49;
/// `SO_INCOMING_CPU` on sparc, from `<asm/socket.h>`.
#[cfg(target_arch = "sparc64")]
const SO_INCOMING_CPU: c_int = 0x33;

/// Applies the loop's socket busy-poll budget and expected CPU to `fd`.
///
/// Both settings are best effort: an unsupported option or a socket the kernel
/// refuses simply keeps the default interrupt path, and adoption still
/// succeeds. The expected CPU follows the CPU this thread currently runs on,
/// which the runtime has already pinned when placement is in force.
fn tune_adopted_sock(fd: RawFd, busy_poll_us: u32) {
  if busy_poll_us == 0 {
    return;
  }
  let budget = c_int::try_from(busy_poll_us).unwrap_or(c_int::MAX);
  set_sock_opt(fd, SO_BUSY_POLL, budget);
  if let Some(cpu) = current_cpu() {
    let cpu = c_int::try_from(cpu).unwrap_or(0);
    set_sock_opt(fd, SO_INCOMING_CPU, cpu);
  }
}

/// Sets one integer socket option, ignoring a kernel refusal.
fn set_sock_opt(fd: RawFd, opt: c_int, value: c_int) {
  // SAFETY: `fd` is a live socket during adoption, `value` is one readable
  // integer, and the kernel copies exactly `size_of::<c_int>()` bytes.
  unsafe {
    libc::setsockopt(
      fd,
      SOL_SOCKET,
      opt,
      (&raw const value).cast::<c_void>(),
      size_of::<c_int>() as libc::socklen_t,
    );
  }
}

/// Configured socket that no loop owns yet.
///
/// The handle carries linear ownership and is `Send`, so it moves by value to
/// the core that adopts it. Dropping it only closes the descriptor.
pub struct UnboundSock(pub(crate) ReactorUnbound);

impl UnboundSock {
  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    self.0.domain()
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    self.0.sock_type()
  }
}

impl AsRawFd for UnboundSock {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.0.as_raw_fd()
  }
}

impl AsFd for UnboundSock {
  #[inline]
  fn as_fd(&self) -> BorrowedFd<'_> {
    self.0.as_fd()
  }
}

/// Socket handle adopted by one loop.
///
/// The value is `!Send` because it holds the single-core readiness state of its
/// socket; it lives and dies on that loop's thread.
pub struct EpollSock(pub(crate) ReactorSock<EpollDriver>);

const _: () = assert!(size_of::<EpollSock>() <= SOCK_BYTE_MAX);

impl EpollSock {
  /// Raw descriptor, or `-1` once a close took ownership.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    self.0.raw_fd()
  }

  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    self.0.domain()
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    self.0.sock_type()
  }
}

impl AsRawFd for EpollSock {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.0.as_raw_fd()
  }
}

#[cfg(feature = "tcp")]
impl AsKtlsFd for EpollSock {}

/// Handle to one managed buffer pool owned by a loop.
pub type EpollBufPool = ManagedBufPool;

/// Buffer borrowed from a [`EpollBufPool`] and returned on drop.
pub type EpollManagedBuf = ManagedBuf;

/// Cached read bits a completed read consumes.
///
/// `RD_ASSUMED` belongs here as well: it only lets the first receive skip a
/// wait, and keeping it after that receive would make every later receive probe
/// the kernel again even though the cache was just cleared.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) const READ_SPEC: u8 = RD_READY | RD_ASSUMED;

/// Clears the speculative read bits only when a completed read drained the
/// socket.
///
/// A read shorter than the whole capacity proves the kernel had nothing more
/// queued, so the next receive parks. A full window may leave bytes queued and
/// an edge-triggered socket that stays readable never reports another edge:
/// keeping the cached bit is what lets the next receive reach the kernel
/// directly instead of waiting forever. A zero-byte result is the peer
/// half-close, whose cached bits already answer every later read.
#[cfg(any(feature = "tcp", feature = "uds"))]
#[inline]
pub fn note_stream_read(ready: &SockReady, read: usize, cap: usize) {
  if read != 0 && read < cap {
    ready.clear(READ_SPEC);
  }
}

/// Builds the readiness report of one Linux `epoll` event.
///
/// The report carries no byte hint: `EPOLLIN` announces no count under either
/// edge or level triggering, and probing the socket with `FIONREAD` would cost
/// one syscall per event. The managed receive instead sizes its block from the
/// socket's adaptive `SizeClass`; under `EPOLLET` it also relies on the cached
/// read bits to learn whether the socket may still hold data.
pub(crate) fn ready_event(event_mask: u32) -> ReadyEvent {
  ReadyEvent {
    readable: event_mask & (EPOLLIN | EPOLLRDNORM) as u32 != 0,
    writable: event_mask & EPOLLOUT as u32 != 0,
    eof: event_mask & EPOLLRDHUP as u32 != 0,
    err: event_mask & (EPOLLERR | EPOLLHUP) as u32 != 0,
    hint: None,
  }
}

impl ReactorHost for EpollDriver {
  type Inner = DriverInner;

  fn inner_rc(&self) -> &Rc<RefCell<DriverInner>> {
    self.inner()
  }

  fn register_sock(
    inner: &mut DriverInner,
    fd: RawFd,
    ready: &Rc<SockReady>,
  ) -> IoResult<ReadyKey> {
    inner.register_sock(fd, ready)
  }

  fn unregister_sock(inner: &mut DriverInner, key: ReadyKey, fd: Option<RawFd>, _registered: bool) {
    if let Some(fd) = fd {
      inner.unregister_sock(key, fd);
    }
  }

  fn defer_unregister(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, fd: OwnedFd) {
    defer_release(owner, key, fd);
  }

  fn set_write_interest(
    inner: &mut DriverInner,
    key: ReadyKey,
    fd: RawFd,
    on: bool,
  ) -> IoResult<()> {
    inner.set_write_interest(key, fd, on)
  }

  fn defer_write_interest(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, on: bool) {
    defer_write_interest(owner, key, on);
  }

  fn add_reclaim(inner: &mut DriverInner, hook: Weak<dyn ReclaimHook>) {
    inner.add_reclaim(hook);
  }

  const WRITE_MASK: u8 = WR_READY | RD_ERR;
  const CLEAR_READ: u8 = RD_READY | RD_ASSUMED | RD_ERR;
  const CLEAR_READ_KERNEL: u8 = Self::CLEAR_READ;
  const CLEAR_WRITE: u8 = WR_READY | RD_ERR;
  const SEND_FLAG: c_int = MSG_NOSIGNAL;
  const RECV_FLAG: c_int = MSG_CMSG_CLOEXEC;

  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  fn note_stream_read(ready: &SockReady, read: usize, cap: usize) {
    note_stream_read(ready, read, cap);
  }
}

impl NetDriver for EpollDriver {
  type UnboundSock = UnboundSock;
  type Sock = EpollSock;
  type BufPool = EpollBufPool;
  type ManagedBuf = EpollManagedBuf;

  fn sock_open(&self, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<Self::UnboundSock> {
    sock_open(domain, ty, cfg).map(UnboundSock)
  }

  fn sock_adopt(&self, unbound: Self::UnboundSock) -> IoResult<Self::Sock> {
    tune_adopted_sock(unbound.0.as_raw_fd(), self.cfg().net_busy_poll_us);
    sock_adopt(self, unbound.0).map(EpollSock)
  }

  fn buf_pool_new(&self, buf_cap: u16, buf_len: u32) -> IoResult<Self::BufPool> {
    buf_pool_new(self, buf_cap, buf_len)
  }

  #[inline]
  fn buf_acquire(&self, pool: &EpollBufPool) -> IoResult<EpollManagedBuf> {
    pool.acquire()
  }

  fn sock_close<'a>(&'a self, sock: Self::Sock) -> impl Future<Output = IoResult<()>> + use<'a> {
    let result = sock_close(self, sock.0);
    async move { result }
  }
}

impl NetStdDriver for EpollDriver {
  fn sock_from_std_tcp(&self, sock: TcpStream) -> IoResult<Self::Sock> {
    tune_adopted_sock(sock.as_raw_fd(), self.cfg().net_busy_poll_us);
    sock_from_std_tcp(self, sock).map(EpollSock)
  }

  fn sock_from_std_udp(&self, sock: UdpSocket) -> IoResult<Self::Sock> {
    tune_adopted_sock(sock.as_raw_fd(), self.cfg().net_busy_poll_us);
    sock_from_std_udp(self, sock).map(EpollSock)
  }

  fn sock_from_std_udp_with_cfg(&self, sock: UdpSocket, cfg: &SockCfg) -> IoResult<Self::Sock> {
    tune_adopted_sock(sock.as_raw_fd(), self.cfg().net_busy_poll_us);
    sock_from_std_udp_with_cfg(self, sock, cfg).map(EpollSock)
  }
}

#[cfg(all(test, any(feature = "tcp", feature = "udp", feature = "uds")))]
mod test {
  use std::task::{Context, Waker};

  use hio_reactor::{RD_ASSUMED, RD_EOF, RD_ERR, RD_READY, SockReady, WR_READY};

  use super::*;

  /// A peer half-close must not look like writability to a parked writer.
  #[test]
  fn peer_half_close_keeps_a_writer_parked() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    // A fresh socket assumes writability, so drop it before the event: only a
    // kernel report may set it again.
    ready.clear(WR_READY);
    let mut cx = Context::from_waker(Waker::noop());
    assert!(
      ready
        .poll_write(&mut cx, EpollDriver::WRITE_MASK)
        .is_pending()
    );
    let mut waker_li = Vec::new();
    ready.on_event(
      ReadyEvent {
        readable: false,
        writable: false,
        eof: true,
        err: false,
        hint: None,
      },
      EpollDriver::WRITE_MASK,
      &mut waker_li,
    );
    assert!(ready.has(RD_EOF), "the half-close was not cached");
    assert!(
      !ready.has(EpollDriver::WRITE_MASK),
      "a half-close satisfied a write"
    );
    assert!(waker_li.is_empty(), "a half-close woke a writer");
    assert!(
      ready
        .poll_write(&mut cx, EpollDriver::WRITE_MASK)
        .is_pending(),
      "the writer was unparked by a half-close"
    );
  }

  /// A completed stream read drops every speculative read bit.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[test]
  fn completed_read_clears_the_speculative_bits() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    let mut waker_li = Vec::new();
    assert!(ready.has(RD_ASSUMED), "adoption assumes one readable read");
    note_stream_read(&ready, 3, 4);
    assert!(
      !ready.has(READ_SPEC),
      "the answered read must leave no speculative bit behind"
    );
    assert!(
      ready.has(WR_READY),
      "a read must not disturb the write side"
    );
    // A zero-byte result is the half-close, which must keep answering without
    // parking again.
    ready.on_event(
      ReadyEvent {
        readable: false,
        writable: false,
        eof: true,
        err: false,
        hint: None,
      },
      EpollDriver::WRITE_MASK,
      &mut waker_li,
    );
    ready.clear(READ_SPEC);
    ready.on_event(
      ReadyEvent {
        readable: true,
        writable: false,
        eof: true,
        err: false,
        hint: None,
      },
      EpollDriver::WRITE_MASK,
      &mut waker_li,
    );
    note_stream_read(&ready, 0, 16);
    assert!(ready.has(RD_READY), "end of stream must stay cached");
    assert!(ready.has(RD_EOF), "the half-close must stay cached");
  }

  /// A readable clear happens only when the read proved the socket drained.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[test]
  fn full_window_keeps_the_bit_of_a_maybe_readable_socket() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    let mut waker_li = Vec::new();
    ready.on_event(
      ReadyEvent {
        readable: true,
        writable: false,
        eof: false,
        err: false,
        hint: None,
      },
      EpollDriver::WRITE_MASK,
      &mut waker_li,
    );
    note_stream_read(&ready, 64, 64);
    assert!(
      ready.has(RD_READY),
      "a full window may leave bytes queued, so the bit stays"
    );
    note_stream_read(&ready, 63, 64);
    assert!(
      !ready.has(READ_SPEC),
      "a short window proved the socket drained"
    );
  }

  /// A retry drops its own cached bits and a stale error, never the half-close.
  #[test]
  fn clear_mask_keeps_half_close_and_drops_stale_error() {
    let ready = SockReady::detached(Domain::V4, SockType::Stream);
    let mut waker_li = Vec::new();
    ready.on_event(
      ReadyEvent {
        readable: true,
        writable: true,
        eof: true,
        err: true,
        hint: None,
      },
      EpollDriver::WRITE_MASK,
      &mut waker_li,
    );
    ready.clear(EpollDriver::CLEAR_READ);
    assert!(ready.has(WR_READY), "the write bit must stay");
    assert!(ready.has(RD_EOF), "the half-close must stay");
    assert!(
      !ready.has(RD_READY | RD_ASSUMED | RD_ERR),
      "a read retry must drop the read bits and the stale error"
    );
    ready.on_event(
      ReadyEvent {
        readable: true,
        writable: true,
        eof: true,
        err: true,
        hint: None,
      },
      EpollDriver::WRITE_MASK,
      &mut waker_li,
    );
    ready.clear(EpollDriver::CLEAR_WRITE);
    assert!(ready.has(RD_EOF), "the half-close must stay");
    assert!(
      !ready.has(WR_READY | RD_ERR),
      "a write retry must drop the write bit and the stale error"
    );
  }
}
