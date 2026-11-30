//! Lazily created buffer pools shared by one core.
//!
//! A connection spends nothing on buffers until it first needs one. The driver
//! pool that serves managed receives is created on the first call to
//! [`NetBufPool::driver_pool`], and the local arena pool that serves protocol
//! state is created on the first call to [`NetBufPool::local_pool`]. A pool that
//! is never touched allocates no memory, so a program that only uses plain
//! sockets never pays for either.
//!
//! The local pool registers itself with the entered [`hio_exec::CoreContext`] as
//! a 1 Hz reclaim hook, so idle arenas are released while the core keeps
//! running. [`NetBufPool::trim_idle_rss`] offers the same trimming opportunity
//! by hand without forcing a pool into existence.

use alloc::rc::Rc;
use core::{
  cell::{Cell, OnceCell},
  marker::PhantomData,
};

use hio_buf::{BufPool, PoolCfg, PooledBuf, SizeClass};
use hio_exec::ReclaimId;
use hio_trait::{IoResult, NetDriver, ReclaimHook};

use crate::error::{NetError, Result};

/// Buffers a fresh [`NetBufPool`] asks its driver to create.
pub const DEFAULT_DRIVER_BUF_CAP: u16 = 64;

/// Bytes in one driver buffer of a fresh [`NetBufPool`].
pub const DEFAULT_DRIVER_BUF_LEN: u32 = 4096;

/// Sizes requested when a [`NetBufPool`] creates its two backing pools.
///
/// The driver part describes the managed receive pool owned by the network
/// backend; the local part is the policy of the arena pool owned by this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetBufPoolCfg {
  /// Number of buffers the driver pool holds.
  driver_buf_cap: u16,
  /// Bytes in every driver buffer.
  driver_buf_len: u32,
  /// Policy of the local arena pool.
  local_cfg: PoolCfg,
}

impl NetBufPoolCfg {
  /// Default configuration: [`DEFAULT_DRIVER_BUF_CAP`] buffers of
  /// [`DEFAULT_DRIVER_BUF_LEN`] bytes and the default local pool policy.
  #[inline]
  pub const fn new() -> Self {
    Self {
      driver_buf_cap: DEFAULT_DRIVER_BUF_CAP,
      driver_buf_len: DEFAULT_DRIVER_BUF_LEN,
      local_cfg: PoolCfg::new(),
    }
  }

  /// Sets the number of buffers the driver pool holds.
  #[inline]
  pub const fn with_driver_buf_cap(mut self, cap: u16) -> Self {
    self.driver_buf_cap = cap;
    self
  }

  /// Sets the byte length of every driver buffer.
  #[inline]
  pub const fn with_driver_buf_len(mut self, len: u32) -> Self {
    self.driver_buf_len = len;
    self
  }

  /// Sets the policy of the local arena pool.
  #[inline]
  pub const fn with_local_cfg(mut self, cfg: PoolCfg) -> Self {
    self.local_cfg = cfg;
    self
  }

  /// Number of buffers the driver pool holds.
  #[inline]
  pub const fn driver_buf_cap(&self) -> u16 {
    self.driver_buf_cap
  }

  /// Byte length of every driver buffer.
  #[inline]
  pub const fn driver_buf_len(&self) -> u32 {
    self.driver_buf_len
  }

  /// Policy of the local arena pool.
  #[inline]
  pub const fn local_cfg(&self) -> PoolCfg {
    self.local_cfg
  }
}

impl Default for NetBufPoolCfg {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Buffer pools of one core, both created on first use.
///
/// The value is deliberately `!Send + !Sync`: a driver pool belongs to the loop
/// of its core and a local arena pool counts its owners without an atomic
/// instruction. Sharing one pool between threads is therefore a compile error
/// rather than a data race.
pub struct NetBufPool<D: NetDriver> {
  /// Sizes used when a pool is created.
  cfg: NetBufPoolCfg,
  /// Managed receive pool owned by the driver, created on first use.
  driver_pool: OnceCell<D::BufPool>,
  /// Local arena pool, created on first use.
  local_pool: OnceCell<Rc<BufPool>>,
  /// Reclaim hook handle returned by the entered core context.
  reclaim_id: Cell<Option<ReclaimId>>,
  /// Keeps the value `!Send + !Sync`.
  _not_send: PhantomData<*mut ()>,
}

impl<D: NetDriver> NetBufPool<D> {
  /// Creates an uninitialised pool with the default configuration.
  ///
  /// Neither backing pool is created, so this call performs no heap
  /// allocation.
  #[inline]
  pub fn new() -> Self {
    Self::from_cfg(NetBufPoolCfg::new())
  }

  /// Creates an uninitialised pool with an explicit configuration.
  ///
  /// Returns [`NetError::ZeroBufPoolCfg`] when the driver capacity or buffer
  /// length is zero, because such a pool could never hand out a buffer. The
  /// call performs no heap allocation on either path.
  pub fn with_cfg(cfg: NetBufPoolCfg) -> Result<Self> {
    if cfg.driver_buf_cap == 0 || cfg.driver_buf_len == 0 {
      return Err(NetError::ZeroBufPoolCfg);
    }
    Ok(Self::from_cfg(cfg))
  }

  /// Builds an uninitialised pool around a configuration that was validated by
  /// the caller.
  #[inline]
  fn from_cfg(cfg: NetBufPoolCfg) -> Self {
    Self {
      cfg,
      driver_pool: OnceCell::new(),
      local_pool: OnceCell::new(),
      reclaim_id: Cell::new(None),
      _not_send: PhantomData,
    }
  }

  /// Configuration this pool was created with.
  #[inline]
  pub fn cfg(&self) -> NetBufPoolCfg {
    self.cfg
  }

  /// Whether the driver pool was already created.
  #[inline]
  pub fn is_driver_init(&self) -> bool {
    self.driver_pool.get().is_some()
  }

  /// Whether the local arena pool was already created.
  #[inline]
  pub fn is_local_init(&self) -> bool {
    self.local_pool.get().is_some()
  }

  /// Whether the local pool registered itself as a reclaim hook.
  #[inline]
  pub fn is_reclaim_registered(&self) -> bool {
    self.reclaim_id.get().is_some()
  }

  /// Borrows the driver pool, creating it on the first call.
  ///
  /// The `driver` argument takes effect on the first call only: the pool it
  /// builds is cached for the lifetime of this holder, so every later call must
  /// pass the same driver or the returned pool belongs to the first one.
  ///
  /// A failed creation is not cached: the next call asks the driver again
  /// instead of returning the same error forever.
  pub fn driver_pool(&self, driver: &D) -> IoResult<&D::BufPool> {
    if let Some(pool) = self.driver_pool.get() {
      return Ok(pool);
    }
    let pool = driver.buf_pool_new(self.cfg.driver_buf_cap, self.cfg.driver_buf_len)?;
    Ok(self.driver_pool.get_or_init(|| pool))
  }

  /// Borrows the local arena pool, creating it on the first call.
  ///
  /// When a [`hio_exec::CoreContext`] is entered, the new pool registers itself
  /// for the 1 Hz reclaim tick. Outside a context it simply stays unregistered,
  /// so a pool may be built before the core loop starts.
  pub fn local_pool(&self) -> &BufPool {
    self.local_pool_rc_ref()
  }

  /// Returns a shared owner of the local arena pool, creating it on the first
  /// call.
  ///
  /// A protocol layer that keeps this handle serves its own buffers from the
  /// same 1 Hz-reclaimed pool as the connections of the core instead of
  /// allocating a private one that is never trimmed.
  pub fn local_pool_rc(&self) -> Rc<BufPool> {
    Rc::clone(self.local_pool_rc_ref())
  }

  /// Registers the existing local arena pool with the entered core context.
  ///
  /// A pool that was created before the core loop started has no reclaim hook
  /// yet, so the request path calls this once a context is entered. The call is
  /// idempotent and never creates the pool, which keeps the zero-allocation
  /// promise of a pool that no operation touched.
  pub fn register_reclaim(&self) {
    if self.reclaim_id.get().is_some() {
      return;
    }
    let Some(pool) = self.local_pool.get() else {
      return;
    };
    let hook = Rc::clone(pool) as Rc<dyn ReclaimHook>;
    if let Ok(id) = hio_exec::try_register_reclaim(hook) {
      self.reclaim_id.set(Some(id));
    }
  }

  /// Borrows the shared owner behind [`Self::local_pool`].
  fn local_pool_rc_ref(&self) -> &Rc<BufPool> {
    self.local_pool.get_or_init(|| {
      let rc = Rc::new(BufPool::with_cfg(self.cfg.local_cfg));
      let hook = Rc::clone(&rc) as Rc<dyn ReclaimHook>;
      if let Ok(id) = hio_exec::try_register_reclaim(hook) {
        self.reclaim_id.set(Some(id));
      }
      rc
    })
  }

  /// Rents one local block of `class`.
  #[inline]
  pub fn alloc_class(&self, class: SizeClass) -> PooledBuf {
    self.local_pool().alloc(class)
  }

  /// Offers one idle-memory trim to the local pool when it already exists.
  ///
  /// A pool that was never touched stays untouched, which keeps the zero
  /// allocation promise of [`NetBufPool::new`].
  pub fn trim_idle_rss(&self, now_ns: u64) {
    if let Some(pool) = self.local_pool.get() {
      pool.on_reclaim(now_ns);
    }
  }
}

impl<D: NetDriver> Default for NetBufPool<D> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<D: NetDriver> Drop for NetBufPool<D> {
  fn drop(&mut self) {
    if let Some(id) = self.reclaim_id.take() {
      let _ = hio_exec::unregister_reclaim(id);
    }
  }
}
