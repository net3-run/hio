#![cfg(all(target_os = "linux", feature = "udp"))]

//! Linux `io_uring` UDP primitives.
//!
//! Two paths serve the same socket handles. The asynchronous path submits one
//! `IORING_OP_RECVMSG` or `IORING_OP_SENDMSG` entry and parks the task until the
//! kernel finishes, which keeps every buffer alive through its owner token. The
//! non-blocking path issues one `recvfrom`, `sendto`, `recvmmsg`, `sendmmsg` or
//! `sendmsg` call and returns at once, so a reactor can drain a burst without
//! paying a wake-up per datagram.
//!
//! Both paths share the ancillary decoding: receive-side coalescing reports the
//! segment size through `SOL_UDP`/`UDP_GRO`, and the traffic-class byte arrives
//! through `IP_TOS` or `IPV6_TCLASS`. Sends coalesce through
//! `SOL_UDP`/`UDP_SEGMENT`, and a socket whose kernel rejects that offload latches
//! it off for good so later sends fall back to one datagram per segment.
//!
//! A managed receive adds a third shape on top of the asynchronous one: the
//! socket keeps one multishot `recvmsg` entry armed, the kernel selects blocks
//! from the managed pool's provided buffer ring, and every completion is parsed
//! into a pooled payload with its source address and ancillary metadata. A
//! kernel that rejects the form retires it for the whole loop, and every managed
//! receive then runs the single-shot `recvmsg` entry instead. That managed
//! shape lives in a focused submodule beside this file.

#[cfg(all(feature = "udp", feature = "tcp"))]
use std::{
  cell::Cell,
  collections::VecDeque,
  pin::Pin,
  ptr::copy_nonoverlapping,
  rc::Rc,
  sync::atomic::Ordering,
  task::{Context, Poll, Waker},
  time::Duration,
};
use std::{
  cell::RefCell,
  future::Future,
  io,
  mem::{MaybeUninit, align_of, size_of, zeroed},
  net::{Ipv4Addr, SocketAddr, SocketAddrV4},
  ptr::null_mut,
  slice::from_raw_parts_mut,
};

use hio_posix::{
  net::SockAddrBuf,
  net_ext::{BATCH_MAX, CTRL_BYTE_CNT, CTRL_WORD_CNT, decode_cmsg},
};
#[cfg(all(feature = "udp", feature = "tcp"))]
use hio_slab::{GenSlab, ReadyKey, Slab};
use hio_trait::{IoError, IoResult, UdpPktMeta, text::TXT_BATCH_CAP};
#[cfg(all(feature = "udp", feature = "tcp"))]
use libc::{EINVAL, ENOBUFS, EOPNOTSUPP};
use libc::{c_int, c_uint};

#[cfg(all(feature = "udp", feature = "tcp"))]
use crate::{
  bufring::PbufRing,
  cancel::closed_err,
  recvm::{UDATA_RECVMSG_BASE, decode_cqe},
  uring::{
    DriverInner, MULTI_READY_MAX,
    abi::{Cqe, IoUringRecvmsgOut},
  },
  waiter::{MultiWaker, defer_parked_recvmsg_drop, release_parked},
};
use crate::{
  net::{SharedFd, UringBufPool, UringManagedBuf, UringSock},
  uring::{UringDriver, abi::Sqe},
};

#[cfg(feature = "tcp")]
pub(crate) mod recvmsg;
#[cfg(feature = "tcp")]
use self::recvmsg::udp_recvmsg_managed;

/// Largest number of segments one coalesced send may carry.
///
/// Linux caps one `sendmsg` at `UDP_MAX_SEGMENTS` (64) segments, so this bounds
/// a send window rather than the payload size of one segment.
const GSO_MAX_SEG_CNT: usize = 64;

/// Message returned when a batched send names no destination for its packets.
const TXT_BATCH_ADDR: &str =
  "a batched send needs one destination per packet or one broadcast address";

/// Invariant message of a live message-slot guard.
const TXT_SLOT_GUARD: &str = "a live guard owns its message slot";

const _: () = assert!(align_of::<[u64; CTRL_WORD_CNT]>() >= align_of::<libc::cmsghdr>());

/// Validates a coalesced send against the one-syscall batch cap.
///
/// A wider segment table would be silently truncated and the caller would never
/// learn that its tail stayed behind, so the shape is rejected with the same
/// `InvalidInput` kind a scatter/gather table over the `IOV_MAX` reports.
fn check_gso_cap(seg_cnt: usize) -> IoResult<()> {
  if seg_cnt > BATCH_MAX {
    return Err(IoError::from(io::Error::new(
      io::ErrorKind::InvalidInput,
      TXT_BATCH_CAP,
    )));
  }
  Ok(())
}

/// Borrows the initialized prefix of an uninitialized stack buffer.
///
/// # Safety
///
/// The first `len` slots of `buf` must have been written.
unsafe fn init_prefix<T>(buf: &mut [MaybeUninit<T>], len: usize) -> &mut [T] {
  // SAFETY: forwarded from this function's contract; only initialized slots are
  // exposed through the returned slice.
  unsafe { from_raw_parts_mut(buf.as_mut_ptr().cast::<T>(), len) }
}

/// Metadata of a batch slot the kernel did not fill.
const META_ZERO: UdpPktMeta = UdpPktMeta {
  addr: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)),
  len: 0,
  gso_seg: 0,
  ecn: 0,
  truncated: false,
};

/// Converts `MSG_*` flags to the type `sendmmsg` and `recvmmsg` expect.
///
/// glibc declares the flag argument as `c_int` while musl declares it as
/// `c_uint`, so the conversion is selected at compile time and disappears.
#[cfg(target_env = "musl")]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_uint {
  flag as c_uint
}

#[cfg(not(target_env = "musl"))]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_int {
  flag
}

/// Sums the payload lengths of the first `cnt` segments of a coalesced send.
fn batch_byte_cnt(seg_li: &[&[u8]], cnt: usize) -> usize {
  seg_li.iter().take(cnt).map(|seg| seg.len()).sum()
}

mod batch;
mod driver;
mod guard;
mod op;
