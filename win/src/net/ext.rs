//! Per-loop cache of the Winsock extension entry points.

use std::{
  ffi::c_void,
  io,
  mem::{MaybeUninit, size_of},
  ptr,
};

use hio_trait::{Domain, IoError, IoResult};
use windows_sys::{
  Win32::{
    Foundation::HANDLE,
    Networking::WinSock::{
      LPFN_ACCEPTEX, LPFN_CONNECTEX, LPFN_GETACCEPTEXSOCKADDRS, LPFN_TRANSMITFILE, LPFN_WSARECVMSG,
      LPFN_WSASENDMSG, LPWSAOVERLAPPED_COMPLETION_ROUTINE, SIO_GET_EXTENSION_FUNCTION_POINTER,
      SOCKADDR, SOCKET, TRANSMIT_FILE_BUFFERS, WSAEINVAL, WSAID_ACCEPTEX, WSAID_CONNECTEX,
      WSAID_GETACCEPTEXSOCKADDRS, WSAID_TRANSMITFILE, WSAID_WSARECVMSG, WSAID_WSASENDMSG, WSAIoctl,
      WSAMSG,
    },
    System::IO::OVERLAPPED,
  },
  core::{BOOL, GUID},
};

use super::err::wsa_last_error;

/// Entry point type of `AcceptEx`.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) type AcceptExFn = unsafe extern "system" fn(
  SOCKET,
  SOCKET,
  *mut c_void,
  u32,
  u32,
  u32,
  *mut u32,
  *mut OVERLAPPED,
) -> BOOL;

/// Entry point type of `GetAcceptExSockaddrs`.
#[cfg(feature = "tcp")]
pub(crate) type GetAcceptExSockaddrsFn = unsafe extern "system" fn(
  *const c_void,
  u32,
  u32,
  u32,
  *mut *mut SOCKADDR,
  *mut i32,
  *mut *mut SOCKADDR,
  *mut i32,
);

/// Entry point type of `ConnectEx`.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) type ConnectExFn = unsafe extern "system" fn(
  SOCKET,
  *const SOCKADDR,
  i32,
  *const c_void,
  u32,
  *mut u32,
  *mut OVERLAPPED,
) -> BOOL;

/// Entry point type of `WSARecvMsg`.
#[cfg(feature = "udp")]
pub(crate) type WsaRecvMsgFn = unsafe extern "system" fn(
  SOCKET,
  *mut WSAMSG,
  *mut u32,
  *mut OVERLAPPED,
  LPWSAOVERLAPPED_COMPLETION_ROUTINE,
) -> i32;

/// Entry point type of `WSASendMsg`.
#[cfg(feature = "udp")]
pub(crate) type WsaSendMsgFn = unsafe extern "system" fn(
  SOCKET,
  *const WSAMSG,
  u32,
  *mut u32,
  *mut OVERLAPPED,
  LPWSAOVERLAPPED_COMPLETION_ROUTINE,
) -> i32;

/// Entry point type of `TransmitFile`.
#[cfg(all(feature = "fs", feature = "tcp"))]
pub(crate) type TransmitFileFn = unsafe extern "system" fn(
  SOCKET,
  HANDLE,
  u32,
  u32,
  *mut OVERLAPPED,
  *const TRANSMIT_FILE_BUFFERS,
  u32,
) -> BOOL;

/// Entry points cached for one address family.
///
/// Every field keeps the raw nullable pointer Winsock returned, so a provider
/// that resolves an extension to null is remembered as absent instead of being
/// queried again.
#[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
#[derive(Default)]
struct WsaExtSlot {
  /// `AcceptEx` entry point.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  accept_ex: Option<Result<LPFN_ACCEPTEX, i32>>,
  /// `GetAcceptExSockaddrs` entry point.
  #[cfg(feature = "tcp")]
  get_addr_fn: Option<Result<LPFN_GETACCEPTEXSOCKADDRS, i32>>,
  /// `ConnectEx` entry point.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  connect_ex: Option<Result<LPFN_CONNECTEX, i32>>,
  /// `TransmitFile` entry point.
  #[cfg(all(feature = "fs", feature = "tcp"))]
  transmit_file: Option<Result<LPFN_TRANSMITFILE, i32>>,
  /// `WSARecvMsg` entry point.
  #[cfg(feature = "udp")]
  wsa_recv_msg: Option<Result<LPFN_WSARECVMSG, i32>>,
  /// `WSASendMsg` entry point.
  #[cfg(feature = "udp")]
  wsa_send_msg: Option<Result<LPFN_WSASENDMSG, i32>>,
}

/// Per-loop cache of the Winsock extension entry points.
///
/// A lookup costs one synchronous ioctl, so each one is performed lazily, once
/// per `(family, extension)`, and a failure is cached as well: a provider that
/// cannot offer an extension never sees the request again. [`Self::query_cnt`]
/// exposes how many ioctls actually ran, which lets a test prove that a busy
/// loop performs no redundant lookup.
pub(crate) struct WsaExtCache {
  /// Entry points of IPv4 sockets.
  #[cfg(any(feature = "tcp", feature = "udp"))]
  slot_v4: WsaExtSlot,
  /// Entry points of IPv6 sockets.
  #[cfg(any(feature = "tcp", feature = "udp"))]
  slot_v6: WsaExtSlot,
  /// Entry points of local stream sockets.
  #[cfg(feature = "uds")]
  slot_unix: WsaExtSlot,
  /// ioctls that actually reached the kernel.
  query_cnt: u64,
}

impl Default for WsaExtCache {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl WsaExtCache {
  /// Cache with no resolved entry point.
  pub(crate) fn new() -> Self {
    Self {
      #[cfg(any(feature = "tcp", feature = "udp"))]
      slot_v4: WsaExtSlot::default(),
      #[cfg(any(feature = "tcp", feature = "udp"))]
      slot_v6: WsaExtSlot::default(),
      #[cfg(feature = "uds")]
      slot_unix: WsaExtSlot::default(),
      query_cnt: 0,
    }
  }

  /// ioctls that actually reached the kernel.
  #[inline]
  pub(crate) fn query_cnt(&self) -> u64 {
    self.query_cnt
  }

  /// Entry slot and ioctl counter of `domain`.
  #[cfg(any(feature = "tcp", feature = "udp"))]
  fn slot_for(&mut self, domain: Domain) -> (&mut WsaExtSlot, &mut u64) {
    let slot = match domain {
      Domain::V4 => &mut self.slot_v4,
      Domain::V6 => &mut self.slot_v6,
    };
    (slot, &mut self.query_cnt)
  }

  /// Entry slot and ioctl counter shared by every local stream socket.
  #[cfg(feature = "uds")]
  fn unix_slot(&mut self) -> (&mut WsaExtSlot, &mut u64) {
    (&mut self.slot_unix, &mut self.query_cnt)
  }

  /// Entry points shared by the accept path of `domain`.
  #[cfg(feature = "tcp")]
  pub(crate) fn accept_pair(
    &mut self,
    sock: SOCKET,
    domain: Domain,
  ) -> IoResult<(AcceptExFn, GetAcceptExSockaddrsFn)> {
    let (slot, query_cnt) = self.slot_for(domain);
    let accept = query_ext(&mut slot.accept_ex, sock, &WSAID_ACCEPTEX, query_cnt)?
      .ok_or_else(extension_missing)?;
    let get_addr_fn = query_ext(
      &mut slot.get_addr_fn,
      sock,
      &WSAID_GETACCEPTEXSOCKADDRS,
      query_cnt,
    )?
    .ok_or_else(extension_missing)?;
    Ok((accept, get_addr_fn))
  }

  /// `ConnectEx` entry point of `domain`.
  #[cfg(feature = "tcp")]
  pub(crate) fn connect_ex(&mut self, sock: SOCKET, domain: Domain) -> IoResult<ConnectExFn> {
    let (slot, query_cnt) = self.slot_for(domain);
    query_ext(&mut slot.connect_ex, sock, &WSAID_CONNECTEX, query_cnt)?
      .ok_or_else(extension_missing)
  }

  /// `TransmitFile` entry point of `domain`.
  #[cfg(all(feature = "fs", feature = "tcp"))]
  pub(crate) fn transmit_file(&mut self, sock: SOCKET, domain: Domain) -> IoResult<TransmitFileFn> {
    let (slot, query_cnt) = self.slot_for(domain);
    query_ext(
      &mut slot.transmit_file,
      sock,
      &WSAID_TRANSMITFILE,
      query_cnt,
    )?
    .ok_or_else(extension_missing)
  }

  /// `AcceptEx` entry point shared by the local stream accept path.
  #[cfg(feature = "uds")]
  pub(crate) fn accept_ex_unix(&mut self, sock: SOCKET) -> IoResult<AcceptExFn> {
    let (slot, query_cnt) = self.unix_slot();
    query_ext(&mut slot.accept_ex, sock, &WSAID_ACCEPTEX, query_cnt)?.ok_or_else(extension_missing)
  }

  /// `ConnectEx` entry point shared by the local stream connect path.
  #[cfg(feature = "uds")]
  pub(crate) fn connect_ex_unix(&mut self, sock: SOCKET) -> IoResult<ConnectExFn> {
    let (slot, query_cnt) = self.unix_slot();
    query_ext(&mut slot.connect_ex, sock, &WSAID_CONNECTEX, query_cnt)?
      .ok_or_else(extension_missing)
  }

  /// `WSARecvMsg` entry point of `domain`.
  #[cfg(feature = "udp")]
  pub(crate) fn wsa_recv_msg(&mut self, sock: SOCKET, domain: Domain) -> IoResult<WsaRecvMsgFn> {
    let (slot, query_cnt) = self.slot_for(domain);
    query_ext(&mut slot.wsa_recv_msg, sock, &WSAID_WSARECVMSG, query_cnt)?
      .ok_or_else(extension_missing)
  }

  /// `WSASendMsg` entry point of `domain`.
  #[cfg(feature = "udp")]
  pub(crate) fn wsa_send_msg(&mut self, sock: SOCKET, domain: Domain) -> IoResult<WsaSendMsgFn> {
    let (slot, query_cnt) = self.slot_for(domain);
    query_ext(&mut slot.wsa_send_msg, sock, &WSAID_WSASENDMSG, query_cnt)?
      .ok_or_else(extension_missing)
  }
}

/// Resolves one extension entry point, performing the ioctl at most once.
///
/// `entry` holds the cached outcome of the lookup; a missing entry runs the
/// ioctl and increments `query_cnt`, a present one returns the remembered
/// result without touching the kernel. The raw nullable pointer comes back
/// unchanged so the caller decides what a null entry means.
#[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
fn query_ext<T: Copy>(
  entry: &mut Option<Result<T, i32>>,
  sock: SOCKET,
  guid: &GUID,
  query_cnt: &mut u64,
) -> IoResult<T> {
  if let Some(cached) = *entry {
    return cached.map_err(|code| IoError::from(io::Error::from_raw_os_error(code)));
  }
  *query_cnt += 1;
  let mut fun = MaybeUninit::<T>::uninit();
  let mut got = 0u32;
  // SAFETY: `guid` names one readable `GUID`, `fun` holds one writable
  // pointer-sized slot, and `sock` is a live overlapped socket.
  let res = unsafe {
    WSAIoctl(
      sock,
      SIO_GET_EXTENSION_FUNCTION_POINTER,
      ptr::from_ref(guid).cast::<c_void>(),
      size_of::<GUID>() as u32,
      fun.as_mut_ptr().cast::<c_void>(),
      size_of::<T>() as u32,
      &raw mut got,
      ptr::null_mut(),
      None,
    )
  };
  let outcome = if res == 0 && got as usize == size_of::<T>() {
    // SAFETY: a successful ioctl wrote exactly one entry point of `T` into the
    // buffer it was given.
    Ok(unsafe { fun.assume_init() })
  } else {
    Err(wsa_last_error())
  };
  match &outcome {
    Ok(fun) => *entry = Some(Ok(*fun)),
    Err(err) => *entry = Some(Err(err.raw_os_error().unwrap_or(WSAEINVAL))),
  }
  outcome
}

/// Error reported when a provider resolves an extension to a null pointer.
#[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
fn extension_missing() -> IoError {
  IoError::from(io::Error::from_raw_os_error(WSAEINVAL))
}
