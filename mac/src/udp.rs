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
//! and forwards the `UdpDriver` contract.

#[cfg(debug_assertions)]
use std::env;
use std::{
  ffi::CStr,
  future::Future,
  io,
  mem::{align_of, size_of},
  net::SocketAddr,
  os::fd::RawFd,
  sync::OnceLock,
};

use hio_posix::err::{interrupted, would_block};
use hio_reactor::udp::{
  MsghdrX, UdpBatchHost, dont_frag_ok, gso_max_seg, recv_msg_loop, send_msg_loop, set_gro,
  set_tos_ecn, set_ttl, try_recv_batch, try_recv_from, try_send_batch, try_send_connected,
  try_send_gso, try_send_to, udp_bind, udp_connect, udp_local_addr, udp_recv_batch, udp_recv_from,
  udp_recv_meta_from, udp_send_batch, udp_send_connected, udp_send_gso, udp_send_to,
};
use hio_trait::{
  BufResult, IoBuf, IoBufMut, IoError, IoResult, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta,
};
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

impl UdpDriver for MacDriver {
  fn udp_bind(&self, sock: &MacSock, addr: SocketAddr) -> IoResult<()> {
    udp_bind(self, &sock.0, addr)
  }

  fn udp_connect(&self, sock: &MacSock, addr: SocketAddr) -> IoResult<()> {
    udp_connect(self, &sock.0, addr)
  }

  fn udp_local_addr(&self, sock: &MacSock) -> IoResult<SocketAddr> {
    udp_local_addr(self, &sock.0)
  }

  fn set_gro(&self, sock: &MacSock, enabled: bool) -> IoResult<()> {
    set_gro(self, &sock.0, enabled)
  }

  fn gso_max_seg(&self, sock: &MacSock) -> u16 {
    gso_max_seg(self, &sock.0)
  }

  fn set_tos_ecn(&self, sock: &MacSock, tos: u8) -> IoResult<()> {
    set_tos_ecn(self, &sock.0, tos)
  }

  fn set_ttl(&self, sock: &MacSock, ttl: u32) -> IoResult<()> {
    set_ttl(self, &sock.0, ttl)
  }

  fn dont_frag_ok(&self, sock: &MacSock) -> bool {
    dont_frag_ok(self, &sock.0)
  }

  fn udp_recv_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, B> {
    udp_recv_from(self, &sock.0, buf)
  }

  fn udp_recv_meta_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
  ) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, B> {
    udp_recv_meta_from(self, &sock.0, buf)
  }

  fn udp_send_to<'a, B: IoBuf>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_send_to(self, &sock.0, buf, addr)
  }

  fn udp_send_connected<'a, B: IoBuf>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    // XNU rejects an explicit destination on a connected datagram socket with
    // `EISCONN`, so the destination is omitted entirely.
    udp_send_connected(self, &sock.0, buf)
  }

  fn try_send_connected(&self, sock: &MacSock, buf: &[u8]) -> Option<IoResult<usize>> {
    try_send_connected(self, &sock.0, buf)
  }

  fn udp_recv_batch<'a, B: UdpBatchMut>(
    &'a self,
    sock: &'a MacSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_recv_batch(self, &sock.0, batch)
  }

  fn udp_send_batch<'a, B: UdpBatch>(
    &'a self,
    sock: &'a MacSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_send_batch(self, &sock.0, batch)
  }

  fn udp_send_gso<'a, B: IoBuf>(
    &'a self,
    sock: &'a MacSock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    udp_send_gso(self, &sock.0, buf, addr, seg_size)
  }

  fn try_recv_from(&self, sock: &MacSock, buf: &mut [u8]) -> Option<IoResult<(usize, SocketAddr)>> {
    try_recv_from(self, &sock.0, buf)
  }

  fn try_send_to(&self, sock: &MacSock, buf: &[u8], addr: SocketAddr) -> Option<IoResult<usize>> {
    try_send_to(self, &sock.0, buf, addr)
  }

  fn try_recv_batch(
    &self,
    sock: &MacSock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    try_recv_batch(self, &sock.0, buf_li, meta_li)
  }

  fn try_send_batch(
    &self,
    sock: &MacSock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    try_send_batch(self, &sock.0, pkt_li, addr_li)
  }

  fn try_send_gso(
    &self,
    sock: &MacSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    try_send_gso(self, &sock.0, seg_li, addr, seg_size)
  }
}
