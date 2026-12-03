//! Overlapped datagram operations and their pooled kernel state.

use std::{cell::RefCell, mem::size_of, net::SocketAddr, ptr, rc::Rc};

use hio_trait::{BufResult, IoBuf, IoResult, UdpPktMeta};
use windows_sys::Win32::Networking::WinSock::{
  IPPROTO_UDP, MSG_TRUNC, SOCKADDR_STORAGE, SOCKET, UDP_SEND_MSG_SIZE, WSABUF, WSAMSG, WSARecvFrom,
  WSASend, WSASendTo, send,
};

use super::{
  batch::try_call,
  cmsg::{CTRL_BYTE_CNT, CTRL_WORD_CNT, decode_ctrl, put_u32_cmsg},
};
use crate::{
  iocp::WinDriver,
  net::{
    SockAddrBuf, WinSock, WsaRecvMsgFn, WsaSendMsgFn, await_sock_ov, submit_sock_state,
    wsa_last_error,
  },
  op_pool::OpPool,
  raw_guard::{IoBufOwner, guard_new, guard_restore},
};

/// Slot kind of a pending datagram receive.
const KIND_UDP_RECV: u8 = 6;

/// Slot kind of a pending datagram send.
const KIND_UDP_SEND: u8 = 7;

thread_local! {
  /// Reusable cells for a pending datagram receive.
  ///
  /// `WSARecvMsg` keeps writing the source address and the ancillary buffer
  /// until the completion arrives, so the state must sit at one address from
  /// submission to completion; a pooled cell provides it without a per-datagram
  /// allocation.
  static RECV_POOL: Rc<RefCell<OpPool<RecvState>>> = Rc::new(RefCell::new(OpPool::new()));
  /// Reusable cells for a pending datagram send.
  static SEND_POOL: Rc<RefCell<OpPool<SendState>>> = Rc::new(RefCell::new(OpPool::new()));
  /// Reusable cells for a pending coalesced datagram send.
  static SEND_MSG_POOL: Rc<RefCell<OpPool<SendMsgState>>> =
    Rc::new(RefCell::new(OpPool::new()));
}

/// Message state the kernel fills for one received datagram.
///
/// The value is moved into a pooled cell before any pointer is written into it,
/// so every address the kernel keeps points into one cell that never moves.
struct RecvState {
  /// Source address the kernel fills.
  name: SockAddrBuf,
  /// Single writable entry the header points at.
  iov: WSABUF,
  /// Ancillary data the kernel fills.
  ctrl: [u64; CTRL_WORD_CNT],
  /// Header `WSARecvMsg` reads and updates.
  msg: WSAMSG,
  /// Flags `WSARecvFrom` reads and updates.
  flag: u32,
  /// Whether [`RecvState::flag`] holds flags the provider really wrote.
  ///
  /// `WSARecvFrom` updates the caller's flag word only when the call completes
  /// inline; a deferred completion leaves it untouched, so a later read would
  /// report zero rather than the flags of the finished receive.
  flags_seen: bool,
  /// Byte count `WSARecvMsg` reports.
  got: u32,
  /// Whether [`RecvState::msg`] carries the ancillary buffer.
  with_ctrl: bool,
}

impl RecvState {
  /// Builds the state of one receive that offers `cap` writable bytes at `ptr`.
  fn new(ptr: *mut u8, cap: usize) -> Self {
    Self {
      name: SockAddrBuf::empty(),
      iov: WSABUF {
        len: cap.min(u32::MAX as usize) as u32,
        buf: ptr,
      },
      ctrl: [0; CTRL_WORD_CNT],
      msg: WSAMSG::default(),
      flag: 0,
      flags_seen: false,
      got: 0,
      with_ctrl: false,
    }
  }

  /// Points the message header at the buffers of this state.
  ///
  /// The state already lives in its pooled cell when this runs, so the
  /// addresses stored here stay valid until the completion.
  fn bind_msg(&mut self) {
    self.with_ctrl = true;
    self.msg = WSAMSG {
      name: self.name.as_mut_ptr(),
      namelen: size_of::<SOCKADDR_STORAGE>() as i32,
      lpBuffers: &raw mut self.iov,
      dwBufferCount: 1,
      Control: WSABUF {
        len: CTRL_BYTE_CNT as u32,
        buf: self.ctrl.as_mut_ptr().cast(),
      },
      dwFlags: 0,
    };
  }

  /// Decodes the source address and metadata the kernel reported.
  fn take_meta(&self, len: usize) -> IoResult<(usize, UdpPktMeta)> {
    let name_len = if self.with_ctrl {
      self.msg.namelen
    } else {
      self.name.len()
    };
    let addr = SockAddrBuf::decode_raw(self.name.as_ptr(), name_len)?;
    let (gso_seg, ecn, flags) = if self.with_ctrl {
      let (gso_seg, ecn) = decode_ctrl(&self.msg);
      (gso_seg, ecn, self.msg.dwFlags)
    } else {
      // `WSARecvFrom` reports its flags in the caller word, not in a header, and
      // only for a receive that completed inside the call.
      (0, 0, if self.flags_seen { self.flag } else { 0 })
    };
    Ok((
      len,
      UdpPktMeta {
        addr,
        len,
        gso_seg,
        ecn,
        // A datagram the buffer could not hold is reported with `MSG_TRUNC`.
        truncated: flags & MSG_TRUNC != 0,
      },
    ))
  }
}

/// Submits one overlapped receive and awaits its completion.
///
/// `fun` selects the message form: `Some` uses the provider's `WSARecvMsg` so
/// the ancillary data arrives with the datagram, while `None` uses the plain
/// `WSARecvFrom` and serves a caller that discards metadata without paying for
/// the control buffer or the extension lookup.
pub(super) async fn recv_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  dst: (*mut u8, usize),
  fun: Option<WsaRecvMsgFn>,
  owner: P,
) -> (IoResult<(usize, UdpPktMeta)>, P) {
  let (ptr, cap) = dst;
  // The kernel keeps writing the source address and the ancillary buffer until
  // the completion, so the state lives in a pooled cell whose address never
  // moves. The cell travels with the payload and returns once the kernel is
  // done, which also covers a cancelled receive.
  let cell = OpPool::lend(&RECV_POOL, RecvState::new(ptr, cap));
  let base = cell.ptr();
  if fun.is_some() {
    // SAFETY: `base` addresses the pooled state, whose cell never moves while
    // the operation owns it.
    unsafe { (*base).bind_msg() };
  }
  let (key, ov) = driver.alloc_slot(KIND_UDP_RECV, 0);
  // SAFETY: every pointer the call reads belongs to the pooled state or to the
  // storage its owner keeps alive, and `ov` is the inline overlay of the slot
  // just allocated. The cell travels with the payload, so a cancellation never
  // releases those pointers before the kernel is done.
  let res = unsafe {
    match fun {
      Some(fun) => fun(raw, &raw mut (*base).msg, &raw mut (*base).got, ov, None),
      None => WSARecvFrom(
        raw,
        &raw const (*base).iov,
        1,
        &raw mut (*base).got,
        &raw mut (*base).flag,
        (*base).name.as_mut_ptr(),
        (*base).name.len_mut(),
        ov,
        None,
      ),
    }
  };
  let outcome = if res == 0 {
    // A synchronous completion is the only case where the provider filled the
    // flag word of this state.
    // SAFETY: `base` still addresses the live pooled state the call just filled.
    unsafe { (*base).flags_seen = true };
    // SAFETY: `base` still addresses the live pooled state the call just filled.
    Ok((unsafe { (*base).got }) as usize)
  } else {
    Err(wsa_last_error())
  };
  let state = submit_sock_state(driver, key, outcome, sock.skip_iocp_on_success());
  let (res, (cell, owner)) = await_sock_ov(driver, sock.raw_handle(), state, (cell, owner)).await;
  // The completion already arrived, so the source address and the ancillary
  // bytes are settled and the cell can be read back before it returns.
  let out = match res {
    Ok(len) => cell.get().take_meta(len.min(cap)),
    Err(err) => Err(err),
  };
  (out, owner)
}

/// Message state the kernel reads for one sent datagram.
struct SendState {
  /// Destination address the call reads.
  addr: SockAddrBuf,
  /// Single readable entry the call reads.
  iov: WSABUF,
}

/// One datagram window the kernel sends.
pub(super) struct SendWindow {
  /// Destination address.
  pub(super) addr: SocketAddr,
  /// Readable data.
  pub(super) ptr: *const u8,
  /// Readable length.
  pub(super) len: u32,
  /// Segment size, when the window travels coalesced.
  pub(super) seg: Option<u16>,
}

/// One window of an owned send buffer, before its base address is known.
pub(super) struct WindowRange {
  /// Destination address.
  pub(super) addr: SocketAddr,
  /// Offset of the window inside the buffer.
  pub(super) off: usize,
  /// Length of the window.
  pub(super) len: usize,
  /// Segment size, when the window travels coalesced.
  pub(super) seg: Option<u16>,
}

/// Submits one overlapped `WSASendTo` and awaits its completion.
pub(super) async fn send_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  win: SendWindow,
  owner: P,
) -> (IoResult<usize>, P) {
  // The kernel reads the destination and the entry table until the completion,
  // so the state lives in a pooled cell instead of a per-datagram box.
  let cell = OpPool::lend(
    &SEND_POOL,
    SendState {
      addr: SockAddrBuf::from_addr(win.addr),
      iov: WSABUF {
        len: win.len,
        buf: win.ptr.cast_mut(),
      },
    },
  );
  let base = cell.ptr();
  let (key, ov) = driver.alloc_slot(KIND_UDP_SEND, 0);
  let mut sent = 0u32;
  // SAFETY: `iov` names `len` readable bytes kept alive by the owner, `addr`
  // holds the destination with its exact length, and `ov` is the inline overlay
  // of the slot just allocated.
  let res = unsafe {
    WSASendTo(
      raw,
      &raw const (*base).iov,
      1,
      &raw mut sent,
      0,
      (*base).addr.as_ptr(),
      (*base).addr.len(),
      ov,
      None,
    )
  };
  let outcome = if res == 0 {
    Ok(sent as usize)
  } else {
    Err(wsa_last_error())
  };
  let state = submit_sock_state(driver, key, outcome, sock.skip_iocp_on_success());
  let (res, (cell, owner)) = await_sock_ov(driver, sock.raw_handle(), state, (cell, owner)).await;
  drop(cell);
  (res, owner)
}

/// Submits one overlapped `WSASend` on a socket already fixed to its peer.
///
/// The destination of [`send_overlapped`] is omitted: a connected datagram
/// socket rejects an explicit address with `WSAEISCONN` on some providers, and
/// the plain send is the cheaper form anyway.
pub(super) async fn send_connected_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  ptr: *const u8,
  len: u32,
  owner: P,
) -> (IoResult<usize>, P) {
  // The kernel reads the entry until the completion, so the state lives in a
  // pooled cell; its address buffer stays empty because no destination is sent.
  let cell = OpPool::lend(
    &SEND_POOL,
    SendState {
      addr: SockAddrBuf::empty(),
      iov: WSABUF {
        len,
        buf: ptr.cast_mut(),
      },
    },
  );
  let base = cell.ptr();
  let (key, ov) = driver.alloc_slot(KIND_UDP_SEND, 0);
  let mut sent = 0u32;
  // SAFETY: `iov` names `len` readable bytes kept alive by the owner, and `ov`
  // is the inline overlay of the slot just allocated.
  let res = unsafe { WSASend(raw, &raw const (*base).iov, 1, &raw mut sent, 0, ov, None) };
  let outcome = if res == 0 {
    Ok(sent as usize)
  } else {
    Err(wsa_last_error())
  };
  let state = submit_sock_state(driver, key, outcome, sock.skip_iocp_on_success());
  let (res, (cell, owner)) = await_sock_ov(driver, sock.raw_handle(), state, (cell, owner)).await;
  drop(cell);
  (res, owner)
}

/// Sends one datagram without a destination on a connected socket.
pub(super) fn send_connected_raw(
  raw: SOCKET,
  ptr: *const u8,
  len: usize,
) -> Option<IoResult<usize>> {
  let len = len.min(i32::MAX as usize) as i32;
  try_call(|| {
    // SAFETY: `ptr` names `len` readable bytes owned by the caller and `raw` is
    // a live connected datagram socket this loop owns.
    let res = unsafe { send(raw, ptr, len, 0) };
    if res < 0 {
      Err(wsa_last_error())
    } else {
      Ok(res as usize)
    }
  })
}

/// Message state the kernel reads for one coalesced datagram.
struct SendMsgState {
  /// Destination address the header reads.
  addr: SockAddrBuf,
  /// Single readable entry the header reads.
  iov: WSABUF,
  /// Ancillary data carrying the segment size, when the send coalesces.
  ctrl: [u64; CTRL_WORD_CNT],
  /// Header `WSASendMsg` reads.
  msg: WSAMSG,
}

/// Submits one overlapped `WSASendMsg` and awaits its completion.
async fn send_msg_overlapped<P: 'static>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  fun: WsaSendMsgFn,
  win: SendWindow,
  owner: P,
) -> (IoResult<usize>, P) {
  // The header keeps naming the destination, entry and ancillary buffers until
  // the completion, so the state lives in a pooled cell.
  let cell = OpPool::lend(
    &SEND_MSG_POOL,
    SendMsgState {
      addr: SockAddrBuf::from_addr(win.addr),
      iov: WSABUF {
        len: win.len,
        buf: win.ptr.cast_mut(),
      },
      ctrl: [0; CTRL_WORD_CNT],
      msg: WSAMSG::default(),
    },
  );
  let base = cell.ptr();
  let ctrl_len = match win.seg {
    Some(seg_size) => {
      // SAFETY: `base` addresses the pooled state, whose cell never moves, so
      // the control buffer it names stays writable until the completion.
      unsafe {
        put_u32_cmsg(
          &mut (*base).ctrl,
          IPPROTO_UDP,
          UDP_SEND_MSG_SIZE,
          u32::from(seg_size),
        )
      }
    }
    None => 0,
  };
  // SAFETY: `base` still addresses the live pooled state, so every pointer the
  // header stores stays valid until the completion.
  unsafe {
    (*base).msg = WSAMSG {
      name: (*base).addr.as_ptr().cast_mut(),
      namelen: (*base).addr.len(),
      lpBuffers: &raw mut (*base).iov,
      dwBufferCount: 1,
      Control: WSABUF {
        len: ctrl_len as u32,
        buf: if ctrl_len == 0 {
          ptr::null_mut()
        } else {
          (*base).ctrl.as_mut_ptr().cast()
        },
      },
      dwFlags: 0,
    };
  }
  let (key, ov) = driver.alloc_slot(KIND_UDP_SEND, 0);
  let mut sent = 0u32;
  // SAFETY: the header names one readable window kept alive by the owner and
  // one control buffer of the pooled state, and `ov` is the inline overlay of
  // the slot just allocated.
  let res = unsafe { fun(raw, &raw const (*base).msg, 0, &raw mut sent, ov, None) };
  let outcome = if res == 0 {
    Ok(sent as usize)
  } else {
    Err(wsa_last_error())
  };
  let state = submit_sock_state(driver, key, outcome, sock.skip_iocp_on_success());
  let (res, (cell, owner)) = await_sock_ov(driver, sock.raw_handle(), state, (cell, owner)).await;
  drop(cell);
  (res, owner)
}

/// Sends one window of `buf` as a plain datagram.
pub(super) async fn send_window<B: IoBuf>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  buf: B,
  range: WindowRange,
) -> BufResult<usize, B> {
  let (raw_buf, ptr, _total) = buf.into_raw();
  let guard = guard_new::<IoBufOwner<B>>(raw_buf);
  // SAFETY: `off + len` never exceeds the initialized prefix, which every
  // caller guarantees through the window geometry.
  let data = unsafe { ptr.add(range.off) };
  let win = SendWindow {
    addr: range.addr,
    ptr: data,
    len: range.len.min(u32::MAX as usize) as u32,
    seg: None,
  };
  let (res, owner) = send_overlapped(driver, sock, raw, win, guard).await;
  (res, guard_restore::<IoBufOwner<B>>(owner))
}

/// Sends one window of `buf` through `WSASendMsg`, optionally coalesced.
pub(super) async fn send_msg_window<B: IoBuf>(
  driver: &WinDriver,
  sock: &WinSock,
  raw: SOCKET,
  fun: WsaSendMsgFn,
  buf: B,
  range: WindowRange,
) -> BufResult<usize, B> {
  let (raw_buf, ptr, _total) = buf.into_raw();
  let guard = guard_new::<IoBufOwner<B>>(raw_buf);
  // SAFETY: `off + len` never exceeds the initialized prefix, which every
  // caller guarantees through the window geometry.
  let data = unsafe { ptr.add(range.off) };
  let win = SendWindow {
    addr: range.addr,
    ptr: data,
    len: range.len.min(u32::MAX as usize) as u32,
    seg: range.seg,
  };
  let (res, owner) = send_msg_overlapped(driver, sock, raw, fun, win, guard).await;
  (res, guard_restore::<IoBufOwner<B>>(owner))
}
