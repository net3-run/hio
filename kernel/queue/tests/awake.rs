//! Tests for the three-state [`hio_queue::AwakeFlag`] wake primitive.

use core::mem::{align_of, size_of};

use hio_queue::{AwakeFlag, CachePad, WakeGate};

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn wake_state_gets_its_own_cache_line() {
  // Senders bounce the state word across cores; it must never share a line
  // with the loop fields around it.
  assert_eq!(align_of::<AwakeFlag>(), align_of::<CachePad<u8>>());
  // The closed flag then sits on its own line beside the awake word.
  assert_eq!(size_of::<WakeGate>(), 2 * align_of::<AwakeFlag>());
}

#[test]
fn awake_flag_turn() {
  assert_send_sync::<AwakeFlag>();

  let flag = AwakeFlag::default();
  // A fresh loop is awake, so the first wake needs no syscall.
  assert!(flag.mark_notified());
  // The loop consumes the pending bit when it goes idle.
  assert!(flag.reset_to_idle());
  // An idle loop is the only state that must reach the kernel.
  assert!(!flag.mark_notified());
  assert!(flag.reset_to_idle());
  // A running loop swallows every later wake without a syscall.
  flag.set_awake();
  assert!(flag.mark_notified());
}

#[test]
fn a_failed_wake_withdraws_its_notification() {
  let flag = AwakeFlag::default();
  // Reach the state a sender finds before its syscall: the loop is idle.
  flag.reset_to_idle();
  assert!(!flag.mark_notified(), "an idle loop needs the kernel wake");
  // The syscall failed, so the record must not survive it.
  flag.unmark_notified();
  assert!(
    !flag.mark_notified(),
    "a retry must reach the kernel instead of reading the failed record"
  );
  // A loop that already woke needs no withdrawal to be disturbed.
  flag.set_awake();
  flag.unmark_notified();
  assert!(
    flag.mark_notified(),
    "a running loop keeps swallowing wakes without a syscall"
  );
}

/// A sender that finds an in-flight claim must not treat it as delivered: the
/// claimer may still fail and withdraw it.
#[test]
fn an_in_flight_claim_is_not_reported_as_delivered() {
  let flag = AwakeFlag::default();
  flag.reset_to_idle();
  // The first sender claims the wake; its syscall has not returned yet.
  assert!(!flag.mark_notified(), "the idle loop needs a syscall");
  // A second sender waits on the claim, finds no settlement within the budget,
  // and raises its own syscall instead of reporting "delivered".
  assert!(
    !flag.mark_notified(),
    "an unsettled claim must be retried by the second sender"
  );
  // The record is untouched, so the wake reaches the loop when it drains.
  assert!(
    flag.reset_to_idle(),
    "the retry must leave a pending notification"
  );
}

/// A sender that gave up on an in-flight claim still raises a wake, so the
/// claimer's failure cannot leave the target asleep.
#[test]
fn a_waiter_raises_the_wake_a_failed_claim_lost() {
  let flag = AwakeFlag::default();
  flag.reset_to_idle();
  // A claims the wake; its syscall has not returned yet.
  assert!(!flag.mark_notified(), "the first sender claims the wake");
  // B sees only `NOTIFIED`, waits for the claim, and raises its own syscall
  // instead of trusting a claim that may still fail.
  assert!(!flag.mark_notified(), "the waiter must raise a wake");
  // A's syscall failed and withdraws the record. Whichever claim the flag held,
  // the next sender must reach the kernel again.
  flag.unmark_notified();
  assert!(
    !flag.mark_notified(),
    "the withdrawn claim must not be read as a delivered wake"
  );
  // The retried wake is recorded for the loop's next idle transition.
  assert!(
    flag.reset_to_idle(),
    "the retry must be pending for the loop"
  );
}
