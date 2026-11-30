use std::{fs::File, os::fd::OwnedFd, task::Waker};

use hio_slab::Slab;

use super::*;
use crate::bufring::PbufRing;

/// Descriptor the entry owns without ever reaching the kernel.
fn probe_fd() -> OwnedFd {
  File::open("/dev/null")
    .expect("the tests need /dev/null")
    .into()
}

/// Armed entry over one stand-in descriptor and an inert ring.
fn armed_entry() -> MultiRecv {
  MultiRecv {
    fd: Some(SharedFd::from_test_fd(probe_fd())),
    fixed_idx: None,
    pbuf: PbufRing::inert(),
    ready_li: VecDeque::new(),
    waker: MultiWaker::new(),
    armed: true,
    retired: false,
    cancelling: false,
    closing: false,
    paused: false,
    eof: false,
    terminal: None,
  }
}

/// A plain completion selects no block and ends the entry.
#[test]
fn a_plain_completion_selects_no_block() {
  let cqe = decode_cqe(0);
  assert!(!cqe.more);
  assert_eq!(cqe.bid, None);
}

/// A continuing completion keeps the entry armed.
#[test]
fn a_continuing_completion_reports_more() {
  assert!(decode_cqe(IORING_CQE_F_MORE).more);
}

/// The buffer bit owns the upper half of the flags.
#[test]
fn a_selected_block_reports_its_identifier() {
  let flag = IORING_CQE_F_BUFFER | (7 << IORING_CQE_BUFFER_SHIFT);
  let cqe = decode_cqe(flag);
  assert_eq!(cqe.bid, Some(7));
  assert!(!cqe.more);
}

/// A multishot receive that selected a block reports both bits at once.
#[test]
fn a_multishot_block_reports_both() {
  let flag = IORING_CQE_F_MORE | IORING_CQE_F_BUFFER | (0x1234 << IORING_CQE_BUFFER_SHIFT);
  let cqe = decode_cqe(flag);
  assert!(cqe.more);
  assert_eq!(cqe.bid, Some(0x1234));
}

/// A full queue keeps the entry armed until the kernel confirms the cancel.
#[test]
fn a_paused_entry_stays_armed_until_the_cancel_completes() {
  let mut slab = GenSlab::new();
  let mut fd_slab = Slab::new();
  let key = slab.insert(armed_entry());
  let tag = recv_udata(key);
  slab
    .get_mut(key)
    .unwrap()
    .ready_li
    .extend((0..MULTI_READY_MAX).map(|_| RecvItem::Enobufs));
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  let data_flag = IORING_CQE_F_MORE | IORING_CQE_F_BUFFER;
  assert!(apply_recv_completion(
    &mut slab,
    &mut need_arm_li,
    &mut cancel_li,
    &mut fd_slab,
    Cqe {
      user_data: tag,
      res: 4,
      flag: data_flag
    },
    &mut waker_li,
  ));
  assert_eq!(cancel_li, vec![tag], "a full queue asks the kernel to stop");
  let entry = slab.get(key).unwrap();
  assert!(
    entry.armed,
    "the kernel still owns the entry and its blocks"
  );
  assert!(entry.cancelling);
  // Completions already selected before the cancel arrived must neither arm
  // a second cancel nor clear the bookkeeping early.
  assert!(apply_recv_completion(
    &mut slab,
    &mut need_arm_li,
    &mut cancel_li,
    &mut fd_slab,
    Cqe {
      user_data: tag,
      res: 4,
      flag: data_flag
    },
    &mut waker_li,
  ));
  assert_eq!(cancel_li, vec![tag], "one cancel covers the entry");
  assert!(slab.get(key).unwrap().armed);
  // The cancel's own completion is the only one allowed to disarm it.
  assert!(apply_recv_completion(
    &mut slab,
    &mut need_arm_li,
    &mut cancel_li,
    &mut fd_slab,
    Cqe {
      user_data: tag,
      res: -libc::ECANCELED,
      flag: 0
    },
    &mut waker_li,
  ));
  assert_eq!(slab.len(), 1, "a paused entry stays for its callers");
  let entry = slab.get(key).unwrap();
  assert!(!entry.armed, "the last completion disarms it");
  assert!(!entry.cancelling);
}

/// A closing entry stays listed while the kernel still owes completions.
#[test]
fn a_closing_entry_leaves_only_after_its_last_completion() {
  let mut slab = GenSlab::new();
  let mut fd_slab = Slab::new();
  let key = slab.insert(armed_entry());
  let tag = recv_udata(key);
  {
    let entry = slab.get_mut(key).unwrap();
    entry.closing = true;
    entry.fd = None;
  }
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_recv_completion(
    &mut slab,
    &mut need_arm_li,
    &mut cancel_li,
    &mut fd_slab,
    Cqe {
      user_data: tag,
      res: 4,
      flag: IORING_CQE_F_MORE | IORING_CQE_F_BUFFER
    },
    &mut waker_li,
  ));
  assert_eq!(slab.len(), 1, "an armed close waits in the list");
  assert!(
    slab.get(key).unwrap().armed,
    "a continuing completion leaves it armed"
  );
  assert!(apply_recv_completion(
    &mut slab,
    &mut need_arm_li,
    &mut cancel_li,
    &mut fd_slab,
    Cqe {
      user_data: tag,
      res: 0,
      flag: 0
    },
    &mut waker_li,
  ));
  assert!(slab.is_empty(), "the last completion retires it");
}

/// A peer reset ends one socket without retiring the multishot form.
#[test]
fn a_connection_reset_leaves_the_multishot_form_alone() {
  let mut slab = GenSlab::new();
  let mut fd_slab = Slab::new();
  let key = slab.insert(armed_entry());
  let tag = recv_udata(key);
  slab
    .get_mut(key)
    .unwrap()
    .waker
    .park(0, &Waker::noop().clone());
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_recv_completion(
    &mut slab,
    &mut need_arm_li,
    &mut cancel_li,
    &mut fd_slab,
    Cqe {
      user_data: tag,
      res: -libc::ECONNRESET,
      flag: 0
    },
    &mut waker_li,
  ));
  assert_eq!(waker_li.len(), 1, "the parked caller observes the failure");
  let entry = slab.get(key).unwrap();
  assert_eq!(entry.ready_li.len(), 1);
  assert!(matches!(entry.ready_li.front(), Some(RecvItem::Err(_))));
  assert!(
    !matches!(entry.idle_item(), Some(RecvItem::Unsupported)),
    "a per-socket error never reports the form as unsupported"
  );
  assert!(!entry.retired, "the form stays available for other sockets");
  assert_eq!(entry.terminal, Some(libc::ECONNRESET));
  assert!(!entry.armed, "the kernel ended this socket's entry");
}

/// The identifier range stays above every other completion tag.
#[test]
fn receive_identifier_stays_inside_the_range() {
  let slab = {
    let mut slab = GenSlab::new();
    let _ = slab.insert(armed_entry());
    slab
  };
  let key = slab.iter().next().map(|(key, _)| key).unwrap();
  let tag = recv_udata(key);
  assert!((UDATA_RECV_BASE..=UDATA_RECV_MAX).contains(&tag));
  assert_eq!(recv_key(tag), key);
}
