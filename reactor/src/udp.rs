//! Datagram primitives on top of the shared readiness handle.
//!
//! Every path follows the same shape. The socket registers its interest when it
//! is adopted, an operation waits on the cached readiness of its side before it
//! calls the kernel, and a `WouldBlock` clears the matching bits and parks
//! until the next report.
//!
//! A batch moves one message per datagram by default. The loop may replace the
//! per-message calls with one OS-level batched call through [`UdpBatchHost`];
//! either way each slot reports its own address, ECN code point and length, so
//! the metadata contract stays exact.

use std::{
  future::Future,
  io,
  mem::{self, MaybeUninit, size_of},
  net::{Ipv4Addr, SocketAddr, SocketAddrV4},
  ops::{Deref, DerefMut},
  os::fd::RawFd,
  ptr::{from_mut, null_mut},
  slice::{from_raw_parts, from_raw_parts_mut},
};

#[cfg(target_os = "linux")]
use hio_posix::net_ext::{
  GSO_OFF, GSO_OK, GSO_PROBE_SEG, UDP_GRO, UDP_SEGMENT, is_gso_err, put_seg_cmsg,
};
use hio_posix::{
  err::{interrupted, would_block},
  net::{SockAddrBuf, is_dont_frag, set_sock_opt_int, set_sock_ttl, sock_name},
  net_ext::{BATCH_MAX, CTRL_BYTE_CNT, CTRL_WORD_CNT, decode_cmsg, same_sock_addr, sock_peer},
};
#[cfg(target_os = "linux")]
use hio_trait::net_ext::{GSO_MAX_PAYLOAD_V4, GSO_MAX_PAYLOAD_V6, max_gso_payload};
use hio_trait::{
  BufResult, Domain, IoBuf, IoBufMut, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, UdpBatch,
  UdpBatchMut, UdpPktMeta,
  text::{TXT_BATCH_CAP, TXT_SEG_ZERO},
};
use libc::{
  EISCONN, IP_TOS, IPPROTO_IP, IPPROTO_IPV6, IPV6_TCLASS, MSG_DONTWAIT, MSG_TRUNC, bind, c_int,
  connect, getsockname, iovec, msghdr, recvfrom, recvmsg, send, sendmsg, sendto, sockaddr_storage,
};
#[cfg(target_os = "linux")]
use libc::{ENOPROTOOPT, EOPNOTSUPP, SOL_UDP};

use crate::{
  guard::{BatchGuard, BatchMutGuard},
  host::ReactorHost,
  net::{Sock, sock_target, wait_read, wait_write},
  ready::READ_MASK,
};

/// Message returned when a batched send names no destination for its packets.
const TXT_BATCH_ADDR: &str =
  "a batched send needs one destination per packet or one broadcast address";

/// Message returned when a window made no progress.
const TXT_ZERO_PROGRESS: &str = "the kernel accepted no datagram";

/// Metadata of a batch slot the kernel did not fill.
const META_ZERO: UdpPktMeta = UdpPktMeta {
  addr: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)),
  len: 0,
  gso_seg: 0,
  ecn: 0,
  truncated: false,
};

/// One message header plus the payload length the kernel reported.
///
/// On Linux this wraps `libc::mmsghdr` directly so `recvmmsg`/`sendmmsg` take
/// the slice in place; on non-Linux (Darwin `recvmsg_x`) it matches `msghdr_x`.
#[cfg(target_os = "linux")]
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct MsghdrX(libc::mmsghdr);

#[cfg(target_os = "linux")]
impl MsghdrX {
  /// Header with a null address, no vectors and no ancillary data.
  const EMPTY: Self = Self(
    // SAFETY: an all-zero `mmsghdr` is a valid C struct layout.
    unsafe { mem::zeroed() },
  );

  /// Byte count reported by the kernel for this message.
  #[inline]
  const fn datalen(&self) -> usize {
    self.0.msg_len as usize
  }

  /// Stores the received byte count after a single `recvmsg` call.
  #[inline]
  pub(crate) fn set_datalen(&mut self, len: usize) {
    self.0.msg_len = len as _;
  }
}

#[cfg(target_os = "linux")]
impl Deref for MsghdrX {
  type Target = msghdr;

  #[inline]
  fn deref(&self) -> &msghdr {
    &self.0.msg_hdr
  }
}

#[cfg(target_os = "linux")]
impl DerefMut for MsghdrX {
  #[inline]
  fn deref_mut(&mut self) -> &mut msghdr {
    &mut self.0.msg_hdr
  }
}

/// Borrows the standard message-header prefix of `hdr`.
#[cfg(target_os = "linux")]
#[inline]
fn as_msghdr(hdr: &MsghdrX) -> &msghdr {
  &hdr.0.msg_hdr
}

/// One message header plus the payload length the kernel reported.
///
/// XNU's private `recvmsg_x` appends that count as `msg_datalen`.
#[cfg(not(target_os = "linux"))]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MsghdrX {
  /// Header the kernel reads and writes.
  hdr: msghdr,
  /// Byte length of the data in `msg_iov`.
  datalen: usize,
}

#[cfg(not(target_os = "linux"))]
impl MsghdrX {
  /// Header with a null address, no vectors and no ancillary data.
  const EMPTY: Self = Self {
    // SAFETY: an all-zero `msghdr` is a valid value; helpers assign every field
    // the kernel reads before submission.
    hdr: unsafe { mem::zeroed() },
    datalen: 0,
  };

  /// Byte count reported by the kernel for this message.
  #[inline]
  const fn datalen(&self) -> usize {
    self.datalen
  }

  /// Stores the received byte count after a single `recvmsg` call.
  #[inline]
  pub(crate) fn set_datalen(&mut self, len: usize) {
    self.datalen = len;
  }
}

#[cfg(not(target_os = "linux"))]
const _: () = assert!(size_of::<MsghdrX>() == size_of::<msghdr>() + size_of::<usize>());
#[cfg(not(target_os = "linux"))]
const _: () = assert!(mem::offset_of!(MsghdrX, datalen) == size_of::<msghdr>());

#[cfg(not(target_os = "linux"))]
impl Deref for MsghdrX {
  type Target = msghdr;

  #[inline]
  fn deref(&self) -> &msghdr {
    &self.hdr
  }
}

#[cfg(not(target_os = "linux"))]
impl DerefMut for MsghdrX {
  #[inline]
  fn deref_mut(&mut self) -> &mut msghdr {
    &mut self.hdr
  }
}

/// Borrows the standard message-header prefix of `hdr`.
#[cfg(not(target_os = "linux"))]
#[inline]
fn as_msghdr(hdr: &MsghdrX) -> &msghdr {
  &hdr.hdr
}

/// Fills one receive header, its vector entry, its address and its control
/// buffer from raw parts.
fn fill_recv_msg_x(
  hdr_slot: &mut MaybeUninit<MsghdrX>,
  iov_slot: &mut MaybeUninit<iovec>,
  sa_slot: &mut MaybeUninit<SockAddrBuf>,
  ctrl: *mut [u64; CTRL_WORD_CNT],
  slot: IoSliceMutRaw,
) {
  let iov_ptr = iov_slot.write(iovec {
    iov_base: slot.ptr.cast(),
    iov_len: slot.len,
  });
  let sa = sa_slot.write(SockAddrBuf::empty());
  let mut hdr = MsghdrX::EMPTY;
  hdr.msg_name = sa.as_mut_ptr().cast();
  hdr.msg_namelen = sa.addr_len() as _;
  hdr.msg_iov = iov_ptr;
  hdr.msg_iovlen = 1;
  hdr.msg_control = ctrl.cast();
  hdr.msg_controllen = CTRL_BYTE_CNT as _;
  hdr_slot.write(hdr);
}

/// Fills one send header, its vector entry and its destination from raw parts.
///
/// `sa` is `None` on a connected socket whose destination is the fixed peer: a
/// named destination makes the kernel answer `EISCONN` once per call before a
/// retry drops it, so the cheaper address-less header sends the same datagram.
fn fill_send_msg_x(
  hdr_slot: &mut MaybeUninit<MsghdrX>,
  iov_slot: &mut MaybeUninit<iovec>,
  pkt: IoSliceRaw,
  sa: Option<&SockAddrBuf>,
) {
  let iov_ptr = iov_slot.write(iovec {
    iov_base: pkt.ptr.cast_mut().cast(),
    iov_len: pkt.len,
  });
  let mut hdr = MsghdrX::EMPTY;
  if let Some(sa) = sa {
    hdr.msg_name = sa.as_ptr().cast_mut().cast();
    hdr.msg_namelen = sa.addr_len() as _;
  }
  hdr.msg_iov = iov_ptr;
  hdr.msg_iovlen = 1;
  hdr_slot.write(hdr);
}

/// Reads the metadata of one received slot.
fn take_recv_meta(hdr: &MsghdrX, sa: &mut SockAddrBuf, cap: usize) -> IoResult<UdpPktMeta> {
  // `hdr.msg_name` points at `sa`'s own storage, which the kernel filled, and
  // `msg_namelen` carries the length it wrote.
  sa.set_len(hdr.msg_namelen);
  let (gso_seg, ecn) = decode_cmsg(as_msghdr(hdr));
  Ok(UdpPktMeta {
    addr: sa.to_addr()?,
    len: hdr.datalen().min(cap),
    gso_seg,
    ecn,
    truncated: hdr.msg_flags & MSG_TRUNC != 0,
  })
}

/// Receives one datagram without waiting.
///
/// `dst` must name `cap` writable bytes owned by the caller. `None` is returned
/// strictly when the kernel reports `WouldBlock`.
fn recv_from_raw(fd: RawFd, dst: *mut u8, cap: usize) -> Option<IoResult<(usize, SocketAddr)>> {
  loop {
    let mut sa = SockAddrBuf::empty();
    // SAFETY: `dst` names `cap` writable bytes owned by the caller, `sa` owns one
    // address buffer and reports its capacity, and `fd` is a live socket.
    let n = unsafe {
      recvfrom(
        fd,
        dst.cast(),
        cap,
        MSG_DONTWAIT,
        sa.as_mut_ptr(),
        sa.len_mut(),
      )
    };
    if n >= 0 {
      // An empty buffer still receives a zero-byte datagram, which is why the
      // length is not rejected up front.
      return Some(sa.to_addr().map(|addr| (n as usize, addr)));
    }
    let err = IoError::from(io::Error::last_os_error());
    if interrupted(&err) {
      continue;
    }
    if would_block(&err) {
      return None;
    }
    return Some(Err(err));
  }
}

/// Rejects destinations other than the peer of a connected socket.
///
/// The peer comes from the handle cache updated by [`udp_connect`], so a
/// batched send costs no `getpeername`. The lookup also guards a batched call:
/// a kernel may take a fast path for a connected datagram socket and silently
/// ignore every header destination there, whereas `sendto` answers `EISCONN`
/// for the same mismatch.
fn check_dest(peer: Option<SocketAddr>, addr_li: &[SocketAddr]) -> IoResult<()> {
  let Some(peer) = peer else {
    return Ok(());
  };
  if addr_li.iter().all(|addr| same_sock_addr(peer, *addr)) {
    Ok(())
  } else {
    Err(IoError::from(io::Error::from_raw_os_error(EISCONN)))
  }
}

/// Sends one datagram without waiting.
///
/// `src` must name `len` readable bytes owned by the caller. `None` is returned
/// strictly when the kernel reports `WouldBlock`.
fn send_to_raw<H: ReactorHost>(
  fd: RawFd,
  src: *const u8,
  len: usize,
  addr: SocketAddr,
) -> Option<IoResult<usize>> {
  let sa = SockAddrBuf::from_addr(addr);
  loop {
    // SAFETY: `src` names `len` readable bytes owned by the caller, `sa` owns the
    // destination bytes with their exact length, and `fd` is a live socket.
    let n = unsafe {
      sendto(
        fd,
        src.cast(),
        len,
        MSG_DONTWAIT | H::SEND_FLAG,
        sa.as_ptr(),
        sa.addr_len(),
      )
    };
    if n >= 0 {
      return Some(Ok(n as usize));
    }
    let err = IoError::from(io::Error::last_os_error());
    if interrupted(&err) {
      continue;
    }
    // A kernel rejects an explicit destination on a connected socket. The
    // cheaper connected call carries the same datagram only when the caller
    // named the peer the socket is already fixed to; another destination is a
    // real error instead of a datagram delivered to the wrong host.
    if err.raw_os_error() == Some(EISCONN) {
      return match sock_peer(fd) {
        Ok(Some(peer)) if same_sock_addr(peer, addr) => send_connected_raw::<H>(fd, src, len),
        Ok(_) => Some(Err(err)),
        Err(err) => Some(Err(err)),
      };
    }
    if would_block(&err) {
      return None;
    }
    return Some(Err(err));
  }
}

/// Sends one datagram on a socket already fixed to its peer.
fn send_connected_raw<H: ReactorHost>(
  fd: RawFd,
  src: *const u8,
  len: usize,
) -> Option<IoResult<usize>> {
  loop {
    // SAFETY: `src` names `len` readable bytes owned by the caller, and `fd` is a
    // live connected socket this loop owns.
    let n = unsafe { send(fd, src.cast(), len, MSG_DONTWAIT | H::SEND_FLAG) };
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
    return Some(Err(err));
  }
}

/// Receives one datagram and its ancillary metadata without waiting.
fn recv_meta_from_raw(fd: RawFd, dst: *mut u8, cap: usize) -> Option<IoResult<UdpPktMeta>> {
  let mut iov = iovec {
    iov_base: dst.cast(),
    iov_len: cap,
  };
  let mut sa = SockAddrBuf::empty();
  let mut ctrl = MaybeUninit::<[u64; CTRL_WORD_CNT]>::uninit();
  let mut hdr = MsghdrX::EMPTY;
  hdr.msg_name = sa.as_mut_ptr().cast();
  hdr.msg_iov = from_mut(&mut iov);
  hdr.msg_iovlen = 1;
  hdr.msg_control = ctrl.as_mut_ptr().cast();
  loop {
    hdr.msg_namelen = sa.addr_len() as _;
    hdr.msg_controllen = CTRL_BYTE_CNT as _;
    hdr.msg_flags = 0;
    // SAFETY: `hdr` points at live `iov`, `sa`, and stack `ctrl` buffers, and `fd` is open.
    let n = unsafe { recvmsg(fd, from_mut(&mut *hdr), MSG_DONTWAIT) };
    if n >= 0 {
      hdr.set_datalen(n as usize);
      return Some(take_recv_meta(&hdr, &mut sa, cap));
    }
    let err = IoError::from(io::Error::last_os_error());
    if interrupted(&err) {
      continue;
    }
    if would_block(&err) {
      return None;
    }
    return Some(Err(err));
  }
}

/// Receives one datagram per prepared header with plain `recvmsg` calls.
///
/// This is the fallback of a batched loop when the batched symbol is absent or
/// rejected. The accepted prefix is reported even when the last call would
/// block or fail, because those datagrams were already delivered.
pub fn recv_msg_loop(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>> {
  let cnt = hdr_li.len();
  let mut got = 0;
  while got < cnt {
    let hdr = &mut hdr_li[got];
    // The kernel writes the address, control and flag fields back through the
    // header, so a retry has to restore every value it was offered.
    hdr.msg_namelen = size_of::<sockaddr_storage>() as _;
    hdr.msg_controllen = CTRL_BYTE_CNT as _;
    hdr.msg_flags = 0;
    // SAFETY: the header names one live vector entry, one live address buffer and
    // one live control buffer in the caller's frame, and `fd` is a live socket.
    let n = unsafe { recvmsg(fd, from_mut(&mut **hdr), MSG_DONTWAIT) };
    if n >= 0 {
      // A read-shut socket reports end of stream as a zero-byte message that
      // carries no source address, while a real zero-byte datagram always names
      // its sender. The prefix already received stays valid in the first case.
      if n == 0 && hdr.msg_namelen == 0 {
        return Some(Ok(got));
      }
      // `recvmsg` does not maintain the trailing length, so the count it
      // returned is stored there to let one decoder serve both paths.
      hdr.set_datalen(n as usize);
      got += 1;
      continue;
    }
    let err = IoError::from(io::Error::last_os_error());
    if interrupted(&err) {
      continue;
    }
    if would_block(&err) {
      return if got == 0 { None } else { Some(Ok(got)) };
    }
    return if got == 0 {
      Some(Err(err))
    } else {
      Some(Ok(got))
    };
  }
  Some(Ok(got))
}

/// Sends one datagram per prepared header with plain `sendmsg` calls.
///
/// This is the fallback of a batched loop. The accepted prefix is reported even
/// when the last call would block, because those datagrams already left.
pub fn send_msg_loop<H: ReactorHost>(fd: RawFd, hdr_li: &[MsghdrX]) -> Option<IoResult<usize>> {
  let cnt = hdr_li.len();
  let mut sent = 0;
  while sent < cnt {
    let mut hdr = hdr_li[sent];
    loop {
      // SAFETY: the header names one live vector entry and one live destination
      // address in the caller's frame, and `fd` is a live socket.
      let n = unsafe { sendmsg(fd, (&raw const *hdr), MSG_DONTWAIT | H::SEND_FLAG) };
      if n >= 0 {
        sent += 1;
        break;
      }
      let err = IoError::from(io::Error::last_os_error());
      if interrupted(&err) {
        continue;
      }
      // A connected socket rejects an explicit destination, so the retry drops
      // it and reaches the peer the socket is already fixed to.
      if err.raw_os_error() == Some(EISCONN) && !hdr.msg_name.is_null() {
        hdr.msg_name = null_mut();
        hdr.msg_namelen = 0;
        continue;
      }
      if would_block(&err) {
        return if sent == 0 { None } else { Some(Ok(sent)) };
      }
      return if sent == 0 {
        Some(Err(err))
      } else {
        Some(Ok(sent))
      };
    }
  }
  Some(Ok(sent))
}

/// Loop hook that moves one datagram batch in one system call.
///
/// A loop without a batched call keeps the per-message fallback, so both
/// implementations expose the same exact per-slot metadata.
pub trait UdpBatchHost: ReactorHost {
  /// Receives up to `hdr_li.len()` prepared datagrams.
  fn recv_batch(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>>;

  /// Sends `hdr_li.len()` prepared datagrams.
  fn send_batch(fd: RawFd, hdr_li: &[MsghdrX]) -> Option<IoResult<usize>>;
}

/// Receives up to [`BATCH_MAX`] datagrams with one non-blocking operation.
///
/// `None` is returned strictly when the kernel reports `WouldBlock`; every other
/// outcome, including a real error, comes back as `Some`.
fn recv_batch_raw<H: ReactorHost + UdpBatchHost>(
  fd: RawFd,
  slice_li: &mut [IoSliceMutRaw],
  meta_li: &mut [UdpPktMeta],
) -> Option<IoResult<usize>> {
  let cnt = slice_li.len().min(meta_li.len()).min(BATCH_MAX);
  if cnt == 0 {
    return Some(Ok(0));
  }
  let mut hdr_li = [const { MaybeUninit::<MsghdrX>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<iovec>::uninit() }; BATCH_MAX];
  let mut sa_li = [const { MaybeUninit::<SockAddrBuf>::uninit() }; BATCH_MAX];
  let mut ctrl_li = [const { MaybeUninit::<[u64; CTRL_WORD_CNT]>::uninit() }; BATCH_MAX];
  for (((hdr, iov), (sa, ctrl)), slot) in hdr_li
    .iter_mut()
    .zip(iov_li.iter_mut())
    .zip(sa_li.iter_mut().zip(ctrl_li.iter_mut()))
    .zip(slice_li.iter().copied())
    .take(cnt)
  {
    fill_recv_msg_x(hdr, iov, sa, ctrl.as_mut_ptr(), slot);
  }
  // SAFETY: `hdr_li[..cnt]` was just initialized above.
  let hdr_slice = unsafe { from_raw_parts_mut(hdr_li.as_mut_ptr().cast::<MsghdrX>(), cnt) };
  let n = match H::recv_batch(fd, hdr_slice) {
    Some(Ok(n)) => n,
    other => return other,
  };
  for ((meta, hdr), (sa, slot)) in meta_li
    .iter_mut()
    .zip(hdr_slice.iter())
    .zip(sa_li.iter_mut().zip(slice_li.iter()))
    .take(n)
  {
    // SAFETY: `sa_li[..cnt]` was initialized before `recv_batch`.
    let sa = unsafe { sa.assume_init_mut() };
    // The kernel already consumed every datagram of the batch, so a slot whose
    // source address fails to decode still holds received payload bytes: it
    // degrades to anonymous metadata instead of failing the whole batch.
    *meta = take_recv_meta(hdr, sa, slot.len).unwrap_or(UdpPktMeta {
      addr: META_ZERO.addr,
      len: hdr.datalen().min(slot.len),
      gso_seg: 0,
      ecn: 0,
      truncated: hdr.msg_flags & MSG_TRUNC != 0,
    });
  }
  Some(Ok(n))
}

/// Sends up to [`BATCH_MAX`] datagrams with one non-blocking operation.
///
/// A single destination address broadcasts every packet to it; otherwise the
/// addresses pair one to one with the packets. An empty queue reports zero,
/// while queued packets without any destination are rejected with
/// `InvalidInput` instead of silently disappearing. `None` is returned strictly
/// when the kernel reports `WouldBlock`.
fn send_batch_raw<H: ReactorHost + UdpBatchHost>(
  fd: RawFd,
  peer: Option<SocketAddr>,
  pkt_li: &[IoSliceRaw],
  addr_li: &[SocketAddr],
) -> Option<IoResult<usize>> {
  if pkt_li.is_empty() {
    return Some(Ok(0));
  }
  if addr_li.is_empty() {
    return Some(Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_BATCH_ADDR,
    ))));
  }
  let broadcast = addr_li.len() == 1;
  let cnt = if broadcast {
    pkt_li.len().min(BATCH_MAX)
  } else {
    pkt_li.len().min(addr_li.len()).min(BATCH_MAX)
  };
  let dest_li = if broadcast {
    &addr_li[..1]
  } else {
    &addr_li[..cnt]
  };
  if let Err(err) = check_dest(peer, dest_li) {
    return Some(Err(err));
  }
  let mut hdr_li = [const { MaybeUninit::<MsghdrX>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<iovec>::uninit() }; BATCH_MAX];
  let mut sa_li = [const { MaybeUninit::<SockAddrBuf>::uninit() }; BATCH_MAX];
  // `check_dest` above passed, so a cached peer equals every destination here
  // and the headers can go out without an address at all.
  let connected = peer.is_some();
  if broadcast {
    let sa = if connected {
      None
    } else {
      let sa = sa_li[0].write(SockAddrBuf::from_addr(addr_li[0]));
      Some(&*sa)
    };
    for ((hdr, iov), pkt) in hdr_li
      .iter_mut()
      .zip(iov_li.iter_mut())
      .zip(pkt_li.iter().copied())
      .take(cnt)
    {
      fill_send_msg_x(hdr, iov, pkt, sa);
    }
  } else {
    for (((hdr, iov), (sa_slot, pkt)), addr) in hdr_li
      .iter_mut()
      .zip(iov_li.iter_mut())
      .zip(sa_li.iter_mut().zip(pkt_li.iter().copied()))
      .zip(addr_li.iter().copied())
      .take(cnt)
    {
      let sa = if connected {
        None
      } else {
        let sa = sa_slot.write(SockAddrBuf::from_addr(addr));
        Some(&*sa)
      };
      fill_send_msg_x(hdr, iov, pkt, sa);
    }
  }
  // SAFETY: `hdr_li[..cnt]` was initialized above.
  let hdr_slice = unsafe { from_raw_parts(hdr_li.as_ptr().cast::<MsghdrX>(), cnt) };
  H::send_batch(fd, hdr_slice)
}

/// Sends up to [`BATCH_MAX`] coalesced segments in one `sendmsg(UDP_SEGMENT)`.
#[cfg(target_os = "linux")]
fn send_gso_seg_raw<H: ReactorHost + UdpBatchHost>(
  fd: RawFd,
  sock: &Sock<H>,
  seg_li: &[&[u8]],
  addr: SocketAddr,
  seg_size: u16,
) -> Option<IoResult<usize>> {
  let peer = sock.cached_peer();
  let max_payload = max_gso_payload(addr);
  let max_cnt = seg_li.len().min(BATCH_MAX);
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
  if cnt <= 1 {
    return if cnt == 0 {
      Some(Ok(0))
    } else {
      send_to_raw::<H>(fd, seg_li[0].as_ptr(), seg_li[0].len(), addr)
    };
  }
  if let Err(err) = check_dest(peer, &[addr]) {
    return Some(Err(err));
  }
  let sa = SockAddrBuf::from_addr(addr);
  let mut iov_li = [const { MaybeUninit::<iovec>::uninit() }; BATCH_MAX];
  for (slot, seg) in iov_li.iter_mut().zip(seg_li).take(cnt) {
    slot.write(iovec {
      iov_base: seg.as_ptr().cast_mut().cast(),
      iov_len: seg.len(),
    });
  }
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let control = put_seg_cmsg(&mut ctrl, seg_size);
  let mut msg = MsghdrX::EMPTY;
  // `check_dest` above passed, so a cached peer equals `addr` here; sending the
  // coalesced run without an address skips the per-call `EISCONN` rejection.
  if peer.is_none() {
    msg.msg_name = sa.as_ptr().cast_mut().cast();
    msg.msg_namelen = sa.addr_len() as _;
  }
  msg.msg_iov = iov_li.as_mut_ptr().cast();
  msg.msg_iovlen = cnt as _;
  msg.msg_control = ctrl.as_mut_ptr().cast();
  msg.msg_controllen = control as _;
  loop {
    // SAFETY: `msg` points at `cnt` live `iovec` entries, `sa`, and `ctrl`.
    let n = unsafe { sendmsg(fd, &raw const *msg, MSG_DONTWAIT | H::SEND_FLAG) };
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
    if is_gso_err(&err) {
      sock.ready().gso_state.set(GSO_OFF);
      return send_gso_raw::<H>(fd, peer, seg_li, addr, seg_size);
    }
    return Some(Err(err));
  }
}

/// Sends up to [`BATCH_MAX`] segments of one coalesced request as individual datagrams.
fn send_gso_raw<H: ReactorHost + UdpBatchHost>(
  fd: RawFd,
  peer: Option<SocketAddr>,
  seg_li: &[&[u8]],
  addr: SocketAddr,
  seg_size: u16,
) -> Option<IoResult<usize>> {
  if seg_size == 0 {
    return Some(Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_SEG_ZERO,
    ))));
  }
  if seg_li.is_empty() {
    return Some(Ok(0));
  }
  if let Err(err) = check_dest(peer, &[addr]) {
    return Some(Err(err));
  }
  let cnt = seg_li.len().min(BATCH_MAX);
  let mut hdr_li = [const { MaybeUninit::<MsghdrX>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<iovec>::uninit() }; BATCH_MAX];
  // `check_dest` above passed, so a cached peer equals `addr` here and the
  // headers go out without an address.
  let sa = peer.is_none().then(|| SockAddrBuf::from_addr(addr));
  for ((hdr, iov), seg) in hdr_li
    .iter_mut()
    .zip(iov_li.iter_mut())
    .zip(seg_li.iter())
    .take(cnt)
  {
    let pkt = IoSliceRaw {
      ptr: seg.as_ptr(),
      len: seg.len(),
    };
    fill_send_msg_x(hdr, iov, pkt, sa.as_ref());
  }
  // SAFETY: `hdr_li[..cnt]` was initialized above.
  let hdr_slice = unsafe { from_raw_parts(hdr_li.as_ptr().cast::<MsghdrX>(), cnt) };
  match H::send_batch(fd, hdr_slice) {
    Some(Ok(n)) => Some(Ok(batch_byte_cnt(seg_li, n))),
    other => other,
  }
}

/// Sums the payload lengths of the first `cnt` segments of a coalesced send.
fn batch_byte_cnt(seg_li: &[&[u8]], cnt: usize) -> usize {
  seg_li.iter().take(cnt).map(|seg| seg.len()).sum()
}

/// Binds `sock` to `addr`.
pub fn udp_bind<H: ReactorHost>(driver: &H, sock: &Sock<H>, addr: SocketAddr) -> IoResult<()> {
  let fd = sock_target(driver, sock)?;
  let sa = SockAddrBuf::from_addr(addr);
  // SAFETY: `sa` owns the address bytes and reports their exact length, and
  // `fd` is a live socket descriptor this loop owns.
  let res = unsafe { bind(fd, sa.as_ptr(), sa.addr_len()) };
  if res < 0 {
    Err(IoError::from(io::Error::last_os_error()))
  } else {
    Ok(())
  }
}

/// Fixes the default destination of `sock` to `addr`.
///
/// The peer cache of the handle is refreshed here, so a batched send validates
/// its destinations without a `getpeername` per call. A failed connect leaves
/// the socket in a state the kernel decides, so the cache is re-read instead of
/// being trusted from the previous call.
pub fn udp_connect<H: ReactorHost>(driver: &H, sock: &Sock<H>, addr: SocketAddr) -> IoResult<()> {
  let fd = sock_target(driver, sock)?;
  let sa = SockAddrBuf::from_addr(addr);
  // SAFETY: `sa` owns the remote address and reports its exact length, and `fd`
  // is a live socket descriptor this loop owns.
  let res = unsafe { connect(fd, sa.as_ptr(), sa.addr_len()) };
  if res < 0 {
    sock.set_cached_peer(sock_peer(fd).ok().flatten());
    Err(IoError::from(io::Error::last_os_error()))
  } else {
    sock.set_cached_peer(Some(addr));
    Ok(())
  }
}

/// Local address of `sock`.
pub fn udp_local_addr<H: ReactorHost>(driver: &H, sock: &Sock<H>) -> IoResult<SocketAddr> {
  let fd = sock_target(driver, sock)?;
  sock_name(fd, getsockname)
}

/// Enables or disables receive-side datagram coalescing.
#[cfg(target_os = "linux")]
pub fn set_gro<H: ReactorHost>(driver: &H, sock: &Sock<H>, enabled: bool) -> IoResult<()> {
  let fd = sock_target(driver, sock)?;
  match set_sock_opt_int(fd, SOL_UDP, UDP_GRO, c_int::from(enabled)) {
    Err(err) if matches!(err.raw_os_error(), Some(ENOPROTOOPT | EOPNOTSUPP)) => Ok(()),
    other => other,
  }
}

/// Enables or disables receive-side datagram coalescing.
#[cfg(not(target_os = "linux"))]
pub fn set_gro<H: ReactorHost>(driver: &H, sock: &Sock<H>, _enabled: bool) -> IoResult<()> {
  sock_target(driver, sock)?;
  Ok(())
}

/// Largest segment size one coalesced send may use.
#[cfg(target_os = "linux")]
pub fn gso_max_seg<H: ReactorHost>(driver: &H, sock: &Sock<H>) -> u16 {
  let Ok(fd) = sock_target(driver, sock) else {
    return 1;
  };
  let state = &sock.ready().gso_state;
  match state.get() {
    GSO_OFF => return 1,
    GSO_OK => {}
    _ => {
      // Probe offload support with one segment-sized set, then restore the
      // neutral value. The two sets are deliberately separate: a rejected
      // probe only marks the socket unsupported, while a rejected reset would
      // leave a permanent probe-size segment that silently splits every later
      // plain send larger than one segment.
      if set_sock_opt_int(fd, SOL_UDP, UDP_SEGMENT, GSO_PROBE_SEG).is_err() {
        state.set(GSO_OFF);
        return 1;
      }
      if set_sock_opt_int(fd, SOL_UDP, UDP_SEGMENT, 0).is_err() {
        // The reset failed, so the kernel keeps segmenting at the probe size.
        // Cap the reported segment size at exactly that value and mark
        // coalescing off: callers then never put more than one segment into a
        // send, which the stuck socket still delivers as one datagram.
        state.set(GSO_OFF);
        return GSO_PROBE_SEG as u16;
      }
      state.set(GSO_OK);
    }
  }
  match sock.domain() {
    Domain::V4 => GSO_MAX_PAYLOAD_V4,
    Domain::V6 => GSO_MAX_PAYLOAD_V6,
  }
}

/// Largest segment size one coalesced send may use.
///
/// Validating the handle keeps a foreign or closed socket from being reported
/// as offload capable; the value itself is always one here.
#[cfg(not(target_os = "linux"))]
pub fn gso_max_seg<H: ReactorHost>(driver: &H, sock: &Sock<H>) -> u16 {
  let _ = sock_target(driver, sock);
  1
}

/// Sets the type-of-service or traffic-class byte carrying ECN bits.
pub fn set_tos_ecn<H: ReactorHost>(driver: &H, sock: &Sock<H>, tos: u8) -> IoResult<()> {
  let fd = sock_target(driver, sock)?;
  match sock.domain() {
    Domain::V4 => set_sock_opt_int(fd, IPPROTO_IP, IP_TOS, c_int::from(tos)),
    Domain::V6 => {
      set_sock_opt_int(fd, IPPROTO_IPV6, IPV6_TCLASS, c_int::from(tos))?;
      // A dual-stack socket routes v4-mapped peers through the IPv4 option
      // too; a v6-only socket rejects it, which is why this is best effort.
      let _ = set_sock_opt_int(fd, IPPROTO_IP, IP_TOS, c_int::from(tos));
      Ok(())
    }
  }
}

/// Sets the IPv4 TTL or IPv6 unicast hop limit for outbound datagrams on `sock`.
pub fn set_ttl<H: ReactorHost>(driver: &H, sock: &Sock<H>, ttl: u32) -> IoResult<()> {
  let fd = sock_target(driver, sock)?;
  set_sock_ttl(fd, sock.domain(), ttl)
}

/// Reports whether the kernel has Don't Fragment enabled on `sock`.
#[must_use]
#[inline]
pub fn dont_frag_ok<H: ReactorHost>(driver: &H, sock: &Sock<H>) -> bool {
  sock_target(driver, sock).is_ok_and(|fd| is_dont_frag(fd, sock.domain()))
}

/// Receives one datagram together with its source address and ancillary metadata.
pub fn udp_recv_meta_from<'a, H: ReactorHost, B: IoBufMut>(
  driver: &'a H,
  sock: &'a Sock<H>,
  mut buf: B,
) -> impl Future<Output = BufResult<UdpPktMeta, B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), buf),
    };
    let ready = sock.ready();
    loop {
      if !ready.has(READ_MASK)
        && let Err(err) = wait_read(sock, READ_MASK).await
      {
        return (Err(err), buf);
      }
      match recv_meta_from_raw(fd, buf.buf_mut_ptr(), buf.buf_cap()) {
        Some(Ok(meta)) => {
          // SAFETY: the kernel initialized `meta.len` bytes within `buf` capacity.
          unsafe { buf.set_len(meta.len) };
          return (Ok(meta), buf);
        }
        Some(Err(err)) => return (Err(err), buf),
        None => ready.note_eagain(H::CLEAR_READ),
      }
    }
  }
}

/// Receives one datagram together with its source address.
pub fn udp_recv_from<'a, H: ReactorHost, B: IoBufMut>(
  driver: &'a H,
  sock: &'a Sock<H>,
  mut buf: B,
) -> impl Future<Output = BufResult<(usize, SocketAddr), B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), buf),
    };
    let ready = sock.ready();
    loop {
      // The optimistic adoption bit lets the first receive skip a wait only
      // while the kernel has not spoken; a `WouldBlock` clears it and parks.
      if !ready.has(READ_MASK)
        && let Err(err) = wait_read(sock, READ_MASK).await
      {
        return (Err(err), buf);
      }
      match recv_from_raw(fd, buf.buf_mut_ptr(), buf.buf_cap()) {
        Some(Ok((n, addr))) => {
          // SAFETY: the kernel initialized exactly `n` bytes of the offered
          // capacity, and `n` cannot exceed it.
          unsafe { buf.set_len(n) };
          return (Ok((n, addr)), buf);
        }
        Some(Err(err)) => return (Err(err), buf),
        None => ready.note_eagain(H::CLEAR_READ),
      }
    }
  }
}

/// Sends one datagram on a socket already fixed to its peer.
///
/// The call omits the destination, which is both cheaper and the only form a
/// connected socket accepts on every platform.
pub fn udp_send_connected<'a, H: ReactorHost, B: IoBuf>(
  driver: &'a H,
  sock: &'a Sock<H>,
  buf: B,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), buf),
    };
    let ready = sock.ready();
    loop {
      // A fresh socket assumes write readiness, so the first datagram reaches
      // the kernel directly; only a `WouldBlock` clears the bit and parks.
      if !ready.has(H::WRITE_MASK)
        && let Err(err) = wait_write(sock).await
      {
        return (Err(err), buf);
      }
      match send_connected_raw::<H>(fd, buf.buf_ptr(), buf.buf_len()) {
        Some(res) => return (res, buf),
        None => ready.clear(H::CLEAR_WRITE),
      }
    }
  }
}

/// Tries one connected send without waiting.
///
/// `None` is returned strictly when the kernel reports `WouldBlock`.
pub fn try_send_connected<H: ReactorHost>(
  driver: &H,
  sock: &Sock<H>,
  buf: &[u8],
) -> Option<IoResult<usize>> {
  let fd = match sock_target(driver, sock) {
    Ok(fd) => fd,
    Err(err) => return Some(Err(err)),
  };
  send_connected_raw::<H>(fd, buf.as_ptr(), buf.len())
}

/// Sends one datagram to `addr`.
pub fn udp_send_to<'a, H: ReactorHost, B: IoBuf>(
  driver: &'a H,
  sock: &'a Sock<H>,
  buf: B,
  addr: SocketAddr,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), buf),
    };
    let ready = sock.ready();
    loop {
      // A fresh socket assumes write readiness, so the first datagram reaches
      // the kernel directly; only a `WouldBlock` clears the bit and parks.
      if !ready.has(H::WRITE_MASK)
        && let Err(err) = wait_write(sock).await
      {
        return (Err(err), buf);
      }
      match send_to_raw::<H>(fd, buf.buf_ptr(), buf.buf_len(), addr) {
        Some(res) => return (res, buf),
        None => ready.clear(H::CLEAR_WRITE),
      }
    }
  }
}

/// Receives a batch of datagrams with one system call.
pub fn udp_recv_batch<'a, H: ReactorHost + UdpBatchHost, B: UdpBatchMut>(
  driver: &'a H,
  sock: &'a Sock<H>,
  batch: B,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), batch),
    };
    let want = batch.batch_len().min(BATCH_MAX);
    if want == 0 {
      return (Ok(0), batch);
    }
    let mut slice_li = [IoSliceMutRaw::EMPTY; BATCH_MAX];
    let mut meta_li = [META_ZERO; BATCH_MAX];
    let (raw, cnt) = batch.into_raw_mut_batch(&mut slice_li[..want]);
    let guard = BatchMutGuard::<B>::new(raw);
    if cnt == 0 {
      return (Ok(0), guard.restore());
    }
    let ready = sock.ready();
    loop {
      // The optimistic adoption bit lets the first receive skip a wait; a
      // `WouldBlock` clears it and parks.
      if !ready.has(READ_MASK)
        && let Err(err) = wait_read(sock, READ_MASK).await
      {
        return (Err(err), guard.restore());
      }
      match recv_batch_raw::<H>(fd, &mut slice_li[..cnt], &mut meta_li[..cnt]) {
        Some(Ok(n)) => {
          let mut batch = guard.restore();
          // SAFETY: `n` datagrams were written into the first `n` slots, and
          // their reported lengths cannot exceed the capacities offered.
          unsafe { batch.set_batch_len(&meta_li[..n]) };
          return (Ok(n), batch);
        }
        Some(Err(err)) => return (Err(err), guard.restore()),
        None => ready.note_eagain(H::CLEAR_READ),
      }
    }
  }
}

/// Sends a batch of datagrams with one system call.
pub fn udp_send_batch<'a, H: ReactorHost + UdpBatchHost, B: UdpBatch>(
  driver: &'a H,
  sock: &'a Sock<H>,
  batch: B,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), batch),
    };
    let want = batch.batch_len().min(BATCH_MAX);
    if want == 0 {
      return (Ok(0), batch);
    }
    let mut slice_li = [IoSliceRaw::EMPTY; BATCH_MAX];
    let mut addr_li = [META_ZERO.addr; BATCH_MAX];
    let (raw, cnt) = batch.into_raw_batch(&mut slice_li[..want], &mut addr_li[..want]);
    let guard = BatchGuard::<B>::new(raw);
    if cnt == 0 {
      return (Ok(0), guard.restore());
    }
    let ready = sock.ready();
    loop {
      // A fresh socket assumes write readiness, so the first batch reaches the
      // kernel directly; only a `WouldBlock` clears the bit and parks.
      if !ready.has(H::WRITE_MASK)
        && let Err(err) = wait_write(sock).await
      {
        return (Err(err), guard.restore());
      }
      // The cache is read after the park, so a `udp_connect` that ran on this
      // core while the task waited is already reflected here.
      let peer = sock.cached_peer();
      match send_batch_raw::<H>(fd, peer, &slice_li[..cnt], &addr_li[..cnt]) {
        Some(res) => return (res, guard.restore()),
        None => ready.clear(H::CLEAR_WRITE),
      }
    }
  }
}

/// Sends coalesced segments of `seg_size` bytes each with one system call.
pub fn udp_send_gso<'a, H: ReactorHost + UdpBatchHost, B: IoBuf>(
  driver: &'a H,
  sock: &'a Sock<H>,
  buf: B,
  addr: SocketAddr,
  seg_size: u16,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B> {
  let target = sock_target(driver, sock);
  async move {
    let fd = match target {
      Ok(fd) => fd,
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
    let total = buf.buf_len();
    if total == 0 {
      return (Ok(0), buf);
    }
    let seg = usize::from(seg_size);
    #[cfg(target_os = "linux")]
    let max_payload = max_gso_payload(addr);
    let mut off = 0usize;
    let ready = sock.ready();
    while off < total {
      #[cfg(target_os = "linux")]
      let gso_on = ready.gso_state.get() != GSO_OFF;
      #[cfg(target_os = "linux")]
      let seg_cap = if gso_on {
        (max_payload / seg).clamp(1, BATCH_MAX)
      } else {
        BATCH_MAX
      };
      #[cfg(not(target_os = "linux"))]
      let seg_cap = BATCH_MAX;
      let mut seg_li: [&[u8]; BATCH_MAX] = [&[]; BATCH_MAX];
      let mut cnt = 0;
      for part in buf.as_init()[off..].chunks(seg).take(seg_cap) {
        seg_li[cnt] = part;
        cnt += 1;
      }
      if !ready.has(H::WRITE_MASK)
        && let Err(err) = wait_write(sock).await
      {
        return (Err(err), buf);
      }
      // Read after the park so a `udp_connect` on this core is reflected.
      let peer = sock.cached_peer();
      #[cfg(target_os = "linux")]
      let res = if gso_on && cnt > 1 {
        send_gso_seg_raw::<H>(fd, sock, &seg_li[..cnt], addr, seg_size)
      } else {
        send_gso_raw::<H>(fd, peer, &seg_li[..cnt], addr, seg_size)
      };
      #[cfg(not(target_os = "linux"))]
      let res = send_gso_raw::<H>(fd, peer, &seg_li[..cnt], addr, seg_size);
      match res {
        Some(Ok(0)) => {
          return (
            Err(IoError::from(io::Error::new(
              io::ErrorKind::WriteZero,
              TXT_ZERO_PROGRESS,
            ))),
            buf,
          );
        }
        Some(Ok(n)) => off += n,
        Some(Err(err)) => return (Err(err), buf),
        None => ready.clear(H::CLEAR_WRITE),
      }
    }
    (Ok(off), buf)
  }
}

/// Tries one receive without waiting.
pub fn try_recv_from<H: ReactorHost>(
  driver: &H,
  sock: &Sock<H>,
  buf: &mut [u8],
) -> Option<IoResult<(usize, SocketAddr)>> {
  let fd = match sock_target(driver, sock) {
    Ok(fd) => fd,
    Err(err) => return Some(Err(err)),
  };
  recv_from_raw(fd, buf.as_mut_ptr(), buf.len())
}

/// Tries one send without waiting.
pub fn try_send_to<H: ReactorHost>(
  driver: &H,
  sock: &Sock<H>,
  buf: &[u8],
  addr: SocketAddr,
) -> Option<IoResult<usize>> {
  let fd = match sock_target(driver, sock) {
    Ok(fd) => fd,
    Err(err) => return Some(Err(err)),
  };
  send_to_raw::<H>(fd, buf.as_ptr(), buf.len(), addr)
}

/// Tries one batched receive without waiting.
pub fn try_recv_batch<H: ReactorHost + UdpBatchHost>(
  driver: &H,
  sock: &Sock<H>,
  buf_li: &mut [&mut [u8]],
  meta_li: &mut [UdpPktMeta],
) -> Option<IoResult<usize>> {
  let fd = match sock_target(driver, sock) {
    Ok(fd) => fd,
    Err(err) => return Some(Err(err)),
  };
  let cnt = buf_li.len().min(meta_li.len()).min(BATCH_MAX);
  if cnt == 0 {
    return Some(Ok(0));
  }
  let mut slice_li = [IoSliceMutRaw::EMPTY; BATCH_MAX];
  for (slot, buf) in slice_li.iter_mut().zip(buf_li.iter_mut()).take(cnt) {
    *slot = IoSliceMutRaw {
      ptr: buf.as_mut_ptr(),
      len: buf.len(),
    };
  }
  recv_batch_raw::<H>(fd, &mut slice_li[..cnt], &mut meta_li[..cnt])
}

/// Tries one batched send without waiting.
pub fn try_send_batch<H: ReactorHost + UdpBatchHost>(
  driver: &H,
  sock: &Sock<H>,
  pkt_li: &[&[u8]],
  addr_li: &[SocketAddr],
) -> Option<IoResult<usize>> {
  let fd = match sock_target(driver, sock) {
    Ok(fd) => fd,
    Err(err) => return Some(Err(err)),
  };
  if pkt_li.is_empty() {
    return Some(Ok(0));
  }
  // Packets without any destination would silently disappear, so the queue
  // shape is rejected instead of reporting a bogus zero-send.
  if addr_li.is_empty() {
    return Some(Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_BATCH_ADDR,
    ))));
  }
  let cnt = if addr_li.len() == 1 {
    pkt_li.len().min(BATCH_MAX)
  } else {
    pkt_li.len().min(addr_li.len()).min(BATCH_MAX)
  };
  let mut slice_li = [IoSliceRaw::EMPTY; BATCH_MAX];
  for (slot, pkt) in slice_li.iter_mut().zip(pkt_li).take(cnt) {
    *slot = IoSliceRaw {
      ptr: pkt.as_ptr(),
      len: pkt.len(),
    };
  }
  send_batch_raw::<H>(fd, sock.cached_peer(), &slice_li[..cnt], addr_li)
}

/// Tries one coalesced send without waiting.
pub fn try_send_gso<H: ReactorHost + UdpBatchHost>(
  driver: &H,
  sock: &Sock<H>,
  seg_li: &[&[u8]],
  addr: SocketAddr,
  seg_size: u16,
) -> Option<IoResult<usize>> {
  let fd = match sock_target(driver, sock) {
    Ok(fd) => fd,
    Err(err) => return Some(Err(err)),
  };
  if seg_size == 0 {
    return Some(Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_SEG_ZERO,
    ))));
  }
  if seg_li.is_empty() {
    return Some(Ok(0));
  }
  // A table wider than one syscall cannot be split transparently: the caller
  // would never learn that the tail stayed behind, so the shape is rejected.
  if seg_li.len() > BATCH_MAX {
    return Some(Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_BATCH_CAP,
    ))));
  }
  #[cfg(target_os = "linux")]
  if sock.ready().gso_state.get() != GSO_OFF && seg_li.len() > 1 {
    return send_gso_seg_raw::<H>(fd, sock, seg_li, addr, seg_size);
  }
  send_gso_raw::<H>(fd, sock.cached_peer(), seg_li, addr, seg_size)
}

/// Implements [`hio_trait::UdpDriver`] for one readiness-backend driver.
///
/// The datagram contract is identical on both readiness backends: every call
/// forwards to the shared engine, and only the loop's batched system calls
/// differ, which [`UdpBatchHost`] already isolates. One declarative expansion
/// therefore keeps the forwarded calls from drifting between the backends.
///
/// `$sock` must be a tuple newtype carrying one shared reactor handle in
/// field `0`.
#[macro_export]
macro_rules! udp_driver_impl {
  ($driver:ty, $sock:path) => {
    impl ::hio_trait::UdpDriver for $driver {
      fn udp_bind(&self, sock: &$sock, addr: ::std::net::SocketAddr) -> ::hio_trait::IoResult<()> {
        $crate::udp::udp_bind(self, &sock.0, addr)
      }

      fn udp_connect(
        &self,
        sock: &$sock,
        addr: ::std::net::SocketAddr,
      ) -> ::hio_trait::IoResult<()> {
        $crate::udp::udp_connect(self, &sock.0, addr)
      }

      fn udp_local_addr(&self, sock: &$sock) -> ::hio_trait::IoResult<::std::net::SocketAddr> {
        $crate::udp::udp_local_addr(self, &sock.0)
      }

      fn set_gro(&self, sock: &$sock, enabled: bool) -> ::hio_trait::IoResult<()> {
        $crate::udp::set_gro(self, &sock.0, enabled)
      }

      fn gso_max_seg(&self, sock: &$sock) -> u16 {
        $crate::udp::gso_max_seg(self, &sock.0)
      }

      fn set_tos_ecn(&self, sock: &$sock, tos: u8) -> ::hio_trait::IoResult<()> {
        $crate::udp::set_tos_ecn(self, &sock.0, tos)
      }

      fn set_ttl(&self, sock: &$sock, ttl: u32) -> ::hio_trait::IoResult<()> {
        $crate::udp::set_ttl(self, &sock.0, ttl)
      }

      fn dont_frag_ok(&self, sock: &$sock) -> bool {
        $crate::udp::dont_frag_ok(self, &sock.0)
      }

      fn udp_recv_from<'a, B: ::hio_trait::IoBufMut>(
        &'a self,
        sock: &'a $sock,
        buf: B,
      ) -> impl ::core::future::Future<
        Output = ::hio_trait::BufResult<(usize, ::std::net::SocketAddr), B>,
      > + use<'a, B> {
        $crate::udp::udp_recv_from(self, &sock.0, buf)
      }

      fn udp_recv_meta_from<'a, B: ::hio_trait::IoBufMut>(
        &'a self,
        sock: &'a $sock,
        buf: B,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<::hio_trait::UdpPktMeta, B>>
      + use<'a, B> {
        $crate::udp::udp_recv_meta_from(self, &sock.0, buf)
      }

      fn udp_send_to<'a, B: ::hio_trait::IoBuf>(
        &'a self,
        sock: &'a $sock,
        buf: B,
        addr: ::std::net::SocketAddr,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::udp::udp_send_to(self, &sock.0, buf, addr)
      }

      fn udp_send_connected<'a, B: ::hio_trait::IoBuf>(
        &'a self,
        sock: &'a $sock,
        buf: B,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        // The shared call omits the destination, which is the only form a
        // connected socket accepts on every platform.
        $crate::udp::udp_send_connected(self, &sock.0, buf)
      }

      fn try_send_connected(
        &self,
        sock: &$sock,
        buf: &[u8],
      ) -> Option<::hio_trait::IoResult<usize>> {
        $crate::udp::try_send_connected(self, &sock.0, buf)
      }

      fn udp_recv_batch<'a, B: ::hio_trait::UdpBatchMut>(
        &'a self,
        sock: &'a $sock,
        batch: B,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::udp::udp_recv_batch(self, &sock.0, batch)
      }

      fn udp_send_batch<'a, B: ::hio_trait::UdpBatch>(
        &'a self,
        sock: &'a $sock,
        batch: B,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::udp::udp_send_batch(self, &sock.0, batch)
      }

      fn udp_send_gso<'a, B: ::hio_trait::IoBuf>(
        &'a self,
        sock: &'a $sock,
        buf: B,
        addr: ::std::net::SocketAddr,
        seg_size: u16,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::udp::udp_send_gso(self, &sock.0, buf, addr, seg_size)
      }

      fn try_recv_from(
        &self,
        sock: &$sock,
        buf: &mut [u8],
      ) -> Option<::hio_trait::IoResult<(usize, ::std::net::SocketAddr)>> {
        $crate::udp::try_recv_from(self, &sock.0, buf)
      }

      fn try_send_to(
        &self,
        sock: &$sock,
        buf: &[u8],
        addr: ::std::net::SocketAddr,
      ) -> Option<::hio_trait::IoResult<usize>> {
        $crate::udp::try_send_to(self, &sock.0, buf, addr)
      }

      fn try_recv_batch(
        &self,
        sock: &$sock,
        buf_li: &mut [&mut [u8]],
        meta_li: &mut [::hio_trait::UdpPktMeta],
      ) -> Option<::hio_trait::IoResult<usize>> {
        $crate::udp::try_recv_batch(self, &sock.0, buf_li, meta_li)
      }

      fn try_send_batch(
        &self,
        sock: &$sock,
        pkt_li: &[&[u8]],
        addr_li: &[::std::net::SocketAddr],
      ) -> Option<::hio_trait::IoResult<usize>> {
        $crate::udp::try_send_batch(self, &sock.0, pkt_li, addr_li)
      }

      fn try_send_gso(
        &self,
        sock: &$sock,
        seg_li: &[&[u8]],
        addr: ::std::net::SocketAddr,
        seg_size: u16,
      ) -> Option<::hio_trait::IoResult<usize>> {
        $crate::udp::try_send_gso(self, &sock.0, seg_li, addr, seg_size)
      }
    }
  };
}
