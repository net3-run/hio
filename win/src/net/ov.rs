//! Overlapped stream operations shared by the protocol modules.

#[cfg(any(feature = "tcp", feature = "uds"))]
use std::mem::size_of;
#[cfg(any(feature = "tcp", feature = "uds", feature = "idle-poll"))]
use std::ptr;

use hio_slab::SlotKey;
use hio_trait::{BufResult, IoResult};
#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_trait::{IoBuf, IoBufMut, Shutdown};
#[cfg(any(feature = "tcp", feature = "uds"))]
use windows_sys::Win32::Networking::WinSock::{
  SD_BOTH, SD_RECEIVE, SD_SEND, SO_UPDATE_ACCEPT_CONTEXT, SO_UPDATE_CONNECT_CONTEXT, SOL_SOCKET,
  WSASend, listen, setsockopt, shutdown,
};
#[cfg(any(feature = "tcp", feature = "uds", feature = "idle-poll"))]
use windows_sys::Win32::Networking::WinSock::{SOCKET, WSABUF, WSARecv};
#[cfg(any(feature = "tcp", feature = "idle-poll"))]
use windows_sys::Win32::System::IO::OVERLAPPED;
use windows_sys::Win32::Foundation::HANDLE;

use super::err::normalize_sock_err;
#[cfg(any(feature = "tcp", feature = "uds"))]
use super::err::sock_target;
#[cfg(any(feature = "tcp", feature = "uds", feature = "idle-poll"))]
use super::{err::wsa_last_error, sock::WinSock};
use crate::iocp::{CancelTarget, OvState, OverlappedFuture, WinDriver, submit_ov_state};
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::raw_guard::{IoBufOwner, guard_new, guard_restore};

/// Builds the state of one submitted socket operation.
///
/// A socket layer reports a failure in Win32 terms while the same condition on
/// a synchronous Winsock call surfaces as a `WSAE*` code, so the error is
/// normalized before the shared builder decides whether the slot is still owned
/// by the kernel.
#[inline]
pub(crate) fn submit_sock_state(
  driver: &WinDriver,
  key: SlotKey,
  outcome: IoResult<usize>,
  skip_iocp: bool,
) -> OvState {
  submit_ov_state(driver, key, outcome.map_err(normalize_sock_err), skip_iocp)
}

/// Awaits one submitted socket operation and hands its payload back.
///
/// The cancellation target is the socket handle, so an early drop cancels the
/// overlapped call with `CancelIoEx` before the payload is released.
pub(crate) async fn await_sock_ov<P: 'static>(
  driver: &WinDriver,
  handle: HANDLE,
  state: OvState,
  payload: P,
) -> BufResult<usize, P> {
  let (res, payload) =
    OverlappedFuture::new(driver, CancelTarget::Overlapped(handle), state, payload).await;
  (res.map_err(normalize_sock_err), payload)
}

/// Slot kind of a pending accept.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) const KIND_ACCEPT: u8 = 1;
/// Slot kind of a pending connect.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) const KIND_CONNECT: u8 = 2;
/// Slot kind of a pending receive.
pub(crate) const KIND_RECV: u8 = 3;
/// Slot kind of a pending send.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) const KIND_SEND: u8 = 4;
/// Slot kind of a zero-byte idle-watch receive.
#[cfg(feature = "idle-poll")]
pub(crate) const KIND_IDLE_RECV: u8 = 9;

/// Starts listening on `sock` with `backlog` queued connections.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) fn stream_listen(driver: &WinDriver, sock: &WinSock, backlog: i32) -> IoResult<()> {
  let raw = sock_target(driver, sock)?;
  // SAFETY: `raw` is a live socket descriptor this loop owns.
  let res = unsafe { listen(raw, backlog) };
  if res != 0 {
    Err(wsa_last_error())
  } else {
    Ok(())
  }
}

/// Half-closes or fully closes `sock`.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) fn stream_shutdown(driver: &WinDriver, sock: &WinSock, how: Shutdown) -> IoResult<()> {
  let raw = sock_target(driver, sock)?;
  let code = match how {
    Shutdown::Read => SD_RECEIVE,
    Shutdown::Write => SD_SEND,
    Shutdown::Both => SD_BOTH,
  };
  // SAFETY: `raw` is a live socket descriptor this loop owns.
  let res = unsafe { shutdown(raw, code) };
  if res != 0 {
    Err(normalize_sock_err(wsa_last_error()))
  } else {
    Ok(())
  }
}

/// Returns the slot-stable flag word of an overlapped socket receive.
///
/// `WSARecv` writes the completed flags into a caller word that must stay valid
/// until the operation completes, including after its future was cancelled. A
/// socket bound to the completion port never uses the `hEvent` field of its
/// overlay, so the word lives inside the in-flight slot and no per-receive
/// storage is allocated.
#[cfg(any(feature = "tcp", feature = "idle-poll"))]
#[inline]
pub(crate) fn recv_flag_ptr(ov: *mut OVERLAPPED) -> *mut u32 {
  // SAFETY: `ov` addresses the live inline overlay of a slot allocated for this
  // receive, and the completion-port association makes `hEvent` unused.
  unsafe { (&raw mut (*ov).hEvent).cast::<u32>() }
}

/// Submits one zero-byte `WSARecv` under slot `kind`.
///
/// A null buffer with a count of one is deliberate: `dwBufferCount = 0` is
/// rejected with `WSAEFAULT`, while a single zero-length entry is accepted and
/// pins no non-paged page.
#[cfg(any(feature = "tcp", feature = "idle-poll"))]
pub(crate) fn submit_zero_recv(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  kind: u8,
) -> OvState {
  let (key, ov) = driver.alloc_slot(kind, 0);
  let wsabuf = WSABUF {
    len: 0,
    buf: ptr::null_mut(),
  };
  let mut got = 0u32;
  // SAFETY: `raw` is a live Winsock handle, `wsabuf` has length zero so the
  // null address is never dereferenced, `ov` is the inline overlay of the
  // allocated slot, and the reported flags land in that slot.
  let res = unsafe {
    WSARecv(
      raw,
      &raw const wsabuf,
      1,
      &raw mut got,
      recv_flag_ptr(ov),
      ov,
      None,
    )
  };
  let outcome = if res == 0 {
    Ok(got as usize)
  } else {
    Err(wsa_last_error())
  };
  submit_sock_state(driver, key, outcome, sock.skip_iocp_on_success())
}

/// Receives into `buf` on `sock` with one overlapped `WSARecv`.
///
/// The buffer travels with the future, so a cancellation keeps the storage the
/// kernel was offered alive until the completion that releases it.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) async fn stream_recv<B: IoBufMut>(
  driver: &WinDriver,
  sock: &WinSock,
  buf: B,
) -> BufResult<usize, B> {
  let raw = match sock_target(driver, sock) {
    Ok(raw) => raw,
    Err(err) => return (Err(err), buf),
  };
  if buf.buf_cap() == 0 {
    return (Ok(0), buf);
  }
  let (raw_buf, ptr, cap) = buf.into_raw_mut();
  let guard = guard_new::<IoBufOwner<B>>(raw_buf);
  let wsabuf = WSABUF {
    len: cap.min(u32::MAX as usize) as u32,
    buf: ptr,
  };
  let (key, ov) = driver.alloc_slot(KIND_RECV, 0);
  let mut got = 0u32;
  // SAFETY: `wsabuf` names `cap` writable bytes kept alive by `guard`, `ov` is
  // the inline overlay of the slot just allocated, and the reported flags land
  // in the slot so they outlive both this frame and a cancelled future.
  let res = unsafe {
    WSARecv(
      raw,
      &raw const wsabuf,
      1,
      &raw mut got,
      recv_flag_ptr(ov),
      ov,
      None,
    )
  };
  let outcome = if res == 0 {
    Ok(got as usize)
  } else {
    Err(wsa_last_error())
  };
  let state = submit_sock_state(driver, key, outcome, sock.skip_iocp_on_success());
  let (res, guard) = await_sock_ov(driver, sock.raw_handle(), state, guard).await;
  let mut buf = guard_restore::<IoBufOwner<B>>(guard);
  match res {
    Ok(n) => {
      // SAFETY: the kernel initialized exactly `n` bytes of the storage it was
      // offered, and `n` cannot exceed the capacity.
      unsafe { buf.set_len(n) };
      (Ok(n), buf)
    }
    Err(err) => (Err(err), buf),
  }
}

/// Sends `buf` on `sock` with one overlapped `WSASend`.
///
/// The buffer travels with the future for the same reason as in [`stream_recv`].
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) async fn stream_send<B: IoBuf>(
  driver: &WinDriver,
  sock: &WinSock,
  buf: B,
) -> BufResult<usize, B> {
  let raw = match sock_target(driver, sock) {
    Ok(raw) => raw,
    Err(err) => return (Err(err), buf),
  };
  if buf.buf_len() == 0 {
    return (Ok(0), buf);
  }
  let (raw_buf, ptr, len) = buf.into_raw();
  let guard = guard_new::<IoBufOwner<B>>(raw_buf);
  let wsabuf = WSABUF {
    len: len.min(u32::MAX as usize) as u32,
    buf: ptr.cast_mut(),
  };
  let (key, ov) = driver.alloc_slot(KIND_SEND, 0);
  let mut sent = 0u32;
  // SAFETY: `wsabuf` names `len` readable bytes kept alive by `guard`, and `ov`
  // is the inline overlay of the slot just allocated.
  let res = unsafe { WSASend(raw, &raw const wsabuf, 1, &raw mut sent, 0, ov, None) };
  let outcome = if res == 0 {
    Ok(sent as usize)
  } else {
    Err(wsa_last_error())
  };
  let state = submit_sock_state(driver, key, outcome, sock.skip_iocp_on_success());
  let (res, guard) = await_sock_ov(driver, sock.raw_handle(), state, guard).await;
  (res, guard_restore::<IoBufOwner<B>>(guard))
}

/// Records the accept context on a socket an `AcceptEx` just produced.
///
/// The listening handle must still be alive: the kernel copies it into the
/// accepted socket, which is what lets the accepted handle inherit the
/// listener's local address.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) fn update_accept_context(accept_raw: SOCKET, listener_raw: SOCKET) -> IoResult<()> {
  // SAFETY: `accept_raw` is a live socket and the option reads exactly one
  // `SOCKET` from `ctx`.
  let res = unsafe {
    setsockopt(
      accept_raw,
      SOL_SOCKET,
      SO_UPDATE_ACCEPT_CONTEXT,
      (&raw const listener_raw).cast::<u8>(),
      size_of::<SOCKET>() as i32,
    )
  };
  if res != 0 {
    Err(normalize_sock_err(wsa_last_error()))
  } else {
    Ok(())
  }
}

/// Records the connection context after a successful `ConnectEx`.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) fn update_connect_context(raw: SOCKET) -> IoResult<()> {
  // SAFETY: `raw` is a live connected socket, and the option takes a null value
  // with a zero length.
  let res = unsafe { setsockopt(raw, SOL_SOCKET, SO_UPDATE_CONNECT_CONTEXT, ptr::null(), 0) };
  if res != 0 {
    Err(normalize_sock_err(wsa_last_error()))
  } else {
    Ok(())
  }
}
