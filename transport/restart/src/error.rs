//! Error type of the restart subsystem.

use core::result::Result as CoreResult;

use hio_trait::IoError;
use thiserror::Error;

/// Failure reported by a restart control exchange or listener handover.
#[derive(Debug, Error)]
pub enum RestartError {
  /// Transport failure on the control channel.
  #[error(transparent)]
  Io(#[from] IoError),
  /// A control header, command or descriptor set violated the protocol.
  #[error("restart protocol: {0}")]
  Protocol(&'static str),
}

/// Result alias of the restart crate.
pub type Result<T> = CoreResult<T, RestartError>;
