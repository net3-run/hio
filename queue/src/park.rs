//! Process-local zero-allocation atomic `AtomicU32` futex park/wake primitives.

use core::{
  sync::atomic::{AtomicU32, Ordering},
  time::Duration,
};

#[cfg(any(
  all(target_os = "macos", not(miri)),
  all(target_os = "linux", not(miri))
))]
use hio_trait::SyncScope;
#[cfg(any(
  miri,
  all(target_os = "macos", not(miri)),
  all(target_os = "linux", not(miri)),
  all(target_os = "windows", not(miri)),
))]
use hio_trait::WaitOutcome;

#[cfg(all(
  not(miri),
  not(any(target_os = "macos", target_os = "linux", target_os = "windows"))
))]
use crate::park_shared::fallback_impl;
#[cfg(all(target_os = "linux", not(miri)))]
use crate::park_shared::linux_impl;
#[cfg(miri)]
use crate::park_shared::miri_impl;
#[cfg(all(target_os = "windows", not(miri)))]
use crate::park_shared::win_impl;
#[cfg(all(target_os = "macos", not(miri)))]
use crate::park_shared::{fallback_impl, mac_impl};
use crate::{barrier, pad::CachePad};

/// Blocks the current thread if `*atom == expected` until woken or spuriously released.
#[inline]
pub fn wait(atom: &AtomicU32, expected: u32) {
  let _ = wait_inner(atom, expected, None);
}

/// Blocks if `*atom == expected` until woken or `dur` elapses; returns `false` on timeout.
#[inline]
pub fn wait_timeout(atom: &AtomicU32, expected: u32, dur: Duration) -> bool {
  if dur.is_zero() {
    return false;
  }
  !matches!(wait_inner(atom, expected, Some(dur)), WaitOutcome::TimedOut)
}

#[inline]
fn wait_inner(atom: &AtomicU32, expected: u32, timeout: Option<Duration>) -> WaitOutcome {
  #[cfg(miri)]
  {
    miri_impl::wait_u32(atom, expected, timeout).unwrap_or(WaitOutcome::Woken)
  }
  #[cfg(all(target_os = "macos", not(miri)))]
  {
    if mac_impl::has_support() {
      mac_impl::wait_u32(SyncScope::ProcessLocal, atom, expected, timeout)
        .unwrap_or(WaitOutcome::Woken)
    } else {
      fallback_impl::wait_u32(atom, expected, timeout).unwrap_or(WaitOutcome::Woken)
    }
  }
  #[cfg(all(target_os = "linux", not(miri)))]
  {
    linux_impl::wait_u32(SyncScope::ProcessLocal, atom, expected, timeout)
      .unwrap_or(WaitOutcome::Woken)
  }
  #[cfg(all(target_os = "windows", not(miri)))]
  {
    win_impl::wait_local_u32(atom, expected, timeout).unwrap_or(WaitOutcome::Woken)
  }
  #[cfg(all(
    not(miri),
    not(target_os = "macos"),
    not(target_os = "linux"),
    not(target_os = "windows"),
  ))]
  {
    fallback_impl::wait_u32(atom, expected, timeout).unwrap_or(WaitOutcome::Woken)
  }
}

/// Wakes at most one waiter blocked on `atom`.
#[inline]
pub fn wake_one(atom: &AtomicU32) {
  #[cfg(miri)]
  {
    let _ = miri_impl::wake_one(atom);
  }
  #[cfg(all(target_os = "macos", not(miri)))]
  {
    if mac_impl::has_support() {
      let _ = mac_impl::wake_one(SyncScope::ProcessLocal, atom);
    } else {
      let _ = fallback_impl::wake_one(atom);
    }
  }
  #[cfg(all(target_os = "linux", not(miri)))]
  {
    let _ = linux_impl::wake_one(SyncScope::ProcessLocal, atom);
  }
  #[cfg(all(target_os = "windows", not(miri)))]
  {
    win_impl::wake_local(atom, false);
  }
  #[cfg(all(
    not(miri),
    not(target_os = "macos"),
    not(target_os = "linux"),
    not(target_os = "windows"),
  ))]
  {
    let _ = fallback_impl::wake_one(atom);
  }
}

/// Wakes every waiter blocked on `atom`.
#[inline]
pub fn wake_all(atom: &AtomicU32) {
  #[cfg(miri)]
  {
    let _ = miri_impl::wake_all(atom);
  }
  #[cfg(all(target_os = "macos", not(miri)))]
  {
    if mac_impl::has_support() {
      let _ = mac_impl::wake_all(SyncScope::ProcessLocal, atom);
    } else {
      let _ = fallback_impl::wake_all(atom);
    }
  }
  #[cfg(all(target_os = "linux", not(miri)))]
  {
    let _ = linux_impl::wake_all(SyncScope::ProcessLocal, atom);
  }
  #[cfg(all(target_os = "windows", not(miri)))]
  {
    win_impl::wake_local(atom, true);
  }
  #[cfg(all(
    not(miri),
    not(target_os = "macos"),
    not(target_os = "linux"),
    not(target_os = "windows"),
  ))]
  {
    let _ = fallback_impl::wake_all(atom);
  }
}

/// Worker parked on a cross-thread doorbell.
const BELL_SLEEPING: u32 = 1;
/// Worker running, so a producer needs no syscall.
const BELL_AWAKE: u32 = 0;

/// Cross-thread doorbell pairing an asymmetric barrier with the address wait.
///
/// A producer publishes its work, calls [`Self::ring`], and only reaches the
/// kernel when the worker was parked. The worker calls [`Self::arm`] before its
/// last recheck, then [`Self::park_until`] with the work predicate, and
/// [`Self::disarm`] after it wakes. Every state transition is cache-line padded,
/// so the producer never bounces the worker's own work lines.
pub struct Doorbell(CachePad<AtomicU32>);

impl Default for Doorbell {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Doorbell {
  /// Creates an unarmed doorbell.
  #[inline]
  pub const fn new() -> Self {
    Self(CachePad::new(AtomicU32::new(BELL_AWAKE)))
  }

  /// Wakes the parked worker, doing nothing while it already runs.
  ///
  /// The light barrier pairs with the heavy barrier in [`Self::arm`], so the
  /// producer pays no StoreLoad fence on this hot path.
  #[inline]
  pub fn ring(&self) {
    // Hot path: a running worker needs no syscall, and the relaxed load plus the
    // light barrier make the sleep check cost a load instead of an unconditional
    // `AcqRel` swap. The barrier pairs with the heavy barrier in [`Self::arm`].
    barrier::light_barrier();
    if self.0.0.load(Ordering::Relaxed) != BELL_SLEEPING {
      return;
    }
    if self.0.0.swap(BELL_AWAKE, Ordering::AcqRel) == BELL_SLEEPING {
      wake_one(&self.0.0);
    }
  }

  /// Marks the worker as about to sleep and publishes every earlier producer store.
  #[inline]
  pub fn arm(&self) {
    self.0.0.store(BELL_SLEEPING, Ordering::Release);
    barrier::heavy_barrier();
  }

  /// Marks the worker as running after it left the wait.
  #[inline]
  pub fn disarm(&self) {
    self.0.0.store(BELL_AWAKE, Ordering::Release);
  }

  /// Reports whether the worker is parked or about to park.
  #[inline]
  pub fn is_armed(&self) -> bool {
    self.0.0.load(Ordering::Acquire) == BELL_SLEEPING
  }

  /// Blocks once while armed and not yet woken by a producer.
  #[inline]
  pub fn wait_if_armed(&self) {
    if self.is_armed() {
      wait(&self.0.0, BELL_SLEEPING);
    }
  }

  /// Parks until `ready` reports work, the producer rings, or the wait wakes
  /// spuriously, then returns with the caller free to recheck its queue.
  ///
  /// The predicate is re-evaluated after every wake, so a ring that raced with
  /// [`Self::arm`] never leaves the worker asleep.
  #[inline]
  pub fn park_until(&self, ready: impl Fn() -> bool) {
    while self.is_armed() && !ready() {
      wait(&self.0.0, BELL_SLEEPING);
    }
  }
}
