//! Message headers, batch header preparation and per-message fallback loops.

use std::{
  io,
  mem::{self, MaybeUninit, size_of},
  ops::{Deref, DerefMut},
  os::fd::RawFd,
  ptr::{from_mut, null_mut},
};

use hio_posix::{
  err::{interrupted, would_block},
  net::SockAddrBuf,
  net_ext::{CTRL_BYTE_CNT, CTRL_WORD_CNT, decode_cmsg},
};
use hio_trait::{IoError, IoResult, IoSliceMutRaw, IoSliceRaw, UdpPktMeta};
use libc::{EISCONN, MSG_DONTWAIT, MSG_TRUNC, iovec, msghdr, recvmsg, sendmsg, sockaddr_storage};

use crate::host::ReactorHost;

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
  pub(super) const EMPTY: Self = Self(
    // SAFETY: an all-zero `mmsghdr` is a valid C struct layout.
    unsafe { mem::zeroed() },
  );

  /// Byte count reported by the kernel for this message.
  #[inline]
  pub(super) const fn datalen(&self) -> usize {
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
  pub(super) const EMPTY: Self = Self {
    // SAFETY: an all-zero `msghdr` is a valid value; helpers assign every field
    // the kernel reads before submission.
    hdr: unsafe { mem::zeroed() },
    datalen: 0,
  };

  /// Byte count reported by the kernel for this message.
  #[inline]
  pub(super) const fn datalen(&self) -> usize {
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
pub(super) fn fill_recv_msg_x(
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
pub(super) fn fill_send_msg_x(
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
pub(super) fn take_recv_meta(
  hdr: &MsghdrX,
  sa: &mut SockAddrBuf,
  cap: usize,
) -> IoResult<UdpPktMeta> {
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
