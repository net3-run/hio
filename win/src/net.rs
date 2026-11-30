#![cfg(all(target_os = "windows", feature = "net"))]

//! Windows socket handles, Winsock extension cache and managed buffers.
//!
//! Winsock is process wide, so initialization happens once behind a
//! [`OnceLock`]: `WSAStartup` runs on the first socket and the probe for
//! `XP1_IFS_HANDLES` records which address families accept a kernel handle that
//! can join a completion port. An IFS handle is what makes
//! `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` meaningful: an operation that
//! finishes inline then never enqueues a completion, and the driver can reap it
//! right away.
//!
//! The extension entry points (`AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`,
//! `TransmitFile`, `WSARecvMsg` and `WSASendMsg`) are not linkable symbols: every
//! one of them is looked up through `WSAIoctl` on a live socket. [`WsaExtCache`]
//! performs each lookup at most once per `(family, extension)` pair and
//! remembers a failed lookup, so a steady-state connection costs no ioctl at
//! all.
//!
//! Every socket is opened overlapped and non-blocking. A handle is adopted by
//! one loop through `CreateIoCompletionPort`, and a close cancels its pending
//! operations before the descriptor is released, so a completion that is still
//! in flight can never reach a freed handle.
//!
//! The protocol slices share one set of stream primitives here: the listen,
//! shutdown, receive, send and context-update steps are identical for a remote
//! stream and a local one, so they live beside the handle instead of being
//! copied into each protocol module. A datagram handle additionally receives the
//! Windows-only reset and type-of-service configuration here, so every socket the
//! driver adopts obeys the same rules whoever opened it.

#[cfg(feature = "net")]
use std::{
  cell::{Cell, RefCell},
  ffi::c_void,
  io,
  marker::PhantomData,
  mem::{MaybeUninit, align_of, size_of, zeroed},
  net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV6, TcpStream, UdpSocket},
  os::windows::io::{AsRawSocket, AsSocket, BorrowedSocket, FromRawSocket, OwnedSocket, RawSocket},
  ptr::{self, eq},
  rc::{Rc, Weak},
  sync::OnceLock,
};

#[cfg(feature = "tcp")]
use hio_buf::SizeClass;
use hio_buf::{BufPool, ManagedBuf, ManagedBufPool};
use hio_slab::SlotKey;
#[cfg(feature = "tcp")]
use hio_trait::AsKtlsFd;
#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_trait::Shutdown;
use hio_trait::{
  BufResult, Domain, IoError, IoResult, NetDriver, NetStdDriver, SockCfg, SockType,
  text::{TXT_FAMILY, TXT_FOREIGN_SOCK, TXT_OPT_RANGE, TXT_POOL_CFG},
};
#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_trait::{IoBuf, IoBufMut};
#[cfg(feature = "uds")]
use windows_sys::Win32::Networking::WinSock::AF_UNIX;
#[cfg(feature = "net")]
use windows_sys::Win32::Networking::WinSock::{
  IN_ADDR, IN_ADDR_0, IN6_ADDR, IN6_ADDR_0, SOCKADDR_IN6_0,
};
#[cfg(any(feature = "tcp", feature = "uds"))]
use windows_sys::Win32::Networking::WinSock::{
  LPFN_ACCEPTEX, LPFN_CONNECTEX, SD_BOTH, SD_RECEIVE, SD_SEND, SO_UPDATE_ACCEPT_CONTEXT,
  SO_UPDATE_CONNECT_CONTEXT, WSABUF, WSAID_ACCEPTEX, WSAID_CONNECTEX, WSARecv, WSASend, listen,
  shutdown,
};
#[cfg(feature = "tcp")]
use windows_sys::Win32::Networking::WinSock::{
  LPFN_GETACCEPTEXSOCKADDRS, WSAID_GETACCEPTEXSOCKADDRS,
};
#[cfg(all(feature = "fs", feature = "tcp"))]
use windows_sys::Win32::Networking::WinSock::{
  LPFN_TRANSMITFILE, TRANSMIT_FILE_BUFFERS, WSAID_TRANSMITFILE,
};
#[cfg(feature = "udp")]
use windows_sys::Win32::Networking::WinSock::{
  LPFN_WSARECVMSG, LPFN_WSASENDMSG, LPWSAOVERLAPPED_COMPLETION_ROUTINE, WSAID_WSARECVMSG,
  WSAID_WSASENDMSG, WSAMSG,
};
use windows_sys::{
  Win32::{
    Foundation::{
      ERROR_CONNECTION_ABORTED, ERROR_CONNECTION_COUNT_LIMIT, ERROR_CONNECTION_REFUSED,
      ERROR_GRACEFUL_DISCONNECT, ERROR_HOST_UNREACHABLE, ERROR_NETNAME_DELETED,
      ERROR_NETWORK_UNREACHABLE, ERROR_PORT_UNREACHABLE, ERROR_SEM_TIMEOUT, HANDLE,
    },
    Networking::WinSock::{
      ADDRESS_FAMILY, AF_INET, AF_INET6, FIONBIO, INVALID_SOCKET, IP_DONTFRAGMENT, IP_RECVTOS,
      IPPROTO_IP, IPPROTO_IPV6, IPPROTO_TCP, IPV6_DONTFRAG, IPV6_RECVTCLASS, IPV6_V6ONLY,
      SIO_UDP_CONNRESET, SO_PROTOCOL_INFOW, SO_RCVBUF, SO_REUSEADDR, SO_SNDBUF, SOCK_DGRAM,
      SOCK_STREAM, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6, SOCKADDR_STORAGE, SOCKET, SOL_SOCKET,
      TCP_NODELAY, WSA_FLAG_NO_HANDLE_INHERIT, WSA_FLAG_OVERLAPPED, WSADATA, WSAECONNABORTED,
      WSAECONNREFUSED, WSAECONNRESET, WSAEHOSTUNREACH, WSAENETUNREACH, WSAETIMEDOUT,
      WSAGetLastError, WSAIoctl, WSAPROTOCOL_INFOW, WSASocketW, WSAStartup, XP1_IFS_HANDLES,
      closesocket, getsockname, getsockopt, ioctlsocket, setsockopt,
    },
    Storage::FileSystem::SetFileCompletionNotificationModes,
    System::{
      IO::CancelIoEx,
      WindowsProgramming::{FILE_SKIP_COMPLETION_PORT_ON_SUCCESS, FILE_SKIP_SET_EVENT_ON_HANDLE},
    },
  },
  core::BOOL,
};
#[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
use windows_sys::{
  Win32::{
    Networking::WinSock::{SIO_GET_EXTENSION_FUNCTION_POINTER, WSAEINVAL},
    System::IO::OVERLAPPED,
  },
  core::GUID,
};

#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::raw_guard::{IoBufOwner, guard_new, guard_restore};
use crate::{
  iocp::{
    CancelTarget, DriverInner, OvState, OverlappedFuture, WinDriver, cancelled_status,
    submit_ov_state,
  },
  key::SLOT_COMPLETION_KEY,
};

/// Message returned when a closed handle is submitted again.
pub(crate) const TXT_CLOSED: &str = "socket already closed";

/// Message returned when a socket address reports a length below its variant.
const TXT_ADDR_LEN: &str = "socket address length is invalid";

/// Winsock version every socket asks for: 2.2.
const WSA_VERSION: u16 = 0x0202;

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

/// Address families a Winsock handle supports.
struct WsaState {
  /// `XP1_IFS_HANDLES` holds for an IPv4 stream socket.
  ifs_v4: bool,
  /// `XP1_IFS_HANDLES` holds for an IPv6 stream socket.
  ifs_v6: bool,
  /// `XP1_IFS_HANDLES` holds for an `AF_UNIX` stream socket.
  #[cfg(feature = "uds")]
  ifs_unix: bool,
}

/// Result of the one-time Winsock initialization.
///
/// A failure keeps its Winsock code so a later call can rebuild the same
/// `IoError` without a second `WSAStartup`.
static WSA_STATE: OnceLock<Result<WsaState, i32>> = OnceLock::new();

/// Initializes Winsock once and reports the cached probe result.
fn ensure_wsa_init() -> IoResult<&'static WsaState> {
  match WSA_STATE.get_or_init(init_wsa) {
    Ok(state) => Ok(state),
    Err(code) => Err(IoError::from(io::Error::from_raw_os_error(*code))),
  }
}

/// Starts Winsock and probes every supported address family for IFS handles.
fn init_wsa() -> Result<WsaState, i32> {
  let mut data = WSADATA::default();
  // SAFETY: `data` is one writable `WSADATA`, and `WSA_VERSION` is the 2.2
  // version word the call documents.
  let rc = unsafe { WSAStartup(WSA_VERSION, &raw mut data) };
  if rc != 0 {
    return Err(rc);
  }
  Ok(WsaState {
    ifs_v4: probe_ifs(AF_INET),
    ifs_v6: probe_ifs(AF_INET6),
    #[cfg(feature = "uds")]
    ifs_unix: probe_ifs(AF_UNIX),
  })
}

/// Provider information the kernel reports for `sock`.
fn protocol_info(sock: SOCKET) -> Option<WSAPROTOCOL_INFOW> {
  let mut info = MaybeUninit::<WSAPROTOCOL_INFOW>::uninit();
  let mut len = size_of::<WSAPROTOCOL_INFOW>() as i32;
  // SAFETY: `info` names one writable provider record of the reported capacity
  // and `sock` is a live socket.
  let res = unsafe {
    getsockopt(
      sock,
      SOL_SOCKET,
      SO_PROTOCOL_INFOW,
      info.as_mut_ptr().cast::<u8>(),
      &raw mut len,
    )
  };
  if res != 0 {
    return None;
  }
  // SAFETY: a successful `getsockopt` initialized the whole record.
  Some(unsafe { info.assume_init() })
}

/// Whether a dummy stream socket of `family` reports `XP1_IFS_HANDLES`.
///
/// The flag lives in the provider information of the socket itself, so a probe
/// socket is opened and closed rather than guessed from the Windows version.
fn probe_ifs(family: ADDRESS_FAMILY) -> bool {
  let sock = open_raw_socket(family, SOCK_STREAM, 0);
  if sock == INVALID_SOCKET {
    return false;
  }
  let info = protocol_info(sock);
  // SAFETY: `sock` was opened by this function and no other owner holds it.
  unsafe { closesocket(sock) };
  info.is_some_and(|info| (info.dwServiceFlags1 & XP1_IFS_HANDLES) != 0)
}

/// Whether a handle of `domain` may skip a completion posted on inline success.
pub(crate) fn is_ifs_supported(domain: Domain) -> bool {
  match ensure_wsa_init() {
    Ok(state) => match domain {
      Domain::V4 => state.ifs_v4,
      Domain::V6 => state.ifs_v6,
    },
    Err(_) => false,
  }
}

/// Whether an `AF_UNIX` handle may skip a completion posted on inline success.
#[cfg(feature = "uds")]
pub(crate) fn is_ifs_unix() -> bool {
  ensure_wsa_init().is_ok_and(|state| state.ifs_unix)
}

/// Opens one overlapped, non-inheritable socket.
///
/// The returned value is a raw socket on purpose: the caller decides whether it
/// becomes an [`UnboundSock`] or a probe that is closed right away.
pub(crate) fn open_raw_socket(family: ADDRESS_FAMILY, kind: i32, protocol: i32) -> SOCKET {
  // SAFETY: every argument is a plain value; a successful call returns a fresh
  // socket that no other owner holds, and the flags keep it overlapped and out
  // of any child process.
  unsafe {
    WSASocketW(
      i32::from(family),
      kind,
      protocol,
      ptr::null(),
      0,
      WSA_FLAG_OVERLAPPED | WSA_FLAG_NO_HANDLE_INHERIT,
    )
  }
}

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

/// Address family a socket handle was opened with.
#[derive(Clone, Copy)]
pub(crate) enum SockFamily {
  /// IPv4 or IPv6.
  Inet(Domain),
  /// Local stream socket with an `AF_UNIX` address.
  #[cfg(feature = "uds")]
  Unix,
}

impl SockFamily {
  /// Family this handle reports to the portable layers.
  ///
  /// A local stream socket reports [`Domain::V4`] because the contract has no
  /// local variant; the true family only matters while the handle is adopted,
  /// which happens before a [`WinSock`] exists.
  #[inline]
  fn domain(self) -> Domain {
    match self {
      Self::Inet(domain) => domain,
      #[cfg(feature = "uds")]
      Self::Unix => Domain::V4,
    }
  }
}

/// Whether the kernel may skip a completion for an inline success on `family`.
fn ifs_supported(family: SockFamily) -> bool {
  match family {
    SockFamily::Inet(domain) => is_ifs_supported(domain),
    #[cfg(feature = "uds")]
    SockFamily::Unix => is_ifs_unix(),
  }
}

/// Configured socket that no loop owns yet.
///
/// The handle carries linear ownership and is `Send`, so it moves by value to
/// the core that adopts it, including across a thread boundary after an unbound
/// accept. Dropping it only closes the descriptor.
pub struct UnboundSock {
  /// Descriptor opened and configured by [`NetDriver::sock_open`].
  sock: OwnedSocket,
  /// Family the descriptor was opened with.
  family: SockFamily,
  /// Transport kind the descriptor was opened with.
  sock_type: SockType,
}

impl UnboundSock {
  /// Wraps a descriptor an accept opened, before any loop owns it.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn from_raw(sock: OwnedSocket, domain: Domain, sock_type: SockType) -> Self {
    Self {
      sock,
      family: SockFamily::Inet(domain),
      sock_type,
    }
  }

  /// Wraps a local stream descriptor an accept or a connect opened.
  #[cfg(feature = "uds")]
  #[inline]
  pub(crate) fn unbound_unix(sock: OwnedSocket) -> Self {
    Self {
      sock,
      family: SockFamily::Unix,
      sock_type: SockType::Stream,
    }
  }

  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    self.family.domain()
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    self.sock_type
  }
}

impl AsRawSocket for UnboundSock {
  #[inline]
  fn as_raw_socket(&self) -> RawSocket {
    self.sock.as_raw_socket()
  }
}

impl AsSocket for UnboundSock {
  #[inline]
  fn as_socket(&self) -> BorrowedSocket<'_> {
    self.sock.as_socket()
  }
}

/// Socket handle adopted by one loop.
///
/// The value is `!Send` because it holds a weak reference to the loop state
/// that owns its completion port; it lives and dies on that loop's thread. A
/// handle whose every operation can complete inline still belongs to the port,
/// so [`WinSock::skip_iocp_on_success`] only decides whether an inline success
/// also enqueues a completion record.
pub struct WinSock {
  /// Descriptor the loop owns, taken away during a close.
  sock: Option<OwnedSocket>,
  /// Family the socket was opened with.
  family: SockFamily,
  /// Transport kind the socket was opened with.
  sock_type: SockType,
  /// Whether an inline success skips the completion record.
  skip_iocp: bool,
  /// Whether the socket has a bound local address.
  bound: Cell<bool>,
  /// Loop that owns this handle.
  owner: Weak<RefCell<DriverInner>>,
  /// Marks the value as neither `Send` nor `Sync`.
  _not_send: PhantomData<*mut ()>,
}

impl WinSock {
  /// Raw socket, or `INVALID_SOCKET` once a close took ownership.
  #[inline]
  pub fn raw_socket(&self) -> SOCKET {
    self
      .sock
      .as_ref()
      .map_or(INVALID_SOCKET, |sock| sock.as_raw_socket() as SOCKET)
  }

  /// Handle of the socket, or null once a close took ownership.
  ///
  /// Winsock uses the socket value itself as the kernel handle for overlapped
  /// operations and cancellation.
  #[inline]
  pub fn raw_handle(&self) -> HANDLE {
    let raw = self.raw_socket();
    if raw == INVALID_SOCKET {
      ptr::null_mut()
    } else {
      raw as HANDLE
    }
  }

  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    self.family.domain()
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    self.sock_type
  }

  /// Whether an inline success skips the completion record.
  #[inline]
  pub fn skip_iocp_on_success(&self) -> bool {
    self.skip_iocp
  }

  /// Whether the socket has a bound local address.
  #[inline]
  pub fn is_bound(&self) -> bool {
    self.bound.get()
  }

  /// Records that the socket now has a bound local address.
  #[inline]
  pub(crate) fn mark_bound(&self) {
    self.bound.set(true);
  }

  /// Whether this handle was adopted by `inner`.
  #[inline]
  pub(crate) fn belongs_to(&self, inner: &Rc<RefCell<DriverInner>>) -> bool {
    eq(self.owner.as_ptr(), Rc::as_ptr(inner))
  }
}

impl AsRawSocket for WinSock {
  #[inline]
  fn as_raw_socket(&self) -> RawSocket {
    self
      .sock
      .as_ref()
      .map_or(INVALID_SOCKET as RawSocket, AsRawSocket::as_raw_socket)
  }
}

#[cfg(feature = "tcp")]
impl AsKtlsFd for WinSock {}

impl Drop for WinSock {
  fn drop(&mut self) {
    let Some(sock) = self.sock.take() else {
      return;
    };
    let handle = sock.as_raw_socket() as HANDLE;
    // SAFETY: `handle` is the live socket this value owns, and cancelling with
    // a null overlapped pointer asks the kernel to cancel every operation of
    // the handle. The socket stays open until the owned descriptor drops below,
    // so the cancellations have a live target.
    unsafe { CancelIoEx(handle, ptr::null()) };
  }
}

/// Handle to one managed buffer pool owned by a loop.
pub type WinBufPool = ManagedBufPool;

/// Buffer borrowed from a [`WinBufPool`] and returned on drop.
pub type WinManagedBuf = ManagedBuf;

const _: () = assert!(size_of::<SOCKADDR_STORAGE>() >= size_of::<SOCKADDR_IN>());
const _: () = assert!(size_of::<SOCKADDR_STORAGE>() >= size_of::<SOCKADDR_IN6>());
const _: () = assert!(align_of::<SOCKADDR_STORAGE>() >= align_of::<SOCKADDR_IN>());
const _: () = assert!(align_of::<SOCKADDR_STORAGE>() >= align_of::<SOCKADDR_IN6>());

/// Socket address storage shared by bind, connect and the name lookups.
///
/// Windows keeps the encoded length beside the storage instead of inside it, so
/// the same buffer serves a four-byte and a sixteen-byte address without a
/// length prefix.
pub(crate) struct SockAddrBuf {
  /// Bytes the kernel reads or fills.
  storage: SOCKADDR_STORAGE,
  /// Length of the address inside [`SockAddrBuf::storage`].
  len: i32,
}

impl SockAddrBuf {
  /// Empty buffer sized for the kernel to fill one address.
  #[inline]
  pub(crate) fn empty() -> Self {
    Self {
      // SAFETY: `SOCKADDR_STORAGE` is a plain C byte buffer that is valid when
      // zeroed, and the kernel overwrites it before it is read back.
      storage: unsafe { zeroed() },
      len: size_of::<SOCKADDR_STORAGE>() as i32,
    }
  }

  /// Writable view of the address for the kernel.
  #[inline]
  pub(crate) fn as_mut_ptr(&mut self) -> *mut SOCKADDR {
    (&raw mut self.storage).cast::<SOCKADDR>()
  }

  /// Writable view of the address length for the kernel.
  #[inline]
  pub(crate) fn len_mut(&mut self) -> *mut i32 {
    &raw mut self.len
  }

  /// Buffer holding the Windows encoding of `addr`.
  pub(crate) fn from_addr(addr: SocketAddr) -> Self {
    // SAFETY: `SOCKADDR_STORAGE` is a plain C byte buffer that is valid when
    // zeroed; the variant below writes the whole address on top of it.
    let mut storage: SOCKADDR_STORAGE = unsafe { zeroed() };
    let len = match addr {
      SocketAddr::V4(v4) => {
        // SAFETY: an all-zero `SOCKADDR_IN` is a valid value, and every field
        // the kernel reads is assigned below.
        let mut sin: SOCKADDR_IN = unsafe { zeroed() };
        sin.sin_family = AF_INET;
        sin.sin_port = v4.port().to_be();
        sin.sin_addr = IN_ADDR {
          S_un: IN_ADDR_0 {
            S_addr: u32::from(*v4.ip()).to_be(),
          },
        };
        // SAFETY: the size and alignment bounds asserted above make `storage` a
        // valid destination for one `SOCKADDR_IN`.
        unsafe { (&raw mut storage).cast::<SOCKADDR_IN>().write(sin) };
        size_of::<SOCKADDR_IN>()
      }
      SocketAddr::V6(v6) => {
        // SAFETY: an all-zero `SOCKADDR_IN6` is a valid value, and every field
        // the kernel reads is assigned below.
        let mut sin6: SOCKADDR_IN6 = unsafe { zeroed() };
        sin6.sin6_family = AF_INET6;
        sin6.sin6_port = v6.port().to_be();
        sin6.sin6_flowinfo = v6.flowinfo();
        sin6.sin6_addr = IN6_ADDR {
          u: IN6_ADDR_0 {
            Byte: v6.ip().octets(),
          },
        };
        sin6.Anonymous = SOCKADDR_IN6_0 {
          sin6_scope_id: v6.scope_id(),
        };
        // SAFETY: the size and alignment bounds asserted above make `storage` a
        // valid destination for one `SOCKADDR_IN6`.
        unsafe { (&raw mut storage).cast::<SOCKADDR_IN6>().write(sin6) };
        size_of::<SOCKADDR_IN6>()
      }
    };
    Self {
      storage,
      len: len as i32,
    }
  }

  /// Read-only view of the address for the kernel or for a decode.
  #[inline]
  pub(crate) fn as_ptr(&self) -> *const SOCKADDR {
    (&raw const self.storage).cast::<SOCKADDR>()
  }

  /// Length the kernel must read for a bind or a connect.
  #[inline]
  pub(crate) fn len(&self) -> i32 {
    self.len
  }

  /// Decodes the address the kernel wrote into [`Self::storage`].
  ///
  /// The buffer is already aligned and at least `len` bytes long, so decoding
  /// delegates to [`Self::decode_raw`] without an intermediate copy.
  #[inline]
  pub(crate) fn to_addr(&self) -> IoResult<SocketAddr> {
    Self::decode_raw(self.as_ptr(), self.len())
  }

  /// Decodes one address a kernel function wrote into an output buffer.
  ///
  /// `AcceptEx` reports addresses as pointers into the buffer the caller handed
  /// it, aligned only to the buffer's own start, so the copy must be unaligned.
  pub(crate) fn decode_raw(ptr: *const SOCKADDR, len: i32) -> IoResult<SocketAddr> {
    if ptr.is_null() || len < size_of::<ADDRESS_FAMILY>() as i32 {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidData,
        TXT_ADDR_LEN,
      )));
    }
    let base = ptr.cast::<u8>();
    // SAFETY: `len` proves at least one family word is readable, and
    // `read_unaligned` accepts the byte alignment the buffer happened to have.
    let family = unsafe { base.cast::<ADDRESS_FAMILY>().read_unaligned() };
    match family {
      AF_INET => {
        if len < size_of::<SOCKADDR_IN>() as i32 {
          return Err(IoError::from(io::Error::new(
            io::ErrorKind::InvalidData,
            TXT_ADDR_LEN,
          )));
        }
        // SAFETY: the length covers a whole `SOCKADDR_IN`, which
        // `read_unaligned` copies out of an arbitrarily aligned buffer.
        let sin = unsafe { base.cast::<SOCKADDR_IN>().read_unaligned() };
        // SAFETY: the family word selects the `S_addr` member of the union.
        let raw = unsafe { sin.sin_addr.S_un.S_addr };
        let ip = Ipv4Addr::from(u32::from_be(raw));
        Ok(SocketAddr::new(ip.into(), u16::from_be(sin.sin_port)))
      }
      AF_INET6 => {
        if len < size_of::<SOCKADDR_IN6>() as i32 {
          return Err(IoError::from(io::Error::new(
            io::ErrorKind::InvalidData,
            TXT_ADDR_LEN,
          )));
        }
        // SAFETY: the length covers a whole `SOCKADDR_IN6`, which
        // `read_unaligned` copies out of an arbitrarily aligned buffer.
        let sin6 = unsafe { base.cast::<SOCKADDR_IN6>().read_unaligned() };
        // SAFETY: the family word selects the byte view of the address union.
        let octet = unsafe { sin6.sin6_addr.u.Byte };
        // SAFETY: the family word selects the scope-id member of the union.
        let scope_id = unsafe { sin6.Anonymous.sin6_scope_id };
        Ok(SocketAddr::V6(SocketAddrV6::new(
          Ipv6Addr::from(octet),
          u16::from_be(sin6.sin6_port),
          sin6.sin6_flowinfo,
          scope_id,
        )))
      }
      _ => Err(IoError::from(io::Error::new(
        io::ErrorKind::Unsupported,
        TXT_FAMILY,
      ))),
    }
  }

  /// Wildcard address of `domain` with port zero.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn unspecified(domain: Domain) -> SocketAddr {
    match domain {
      Domain::V4 => SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)),
      Domain::V6 => SocketAddr::from((Ipv6Addr::UNSPECIFIED, 0)),
    }
  }
}

/// Applies one integer socket option.
pub(crate) fn set_sock_opt_int(sock: SOCKET, level: i32, opt: i32, val: i32) -> IoResult<()> {
  // SAFETY: `val` is a live `i32`, and the kernel reads exactly one `i32` for
  // these integer options; the option length states that size.
  let res = unsafe {
    setsockopt(
      sock,
      level,
      opt,
      (&raw const val).cast::<u8>(),
      size_of::<i32>() as i32,
    )
  };
  if res != 0 {
    Err(wsa_last_error())
  } else {
    Ok(())
  }
}

/// Converts one optional buffer size to the kernel's integer type.
fn opt_int(size: Option<usize>) -> IoResult<Option<i32>> {
  size
    .map(|size| {
      i32::try_from(size)
        .map_err(|_| IoError::from(io::Error::new(io::ErrorKind::InvalidInput, TXT_OPT_RANGE)))
    })
    .transpose()
}

/// Makes a fresh winsock socket non-blocking.
pub(crate) fn set_nonblocking(sock: SOCKET) -> IoResult<()> {
  let mut mode: u32 = 1;
  // SAFETY: `mode` is one writable `u32` and `sock` is a live socket; `FIONBIO`
  // only reads that word.
  let res = unsafe { ioctlsocket(sock, FIONBIO, &raw mut mode) };
  if res != 0 {
    Err(wsa_last_error())
  } else {
    Ok(())
  }
}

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

/// Applies every option of `cfg` to a freshly opened socket.
///
/// Windows has no `SO_REUSEPORT` counterpart, so a request for either address
/// or port reuse maps onto `SO_REUSEADDR`, whose Windows meaning also permits a
/// second bind to an address in the timeout state.
fn apply_sock_cfg(
  sock: SOCKET,
  domain: Domain,
  ty: SockType,
  cfg: &SockCfg,
  soft: bool,
) -> IoResult<()> {
  // A soft call tunes an already-bound standard socket: one provider that
  // rejects a hint must not skip the remaining options.
  let set = |level: i32, opt: i32, val: i32| -> IoResult<()> {
    match set_sock_opt_int(sock, level, opt, val) {
      Ok(()) => Ok(()),
      Err(_) if soft => Ok(()),
      Err(err) => Err(err),
    }
  };
  let size_val = |val: Option<usize>| -> IoResult<Option<i32>> {
    match opt_int(val) {
      Ok(parsed) => Ok(parsed),
      Err(_) if soft => Ok(None),
      Err(err) => Err(err),
    }
  };
  if cfg.reuse_addr || cfg.reuse_port {
    set(SOL_SOCKET, SO_REUSEADDR, 1)?;
  }
  if cfg.nodelay && ty == SockType::Stream {
    set(IPPROTO_TCP, TCP_NODELAY, 1)?;
  }
  if let Some(size) = size_val(cfg.snd_buf)? {
    set(SOL_SOCKET, SO_SNDBUF, size)?;
  }
  if let Some(size) = size_val(cfg.rcv_buf)? {
    set(SOL_SOCKET, SO_RCVBUF, size)?;
  }
  if domain == Domain::V6
    && let Some(only) = cfg.v6_only
  {
    set(IPPROTO_IPV6, IPV6_V6ONLY, i32::from(only))?;
  }
  // Path-MTU discovery is a best-effort hint: a provider that rejects the
  // option keeps plain fragmentation and the socket stays usable. A v6 socket
  // stays dual-stack unless `v6_only` is explicitly requested, so it also needs
  // the v4 option for the datagrams it sends over IPv4.
  if cfg.dont_frag && ty == SockType::Dgram {
    match domain {
      Domain::V4 => {
        let _ = set_sock_opt_int(sock, IPPROTO_IP, IP_DONTFRAGMENT, 1);
      }
      Domain::V6 => {
        if cfg.v6_only != Some(true) {
          let _ = set_sock_opt_int(sock, IPPROTO_IP, IP_DONTFRAGMENT, 1);
        }
        let _ = set_sock_opt_int(sock, IPPROTO_IPV6, IPV6_DONTFRAG, 1);
      }
    }
  }
  Ok(())
}

/// Applies the datagram options Windows needs before the first receive.
///
/// `SIO_UDP_CONNRESET = FALSE` keeps an ICMP port-unreachable from surfacing as
/// a `WSAECONNRESET` on the next receive, which would otherwise abort a socket
/// that is still healthy. `IP_RECVTOS` and `IPV6_RECVTCLASS` make the kernel
/// attach the type-of-service or traffic-class byte to a message, so the ECN
/// bits can be read from the control buffer. Every setting is best effort: a
/// provider that rejects one keeps the socket usable with its default
/// behaviour.
fn configure_dgram_sock(sock: SOCKET, domain: Domain) {
  let disable: BOOL = 0;
  let mut got = 0u32;
  // SAFETY: `disable` is one readable `BOOL` of the stated length, no output
  // buffer is requested, and `sock` is a live datagram socket.
  let _ = unsafe {
    WSAIoctl(
      sock,
      SIO_UDP_CONNRESET,
      (&raw const disable).cast::<c_void>(),
      size_of::<BOOL>() as u32,
      ptr::null_mut(),
      0,
      &raw mut got,
      ptr::null_mut(),
      None,
    )
  };
  // The IPv4-level option still matters on a dual-stack IPv6 socket, whose
  // v4-mapped peers report their traffic class through `IPPROTO_IP`.
  let _ = set_sock_opt_int(sock, IPPROTO_IP, IP_RECVTOS, 1);
  if domain == Domain::V6 {
    // `IPV6_RECVTCLASS` and `IP_RECVTOS` share the option number, so one call
    // at the IPv6 level is the whole request.
    let _ = set_sock_opt_int(sock, IPPROTO_IPV6, IPV6_RECVTCLASS, 1);
  }
}

/// Address family of a winsock socket handle.
fn sock_domain(sock: SOCKET) -> IoResult<Domain> {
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

/// Kernel value of one address family.
#[inline]
pub(crate) fn family_of(domain: Domain) -> ADDRESS_FAMILY {
  match domain {
    Domain::V4 => AF_INET,
    Domain::V6 => AF_INET6,
  }
}

/// Kernel value of one transport kind.
#[inline]
fn kind_of(ty: SockType) -> i32 {
  match ty {
    SockType::Stream => SOCK_STREAM,
    SockType::Dgram => SOCK_DGRAM,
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

/// Smallest pool class that holds a receive hinted at `hint` bytes.
///
/// `FIONREAD` reports the exact readable byte count of the socket, so a managed
/// receive borrows the smallest block that covers it instead of a fixed
/// per-connection buffer.
#[cfg(feature = "tcp")]
pub(crate) const fn class_for_hint(hint: u32) -> SizeClass {
  if hint <= SizeClass::K1.block_size() as u32 {
    SizeClass::K1
  } else if hint <= SizeClass::K2.block_size() as u32 {
    SizeClass::K2
  } else if hint <= SizeClass::K4.block_size() as u32 {
    SizeClass::K4
  } else if hint <= SizeClass::K16.block_size() as u32 {
    SizeClass::K16
  } else {
    SizeClass::K64
  }
}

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
#[cfg(any(feature = "tcp", feature = "uds"))]
#[inline]
pub(crate) fn recv_flag_ptr(ov: *mut OVERLAPPED) -> *mut u32 {
  // SAFETY: `ov` addresses the live inline overlay of a slot allocated for this
  // receive, and the completion-port association makes `hEvent` unused.
  unsafe { (&raw mut (*ov).hEvent).cast::<u32>() }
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

impl WinDriver {
  /// Adopts a socket taken from a standard library value into this driver.
  fn adopt_std(&self, sock: OwnedSocket, sock_type: SockType) -> IoResult<WinSock> {
    let domain = sock_domain(sock.as_raw_socket() as SOCKET)?;
    let adopted = self.sock_adopt(UnboundSock {
      sock,
      family: SockFamily::Inet(domain),
      sock_type,
    })?;
    // A standard socket that reached this point was already bound or
    // connected, so the connect path must not bind a wildcard address again.
    adopted.mark_bound();
    Ok(adopted)
  }

  /// Adopts a local stream socket that is already bound or connected.
  #[cfg(feature = "uds")]
  pub(crate) fn adopt_unix_sock(&self, sock: OwnedSocket) -> IoResult<WinSock> {
    self.sock_adopt(UnboundSock::unbound_unix(sock))
  }
}

impl NetDriver for WinDriver {
  type UnboundSock = UnboundSock;
  type Sock = WinSock;
  type BufPool = WinBufPool;
  type ManagedBuf = WinManagedBuf;

  fn sock_open(&self, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<UnboundSock> {
    ensure_wsa_init()?;
    // Reject an out-of-range buffer option before the kernel allocates a
    // descriptor, so the failure costs nothing to undo.
    let _ = opt_int(cfg.snd_buf)?;
    let _ = opt_int(cfg.rcv_buf)?;
    let raw = open_raw_socket(family_of(domain), kind_of(ty), 0);
    if raw == INVALID_SOCKET {
      return Err(wsa_last_error());
    }
    // SAFETY: `raw` is fresh and this value is its only owner; a rejected
    // option or a failed mode switch closes it through `sock` on return.
    let sock = unsafe { OwnedSocket::from_raw_socket(raw as RawSocket) };
    set_nonblocking(raw)?;
    apply_sock_cfg(raw, domain, ty, cfg, false)?;
    Ok(UnboundSock {
      sock,
      family: SockFamily::Inet(domain),
      sock_type: ty,
    })
  }

  fn sock_adopt(&self, unbound: UnboundSock) -> IoResult<WinSock> {
    ensure_wsa_init()?;
    let UnboundSock {
      sock,
      family,
      sock_type,
    } = unbound;
    let raw = sock.as_raw_socket() as SOCKET;
    let handle = raw as HANDLE;
    set_nonblocking(raw)?;
    self.associate_handle(handle, SLOT_COMPLETION_KEY)?;
    // A datagram socket obeys the Windows reset and type-of-service rules before
    // its first receive, whether it was opened here or taken from a standard
    // library value.
    if sock_type == SockType::Dgram
      && let SockFamily::Inet(domain) = family
    {
      configure_dgram_sock(raw, domain);
    }
    // Only an IFS handle honours the skip flags; a provider without them keeps
    // posting a completion even for an inline success, which the driver then
    // harvests through its slot as usual.
    let skip_iocp = ifs_supported(family) && {
      let flag = (FILE_SKIP_COMPLETION_PORT_ON_SUCCESS | FILE_SKIP_SET_EVENT_ON_HANDLE) as u8;
      // SAFETY: `handle` is a live socket handle now bound to this loop, and the
      // call only updates the completion notification mode of that handle.
      unsafe { SetFileCompletionNotificationModes(handle, flag) != 0 }
    };
    Ok(WinSock {
      sock: Some(sock),
      family,
      sock_type,
      skip_iocp,
      bound: Cell::new(false),
      owner: Rc::downgrade(self.inner()),
      _not_send: PhantomData,
    })
  }

  fn buf_pool_new(&self, buf_cap: u16, buf_len: u32) -> IoResult<WinBufPool> {
    if buf_cap == 0 || buf_len == 0 {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_POOL_CFG,
      )));
    }
    let pool = BufPool::new();
    // The hook points at the pool's shared state, which the managed pool keeps
    // alive, so the driver needs no second `Rc<BufPool>` handle for the `Weak`.
    let hook = pool.reclaim_weak();
    self.register_reclaim(hook);
    Ok(WinBufPool::new(pool, buf_cap, buf_len))
  }

  #[inline]
  fn buf_acquire(&self, pool: &WinBufPool) -> IoResult<WinManagedBuf> {
    pool.acquire()
  }

  fn sock_close<'a>(&'a self, mut sock: WinSock) -> impl Future<Output = IoResult<()>> + use<'a> {
    let result = if sock.belongs_to(self.inner()) {
      match sock.sock.take() {
        Some(owned) => {
          let handle = owned.as_raw_socket() as HANDLE;
          // Every pending operation of this handle is cancelled before the
          // descriptor closes, so no completion can reach a reused socket
          // value; the cancelled slots drain through the orphan table.
          // SAFETY: `handle` is live until `owned` drops below, and a null
          // overlapped pointer cancels every operation of the handle.
          unsafe { CancelIoEx(handle, ptr::null()) };
          drop(owned);
          Ok(())
        }
        // A second close after the descriptor was taken is a no-op.
        None => Ok(()),
      }
    } else {
      Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_FOREIGN_SOCK,
      )))
    };
    async move { result }
  }
}

impl NetStdDriver for WinDriver {
  fn sock_from_std_tcp(&self, sock: TcpStream) -> IoResult<WinSock> {
    ensure_wsa_init()?;
    self.adopt_std(sock.into(), SockType::Stream)
  }

  fn sock_from_std_udp(&self, sock: UdpSocket) -> IoResult<WinSock> {
    ensure_wsa_init()?;
    self.adopt_std(sock.into(), SockType::Dgram)
  }

  fn sock_from_std_udp_with_cfg(&self, sock: UdpSocket, cfg: &SockCfg) -> IoResult<WinSock> {
    ensure_wsa_init()?;
    let raw = sock.as_raw_socket() as SOCKET;
    let domain = sock_domain(raw)?;
    // The socket is already bound, so tuning is best effort: a provider that
    // rejects a hint must not cost the caller the remaining options or the
    // otherwise usable socket.
    apply_sock_cfg(raw, domain, SockType::Dgram, cfg, true)?;
    self.adopt_std(sock.into(), SockType::Dgram)
  }
}

#[cfg(all(test, any(feature = "tcp", feature = "udp", feature = "uds")))]
#[path = "../tests/unit/net.rs"]
mod test;
