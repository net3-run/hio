//! Pure-logic tests of the multishot `recvmsg` completion machinery.
//!
//! The kernel writes one `IoUringRecvmsgOut` header, the reserved address and
//! ancillary regions and the payload into every selected block, and the
//! completion result covers exactly that stride. The parse must hand out the
//! reported lengths and the payload tail, refuse a block the kernel never
//! filled, decode the source address and ancillary metadata, and retire the
//! form both for an old kernel that executes the entry single-shot and for one
//! that rejects it outright.

use std::{
  fs::File,
  io::ErrorKind,
  mem::size_of,
  net::{Ipv4Addr, SocketAddr},
  os::fd::OwnedFd,
  ptr::copy_nonoverlapping,
  slice::{from_raw_parts, from_raw_parts_mut},
};

use hio_slab::{GenSlab, Slab};
use hio_trait::IoSliceRaw;
use libc::{EINVAL, IP_TOS, IPPROTO_IP, SOL_UDP};

use super::{batch::send_batch_raw, *};
use crate::uring::abi::{IORING_CQE_BUFFER_SHIFT, IORING_CQE_F_BUFFER};

/// `SOL_UDP` option that reports the coalesced segment size.
const UDP_GRO_OPT: i32 = 104;

/// Port the synthetic peer address names.
const PEER_PORT: u16 = 5555;

/// Segment size the synthetic ancillary message reports.
const GRO_SEG: i32 = 1200;

/// ECN codepoint the synthetic ancillary message reports.
const TOS_ECN: i32 = 3;

/// Octets of the synthetic peer address.
const PEER_IP: [u8; 4] = [10, 0, 0, 7];

/// Descriptor the entry owns without ever reaching the kernel.
fn probe_fd() -> OwnedFd {
  File::open("/dev/null")
    .expect("the tests need /dev/null")
    .into()
}

/// Armed entry over one stand-in descriptor and an inert ring.
fn armed_entry() -> MultiRecvMsg {
  MultiRecvMsg {
    fd: Some(SharedFd::from_test_fd(probe_fd())),
    fixed_idx: None,
    pbuf: PbufRing::inert(),
    // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
    // the pump restates every field the kernel reads before it arms the entry.
    msg: Box::new(unsafe { zeroed() }),
    ready_li: VecDeque::new(),
    waker: MultiWaker::new(),
    armed: true,
    retired: false,
    cancelling: false,
    closing: false,
    terminal: None,
  }
}

/// Serializes one kernel header ahead of the reserved regions of `block`.
fn put_hdr(block: &mut Vec<u8>, namelen: u32, controllen: u32, payloadlen: u32, flag: u32) {
  block.extend_from_slice(&namelen.to_ne_bytes());
  block.extend_from_slice(&controllen.to_ne_bytes());
  block.extend_from_slice(&payloadlen.to_ne_bytes());
  block.extend_from_slice(&flag.to_ne_bytes());
  block.resize(RECVMSG_HEAD_RESERVE, 0);
}

/// Writes one ancillary message at `off` and reports the bytes it occupies.
///
/// The header is written through the real `cmsghdr` layout, so the test follows
/// whichever length field the C library of the target uses.
fn put_cmsg(block: &mut [u8], off: usize, level: i32, kind: i32, data: &[u8]) -> usize {
  // SAFETY: `off` is eight-byte aligned inside `block` and the caller keeps the
  // whole message inside it, so the header and its payload are writable.
  let cmsg = unsafe { block.as_mut_ptr().add(off).cast::<libc::cmsghdr>() };
  // SAFETY: the same bounds as above; `data.len()` bytes follow the header
  // inside the control region.
  unsafe {
    (*cmsg).cmsg_len = libc::CMSG_LEN(data.len() as u32) as _;
    (*cmsg).cmsg_level = level;
    (*cmsg).cmsg_type = kind;
    copy_nonoverlapping(data.as_ptr(), libc::CMSG_DATA(cmsg), data.len());
  }
  // SAFETY: `CMSG_SPACE` only computes an alignment-padded length and is
  // declared unsafe by `libc` because its C macro form may index an array.
  unsafe { libc::CMSG_SPACE(data.len() as u32) as usize }
}

/// Builds one filled block holding an IPv4 peer, one `IP_TOS` and one
/// `SOL_UDP`/`UDP_GRO` message and `payload`.
fn filled_block(payload: &[u8]) -> Vec<u8> {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  // SAFETY: `ctrl` is `u64` aligned and the two messages fit inside it, as the
  // compile-time assertions of the module prove.
  let ctrl_bytes = unsafe { from_raw_parts_mut(ctrl.as_mut_ptr().cast::<u8>(), CTRL_BYTE_CNT) };
  let mut ctrl_len = put_cmsg(ctrl_bytes, 0, IPPROTO_IP, IP_TOS, &TOS_ECN.to_ne_bytes());
  ctrl_len += put_cmsg(
    ctrl_bytes,
    ctrl_len,
    SOL_UDP,
    UDP_GRO_OPT,
    &GRO_SEG.to_ne_bytes(),
  );
  let mut block = Vec::new();
  put_hdr(
    &mut block,
    size_of::<libc::sockaddr_in>() as u32,
    ctrl_len as u32,
    payload.len() as u32,
    0,
  );
  // A Linux `sockaddr_in` starts with the family word, then the port in network
  // order, then the four address octets; the field is written byte-wise so the
  // block needs no address alignment of its own.
  let name_off = size_of::<IoUringRecvmsgOut>();
  block[name_off..name_off + 2].copy_from_slice(&(libc::AF_INET as u16).to_ne_bytes());
  block[name_off + 2..name_off + 4].copy_from_slice(&PEER_PORT.to_be_bytes());
  block[name_off + 4..name_off + 8].copy_from_slice(&PEER_IP);
  let ctrl_off = name_off + RECVMSG_NAME_RESERVE;
  block[ctrl_off..ctrl_off + ctrl_len].copy_from_slice(&ctrl_bytes[..ctrl_len]);
  block.extend_from_slice(payload);
  block
}

/// Copies `byte_li` into eight-byte-aligned storage.
///
/// The kernel hands out blocks from page-aligned arenas, so the ancillary walk
/// may read `cmsghdr` values in place; a plain `Vec<u8>` only guarantees byte
/// alignment, which is why the synthetic blocks are copied here first.
fn aligned(byte_li: &[u8]) -> (Vec<u64>, usize) {
  let mut word_li = vec![0u64; byte_li.len().div_ceil(size_of::<u64>())];
  // SAFETY: the vector owns `word_li.len() * 8` bytes, so `byte_li.len()` bytes
  // fit at its base.
  unsafe {
    copy_nonoverlapping(
      byte_li.as_ptr(),
      word_li.as_mut_ptr().cast::<u8>(),
      byte_li.len(),
    );
  }
  let len = byte_li.len();
  (word_li, len)
}

/// A completed block reports its address length and hands out the payload tail.
#[test]
fn a_block_reports_the_name_and_hands_out_the_payload() {
  let mut block = Vec::new();
  put_hdr(&mut block, 16, 0, 5, 0);
  block.extend_from_slice(b"hello");
  let head = parse_recvmsg_out(&block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).unwrap();
  assert_eq!(
    head.namelen, 16,
    "the header reports the peer address length"
  );
  assert_eq!(
    head.controllen, 0,
    "the header reports the ancillary length"
  );
  assert_eq!(
    head.payload, b"hello",
    "the payload starts behind the reservations"
  );
}

/// The reported address length follows the kernel, not the reservation.
///
/// The kernel reports the pre-truncation length, which may exceed the address
/// region the submission reserved; the parse passes it through instead of
/// clamping it to the reservation.
#[test]
fn a_truncated_address_still_reports_its_full_length() {
  let mut block = Vec::new();
  put_hdr(
    &mut block,
    u32::try_from(RECVMSG_NAME_RESERVE).unwrap() + 72,
    0,
    2,
    0,
  );
  block.extend_from_slice(b"ok");
  let head = parse_recvmsg_out(&block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).unwrap();
  assert_eq!(head.namelen, RECVMSG_NAME_RESERVE + 72);
  assert_eq!(head.payload, b"ok");
}

/// A block the kernel never filled past the reservations parses as none.
///
/// The kernel fails the receive with `-EFAULT` instead of writing such a
/// block, so a short block is either a truncated completion of an older kernel
/// or memory the parse must never expose.
#[test]
fn a_block_shorter_than_the_reservation_parses_as_none() {
  assert!(parse_recvmsg_out(&[0u8; 8], RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).is_none());
  let mut block = Vec::new();
  put_hdr(&mut block, 16, 0, 0, 0);
  block.pop();
  assert!(parse_recvmsg_out(&block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).is_none());
}

/// A zero-length datagram fills exactly the reservation and hands out an
/// empty payload instead of refusing the block.
#[test]
fn an_empty_datagram_hands_out_an_empty_payload() {
  let mut block = Vec::new();
  put_hdr(&mut block, 16, 0, 0, 0);
  let head = parse_recvmsg_out(&block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).unwrap();
  assert_eq!(
    head.namelen, 16,
    "the header reports the peer address length"
  );
  assert!(
    head.payload.is_empty(),
    "no payload follows the reservation"
  );
}

/// A completed block decodes its peer address, both ancillary values and the
/// payload.
#[test]
fn a_completed_block_decodes_address_ecn_and_segment() {
  let (word_li, len) = aligned(&filled_block(b"hello"));
  // SAFETY: the vector owns at least `len` initialized bytes and stays alive
  // for the whole call.
  let block = unsafe { from_raw_parts(word_li.as_ptr().cast::<u8>(), len) };
  let (meta, payload) = decode_recvmsg_meta(block).expect("a filled block decodes");
  assert_eq!(
    meta.addr,
    SocketAddr::from((Ipv4Addr::new(10, 0, 0, 7), PEER_PORT)),
    "the address region decodes to the peer"
  );
  assert_eq!(meta.len, 5, "the reported length covers only the payload");
  assert_eq!(payload, b"hello");
  assert_eq!(meta.ecn, TOS_ECN as u8, "IP_TOS carries the ECN bits");
  assert_eq!(
    meta.gso_seg, GRO_SEG as u16,
    "UDP_GRO carries the segment size"
  );
}

/// A datagram without ancillary data reports zero segment size and ECN.
#[test]
fn a_block_without_ancillary_reports_zero_metadata() {
  let mut block = Vec::new();
  put_hdr(&mut block, 0, 0, 2, 0);
  block.extend_from_slice(b"ok");
  let (word_li, len) = aligned(&block);
  // SAFETY: the vector owns at least `len` initialized bytes and stays alive
  // for the whole call.
  let block = unsafe { from_raw_parts(word_li.as_ptr().cast::<u8>(), len) };
  let (meta, payload) = decode_recvmsg_meta(block).expect("a filled block decodes");
  assert_eq!(payload, b"ok");
  assert_eq!(meta.len, 2);
  assert_eq!(meta.addr, META_ZERO.addr, "an empty name reports no peer");
  assert_eq!(meta.ecn, 0);
  assert_eq!(meta.gso_seg, 0);
}

/// A datagram completion without a continuation is the single-shot signature:
/// the kernel executed the submission one-shot, so the entry and the whole loop
/// retire the form.
///
/// The block the old kernel selected holds a raw payload without the kernel
/// header, so it is recycled unparsed and the entry stops re-arming while the
/// single-shot managed receive keeps the socket served.
#[test]
fn a_completion_without_more_retires_the_form() {
  let mut slab = GenSlab::new();
  let mut fd_slab = Slab::new();
  let key = slab.insert(armed_entry());
  let tag = recvmsg_udata(key);
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  let mut multi_off = false;
  assert!(apply_recvmsg_completion(
    &mut slab,
    RecvmsgQueue {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut cancel_li,
    },
    &mut fd_slab,
    &mut multi_off,
    Cqe {
      user_data: tag,
      res: 8,
      flag: IORING_CQE_F_BUFFER | (3 << IORING_CQE_BUFFER_SHIFT),
    },
    &mut waker_li,
  ));
  let entry = slab
    .get(key)
    .expect("a retired entry stays for its callers");
  assert!(!entry.armed, "the ending completion disarms the entry");
  assert!(entry.retired, "the single-shot signature retires the form");
  assert!(
    entry.ready_li.is_empty(),
    "a raw payload is never handed out"
  );
  assert!(
    need_arm_li.contains(&key),
    "the ended entry leaves through the queue"
  );
  assert!(cancel_li.is_empty(), "a retired entry asks for no cancel");
  assert!(
    multi_off,
    "one old kernel is the same for every socket of the loop"
  );
}

/// A completion the kernel rejected with `EINVAL` retires the form for the loop.
///
/// The rejection describes the kernel, so no other datagram socket of the loop
/// may pay another failing arm; every managed receive drops to the single-shot
/// path from then on.
#[test]
fn an_einval_completion_retires_the_form_for_the_loop() {
  let mut slab = GenSlab::new();
  let mut fd_slab = Slab::new();
  let key = slab.insert(armed_entry());
  let tag = recvmsg_udata(key);
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  let mut multi_off = false;
  assert!(apply_recvmsg_completion(
    &mut slab,
    RecvmsgQueue {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut cancel_li,
    },
    &mut fd_slab,
    &mut multi_off,
    Cqe {
      user_data: tag,
      res: -EINVAL,
      flag: 0,
    },
    &mut waker_li,
  ));
  let entry = slab.get(key).expect("the entry stays for its callers");
  assert!(entry.retired, "the rejected form retires the entry");
  assert!(
    multi_off,
    "the loop remembers the rejection for every socket"
  );
  assert!(entry.ready_li.is_empty(), "a rejection queues no datagram");
}

/// A fresh entry serves nothing until the kernel reports a datagram.
#[test]
fn a_fresh_entry_is_armed_and_empty() {
  let entry = armed_entry();
  assert!(entry.is_armed());
  assert!(!entry.wants_arm(), "an armed entry needs no arm entry");
  assert!(entry.idle_outcome().is_none(), "an armed entry is not idle");
}

/// A queued batch without any destination is rejected, not silently dropped.
#[test]
fn a_batch_without_destinations_is_rejected() {
  let pkt_li = [IoSliceRaw {
    ptr: b"ping".as_ptr(),
    len: 4,
  }];
  let res = send_batch_raw(-1, &pkt_li, &[]);
  let Some(Err(err)) = res else {
    panic!("a destination-less batch must fail before any syscall");
  };
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

/// An empty queue stays a zero-send, and one broadcast address covers the batch.
#[test]
fn an_empty_batch_reports_zero_before_any_destination_check() {
  let res = send_batch_raw(-1, &[], &[]);
  assert_eq!(res, Some(Ok(0)), "an empty queue is not a wait");
}

/// A coalesced send wider than one syscall is rejected by the cap check.
#[test]
fn a_gso_table_over_the_batch_cap_is_rejected() {
  assert!(check_gso_cap(BATCH_MAX).is_ok(), "the cap itself fits");
  let err = check_gso_cap(BATCH_MAX + 1).expect_err("the surplus table is rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}
