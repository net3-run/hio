//! HTTP/1.1 server listener, connection loop and graceful drain.

use core::{net::SocketAddr, time::Duration};
use std::rc::Rc;

use hio::rt::{PlatDriver, current_net_core};
use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_ctrl_c::CtrlC;
use hio_exec::{Either, select, spawn_local, timeout};
use hio_net::{NetCore, ToSockAddr};
use hio_signal::ShutdownFlag;
use hio_sync::{Gate, Notify};
use hio_tcp::{TcpListener, TcpStream};
#[cfg(feature = "tls")]
use hio_tls::TlsAcceptor;
use hio_trait::{AsyncReadRent, AsyncWriteRent, IoResult, SignalDriver, TcpDriver};

pub use crate::h1::{DEFAULT_MAX_HEAD_LEN, DEFAULT_MAX_HEADER_CNT};
use crate::{
  ctx::{Ctx, PeerAddr},
  error::{Result, SrvError},
  h1::{BodyMode, H1Cfg, H1Conn},
  http::{StatusCode, Version},
  layer::Service,
  router::Router,
  write::{RespMeta, write_response},
};

/// Default ceiling of one request body.
pub const DEFAULT_MAX_BODY_LEN: usize = 16 * 1024 * 1024;
/// Default drain window of a graceful stop.
pub const DEFAULT_DRAIN_TIMEOUT: Duration = Duration::from_secs(10);

/// Server tuning.
#[derive(Debug, Clone)]
pub struct SrvCfg {
  /// Largest accepted request head.
  pub max_head_len: usize,
  /// Largest accepted field count of one head or trailer section.
  pub max_header_cnt: usize,
  /// Largest accepted request body.
  pub max_body_len: usize,
  /// Whether a request that allows persistence keeps the connection open.
  pub keep_alive: bool,
  /// Per-read idle timeout, or `None` to wait indefinitely.
  pub read_timeout: Option<Duration>,
  /// Window a graceful stop gives in-flight connections to finish.
  pub drain_timeout: Duration,
}

impl SrvCfg {
  /// Config with the crate defaults.
  #[inline]
  pub const fn new() -> Self {
    Self {
      max_head_len: DEFAULT_MAX_HEAD_LEN,
      max_header_cnt: DEFAULT_MAX_HEADER_CNT,
      max_body_len: DEFAULT_MAX_BODY_LEN,
      keep_alive: true,
      read_timeout: None,
      drain_timeout: DEFAULT_DRAIN_TIMEOUT,
    }
  }

  /// Replaces the head-size ceiling.
  #[inline]
  pub const fn with_max_head_len(mut self, len: usize) -> Self {
    self.max_head_len = len;
    self
  }

  /// Replaces the field-count ceiling.
  #[inline]
  pub const fn with_max_header_cnt(mut self, cnt: usize) -> Self {
    self.max_header_cnt = cnt;
    self
  }

  /// Replaces the body-size ceiling.
  #[inline]
  pub const fn with_max_body_len(mut self, len: usize) -> Self {
    self.max_body_len = len;
    self
  }

  /// Sets whether persistent connections stay open.
  #[inline]
  pub const fn with_keep_alive(mut self, keep_alive: bool) -> Self {
    self.keep_alive = keep_alive;
    self
  }

  /// Sets the per-read idle timeout.
  #[inline]
  pub const fn with_read_timeout(mut self, timeout: Option<Duration>) -> Self {
    self.read_timeout = timeout;
    self
  }

  /// Sets the graceful-drain window.
  #[inline]
  pub const fn with_drain_timeout(mut self, timeout: Duration) -> Self {
    self.drain_timeout = timeout;
    self
  }
}

impl Default for SrvCfg {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// State shared by every connection task on one core.
struct ConnEnv<S, C> {
  /// Router owned by the whole server.
  router: Rc<Router<S, C>>,
  /// Server tuning.
  cfg: SrvCfg,
  /// Shutdown latch, or `None` for a server that runs until cancelled.
  flag: Option<ShutdownFlag>,
  /// Broadcast that wakes idle connections on shutdown.
  notify: Rc<Notify>,
}

impl<S, C> Clone for ConnEnv<S, C> {
  fn clone(&self) -> Self {
    Self {
      router: Rc::clone(&self.router),
      cfg: self.cfg.clone(),
      flag: self.flag.clone(),
      notify: Rc::clone(&self.notify),
    }
  }
}

/// HTTP/1.1 server bound to one listener.
///
/// `D` is the platform driver; the default names the host driver selected by
/// the `hio` facade. A deterministic test injects its own driver with
/// [`Server::on`] or [`Server::with_listener`].
pub struct Server<D: TcpDriver = PlatDriver> {
  /// Bound listener.
  listener: TcpListener<D>,
  /// Server tuning.
  cfg: SrvCfg,
  /// Shutdown latch.
  shutdown: Option<ShutdownFlag>,
  /// Server-side TLS acceptor.
  #[cfg(feature = "tls")]
  tls: Option<TlsAcceptor>,
}

impl Server<PlatDriver> {
  /// Binds a listener on the current hio runtime.
  ///
  /// # Errors
  ///
  /// Returns the address parse, driver open, bind or listen failure.
  pub fn bind(addr: impl ToSockAddr) -> IoResult<Self> {
    Self::on(current_net_core(), addr)
  }

  /// Arms Ctrl+C and `SIGTERM` on the current hio runtime.
  ///
  /// The returned server drains on the first delivery. When no runtime is
  /// current the OS default still terminates the process; the server then has
  /// no shutdown source.
  #[must_use]
  pub fn with_ctrl_c(self) -> Self {
    let ctrl = CtrlC::new();
    let _ = ctrl.watch_shutdown();
    self.with_shutdown_flag(ctrl.flag())
  }
}

impl<D: TcpDriver> Server<D> {
  /// Wraps an already bound listener with the default configuration.
  #[inline]
  pub fn with_listener(listener: TcpListener<D>) -> Self {
    Self {
      listener,
      cfg: SrvCfg::new(),
      shutdown: None,
      #[cfg(feature = "tls")]
      tls: None,
    }
  }

  /// Binds a listener on an explicit driver core.
  ///
  /// # Errors
  ///
  /// Returns the address parse, driver open, bind or listen failure.
  #[inline]
  pub fn on(core: NetCore<D>, addr: impl ToSockAddr) -> IoResult<Self> {
    Ok(Self::with_listener(TcpListener::bind(core, addr)?))
  }

  /// Replaces the server tuning.
  #[inline]
  pub fn cfg(mut self, cfg: SrvCfg) -> Self {
    self.cfg = cfg;
    self
  }

  /// Sets the shutdown latch observed by the accept loop and every connection.
  #[inline]
  pub fn with_shutdown_flag(mut self, flag: ShutdownFlag) -> Self {
    self.shutdown = Some(flag);
    self
  }

  /// Enables server-side TLS.
  #[cfg(feature = "tls")]
  #[inline]
  pub fn with_tls(mut self, acceptor: TlsAcceptor) -> Self {
    self.tls = Some(acceptor);
    self
  }

  /// Local address of the bound listener.
  ///
  /// # Errors
  ///
  /// Forwards the driver lookup failure.
  #[inline]
  pub fn local_addr(&self) -> IoResult<SocketAddr> {
    self.listener.local_addr()
  }

  /// Accepts connections and dispatches each to `router`.
  ///
  /// On shutdown the listener stops accepting at once, idle keep-alive
  /// connections wake and close, and in-flight requests get
  /// [`SrvCfg::drain_timeout`] to finish before the loop returns.
  ///
  /// # Errors
  ///
  /// Returns the accept failure; a connection failure closes only its own
  /// connection.
  pub async fn serve<S, C>(self, router: Router<S, C>) -> IoResult<()>
  where
    D: SignalDriver,
    S: 'static,
    C: Service<S> + 'static,
  {
    let listener = self.listener;
    let cfg = self.cfg;
    let notify = Rc::new(Notify::new());
    let gate = Rc::new(Gate::new());
    let router = Rc::new(router);
    let flag = self.shutdown;
    #[cfg(feature = "tls")]
    let tls = self.tls;
    let driver = listener.net_core().driver_rc().clone();
    let watch = flag.as_ref().map(|flag| {
      let flag = flag.clone();
      let notify = Rc::clone(&notify);
      hio_signal::watch_shutdown_with(driver, move |kind| {
        flag.set_kind(kind);
        notify.notify_waiter_li();
      })
    });

    let accept = loop {
      if flag.as_ref().is_some_and(|flag| flag.hit()) {
        break Ok(());
      }
      match select(listener.accept(), notify.notified()).await {
        Either::Left(Ok((stream, peer))) => {
          let Ok(guard) = gate.enter_owned() else {
            break Ok(());
          };
          let env = ConnEnv {
            router: Rc::clone(&router),
            cfg: cfg.clone(),
            flag: flag.clone(),
            notify: Rc::clone(&notify),
          };
          #[cfg(feature = "tls")]
          let tls = tls.clone();
          spawn_local(async move {
            let _guard = guard;
            #[cfg(feature = "tls")]
            let _ = serve_one(stream, peer, env, tls).await;
            #[cfg(not(feature = "tls"))]
            let _ = serve_one(stream, peer, env).await;
          })
          .detach();
        }
        Either::Left(Err(err)) => break Err(err),
        Either::Right(()) => break Ok(()),
      }
    };

    let _ = timeout(cfg.drain_timeout, gate.close()).await;
    drop(watch);
    accept
  }
}

/// Runs one accepted connection, optionally through a TLS handshake.
#[cfg(feature = "tls")]
async fn serve_one<D, S, C>(
  stream: TcpStream<D>,
  peer: SocketAddr,
  env: ConnEnv<S, C>,
  tls: Option<TlsAcceptor>,
) -> Result<()>
where
  D: TcpDriver,
  C: Service<S>,
{
  match tls {
    Some(acceptor) => match acceptor.accept(stream).await {
      Ok(tls_stream) => {
        if tls_stream
          .alpn_protocol()
          .is_some_and(|proto| proto != b"http/1.1")
        {
          return Ok(());
        }
        handle_conn(tls_stream, peer, env).await
      }
      Err(_) => Ok(()),
    },
    None => handle_conn(stream, peer, env).await,
  }
}

/// Runs one accepted plain connection.
#[cfg(not(feature = "tls"))]
async fn serve_one<D, S, C>(
  stream: TcpStream<D>,
  peer: SocketAddr,
  env: ConnEnv<S, C>,
) -> Result<()>
where
  D: TcpDriver,
  C: Service<S>,
{
  handle_conn(stream, peer, env).await
}

/// Serves every request of one connection.
async fn handle_conn<I, S, C>(io: I, peer: SocketAddr, env: ConnEnv<S, C>) -> Result<()>
where
  I: AsyncReadRent + AsyncWriteRent,
  C: Service<S>,
{
  let h1 = H1Cfg::new()
    .with_max_head_len(env.cfg.max_head_len)
    .with_max_header_cnt(env.cfg.max_header_cnt);
  let mut conn = H1Conn::with_cfg(io, h1);
  conn.set_read_timeout(env.cfg.read_timeout);
  loop {
    if env.flag.as_ref().is_some_and(|flag| flag.hit()) {
      break;
    }
    let head = match select(conn.read_head(), env.notify.notified()).await {
      Either::Left(Ok(head)) => head,
      Either::Left(Err(err)) => {
        if SrvError::is_client_error(&err) {
          respond_error(conn.io_mut(), err.status(), Version::Http11).await;
        }
        return Ok(());
      }
      Either::Right(()) => break,
    };
    let version = head.version();
    if let Some(expect) = head.header("expect")
      && version == Version::Http11
    {
      if !expect.eq_ignore_ascii_case("100-continue") {
        respond_error(conn.io_mut(), StatusCode::EXPECTATION_FAILED, version).await;
        return Ok(());
      }
      if head.body_mode() != BodyMode::Empty {
        let (res, _) = conn
          .io_mut()
          .write_all(LocalBuf::from_static(b"HTTP/1.1 100 Continue\r\n\r\n"))
          .await;
        if res.is_err() {
          return Ok(());
        }
      }
    }
    let is_head = head.method().is_head();
    let req_keep = head.keep_alive();
    let body = match conn.read_body(env.cfg.max_body_len).await {
      Ok(body) => body,
      Err(err) => {
        if SrvError::is_client_error(&err) {
          respond_error(conn.io_mut(), err.status(), version).await;
        }
        return Ok(());
      }
    };
    let ctx = Ctx::new(
      PeerAddr::new(peer),
      head,
      body,
      Rc::clone(&env.router.state),
    );
    let resp = env.router.route.call(ctx).await;
    let meta = RespMeta {
      version,
      is_head,
      req_keep_alive: req_keep,
      keep_alive: env.cfg.keep_alive,
    };
    let keep = match write_response(conn.io_mut(), resp, meta).await {
      Ok(keep) => keep,
      Err(_) => return Ok(()),
    };
    if !keep {
      break;
    }
  }
  let _ = conn.io_mut().shutdown().await;
  Ok(())
}

/// Writes a minimal error response and closes the connection.
async fn respond_error<I: AsyncWriteRent>(io: &mut I, status: StatusCode, version: Version) {
  let mut out = LocalBufMut::with_cap(96);
  out.put_slice(match version {
    Version::Http10 => b"HTTP/1.0 ",
    Version::Http11 => b"HTTP/1.1 ",
  });
  let mut num = itoa::Buffer::new();
  out.put_slice(num.format(status.as_u16()).as_bytes());
  out.put_u8(b' ');
  out.put_slice(status.reason().as_bytes());
  out.put_slice(b"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
  let _ = io.write_all(out.freeze()).await;
}
