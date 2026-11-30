//! One-call datagram batches.

use std::{
  io,
  mem::MaybeUninit,
  net::SocketAddr,
  os::fd::RawFd,
  slice::{from_raw_parts, from_raw_parts_mut},
};

use hio_posix::{
  net::SockAddrBuf,
  net_ext::{BATCH_MAX, CTRL_WORD_CNT},
};
use hio_trait::{IoError, IoResult, IoSliceMutRaw, IoSliceRaw, UdpPktMeta};
use libc::{MSG_TRUNC, iovec};

use super::{
  META_ZERO, TXT_BATCH_ADDR,
  msg::{MsghdrX, fill_recv_msg_x, fill_send_msg_x, take_recv_meta},
  raw::check_dest,
};
use crate::host::ReactorHost;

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
pub(super) fn recv_batch_raw<H: ReactorHost + UdpBatchHost>(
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
pub(super) fn send_batch_raw<H: ReactorHost + UdpBatchHost>(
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
