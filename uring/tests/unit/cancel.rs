use super::*;

/// A completion that is not a deadline cancellation keeps its own result.
#[test]
fn an_unlinked_completion_keeps_its_result() {
  assert_eq!(linked_deadline_res(7, true), 7);
  assert_eq!(
    linked_deadline_res(-libc::ECANCELED, false),
    -libc::ECANCELED
  );
}

/// A cancellation the loop's own deadline caused maps onto the deadline error.
#[test]
fn an_expired_deadline_reports_timed_out() {
  let res = linked_deadline_res(-libc::ECANCELED, true);
  assert_eq!(res, -libc::ETIMEDOUT);
  let err = IoError::from(io::Error::from_raw_os_error(-res));
  assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}

/// A cancellation with no observed expiry keeps its errno instead of becoming a
/// timeout, and any other failure stays untouched.
#[test]
fn a_foreign_cancellation_keeps_its_errno() {
  assert_eq!(
    linked_deadline_res(-libc::ECANCELED, false),
    -libc::ECANCELED
  );
  assert_eq!(linked_deadline_res(-libc::EINVAL, true), -libc::EINVAL);
  assert_eq!(
    linked_deadline_res(-libc::ECONNRESET, true),
    -libc::ECONNRESET
  );
}

/// Only a standalone `ETIME` report is an expired deadline.
#[test]
fn standalone_expiry_maps_to_timed_out() {
  assert!(deadline_expired(-libc::ETIME));
  assert!(!deadline_expired(-libc::ECANCELED));
  assert_eq!(
    standalone_deadline_res(-libc::ETIME)
      .expect_err("expiry")
      .kind(),
    io::ErrorKind::TimedOut
  );
  assert!(
    standalone_deadline_res(-libc::ECANCELED).is_ok(),
    "a removed entry ends the wait without an error"
  );
}
