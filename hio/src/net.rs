//! Shared socket base bound to the active platform driver.

pub use hio_net::{
  DEFAULT_DRIVER_BUF_CAP, DEFAULT_DRIVER_BUF_LEN, NetBufPoolCfg, NetError, Result, SingleAddrIter,
  SockOpt, ToSockAddr,
};
pub use hio_trait::{AsDriverSock, AsyncReadable, Domain, NetDriver, Shutdown, SockType};
#[cfg(feature = "idle-poll")]
pub use hio_trait::{IdleEvent, IdlePollDriver};
#[cfg(feature = "ext")]
pub use hio_trait::{NetExtDriver, SockKeepAlive};

use crate::rt::PlatDriver;
#[cfg(not(target_os = "none"))]
pub use crate::rt::{current_net_core, try_current_net_core};

/// Platform-specialized socket core owning the driver and the lazy buffer pools.
pub type NetCore = hio_net::NetCore<PlatDriver>;

/// Platform-specialized unbound linear socket.
pub type Unbound = hio_net::Unbound<PlatDriver>;

/// Platform-specialized buffer pool for socket payloads.
pub type NetBufPool = hio_net::NetBufPool<PlatDriver>;
