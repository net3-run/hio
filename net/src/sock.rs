//! Socket options, owned socket wrappers and linear unbound handles shared by
//! every backend.
//!
//! [`SockOpt`] is a thin, copyable builder over the contract's [`SockCfg`], so a
//! protocol layer can describe the options of a socket without naming the
//! contract type on every call. [`Unbound`] wraps a configured but still unowned
//! socket handle:
//! it moves across threads by plain value, carries no reference to a driver, and
//! is adopted on the target core exactly once through
//! [`hio_trait::NetDriver::sock_adopt`]. [`OwnedSock`] is the opposite end of
//! that lifetime: one registered handle plus the core that drives it, released
//! on drop or moved into a driver completion by value.
//!
//! [`NetCore`] holds the driver and the buffer pool of one core behind a single
//! shared allocation. Cloning it only bumps one reference count, so every
//! connection of a task tree shares the same pools without a lock and the
//! handle stays one word wide.

use alloc::rc::Rc;
use core::{mem::ManuallyDrop, ptr};

use hio_buf::BufPool;
use hio_trait::{AsDriverSock, AsKtlsFd, Domain, IoResult, KtlsKey, NetDriver, SockCfg, SockType};

// Imported only so the intra-doc link below resolves; a plain import would be
// reported as unused because doc links do not count as a use.
#[cfg(doc)]
use crate::error::NetError;
use crate::{
  error::Result,
  pool::{NetBufPool, NetBufPoolCfg},
};

/// Builder for the options applied before a socket is bound.
///
/// The value is a copyable wrapper over [`SockCfg`], so a protocol layer can
/// describe the options of a socket without naming the contract type on every
/// call. The two batch setters delegate to the contract, while the remaining
/// setters keep the convenience signatures a caller already uses (`usize`
/// buffer sizes and a plain `bool` for `IPV6_V6ONLY`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SockOpt(SockCfg);

impl SockOpt {
  /// Defaults: no address or port reuse, Nagle enabled, operating-system sized
  /// buffers, the default `IPV6_V6ONLY` setting and fragmentation allowed.
  #[inline]
  pub const fn new() -> Self {
    Self(SockCfg::new())
  }

  /// Selects address reuse.
  #[inline]
  pub const fn with_reuse_addr(mut self, enabled: bool) -> Self {
    self.0 = self.0.with_reuse_addr(enabled);
    self
  }

  /// Selects port reuse.
  #[inline]
  pub const fn with_reuse_port(mut self, enabled: bool) -> Self {
    self.0 = self.0.with_reuse_port(enabled);
    self
  }

  /// Enables address and port reuse together.
  #[inline]
  pub const fn with_reuse_addr_port(mut self) -> Self {
    self.0 = self.0.with_reuse_addr_port();
    self
  }

  /// Selects whether Nagle's algorithm is disabled.
  #[inline]
  pub const fn with_nodelay(mut self, enabled: bool) -> Self {
    self.0 = self.0.with_nodelay(enabled);
    self
  }

  /// Sets the requested send buffer size in bytes.
  #[inline]
  pub const fn with_snd_buf(mut self, size: usize) -> Self {
    self.0 = self.0.with_snd_buf(Some(size));
    self
  }

  /// Sets the requested receive buffer size in bytes.
  #[inline]
  pub const fn with_rcv_buf(mut self, size: usize) -> Self {
    self.0 = self.0.with_rcv_buf(Some(size));
    self
  }

  /// Sets the requested send and receive buffer sizes in bytes.
  #[inline]
  pub const fn with_buf_size(mut self, snd: usize, rcv: usize) -> Self {
    self.0 = self.0.with_buf_size(snd, rcv);
    self
  }

  /// Selects the `IPV6_V6ONLY` setting.
  #[inline]
  pub const fn with_v6_only(mut self, enabled: bool) -> Self {
    self.0 = self.0.with_v6_only(Some(enabled));
    self
  }

  /// Selects whether the kernel may fragment an oversized datagram.
  #[inline]
  pub const fn with_dont_frag(mut self, enabled: bool) -> Self {
    self.0 = self.0.with_dont_frag(enabled);
    self
  }

  /// Sets the `TCP_DEFER_ACCEPT` timeout of a listener, in seconds.
  #[inline]
  pub const fn with_tcp_defer_accept(mut self, sec: u32) -> Self {
    self.0 = self.0.with_tcp_defer_accept(Some(sec));
    self
  }

  /// Borrows the underlying contract options.
  #[inline]
  pub const fn as_cfg(&self) -> &SockCfg {
    &self.0
  }

  /// Returns the underlying contract options by value.
  #[inline]
  pub const fn into_cfg(self) -> SockCfg {
    self.0
  }
}

impl From<SockCfg> for SockOpt {
  #[inline]
  fn from(cfg: SockCfg) -> Self {
    Self(cfg)
  }
}

impl From<SockOpt> for SockCfg {
  #[inline]
  fn from(opt: SockOpt) -> Self {
    opt.0
  }
}

/// A configured socket handle that no core loop owns yet.
///
/// The value is `Send + 'static` because its only field,
/// [`NetDriver::UnboundSock`], is `Send + 'static`; no `unsafe` implementation is
/// needed to move it to the core that will drive it. Adoption consumes the
/// handle exactly once, so a descriptor cannot be registered twice.
pub struct Unbound<D: NetDriver> {
  /// Handle produced by the driver and not yet registered on a loop.
  raw: D::UnboundSock,
}

impl<D: NetDriver> Unbound<D> {
  /// Opens and configures a socket handle that no loop owns yet.
  #[inline]
  pub fn open(driver: &D, domain: Domain, sock_type: SockType, opt: &SockOpt) -> IoResult<Self> {
    let raw = driver.sock_open(domain, sock_type, opt.as_cfg())?;
    Ok(Self { raw })
  }

  /// Wraps a handle produced elsewhere, such as one an accept handed back.
  ///
  /// Adoption is driven by the driver types alone, so the handle carries no
  /// separate family or kind.
  #[inline]
  pub fn from_raw(raw: D::UnboundSock) -> Self {
    Self { raw }
  }

  /// Registers the handle on `driver` and returns the owned socket.
  ///
  /// Must be called on the thread of the loop that will drive the socket and at
  /// most once per handle.
  #[inline]
  pub fn adopt(self, driver: &D) -> IoResult<D::Sock> {
    driver.sock_adopt(self.raw)
  }
}

/// A registered socket handle together with the core that drives it.
///
/// The handle is stored in [`ManuallyDrop`], so [`Self::close`] and
/// [`Self::into_parts`] move it into a driver completion or another wrapper
/// while the destructor releases it synchronously on the calling thread. Every
/// borrowed operation goes through [`Self::sock`], so a live value always owns a
/// handle and no operation can observe a released one.
pub struct OwnedSock<D: NetDriver> {
  /// Driver and pools of the owning core.
  core: NetCore<D>,
  /// Registered handle, moved out by [`Self::into_parts`] or the destructor.
  sock: ManuallyDrop<D::Sock>,
}

impl<D: NetDriver> OwnedSock<D> {
  /// Takes ownership of an already registered handle.
  #[inline]
  pub fn new(core: NetCore<D>, sock: D::Sock) -> Self {
    Self {
      core,
      sock: ManuallyDrop::new(sock),
    }
  }

  /// Driver and pools of the owning core.
  #[inline]
  pub fn core(&self) -> &NetCore<D> {
    &self.core
  }

  /// Registered handle.
  #[inline]
  pub fn sock(&self) -> &D::Sock {
    &self.sock
  }

  /// Takes the core and the handle back.
  #[inline]
  pub fn into_parts(self) -> (NetCore<D>, D::Sock) {
    // Wrapping the value keeps its destructor from running; each field is moved
    // out exactly once below.
    let mut this = ManuallyDrop::new(self);
    // SAFETY: `core` is a plain field of the leaked value and is not read again.
    let core = unsafe { ptr::read(&raw const this.core) };
    // SAFETY: `sock` is taken exactly once and never used afterwards.
    let sock = unsafe { ManuallyDrop::take(&mut this.sock) };
    (core, sock)
  }

  /// Closes the handle and awaits the driver completion.
  ///
  /// # Errors
  ///
  /// Forwards the driver close failure.
  pub async fn close(self) -> IoResult<()> {
    let (core, sock) = self.into_parts();
    core.driver().sock_close(sock).await
  }
}

impl<D: NetDriver> Drop for OwnedSock<D> {
  fn drop(&mut self) {
    // SAFETY: the destructor runs at most once and `into_parts` consumes the
    // value before it can be dropped, so the handle is still present here.
    let sock = unsafe { ManuallyDrop::take(&mut self.sock) };
    // Release on the calling thread; no close task is scheduled.
    self.core.driver().sock_drop(sock);
  }
}

/// Forwards the driver bridge to the owned handle.
impl<D: NetDriver> AsDriverSock<D> for OwnedSock<D> {
  #[inline]
  fn driver(&self) -> &Rc<D> {
    self.core.driver_rc()
  }

  #[inline]
  fn driver_sock(&self) -> &D::Sock {
    self.sock()
  }
}

/// Forwards the offload view to the owned handle.
impl<D: NetDriver> AsKtlsFd for OwnedSock<D>
where
  D::Sock: AsKtlsFd,
{
  #[inline]
  fn ktls_supported(&self) -> bool {
    self.sock().ktls_supported()
  }

  #[inline]
  fn ktls_raw_fd(&self) -> Option<i32> {
    self.sock().ktls_raw_fd()
  }

  #[inline]
  fn install_ktls(&self, tx: &KtlsKey, rx: &KtlsKey) -> IoResult<()> {
    self.sock().install_ktls(tx, rx)
  }
}

/// Driver and buffer pools of one core.
///
/// The whole handle is one [`Rc`], so cloning shares the driver and both pools
/// through a single reference count and an idle connection keeps no more than
/// one pointer. The value names no `Clone` bound on the driver: a backend
/// driver is never cloned, only shared.
pub struct NetCore<D: NetDriver> {
  /// Shared driver and pools of this core.
  inner: Rc<NetCoreInner<D>>,
}

/// State shared by every [`NetCore`] clone.
struct NetCoreInner<D: NetDriver> {
  /// Event loop driver of this core.
  driver: Rc<D>,
  /// Buffer pools shared by every connection of this core.
  pool: Rc<NetBufPool<D>>,
}

impl<D: NetDriver> NetCore<D> {
  /// Wraps `driver` with an uninitialised pool using the default configuration.
  #[inline]
  pub fn new(driver: Rc<D>) -> Self {
    Self::shared(driver, Rc::new(NetBufPool::new()))
  }

  /// Wraps `driver` with an uninitialised pool using an explicit configuration.
  ///
  /// Returns [`NetError::ZeroBufPoolCfg`] when the configuration
  /// uses a zero capacity or length.
  #[inline]
  pub fn with_pool_cfg(driver: Rc<D>, cfg: NetBufPoolCfg) -> Result<Self> {
    Ok(Self::shared(driver, Rc::new(NetBufPool::with_cfg(cfg)?)))
  }

  /// Boxes the driver and pool pair every clone shares.
  #[inline]
  fn shared(driver: Rc<D>, pool: Rc<NetBufPool<D>>) -> Self {
    Self {
      inner: Rc::new(NetCoreInner { driver, pool }),
    }
  }

  /// Driver of this core.
  #[inline]
  pub fn driver(&self) -> &D {
    self.inner.driver.as_ref()
  }

  /// Shared owner of the driver, for a caller that must store the handle.
  #[inline]
  pub fn driver_rc(&self) -> &Rc<D> {
    &self.inner.driver
  }

  /// Buffer pools shared by this core.
  #[inline]
  pub fn pool(&self) -> &NetBufPool<D> {
    self.inner.pool.as_ref()
  }

  /// Shared owner of the buffer pools.
  #[inline]
  pub fn pool_rc(&self) -> &Rc<NetBufPool<D>> {
    &self.inner.pool
  }

  /// Shared owner of the 1 Hz-reclaimed arena pool of this core.
  ///
  /// Protocol layers such as TLS or an HTTP codec keep this handle so their
  /// idle blocks are returned by the same reclaim tick as the connection
  /// buffers, instead of pinning a private pool for the whole connection.
  #[inline]
  pub fn shared_pool(&self) -> Rc<BufPool> {
    self.inner.pool.local_pool_rc()
  }

  /// Opens a socket handle that no loop owns yet.
  #[inline]
  pub fn open_unbound(
    &self,
    domain: Domain,
    sock_type: SockType,
    opt: &SockOpt,
  ) -> IoResult<Unbound<D>> {
    Unbound::open(self.driver(), domain, sock_type, opt)
  }
}

impl<D: NetDriver> Clone for NetCore<D> {
  #[inline]
  fn clone(&self) -> Self {
    Self {
      inner: Rc::clone(&self.inner),
    }
  }
}
