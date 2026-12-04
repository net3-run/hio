//! Three-state sleep gate [`CoreState`] and zero-atomic direct wake handle [`TaskWakeRef`].

use core::{
  mem::ManuallyDrop,
  ptr::{self, NonNull},
  task::Waker,
};

pub use cold_core_state::{CORE_NOTIFIED, CORE_PENDING, CORE_RUNNING, CORE_SLEEPING, CoreState};
use hio_trait::assert_size;

use crate::{
  task::{TaskHdr, local_inc},
  waker::{LOCAL_VTABLE, drop_local_hdr, local_waker_hdr, wake_local_hdr},
};

mod cold_core_state {
  #![expect(
    clippy::disallowed_types,
    reason = "CoreState is a single cross-core sleep-edge gate synchronized across threads"
  )]

  use alloc::sync::Arc;

  use hio_queue::{STATE_ARMED, STATE_IDLE, STATE_PENDING, STATE_SIGNALED, SleepGate};

  /// Core is actively polling futures or draining completions.
  pub const CORE_RUNNING: u8 = STATE_IDLE;
  /// Core is armed on `submit_wait` sleep edge.
  pub const CORE_SLEEPING: u8 = STATE_ARMED;
  /// A producer already claimed the wakeup transition for this sleep edge.
  pub const CORE_NOTIFIED: u8 = STATE_SIGNALED;
  /// A producer claimed the edge and its wake syscall is still in flight.
  ///
  /// The wake is not delivered yet, so another producer must wait for the claim
  /// to resolve instead of reporting a notification.
  pub const CORE_PENDING: u8 = STATE_PENDING;

  /// Cloneable cache-padded sleep-edge gate for one executor core.
  ///
  /// The state machine is [`hio_queue::SleepGate`], so the executor and every
  /// other hio consumer close the same Dekker edge with the same barriers
  /// instead of each spelling out its own atomic protocol.
  #[derive(Clone)]
  pub struct CoreState {
    inner: Arc<SleepGate>,
  }

  impl CoreState {
    /// Creates a core sleep gate initialized to [`CORE_RUNNING`].
    pub fn new() -> Self {
      Self {
        inner: Arc::new(SleepGate::new()),
      }
    }

    /// Reads the current core state (`CORE_RUNNING`, `CORE_SLEEPING`, or `CORE_NOTIFIED`).
    #[inline]
    pub fn load(&self) -> u8 {
      self.inner.state()
    }

    /// Whether a clone of this gate still exists beside the owner.
    ///
    /// A sole owner has no producer that could read its sleeping state, so it
    /// may skip the sleep-edge handshake. Every producer must therefore hold a
    /// clone for as long as the owner parks; a plain shared borrow is invisible
    /// here.
    #[inline]
    pub fn is_shared(&self) -> bool {
      Arc::strong_count(&self.inner) > 1
    }

    /// Transitions the core to [`CORE_SLEEPING`] and flushes every thread's
    /// store buffer before the caller rechecks its queues.
    #[inline]
    pub fn enter_sleep(&self) {
      self.inner.arm();
    }

    /// Transitions the core back to [`CORE_RUNNING`] upon wakeup or aborted sleep.
    #[inline]
    pub fn leave_sleep(&self) {
      self.inner.reset_idle();
    }

    /// Claims the `CORE_SLEEPING -> CORE_PENDING` edge so at most one producer issues a syscall wake.
    #[inline]
    pub fn try_notify(&self) -> bool {
      self.inner.try_signal()
    }

    /// Publishes a claimed wake as delivered (`CORE_PENDING -> CORE_NOTIFIED`).
    #[inline]
    pub fn mark_delivered(&self) {
      self.inner.mark_delivered()
    }

    /// Puts a claimed wake that failed back to [`CORE_SLEEPING`].
    ///
    /// The core is still parked, so the edge must not read as delivered: the
    /// next notification claims it again and issues the wake.
    #[inline]
    pub fn rollback_notify(&self) {
      self.inner.rollback_signal()
    }
  }

  impl Default for CoreState {
    #[inline]
    fn default() -> Self {
      Self::new()
    }
  }
}

/// Compact 8-byte zero-atomic direct wake handle for `hio_exec` tasks (`Send + !Sync`).
///
/// Holds one owner-thread local reference (`0` atomics on creation, wake, or drop on its home
/// core) matching `LOCAL_VTABLE` `Waker` lifetime rules: off-core wake/drop returns a ticket while
/// the owner's `WakeDrainQueue` stays alive.
pub struct TaskWakeRef {
  hdr: NonNull<TaskHdr>,
}

assert_size!(TaskWakeRef, 8);

// SAFETY: moving `TaskWakeRef` across threads relies cleanly on owner vs remote `wake_local_hdr` / `drop_local_hdr`.
unsafe impl Send for TaskWakeRef {}

impl TaskWakeRef {
  /// Probes whether `waker` is a `hio_exec` owner-thread waker (`&LOCAL_VTABLE`) on its home core.
  ///
  /// When matched on the owning core, increments `local_ref` cleanly with zero atomic operations.
  #[inline]
  pub fn try_from_waker(waker: &Waker) -> Option<Self> {
    let hdr = local_waker_hdr(waker)?;
    local_inc(hdr);
    Some(Self { hdr })
  }

  /// Returns the task header this handle keeps alive.
  #[inline]
  pub fn hdr_ptr(&self) -> NonNull<TaskHdr> {
    self.hdr
  }

  /// Returns `true` if `waker` targets the identical `hio_exec` task header.
  #[inline]
  pub fn will_wake(&self, waker: &Waker) -> bool {
    ptr::eq(waker.vtable(), &raw const LOCAL_VTABLE)
      && ptr::eq(waker.data(), self.hdr.as_ptr().cast::<()>())
  }

  /// Wakes the task, consuming this reference (0-atomic L1 LIFO push on home core, remote ticket off-core).
  #[inline]
  pub fn wake(self) {
    let md = ManuallyDrop::new(self);
    wake_local_hdr(md.hdr);
  }
}

impl Drop for TaskWakeRef {
  #[inline]
  fn drop(&mut self) {
    drop_local_hdr(self.hdr);
  }
}
