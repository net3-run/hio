#![cfg(target_os = "linux")]

//! Shared event-counter descriptor used by both Linux wake paths.
//!
//! The completion loop writes into a wake descriptor and the readiness loop
//! reads one; both need the same non-blocking, close-on-exec counter and the
//! same interrupted-read handling, so they live here once.

use std::{
  io,
  mem::size_of,
  os::fd::{FromRawFd, OwnedFd, RawFd},
};

use hio_trait::{IoError, IoResult};
use libc::{EAGAIN, EFD_CLOEXEC, EFD_NONBLOCK, EINTR};

/// Creates a non-blocking close-on-exec event descriptor.
pub fn new_event_fd() -> IoResult<OwnedFd> {
  // SAFETY: `eventfd` has no pointer arguments and returns a fresh descriptor
  // or a negative error.
  let fd = unsafe { libc::eventfd(0, EFD_NONBLOCK | EFD_CLOEXEC) };
  if fd < 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // SAFETY: `fd` is a fresh descriptor that this function takes ownership of.
  Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// Raises the counter by one, ignoring an interrupted or saturated write.
///
/// A full counter already carries the wake, so `EAGAIN` is success; only a
/// real failure is reported, and the caller then withdraws its notification
/// bit so a retry reaches the descriptor again.
pub fn signal_event_fd(fd: RawFd) -> IoResult<()> {
  let buf = 1u64.to_ne_bytes();
  loop {
    // SAFETY: `fd` is a live event descriptor and `buf` is its exact 8-byte
    // write size.
    let res = unsafe { libc::write(fd, buf.as_ptr().cast(), buf.len()) };
    if res >= 0 {
      return Ok(());
    }
    let err = IoError::from(io::Error::last_os_error());
    match err.raw_os_error() {
      Some(EINTR) => continue,
      Some(EAGAIN) => return Ok(()),
      _ => return Err(err),
    }
  }
}

/// Reads and clears the counter, ignoring an interrupted read.
pub fn drain_event_fd(fd: RawFd) {
  let mut buf = [0u8; size_of::<u64>()];
  loop {
    // SAFETY: `fd` is a live event descriptor and `buf` is its exact 8-byte
    // read size.
    let res = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
    if res >= 0 {
      return;
    }
    if IoError::from(io::Error::last_os_error()).raw_os_error() != Some(EINTR) {
      return;
    }
  }
}
