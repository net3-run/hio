//! Single-datagram system calls and the coalesced send fallback.

use std::{
  io, mem::MaybeUninit, net::SocketAddr, os::fd::RawFd, ptr::from_mut, slice::from_raw_parts,
};

#[cfg(target_os = "linux")]
use hio_posix::net_ext::{GSO_OFF, is_gso_err, put_seg_cmsg};
use hio_posix::{
  err::{interrupted, would_block},
  net::SockAddrBuf,
  net_ext::{BATCH_MAX, CTRL_BYTE_CNT, CTRL_WORD_CNT, same_sock_addr, sock_peer},
};
#[cfg(target_os = "linux")]
use hio_trait::net_ext::max_gso_payload;
use hio_trait::{IoError, IoResult, IoSliceRaw, UdpPktMeta, text::TXT_SEG_ZERO};
#[cfg(target_os = "linux")]
use libc::sendmsg;
use libc::{EISCONN, MSG_DONTWAIT, iovec, recvfrom, recvmsg, send, sendto};

use super::{
  batch::UdpBatchHost,
  msg::{MsghdrX, fill_send_msg_x, take_recv_meta},
};
use crate::host::ReactorHost;
#[cfg(target_os = "linux")]
use crate::net::Sock;

/// Receives one datagram without waiting.
///
/// `dst` must name `cap` writable bytes owned by the caller. `None` is returned
/// strictly when the kernel reports `WouldBlock`.
pub(super) fn recv_from_raw(
  fd: RawFd,
  dst: *mut u8,
  cap: usize,
) -> Option<IoResult<(usize, SocketAddr)>> {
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
pub(super) fn check_dest(peer: Option<SocketAddr>, addr_li: &[SocketAddr]) -> IoResult<()> {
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
pub(super) fn send_to_raw<H: ReactorHost>(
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
pub(super) fn send_connected_raw<H: ReactorHost>(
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
pub(super) fn recv_meta_from_raw(
  fd: RawFd,
  dst: *mut u8,
  cap: usize,
) -> Option<IoResult<UdpPktMeta>> {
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

/// Sends up to [`BATCH_MAX`] coalesced segments in one `sendmsg(UDP_SEGMENT)`.
#[cfg(target_os = "linux")]
pub(super) fn send_gso_seg_raw<H: ReactorHost + UdpBatchHost>(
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
pub(super) fn send_gso_raw<H: ReactorHost + UdpBatchHost>(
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
