//! TCP listener with a share-nothing accept loop and an optional mesh dispatch.
//!
//! A listener owns one bound handle and hands every accepted connection to the
//! caller. [`TcpListener::serve`] keeps the whole accept-then-handle flow on the
//! owning core with no boxing, [`TcpListener::serve_concurrent`] spawns one local
//! task per connection, and the mesh-gated `TcpListener::serve_dispatch` moves
//! the still-unbound handle to the lightest worker core instead of adopting it
//! locally.

use core::future::Future;
#[cfg(feature = "mesh")]
use std::io;
use std::net::SocketAddr;

#[cfg(feature = "mesh")]
use hio_mesh::SockCorePort;
use hio_net::{Acceptor, DEFAULT_BACKLOG, NetCore, OwnedSock, SockOpt, ToSockAddr, Unbound};
#[cfg(feature = "mesh")]
use hio_trait::RemoteWake;
use hio_trait::{Domain, IoError, IoResult, TcpDriver};

use crate::{sock::TcpSock, stream::TcpStream};

/// Bound TCP socket that accepts incoming connections.
///
/// The handle is linear: dropping the listener closes it through the driver, and
/// [`TcpListener::close`] awaits the driver completion explicitly.
pub struct TcpListener<D: TcpDriver> {
  /// Bound handle, released on drop or through [`TcpListener::close`].
  bound: OwnedSock<D>,
  /// Address family of the bound handle.
  domain: Domain,
}

impl<D: TcpDriver> TcpListener<D> {
  /// Wraps an already bound and listening handle.
  #[inline]
  pub(crate) fn from_raw_sock(core: NetCore<D>, domain: Domain, sock: D::Sock) -> Self {
    Self {
      bound: OwnedSock::new(core, sock),
      domain,
    }
  }

  /// Binds `addr` with address reuse and starts listening.
  ///
  /// Address reuse lets a restarted server bind its previous port without
  /// waiting for the kernel timeout to expire.
  ///
  /// # Errors
  ///
  /// Forwards the address parse, driver open, adopt, bind or listen failure.
  pub fn bind(core: NetCore<D>, addr: impl ToSockAddr) -> IoResult<Self> {
    let opt = SockOpt::new().with_reuse_addr(true);
    Self::bind_with_opt(core, addr, &opt, DEFAULT_BACKLOG)
  }

  /// Binds `addr` with address and port reuse and starts listening.
  ///
  /// Several cores may bind the same IP and port this way; the kernel then
  /// spreads incoming connections across their queues with no cross-core copy.
  ///
  /// # Errors
  ///
  /// Forwards the address parse, driver open, adopt, bind or listen failure.
  pub fn bind_reused(core: NetCore<D>, addr: impl ToSockAddr) -> IoResult<Self> {
    let opt = SockOpt::new().with_reuse_addr_port();
    Self::bind_with_opt(core, addr, &opt, DEFAULT_BACKLOG)
  }

  /// Binds and listens with explicit options and backlog.
  ///
  /// # Errors
  ///
  /// Forwards the address parse, driver open, adopt, bind or listen failure.
  pub fn bind_with_opt(
    core: NetCore<D>,
    addr: impl ToSockAddr,
    opt: &SockOpt,
    backlog: i32,
  ) -> IoResult<Self> {
    let addr = addr.first_sock_addr()?;
    let domain = Domain::from_addr(addr);
    let listener = TcpSock::with_opt(core, domain, *opt)
      .bind(addr)?
      .listen(backlog)?;
    Ok(listener)
  }

  /// Waits for one connection and returns its unbound handle and peer address.
  ///
  /// The handle is still unregistered, so the caller may adopt it on this core
  /// through [`TcpStream::from_unbound`] or move it to another core.
  ///
  /// # Errors
  ///
  /// Forwards the driver accept failure.
  pub async fn accept_unbound(&self) -> IoResult<(Unbound<D>, SocketAddr)> {
    let (raw, peer) = self
      .bound
      .core()
      .driver()
      .tcp_accept_unbound(self.bound.sock())
      .await?;
    Ok((Unbound::from_raw(raw), peer))
  }

  /// Waits for one connection and adopts it on the owning core.
  ///
  /// # Errors
  ///
  /// Forwards the accept failure and the driver adoption failure.
  pub async fn accept(&self) -> IoResult<(TcpStream<D>, SocketAddr)> {
    let (unbound, peer) = self.accept_unbound().await?;
    Ok((
      TcpStream::from_unbound(self.bound.core().clone(), unbound)?,
      peer,
    ))
  }

  /// Local address of the bound handle.
  ///
  /// # Errors
  ///
  /// Forwards the driver lookup failure.
  pub fn local_addr(&self) -> IoResult<SocketAddr> {
    self.bound.core().driver().tcp_local_addr(self.bound.sock())
  }

  /// Address family of the listener.
  #[inline]
  pub const fn domain(&self) -> Domain {
    self.domain
  }

  /// Driver and buffer pool shared by every accepted connection.
  #[inline]
  pub fn net_core(&self) -> &NetCore<D> {
    self.bound.core()
  }

  /// Closes the listener and awaits the driver completion.
  ///
  /// # Errors
  ///
  /// Forwards the driver close failure.
  pub async fn close(self) -> IoResult<()> {
    self.bound.close().await
  }

  /// Accepts connections and runs `handler` on this core for each of them.
  ///
  /// A handler failure closes only its own connection: the loop keeps accepting,
  /// so one bad exchange cannot stop the listener. Only a failed accept ends the
  /// loop. A caller that needs the handler failures uses
  /// [`TcpListener::serve_with`].
  ///
  /// The handler is monomorphised into the loop, so a connection costs no
  /// allocation and no task.
  ///
  /// # Errors
  ///
  /// Returns the accept error.
  pub async fn serve<F>(self, mut handler: F) -> IoResult<()>
  where
    F: AsyncFnMut(TcpStream<D>, SocketAddr) -> IoResult<()>,
  {
    Acceptor::serve(self, async |(stream, peer)| handler(stream, peer).await).await
  }

  /// Accepts connections and reports every handler failure to `on_err`.
  ///
  /// The accept contract matches [`TcpListener::serve`], and `on_err` runs on
  /// the core that handled the connection, so a counter or a log sink needs no
  /// synchronization.
  ///
  /// # Errors
  ///
  /// Returns the accept error.
  pub async fn serve_with<F, E>(self, mut handler: F, on_err: E) -> IoResult<()>
  where
    F: AsyncFnMut(TcpStream<D>, SocketAddr) -> IoResult<()>,
    E: FnMut(IoError),
  {
    Acceptor::serve_with(
      self,
      async |(stream, peer)| handler(stream, peer).await,
      on_err,
    )
    .await
  }

  /// Accepts connections and spawns one local task per connection.
  ///
  /// Every accepted stream is handled by an independent task on this core, so a
  /// slow handler does not delay the accept loop. A spawn failure ends the loop
  /// and is returned; handler errors are confined to their own task.
  ///
  /// # Errors
  ///
  /// Returns the accept error or the executor spawn error.
  pub async fn serve_concurrent<F>(self, handler: F) -> IoResult<()>
  where
    F: AsyncFn(TcpStream<D>, SocketAddr) -> IoResult<()> + 'static,
  {
    Acceptor::serve_concurrent(self, async move |(stream, peer)| {
      handler(stream, peer).await
    })
    .await
  }

  /// Accepts connections and dispatches each unbound handle to a worker core.
  ///
  /// The acceptor never adopts accepted sockets, so the mesh placement policy
  /// sees them before any core registers them. Dispatch failures end the loop.
  ///
  /// # Errors
  ///
  /// Returns the accept error or the mesh dispatch failure.
  #[cfg(feature = "mesh")]
  pub async fn serve_dispatch<R: RemoteWake>(
    self,
    port: &mut SockCorePort<Unbound<D>, R>,
  ) -> IoResult<()> {
    loop {
      let (unbound, peer) = self.accept_unbound().await?;
      port.dispatch(unbound, peer).map_err(io::Error::other)?;
    }
  }
}

impl<D: TcpDriver> Acceptor for TcpListener<D> {
  type Conn = (TcpStream<D>, SocketAddr);

  fn accept_next(&self) -> impl Future<Output = IoResult<Self::Conn>> {
    self.accept()
  }
}
