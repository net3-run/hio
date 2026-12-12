//! Public timer entry points.

use alloc::rc::Rc;
use core::time::Duration;

use hio_trait::ReclaimHook;

use super::{
  reclaim::ReclaimId,
  wait::{Deadline, Interval, Sleep, SleepSpec, Timeout, dur_to_ns},
};
use crate::{
  error::ExecError,
  queue::{register_reclaim_current, unregister_reclaim_owned},
};

/// Waits for `dur`.
///
/// # Panics
///
/// Polling the returned future panics with [`ExecError::NoExecutor`] when no
/// [`crate::CoreContext`] is entered.
#[inline]
pub fn sleep(dur: Duration) -> Sleep {
  Sleep::new(SleepSpec::RelNs(dur_to_ns(dur)))
}

/// Waits until `deadline`.
///
/// # Panics
///
/// Polling the returned future panics with [`ExecError::NoExecutor`] when no
/// [`crate::CoreContext`] is entered.
#[inline]
pub fn sleep_until(deadline: impl Into<Deadline>) -> Sleep {
  Sleep::new(match deadline.into() {
    #[cfg(feature = "std")]
    Deadline::Instant(instant) => SleepSpec::AbsInstant(instant),
    Deadline::Ns(ns) => SleepSpec::AbsNs(ns),
  })
}

/// Runs `fut` until it finishes or `dur` elapses.
///
/// # Panics
///
/// Polling the returned future panics with [`ExecError::NoExecutor`] when the
/// inner future is still pending and no [`crate::CoreContext`] is entered.
#[inline]
pub fn timeout<F>(dur: Duration, fut: F) -> Timeout<F> {
  Timeout {
    fut,
    sleep: sleep(dur),
  }
}

/// Runs `fut` until it finishes or `deadline` elapses.
///
/// # Panics
///
/// Polling the returned future panics with [`ExecError::NoExecutor`] when the
/// inner future is still pending and no [`crate::CoreContext`] is entered.
#[inline]
pub fn timeout_at<F>(deadline: impl Into<Deadline>, fut: F) -> Timeout<F> {
  Timeout {
    fut,
    sleep: sleep_until(deadline),
  }
}

/// Ticks once per `period`.
///
/// # Panics
///
/// Panics when `period` is zero.
#[inline]
#[track_caller]
pub fn interval(period: Duration) -> Interval {
  Interval::new(period)
}

/// Registers a reclaim hook on the entered context.
///
/// Returns [`ExecError::NoExecutor`] instead of panicking when no context is
/// entered.
pub fn try_register_reclaim(hook: Rc<dyn ReclaimHook>) -> Result<ReclaimId, ExecError> {
  register_reclaim_current(hook).ok_or(ExecError::NoExecutor)
}

/// Registers a reclaim hook on the entered context.
///
/// # Panics
///
/// Panics when no context is entered.
#[track_caller]
pub fn register_reclaim(hook: Rc<dyn ReclaimHook>) -> ReclaimId {
  match try_register_reclaim(hook) {
    Ok(id) => id,
    Err(err) => panic!("{err}"),
  }
}

/// Removes a reclaim hook from the context its handle names.
///
/// No context needs to be entered: the handle records the owner it was
/// registered on. Returns `false` once that owner is destroyed, because its
/// teardown already released every hook.
#[inline]
pub fn unregister_reclaim(id: ReclaimId) -> bool {
  unregister_reclaim_owned(id)
}
