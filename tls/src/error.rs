//! Failure vocabulary of the TLS layer.

use core::result::Result as CoreResult;
use std::io::{Error as StdIoError, ErrorKind};

use hio_trait::IoError;
use rustls::Error as RustlsError;
use thiserror::Error as ThisError;

/// Why a TLS operation failed.
#[derive(Debug, ThisError)]
pub enum TlsError {
  /// The rustls state machine rejected the operation; forwarded unchanged.
  #[error(transparent)]
  Rustls(#[from] RustlsError),
  /// An operating-system or socket call failed; forwarded unchanged.
  #[error(transparent)]
  Io(#[from] StdIoError),
  /// The server name is not a valid DNS name.
  #[error("invalid DNS name")]
  InvalidDnsName,
  /// The transport ended before the peer sent a close notification.
  #[error("TLS stream ended without a close notification")]
  UnexpectedEof,
  /// A record needs more room than the largest pool block.
  #[error("TLS record exceeds every pool block")]
  RecordOverflow,
  /// The handshake stopped before application data could flow.
  #[error("TLS handshake did not complete")]
  HandshakeIncomplete,
  /// The kernel refused the traffic keys, or this stream cannot carry an
  /// offload.
  #[error("kernel TLS offload is unavailable")]
  UnsupportedKtls,
  /// A state this driver never produces, or an internal ceiling such as an
  /// exhausted record sequence.
  #[error("TLS state machine reached an unexpected state")]
  UnexpectedState,
}

impl TlsError {
  /// Error kind the I/O conversions publish.
  fn kind(&self) -> ErrorKind {
    match self {
      Self::Io(err) => err.kind(),
      Self::Rustls(_) | Self::RecordOverflow => ErrorKind::InvalidData,
      Self::InvalidDnsName => ErrorKind::InvalidInput,
      Self::UnexpectedEof => ErrorKind::UnexpectedEof,
      Self::HandshakeIncomplete => ErrorKind::NotConnected,
      Self::UnsupportedKtls => ErrorKind::Unsupported,
      Self::UnexpectedState => ErrorKind::Other,
    }
  }
}

/// Convenience alias shared by the TLS layer.
pub type Result<T> = CoreResult<T, TlsError>;

impl From<TlsError> for StdIoError {
  fn from(err: TlsError) -> Self {
    match err {
      TlsError::Io(err) => err,
      err => Self::new(err.kind(), err.to_string()),
    }
  }
}

impl From<TlsError> for IoError {
  fn from(err: TlsError) -> Self {
    StdIoError::from(err).into()
  }
}

impl From<IoError> for TlsError {
  #[inline]
  fn from(err: IoError) -> Self {
    Self::Io(err.into())
  }
}
