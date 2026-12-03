//! Client and server sides of the TLS layer.

use std::rc::Rc;

use hio_buf::BufPool;
use rustls::{
  ClientConfig, ServerConfig, client::UnbufferedClientConnection, pki_types::ServerName,
  server::UnbufferedServerConnection,
};

use super::{SharedCfg, TlsIo, TlsStream, state::UserConn};
use crate::error::{Result, TlsError};

/// Client side of the TLS layer.
pub struct TlsConnector {
  /// Shared configuration handed to every connection.
  cfg: SharedCfg<ClientConfig>,
  /// Buffer pool every stream window is leased from.
  pool: Rc<BufPool>,
}

impl TlsConnector {
  /// Builds a connector over `cfg` with a fresh buffer pool.
  pub fn new(cfg: SharedCfg<ClientConfig>) -> Self {
    Self {
      cfg,
      pool: Rc::new(BufPool::new()),
    }
  }

  /// Replaces the buffer pool shared by every stream this connector opens.
  #[inline]
  pub fn with_pool(mut self, pool: Rc<BufPool>) -> Self {
    self.pool = pool;
    self
  }

  /// Shares the configuration handle with one connection.
  #[inline]
  fn share(&self) -> SharedCfg<ClientConfig> {
    self.cfg.clone()
  }

  /// Runs a client handshake over `io`.
  ///
  /// # Errors
  ///
  /// Returns [`TlsError::InvalidDnsName`] when `server_name` is not a DNS name,
  /// any rustls or transport failure during the handshake, and
  /// [`TlsError::HandshakeIncomplete`] when the peer closes before keys exist.
  pub async fn connect<S: TlsIo>(&self, server_name: &str, io: S) -> Result<TlsStream<S>> {
    let name = ServerName::try_from(server_name)
      .map_err(|_| TlsError::InvalidDnsName)?
      .to_owned();
    let conn = UnbufferedClientConnection::new(self.share(), name)?;
    let extract = self.cfg.enable_secret_extraction;
    let mut stream = TlsStream::new(io, Rc::clone(&self.pool), UserConn::Client(conn), extract);
    stream.handshake().await?;
    stream.offload()?;
    Ok(stream)
  }
}

impl Clone for TlsConnector {
  /// Shares the configuration and the buffer pool with the clone.
  #[inline]
  fn clone(&self) -> Self {
    Self {
      cfg: self.cfg.clone(),
      pool: Rc::clone(&self.pool),
    }
  }
}

/// Server side of the TLS layer.
pub struct TlsAcceptor {
  /// Shared configuration handed to every connection.
  cfg: SharedCfg<ServerConfig>,
  /// Buffer pool every stream window is leased from.
  pool: Rc<BufPool>,
}

impl TlsAcceptor {
  /// Builds an acceptor over `cfg` with a fresh buffer pool.
  pub fn new(cfg: SharedCfg<ServerConfig>) -> Self {
    Self {
      cfg,
      pool: Rc::new(BufPool::new()),
    }
  }

  /// Replaces the buffer pool shared by every stream this acceptor accepts.
  #[inline]
  pub fn with_pool(mut self, pool: Rc<BufPool>) -> Self {
    self.pool = pool;
    self
  }

  /// Shares the configuration handle with one connection.
  #[inline]
  fn share(&self) -> SharedCfg<ServerConfig> {
    self.cfg.clone()
  }

  /// Runs a server handshake over `io`.
  ///
  /// # Errors
  ///
  /// Returns any rustls or transport failure during the handshake, and
  /// [`TlsError::HandshakeIncomplete`] when the peer closes before keys exist.
  pub async fn accept<S: TlsIo>(&self, io: S) -> Result<TlsStream<S>> {
    let conn = UnbufferedServerConnection::new(self.share())?;
    let extract = self.cfg.enable_secret_extraction;
    let mut stream = TlsStream::new(io, Rc::clone(&self.pool), UserConn::Server(conn), extract);
    stream.handshake().await?;
    stream.offload()?;
    Ok(stream)
  }

  /// Runs a server handshake over `io` and returns any client SNI hostname.
  ///
  /// The hostname is captured during the handshake and survives kernel TLS
  /// offload without adding per-connection state to [`TlsStream`].
  ///
  /// # Errors
  ///
  /// Returns any rustls or transport failure during the handshake, and
  /// [`TlsError::HandshakeIncomplete`] when the peer closes before keys exist.
  pub async fn accept_with_sni<S: TlsIo>(&self, io: S) -> Result<(TlsStream<S>, Option<Box<str>>)> {
    let conn = UnbufferedServerConnection::new(self.share())?;
    let extract = self.cfg.enable_secret_extraction;
    let mut stream = TlsStream::new(io, Rc::clone(&self.pool), UserConn::Server(conn), extract);
    let sni = stream.handshake_with_sni().await?;
    stream.offload()?;
    Ok((stream, sni))
  }
}

impl Clone for TlsAcceptor {
  /// Shares the configuration and the buffer pool with the clone.
  #[inline]
  fn clone(&self) -> Self {
    Self {
      cfg: self.cfg.clone(),
      pool: Rc::clone(&self.pool),
    }
  }
}
