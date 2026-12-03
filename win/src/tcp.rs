#![cfg(all(target_os = "windows", feature = "tcp"))]

//! Windows TCP primitives on top of overlapped Winsock and a completion port.
//!
//! Every operation submits one `OVERLAPPED` that the loop's slot table owns and
//! then either completes inline or parks until the port reports it. The skip
//! mode an adopted socket negotiated decides which happens: an IFS handle with
//! `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` never enqueues a record for an inline
//! success, so the overlapped future frees its slot right there, while a handle
//! without the flag still posts a record that the loop harvests.
//!
//! The managed receive path pins nothing while it waits. A zero-byte `WSARecv`
//! with a null buffer asks the kernel to wake the loop on readability without
//! locking one page of non-paged pool; once it fires, `FIONREAD` announces the
//! queued byte count, one pool block of the matching size class is borrowed,
//! and a non-blocking `recv` drains it. An idle connection therefore owns no
//! receive buffer at all.
//!
//! Cancellation is the other half of the design: dropping a future hands its
//! slot to the orphan table together with the payload the kernel still refers
//! to, and only the completion that follows `CancelIoEx` releases both.
//!
//! The single-buffer stream steps themselves live in [`crate::net`], because a
//! local stream performs exactly the same ones; this module keeps the remote
//! stream specifics, the vector paths and the file transfer.

#[cfg(feature = "fs")]
use std::io;
use std::{
  cell::RefCell,
  ffi::c_void,
  future::Future,
  mem::size_of,
  net::SocketAddr,
  os::windows::io::{FromRawSocket, OwnedSocket, RawSocket},
  ptr,
  rc::{Rc, Weak},
  task::{Context, Poll},
};

use hio_slab::SlotKey;
use hio_trait::{
  BufResult, ErrorKind, IoBuf, IoBufMut, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, IoVecBuf,
  IoVecBufMut, SetLen, Shutdown, SockType, TcpDriver,
};
#[cfg(feature = "fs")]
use windows_sys::Win32::Foundation::HANDLE;
use windows_sys::Win32::Networking::WinSock::{
  FIONREAD, INVALID_SOCKET, IPPROTO_TCP, MSG_PEEK, SOCK_STREAM, SOCKADDR, SOCKADDR_STORAGE, SOCKET,
  TCP_NODELAY, WSABUF, WSAEWOULDBLOCK, WSARecv, WSASend, bind, getpeername, getsockname,
  ioctlsocket, recv, send,
};
#[cfg(feature = "fs")]
use windows_sys::Win32::{
  Foundation::{ERROR_HANDLE_EOF, ERROR_IO_PENDING},
  Storage::FileSystem::GetFileSizeEx,
  System::IO::GetOverlappedResult,
};

use crate::{
  iocp::{CancelTarget, DriverInner, OvState, WinDriver, abandon_slot_in, poll_slot_in},
  net::{
    KIND_ACCEPT, KIND_CONNECT, KIND_RECV, KIND_SEND, SockAddrBuf, UnboundSock, WinBufPool,
    WinManagedBuf, WinSock, await_sock_ov, class_for_hint, family_of, normalize_sock_err,
    open_raw_socket, recv_flag_ptr, set_nonblocking, set_sock_opt_int, sock_name, sock_target,
    stream_listen, stream_recv, stream_send, stream_shutdown, submit_sock_state, submit_zero_recv,
    update_accept_context, update_connect_context, wsa_last_error,
  },
  op_pool::{OpCell, OpPool},
  raw_guard::{IoBufOwner, IoVecBufMutOwner, IoVecBufOwner, guard_new, guard_restore},
};

/// `WSABUF` entries kept on the stack while a vector is decomposed.
const INLINE_IOV_CNT: usize = 16;

/// Entry the kernel ignores until a decomposition fills the table.
const WSABUF_EMPTY: WSABUF = WSABUF {
  len: 0,
  buf: ptr::null_mut(),
};

/// Largest range one `TransmitFile` call may carry.
#[cfg(feature = "fs")]
const SEND_FILE_CHUNK: u64 = 0x7FFF_FFFE;

/// Bytes `AcceptEx` reserves for one reported address.
///
/// MSDN requires at least `sizeof(sockaddr) + 16` per side: a provider may
/// write an address longer than the base `SOCKADDR_STORAGE`, and a slot sized
/// to the bare storage record would overflow the heap on such a provider.
const ACCEPT_ADDR_PER_SIDE: usize = size_of::<SOCKADDR_STORAGE>() + 16;

/// Bytes `AcceptEx` writes its two addresses into: one padded slot per side.
const ACCEPT_BUF_SIZE: usize = 2 * ACCEPT_ADDR_PER_SIDE;

/// Slot kind of a pending file transfer.
#[cfg(feature = "fs")]
const KIND_SEND_FILE: u8 = 5;

/// Address storage `AcceptEx` fills with the local and the remote address.
type AcceptBuf = [u8; ACCEPT_BUF_SIZE];

thread_local! {
  /// Reusable address storage for a pending accept.
  ///
  /// `AcceptEx` writes into the buffer asynchronously, so it must outlive the
  /// future that submitted the call, including a cancelled one. A pooled cell
  /// keeps that address stable without a per-connection allocation.
  static ACCEPT_POOL: Rc<RefCell<OpPool<AcceptBuf>>> = Rc::new(RefCell::new(OpPool::new()));
  /// Reusable entry tables for a pending scatter/gather call.
  static SEG_TABLE_POOL: Rc<RefCell<OpPool<[WSABUF; INLINE_IOV_CNT]>>> =
    Rc::new(RefCell::new(OpPool::new()));
}

/// Builds the iovec table of a scatter/gather call.
///
/// The table stays on the stack for up to [`INLINE_IOV_CNT`] entries and spills
/// into `heap_li` above that.
#[inline]
fn iov_dst<'a, S: Copy>(
  seg_cnt: usize,
  stack: &'a mut [S; INLINE_IOV_CNT],
  heap_li: &'a mut Option<Vec<S>>,
) -> &'a mut [S] {
  if seg_cnt <= INLINE_IOV_CNT {
    &mut stack[..seg_cnt]
  } else {
    // The vector is built only when the vector really exceeds the inline
    // window, so the common scatter/gather call allocates nothing.
    let heap = heap_li.get_or_insert_with(|| vec![stack[0]; seg_cnt]);
    heap.resize(seg_cnt, stack[0]);
    &mut heap[..]
  }
}

/// Kernel-visible entry table of one scatter/gather call.
///
/// Winsock keeps reading the entries until the completion arrives, so the table
/// must outlive the future. An inline window lives in a pooled cell whose
/// address never moves; a vector longer than that window keeps its own
/// allocation, which travels with the payload in the same way.
enum SegTable {
  /// Up to [`INLINE_IOV_CNT`] entries in a pooled cell.
  Inline(OpCell<[WSABUF; INLINE_IOV_CNT]>),
  /// Longer tables in an allocation owned by the operation.
  Heap(Vec<WSABUF>),
}

impl SegTable {
  /// Builds the entry table of `seg_li`.
  fn build<T>(seg_li: &[T], conv: fn(&T) -> WSABUF) -> Self {
    if seg_li.len() <= INLINE_IOV_CNT {
      let mut table = OpPool::lend(&SEG_TABLE_POOL, [WSABUF_EMPTY; INLINE_IOV_CNT]);
      for (dst, seg) in table.get_mut().iter_mut().zip(seg_li) {
        *dst = conv(seg);
      }
      Self::Inline(table)
    } else {
      Self::Heap(seg_li.iter().map(conv).collect())
    }
  }

  /// Entries the kernel reads.
  #[inline]
  fn as_ptr(&self) -> *const WSABUF {
    match self {
      Self::Inline(cell) => cell.get().as_ptr(),
      Self::Heap(vec) => vec.as_ptr(),
    }
  }
}

/// Converts one readable segment into the layout `WSASend` expects.
#[inline]
fn send_seg(seg: &IoSliceRaw) -> WSABUF {
  WSABUF {
    len: seg.len.min(u32::MAX as usize) as u32,
    buf: seg.ptr.cast_mut(),
  }
}

/// Converts one writable segment into the layout `WSARecv` expects.
#[inline]
fn recv_seg(seg: &IoSliceMutRaw) -> WSABUF {
  WSABUF {
    len: seg.len.min(u32::MAX as usize) as u32,
    buf: seg.ptr,
  }
}

/// Binds a wildcard local address when the socket has none yet.
///
/// `ConnectEx` refuses a socket that was never bound, so the connect path binds
/// `0.0.0.0:0` or `[::]:0` first and remembers that through the handle.
fn bind_any(sock: &WinSock) -> IoResult<SOCKET> {
  let raw = sock.raw_socket();
  if sock.is_bound() {
    return Ok(raw);
  }
  let sa = SockAddrBuf::from_addr(SockAddrBuf::unspecified(sock.domain()));
  // SAFETY: `sa` owns one address of the socket's family and reports its exact
  // length, and `raw` is a live socket this loop owns.
  let res = unsafe { bind(raw, sa.as_ptr(), sa.len()) };
  if res != 0 {
    return Err(wsa_last_error());
  }
  sock.mark_bound();
  Ok(raw)
}

impl WinDriver {
  /// Connects `sock` to `addr`, optionally carrying `payload` on the handshake.
  ///
  /// `payload` is the value the kernel must keep alive: the caller passes the
  /// decomposed buffer of a first payload, or `()` for a bare connect. The
  /// value comes back beside the outcome, whether the connect finished or the
  /// future was cancelled.
  async fn connect_overlapped<P: 'static>(
    &self,
    sock: &WinSock,
    addr: SocketAddr,
    send_ptr: *const u8,
    len: u32,
    payload: P,
  ) -> (IoResult<usize>, P) {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return (Err(err), payload),
    };
    let domain = sock.domain();
    let socket = match bind_any(sock) {
      Ok(socket) => socket,
      Err(err) => return (Err(err), payload),
    };
    let handle = sock.raw_handle();
    let connect_fn = match self.inner().borrow_mut().wsa_ext.connect_ex(raw, domain) {
      Ok(connect_fn) => connect_fn,
      Err(err) => return (Err(err), payload),
    };
    let ep = SockAddrBuf::from_addr(addr);
    let (key, ov) = self.alloc_slot(KIND_CONNECT, 0);
    let mut sent = 0u32;
    // SAFETY: `ep` owns the destination address and reports its exact length,
    // `send_ptr` names `len` readable bytes kept alive by `payload`, and `ov` is
    // the inline overlay of the slot just allocated.
    let res = unsafe {
      connect_fn(
        socket,
        ep.as_ptr(),
        ep.len(),
        send_ptr.cast::<c_void>(),
        len,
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
    let (res, payload) = await_sock_ov(self, handle, state, payload).await;
    if res.is_ok()
      && let Err(err) = update_connect_context(socket)
    {
      return (Err(err), payload);
    }
    (res, payload)
  }

  /// Submits one zero-byte `WSARecv` that only waits for readability.
  async fn wait_readable(&self, sock: &WinSock, raw: SOCKET) -> IoResult<()> {
    let state = submit_zero_recv(self, sock, raw, KIND_RECV);
    let (res, ()) = await_sock_ov(self, sock.raw_handle(), state, ()).await;
    res.map(|_| ())
  }

  /// Returns a lightweight owner handle capable of cancelling zero-byte probes.
  #[inline]
  pub fn zero_recv_owner(&self) -> ZeroRecvOwner {
    ZeroRecvOwner(Rc::downgrade(self.inner()))
  }

  /// Arms one zero-byte `WSARecv` readiness probe on `sock`.
  pub fn arm_zero_recv(&self, sock: &WinSock) -> IoResult<ZeroRecvArm> {
    let raw = sock_target(self, sock)?;
    Ok(match submit_zero_recv(self, sock, raw, KIND_RECV) {
      OvState::Ready(res) => ZeroRecvArm::Ready(res.map(|_| ()).map_err(normalize_sock_err)),
      OvState::Pending(key) => ZeroRecvArm::Pending(key),
    })
  }

  /// Polls a pending zero-byte `WSARecv` slot key with `cx`.
  pub fn poll_zero_recv(&self, key: SlotKey, cx: &mut Context<'_>) -> Poll<IoResult<()>> {
    poll_slot_in(self.inner(), key, cx).map(|res| res.map(|_| ()).map_err(normalize_sock_err))
  }

  /// Classifies readiness on `sock` after a zero-byte receive completed.
  ///
  /// Returns `Some(false)` when at least one byte is queued, `Some(true)` on
  /// peer EOF or socket error, and `None` if `recv(MSG_PEEK)` reports
  /// `WSAEWOULDBLOCK` (spurious wake).
  pub fn peek_read_hup(sock: &WinSock) -> Option<bool> {
    let raw = sock.raw_socket();
    if raw == INVALID_SOCKET {
      return Some(true);
    }
    let mut byte = 0u8;
    // SAFETY: `raw` is a live Winsock handle and `byte` is a 1-byte writable buffer.
    let res = unsafe { recv(raw, &raw mut byte, 1, MSG_PEEK) };
    if res > 0 {
      Some(false)
    } else if res == 0 {
      Some(true)
    } else if wsa_last_error().raw_os_error() == Some(WSAEWOULDBLOCK) {
      None
    } else {
      Some(true)
    }
  }

  /// Issues one non-blocking `recv` on `sock`, mapping `WSAEWOULDBLOCK` to `WouldBlock`.
  pub fn try_recv_sock(sock: &WinSock, buf: &mut [u8]) -> IoResult<usize> {
    let raw = sock.raw_socket();
    if raw == INVALID_SOCKET {
      return Err(IoError::closed());
    }
    let cap = buf.len().min(i32::MAX as usize) as i32;
    // SAFETY: `raw` is a live Winsock handle and `buf` provides `cap` writable bytes.
    let res = unsafe { recv(raw, buf.as_mut_ptr(), cap, 0) };
    if res >= 0 {
      return Ok(res as usize);
    }
    let err = wsa_last_error();
    if err.raw_os_error() == Some(WSAEWOULDBLOCK) {
      Err(IoError::new(ErrorKind::WouldBlock))
    } else {
      Err(normalize_sock_err(err))
    }
  }

  /// Issues one non-blocking `send` on `sock`, mapping `WSAEWOULDBLOCK` to `WouldBlock`.
  pub fn try_send_sock(sock: &WinSock, buf: &[u8]) -> IoResult<usize> {
    let raw = sock.raw_socket();
    if raw == INVALID_SOCKET {
      return Err(IoError::closed());
    }
    let cap = buf.len().min(i32::MAX as usize) as i32;
    // SAFETY: `raw` is a live Winsock handle and `buf` provides `cap` readable bytes.
    let res = unsafe { send(raw, buf.as_ptr(), cap, 0) };
    if res >= 0 {
      return Ok(res as usize);
    }
    let err = wsa_last_error();
    if err.raw_os_error() == Some(WSAEWOULDBLOCK) {
      Err(IoError::new(ErrorKind::WouldBlock))
    } else {
      Err(normalize_sock_err(err))
    }
  }
}

/// Shared weak loop owner for cancelling zero-byte probe slots on teardown.
#[derive(Clone)]
pub struct ZeroRecvOwner(Weak<RefCell<DriverInner>>);

impl ZeroRecvOwner {
  /// Orphans `key` and issues `CancelIoEx` against `sock` while the socket stays open.
  pub fn cancel(&self, sock: &WinSock, key: SlotKey) {
    let Some(rc) = self.0.upgrade() else {
      return;
    };
    abandon_slot_in(&rc, key, CancelTarget::Overlapped(sock.raw_handle()), ());
  }
}

/// Immediate or asynchronous outcome of arming a zero-byte `WSARecv` probe.
pub enum ZeroRecvArm {
  /// Completed inline during submission.
  Ready(IoResult<()>),
  /// Kernel holds the slot overlay until IOCP harvest completes it.
  Pending(SlotKey),
}

impl TcpDriver for WinDriver {
  fn tcp_bind(&self, sock: &WinSock, addr: SocketAddr) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `raw` is a live socket descriptor this loop owns.
    let res = unsafe { bind(raw, sa.as_ptr(), sa.len()) };
    if res != 0 {
      return Err(wsa_last_error());
    }
    sock.mark_bound();
    Ok(())
  }

  fn tcp_listen(&self, sock: &WinSock, backlog: i32) -> IoResult<()> {
    stream_listen(self, sock, backlog)
  }

  fn tcp_local_addr(&self, sock: &WinSock) -> IoResult<SocketAddr> {
    let raw = sock_target(self, sock)?;
    sock_name(raw, getsockname)
  }

  fn tcp_peer_addr(&self, sock: &WinSock) -> IoResult<SocketAddr> {
    let raw = sock_target(self, sock)?;
    sock_name(raw, getpeername)
  }

  fn tcp_set_nodelay(&self, sock: &WinSock, nodelay: bool) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    set_sock_opt_int(raw, IPPROTO_TCP, TCP_NODELAY, i32::from(nodelay))
  }

  async fn tcp_accept_unbound<'a>(
    &'a self,
    listener: &'a WinSock,
  ) -> IoResult<(UnboundSock, SocketAddr)> {
    let raw = sock_target(self, listener)?;
    let domain = listener.domain();
    let handle = listener.raw_handle();
    let (accept, get_addr_fn) = self.inner().borrow_mut().wsa_ext.accept_pair(raw, domain)?;
    // The accepted socket is opened outside the completion port on purpose,
    // so it can move to another core before that core adopts it.
    let accept_raw = open_raw_socket(family_of(domain), SOCK_STREAM, 0);
    if accept_raw == INVALID_SOCKET {
      return Err(wsa_last_error());
    }
    // SAFETY: `accept_raw` is fresh and this value is its only owner; it is
    // closed on every error path below.
    let accept_sock = unsafe { OwnedSocket::from_raw_socket(accept_raw as RawSocket) };
    let cell = OpPool::lend(&ACCEPT_POOL, [0u8; ACCEPT_BUF_SIZE]);
    let buf_ptr = cell.ptr().cast::<c_void>();
    let (key, ov) = self.alloc_slot(KIND_ACCEPT, 0);
    // The slot count bounds what the kernel may write; the lengths
    // `GetAcceptExSockaddrs` reports stay the kernel's own numbers.
    let addr_len = ACCEPT_ADDR_PER_SIDE as u32;
    let mut got = 0u32;
    // SAFETY: `buf_ptr` names one whole address per side of the pooled cell,
    // `accept_raw` is a live unassociated socket, and `ov` is the inline overlay
    // of the slot; the cell and the socket travel with the payload, so a
    // cancellation never frees them before the kernel is done.
    let res = unsafe {
      accept(
        raw,
        accept_raw,
        buf_ptr,
        0,
        addr_len,
        addr_len,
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
    let (res, (cell, accept_sock)) = await_sock_ov(self, handle, state, (cell, accept_sock)).await;
    res?;
    // The listener is still alive here, which is what the context update
    // needs: it copies the listening socket handle into the accepted one.
    update_accept_context(accept_raw, raw)?;
    let mut local: *mut SOCKADDR = ptr::null_mut();
    let mut local_len = 0i32;
    let mut remote: *mut SOCKADDR = ptr::null_mut();
    let mut remote_len = 0i32;
    // SAFETY: the buffer is the one `AcceptEx` filled and the two lengths are
    // the values that call was given, so both reported ranges stay inside it.
    unsafe {
      get_addr_fn(
        cell.ptr().cast::<c_void>(),
        0,
        addr_len,
        addr_len,
        &raw mut local,
        &raw mut local_len,
        &raw mut remote,
        &raw mut remote_len,
      )
    };
    let peer = SockAddrBuf::decode_raw(remote, remote_len)?;
    set_nonblocking(accept_raw)?;
    Ok((
      UnboundSock::from_raw(accept_sock, domain, SockType::Stream),
      peer,
    ))
  }

  async fn tcp_connect<'a>(&'a self, sock: &'a WinSock, addr: SocketAddr) -> IoResult<()> {
    let (res, ()) = self
      .connect_overlapped(sock, addr, ptr::null(), 0, ())
      .await;
    res.map(|_| ())
  }

  async fn tcp_connect_with<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    addr: SocketAddr,
    buf: B,
  ) -> BufResult<usize, B> {
    if buf.buf_len() == 0 {
      let (res, ()) = self
        .connect_overlapped(sock, addr, ptr::null(), 0, ())
        .await;
      return (res.map(|_| 0), buf);
    }
    let (raw, ptr, len) = buf.into_raw();
    let guard = guard_new::<IoBufOwner<B>>(raw);
    let submitted = len.min(u32::MAX as usize) as u32;
    let (res, guard) = self
      .connect_overlapped(sock, addr, ptr, submitted, guard)
      .await;
    let buf = guard_restore::<IoBufOwner<B>>(guard);
    match res {
      // The kernel queued nothing, so the payload follows the handshake.
      Ok(0) => self.tcp_send(sock, buf).await,
      Ok(sent) => (Ok(sent), buf),
      Err(err) => (Err(err), buf),
    }
  }

  fn tcp_recv<'a, B: IoBufMut>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    stream_recv(self, sock, buf)
  }

  async fn tcp_recv_managed<'a>(
    &'a self,
    sock: &'a WinSock,
    pool: &'a WinBufPool,
  ) -> IoResult<WinManagedBuf> {
    let raw = sock_target(self, sock)?;
    loop {
      // Park on readability without owning a buffer: the zero-byte receive
      // completes as soon as a byte is queued, and it pins no page while it
      // waits.
      self.wait_readable(sock, raw).await?;
      let mut avail = 0u32;
      // SAFETY: `avail` is one writable `u32` and `raw` is a live socket.
      let res = unsafe { ioctlsocket(raw, FIONREAD, &raw mut avail) };
      if res != 0 {
        return Err(normalize_sock_err(wsa_last_error()));
      }
      let mut buf = pool.alloc_class(class_for_hint(avail));
      let cap = buf.buf_cap().min(i32::MAX as usize) as i32;
      // SAFETY: the kernel writes at most `cap` bytes into the block
      // `buf_mut_ptr` names, which `buf` owns for the whole call.
      let res = unsafe { recv(raw, buf.buf_mut_ptr(), cap, 0) };
      if res >= 0 {
        // SAFETY: the kernel initialized exactly `res` bytes of the block it
        // was offered, and `res` cannot exceed its capacity.
        unsafe { buf.set_len(res as usize) };
        return Ok(buf);
      }
      let err = wsa_last_error();
      if err.raw_os_error() == Some(WSAEWOULDBLOCK) {
        // The announced data was consumed by another reader, so the block
        // returns to the pool and the zero-byte probe is armed again.
        drop(buf);
        continue;
      }
      return Err(normalize_sock_err(err));
    }
  }

  fn tcp_recv_vec<'a, B: IoVecBufMut>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let seg_cnt = buf.vec_len();
      // Winsock treats a scatter receive with zero total capacity as a
      // zero-byte readiness wait that parks the overlapped operation, instead
      // of completing with zero bytes like `tcp_recv` and POSIX `readv`.
      if seg_cnt == 0 || buf.total_cap() == 0 {
        return (Ok(0), buf);
      }
      let handle = sock.raw_handle();
      let mut stack = [IoSliceMutRaw::EMPTY; INLINE_IOV_CNT];
      let mut heap_li = None;
      let dst = iov_dst(seg_cnt, &mut stack, &mut heap_li);
      let (raw_buf, written) = buf.into_raw_mut_vec(&mut *dst);
      let guard = guard_new::<IoVecBufMutOwner<B>>(raw_buf);
      // The WSABUF table is the one structure the kernel keeps reading until it
      // reports the completion, so it travels with the payload instead of the
      // pinned stack frame.
      let seg_li = SegTable::build(&dst[..written], recv_seg);
      let (key, ov) = self.alloc_slot(KIND_RECV, 0);
      let mut got = 0u32;
      // SAFETY: `seg_li` names `written` writable segments kept alive by
      // `guard`, `ov` is the inline overlay of the slot, and the reported flags
      // land in the slot so they outlive a cancelled future.
      let res = unsafe {
        WSARecv(
          raw,
          seg_li.as_ptr(),
          written as u32,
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
      let state = submit_sock_state(self, key, outcome, sock.skip_iocp_on_success());
      let (res, (guard, seg_li)) = await_sock_ov(self, handle, state, (guard, seg_li)).await;
      drop(seg_li);
      let mut buf = guard_restore::<IoVecBufMutOwner<B>>(guard);
      match res {
        Ok(n) => {
          // SAFETY: the kernel initialized `n` bytes across the offered
          // segments, which cannot exceed the vector capacity.
          unsafe { buf.set_vec_len(n) };
          (Ok(n), buf)
        }
        Err(err) => (Err(err), buf),
      }
    }
  }

  fn tcp_send<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    stream_send(self, sock, buf)
  }

  fn tcp_send_zc<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    // Winsock has no stream zero-copy entry: the overlapped send already hands
    // the caller buffer to the kernel without an intermediate copy.
    self.tcp_send(sock, buf)
  }

  fn tcp_send_vec<'a, B: IoVecBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let seg_cnt = buf.vec_len();
      // Consistent with `tcp_send`: avoid allocating a slot or touching the
      // kernel when no byte is offered.
      if seg_cnt == 0 || buf.total_len() == 0 {
        return (Ok(0), buf);
      }
      let handle = sock.raw_handle();
      let mut stack = [IoSliceRaw::EMPTY; INLINE_IOV_CNT];
      let mut heap_li = None;
      let dst = iov_dst(seg_cnt, &mut stack, &mut heap_li);
      let (raw_buf, written) = buf.into_raw_vec(&mut *dst);
      let guard = guard_new::<IoVecBufOwner<B>>(raw_buf);
      // A zero-length vector table is never submitted, so the buffer of at
      // least one entry is always what the kernel reads until the completion.
      let seg_li = SegTable::build(&dst[..written], send_seg);
      let (key, ov) = self.alloc_slot(KIND_SEND, 0);
      let mut sent = 0u32;
      // SAFETY: `seg_li` names `written` readable segments kept alive by
      // `guard`, and `ov` is the inline overlay of the slot.
      let res = unsafe {
        WSASend(
          raw,
          seg_li.as_ptr(),
          written as u32,
          &raw mut sent,
          0,
          ov,
          None,
        )
      };
      let outcome = if res == 0 {
        Ok(sent as usize)
      } else {
        Err(wsa_last_error())
      };
      let state = submit_sock_state(self, key, outcome, sock.skip_iocp_on_success());
      let (res, (guard, seg_li)) = await_sock_ov(self, handle, state, (guard, seg_li)).await;
      drop(seg_li);
      (res, guard_restore::<IoVecBufOwner<B>>(guard))
    }
  }

  fn tcp_shutdown<'a>(
    &'a self,
    sock: &'a WinSock,
    how: Shutdown,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let result = stream_shutdown(self, sock, how);
    async move { result }
  }

  async fn tcp_readable<'a>(&'a self, sock: &'a WinSock) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    self.wait_readable(sock, raw).await
  }
}

#[cfg(feature = "fs")]
impl WinDriver {
  /// Transfers `len` bytes of `file_handle` from `off` onto `sock`.
  ///
  /// `TransmitFile` carries at most `0x7FFF_FFFE` bytes per submission, so a
  /// longer range is split into chunks whose offsets advance through the
  /// `OVERLAPPED` the slot table fills. A zero `len` moves nothing, and a
  /// completion that reports zero bytes means the file ended first.
  ///
  /// # Safety
  ///
  /// The caller must keep `file_handle` valid for reads until this future
  /// completes, or, if it is dropped, until the driver finishes draining the
  /// abandoned cancellation: every chunk hands the raw handle to the kernel,
  /// which may still read from it after the future is gone.
  pub async unsafe fn send_file_handle(
    &self,
    file_handle: HANDLE,
    sock: &WinSock,
    off: u64,
    len: u64,
  ) -> IoResult<u64> {
    // SAFETY: the caller upholds this method's `# Safety` contract.
    unsafe {
      self
        .send_file_with_owner(file_handle, sock, off, len, ())
        .await
    }
  }

  /// Transfers `len` bytes of `file_handle` from `off` onto `sock` while
  /// keeping `owner` alive for the kernel.
  ///
  /// `owner` travels with every chunk: it stays inside the future until the
  /// completion arrives and, when the future is dropped early, inside the
  /// orphan entry until `CancelIoEx` reports the cancelled `TransmitFile`. A
  /// caller that hands the kernel a resource reachable only through an owner
  /// therefore never releases it while the kernel may still read it.
  ///
  /// # Safety
  ///
  /// The caller must keep `file_handle` valid for reads until this future
  /// completes, or, if it is dropped, until the driver finishes draining the
  /// abandoned cancellation: every chunk hands the raw handle to the kernel,
  /// which may still read from it after the future is gone.
  pub(crate) async unsafe fn send_file_with_owner<O: Clone + 'static>(
    &self,
    file_handle: HANDLE,
    sock: &WinSock,
    off: u64,
    len: u64,
    owner: O,
  ) -> IoResult<u64> {
    let raw = sock_target(self, sock)?;
    if len == 0 {
      return Ok(0);
    }
    let mut file_size = 0i64;
    // SAFETY: the caller upholds the `# Safety` contract keeping `file_handle`
    // valid, and `file_size` is one writable `i64`.
    if unsafe { GetFileSizeEx(file_handle, &raw mut file_size) } == 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    if file_size <= 0 || off >= file_size as u64 {
      return Ok(0);
    }
    let domain = sock.domain();
    let handle = sock.raw_handle();
    let transmit = self
      .inner()
      .borrow_mut()
      .wsa_ext
      .transmit_file(raw, domain)?;
    let skip = sock.skip_iocp_on_success();
    let mut sent = 0u64;
    let mut cur_off = off;
    let mut remain = len.min(file_size as u64 - off);
    while remain > 0 {
      let chunk = remain.min(SEND_FILE_CHUNK) as u32;
      let (key, ov) = self.alloc_slot_with_off(KIND_SEND_FILE, 0, cur_off);
      // SAFETY: the caller upholds the `# Safety` contract that keeps
      // `file_handle` readable until completion or abandoned cancellation
      // drain, `raw` is a live socket this loop owns, and `ov` carries the file
      // offset of this chunk.
      let res = unsafe { transmit(raw, file_handle, chunk, 0, ov, ptr::null(), 0) };
      let transferred = if res != 0 {
        if skip {
          // No record will be posted, so the byte count is read from the
          // overlay itself before the slot returns to the table.
          let mut got = 0u32;
          // SAFETY: the operation completed inline, `ov` is its live overlay,
          // and a zero wait only reads the status already recorded there.
          let ok = unsafe { GetOverlappedResult(handle, ov, &raw mut got, 0) };
          self.free_slot(key);
          if ok == 0 {
            // `GetOverlappedResult` is Kernel32 and reports through
            // `GetLastError`, not `WSAGetLastError`.
            return file_end(IoError::from(io::Error::last_os_error()), sent)
              .map_err(normalize_sock_err);
          }
          u64::from(got)
        } else {
          // The kernel reported an inline success but still posts a record, so
          // the owner travels with the slot until that record arrives.
          let (res, _kept) =
            await_sock_ov(self, handle, OvState::Pending(key), owner.clone()).await;
          match res {
            Ok(got) => got as u64,
            Err(err) => return file_end(err, sent),
          }
        }
      } else {
        let err = wsa_last_error();
        if err.raw_os_error() == Some(ERROR_IO_PENDING as i32) {
          let (res, _kept) =
            await_sock_ov(self, handle, OvState::Pending(key), owner.clone()).await;
          match res {
            Ok(got) => got as u64,
            Err(err) => return file_end(err, sent),
          }
        } else {
          self.free_slot(key);
          return file_end(err, sent).map_err(normalize_sock_err);
        }
      };
      if transferred == 0 {
        // The file ended before the requested range was produced.
        break;
      }
      let advanced = transferred.min(remain);
      sent += advanced;
      cur_off += advanced;
      remain -= advanced;
    }
    Ok(sent)
  }
}

/// Ends the transfer successfully when `err` reports that the file shrank below
/// the submitted range; otherwise passes the error through.
#[cfg(feature = "fs")]
fn file_end(err: IoError, sent: u64) -> IoResult<u64> {
  if err.raw_os_error() == Some(ERROR_HANDLE_EOF as i32) {
    Ok(sent)
  } else {
    Err(err)
  }
}
