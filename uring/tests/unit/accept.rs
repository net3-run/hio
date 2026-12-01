use std::{
  ffi::c_void,
  fs::File,
  os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd},
  pin::Pin,
  ptr,
  task::{Context, Waker},
};

use hio_trait::{Domain, DriverCfg, SockType};

use super::*;
use crate::UringDriver;

/// Inline caller of a waker list.
fn inline_token(li: &MultiWaker) -> Option<u64> {
  li.first.as_ref().map(|(token, _)| *token)
}

/// Parked callers of a waker list.
fn parked_cnt(li: &MultiWaker) -> usize {
  usize::from(li.first.is_some()) + li.rest_li.len()
}

/// Descriptor the entry owns without ever reaching the kernel.
fn probe_fd() -> OwnedFd {
  File::open("/dev/null")
    .expect("the tests need /dev/null")
    .into()
}

/// Descriptor handed to a fake completion, which takes ownership of it.
fn landed_fd() -> i32 {
  File::open("/dev/null")
    .expect("the tests need /dev/null")
    .into_raw_fd()
}

/// Armed entry over one stand-in descriptor.
fn armed_entry() -> MultiAccept {
  MultiAccept {
    fd: SharedFd::from_test_fd(probe_fd()),
    fixed_idx: None,
    ready_li: VecDeque::new(),
    waker: MultiWaker::new(),
    armed: true,
    retired: false,
    cancelling: false,
  }
}

/// A continuing completion queues its connection and keeps the entry armed.
#[test]
fn connection_keeps_the_entry_armed() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_completion(
    &mut slab,
    &mut need_arm_li,
    &mut cancel_li,
    Cqe {
      user_data: tag,
      res: landed_fd(),
      flag: IORING_CQE_F_MORE
    },
    &mut waker_li,
  ));
  let entry = slab.get(key).unwrap();
  assert!(entry.armed, "a continuing entry stays armed");
  assert_eq!(entry.ready_li.len(), 1, "the connection was queued");
  assert!(cancel_li.is_empty(), "a healthy entry is never cancelled");
}

/// A kernel without multishot retires the entry and wakes every caller.
#[test]
fn rejected_multishot_wakes_every_parked_caller() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  {
    let entry = slab.get_mut(key).unwrap();
    entry.waker.park(0, &Waker::noop().clone());
    entry.waker.park(1, &Waker::noop().clone());
  }
  let mut waker_li = Vec::new();
  assert!(apply_completion(
    &mut slab,
    &mut Vec::new(),
    &mut Vec::new(),
    Cqe {
      user_data: tag,
      res: -EINVAL,
      flag: 0
    },
    &mut waker_li,
  ));
  let entry = slab.get(key).unwrap();
  assert!(entry.retired, "a rejected form retires the entry");
  assert!(!entry.armed);
  assert_eq!(waker_li.len(), 2, "every parked caller must observe it");
  assert!(!entry.wants_arm(), "a retired entry never re-arms");
}

/// A full queue pauses the entry so accepted descriptors stay bounded.
#[test]
fn a_full_queue_pauses_the_entry() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  for _ in 0..MULTI_READY_MAX {
    assert!(apply_completion(
      &mut slab,
      &mut need_arm_li,
      &mut cancel_li,
      Cqe {
        user_data: tag,
        res: landed_fd(),
        flag: IORING_CQE_F_MORE
      },
      &mut waker_li,
    ));
  }
  let entry = slab.get(key).unwrap();
  assert_eq!(entry.ready_li.len(), MULTI_READY_MAX);
  assert!(!entry.armed, "a full queue must stop accepting");
  assert!(entry.cancelling, "the entry asks for its cancel");
  assert_eq!(cancel_li, vec![tag]);
  assert!(!entry.wants_arm(), "a paused entry stays unarmed");
}

/// Completion identifiers stay inside the accept range and stay distinct.
#[test]
fn accept_identifier_never_folds_together() {
  let mut slab = GenSlab::new();
  let first = slab.insert(armed_entry());
  let second = slab.insert(armed_entry());
  let first_tag = accept_udata(first).expect("accept identifier");
  let second_tag = accept_udata(second).expect("accept identifier");
  assert_eq!(accept_key(first_tag), first);
  assert_eq!(accept_key(second_tag), second);
  assert_ne!(first_tag, second_tag, "two counters must not share an id");
  assert!((UDATA_ACCEPT_BASE..=UDATA_ACCEPT_MAX).contains(&second_tag));
}

/// A terminal success clears the pause a racing cancel left behind.
#[test]
fn a_terminal_success_clears_the_cancel_pause() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  {
    let entry = slab.get_mut(key).unwrap();
    entry.armed = false;
    entry.cancelling = true;
    entry.waker.park(0, &Waker::noop().clone());
  }
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_completion(
    &mut slab,
    &mut need_arm_li,
    &mut Vec::new(),
    Cqe {
      user_data: tag,
      res: landed_fd(),
      flag: 0
    },
    &mut waker_li,
  ));
  let entry = slab.get(key).unwrap();
  assert_eq!(entry.ready_li.len(), 1, "the connection was queued");
  assert!(
    !entry.cancelling,
    "a terminal success ends the pause it raced"
  );
  assert!(!entry.armed);
  assert!(entry.wants_arm(), "the entry can arm again");
  assert_eq!(
    waker_li.len(),
    1,
    "the parked caller observes the connection"
  );
}

/// Two waiters that share one waker each keep their own slot on drop.
#[test]
fn dropping_one_waiter_keeps_the_other_waker() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    // A sandbox without `io_uring` cannot build the entry under test.
    return;
  };
  let mut sock = driver.adopt_owned(probe_fd(), Domain::V4, SockType::Stream);
  let fd = sock
    .detach_fd_shared()
    .expect("the adopted socket owns a slot");
  let cache = Cell::new(0);
  let mut first = MultiAcceptWait::new(&driver.inner, fd.clone(), None, &cache);
  let mut second = MultiAcceptWait::new(&driver.inner, fd.clone(), None, &cache);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  assert!(Pin::new(&mut first).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut second).poll(&mut cx).is_pending());
  {
    let inner = driver.inner.borrow();
    let entry = inner
      .accept_slab
      .iter()
      .find_map(|(_, entry)| entry.fd.eq_slot(fd.slot()).then_some(entry))
      .expect("both waiters joined one entry");
    assert_eq!(
      parked_cnt(&entry.waker),
      2,
      "each waiter keeps its own waker"
    );
    assert_eq!(first.parked, Some(0));
    assert_eq!(second.parked, Some(1));
    assert_eq!(inline_token(&entry.waker), Some(0));
  }
  drop(first);
  {
    let inner = driver.inner.borrow();
    let entry = inner
      .accept_slab
      .iter()
      .find_map(|(_, entry)| entry.fd.eq_slot(fd.slot()).then_some(entry))
      .expect("the entry survives one waiter");
    assert_eq!(
      parked_cnt(&entry.waker),
      1,
      "only the dropped waiter leaves"
    );
    assert_eq!(inline_token(&entry.waker), Some(1), "the survivor is kept");
  }
  drop(second);
}

/// Our own backpressure cancel ends the entry without retiring it.
#[test]
fn a_backpressure_cancel_keeps_the_entry_usable() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  {
    let entry = slab.get_mut(key).unwrap();
    entry.armed = false;
    entry.cancelling = true;
  }
  let mut need_arm_li = Vec::new();
  assert!(apply_completion(
    &mut slab,
    &mut need_arm_li,
    &mut Vec::new(),
    Cqe {
      user_data: tag,
      res: -libc::ECANCELED,
      flag: 0
    },
    &mut Vec::new(),
  ));
  let entry = slab.get(key).unwrap();
  assert!(!entry.retired, "the listener is still multishot capable");
  assert!(!entry.cancelling);
  assert!(entry.wants_arm(), "a drained entry re-arms");
}

/// A completion whose entry vanished with a close must not leak its socket.
#[test]
fn an_orphaned_completion_closes_its_descriptor() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let mut pipe_fd = [-1_i32; 2];
  // SAFETY: `pipe_fd` is a valid two-element output buffer for `pipe2`.
  let pipe_rc = unsafe { libc::pipe2(pipe_fd.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) };
  assert_eq!(pipe_rc, 0, "pipe2 must open a test pipe");
  // SAFETY: `pipe2` returned two fresh file descriptors we own exclusively.
  let read_fd = unsafe { OwnedFd::from_raw_fd(pipe_fd[0]) };
  let raw = pipe_fd[1];
  let mut waker_li = Vec::new();
  assert!(!apply_completion(
    &mut slab,
    &mut Vec::new(),
    &mut Vec::new(),
    Cqe {
      user_data: accept_udata(key).expect("accept identifier") ^ 1,
      res: raw,
      flag: 0,
    },
    &mut waker_li,
  ));
  let mut byte = 0_u8;
  // Reading from the private read end returns EOF (`0`) once `raw` is closed,
  // which avoids racing parallel test threads on numeric FD reuse.
  // SAFETY: `read_fd` is open and `byte` is a 1-byte writable stack slot.
  let read_res = unsafe {
    libc::read(
      read_fd.as_raw_fd(),
      ptr::from_mut(&mut byte).cast::<c_void>(),
      1,
    )
  };
  assert_eq!(
    read_res, 0,
    "a landed descriptor without an owner must close"
  );
}
