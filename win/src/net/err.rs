//! Socket error translation and handle lookup.

use std::{io, net::SocketAddr};

use hio_trait::{
  Domain, IoError, IoResult,
  text::TXT_FOREIGN_SOCK,
};
use windows_sys::Win32::{
  Foundation::{
    ERROR_CONNECTION_ABORTED, ERROR_CONNECTION_COUNT_LIMIT, ERROR_CONNECTION_REFUSED,
    ERROR_GRACEFUL_DISCONNECT, ERROR_HOST_UNREACHABLE, ERROR_NETNAME_DELETED,
    ERROR_NETWORK_UNREACHABLE, ERROR_PORT_UNREACHABLE, ERROR_SEM_TIMEOUT,
  },
  Networking::WinSock::{
    AF_INET, AF_INET6, INVALID_SOCKET, SOCKADDR, SOCKET, WSAECONNABORTED, WSAECONNREFUSED,
    WSAECONNRESET, WSAEHOSTUNREACH, WSAENETUNREACH, WSAETIMEDOUT, WSAGetLastError, getsockname,
  },
};

use super::{addr::SockAddrBuf, sock::WinSock, wsa::protocol_info};
use crate::iocp::{WinDriver, cancelled_status};

/// Message returned when a closed handle is submitted again.
const TXT_CLOSED: &str = "socket already closed";

/// Last Winsock failure as an `IoError`.
#[inline]
pub(crate) fn wsa_last_error() -> IoError {
  // SAFETY: `WSAGetLastError` only reads the per-thread Winsock error slot.
  IoError::from(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }))
}

/// Translates a completion error to the code a caller expects.
///
/// An overlapped operation reports a network failure as a Win32 code, while the
/// same condition on a synchronous Winsock call surfaces as a `WSAE*` code. The
/// kernel commonly yields `ERROR_NETNAME_DELETED` for a peer reset and
/// `ERROR_PORT_UNREACHABLE` / `ERROR_GRACEFUL_DISCONNECT` for related teardown
/// paths. Mapping each Win32 code onto its Winsock equivalent keeps
/// `io::Error::kind()` identical whether a socket call completes inline or
/// through the completion port.
///
/// A cancelled operation is not a timeout. `ERROR_OPERATION_ABORTED` is what
/// `CancelIoEx` reports, and both it and `ERROR_CANCELLED` are also what the
/// kernel reports for an operation whose socket or handle was closed under it.
/// The only cancellation this backend issues is `CancelIoEx` on an abandoned
/// future, whose completion the orphan table discards, so a waiter that
/// observes either code lost its handle and is answered with the portable
/// closed-handle error. std maps 995 to `TimedOut` and 1223 to `Uncategorized`,
/// which would hide a dead socket behind a bogus timeout; a peer abort stays
/// [`ERROR_CONNECTION_ABORTED`] and keeps `ConnectionAborted`.
#[inline]
pub(crate) fn normalize_sock_err(err: IoError) -> IoError {
  // Win32 codes are `u32` and Winsock codes are `i32`; every Win32 code is
  // positive and well below the `WSAE*` range, so the cast is lossless and the
  // two spaces never collide. `WSA_OPERATION_ABORTED` spells the same 995 as
  // the Win32 code, so both paths land on the closed-handle answer.
  let winsock = match err.raw_os_error().map(|code| code as u32) {
    // The completion loop owns the cancellation rule, so a synchronous call
    // that observes the same status answers identically.
    Some(code) if cancelled_status(code) => return IoError::closed(),
    Some(ERROR_NETNAME_DELETED | ERROR_PORT_UNREACHABLE | ERROR_GRACEFUL_DISCONNECT) => {
      WSAECONNRESET
    }
    Some(ERROR_CONNECTION_REFUSED | ERROR_CONNECTION_COUNT_LIMIT) => WSAECONNREFUSED,
    Some(ERROR_CONNECTION_ABORTED) => WSAECONNABORTED,
    Some(ERROR_HOST_UNREACHABLE) => WSAEHOSTUNREACH,
    Some(ERROR_NETWORK_UNREACHABLE) => WSAENETUNREACH,
    Some(ERROR_SEM_TIMEOUT) => WSAETIMEDOUT,
    _ => return err,
  };
  IoError::from(io::Error::from_raw_os_error(winsock))
}

/// Address family of a winsock socket handle.
pub(super) fn sock_domain(sock: SOCKET) -> IoResult<Domain> {
  if let Some(domain) = protocol_domain(sock) {
    return Ok(domain);
  }
  name_domain(sock)
}

/// Address family the provider of `sock` reports.
fn protocol_domain(sock: SOCKET) -> Option<Domain> {
  match protocol_info(sock)?.iAddressFamily {
    family if family == i32::from(AF_INET) => Some(Domain::V4),
    family if family == i32::from(AF_INET6) => Some(Domain::V6),
    _ => None,
  }
}

/// Address family named by the local address of `sock`.
fn name_domain(sock: SOCKET) -> IoResult<Domain> {
  let mut sa = SockAddrBuf::empty();
  // SAFETY: `sa` owns one address buffer and reports its capacity, so the
  // kernel writes at most one address into it and updates the length in place.
  let res = unsafe { getsockname(sock, sa.as_mut_ptr(), sa.len_mut()) };
  if res != 0 {
    return Err(wsa_last_error());
  }
  match sa.to_addr()? {
    SocketAddr::V4(_) => Ok(Domain::V4),
    SocketAddr::V6(_) => Ok(Domain::V6),
  }
}

/// Looks up one local or peer name of `sock`.
#[cfg(any(feature = "tcp", feature = "udp"))]
pub(crate) fn sock_name(
  sock: SOCKET,
  lookup: unsafe extern "system" fn(SOCKET, *mut SOCKADDR, *mut i32) -> i32,
) -> IoResult<SocketAddr> {
  let mut sa = SockAddrBuf::empty();
  // SAFETY: `sa` owns one address buffer and reports its capacity, so the
  // kernel writes at most one address into it and updates the length in place;
  // `sock` is a live socket this loop owns.
  let res = unsafe { lookup(sock, sa.as_mut_ptr(), sa.len_mut()) };
  if res != 0 {
    return Err(wsa_last_error());
  }
  sa.to_addr()
}

/// Resolves the socket handle an operation addresses.
///
/// The handle must belong to this loop and still own a descriptor; an operation
/// issued after a close took the descriptor away is rejected instead of
/// touching a stale socket value.
pub(crate) fn sock_target(driver: &WinDriver, sock: &WinSock) -> IoResult<SOCKET> {
  if !sock.belongs_to(driver.inner()) {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_FOREIGN_SOCK,
    )));
  }
  let raw = sock.raw_socket();
  if raw == INVALID_SOCKET {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_CLOSED,
    )));
  }
  Ok(raw)
}
