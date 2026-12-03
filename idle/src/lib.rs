//! Idle TCP connection batch watch for `hio`.
//!
//! Servers holding a large population of mostly quiet connections move idle
//! [`TcpStream`] handles into an [`IdleTcpSet`]: the per-connection readiness
//! or probe watches are consolidated behind a single batch wait loop, and
//! [`IdleTcpSet::wait_ready`] reports only the caller tokens of connections that
//! became readable or hung up.
//!
//! Because this crate sits above `hio_tcp` and the OS driver crates, enabling it
//! adds zero branches and zero state to the regular IOCP, `io_uring`, `epoll`,
//! or `kqueue` hot paths.

use std::future::Future;

use hio_net::NetCore;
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
pub use linux::{LinuxIdleSet, LinuxIdleSock};
#[cfg(target_os = "macos")]
pub use macos::{MacIdleSet, MacIdleSock};
#[cfg(feature = "mock")]
pub use mock::{MockIdleSet, MockIdleSock};
#[cfg(target_os = "windows")]
pub use windows::{WinIdleSet, WinIdleSock};

/// Readiness event reported by an [`IdleTcpSet`] wait.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IdleEvent {
  /// Caller token passed when parking the connection.
  pub token: u64,
  /// Whether the peer closed its write direction or reset the connection.
  pub hup: bool,
}

/// Outcome of parking an idle handle: either the parked token or the untouched handle with an error.
pub type IdleParkResult<Sock, IdleSock> = Result<IdleSock, (Sock, IoError)>;

/// Batch wait over idle TCP sockets driven by a single event-loop driver.
pub trait IdlePollDriver: TcpDriver {
  /// Batch watch set holding parked connections on this driver.
  type IdleSet;
  /// Handle naming one parked connection inside [`Self::IdleSet`].
  type IdleSock;

  /// Creates an empty batch watch set on this driver.
  fn idle_set_new(&self) -> IoResult<Self::IdleSet>;

  /// Parks `sock` under `token`, returning it untouched alongside any failure.
  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock>;

  /// Removes `idle` from `set` and returns a driver socket ready for normal I/O.
  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock>;

  /// Closes `idle` and releases its resources without re-registering it.
  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock);

  /// Waits until at least one parked connection becomes readable or hangs up.
  fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> impl Future<Output = IoResult<usize>> + use<'a, Self>;
}

/// One connection parked in an [`IdleTcpSet`].
pub struct IdleTcp<D: IdlePollDriver>(D::IdleSock);

/// Batch watch of idle TCP connections owned by one network core.
pub struct IdleTcpSet<D: IdlePollDriver> {
  /// Backend batch watch state.
  ///
  /// Declared before `core` so parked probes and sockets drop while the
  /// underlying event-loop driver is still alive.
  set: D::IdleSet,
  /// Core that drives unparked connections and keeps the driver alive.
  core: NetCore<D>,
}

/// Creates an empty idle batch watch set on `core`.
///
/// # Errors
///
/// Reports a backend that failed to allocate its watch state.
#[inline]
pub fn idle_set<D: IdlePollDriver>(core: NetCore<D>) -> IoResult<IdleTcpSet<D>> {
  IdleTcpSet::new(core)
}

impl<D: IdlePollDriver> IdleTcpSet<D> {
  /// Creates an empty idle batch watch set on `core`.
  ///
  /// # Errors
  ///
  /// Reports a backend that failed to allocate its watch state.
  pub fn new(core: NetCore<D>) -> IoResult<Self> {
    let set = core.driver().idle_set_new()?;
    Ok(Self { set, core })
  }

  /// Parks `stream` under `token`.
  ///
  /// A stream whose managed receive window still holds unconsumed bytes is
  /// returned untouched with [`ErrorKind::WouldBlock`] so buffered bytes are
  /// never stranded behind an OS-level readiness wait.
  ///
  /// # Errors
  ///
  /// On a backend failure the stream comes back beside the error so the caller
  /// can continue serving it.
  pub fn park(
    &mut self,
    stream: TcpStream<D>,
    token: u64,
  ) -> IdleParkResult<TcpStream<D>, IdleTcp<D>> {
    let (core, sock) = match stream.into_raw_sock() {
      Ok((core, sock)) => (core, sock),
      Err(stream) => return Err((stream, IoError::new(ErrorKind::WouldBlock))),
    };
    match core.driver().idle_park(&mut self.set, sock, token) {
      Ok(idle) => Ok(IdleTcp(idle)),
      Err((sock, err)) => Err((TcpStream::from_raw_sock(core, sock), err)),
    }
  }

  /// Takes `idle` back out of the set and returns a live [`TcpStream`].
  ///
  /// # Errors
  ///
  /// Reports a backend that could not re-adopt the connection.
  pub fn unpark(&mut self, idle: IdleTcp<D>) -> IoResult<TcpStream<D>> {
    let sock = self.core.driver().idle_unpark(&mut self.set, idle.0)?;
    Ok(TcpStream::from_raw_sock(self.core.clone(), sock))
  }

  /// Closes `idle` without re-adopting it into the core loop.
  pub fn close(&mut self, idle: IdleTcp<D>) {
    self.core.driver().idle_close(&mut self.set, idle.0);
  }

  /// Waits until at least one parked connection is ready, writing up to
  /// `out.len()` events into `out`.
  ///
  /// Passing an empty `out` slice returns `Ok(0)` immediately.
  ///
  /// # Errors
  ///
  /// Reports a backend failure while waiting for or draining events.
  pub async fn wait_ready(&mut self, out: &mut [IdleEvent]) -> IoResult<usize> {
    self.core.driver().idle_wait(&mut self.set, out).await
  }
}
