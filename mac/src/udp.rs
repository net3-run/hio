#![cfg(all(target_os = "macos", feature = "udp"))]

//! macOS datagram primitives on top of the shared readiness engine.
//!
//! Darwin has no `recvmmsg`/`sendmmsg`, but XNU exposes the private
//! `recvmsg_x` and `sendmsg_x` system calls, which move up to 64 independent
//! datagrams in one call. Both symbols are resolved at run time through
//! `dlsym(RTLD_DEFAULT, ...)` and cached once per process, so a stripped sandbox
//! that hides them degrades to one `recvmsg` or `sendmsg` per datagram instead
//! of failing. A kernel that answers `ENOSYS` or `EOPNOTSUPP` takes the same
//! fallback.
//!
//! The shared engine owns the message headers, the batch tables, the ECN
//! decoder and the retry policy; this module only supplies the batched calls
//! and binds the driver to the shared contract.

#[cfg(debug_assertions)]
use std::env;
use std::{
  ffi::CStr,
  io,
  mem::{align_of, size_of},
  os::fd::RawFd,
  sync::OnceLock,
};

use hio_posix::err::{interrupted, would_block};
use hio_reactor::udp::{MsghdrX, UdpBatchHost, recv_msg_loop, send_msg_loop};
use hio_trait::{IoError, IoResult};
use libc::{ENOSYS, ENOTSUP, EOPNOTSUPP, MSG_DONTWAIT, RTLD_DEFAULT, c_int, c_uint, c_void, dlsym};

use crate::{kqueue::MacDriver, net::MacSock};

/// Environment variable that forces the per-message fallback in debug builds.
///
/// The integration tests set it for a child process, which lets them drive both
/// the batched calls and the fallback on a kernel that offers the batched calls.
#[cfg(debug_assertions)]
const ENV_NO_MSG_X: &str = "HIO_MAC_UDP_NO_MSG_X";

/// Signature of XNU `recvmsg_x`.
type RecvX = unsafe extern "C" fn(c_int, *mut MsghdrX, c_uint, c_int) -> isize;

/// Signature of XNU `sendmsg_x`.
type SendX = unsafe extern "C" fn(c_int, *const MsghdrX, c_uint, c_int) -> isize;

/// Batched-call symbols resolved for this process.
#[derive(Clone, Copy)]
struct MsgXFn {
  /// `recvmsg_x`, or `None` when the sandbox hides it.
  recv: Option<RecvX>,
  /// `sendmsg_x`, or `None` when the sandbox hides it.
  send: Option<SendX>,
}

/// Process-wide batched-call symbols.
static MSG_X_FN: OnceLock<MsgXFn> = OnceLock::new();

/// Whether a debug build disabled the batched calls through [`ENV_NO_MSG_X`].
#[cfg(debug_assertions)]
static MSG_X_DISABLED: OnceLock<bool> = OnceLock::new();

/// Looks up one private batched-call symbol at run time.
#[inline]
fn probe_fn<T: Copy>(name: &CStr) -> Option<T> {
  // A symbol resolves to a plain code pointer, so a type with another size or a
  // stricter alignment could not be read back from that pointer safely.
  const {
    assert!(
      size_of::<T>() == size_of::<*mut c_void>() && align_of::<T>() <= align_of::<*mut c_void>()
    );
  }
  // SAFETY: `dlsym` only reads the symbol table of the global scope the process
  // already has open.
  let sym = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
  if sym.is_null() {
    return None;
  }
  // SAFETY: a resolved symbol is the function described by `name`, and every `T`
  // used here is a pointer-sized `extern "C"` function type, so the pointer bits
  // are a valid value of `T`.
  Some(unsafe { *(&raw const sym).cast::<T>() })
}

/// Returns the batched-call symbols, resolving them on first use.
#[inline]
fn msg_x_fn() -> MsgXFn {
  *MSG_X_FN.get_or_init(|| MsgXFn {
    recv: probe_fn::<RecvX>(c"recvmsg_x"),
    send: probe_fn::<SendX>(c"sendmsg_x"),
  })
}

/// Whether the batched system calls may be used.
///
/// Debug builds honour [`ENV_NO_MSG_X`] so the integration tests can drive the
/// per-message fallback; the variable is read once per process instead of
/// taking the global environment lock on every batch. Release builds always
/// keep the batched calls.
#[inline]
fn msg_x_enabled() -> bool {
  #[cfg(debug_assertions)]
  {
    !*MSG_X_DISABLED.get_or_init(|| env::var_os(ENV_NO_MSG_X).is_some())
  }
  #[cfg(not(debug_assertions))]
  {
    true
  }
}

/// Whether a batched call is absent from this kernel instead of failing.
#[inline]
fn msg_x_unavailable(err: &IoError) -> bool {
  matches!(err.raw_os_error(), Some(ENOSYS | ENOTSUP | EOPNOTSUPP))
}

impl UdpBatchHost for MacDriver {
  fn recv_batch(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>> {
    let cnt = hdr_li.len();
    if msg_x_enabled()
      && let Some(recv) = msg_x_fn().recv
    {
      loop {
        // SAFETY: `hdr_li` holds `cnt` initialized headers, each naming one
        // live vector entry, address buffer and control buffer in the
        // caller's frame, and `fd` is a live socket.
        let n = unsafe { recv(fd, hdr_li.as_mut_ptr(), cnt as c_uint, MSG_DONTWAIT) };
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
        if msg_x_unavailable(&err) {
          break;
        }
        return Some(Err(err));
      }
    }
    recv_msg_loop(fd, hdr_li)
  }

  fn send_batch(fd: RawFd, hdr_li: &[MsghdrX]) -> Option<IoResult<usize>> {
    let cnt = hdr_li.len();
    if msg_x_enabled()
      && let Some(send) = msg_x_fn().send
    {
      loop {
        // SAFETY: `hdr_li` holds `cnt` initialized headers, each naming one
        // live vector entry and one live destination address in the caller's
        // frame, and `fd` is a live socket.
        let n = unsafe { send(fd, hdr_li.as_ptr(), cnt as c_uint, MSG_DONTWAIT) };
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
        if msg_x_unavailable(&err) {
          break;
        }
        return Some(Err(err));
      }
    }
    send_msg_loop::<Self>(fd, hdr_li)
  }
}

hio_reactor::udp_driver_impl!(MacDriver, MacSock);
