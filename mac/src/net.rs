#![cfg(all(target_os = "macos", feature = "net"))]

//! macOS socket handles on top of the shared readiness engine.
//!
//! Darwin's `kqueue` reports readiness on an edge, so a socket registers both
//! filters exactly once when it is adopted and keeps them for its whole life:
//! readiness arrives only when the kernel state changes, and a wait never
//! issues a change call. The shared engine owns the cached readiness, the slot
//! table and every stream, datagram and Unix-domain operation; this module
//! supplies the `kevent64` staging calls and the public handle types.

use std::{
  cell::RefCell,
  future::Future,
  mem::size_of,
  net::{TcpStream, UdpSocket},
  os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, RawFd},
  rc::{Rc, Weak},
};

use hio_buf::{ManagedBuf, ManagedBufPool};
use hio_reactor::{
  RD_EOF, RD_ERR, READ_KERNEL_MASK, READ_MASK, ReactorHost, ReadyEvent, Sock as ReactorSock,
  SockReady, UnboundSock as ReactorUnbound, WR_READY,
  net::{
    buf_pool_new, sock_adopt, sock_close, sock_from_std_tcp, sock_from_std_udp,
    sock_from_std_udp_with_cfg, sock_open,
  },
};
use hio_slab::ReadyKey;
#[cfg(feature = "tcp")]
use hio_trait::AsKtlsFd;
use hio_trait::{Domain, IoResult, NetDriver, NetStdDriver, ReclaimHook, SockCfg, SockType};
use libc::{EV_ADD, EV_CLEAR, EVFILT_READ, EVFILT_WRITE, c_int, kevent64_s};

use crate::kqueue::{DriverInner, MacDriver, PendingReg, defer_release};

/// Largest size a socket handle may occupy, asserted to stay at or under
/// 24 bytes so a stream keeps its slab footprint small.
const SOCK_BYTE_MAX: usize = 24;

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
/// socket and a weak reference to the loop that owns its slot; it lives and
/// dies on that loop's thread. The descriptor and the two registered filters
/// share one [`ReadyKey`], so the kernel event of either filter resolves to the
/// same [`SockReady`].
pub struct MacSock(pub(crate) ReactorSock<MacDriver>);

const _: () = assert!(size_of::<MacSock>() <= SOCK_BYTE_MAX);

impl MacSock {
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

impl AsRawFd for MacSock {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.0.as_raw_fd()
  }
}

#[cfg(feature = "tcp")]
impl AsKtlsFd for MacSock {}

/// Handle to one managed buffer pool owned by a loop.
pub type MacBufPool = ManagedBufPool;

/// Buffer borrowed from a [`MacBufPool`] and returned on drop.
pub type MacManagedBuf = ManagedBuf;

/// Builds the readiness report of one `kevent64` event.
pub(crate) fn ready_event(filter: i16, eof: bool, err: bool, hint: Option<u32>) -> ReadyEvent {
  ReadyEvent {
    readable: filter == EVFILT_READ,
    writable: filter == EVFILT_WRITE,
    eof,
    err,
    hint,
  }
}

impl ReactorHost for MacDriver {
  type Inner = DriverInner;

  fn inner_rc(&self) -> &Rc<RefCell<DriverInner>> {
    self.inner()
  }

  fn register_sock(
    inner: &mut DriverInner,
    fd: RawFd,
    ready: &Rc<SockReady>,
  ) -> IoResult<ReadyKey> {
    // One adoption stages both filters for the whole life of the handle:
    // `EV_CLEAR` turns each filter edge triggered, so steady-state traffic
    // needs no further change call. The changes ride the next wait instead of
    // a dedicated `kevent64` call, which folds a fresh connection into the turn
    // that already has to wait. `EV_RECEIPT` is omitted on purpose: a receipt
    // would force that turn to flush the list separately.
    let key = inner.reactor.ready.register(Rc::downgrade(ready));
    // Recorded so the watch layer can reject a raw-descriptor knote that would
    // silently replace one of the staged socket filters below.
    inner.sock_key_by_fd.insert(fd, key);
    let udata = key.encode();
    let flag = EV_ADD | EV_CLEAR;
    // The pair is recorded beside the changes, so the turn that submits them
    // marks the socket through the pointer it already holds instead of
    // decoding every change and looking its slot up again. The index is relative
    // to the staged front, which the consumed prefix of an earlier submission
    // leaves untouched.
    let end_idx = (inner.change_li.len() - inner.change_head) + 1;
    inner.pending_reg_li.push(PendingReg {
      key,
      ready: Rc::clone(ready),
      end_idx,
    });
    for filter in [EVFILT_READ, EVFILT_WRITE] {
      inner.stage_change(kevent64_s {
        ident: fd as u64,
        filter,
        flags: flag,
        fflags: 0,
        data: 0,
        udata,
        ext: [0, 0],
      });
    }
    Ok(key)
  }

  fn unregister_sock(inner: &mut DriverInner, key: ReadyKey, fd: Option<RawFd>, registered: bool) {
    if !registered {
      inner.purge_pending(key);
    }
    // Only a key match drops the entry: the descriptor number may already
    // belong to a later adoption.
    if let Some(fd) = fd
      && inner
        .sock_key_by_fd
        .get(&fd)
        .is_some_and(|&held| held == key)
    {
      inner.sock_key_by_fd.remove(&fd);
    }
    inner.reactor.ready.unregister(key);
  }

  fn defer_unregister(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, fd: OwnedFd) {
    defer_release(owner, key, fd);
  }

  fn set_write_interest(
    _inner: &mut DriverInner,
    _key: ReadyKey,
    _fd: RawFd,
    _on: bool,
  ) -> IoResult<()> {
    Ok(())
  }

  fn defer_write_interest(_owner: &Weak<RefCell<DriverInner>>, _key: ReadyKey, _on: bool) {}

  fn add_reclaim(inner: &mut DriverInner, hook: Weak<dyn ReclaimHook>) {
    inner.reactor.add_reclaim(hook);
  }

  const WRITE_MASK: u8 = WR_READY | RD_EOF | RD_ERR;
  const CLEAR_READ: u8 = READ_MASK;
  const CLEAR_READ_KERNEL: u8 = READ_KERNEL_MASK;
  const CLEAR_WRITE: u8 = WR_READY | RD_EOF | RD_ERR;
  const SEND_FLAG: c_int = 0;
  const RECV_FLAG: c_int = 0;
}

impl NetDriver for MacDriver {
  type UnboundSock = UnboundSock;
  type Sock = MacSock;
  type BufPool = MacBufPool;
  type ManagedBuf = MacManagedBuf;

  fn sock_open(&self, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<Self::UnboundSock> {
    sock_open(domain, ty, cfg).map(UnboundSock)
  }

  fn sock_adopt(&self, unbound: Self::UnboundSock) -> IoResult<Self::Sock> {
    sock_adopt(self, unbound.0).map(MacSock)
  }

  fn buf_pool_new(&self, buf_cap: u16, buf_len: u32) -> IoResult<Self::BufPool> {
    buf_pool_new(self, buf_cap, buf_len)
  }

  #[inline]
  fn buf_acquire(&self, pool: &MacBufPool) -> IoResult<MacManagedBuf> {
    pool.acquire()
  }

  fn sock_close<'a>(&'a self, sock: Self::Sock) -> impl Future<Output = IoResult<()>> + use<'a> {
    let result = sock_close(self, sock.0);
    async move { result }
  }
}

impl NetStdDriver for MacDriver {
  fn sock_from_std_tcp(&self, sock: TcpStream) -> IoResult<Self::Sock> {
    sock_from_std_tcp(self, sock).map(MacSock)
  }

  fn sock_from_std_udp(&self, sock: UdpSocket) -> IoResult<Self::Sock> {
    sock_from_std_udp(self, sock).map(MacSock)
  }

  fn sock_from_std_udp_with_cfg(&self, sock: UdpSocket, cfg: &SockCfg) -> IoResult<Self::Sock> {
    sock_from_std_udp_with_cfg(self, sock, cfg).map(MacSock)
  }
}

#[cfg(test)]
#[path = "../tests/unit/net.rs"]
pub(crate) mod test;
