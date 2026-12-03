#![cfg(all(target_os = "linux", feature = "udp"))]

//! Linux datagram primitives on top of the shared readiness engine.
//!
//! Batched transfers use `recvmmsg` and `sendmmsg` directly and fall back to
//! per-message calls only when the kernel answers `ENOSYS`. Ancillary data
//! decodes `UDP_GRO` and ECN bits while sends negotiate `UDP_SEGMENT` per
//! socket. The shared engine owns everything else, so this module only supplies
//! the batched calls and binds the driver to the shared contract.

use std::{io, os::fd::RawFd, ptr::null_mut};

use hio_posix::err::{interrupted, would_block};
use hio_reactor::udp::{MsghdrX, UdpBatchHost, recv_msg_loop, send_msg_loop};
use hio_trait::{IoError, IoResult};
use libc::{ENOSYS, MSG_DONTWAIT, c_int, c_uint, recvmmsg, sendmmsg};

use crate::{epoll::EpollDriver, net::EpollSock};

/// Converts `MSG_*` flags to the platform `recvmmsg`/`sendmmsg` parameter type.
#[cfg(target_env = "musl")]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_uint {
  flag as c_uint
}

/// Converts `MSG_*` flags to the platform `recvmmsg`/`sendmmsg` parameter type.
#[cfg(not(target_env = "musl"))]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_int {
  flag
}

impl UdpBatchHost for EpollDriver {
  fn recv_batch(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>> {
    loop {
      // SAFETY: `hdr_li` holds `hdr_li.len()` initialized headers with live
      // iovecs, address storage and control buffers, and `fd` is a live socket.
      let n = unsafe {
        recvmmsg(
          fd,
          hdr_li.as_mut_ptr().cast(),
          hdr_li.len() as c_uint,
          mmsg_flag(MSG_DONTWAIT),
          null_mut(),
        )
      };
      if n >= 0 {
        return Some(Ok(n as usize));
      }
      let err = IoError::from(io::Error::last_os_error());
      if interrupted(&err) {
        continue;
      }
      if would_block(&err) {
        return None;
      }
      if err.raw_os_error() == Some(ENOSYS) {
        return recv_msg_loop(fd, hdr_li);
      }
      return Some(Err(err));
    }
  }

  fn send_batch(fd: RawFd, hdr_li: &[MsghdrX]) -> Option<IoResult<usize>> {
    loop {
      // SAFETY: `hdr_li` holds `hdr_li.len()` initialized headers with live
      // iovecs and destination addresses, and `fd` is a live socket.
      let n = unsafe {
        sendmmsg(
          fd,
          hdr_li.as_ptr().cast_mut().cast(),
          hdr_li.len() as c_uint,
          mmsg_flag(MSG_DONTWAIT | libc::MSG_NOSIGNAL),
        )
      };
      if n >= 0 {
        return Some(Ok(n as usize));
      }
      let err = IoError::from(io::Error::last_os_error());
      if interrupted(&err) {
        continue;
      }
      if would_block(&err) {
        return None;
      }
      if err.raw_os_error() == Some(ENOSYS) {
        return send_msg_loop::<Self>(fd, hdr_li);
      }
      return Some(Err(err));
    }
  }
}

hio_reactor::udp_driver_impl!(EpollDriver, EpollSock);
