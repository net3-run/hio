use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::{
  panic::{AssertUnwindSafe, catch_unwind},
  sync::Arc,
  thread,
  time::{Duration, Instant},
};

use hio_trait::{CoreId, IoResult, RemoteWake};

use super::{CORE_NOTIFIED, CORE_PENDING, CORE_SLEEPING, CoreState, CoreWakeGate};

/// Remote wake handle that only counts invocations.
#[derive(Clone)]
struct CountWake {
  wake_cnt: Arc<AtomicUsize>,
}

impl RemoteWake for CountWake {
  fn wake(&self) -> IoResult<()> {
    self.wake_cnt.fetch_add(1, Ordering::AcqRel);
    Ok(())
  }

  fn wake_from_core(&self, _from: CoreId) -> IoResult<()> {
    self.wake()
  }
}

/// Remote wake handle that panics on its first call and succeeds afterwards.
#[derive(Clone)]
struct PanicOnce {
  panicked: Arc<AtomicBool>,
}

impl RemoteWake for PanicOnce {
  fn wake(&self) -> IoResult<()> {
    if !self.panicked.swap(true, Ordering::AcqRel) {
      panic!("the first user wake panics");
    }
    Ok(())
  }

  fn wake_from_core(&self, _from: CoreId) -> IoResult<()> {
    self.wake()
  }
}

/// A panicking user wake must return the claim to `CORE_SLEEPING`, so a later
/// producer can claim the edge and deliver the wake instead of spinning in
/// `await_claim` forever.
#[cfg(panic = "unwind")]
#[test]
fn a_panicking_wake_rolls_the_claim_back() {
  let state = CoreState::new();
  let gate = CoreWakeGate::new_with_state(
    PanicOnce {
      panicked: Arc::new(AtomicBool::new(false)),
    },
    state.clone(),
  );
  assert!(gate.prepare_sleep(|| false));
  let unwound = catch_unwind(AssertUnwindSafe(|| gate.notify()));
  assert!(unwound.is_err(), "the user wake must panic");
  assert_eq!(
    gate.state(),
    CORE_SLEEPING,
    "a panicking wake must release the claim"
  );
  gate
    .notify()
    .expect("the next producer delivers the released claim");
  assert_eq!(gate.state(), CORE_NOTIFIED);
  gate.finish_sleep();
}

/// Set once the delivered-claim producer entered the pending-claim wait.
static DELIVERED_CLAIM_WAIT: AtomicBool = AtomicBool::new(false);

/// Set once the rolled-back-claim producer entered the pending-claim wait.
static ROLLBACK_CLAIM_WAIT: AtomicBool = AtomicBool::new(false);

/// Probe reporting the pending-claim wait of the delivered-claim test.
fn report_delivered_claim_wait() {
  DELIVERED_CLAIM_WAIT.store(true, Ordering::Release);
}

/// Probe reporting the pending-claim wait of the rollback test.
fn report_rollback_claim_wait() {
  ROLLBACK_CLAIM_WAIT.store(true, Ordering::Release);
}

/// Spins until the pending-claim probe reported, failing instead of hanging.
///
/// Waiting for the probe is what makes the following `is_finished` check
/// meaningful: the producer is then inside the wait for a claim the test still
/// holds, so it cannot have reported the notification yet.
fn wait_claim_probe(flag: &AtomicBool, what: &str) {
  let deadline = Instant::now() + Duration::from_secs(10);
  while !flag.load(Ordering::Acquire) {
    assert!(
      Instant::now() < deadline,
      "the producer never reached {what}"
    );
    thread::yield_now();
  }
}

/// A producer that meets a claim in flight waits for it to resolve instead of
/// reporting a notification that may still fail.
#[test]
fn a_producer_waits_for_a_claim_in_flight() {
  let wake_cnt = Arc::new(AtomicUsize::new(0));
  let state = CoreState::new();
  let mut gate = CoreWakeGate::new_with_state(
    CountWake {
      wake_cnt: Arc::clone(&wake_cnt),
    },
    state.clone(),
  );
  DELIVERED_CLAIM_WAIT.store(false, Ordering::Relaxed);
  gate.set_claim_wait_probe(report_delivered_claim_wait);
  let gate = Arc::new(gate);
  assert!(gate.prepare_sleep(|| false));
  // Simulate the claimer: the edge is claimed and its wake is still in flight.
  assert!(state.try_notify());
  assert_eq!(gate.state(), CORE_PENDING);

  thread::scope(|scope| {
    let waiter = scope.spawn(|| gate.notify_from(CoreId(1)));
    wait_claim_probe(&DELIVERED_CLAIM_WAIT, "the claim wait");
    assert!(
      !waiter.is_finished(),
      "a producer must not report an unresolved claim as delivered"
    );
    // The claim resolves as delivered, so the waiting producer may return.
    state.mark_delivered();
    waiter
      .join()
      .expect("the waiting producer must not panic")
      .expect("the delivered edge needs no second wake");
  });
  assert_eq!(
    wake_cnt.load(Ordering::Acquire),
    0,
    "the waiting producer issued no wake of its own"
  );
  assert_eq!(gate.state(), CORE_NOTIFIED);
  gate.finish_sleep();
}

/// A claim that is rolled back wakes the waiting producer instead of
/// stranding it, and that producer delivers the edge itself.
#[test]
fn a_rolled_back_claim_hands_the_wake_to_the_waiting_producer() {
  let wake_cnt = Arc::new(AtomicUsize::new(0));
  let state = CoreState::new();
  let mut gate = CoreWakeGate::new_with_state(
    CountWake {
      wake_cnt: Arc::clone(&wake_cnt),
    },
    state.clone(),
  );
  ROLLBACK_CLAIM_WAIT.store(false, Ordering::Relaxed);
  gate.set_claim_wait_probe(report_rollback_claim_wait);
  let gate = Arc::new(gate);
  assert!(gate.prepare_sleep(|| false));
  assert!(state.try_notify());
  thread::scope(|scope| {
    let waiter = scope.spawn(|| gate.notify_from(CoreId(1)));
    wait_claim_probe(&ROLLBACK_CLAIM_WAIT, "the claim wait");
    assert!(
      !waiter.is_finished(),
      "a producer must wait for the claim before delivering"
    );
    // The claimer's wake failed, so the edge is free again and the waiting
    // producer claims it and issues the wake itself.
    state.rollback_notify();
    waiter
      .join()
      .expect("the waiting producer must not panic")
      .expect("the waiting producer delivers the wake");
  });
  assert_eq!(wake_cnt.load(Ordering::Acquire), 1);
  assert_eq!(gate.state(), CORE_NOTIFIED);
  gate.finish_sleep();
}
