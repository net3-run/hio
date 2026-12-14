//! Three-state atomic awake flag shared by every loop wake handle.
//!
//! This is deliberately separate from [`crate::SleepGate`]. A driver wake is
//! level-triggered: the sender probes a loop that may already be running, so
//! the flag needs an `AWAKE` fast path that skips the syscall without ever
//! arming. [`crate::SleepGate`] is instead armed only by a consumer that has
//! already decided to park, so it has no running state and splits the producer
//! side into `PENDING` (claim in flight) and `SIGNALED` (wake accepted). Only
//! driver wake handles use this flag; UI loops, runtime cores
//! (`hio_exec::CoreState`) and channel selectors use [`crate::SleepGate`].

use core::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use crate::{backoff::Backoff, pad::CachePad};

/// Target loop is running and needs no notification.
const AWAKE: u8 = 2;
/// Target loop is running but a sender has a wake pending.
const NOTIFIED: u8 = 1;
/// Target loop is asleep or about to sleep.
const IDLE: u8 = 0;

/// Backoff steps one sender spends on an in-flight claim.
///
/// The sequence is the crate's adaptive [`Backoff`]: a few spin steps first,
/// then thread yields (`spin_loop` under `no_std`). A claim that settles inside
/// the budget saves the second syscall; a claimer that is descheduled or fails
/// past it costs one redundant syscall instead of a lost wake.
const CLAIM_WAIT_STEP_CNT: u32 = 8;

/// How an in-flight claim of another sender settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Claim {
  /// The loop observed the wake and stored `AWAKE`.
  Delivered,
  /// The record came back to `IDLE`, so it is free to claim again.
  Withdrawn,
}

/// Shared awake state of one target loop.
///
/// The state machine is `IDLE -> NOTIFIED -> AWAKE`: a sender moves a sleeping
/// or running loop to `NOTIFIED`, and the loop stores `AWAKE` after it drains
/// its source. `NOTIFIED` is a bit beside `AWAKE`, so a running loop is either
/// `AWAKE` (2) or `AWAKE | NOTIFIED` (3).
///
/// Only one sender raises the syscall for one notification: the first
/// [`Self::mark_notified`] that moves an `IDLE` flag to `NOTIFIED` owns the
/// claim. That claim is not the delivery, because its syscall may still fail
/// and withdraw the record, so a sender that observes a `NOTIFIED`-only flag
/// waits for the claim to settle instead of reporting a wake that never
/// happened.
///
/// Atomic ordering invariants:
/// - [`Self::mark_notified`] uses an `AcqRel` `fetch_or`. Its release half
///   publishes the wake to a loop that swaps the flag concurrently, and its
///   acquire half observes the state a loop published before blocking, so the
///   returned value is a sound "already awake" test.
/// - [`Self::reset_to_idle`] uses an `AcqRel` `swap`. It publishes `IDLE`
///   before the loop blocks and returns whether a `NOTIFIED` bit raced with
///   that transition, turning a lost wake into a non-blocking turn.
/// - [`Self::set_awake`] uses a `Release` store. A sender that observes
///   `AWAKE` through the acquire half of `mark_notified` may skip the syscall,
///   because the loop is guaranteed to drain its source after this store.
/// - [`Self::unmark_notified`] uses an `AcqRel` compare-exchange, so a failed
///   claim is withdrawn before a waiting sender observes it.
///
/// The state word gets its own cache line: senders bounce it across cores on
/// every wake, so co-locating it with a loop's other fields would false-share
/// those lines.
pub struct AwakeFlag(CachePad<AtomicU8>);

impl Default for AwakeFlag {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl AwakeFlag {
  /// Creates a fresh loop flag that is already awake.
  ///
  /// A fresh loop has not slept yet, so a wake before its first turn is
  /// consumed by the loop as part of that turn.
  #[inline]
  pub const fn new() -> Self {
    Self(CachePad::new(AtomicU8::new(AWAKE)))
  }

  /// Marks the target as running and clears a pending notification.
  #[inline]
  pub fn set_awake(&self) {
    self.0.store(AWAKE, Ordering::Release);
  }

  /// Marks the target idle and reports a notification that raced with it.
  #[inline]
  pub fn reset_to_idle(&self) -> bool {
    (self.0.swap(IDLE, Ordering::AcqRel) & NOTIFIED) != 0
  }

  /// Records a wake and reports whether the target already needs no syscall.
  ///
  /// The bit is set even when the target is `AWAKE`, so a reset that follows
  /// observes this wake instead of sleeping through it.
  ///
  /// A `NOTIFIED`-only flag means another sender claimed the wake and its
  /// syscall is in flight. Reporting "already notified" there would let that
  /// claimer's failure withdraw the record and drop this wake, so the caller
  /// waits for the claim to settle: `AWAKE` means the loop woke and the wake is
  /// delivered, while `IDLE` means the claim was withdrawn, and this caller
  /// then re-claims the record and raises the syscall itself. A claim that
  /// outlasts the wait budget is assumed lost, and the caller raises its own
  /// syscall as well, so a slow claimer costs one redundant wake instead of a
  /// lost one. The `AWAKE` fast path costs one atomic `fetch_or` and no wait.
  #[inline]
  pub fn mark_notified(&self) -> bool {
    let old = self.0.fetch_or(NOTIFIED, Ordering::AcqRel);
    if old & AWAKE != 0 {
      // Hot path: a running loop drains on its own, so no syscall is needed.
      return true;
    }
    if old == IDLE {
      // The claim is this caller's; it must raise the syscall.
      return false;
    }
    match self.await_claim() {
      Some(Claim::Delivered) => true,
      Some(Claim::Withdrawn) | None => {
        // Re-claim a withdrawn record so the loop's next `reset_to_idle` still
        // reports a pending wake. A failed exchange means another sender claimed
        // the record or the loop woke meanwhile; the first case also records the
        // wake, and the second needs no syscall.
        match self
          .0
          .compare_exchange(IDLE, NOTIFIED, Ordering::AcqRel, Ordering::Relaxed)
        {
          Ok(_) => false,
          Err(state) => state & AWAKE != 0,
        }
      }
    }
  }

  /// Waits for an in-flight claim to settle.
  ///
  /// Returns [`Claim::Delivered`] once the loop stored `AWAKE`, and
  /// [`Claim::Withdrawn`] once the record is `IDLE` again. A claimer that does
  /// not settle within [`CLAIM_WAIT_STEP_CNT`] steps is assumed lost and reported
  /// as `None`; the caller re-claims a free record and raises its own syscall in
  /// both cases, so a slow claimer costs one redundant event on a
  /// level-triggered wake object rather than a lost wake.
  ///
  /// The record is never withdrawn here. Withdrawing it would race the claimer's
  /// own rollback, which cannot tell whose notification it clears, and the
  /// caller's syscall delivers the wake either way.
  #[cold]
  fn await_claim(&self) -> Option<Claim> {
    let mut backoff = Backoff::new();
    for _ in 0..CLAIM_WAIT_STEP_CNT {
      let state = self.0.load(Ordering::Acquire);
      if state & AWAKE != 0 {
        return Some(Claim::Delivered);
      }
      if state == IDLE {
        return Some(Claim::Withdrawn);
      }
      backoff.snooze();
    }
    None
  }

  /// Withdraws a recorded wake whose syscall failed.
  ///
  /// The bit promises that a wake is on its way, so it must not survive a failed
  /// syscall: every later [`Self::mark_notified`] would then wait on a claim that
  /// can no longer settle. Only a flag that still holds exactly `NOTIFIED` is
  /// withdrawn; a loop that already stored `AWAKE` needs no wake, and a loop that
  /// stored `IDLE` has nothing pending to withdraw. A sender waiting on the claim
  /// observes the `IDLE` result and takes the wake over.
  #[inline]
  pub fn unmark_notified(&self) {
    let _ = self
      .0
      .compare_exchange(NOTIFIED, IDLE, Ordering::AcqRel, Ordering::Relaxed);
  }
}

/// Wake gate shared by every backend wake handle.
///
/// A backend owns the kernel object that interrupts its loop (an `eventfd`, a
/// static `EVFILT_USER` event, or a completion-port post) and keeps it beside
/// this gate. The gate holds only the portable part every wake path repeats:
/// whether the loop is gone, and whether a sender already raised the wake.
pub struct WakeGate {
  /// Awake state consulted by the sender.
  awake: AwakeFlag,
  /// Set once the owning loop drops; a wake then becomes a no-op.
  closed: AtomicBool,
}

impl Default for WakeGate {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl WakeGate {
  /// Creates a gate for a live loop that is already awake.
  #[inline]
  pub const fn new() -> Self {
    Self {
      awake: AwakeFlag::new(),
      closed: AtomicBool::new(false),
    }
  }

  /// Marks the owning loop as gone so later wakes become no-ops.
  #[inline]
  pub fn close(&self) {
    self.closed.store(true, Ordering::Release);
  }

  /// Whether the owning loop was closed.
  ///
  /// The acquire load pairs with the release store in [`Self::close`].
  #[inline]
  pub fn is_closed(&self) -> bool {
    self.closed.load(Ordering::Acquire)
  }

  /// Starts one wake and reports whether it already needs no kernel call.
  ///
  /// A closed gate and a running loop both report `true`: neither owes the
  /// kernel a write.
  #[inline]
  pub fn start_wake(&self) -> bool {
    self.is_closed() || self.awake.mark_notified()
  }

  /// Withdraws the notification bit of a wake whose kernel call failed.
  #[inline]
  pub fn withdraw_wake(&self) {
    self.awake.unmark_notified();
  }

  /// Marks the owning loop as running.
  #[inline]
  pub fn set_awake(&self) {
    self.awake.set_awake();
  }

  /// Marks the owning loop idle and reports a racing notification.
  #[inline]
  pub fn reset_to_idle(&self) -> bool {
    self.awake.reset_to_idle()
  }
}
