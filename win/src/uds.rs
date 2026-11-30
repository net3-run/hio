#![cfg(all(target_os = "windows", feature = "uds"))]

//! Windows 10+ local stream sockets over `AF_UNIX` and a completion port.
//!
//! A filesystem path is encoded once into a [`UnixAddr`] and reused by bind,
//! connect and the stale-entry probe. Windows keeps the address length beside
//! [`SOCKADDR_UN`] and reports `sun_path` as a plain byte field, so the encoder
//! writes the family word and a NUL-terminated UTF-8 path and reports the exact
//! byte count. There is no abstract namespace, so a leading NUL is rejected
//! instead of being read as a name.
//!
//! `ConnectEx` refuses an `AF_UNIX` socket that was never bound, so every
//! client first binds the three-byte empty address of [`empty_unix_addr`].
//! `AcceptEx` reports both addresses inside the buffer the caller hands it, so
//! an accept reserves one storage record plus the documented headroom per side.
//!
//! A socket file outlives its listener on Windows and a second bind of the same
//! path reports `WSAEADDRINUSE`. [`reclaim_stale`] removes such a file only when
//! it is still a reparse point that refuses a probe connection: a live listener,
//! a regular file and a directory always keep their path.
//!
//! Cancellation follows the shared overlapped contract: an accept keeps its
//! address buffer and the fresh socket in the future payload, and a connect
//! keeps its encoded address there, so a dropped future leaves both alive until
//! the completion that follows `CancelIoEx` releases them.

use std::{
  cell::RefCell,
  ffi::c_void,
  fs,
  future::Future,
  io,
  mem::{offset_of, size_of},
  os::windows::{
    fs::MetadataExt,
    io::{AsRawSocket, FromRawSocket, OwnedSocket, RawSocket},
  },
  path::Path,
  ptr,
  rc::Rc,
};

use hio_trait::{BufResult, IoBuf, IoBufMut, IoError, IoResult, PathView, Shutdown, UdsDriver};
use windows_sys::Win32::{
  Networking::WinSock::{
    AF_UNIX, INVALID_SOCKET, SOCK_STREAM, SOCKADDR, SOCKADDR_STORAGE, SOCKADDR_UN, SOCKET,
    WSAEADDRINUSE, WSAECONNREFUSED, bind, connect,
  },
  Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
};

use crate::{
  iocp::WinDriver,
  net::{
    KIND_ACCEPT, KIND_CONNECT, UnboundSock, WinSock, await_sock_ov, is_ifs_unix, open_raw_socket,
    set_nonblocking, sock_target, stream_listen, stream_recv, stream_send, stream_shutdown,
    submit_sock_state, update_accept_context, update_connect_context, wsa_last_error,
  },
  op_pool::OpPool,
};

/// Message returned for a path that is not valid UTF-8.
const TXT_PATH_UTF8: &str = "unix socket path is not valid UTF-8";
/// Message returned for a path with no bytes at all.
const TXT_PATH_EMPTY: &str = "unix socket path is empty";
/// Message returned for an abstract name, which Windows does not implement.
const TXT_PATH_ABSTRACT: &str = "abstract unix socket path is not supported on Windows";
/// Message returned for a filesystem path carrying an interior NUL.
const TXT_PATH_NUL: &str = "unix socket path contains an interior NUL";
/// Message returned for a path that does not fit the kernel field.
const TXT_PATH_LONG: &str = "unix socket path is too long";

/// Byte offset of `sun_path` inside `SOCKADDR_UN`.
const SUN_PATH_OFF: usize = offset_of!(SOCKADDR_UN, sun_path);

/// Bytes available to one encoded path, terminator included.
const SUN_PATH_LEN: usize = size_of::<SOCKADDR_UN>() - SUN_PATH_OFF;

/// Bytes `AcceptEx` reserves for one reported address.
///
/// Windows requires at least `sizeof(sockaddr) + 16` per side; sizing each slot
/// to the whole storage record keeps a margin for a larger address variant.
const ACCEPT_SLOT_LEN: u32 = (size_of::<SOCKADDR_STORAGE>() + 16) as u32;

/// Bytes `AcceptEx` writes its two addresses into.
const ACCEPT_BUF_SIZE: usize = 2 * ACCEPT_SLOT_LEN as usize;

/// Address storage `AcceptEx` fills for one local stream accept.
type LocalAcceptBuf = [u8; ACCEPT_BUF_SIZE];

thread_local! {
  /// Reusable address storage for a pending local stream accept.
  static ACCEPT_POOL: Rc<RefCell<OpPool<LocalAcceptBuf>>> = Rc::new(RefCell::new(OpPool::new()));
  /// Reusable destination address for a pending local stream connect.
  static CONNECT_ADDR_POOL: Rc<RefCell<OpPool<SOCKADDR_UN>>> =
    Rc::new(RefCell::new(OpPool::new()));
}

/// Builds one invalid-input error.
#[inline]
fn invalid(msg: &'static str) -> IoError {
  IoError::from(io::Error::new(io::ErrorKind::InvalidInput, msg))
}

/// One encoded local address.
struct UnixAddr {
  /// Kernel structure, zero-padded past the encoded path.
  addr: SOCKADDR_UN,
  /// Bytes of [`UnixAddr::addr`] the kernel reads.
  len: i32,
}

impl UnixAddr {
  /// Encodes one filesystem path.
  ///
  /// A name is written as a NUL-terminated UTF-8 string: Windows reads its
  /// length from the caller, and a name that cannot fit the kernel field is an
  /// error instead of a silently truncated address.
  fn from_path(path: &Path) -> IoResult<Self> {
    let byte_li = path
      .to_str()
      .ok_or_else(|| invalid(TXT_PATH_UTF8))?
      .as_bytes();
    if byte_li.is_empty() {
      return Err(invalid(TXT_PATH_EMPTY));
    }
    if byte_li[0] == 0 {
      return Err(invalid(TXT_PATH_ABSTRACT));
    }
    if byte_li.contains(&0) {
      return Err(invalid(TXT_PATH_NUL));
    }
    // The terminator needs one spare byte, so a path filling the field cannot
    // be encoded.
    if byte_li.len() >= SUN_PATH_LEN {
      return Err(invalid(TXT_PATH_LONG));
    }
    let mut addr = SOCKADDR_UN {
      sun_family: AF_UNIX,
      sun_path: [0; SUN_PATH_LEN],
    };
    // SAFETY: `byte_li.len()` is below `SUN_PATH_LEN`, so the copy stays inside
    // `sun_path`, and the zeroed tail supplies the trailing NUL Windows expects.
    unsafe {
      ptr::copy_nonoverlapping(
        byte_li.as_ptr(),
        (&raw mut addr.sun_path).cast::<u8>(),
        byte_li.len(),
      );
    }
    // The length covers the family word, the path and its terminator; the field
    // is far below `i32::MAX`, so the narrowing cast is exact.
    let len = (SUN_PATH_OFF + byte_li.len() + 1) as i32;
    Ok(Self { addr, len })
  }

  /// Read-only view of the address for the kernel.
  #[inline]
  fn as_ptr(&self) -> *const SOCKADDR {
    ptr::from_ref(&self.addr).cast::<SOCKADDR>()
  }
}

/// Address that binds a local client before `ConnectEx`.
///
/// Windows refuses `ConnectEx` on an `AF_UNIX` socket that was never bound, so
/// every client starts from this empty three-byte address.
fn empty_unix_addr() -> (SOCKADDR_UN, i32) {
  (
    SOCKADDR_UN {
      sun_family: AF_UNIX,
      sun_path: [0; SUN_PATH_LEN],
    },
    (SUN_PATH_OFF + 1) as i32,
  )
}

/// Initializes Winsock before the first local descriptor is opened.
///
/// The driver starts Winsock from the shared IFS probe, and a local socket
/// bypasses the open path of `NetDriver::sock_open`, so the same probe is the
/// entry point that guarantees the provider is ready here.
#[inline]
fn init_wsa() {
  // The probe result is cached for the whole process, so only the first call
  // reaches the kernel and every later one is a constant read.
  let _ = is_ifs_unix();
}

/// Opens one local stream socket that no loop owns yet.
fn open_local() -> IoResult<OwnedSocket> {
  init_wsa();
  let raw = open_raw_socket(AF_UNIX, SOCK_STREAM, 0);
  if raw == INVALID_SOCKET {
    return Err(wsa_last_error());
  }
  // SAFETY: `raw` is fresh and this value is its only owner.
  Ok(unsafe { OwnedSocket::from_raw_socket(raw as RawSocket) })
}

/// Binds `raw` to `sa`.
fn bind_addr(raw: SOCKET, sa: &UnixAddr) -> IoResult<()> {
  // SAFETY: `sa` owns the address bytes and reports their exact length, and
  // `raw` is a live socket descriptor this module owns.
  let res = unsafe { bind(raw, sa.as_ptr(), sa.len) };
  if res != 0 {
    Err(wsa_last_error())
  } else {
    Ok(())
  }
}

/// Binds `raw` to the empty local address `ConnectEx` requires.
fn bind_empty(raw: SOCKET) -> IoResult<()> {
  let (addr, len) = empty_unix_addr();
  // SAFETY: `addr` owns the address bytes and `len` is its exact length, and
  // `raw` is a live socket descriptor this module owns.
  let res = unsafe { bind(raw, ptr::from_ref(&addr).cast::<SOCKADDR>(), len) };
  if res != 0 {
    Err(wsa_last_error())
  } else {
    Ok(())
  }
}

/// Removes the socket file a vanished listener left behind.
///
/// Reports whether `bind` may be retried. Only a reparse point that is not a
/// directory and refuses a probe connection is removed: a live listener, a
/// regular file and a directory always keep their path, and any other probe
/// error keeps it intact as well.
fn reclaim_stale(path: &Path, sa: &UnixAddr) -> bool {
  // `symlink_metadata` inspects the entry itself, so a link never looks like
  // the socket file it points at.
  let Ok(meta) = fs::symlink_metadata(path) else {
    return false;
  };
  // An `AF_UNIX` socket is a reparse point on Windows; a regular file or a
  // directory carries no such tag and is never a reclaim candidate.
  if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) == 0 || meta.is_dir() {
    return false;
  }
  let Ok(probe) = open_local() else {
    return false;
  };
  let raw = probe.as_raw_socket() as SOCKET;
  // A non-blocking probe never parks the caller when the backlog of a live
  // listener is full; the unanswered handshake then keeps the path untouched.
  if bind_empty(raw).is_err() || set_nonblocking(raw).is_err() {
    return false;
  }
  // SAFETY: `sa` owns the address bytes and reports their exact length, and
  // `raw` is a live socket descriptor held by `probe`.
  let res = unsafe { connect(raw, sa.as_ptr(), sa.len) };
  if res == 0 {
    // A live listener took the probe, so the path belongs to it.
    drop(probe);
    return false;
  }
  // The error is read before the descriptor closes, because a close may touch
  // the same per-thread slot.
  let err = wsa_last_error();
  drop(probe);
  // Only a refused connection proves that no listener is left behind.
  if err.raw_os_error() != Some(WSAECONNREFUSED) {
    return false;
  }
  fs::remove_file(path).is_ok()
}

impl UdsDriver for WinDriver {
  fn uds_bind(&self, path: PathView<'_>) -> IoResult<WinSock> {
    // The path is validated before a descriptor is opened, so a bad name costs
    // no kernel resource.
    let path = path.to_path_buf();
    let sa = UnixAddr::from_path(&path)?;
    let sock = self.adopt_unix_sock(open_local()?)?;
    let raw = sock.raw_socket();
    match bind_addr(raw, &sa) {
      Ok(()) => {}
      Err(err) if err.raw_os_error() == Some(WSAEADDRINUSE) => {
        if !reclaim_stale(&path, &sa) {
          // A live listener or a foreign file keeps its path and its error.
          return Err(err);
        }
        bind_addr(raw, &sa)?;
      }
      Err(err) => return Err(err),
    }
    sock.mark_bound();
    Ok(sock)
  }

  fn uds_listen(&self, sock: &WinSock, backlog: i32) -> IoResult<()> {
    stream_listen(self, sock, backlog)
  }

  async fn uds_accept_unbound(&self, listener: &WinSock) -> IoResult<UnboundSock> {
    let raw = sock_target(self, listener)?;
    let handle = listener.raw_handle();
    let accept = self.inner().borrow_mut().wsa_ext.accept_ex_unix(raw)?;
    // The accepted socket is opened outside the completion port on purpose, so
    // it can move to another core before that core adopts it.
    let accept_sock = open_local()?;
    let accept_raw = accept_sock.as_raw_socket() as SOCKET;
    let cell = OpPool::lend(&ACCEPT_POOL, [0u8; ACCEPT_BUF_SIZE]);
    let (key, ov) = self.alloc_slot(KIND_ACCEPT, 0);
    let mut got = 0u32;
    // SAFETY: the pooled cell holds one whole address per side plus the
    // documented headroom, `accept_raw` is a live unassociated socket, and `ov`
    // is the inline overlay of the slot just allocated; the cell and the socket
    // travel with the payload, so a cancellation never frees them early.
    let res = unsafe {
      accept(
        raw,
        accept_raw,
        cell.ptr().cast::<c_void>(),
        0,
        ACCEPT_SLOT_LEN,
        ACCEPT_SLOT_LEN,
        &raw mut got,
        ov,
      )
    };
    let outcome = if res != 0 {
      Ok(got as usize)
    } else {
      Err(wsa_last_error())
    };
    let state = submit_sock_state(self, key, outcome, listener.skip_iocp_on_success());
    let (res, (_cell, accept_sock)) = await_sock_ov(self, handle, state, (cell, accept_sock)).await;
    res?;
    // The listener is still alive here, which is what the context update needs:
    // it copies the listening socket handle into the accepted one.
    update_accept_context(accept_raw, raw)?;
    set_nonblocking(accept_raw)?;
    Ok(UnboundSock::unbound_unix(accept_sock))
  }

  fn uds_connect<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<WinSock>> + use<'a, 'b> {
    // The path is encoded before the future is built, so `'b` never reaches the
    // returned value.
    let sa = UnixAddr::from_path(&path.to_path_buf());
    async move {
      let sa = sa?;
      let sock = self.adopt_unix_sock(open_local()?)?;
      let raw = sock.raw_socket();
      // `ConnectEx` refuses an unbound `AF_UNIX` socket, so the empty address
      // is recorded before the handshake starts.
      bind_empty(raw)?;
      sock.mark_bound();
      let connect_fn = self.inner().borrow_mut().wsa_ext.connect_ex_unix(raw)?;
      let handle = sock.raw_handle();
      // The kernel keeps reading the address until the completion arrives, so
      // it lives in a pooled cell that travels with the payload.
      let addr = OpPool::lend(&CONNECT_ADDR_POOL, sa.addr);
      let (key, ov) = self.alloc_slot(KIND_CONNECT, 0);
      let mut sent = 0u32;
      // SAFETY: `addr` owns the destination address for the whole operation,
      // `sa.len` is its exact length, and `ov` is the inline overlay of the
      // slot; no payload byte is offered because a bare connect sends nothing.
      let res = unsafe {
        connect_fn(
          raw,
          addr.ptr().cast::<SOCKADDR>(),
          sa.len,
          ptr::null(),
          0,
          &raw mut sent,
          ov,
        )
      };
      let outcome = if res != 0 {
        Ok(sent as usize)
      } else {
        Err(wsa_last_error())
      };
      let state = submit_sock_state(self, key, outcome, sock.skip_iocp_on_success());
      let (res, _addr) = await_sock_ov(self, handle, state, addr).await;
      res?;
      update_connect_context(raw)?;
      Ok(sock)
    }
  }

  fn uds_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    stream_recv(self, sock, buf)
  }

  fn uds_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    stream_send(self, sock, buf)
  }

  fn uds_shutdown<'a>(
    &'a self,
    sock: &'a WinSock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let result = stream_shutdown(self, sock, how);
    async move { result }
  }
}

#[cfg(test)]
#[path = "../tests/unit/uds.rs"]
mod test;
