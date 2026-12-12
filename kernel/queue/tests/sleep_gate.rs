//! Sleep gate transitions, the single-edge claim and the in-flight claim.

use hio_queue::{STATE_ARMED, STATE_IDLE, STATE_PENDING, STATE_SIGNALED, SleepGate};

#[test]
fn arm_signal_and_reset_follow_the_single_edge() {
  let gate = SleepGate::new();
  assert_eq!(gate.state(), STATE_IDLE);
  assert!(!gate.try_signal(), "an idle gate has no armed waiter");
  gate.arm();
  assert_eq!(gate.state(), STATE_ARMED);
  assert!(gate.try_signal(), "the first producer claims the edge");
  assert_eq!(
    gate.state(),
    STATE_PENDING,
    "a claim is not a delivered notification"
  );
  assert!(!gate.try_signal(), "the edge is claimed once");
  gate.mark_delivered();
  assert_eq!(gate.state(), STATE_SIGNALED);
  gate.reset_idle();
  assert_eq!(gate.state(), STATE_IDLE);
  gate.arm();
  assert_ne!(gate.state(), STATE_IDLE);
  gate.reset_idle();
  assert_eq!(gate.state(), STATE_IDLE);
}

/// A failed wake hands the edge back, so the next producer claims it again
/// instead of reading a claim that was never delivered.
#[test]
fn a_failed_signal_returns_the_edge_to_the_waiter() {
  let gate = SleepGate::new();
  gate.arm();
  assert!(gate.try_signal());
  gate.rollback_signal();
  assert_eq!(gate.state(), STATE_ARMED);
  assert_ne!(
    gate.state(),
    STATE_IDLE,
    "the waiter is still parked after a failed wake"
  );
  assert!(gate.try_signal(), "the next producer claims the edge again");
  gate.mark_delivered();
  assert_eq!(gate.state(), STATE_SIGNALED);
}

/// Rolling back must not resurrect a waiter that already left.
#[test]
fn rolling_back_ignores_a_released_waiter() {
  let gate = SleepGate::new();
  gate.arm();
  assert!(gate.try_signal());
  gate.reset_idle();
  gate.rollback_signal();
  assert_eq!(
    gate.state(),
    STATE_IDLE,
    "a running waiter owes no edge to anyone"
  );
  gate.mark_delivered();
  assert_eq!(
    gate.state(),
    STATE_IDLE,
    "a late delivery must not claim a released waiter"
  );
}
