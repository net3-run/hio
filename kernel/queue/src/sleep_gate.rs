//! Cache-padded sleep gate closing the Dekker wake edge.
//!
//! This is deliberately separate from [`crate::AwakeFlag`]. The flag a driver
//! wake handle probes is level-triggered and may race a loop that is already
//! running, so it carries an extra `AWAKE` state to skip the syscall. This gate
//! is armed only by a consumer that is about to park, so it needs no running
//! state; the producer side instead distinguishes `STATE_PENDING` (claim in
//! flight) from `STATE_SIGNALED` (wake accepted). UI loops, runtime cores
//! (`hio_exec::CoreState`) and channel selectors use this gate; only driver
//! wake handles use [`crate::AwakeFlag`].
//!
//! One gate is shared by a UI loop, a runtime core and a channel selector. The
//! consumer arms it before parking, the producer probes it after publishing
//! work and only the first producer of a frame claims the signal edge. The hot
//! probe pairs with [`crate::barrier::light_barrier`]; the arming edge pays the
//! one process-wide [`crate::barrier::heavy_barrier`].
//!
//! The claim itself is [`STATE_PENDING`], not the delivered state: a producer
//! publishes [`STATE_SIGNALED`] only after its wake syscall succeeded. A
//! producer that observes a pending edge therefore waits for that claim to
//! resolve instead of reporting a wake that may still fail, and a failed claim
//! returns the gate to [`STATE_ARMED`] so the next producer really issues the
//! wake again.

use core::sync::atomic::{AtomicU8, Ordering};

use crate::{barrier, pad::CachePad};

/// Nobody is waiting.
pub const STATE_IDLE: u8 = 0;
/// A waiter is parked after the heavy barrier and expects one edge wake.
pub const STATE_ARMED: u8 = 1;
/// A producer claimed the edge and its wake syscall is still in flight.
///
/// The wake has not been delivered, so a second producer must wait for the
/// claim to resolve rather than treat this as a notification.
pub const STATE_PENDING: u8 = 2;
/// A producer dispatched the wake for the current frame and the backend
/// accepted it.
pub const STATE_SIGNALED: u8 = 3;

/// Single-byte edge latch suppressing N-to-1 wakeup bursts per frame.
///
/// The state word is cache padded, so a producer that rings the gate never
/// bounces the work lines of the waiter.
pub struct SleepGate(CachePad<AtomicU8>);

impl Default for SleepGate {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl SleepGate {
  /// Creates an idle gate.
  #[inline]
  pub const fn new() -> Self {
    Self(CachePad::new(AtomicU8::new(STATE_IDLE)))
  }

  /// Reads the current state with the light half of the Dekker pair.
  #[inline]
  pub fn state(&self) -> u8 {
    // The producer published its work with a `Release` store, so `light_probe_u8`
    // pairs with `heavy_barrier` in `arm` without `dmb ish` on ARM64.
    barrier::light_probe_u8(&self.0)
  }

  /// Publishes `STATE_ARMED` and flushes every process thread's store buffer.
  #[inline]
  pub fn arm(&self) {
    self.0.store(STATE_ARMED, Ordering::Release);
    barrier::heavy_barrier();
  }

  /// Claims the `STATE_ARMED -> STATE_PENDING` edge once.
  #[inline]
  pub fn try_signal(&self) -> bool {
    self
      .0
      .compare_exchange(
        STATE_ARMED,
        STATE_PENDING,
        Ordering::AcqRel,
        Ordering::Acquire,
      )
      .is_ok()
  }

  /// Publishes a claimed edge as delivered (`STATE_PENDING -> STATE_SIGNALED`).
  ///
  /// A failed exchange means the waiter already left (`STATE_IDLE`) or another
  /// claim superseded this one, so there is nothing to record.
  #[inline]
  pub fn mark_delivered(&self) {
    let _ = self.0.compare_exchange(
      STATE_PENDING,
      STATE_SIGNALED,
      Ordering::AcqRel,
      Ordering::Relaxed,
    );
  }

  /// Puts a claimed edge back to `STATE_ARMED` when its wake failed.
  ///
  /// The waiter is still parked, so the edge must not read as delivered: the
  /// next producer claims it again and issues the wake. A failed exchange means
  /// the waiter already left, which needs no wake.
  #[inline]
  pub fn rollback_signal(&self) {
    let _ = self.0.compare_exchange(
      STATE_PENDING,
      STATE_ARMED,
      Ordering::AcqRel,
      Ordering::Relaxed,
    );
  }

  /// Returns the gate to `STATE_IDLE` when the waiter starts draining.
  #[inline]
  pub fn reset_idle(&self) {
    self.0.store(STATE_IDLE, Ordering::Release);
  }
}
