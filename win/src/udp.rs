#![cfg(all(target_os = "windows", feature = "udp"))]

//! Windows UDP primitives on top of overlapped Winsock.
//!
//! Two paths serve the same datagram handles. The asynchronous path submits one
//! `WSARecvFrom` / `WSASendTo` (or `WSARecvMsg` / `WSASendMsg` when ancillary
//! data is needed) that overlays the loop's slot table and parks the task until
//! the completion port reports it. The non-blocking path issues one `recvfrom`,
//! `sendto` or `WSARecvMsg` call and returns at once, so a reactor can drain a
//! burst without paying a wake-up per datagram.
//!
//! Windows 10 and 11 carry the two offloads of the portable contract under the
//! `IPPROTO_UDP` socket options: `UDP_SEND_MSG_SIZE` (USO, the send-side segment
//! size) and `UDP_RECV_MAX_COALESCED_SIZE` (URO, receive-side coalescing). The
//! kernel reports a coalesced segment size through `UDP_COALESCED_INFO` and the
//! traffic-class byte through `IP_TOS` or `IPV6_TCLASS`, both inside the
//! `WSAMSG` control buffer. A socket whose provider rejects an offload quietly
//! keeps working, because every such send falls back to one datagram per
//! segment through the plain `WSASendTo` path.
//!
//! Ancillary data is decoded by a bounds-checked walk instead of the C macros:
//! a short or corrupt control buffer ends the walk without ever reading outside
//! the bytes the kernel filled.

use std::{
  cell::RefCell,
  future::Future,
  io,
  mem::{align_of, size_of},
  net::{Ipv4Addr, SocketAddr, SocketAddrV4},
  ptr,
  rc::Rc,
};

use hio_slab::RawGuard;
use hio_trait::{
  BufResult, Domain, IoBuf, IoBufMut, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, UdpBatch,
  UdpBatchMut, UdpDriver, UdpPktMeta,
  net_ext::{GSO_MAX_PAYLOAD_V4, GSO_MAX_PAYLOAD_V6, max_gso_payload},
  text::TXT_SEG_ZERO,
};
use windows_sys::Win32::{
  Foundation::{ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED},
  Networking::WinSock::{
    CMSGHDR, IP_DONTFRAGMENT, IP_TOS, IP_TTL, IPPROTO_IP, IPPROTO_IPV6, IPPROTO_UDP, IPV6_DONTFRAG,
    IPV6_TCLASS, IPV6_UNICAST_HOPS, IPV6_V6ONLY, MSG_TRUNC, SOCKADDR_STORAGE, SOCKET,
    UDP_COALESCED_INFO, UDP_RECV_MAX_COALESCED_SIZE, UDP_SEND_MSG_SIZE, WSABUF, WSAEINVAL,
    WSAENOPROTOOPT, WSAEOPNOTSUPP, WSAEWOULDBLOCK, WSAMSG, WSARecvFrom, WSASend, WSASendTo, bind,
    connect, getsockname, getsockopt, recvfrom, send, sendto,
  },
};

use crate::{
  iocp::WinDriver,
  net::{
    SockAddrBuf, WinSock, WsaRecvMsgFn, WsaSendMsgFn, await_sock_ov, normalize_sock_err,
    set_sock_opt_int, sock_name, sock_target, submit_sock_state, wsa_last_error,
  },
  op_pool::OpPool,
  raw_guard::{IoBufOwner, guard_new, guard_restore},
};

/// Datagrams moved by one batched system call.
const BATCH_MAX: usize = 64;

/// 64-bit words reserved for the ancillary data of one message.
const CTRL_WORD_CNT: usize = 8;

/// Bytes reserved for the ancillary data of one message.
const CTRL_BYTE_CNT: usize = CTRL_WORD_CNT * size_of::<u64>();

/// Alignment Windows keeps between ancillary messages.
///
/// `WSA_CMSGDATA_ALIGN` rounds to `MAX_NATURAL_ALIGNMENT`, which is eight bytes
/// on every Windows target, including the 32-bit ones whose `CMSGHDR` is only
/// four-byte aligned.
const CTRL_ALIGN: usize = size_of::<u64>();

/// Bytes from the start of one control message to its payload.
///
/// `WSA_CMSG_DATA` adds the data-aligned header size to the header address, and
/// that aligned size is sixteen on both pointer widths.
const CTRL_DATA_OFF: usize = ctrl_align(size_of::<CMSGHDR>());

/// Largest number of segments one coalesced send may carry.
///
/// Windows accepts at most 512 segments in one `WSASendMsg`, so this bounds a
/// send window rather than the payload size of one segment.
const GSO_MAX_SEG_CNT: usize = 512;

/// Bits of the traffic-class byte that carry the ECN code point.
const ECN_MASK: u8 = 0x03;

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

/// Metadata of a batch slot the kernel did not fill.
const META_ZERO: UdpPktMeta = UdpPktMeta {
  addr: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)),
  len: 0,
  gso_seg: 0,
  ecn: 0,
  truncated: false,
};

// The kernel aligns the payload of one control message to the natural
// alignment, and a message header never needs more than that.
const _: () = assert!(align_of::<CMSGHDR>() <= CTRL_ALIGN);
const _: () = assert!(CTRL_DATA_OFF >= size_of::<CMSGHDR>());
const _: () = assert!(CTRL_DATA_OFF == 2 * size_of::<u64>());
const _: () = assert!(CTRL_BYTE_CNT >= cmsg_space(size_of::<u32>()));
const _: () = assert!(align_of::<[u64; CTRL_WORD_CNT]>() >= align_of::<CMSGHDR>());

/// Rounds `len` up to the alignment Windows steps by between messages.
///
/// This is `WSA_CMSGHDR_ALIGN`, which follows the header's own alignment: four
/// bytes on a 32-bit target and eight on a 64-bit one.
const fn cmsg_align(len: usize) -> usize {
  (len + align_of::<CMSGHDR>() - 1) & !(align_of::<CMSGHDR>() - 1)
}

/// Rounds `len` up to the alignment of the payload area.
///
/// This is `WSA_CMSGDATA_ALIGN`, which always follows the natural eight-byte
/// alignment even when the header itself is only four-byte aligned.
const fn ctrl_align(len: usize) -> usize {
  (len + CTRL_ALIGN - 1) & !(CTRL_ALIGN - 1)
}

/// Byte length `WSA_CMSG_LEN` reports for a payload of `payload` bytes.
const fn cmsg_len(payload: usize) -> usize {
  CTRL_DATA_OFF + payload
}

/// Bytes one whole control message occupies, header and payload included.
///
/// The value is the message length rounded to [`CTRL_ALIGN`]. Windows' own
/// `WSA_CMSG_SPACE` rounds the header and payload together before aligning,
/// which under-reports a four-byte payload on a 32-bit target, so a buffer
/// sized from the message length is used instead.
const fn cmsg_space(payload: usize) -> usize {
  ctrl_align(cmsg_len(payload))
}

/// Writes one `u32` ancillary message at the start of `ctrl`.
///
/// Returns the number of control bytes the kernel must be told about, which is
/// the value `WSA_CMSG_SPACE` reports for a four-byte payload.
///
/// The fixed [`CTRL_WORD_CNT`]-word array makes the capacity a compile-time
/// guarantee: `CTRL_BYTE_CNT >= cmsg_space(size_of::<u32>())`.
fn put_u32_cmsg(ctrl: &mut [u64; CTRL_WORD_CNT], level: i32, kind: i32, val: u32) -> usize {
  let hdr = ctrl.as_mut_ptr().cast::<CMSGHDR>();
  // SAFETY: `ctrl` is word aligned and at least `cmsg_space(size_of::<u32>())`
  // bytes long, so one header plus its unaligned payload fits inside it.
  unsafe {
    hdr.write(CMSGHDR {
      cmsg_len: cmsg_len(size_of::<u32>()),
      cmsg_level: level,
      cmsg_type: kind,
    });
    hdr
      .cast::<u8>()
      .add(CTRL_DATA_OFF)
      .cast::<u32>()
      .write_unaligned(val);
  }
  cmsg_space(size_of::<u32>())
}

/// Whether `err` reports that the provider rejected the segmentation offload.
///
/// The check covers both Winsock synchronous codes (`WSAEINVAL`,
/// `WSAENOPROTOOPT`, `WSAEOPNOTSUPP`) and the Win32 completion codes an IOCP
/// reports for the same rejection (`ERROR_INVALID_PARAMETER`,
/// `ERROR_NOT_SUPPORTED`).
fn is_gso_err(err: &IoError) -> bool {
  matches!(
    err.raw_os_error(),
    Some(code)
      if code == WSAEINVAL
        || code == WSAENOPROTOOPT
        || code == WSAEOPNOTSUPP
        || code == ERROR_INVALID_PARAMETER as i32
        || code == ERROR_NOT_SUPPORTED as i32
  )
}

/// Reads the coalescing segment size of one ancillary payload.
fn read_gso(data: *const u8, payload: usize) -> u16 {
  if payload >= size_of::<u32>() {
    // SAFETY: the payload holds at least one `u32`, and ancillary data is only
    // byte aligned, so the read must be unaligned.
    let val = unsafe { data.cast::<u32>().read_unaligned() };
    return val.min(u32::from(u16::MAX)) as u16;
  }
  if payload >= size_of::<u16>() {
    // SAFETY: the payload holds at least one `u16`, read unaligned.
    return unsafe { data.cast::<u16>().read_unaligned() };
  }
  0
}

/// Reads the ECN bits of one traffic-class ancillary payload.
fn read_ecn(data: *const u8, payload: usize) -> u8 {
  if payload >= size_of::<i32>() {
    // SAFETY: the payload holds at least one `i32`, read unaligned.
    return (unsafe { data.cast::<i32>().read_unaligned() } as u8) & ECN_MASK;
  }
  if payload >= 1 {
    // SAFETY: the payload holds at least one byte.
    return unsafe { *data } & ECN_MASK;
  }
  0
}

/// Reads the coalescing segment size and the ECN bits of one received message.
///
/// Absent ancillary messages report zero, and a truncated or corrupt message
/// ends the walk instead of reading outside the control buffer.
fn decode_ctrl(msg: &WSAMSG) -> (u16, u8) {
  let mut gso_seg = 0u16;
  let mut ecn = 0u8;
  // The kernel reports how much of the offered capacity it used, and clamping
  // that report to the capacity keeps a bogus length from reaching outside the
  // buffer this crate handed out.
  let total = (msg.Control.len as usize).min(CTRL_BYTE_CNT);
  let base = msg.Control.buf.cast_const();
  if base.is_null() {
    return (gso_seg, ecn);
  }
  let mut off = 0usize;
  while off.saturating_add(CTRL_DATA_OFF) <= total {
    // SAFETY: the bound above proves a whole header lies inside the control
    // buffer, and ancillary data is only byte aligned.
    let hdr = unsafe { base.add(off).cast::<CMSGHDR>().read_unaligned() };
    let len = hdr.cmsg_len;
    // A truncated or malformed message must never hand out a payload range that
    // reaches past the bytes the kernel filled.
    if len < CTRL_DATA_OFF || off.saturating_add(len) > total {
      break;
    }
    // SAFETY: the bound above proves the whole message, header included, lies
    // inside the control buffer, so its payload is readable.
    let data = unsafe { base.add(off + CTRL_DATA_OFF) };
    let payload = len - CTRL_DATA_OFF;
    match (hdr.cmsg_level, hdr.cmsg_type) {
      (IPPROTO_UDP, kind) if kind == UDP_COALESCED_INFO as i32 => {
        gso_seg = read_gso(data, payload);
      }
      (IPPROTO_IP, IP_TOS) | (IPPROTO_IPV6, IPV6_TCLASS) => {
        ecn = read_ecn(data, payload);
      }
      _ => {}
    }
    let step = cmsg_align(len);
    if step == 0 {
      break;
    }
    off = off.saturating_add(step);
  }
  (gso_seg, ecn)
}

/// Reads one `u32` socket option of `sock`.
fn get_sock_opt_u32(sock: SOCKET, level: i32, opt: i32) -> IoResult<u32> {
  let mut val = 0u32;
  let mut len = size_of::<u32>() as i32;
  // SAFETY: `val` is one writable `u32` of the stated length, and `sock` is a
  // live datagram socket this loop owns.
  let res = unsafe { getsockopt(sock, level, opt, (&raw mut val).cast::<u8>(), &raw mut len) };
  if res != 0 {
    Err(wsa_last_error())
  } else {
    Ok(val)
  }
}

/// Whether `sock` accepts a send-side segment size.
///
/// Reading the option back succeeds exactly when the provider implements USO,
/// so this is the cheapest support probe Windows offers.
fn uso_supported(sock: SOCKET) -> bool {
  get_sock_opt_u32(sock, IPPROTO_UDP, UDP_SEND_MSG_SIZE).is_ok()
}

/// Runs one non-blocking Winsock call until it answers or reports `WouldBlock`.
///
/// `None` comes back strictly when the kernel has nothing to do; every other
/// outcome, including a real error, is reported as `Some`.
fn try_call<T>(mut call: impl FnMut() -> IoResult<T>) -> Option<IoResult<T>> {
  loop {
    match call() {
      Ok(val) => return Some(Ok(val)),
      Err(err) if err.raw_os_error() == Some(WSAEWOULDBLOCK) => return None,
      Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
      Err(err) => return Some(Err(err)),
    }
  }
}

/// Receives one datagram without waiting.
///
/// `ptr` must name `cap` writable bytes owned by the caller. `None` is returned
/// strictly when the socket is empty.
fn recv_from_raw(raw: SOCKET, ptr: *mut u8, cap: usize) -> Option<IoResult<(usize, SocketAddr)>> {
  let len = cap.min(i32::MAX as usize) as i32;
  try_call(|| {
    let mut sa = SockAddrBuf::empty();
    // SAFETY: `ptr` names `len` writable bytes owned by the caller, and `sa`
    // owns one address buffer that reports its capacity, so the kernel writes
    // at most one address into it.
    let res = unsafe { recvfrom(raw, ptr, len, 0, sa.as_mut_ptr(), sa.len_mut()) };
    if res < 0 {
      return Err(wsa_last_error());
    }
    Ok((res as usize, sa.to_addr()?))
  })
}

/// Receives one datagram together with its ancillary metadata.
///
/// `ptr` must name `cap` writable bytes owned by the caller. `None` is returned
/// strictly when the socket is empty.
fn recv_msg_raw(
  fun: WsaRecvMsgFn,
  raw: SOCKET,
  ptr: *mut u8,
  cap: usize,
) -> Option<IoResult<(usize, UdpPktMeta)>> {
  try_call(|| recv_msg_once(fun, raw, ptr, cap))
}

/// Issues one non-blocking `WSARecvMsg` and decodes its metadata.
fn recv_msg_once(
  fun: WsaRecvMsgFn,
  raw: SOCKET,
  ptr: *mut u8,
  cap: usize,
) -> IoResult<(usize, UdpPktMeta)> {
  let mut name = SockAddrBuf::empty();
  let mut iov = WSABUF {
    len: cap.min(u32::MAX as usize) as u32,
    buf: ptr,
  };
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let mut msg = WSAMSG {
    name: name.as_mut_ptr(),
    namelen: size_of::<SOCKADDR_STORAGE>() as i32,
    lpBuffers: &raw mut iov,
    dwBufferCount: 1,
    Control: WSABUF {
      len: CTRL_BYTE_CNT as u32,
      buf: ctrl.as_mut_ptr().cast(),
    },
    dwFlags: 0,
  };
  let mut got = 0u32;
  // SAFETY: every pointer inside `msg` names one live local of this frame, and
  // a null overlapped pointer asks for the synchronous form of the call.
  let res = unsafe { fun(raw, &raw mut msg, &raw mut got, ptr::null_mut(), None) };
  if res != 0 {
    return Err(wsa_last_error());
  }
  let len = (got as usize).min(cap);
  let addr = SockAddrBuf::decode_raw(name.as_ptr(), msg.namelen)?;
  let (gso_seg, ecn) = decode_ctrl(&msg);
  Ok((
    len,
    UdpPktMeta {
      addr,
      len,
      gso_seg,
      ecn,
      truncated: msg.dwFlags & MSG_TRUNC != 0,
    },
  ))
}

/// Receives one batch slot through the message form when it is available.
fn recv_slot_raw(
  fun: Option<WsaRecvMsgFn>,
  raw: SOCKET,
  ptr: *mut u8,
  cap: usize,
) -> Option<IoResult<(usize, UdpPktMeta)>> {
  match fun {
    Some(fun) => recv_msg_raw(fun, raw, ptr, cap),
    None => recv_from_raw(raw, ptr, cap).map(|res| {
      res.map(|(len, addr)| {
        (
          len,
          UdpPktMeta {
            addr,
            len,
            gso_seg: 0,
            ecn: 0,
            truncated: false,
          },
        )
      })
    }),
  }
}

/// Receives up to [`BATCH_MAX`] datagrams without waiting.
///
/// The drain stops at the first empty slot or real error; datagrams already
/// received before that stay counted, mirroring one `recvmmsg` call.
fn recv_batch_raw(
  raw: SOCKET,
  fun: Option<WsaRecvMsgFn>,
  slice_li: &[IoSliceMutRaw],
  meta_li: &mut [UdpPktMeta],
) -> Option<IoResult<usize>> {
  let cnt = slice_li.len().min(meta_li.len());
  let mut got = 0usize;
  while got < cnt {
    let slot = slice_li[got];
    match recv_slot_raw(fun, raw, slot.ptr, slot.len) {
      Some(Ok((_, meta))) => {
        meta_li[got] = meta;
        got += 1;
      }
      Some(Err(err)) => {
        return if got == 0 {
          Some(Err(err))
        } else {
          Some(Ok(got))
        };
      }
      None => return if got == 0 { None } else { Some(Ok(got)) },
    }
  }
  Some(Ok(got))
}

/// Sends one datagram without waiting.
///
/// `ptr` must name `len` readable bytes owned by the caller. `None` is returned
/// strictly when the send buffer is full.
fn send_to_raw(
  raw: SOCKET,
  ptr: *const u8,
  len: usize,
  sa: &SockAddrBuf,
) -> Option<IoResult<usize>> {
  let len = len.min(i32::MAX as usize) as i32;
  try_call(|| {
    // SAFETY: `ptr` names `len` readable bytes owned by the caller, and `sa`
    // owns the destination bytes together with their exact length.
    let res = unsafe { sendto(raw, ptr, len, 0, sa.as_ptr(), sa.len()) };
    if res < 0 {
      Err(wsa_last_error())
    } else {
      Ok(res as usize)
    }
  })
}

/// Sends up to [`BATCH_MAX`] datagrams without waiting.
///
/// A single destination address broadcasts every packet to it; otherwise the
/// addresses pair one to one with the packets. The count reports accepted
/// datagrams, not bytes.
fn send_batch_raw(
  raw: SOCKET,
  pkt_li: &[IoSliceRaw],
  addr_li: &[SocketAddr],
) -> Option<IoResult<usize>> {
  let broadcast = addr_li.len() == 1;
  let cnt = if broadcast {
    pkt_li.len()
  } else {
    pkt_li.len().min(addr_li.len())
  }
  .min(BATCH_MAX);
  if cnt == 0 {
    return Some(Ok(0));
  }
  let first = SockAddrBuf::from_addr(addr_li[0]);
  let mut sent = 0usize;
  for (slot, pkt) in pkt_li.iter().take(cnt).enumerate() {
    let owned;
    let sa = if broadcast {
      &first
    } else {
      owned = SockAddrBuf::from_addr(addr_li[slot]);
      &owned
    };
    match send_to_raw(raw, pkt.ptr, pkt.len, sa) {
      Some(Ok(_)) => sent += 1,
      Some(Err(err)) => {
        return if sent == 0 {
          Some(Err(err))
        } else {
          Some(Ok(sent))
        };
      }
      None => return if sent == 0 { None } else { Some(Ok(sent)) },
    }
  }
  Some(Ok(sent))
}

/// Sums the payload lengths of the first `cnt` segments of a coalesced send.
fn batch_byte_cnt(seg_li: &[&[u8]], cnt: usize) -> usize {
  seg_li.iter().take(cnt).map(|seg| seg.len()).sum()
}

/// Guard that restores a decomposed send batch when it is orphaned.
type BatchRawGuard<B> = hio_slab::RawGuard<<B as UdpBatch>::Raw, fn(<B as UdpBatch>::Raw)>;

/// Guard that restores a decomposed receive batch when it is orphaned.
type BatchMutRawGuard<B> = hio_slab::RawGuard<<B as UdpBatchMut>::Raw, fn(<B as UdpBatchMut>::Raw)>;

/// Drop callback of one send batch.
#[inline]
fn batch_drop<B: UdpBatch>(raw: B::Raw) {
  // SAFETY: the token comes from one un-restored `into_raw_batch` call and this
  // drop is its only restore.
  drop(unsafe { B::from_raw_batch(raw) });
}

/// Drop callback of one receive batch.
#[inline]
fn batch_mut_drop<B: UdpBatchMut>(raw: B::Raw) {
  // SAFETY: the token comes from one un-restored `into_raw_mut_batch` call and
  // this drop is its only restore.
  drop(unsafe { B::from_raw_mut_batch(raw) });
}

/// Wraps one un-restored send-batch token.
#[inline]
fn batch_guard_new<B: UdpBatch>(raw: B::Raw) -> BatchRawGuard<B> {
  RawGuard::new(raw, batch_drop::<B> as fn(B::Raw))
}

/// Wraps one un-restored receive-batch token.
#[inline]
fn batch_mut_guard_new<B: UdpBatchMut>(raw: B::Raw) -> BatchMutRawGuard<B> {
  RawGuard::new(raw, batch_mut_drop::<B> as fn(B::Raw))
}

/// Rebuilds a send batch and disarms its guard.
#[inline]
fn batch_guard_restore<B: UdpBatch>(guard: BatchRawGuard<B>) -> B {
  // SAFETY: the token comes from one un-restored `into_raw_batch` call and this
  // rebuild is its only restore.
  unsafe { B::from_raw_batch(guard.disarm()) }
}

/// Rebuilds a receive batch and disarms its guard.
#[inline]
fn batch_mut_guard_restore<B: UdpBatchMut>(guard: BatchMutRawGuard<B>) -> B {
  // SAFETY: the token comes from one un-restored `into_raw_mut_batch` call and
  // this rebuild is its only restore.
  unsafe { B::from_raw_mut_batch(guard.disarm()) }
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
    let (gso_seg, ecn) = if self.with_ctrl {
      decode_ctrl(&self.msg)
    } else {
      (0, 0)
    };
    Ok((
      len,
      UdpPktMeta {
        addr,
        len,
        gso_seg,
        ecn,
        // `WSARecvMsg` reports a datagram the buffer could not hold with
        // `MSG_TRUNC` in the message flags.
        truncated: self.msg.dwFlags & MSG_TRUNC != 0,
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
async fn recv_overlapped<P: 'static>(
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
struct SendWindow {
  /// Destination address.
  addr: SocketAddr,
  /// Readable data.
  ptr: *const u8,
  /// Readable length.
  len: u32,
  /// Segment size, when the window travels coalesced.
  seg: Option<u16>,
}

/// One window of an owned send buffer, before its base address is known.
struct WindowRange {
  /// Destination address.
  addr: SocketAddr,
  /// Offset of the window inside the buffer.
  off: usize,
  /// Length of the window.
  len: usize,
  /// Segment size, when the window travels coalesced.
  seg: Option<u16>,
}

/// Submits one overlapped `WSASendTo` and awaits its completion.
async fn send_overlapped<P: 'static>(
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
async fn send_connected_overlapped<P: 'static>(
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
fn send_connected_raw(raw: SOCKET, ptr: *const u8, len: usize) -> Option<IoResult<usize>> {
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
async fn send_window<B: IoBuf>(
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
async fn send_msg_window<B: IoBuf>(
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

/// Treats a socket option the provider does not implement as a no-op.
///
/// The tuning methods describe capabilities a backend may accept and then
/// ignore, so a provider without the option keeps its current behaviour. Every
/// other failure, including a foreign or closed handle, still reaches the
/// caller unchanged.
fn ignore_opt_unsupported(res: IoResult<()>) -> IoResult<()> {
  match res {
    Err(err)
      if matches!(
        err.raw_os_error(),
        Some(WSAENOPROTOOPT | WSAEINVAL | WSAEOPNOTSUPP)
      ) =>
    {
      Ok(())
    }
    other => other,
  }
}

impl WinDriver {
  /// Sends `seg_li` as separate datagrams after segmentation offload failed.
  ///
  /// The kernel's accepted datagram count is converted back to the payload byte
  /// count the caller of [`UdpDriver::try_send_gso`] expects.
  fn gso_batch_fallback(
    &self,
    sock: &WinSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
  ) -> Option<IoResult<usize>> {
    match self.try_send_batch(sock, seg_li, &[addr]) {
      Some(Ok(cnt)) => Some(Ok(batch_byte_cnt(seg_li, cnt))),
      other => other,
    }
  }
}

impl UdpDriver for WinDriver {
  fn udp_bind(&self, sock: &WinSock, addr: SocketAddr) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `raw` is a live socket descriptor this loop owns.
    let res = unsafe { bind(raw, sa.as_ptr(), sa.len()) };
    if res != 0 {
      return Err(normalize_sock_err(wsa_last_error()));
    }
    sock.mark_bound();
    Ok(())
  }

  fn udp_connect(&self, sock: &WinSock, addr: SocketAddr) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let sa = SockAddrBuf::from_addr(addr);
    // SAFETY: `sa` owns the address bytes and reports their exact length, and
    // `raw` is a live socket descriptor this loop owns.
    let res = unsafe { connect(raw, sa.as_ptr(), sa.len()) };
    if res != 0 {
      return Err(normalize_sock_err(wsa_last_error()));
    }
    sock.mark_bound();
    Ok(())
  }

  fn udp_local_addr(&self, sock: &WinSock) -> IoResult<SocketAddr> {
    let raw = sock_target(self, sock)?;
    sock_name(raw, getsockname)
  }

  fn set_gro(&self, sock: &WinSock, enabled: bool) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    let val = if enabled { i32::from(u16::MAX) } else { 0 };
    ignore_opt_unsupported(set_sock_opt_int(
      raw,
      IPPROTO_UDP,
      UDP_RECV_MAX_COALESCED_SIZE,
      val,
    ))
  }

  fn gso_max_seg(&self, sock: &WinSock) -> u16 {
    let Ok(raw) = sock_target(self, sock) else {
      return 1;
    };
    // Reading the option back succeeds exactly when the provider implements
    // send-side segmentation offload.
    if !uso_supported(raw) {
      return 1;
    }
    // The contract reports the payload bytes of one segment, not a segment
    // count, so a socket advertises its whole per-packet payload budget.
    match sock.domain() {
      Domain::V4 => GSO_MAX_PAYLOAD_V4,
      Domain::V6 => GSO_MAX_PAYLOAD_V6,
    }
  }

  fn set_tos_ecn(&self, sock: &WinSock, tos: u8) -> IoResult<()> {
    let raw = sock_target(self, sock)?;
    match sock.domain() {
      Domain::V4 => {
        ignore_opt_unsupported(set_sock_opt_int(raw, IPPROTO_IP, IP_TOS, i32::from(tos)))
      }
      Domain::V6 => {
        ignore_opt_unsupported(set_sock_opt_int(
          raw,
          IPPROTO_IPV6,
          IPV6_TCLASS,
          i32::from(tos),
        ))?;
        // A dual-stack socket routes v4-mapped peers through the IPv4 option
        // too; a v6-only socket rejects it, which is why this is best effort.
        let _ = ignore_opt_unsupported(set_sock_opt_int(raw, IPPROTO_IP, IP_TOS, i32::from(tos)));
        Ok(())
      }
    }
  }

  fn set_ttl(&self, sock: &WinSock, ttl: u32) -> IoResult<()> {
    if !(1..=255).contains(&ttl) {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        "socket option value out of range",
      )));
    }
    let raw = sock_target(self, sock)?;
    let val = ttl as i32;
    match sock.domain() {
      Domain::V4 => set_sock_opt_int(raw, IPPROTO_IP, IP_TTL, val),
      Domain::V6 => set_sock_opt_int(raw, IPPROTO_IPV6, IPV6_UNICAST_HOPS, val),
    }
  }

  fn dont_frag_ok(&self, sock: &WinSock) -> bool {
    let Ok(raw) = sock_target(self, sock) else {
      return false;
    };
    let v4_ok = || get_sock_opt_u32(raw, IPPROTO_IP, IP_DONTFRAGMENT).is_ok_and(|val| val != 0);
    match sock.domain() {
      Domain::V4 => v4_ok(),
      Domain::V6 => {
        let dual_stack = get_sock_opt_u32(raw, IPPROTO_IPV6, IPV6_V6ONLY).is_ok_and(|val| val == 0);
        let v6_ok = get_sock_opt_u32(raw, IPPROTO_IPV6, IPV6_DONTFRAG).is_ok_and(|val| val != 0);
        v6_ok && (!dual_stack || v4_ok())
      }
    }
  }

  fn udp_recv_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let cap = buf.buf_cap();
      let (raw_buf, ptr, _cap) = buf.into_raw_mut();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      // The address-only form discards the metadata, so it never pays for the
      // control buffer of the message call.
      let (res, owner) = recv_overlapped(self, sock, raw, (ptr, cap), None, guard).await;
      let mut buf = guard_restore::<IoBufOwner<B>>(owner);
      match res {
        // A zero-length result is a valid empty datagram, so the address is
        // still decoded instead of being treated as end of stream.
        Ok((len, meta)) => {
          // SAFETY: the kernel initialized exactly `len` bytes of the offered
          // capacity, and `len` cannot exceed it.
          unsafe { buf.set_len(len) };
          (Ok((len, meta.addr)), buf)
        }
        Err(err) => (Err(err), buf),
      }
    }
  }

  fn udp_recv_meta_from<'a, B: IoBufMut>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
  ) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let cap = buf.buf_cap();
      let (raw_buf, ptr, _cap) = buf.into_raw_mut();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      let fun = self
        .inner()
        .borrow_mut()
        .wsa_ext
        .wsa_recv_msg(raw, sock.domain())
        .ok();
      let (res, owner) = recv_overlapped(self, sock, raw, (ptr, cap), fun, guard).await;
      let mut buf = guard_restore::<IoBufOwner<B>>(owner);
      match res {
        Ok((len, meta)) => {
          // SAFETY: the kernel initialized exactly `len` bytes of the offered
          // capacity, and `len` cannot exceed it.
          unsafe { buf.set_len(len) };
          (Ok(meta), buf)
        }
        Err(err) => (Err(err), buf),
      }
    }
  }

  fn udp_send_to<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
    addr: SocketAddr,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      let len = buf.buf_len().min(u32::MAX as usize) as u32;
      let (raw_buf, ptr, _len) = buf.into_raw();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      // A zero-length buffer still sends one empty datagram, which UDP allows,
      // so an empty payload is never skipped here.
      let win = SendWindow {
        addr,
        ptr,
        len,
        seg: None,
      };
      let (res, owner) = send_overlapped(self, sock, raw, win, guard).await;
      (res, guard_restore::<IoBufOwner<B>>(owner))
    }
  }

  fn udp_send_connected<'a, B: IoBuf>(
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
      let len = buf.buf_len().min(u32::MAX as usize) as u32;
      let (raw_buf, ptr, _len) = buf.into_raw();
      let guard = guard_new::<IoBufOwner<B>>(raw_buf);
      let (res, owner) = send_connected_overlapped(self, sock, raw, ptr, len, guard).await;
      (res, guard_restore::<IoBufOwner<B>>(owner))
    }
  }

  fn try_send_connected(&self, sock: &WinSock, buf: &[u8]) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    send_connected_raw(raw, buf.as_ptr(), buf.len())
  }

  fn udp_recv_batch<'a, B: UdpBatchMut>(
    &'a self,
    sock: &'a WinSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), batch),
      };
      let want = batch.batch_len().min(BATCH_MAX);
      if want == 0 {
        return (Ok(0), batch);
      }
      let mut slice_li = [IoSliceMutRaw::EMPTY; BATCH_MAX];
      let mut meta_li = [META_ZERO; BATCH_MAX];
      let (raw_token, cnt) = batch.into_raw_mut_batch(&mut slice_li[..want]);
      let guard = batch_mut_guard_new::<B>(raw_token);
      if cnt == 0 {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        return (Ok(0), batch_mut_guard_restore::<B>(guard));
      }
      let fun = self
        .inner()
        .borrow_mut()
        .wsa_ext
        .wsa_recv_msg(raw, sock.domain())
        .ok();
      // The burst is often already queued, so one non-blocking pass avoids a
      // trip through the completion port entirely.
      if let Some(res) = recv_batch_raw(raw, fun, &slice_li[..cnt], &mut meta_li[..cnt]) {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let mut batch = batch_mut_guard_restore::<B>(guard);
        return match res {
          Ok(n) => {
            // SAFETY: `n` datagrams were written into the first `n` slots, and
            // their reported lengths cannot exceed the capacities offered.
            unsafe { batch.set_batch_len(&meta_li[..n]) };
            (Ok(n), batch)
          }
          Err(err) => (Err(err), batch),
        };
      }
      let (res, owner) = recv_overlapped(
        self,
        sock,
        raw,
        (slice_li[0].ptr, slice_li[0].len),
        fun,
        guard,
      )
      .await;
      match res {
        Ok((_len, meta)) => {
          meta_li[0] = meta;
          let mut total = 1usize;
          if cnt > 1 {
            // A would-block here only ends the opportunistic drain; the first
            // datagram already counted. The drain runs before the batch
            // reclaims unique ownership, so no raw slot pointer is written once
            // `from_raw_mut_batch` rebuilt the slots.
            if let Some(Ok(extra)) =
              recv_batch_raw(raw, fun, &slice_li[1..cnt], &mut meta_li[1..cnt])
            {
              total += extra;
            }
          }
          // SAFETY: `owner` owns the only token produced by the decomposition,
          // and it has not been restored yet.
          let mut batch = batch_mut_guard_restore::<B>(owner);
          // SAFETY: the first slot holds the datagram the completion reported
          // and the drain filled `total - 1` more with their own lengths.
          unsafe { batch.set_batch_len(&meta_li[..total]) };
          (Ok(total), batch)
        }
        Err(err) => {
          // SAFETY: `owner` owns the only token produced by the decomposition.
          let batch = batch_mut_guard_restore::<B>(owner);
          (Err(err), batch)
        }
      }
    }
  }

  fn udp_send_batch<'a, B: UdpBatch>(
    &'a self,
    sock: &'a WinSock,
    batch: B,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), batch),
      };
      let want = batch.batch_len().min(BATCH_MAX);
      if want == 0 {
        return (Ok(0), batch);
      }
      let mut slice_li = [IoSliceRaw::EMPTY; BATCH_MAX];
      let mut addr_li = [META_ZERO.addr; BATCH_MAX];
      let (raw_token, cnt) = batch.into_raw_batch(&mut slice_li[..want], &mut addr_li[..want]);
      let guard = batch_guard_new::<B>(raw_token);
      if cnt == 0 {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        return (Ok(0), batch_guard_restore::<B>(guard));
      }
      if let Some(res) = send_batch_raw(raw, &slice_li[..cnt], &addr_li[..cnt]) {
        // SAFETY: `guard` owns the only token produced by the decomposition.
        let batch = batch_guard_restore::<B>(guard);
        return (res, batch);
      }
      let win = SendWindow {
        addr: addr_li[0],
        ptr: slice_li[0].ptr,
        len: slice_li[0].len.min(u32::MAX as usize) as u32,
        seg: None,
      };
      let (res, owner) = send_overlapped(self, sock, raw, win, guard).await;
      match res {
        Ok(_) => {
          let mut total = 1usize;
          if cnt > 1 {
            // A would-block here only ends the opportunistic drain; the first
            // datagram already counted as accepted. The drain runs before the
            // batch reclaims unique ownership, so no raw packet pointer is read
            // once `from_raw_batch` rebuilt the payloads.
            if let Some(Ok(extra)) = send_batch_raw(raw, &slice_li[1..cnt], &addr_li[1..cnt]) {
              total += extra;
            }
          }
          // SAFETY: `owner` owns the only token produced by the decomposition,
          // and it has not been restored yet.
          let batch = batch_guard_restore::<B>(owner);
          (Ok(total), batch)
        }
        Err(err) => {
          // SAFETY: `owner` owns the only token produced by the decomposition.
          let batch = batch_guard_restore::<B>(owner);
          (Err(err), batch)
        }
      }
    }
  }

  fn udp_send_gso<'a, B: IoBuf>(
    &'a self,
    sock: &'a WinSock,
    buf: B,
    addr: SocketAddr,
    seg_size: u16,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = sock_target(self, sock);
    async move {
      let raw = match target {
        Ok(raw) => raw,
        Err(err) => return (Err(err), buf),
      };
      if seg_size == 0 {
        return (
          Err(IoError::from(io::Error::new(
            io::ErrorKind::InvalidInput,
            TXT_SEG_ZERO,
          ))),
          buf,
        );
      }
      let total_len = buf.buf_len();
      let seg = usize::from(seg_size);
      if total_len <= seg {
        // A single segment travels as one plain datagram, offload or not.
        return send_window(
          self,
          sock,
          raw,
          buf,
          WindowRange {
            addr,
            off: 0,
            len: total_len,
            seg: None,
          },
        )
        .await;
      }
      let fun = self
        .inner()
        .borrow_mut()
        .wsa_ext
        .wsa_send_msg(raw, sock.domain())
        .ok();
      let mut gso_on = fun.is_some() && uso_supported(raw);
      let max_payload = max_gso_payload(addr);
      let mut cur = buf;
      let mut off = 0usize;
      let mut total = 0usize;
      while off < total_len {
        let window = if gso_on {
          // One coalesced packet cannot exceed the IP/UDP payload budget, and a
          // segment larger than that budget degrades to one plain datagram.
          let seg_cnt = (max_payload / seg).clamp(1, GSO_MAX_SEG_CNT);
          seg.saturating_mul(seg_cnt)
        } else {
          seg
        };
        let chunk = (total_len - off).min(window);
        let coalesced = if gso_on && chunk > seg { fun } else { None };
        let range = WindowRange {
          addr,
          off,
          len: chunk,
          seg: coalesced.map(|_| seg_size),
        };
        let (res, back) = match coalesced {
          Some(fun) => send_msg_window(self, sock, raw, fun, cur, range).await,
          None => send_window(self, sock, raw, cur, range).await,
        };
        cur = back;
        match res {
          Ok(n) => {
            total += n;
            off += chunk;
          }
          // The provider rejected the offload, so the rest of the buffer is
          // retried as one datagram per segment on the same window.
          Err(err) if gso_on && is_gso_err(&err) => gso_on = false,
          Err(err) => return (Err(err), cur),
        }
      }
      (Ok(total), cur)
    }
  }

  fn try_recv_from(&self, sock: &WinSock, buf: &mut [u8]) -> Option<IoResult<(usize, SocketAddr)>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    recv_from_raw(raw, buf.as_mut_ptr(), buf.len())
  }

  fn try_send_to(&self, sock: &WinSock, buf: &[u8], addr: SocketAddr) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    let sa = SockAddrBuf::from_addr(addr);
    send_to_raw(raw, buf.as_ptr(), buf.len(), &sa)
  }

  fn try_recv_batch(
    &self,
    sock: &WinSock,
    buf_li: &mut [&mut [u8]],
    meta_li: &mut [UdpPktMeta],
  ) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    let cnt = buf_li.len().min(meta_li.len()).min(BATCH_MAX);
    if cnt == 0 {
      return Some(Ok(0));
    }
    let fun = self
      .inner()
      .borrow_mut()
      .wsa_ext
      .wsa_recv_msg(raw, sock.domain())
      .ok();
    let mut slice_li = [IoSliceMutRaw::EMPTY; BATCH_MAX];
    for (slot, buf) in slice_li.iter_mut().zip(buf_li.iter_mut()).take(cnt) {
      *slot = IoSliceMutRaw {
        ptr: buf.as_mut_ptr(),
        len: buf.len(),
      };
    }
    recv_batch_raw(raw, fun, &slice_li[..cnt], &mut meta_li[..cnt])
  }

  fn try_send_batch(
    &self,
    sock: &WinSock,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    let broadcast = addr_li.len() == 1;
    let cnt = if broadcast {
      pkt_li.len()
    } else {
      pkt_li.len().min(addr_li.len())
    }
    .min(BATCH_MAX);
    if cnt == 0 {
      return Some(Ok(0));
    }
    let mut slice_li = [IoSliceRaw::EMPTY; BATCH_MAX];
    for (slot, pkt) in slice_li.iter_mut().zip(pkt_li).take(cnt) {
      *slot = IoSliceRaw {
        ptr: pkt.as_ptr(),
        len: pkt.len(),
      };
    }
    send_batch_raw(raw, &slice_li[..cnt], addr_li)
  }

  fn try_send_gso(
    &self,
    sock: &WinSock,
    seg_li: &[&[u8]],
    addr: SocketAddr,
    seg_size: u16,
  ) -> Option<IoResult<usize>> {
    let raw = match sock_target(self, sock) {
      Ok(raw) => raw,
      Err(err) => return Some(Err(err)),
    };
    if seg_li.is_empty() {
      return Some(Ok(0));
    }
    if seg_size == 0 {
      return Some(Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_SEG_ZERO,
      ))));
    }
    let max_cnt = seg_li.len().min(BATCH_MAX);
    let fun = self
      .inner()
      .borrow_mut()
      .wsa_ext
      .wsa_send_msg(raw, sock.domain())
      .ok()
      .filter(|_| uso_supported(raw));
    let Some(fun) = fun else {
      return self.gso_batch_fallback(sock, &seg_li[..max_cnt], addr);
    };
    // One `WSASendMsg` may not exceed the IP/UDP payload budget, so only the
    // longest fitting prefix of the batch is coalesced; a single oversized
    // segment still travels alone through the plain datagram path.
    let max_payload = max_gso_payload(addr);
    let mut cnt = 0usize;
    let mut byte_cnt = 0usize;
    for seg in &seg_li[..max_cnt] {
      let Some(next) = byte_cnt.checked_add(seg.len()) else {
        break;
      };
      if next > max_payload && cnt > 0 {
        break;
      }
      byte_cnt = next;
      cnt += 1;
    }
    if cnt == 1 {
      return self.try_send_to(sock, seg_li[0], addr);
    }
    let mut iov_li = [WSABUF::default(); BATCH_MAX];
    for (iov, seg) in iov_li.iter_mut().zip(seg_li).take(cnt) {
      iov.len = seg.len().min(u32::MAX as usize) as u32;
      iov.buf = seg.as_ptr().cast_mut();
    }
    let mut ctrl = [0u64; CTRL_WORD_CNT];
    let ctrl_len = put_u32_cmsg(
      &mut ctrl,
      IPPROTO_UDP,
      UDP_SEND_MSG_SIZE,
      u32::from(seg_size),
    );
    let sa = SockAddrBuf::from_addr(addr);
    let msg = WSAMSG {
      name: sa.as_ptr().cast_mut(),
      namelen: sa.len(),
      lpBuffers: iov_li.as_mut_ptr(),
      dwBufferCount: cnt as u32,
      Control: WSABUF {
        len: ctrl_len as u32,
        buf: ctrl.as_mut_ptr().cast(),
      },
      dwFlags: 0,
    };
    let outcome = try_call(|| {
      let mut sent = 0u32;
      // SAFETY: the header names `cnt` live segments, one live control buffer
      // and one live address for the duration of this call, and a null
      // overlapped pointer asks for the synchronous form.
      let res = unsafe { fun(raw, &raw const msg, 0, &raw mut sent, ptr::null_mut(), None) };
      if res == 0 {
        Ok(sent as usize)
      } else {
        Err(wsa_last_error())
      }
    });
    match outcome {
      Some(Err(err)) if is_gso_err(&err) => self.gso_batch_fallback(sock, &seg_li[..max_cnt], addr),
      other => other,
    }
  }
}

#[cfg(test)]
#[path = "../tests/unit/udp.rs"]
mod test;
