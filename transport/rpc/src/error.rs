//! Structured error vocabulary for `hio_rpc`.

use thiserror::Error;

/// Compact structured RPC error.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RpcErr {
  /// Application-level error returned by the remote method.
  #[error("rpc status {code}: {msg}")]
  Status {
    /// Application or protocol status code.
    code: u16,
    /// Human-readable error detail.
    msg: Box<str>,
  },
  /// Explicit deadline expired before completion.
  #[error("rpc timeout")]
  Timeout,
  /// Call canceled by the peer or caller.
  #[error("rpc canceled")]
  Canceled,
  /// Server generation is draining; caller should open a new connection.
  #[error("rpc peer draining")]
  Draining,
  /// `icode` or frame codec error.
  #[error("rpc codec error: {0}")]
  Codec(Box<str>),
  /// Underlying QUIC transport error.
  #[error("rpc transport error: {0}")]
  Transport(Box<str>),
  /// Connection or stream closed unexpectedly.
  #[error("rpc closed")]
  Closed,
}

/// Convenience result alias for RPC calls.
pub type RpcResult<T> = Result<T, RpcErr>;
