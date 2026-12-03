//! Idle TCP connection batch watch bound to the active platform driver.

pub use hio_idle::{IdleEvent, IdleKey, IdleParkResult, IdlePollDriver};
use hio_trait::IoResult;

use crate::{
  net::NetCore,
  rt::{PlatDriver, current_net_core},
};

/// Batch watch of idle TCP connections and optional inline caller state `T`.
pub type IdleTcpSet<T = ()> = hio_idle::IdleTcpSet<PlatDriver, T>;

/// Creates an empty idle batch watch set on the active runtime's network core.
#[inline]
pub fn idle_set() -> IoResult<IdleTcpSet> {
  hio_idle::idle_set(current_net_core())
}

/// Creates an empty idle batch watch set with inline caller state `T` on the
/// active runtime's network core.
#[inline]
pub fn idle_set_with<T>() -> IoResult<IdleTcpSet<T>> {
  hio_idle::idle_set_with(current_net_core())
}

/// Creates an empty idle batch watch set on `core`.
#[inline]
pub fn idle_set_on<T>(core: NetCore) -> IoResult<IdleTcpSet<T>> {
  hio_idle::idle_set_with(core)
}
