#![cfg(all(target_os = "linux", feature = "fs", feature = "tcp"))]

//! Linux `sendfile` transfer from a file to a stream socket.
//!
//! `sendfile` copies a file range into a socket inside the kernel, so no byte of
//! the payload reaches user space and a chunk costs one system call instead of a
//! read followed by a write. A socket whose send buffer fills answers `EAGAIN`,
//! which parks the transfer on the writable readiness of the handle exactly like
//! an ordinary send, so a slow receiver slows the transfer down instead of
//! failing it.

use std::{future::Future, io, os::fd::AsRawFd};

use hio_posix::err::{interrupted, range_error, would_block};
use hio_reactor::{
  ReactorHost,
  net::{sock_target, wait_write},
};
use hio_trait::{ErrorKind, IoError, IoResult, SendFileDriver, SockType};
use libc::{off_t, sendfile};

use crate::epoll::EpollDriver;

/// Largest range moved by one `sendfile` call.
///
/// A wider range is split so a receiver that stops draining is noticed between
/// chunks instead of after the whole range was handed to the kernel.
const MAX_SENDFILE_CHUNK: u64 = 1 << 20;

impl SendFileDriver for EpollDriver {
  fn send_file_raw<'a>(
    &'a self,
    file: &'a Self::File,
    sock: &'a Self::Sock,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<u64>> + use<'a> {
    let file_fd = self.file_target(file);
    async move {
      // The clone keeps the descriptor open across every wait, so a cancelled
      // transfer or a dropped handle can never hand the kernel a closed number.
      let file_fd = file_fd?;
      let _ = sock_target(self, &sock.0)?;
      if sock.sock_type() != SockType::Stream {
        return Err(IoError::new(ErrorKind::InvalidInput));
      }
      if off > i64::MAX as u64 {
        return Err(range_error());
      }
      // An offset beyond the signed kernel field cannot name a byte, so the
      // range stops there instead of wrapping into a negative position.
      let len = len.min((i64::MAX as u64).saturating_sub(off));
      if len == 0 {
        return Ok(0);
      }
      let ready = sock.0.ready();
      let mut sent = 0u64;
      while sent < len {
        // A close takes the descriptor away from the handle, so the number is
        // re-read every turn instead of being cached across a wait.
        let sock_fd = sock_target(self, &sock.0)?;
        let cur = off.checked_add(sent).ok_or_else(range_error)?;
        let mut cur_off = off_t::try_from(cur).map_err(|_| range_error())?;
        let chunk = (len - sent).min(MAX_SENDFILE_CHUNK) as usize;
        // SAFETY: `sock_fd` is a live stream socket this loop owns, `file_fd`
        // owns a live descriptor for the whole call, and `cur_off` is the
        // writable offset the kernel advances by the bytes it moved.
        let res = unsafe { sendfile(sock_fd, file_fd.as_raw_fd(), &raw mut cur_off, chunk) };
        if res > 0 {
          sent += res as u64;
          continue;
        }
        if res == 0 {
          // The file ended before the range the caller asked for.
          break;
        }
        let err = IoError::from(io::Error::last_os_error());
        if interrupted(&err) {
          continue;
        }
        if would_block(&err) {
          // The send buffer is full, which is ordinary backpressure: clear the
          // cached writable bit, park on the writable side and retry the range.
          ready.clear(EpollDriver::CLEAR_WRITE);
          wait_write(&sock.0).await?;
          continue;
        }
        return Err(err);
      }
      Ok(sent)
    }
  }
}
