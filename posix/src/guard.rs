//! Raw descriptor helpers shared by every POSIX capability.

use std::{io, os::fd::RawFd};

use hio_trait::{IoError, IoResult};
use libc::{F_GETFD, F_SETFD, FD_CLOEXEC, fcntl};

use crate::err::{closed_error, retry_eintr};

/// Rejects a raw handle that is not open.
pub fn check_raw_fd(raw: RawFd) -> IoResult<()> {
  if raw < 0 {
    return Err(closed_error());
  }
  // SAFETY: `fcntl(F_GETFD)` safely probes descriptor validity.
  if unsafe { fcntl(raw, F_GETFD) } < 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Marks one descriptor close-on-exec.
pub fn set_cloexec(raw: RawFd) -> IoResult<()> {
  retry_eintr(|| {
    // SAFETY: `raw` is live in this process.
    unsafe { fcntl(raw, F_SETFD, FD_CLOEXEC) }
  })
  .map(|_| ())
}
