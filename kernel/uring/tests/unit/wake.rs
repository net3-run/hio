use std::time::Duration;

use hio_trait::{DriverCfg, IoDriver, RemoteWake};

use super::*;
use crate::uring::{UringDriver, abi::op_code};

/// A single cross-core `wake_from_core` never triggers both `MSG_RING` and
/// `eventfd` completions, even if the source ring fails after queueing.
#[test]
fn wake_from_core_never_double_wakes() {
  let Ok((target, wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let Ok((source, _src_wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  if !target.supports_op(op_code::OP_MSG_RING) || !source.supports_op(op_code::OP_MSG_RING) {
    return;
  }
  // Prepare the target as idle so the wake path must reach the kernel.
  assert!(!wake.reset_to_idle());
  wake.wake_from_core(CoreId(0)).expect("cross-core wake");
  source.flush_submit().expect("flush source ring");
  target
    .submit_wait(Some(Duration::from_millis(50)))
    .expect("wait on target ring");

  let msg_cnt = target.msg_wake_cnt();
  let ev_cnt = target.event_wake_cnt();
  assert!(
    msg_cnt == 1 && ev_cnt == 0,
    "expected single MSG_RING wake, got msg={msg_cnt} event={ev_cnt}"
  );
  assert!(
    source.inner.borrow().pending_msg_target_li.is_empty(),
    "pending msg targets must clear once consumed"
  );
}

/// If a post-push `submit` fails on the source ring, `wake_from_core` returns
/// the error without falling back to `eventfd` and retains the target handle.
#[test]
fn post_push_error_never_falls_back_to_eventfd() {
  let Ok((target, wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let Ok((source, _src_wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  if !target.supports_op(op_code::OP_MSG_RING) || !source.supports_op(op_code::OP_MSG_RING) {
    return;
  }
  let (saved_fd, saved_reg) = {
    let mut inner = source.inner.borrow_mut();
    let pair = (inner.ring.enter_fd, inner.ring.ring_registered);
    inner.ring.enter_fd = -1;
    inner.ring.ring_registered = false;
    pair
  };

  assert!(!wake.reset_to_idle());
  let err = wake
    .wake_from_core(CoreId(0))
    .expect_err("poisoned source ring must report submit error");
  assert_eq!(err.raw_os_error(), Some(libc::EBADF));
  assert_eq!(
    source.inner.borrow().pending_msg_target_li.len(),
    1,
    "unconsumed target handle must stay retained"
  );

  // Restore the source ring and flush; target must observe only MSG_RING, no eventfd.
  {
    let mut inner = source.inner.borrow_mut();
    inner.ring.enter_fd = saved_fd;
    inner.ring.ring_registered = saved_reg;
  }
  source.flush_submit().expect("flush restored source ring");
  target
    .submit_wait(Some(Duration::from_millis(50)))
    .expect("target wait after restored flush");
  assert_eq!(
    target.event_wake_cnt(),
    0,
    "post-push error must never double-wake via eventfd"
  );
  assert_eq!(
    target.msg_wake_cnt(),
    1,
    "queued MSG_RING must still arrive"
  );
  assert!(
    source.inner.borrow().pending_msg_target_li.is_empty(),
    "retained target must release once submitted"
  );
}

/// External `wake()` confirms `NOTIFIED` so a subsequent `start_wake()`
/// returns `true` immediately without waiting on `PENDING`.
#[test]
fn wake_confirms_notified() {
  let Ok((_driver, wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  assert!(!wake.reset_to_idle());
  wake.wake().expect("external wake");
  assert!(
    wake.inner.gate.start_wake(),
    "after wake succeeds, start_wake must return true immediately"
  );
}

/// Cross-core `wake_from_core()` confirms `NOTIFIED` on both `Queued` and
/// `Fallback` paths.
#[test]
fn wake_from_core_confirms_notified() {
  let Ok((target, wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let Ok((source, _src_wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  if !target.supports_op(op_code::OP_MSG_RING) || !source.supports_op(op_code::OP_MSG_RING) {
    return;
  }
  assert!(!wake.reset_to_idle());
  wake.wake_from_core(CoreId(0)).expect("cross-core wake");
  assert!(
    wake.inner.gate.start_wake(),
    "after OP_MSG_RING is queued, start_wake must return true immediately"
  );
  source.flush_submit().expect("flush source ring");

  clear_active(&source.inner);
  assert!(wake.reset_to_idle());
  assert!(!wake.reset_to_idle());
  wake.wake_from_core(CoreId(0)).expect("fallback wake");
  assert!(
    wake.inner.gate.start_wake(),
    "after fallback wake succeeds, start_wake must return true immediately"
  );
}

/// A post-push submit error (`ErrAfterPush`) still confirms `NOTIFIED` so
/// concurrent senders neither stall on `PENDING` nor double-write `eventfd`.
#[test]
fn err_after_push_confirms_notified() {
  let Ok((target, wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let Ok((source, _src_wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  if !target.supports_op(op_code::OP_MSG_RING) || !source.supports_op(op_code::OP_MSG_RING) {
    return;
  }
  let (saved_fd, saved_reg) = {
    let mut inner = source.inner.borrow_mut();
    let pair = (inner.ring.enter_fd, inner.ring.ring_registered);
    inner.ring.enter_fd = -1;
    inner.ring.ring_registered = false;
    pair
  };

  assert!(!wake.reset_to_idle());
  let err = wake
    .wake_from_core(CoreId(0))
    .expect_err("poisoned source ring must report submit error");
  assert_eq!(err.raw_os_error(), Some(libc::EBADF));
  assert!(
    wake.inner.gate.start_wake(),
    "ErrAfterPush must confirm NOTIFIED instead of stalling in PENDING"
  );

  {
    let mut inner = source.inner.borrow_mut();
    inner.ring.enter_fd = saved_fd;
    inner.ring.ring_registered = saved_reg;
  }
  source.flush_submit().expect("flush restored source ring");
}
