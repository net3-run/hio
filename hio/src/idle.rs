//! Idle TCP connection batch watch bound to the active platform driver.

pub use hio_idle::{IdleEvent, IdleParkResult, IdlePollDriver};
use hio_trait::IoResult;

use crate::{
  net::NetCore,
  rt::{PlatDriver, current_net_core},
};

/// One connection parked in an [`IdleTcpSet`].
pub type IdleTcp = hio_idle::IdleTcp<PlatDriver>;

/// Batch watch of idle TCP connections owned by one network core.
pub type IdleTcpSet = hio_idle::IdleTcpSet<PlatDriver>;

/// Creates an empty idle batch watch set on the active runtime's network core.
#[inline]
pub fn idle_set() -> IoResult<IdleTcpSet> {
  hio_idle::idle_set(current_net_core())
}

/// Creates an empty idle batch watch set on `core`.
#[inline]
pub fn idle_set_on(core: NetCore) -> IoResult<IdleTcpSet> {
  hio_idle::idle_set(core)
}
