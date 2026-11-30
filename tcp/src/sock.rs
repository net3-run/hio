//! Linear TCP socket builder.
//!
//! [`TcpSock`] holds the address family, the options applied while the handle is
//! opened and at most one bound handle. Every configuration method consumes and
//! returns the value, so a socket is either moved into a listener or a stream or
//! closed exactly once on drop. The builder mirrors the hole-punching flow of
//! `mpath-link-tcp`: reuse flags first, then bind the local address, then
//! connect to the peer.

use core::iter::once;
use std::net::SocketAddr;

use hio_net::{NetCore, SockOpt, ToSockAddr};
use hio_trait::{BufResult, Domain, IoBuf, IoResult, TcpDriver};

use crate::{
  error::TcpError,
  listener::TcpListener,
  split::SockDropGuard,
  stream::{
    TcpStream, connect_first, connect_first_with, connect_sock, connect_with_sock, open_stream,
  },
};

/// Picks the first address of `addr` that belongs to `domain`.
///
/// A source with candidates of another family reports
/// [`TcpError::DomainMismatch`]; only an empty source reports
/// [`TcpError::NoAddr`].
fn first_match(addr: &impl ToSockAddr, domain: Domain) -> Result<SocketAddr, TcpError> {
  let mut any = false;
  for candidate in addr.to_sock_addr()? {
    any = true;
    if Domain::from_addr(candidate) == domain {
      return Ok(candidate);
    }
  }
  Err(if any {
    TcpError::DomainMismatch
  } else {
    TcpError::NoAddr
  })
}

/// Configures, binds, listens or connects one TCP socket.
///
/// The value is deliberately linear: `bind`, `listen` and `connect` take it by
/// value, so a caller cannot keep using a handle after it was handed to the
/// kernel. Options are latched when `bind` opens the handle, so a setter called
/// after `bind` no longer affects the live socket. Dropping a still-bound value
/// closes that handle through the driver; that includes the value consumed by a
/// rejected second `bind`, which releases the first handle with it.
pub struct TcpSock<D: TcpDriver> {
  /// Driver and buffer pool of the owning core.
  core: NetCore<D>,
  /// Address family negotiated at construction.
  domain: Domain,
  /// Options applied when the handle is opened.
  opt: SockOpt,
  /// Bound handle, present between `bind` and `listen`/`connect`.
  bound: Option<D::Sock>,
}

impl<D: TcpDriver> TcpSock<D> {
  /// Creates an IPv4 builder with default options.
  #[inline]
  pub fn new_v4(core: NetCore<D>) -> Self {
    Self::with_opt(core, Domain::V4, SockOpt::new())
  }

  /// Creates an IPv6 builder with default options.
  #[inline]
  pub fn new_v6(core: NetCore<D>) -> Self {
    Self::with_opt(core, Domain::V6, SockOpt::new())
  }

  /// Creates a builder for `domain` with explicit options.
  #[inline]
  pub fn with_opt(core: NetCore<D>, domain: Domain, opt: SockOpt) -> Self {
    Self {
      core,
      domain,
      opt,
      bound: None,
    }
  }

  /// Selects address reuse.
  #[inline]
  pub fn set_reuse_addr(mut self, enabled: bool) -> Self {
    self.opt = self.opt.with_reuse_addr(enabled);
    self
  }

  /// Selects port reuse.
  #[inline]
  pub fn set_reuse_port(mut self, enabled: bool) -> Self {
    self.opt = self.opt.with_reuse_port(enabled);
    self
  }

  /// Selects whether Nagle's algorithm is disabled.
  #[inline]
  pub fn set_nodelay(mut self, enabled: bool) -> Self {
    self.opt = self.opt.with_nodelay(enabled);
    self
  }

  /// Sets the requested send and receive buffer sizes; `None` keeps the
  /// operating system default for that direction.
  #[inline]
  pub fn set_buf_size(mut self, snd: Option<usize>, rcv: Option<usize>) -> Self {
    let cfg = self.opt.into_cfg().with_snd_buf(snd).with_rcv_buf(rcv);
    self.opt = SockOpt::from(cfg);
    self
  }

  /// Sets `IPV6_V6ONLY`; `None` keeps the operating system default.
  #[inline]
  pub fn set_v6_only(mut self, enabled: Option<bool>) -> Self {
    self.opt = SockOpt::from(self.opt.into_cfg().with_v6_only(enabled));
    self
  }

  /// Binds the socket to the first address of `addr` that belongs to the
  /// configured family.
  ///
  /// # Errors
  ///
  /// Returns [`TcpError::AlreadyBound`] when the socket already holds a bound
  /// handle, [`TcpError::DomainMismatch`] when the address family differs from
  /// the configured domain and [`TcpError::NoAddr`] when `addr` yields no
  /// matching address, and forwards the driver open, adopt or bind failure
  /// otherwise. An adopted handle that fails to bind is released synchronously
  /// before the error returns.
  ///
  /// The value is linear, so a rejected second `bind` consumes it too: the
  /// already-bound handle is dropped and closed with `self` before
  /// [`TcpError::AlreadyBound`] returns. A caller that wants to keep the first
  /// binding must not call `bind` again; build a second socket instead.
  pub fn bind(mut self, addr: impl ToSockAddr) -> Result<Self, TcpError> {
    if self.bound.is_some() {
      return Err(TcpError::AlreadyBound);
    }
    let addr = first_match(&addr, self.domain)?;
    let sock = self.open_sock()?;
    // The guard releases the handle when the bind fails, so no early return
    // can leak a descriptor.
    let guard = SockDropGuard::new(self.core.clone(), sock);
    self.core.driver().tcp_bind(guard.sock(), addr)?;
    self.bound = Some(guard.into_parts().sock);
    Ok(self)
  }

  /// Local address of a bound socket.
  ///
  /// # Errors
  ///
  /// Returns [`TcpError::NotBound`] when the socket holds no bound handle, and
  /// forwards the driver lookup failure otherwise.
  pub fn local_addr(&self) -> Result<SocketAddr, TcpError> {
    let sock = self.bound.as_ref().ok_or(TcpError::NotBound)?;
    Ok(self.core.driver().tcp_local_addr(sock)?)
  }

  /// Starts listening and turns the bound socket into a listener.
  ///
  /// # Errors
  ///
  /// Returns [`TcpError::NotBound`] when the socket holds no bound handle, and
  /// forwards the driver listen failure otherwise. A handle that fails to
  /// listen is released synchronously before the error returns.
  pub fn listen(mut self, backlog: i32) -> Result<TcpListener<D>, TcpError> {
    let sock = self.bound.take().ok_or(TcpError::NotBound)?;
    let guard = SockDropGuard::new(self.core.clone(), sock);
    guard.core().driver().tcp_listen(guard.sock(), backlog)?;
    let parts = guard.into_parts();
    Ok(TcpListener::from_raw_sock(
      parts.core,
      self.domain,
      parts.sock,
    ))
  }

  /// Connects to the first address of `addr` that matches the socket family.
  ///
  /// A bound socket keeps its local address and is connected as is, which is the
  /// hole-punching path. An unbound builder opens one handle per candidate of
  /// the configured family and releases every handle whose connect fails before
  /// trying the next candidate.
  ///
  /// # Errors
  ///
  /// Returns [`TcpError::NoAddr`] when no candidate matches the socket family,
  /// and the last connect error when every candidate failed.
  pub async fn connect(mut self, addr: impl ToSockAddr) -> Result<TcpStream<D>, TcpError> {
    if let Some(sock) = self.bound.take() {
      let guard = SockDropGuard::new(self.core.clone(), sock);
      let target = first_match(&addr, self.domain)?;
      let sock = connect_sock(&self.core, guard.into_parts().sock, target).await?;
      return Ok(TcpStream::from_raw_sock(self.core.clone(), sock));
    }
    let domain = self.domain;
    let mut target_li = addr
      .to_sock_addr()?
      .filter(|target| Domain::from_addr(*target) == domain);
    let Some(first) = target_li.next() else {
      return Err(TcpError::NoAddr);
    };
    let sock = connect_first(&self.core, &self.opt, once(first).chain(target_li), || {
      TcpError::NoAddr.into()
    })
    .await?;
    Ok(TcpStream::from_raw_sock(self.core.clone(), sock))
  }

  /// Connects and sends `init` as the first payload.
  ///
  /// A backend stack that supports `TCP_FASTOPEN`, or an equivalent handshake
  /// carry, saves one wake-up per connection; otherwise the payload is sent as
  /// soon as the handshake completes. The buffer always comes back, including
  /// on every failure path.
  ///
  /// # Errors
  ///
  /// Returns [`TcpError::NoAddr`] collapsed to its portable class inside the
  /// buffer pair when no address matches the configured domain, and forwards
  /// open, adopt or connect failures with the untouched payload otherwise.
  pub async fn connect_with<B: IoBuf>(
    mut self,
    addr: impl ToSockAddr,
    init: B,
  ) -> BufResult<(TcpStream<D>, usize), B> {
    if let Some(sock) = self.bound.take() {
      let guard = SockDropGuard::new(self.core.clone(), sock);
      let target = match first_match(&addr, self.domain) {
        Ok(target) => target,
        Err(err) => return (Err(err.into()), init),
      };
      let (res, buf) = connect_with_sock(&self.core, guard.into_parts().sock, target, init).await;
      return match res {
        Ok((sock, sent)) => (
          Ok((TcpStream::from_raw_sock(self.core.clone(), sock), sent)),
          buf,
        ),
        Err(err) => (Err(err), buf),
      };
    }
    let domain = self.domain;
    let mut target_li = match addr.to_sock_addr() {
      Ok(addr_li) => addr_li.filter(|target| Domain::from_addr(*target) == domain),
      Err(err) => return (Err(err.into()), init),
    };
    let Some(first) = target_li.next() else {
      return (Err(TcpError::NoAddr.into()), init);
    };
    let (res, buf) = connect_first_with(
      &self.core,
      &self.opt,
      once(first).chain(target_li),
      init,
      || TcpError::NoAddr.into(),
    )
    .await;
    match res {
      Ok((sock, sent)) => (
        Ok((TcpStream::from_raw_sock(self.core.clone(), sock), sent)),
        buf,
      ),
      Err(err) => (Err(err), buf),
    }
  }

  /// Opens and adopts one configured stream handle on the owning core.
  #[inline]
  fn open_sock(&self) -> IoResult<D::Sock> {
    open_stream(&self.core, self.domain, &self.opt)
  }
}

impl<D: TcpDriver> Drop for TcpSock<D> {
  fn drop(&mut self) {
    if let Some(sock) = self.bound.take() {
      // Release on the calling thread; no close task is scheduled.
      self.core.driver().sock_drop(sock);
    }
  }
}
