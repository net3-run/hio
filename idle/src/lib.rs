//! Ultra-compact idle TCP connection batch watch for `hio`.
//!
//! Servers holding tens of thousands of quiet connections move parked streams
//! into [`IdleTcpSet<D, T>`]. Parked descriptors live in a generation-checked,
//! page-reclaimable [`PagedGenSlab`](hio_slab::PagedGenSlab) alongside optional
//! caller metadata `T`, and can handle short non-blocking request/response
//! bursts directly via [`IdleTcpSet::try_recv`], [`IdleTcpSet::try_send`], and
//! [`IdleTcpSet::rearm`] without paying unpark/re-park round trips.

use std::future::Future;

use hio_net::NetCore;
use hio_slab::SlabKey;
use hio_tcp::TcpStream;
use hio_trait::{ErrorKind, IoError, IoResult, TcpDriver};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(feature = "mock")]
mod mock;
#[cfg(unix)]
mod unix;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::LinuxIdleSet;
#[cfg(target_os = "macos")]
pub use macos::MacIdleSet;
#[cfg(feature = "mock")]
pub use mock::MockIdleSet;
#[cfg(target_os = "windows")]
pub use windows::WinIdleSet;

/// Generation-checked handle naming one parked connection inside [`IdleTcpSet`].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct IdleKey(pub(crate) SlabKey);

impl IdleKey {
  /// Packs the handle into one 64-bit word.
  #[inline]
  pub const fn to_u64(self) -> u64 {
    self.0.to_u64()
  }

  /// Unpacks a word previously written by [`IdleKey::to_u64`].
  #[inline]
  pub const fn from_u64(raw: u64) -> Self {
    Self(SlabKey::from_u64(raw))
  }
}

/// Readiness event reported by [`IdleTcpSet::wait_ready`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IdleEvent {
  /// Handle of the parked connection that became readable or hung up.
  pub key: IdleKey,
  /// Whether the peer closed its write direction or reset the connection.
  pub hup: bool,
}

/// Outcome of parking an idle handle: either the assigned [`IdleKey`] or the
/// untouched handle alongside an error.
pub type IdleParkResult<Sock, Out = IdleKey> = Result<Out, (Sock, IoError)>;

/// Batch wait and fast inline I/O contract over idle TCP sockets driven by a
/// single event-loop driver.
pub trait IdlePollDriver: TcpDriver {
  /// Batch watch set holding parked sockets and inline caller metadata `T`.
  type IdleSet<T>;

  /// Creates an empty batch watch set on this driver.
  fn idle_set_new<T>(&self) -> IoResult<Self::IdleSet<T>>;

  /// Number of live parked connections inside `set`.
  fn idle_len<T>(set: &Self::IdleSet<T>) -> usize;

  /// Backing slab page count currently allocated by `set`.
  fn idle_page_cnt<T>(set: &Self::IdleSet<T>) -> usize;

  /// Parks `sock` with caller metadata `meta`, returning both untouched alongside
  /// any backend failure.
  fn idle_park<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    sock: Self::Sock,
    meta: T,
  ) -> IdleParkResult<(Self::Sock, T)>;

  /// Borrows caller metadata associated with `key`, if still live.
  fn idle_get<T>(set: &Self::IdleSet<T>, key: IdleKey) -> Option<&T>;

  /// Mutably borrows caller metadata associated with `key`, if still live.
  fn idle_get_mut<T>(set: &mut Self::IdleSet<T>, key: IdleKey) -> Option<&mut T>;

  /// Issues one non-blocking read on parked `key`, or reports `WouldBlock`.
  fn idle_try_recv<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    key: IdleKey,
    buf: &mut [u8],
  ) -> IoResult<usize>;

  /// Issues one non-blocking write on parked `key`, or reports `WouldBlock`.
  fn idle_try_send<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    key: IdleKey,
    buf: &[u8],
  ) -> IoResult<usize>;

  /// Re-arms one-shot readiness on parked `key` after inline handling.
  fn idle_rearm<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> IoResult<()>;

  /// Removes `key` from `set` and returns a driver socket ready for full async I/O
  /// alongside its caller metadata `T`.
  fn idle_unpark<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> IoResult<(Self::Sock, T)>;

  /// Closes `key` and releases its descriptor and metadata without re-adopting it.
  fn idle_close<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> Option<T>;

  /// Releases completely empty slab pages back to the allocator and returns how
  /// many pages were freed.
  fn idle_reclaim<T>(&self, set: &mut Self::IdleSet<T>) -> usize;

  /// Waits until at least one parked connection becomes readable or hangs up.
  fn idle_wait<'a, T>(
    &'a self,
    set: &'a mut Self::IdleSet<T>,
    out: &'a mut [IdleEvent],
  ) -> impl Future<Output = IoResult<usize>> + use<'a, Self, T>;
}

/// Batch watch of idle TCP connections and optional inline caller metadata `T`.
pub struct IdleTcpSet<D: IdlePollDriver, T = ()> {
  /// Backend batch watch state.
  ///
  /// Declared before `core` so parked probes and sockets drop while the
  /// underlying event-loop driver is still alive.
  set: D::IdleSet<T>,
  /// Core that drives unparked connections and keeps the driver alive.
  core: NetCore<D>,
}

/// Creates an empty idle batch watch set without per-connection metadata.
///
/// # Errors
///
/// Reports a backend that failed to allocate its watch state.
#[inline]
pub fn idle_set<D: IdlePollDriver>(core: NetCore<D>) -> IoResult<IdleTcpSet<D, ()>> {
  IdleTcpSet::new(core)
}

/// Creates an empty idle batch watch set carrying inline metadata `T` per connection.
///
/// # Errors
///
/// Reports a backend that failed to allocate its watch state.
#[inline]
pub fn idle_set_with<D: IdlePollDriver, T>(core: NetCore<D>) -> IoResult<IdleTcpSet<D, T>> {
  IdleTcpSet::new(core)
}

impl<D: IdlePollDriver, T> IdleTcpSet<D, T> {
  /// Creates an empty batch watch set on `core`.
  ///
  /// # Errors
  ///
  /// Reports a backend that failed to allocate its watch state.
  pub fn new(core: NetCore<D>) -> IoResult<Self> {
    let set = core.driver().idle_set_new()?;
    Ok(Self { set, core })
  }

  /// Number of live parked connections.
  #[inline]
  pub fn len(&self) -> usize {
    D::idle_len(&self.set)
  }

  /// Whether no connections are currently parked.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }

  /// Backing slab page count currently allocated.
  #[inline]
  pub fn page_cnt(&self) -> usize {
    D::idle_page_cnt(&self.set)
  }

  /// Parks `stream` alongside `meta`, returning the untouched stream on error.
  ///
  /// A stream whose managed receive window holds unconsumed bytes is rejected
  /// with [`ErrorKind::WouldBlock`].
  ///
  /// # Errors
  ///
  /// Returns `(stream, err)` on buffered read windows or backend failures.
  pub fn park_with(&mut self, stream: TcpStream<D>, meta: T) -> IdleParkResult<TcpStream<D>> {
    let (core, sock) = match stream.into_raw_sock() {
      Ok((core, sock)) => (core, sock),
      Err(stream) => return Err((stream, IoError::new(ErrorKind::WouldBlock))),
    };
    match self.core.driver().idle_park(&mut self.set, sock, meta) {
      Ok(key) => Ok(key),
      Err(((sock, _meta), err)) => Err((TcpStream::from_raw_sock(core, sock), err)),
    }
  }

  /// Borrows caller metadata for `key`.
  #[inline]
  pub fn get(&self, key: IdleKey) -> Option<&T> {
    D::idle_get(&self.set, key)
  }

  /// Mutably borrows caller metadata for `key`.
  #[inline]
  pub fn get_mut(&mut self, key: IdleKey) -> Option<&mut T> {
    D::idle_get_mut(&mut self.set, key)
  }

  /// Non-blocking receive directly on a parked connection without unparking.
  ///
  /// # Errors
  ///
  /// Reports [`ErrorKind::WouldBlock`] if no bytes are queued, or a socket error.
  #[inline]
  pub fn try_recv(&mut self, key: IdleKey, buf: &mut [u8]) -> IoResult<usize> {
    self.core.driver().idle_try_recv(&mut self.set, key, buf)
  }

  /// Non-blocking send directly on a parked connection without unparking.
  ///
  /// # Errors
  ///
  /// Reports [`ErrorKind::WouldBlock`] if the send buffer is full, or a socket error.
  #[inline]
  pub fn try_send(&mut self, key: IdleKey, buf: &[u8]) -> IoResult<usize> {
    self.core.driver().idle_try_send(&mut self.set, key, buf)
  }

  /// Re-arms one-shot readiness on `key` after draining inline I/O.
  ///
  /// # Errors
  ///
  /// Reports closed keys or backend registration errors.
  #[inline]
  pub fn rearm(&mut self, key: IdleKey) -> IoResult<()> {
    self.core.driver().idle_rearm(&mut self.set, key)
  }

  /// Removes `key` from the set and returns a full [`TcpStream`] alongside `meta`.
  ///
  /// # Errors
  ///
  /// Reports stale/closed keys or backend re-adoption errors.
  pub fn unpark_with(&mut self, key: IdleKey) -> IoResult<(TcpStream<D>, T)> {
    let (sock, meta) = self.core.driver().idle_unpark(&mut self.set, key)?;
    Ok((TcpStream::from_raw_sock(self.core.clone(), sock), meta))
  }

  /// Closes `key` without re-adopting it into the main loop and returns its metadata.
  #[inline]
  pub fn close(&mut self, key: IdleKey) -> Option<T> {
    self.core.driver().idle_close(&mut self.set, key)
  }

  /// Releases empty slab pages (and platform wake pages) back to the allocator.
  #[inline]
  pub fn reclaim_idle(&mut self) -> usize {
    self.core.driver().idle_reclaim(&mut self.set)
  }

  /// Waits until at least one parked connection is ready, writing up to
  /// `out.len()` events into `out`. Passing an empty slice returns `Ok(0)`.
  ///
  /// # Errors
  ///
  /// Reports a backend wait or drain failure.
  pub async fn wait_ready(&mut self, out: &mut [IdleEvent]) -> IoResult<usize> {
    self.core.driver().idle_wait(&mut self.set, out).await
  }
}

impl<D: IdlePollDriver> IdleTcpSet<D, ()> {
  /// Parks `stream` with unit metadata and returns its [`IdleKey`].
  ///
  /// # Errors
  ///
  /// Returns `(stream, err)` if the stream holds buffered bytes or cannot park.
  #[inline]
  pub fn park(&mut self, stream: TcpStream<D>) -> IdleParkResult<TcpStream<D>> {
    self.park_with(stream, ())
  }

  /// Removes `key` from the set and returns a live [`TcpStream`].
  ///
  /// # Errors
  ///
  /// Reports stale/closed keys or backend re-adoption errors.
  #[inline]
  pub fn unpark(&mut self, key: IdleKey) -> IoResult<TcpStream<D>> {
    let (stream, ()) = self.unpark_with(key)?;
    Ok(stream)
  }
}
