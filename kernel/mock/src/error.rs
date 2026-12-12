//! Shared constructor for the fixed error values of the mock backend.

use std::io;

use hio_trait::IoError;

/// Builds one fixed error value from a kind and a static message.
///
/// Every module routes its error construction through this single constructor,
/// so the `IoError` conversion stays identical everywhere.
#[inline]
pub(crate) fn err(kind: io::ErrorKind, msg: &'static str) -> IoError {
  IoError::from(io::Error::new(kind, msg))
}
