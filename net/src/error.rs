//! Failure of the shared network base layer.

use core::{net::AddrParseError, result::Result as CoreResult};
#[cfg(feature = "std")]
use std::io::{Error as StdIoError, ErrorKind as StdErrorKind};

#[cfg(not(feature = "std"))]
use hio_trait::ErrorKind;
use hio_trait::IoError;
use thiserror::Error as ThisError;

/// Why an address conversion or a buffer pool setup was rejected.
#[derive(Debug, ThisError)]
pub enum NetError {
  /// Text could not be parsed as a socket address.
  #[error("invalid socket address: {0}")]
  InvalidAddr(#[from] AddrParseError),
  /// The address source yielded no socket address.
  #[error("no socket address produced")]
  EmptyAddr,
  /// A buffer pool needs a non-zero capacity and reserved length.
  #[error("buffer pool capacity and length must be greater than zero")]
  ZeroBufPoolCfg,
  /// An operating system call failed; forwarded unchanged. The two cfg variants
  /// below differ only in the hosted versus portable error type they carry.
  #[cfg(feature = "std")]
  #[error(transparent)]
  Io(#[from] StdIoError),
  /// Portable counterpart of the variant above.
  #[cfg(not(feature = "std"))]
  #[error(transparent)]
  Io(#[from] IoError),
}

/// Convenience alias shared by the network base layer.
pub type Result<T> = CoreResult<T, NetError>;

/// Collapses a network failure into the closest standard error.
#[cfg(feature = "std")]
impl From<NetError> for StdIoError {
  #[inline]
  fn from(err: NetError) -> Self {
    match err {
      NetError::Io(err) => err,
      other => StdIoError::new(StdErrorKind::InvalidInput, other),
    }
  }
}

impl From<NetError> for IoError {
  #[inline]
  fn from(err: NetError) -> Self {
    #[cfg(feature = "std")]
    {
      StdIoError::from(err).into()
    }
    // Without the standard IO error the portable code is already available,
    // so a driver failure is forwarded and a policy failure keeps its class.
    #[cfg(not(feature = "std"))]
    {
      match err {
        NetError::Io(err) => err,
        _ => IoError::new(ErrorKind::InvalidInput),
      }
    }
  }
}

/// Without the standard IO error the `#[from]` derive above already provides
/// the identity conversion, so only the hosted build maps through `StdIoError`.
#[cfg(feature = "std")]
impl From<IoError> for NetError {
  #[inline]
  fn from(err: IoError) -> Self {
    Self::Io(err.into())
  }
}
