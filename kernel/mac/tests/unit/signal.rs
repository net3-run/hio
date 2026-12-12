//! Signal lifecycle assertions that inspect the private arm table.
//!
//! The tests compile only through the `#[path]` include of `src/signal.rs`, so
//! they reach the process-wide counter and the per-loop slot table directly.

use std::time::Duration;

use hio_trait::{DriverCfg, IoDriver, SignalDriver, SignalKind};
use libc::{EBADF, EINVAL, EV_DELETE, EV_ERROR, EVFILT_SIGNAL, kevent64_s};

use super::*;

/// Process-wide arm count of `kind`.
fn global_ref_cnt(kind: SignalKind) -> usize {
  GLOBAL_SIG.lock().ref_cnt[kind.index()]
}

/// Builds a rejected receipt for `kind` carrying `code`.
fn reject_receipt(kind: SignalKind, code: libc::c_int) -> kevent64_s {
  kevent64_s {
    ident: kind_to_sig(kind).expect("a POSIX kind maps to a signal number") as u64,
    filter: EVFILT_SIGNAL,
    flags: EV_ERROR,
    fflags: 0,
    data: code as i64,
    udata: 0,
    ext: [0, 0],
  }
}

#[test]
fn drop_while_the_driver_is_borrowed_defers_the_release() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let sig = driver
    .signal_open(SignalKind::User1.as_set())
    .expect("open SIGUSR1");
  assert_eq!(global_ref_cnt(SignalKind::User1), 1);
  {
    // Dropping while a callback holds the cell cannot borrow the loop, so the
    // handle must queue its release instead of leaking the slot and the arm.
    let _borrow = driver.inner().borrow_mut();
    drop(sig);
    assert_eq!(
      global_ref_cnt(SignalKind::User1),
      1,
      "the borrowed loop cannot release the arm inline"
    );
  }
  driver
    .submit_wait(Some(Duration::ZERO))
    .expect("drain the deferred release");
  assert!(
    driver.inner().borrow().signal.is_empty(),
    "the deferred release must empty the slot table"
  );
  assert_eq!(
    global_ref_cnt(SignalKind::User1),
    0,
    "the deferred release must drop the process-wide arm"
  );
}

#[test]
fn a_kernel_rejection_carries_the_open_error() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  // Deleting a filter that was never installed makes the kernel answer with an
  // `EV_ERROR` receipt carrying `ENOENT`, exercising the same walk an open runs.
  let change = signal_change(SignalKind::User1, EV_DELETE);
  let mut rejected = SignalSet::EMPTY;
  let mut first_err = None;
  let (_, res) = submit_change_li(driver.kq_fd(), &[change], |ev| {
    first_err.get_or_insert(note_reject(ev, &mut rejected));
    Ok(())
  });
  assert!(res.is_ok(), "the syscall itself succeeds");
  assert_eq!(
    rejected,
    SignalKind::User1.as_set(),
    "the rejected kind is recorded"
  );
  let code = first_err.expect("a rejected receipt carries a code");
  assert_ne!(code, 0, "the recorded code is the kernel rejection");
}

#[test]
fn a_crafted_rejection_is_classified() {
  let mut rejected = SignalSet::EMPTY;
  let code = note_reject(&reject_receipt(SignalKind::User2, EINVAL), &mut rejected);
  assert_eq!(code, EINVAL);
  assert_eq!(rejected, SignalKind::User2.as_set());
}

#[test]
fn a_receipt_rejection_fails_the_open_and_excludes_the_rejected_kind() {
  let armed = SignalKind::User1.as_set() | SignalKind::User2.as_set();
  let rejected = SignalKind::User2.as_set();
  let (rejected, err) = arm_result(armed, rejected, Some(EINVAL), Ok(()));
  assert_eq!(
    rejected,
    SignalKind::User2.as_set(),
    "only the rejected kind stays out of the rollback"
  );
  assert_eq!(
    err
      .expect("a rejected receipt fails the open")
      .raw_os_error(),
    Some(EINVAL)
  );
}

#[test]
fn a_syscall_failure_rejects_every_armed_kind() {
  let armed = SignalKind::User1.as_set() | SignalKind::User2.as_set();
  let (rejected, err) = arm_result(
    armed,
    SignalSet::EMPTY,
    None,
    Err(IoError::from(io::Error::from_raw_os_error(EBADF))),
  );
  assert_eq!(rejected, armed, "a failed syscall installed no filter");
  assert_eq!(
    err.expect("a failed syscall fails the open").raw_os_error(),
    Some(EBADF)
  );
}

#[test]
fn driver_drop_discards_a_deferred_release() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let sig = driver
    .signal_open(SignalKind::User1.as_set())
    .expect("open SIGUSR1");
  {
    let _borrow = driver.inner().borrow_mut();
    drop(sig);
  }
  assert!(!DEFER.with(|queue| queue.is_empty()));
  drop(driver);
  assert!(
    DEFER.with(|queue| queue.is_empty()),
    "a stopped loop drops its queued releases"
  );
  assert_eq!(
    global_ref_cnt(SignalKind::User1),
    0,
    "shutting the loop down releases the arm"
  );
}
