//! Idle connection batch watch over a [`TcpStream`].
//!
//! A server that keeps a large population of mostly quiet connections moves
//! them into an [`IdleTcpSet`]: the driver stops watching each descriptor on
//! its own and reports only the tokens that became ready. Parking preserves a
//! managed receive window, so no buffered payload is ever lost.

use hio_net::NetCore;
use hio_trait::{
  ErrorKind, IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, TcpDriver,
};

use crate::TcpStream;

/// One connection parked in an [`IdleTcpSet`].
pub struct IdleTcp<D: TcpDriver + IdlePollDriver>(D::IdleSock);

/// Batch watch of idle connections owned by one network core.
pub struct IdleTcpSet<D: TcpDriver + IdlePollDriver> {
  /// Core that drives the parked connections.
  core: NetCore<D>,
  /// Backend batch watch state.
  set: D::IdleSet,
}

/// Creates an empty idle set on `core`.
#[inline]
pub fn idle_set<D: TcpDriver + IdlePollDriver>(core: NetCore<D>) -> IoResult<IdleTcpSet<D>> {
  IdleTcpSet::new(core)
}

impl<D: TcpDriver + IdlePollDriver> IdleTcpSet<D> {
  /// Creates an empty idle set on `core`.
  pub fn new(core: NetCore<D>) -> IoResult<Self> {
    let set = core.driver().idle_set_new()?;
    Ok(Self { core, set })
  }

  /// Parks `stream` under `token`.
  ///
  /// A stream whose managed window still holds bytes is returned unchanged with
  /// [`ErrorKind::WouldBlock`]: parking it would hide those bytes from every
  /// later read. Drain the window, or use the stream directly, before parking.
  ///
  /// # Errors
  ///
  /// On a backend failure the stream comes back beside the error, so a caller
  /// can keep serving the connection.
  pub fn park(
    &mut self,
    stream: TcpStream<D>,
    token: u64,
  ) -> IdleParkResult<TcpStream<D>, IdleTcp<D>> {
    if stream.has_buffered_read() {
      return Err((stream, IoError::new(ErrorKind::WouldBlock)));
    }
    let (core, sock, rx) = stream.into_parts_sock();
    match self.core.driver().idle_park(&mut self.set, sock, token) {
      Ok(idle) => Ok(IdleTcp(idle)),
      Err((sock, err)) => Err((TcpStream::from_window(core, sock, rx), err)),
    }
  }

  /// Takes `idle` back out of the set and re-registers it on the loop.
  ///
  /// # Errors
  ///
  /// Reports a backend that cannot register the handle again.
  pub fn unpark(&mut self, idle: IdleTcp<D>) -> IoResult<TcpStream<D>> {
    let sock = self.core.driver().idle_unpark(&mut self.set, idle.0)?;
    Ok(TcpStream::from_raw_sock(self.core.clone(), sock))
  }

  /// Closes `idle` without re-registering it.
  pub fn close(&mut self, idle: IdleTcp<D>) {
    self.core.driver().idle_close(&mut self.set, idle.0);
  }

  /// Waits until at least one parked connection is ready.
  ///
  /// `out` receives one event per ready connection, up to its length. An empty
  /// slice makes the call a plain yield.
  ///
  /// # Errors
  ///
  /// Reports a backend failure of the batch wait.
  pub async fn wait_ready(&mut self, out: &mut [IdleEvent]) -> IoResult<usize> {
    self.core.driver().idle_wait(&mut self.set, out).await
  }
}
