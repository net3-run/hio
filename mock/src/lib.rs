//! Deterministic chaos mock backend for hio.

#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

mod chaos;
mod clock;
mod driver;
mod error;
mod ext;
mod fs;
mod fs_bulk;
mod fs_ext;
mod mount;
mod net;
mod net_ext;
mod proc;
mod shm;
mod signal;
mod topo;
mod tty;
mod uds_pass;
mod wait;
mod wake;
mod watch;

pub use chaos::{ChaosCfg, ChaosStat, is_enobufs};
pub use clock::MockClock;
pub use driver::{MockDriver, MockPlatform};
pub use ext::{ExtChaosCfg, ExtChaosStat};
pub use fs::MockFile;
pub use mount::MockMountWatch;
pub use net::{MockBufPool, MockManagedBuf, MockSock, MockUnboundSock};
pub use proc::MockSpawnRecord;
pub use shm::MockShm;
pub use signal::MockSignal;
pub use topo::MockTopo;
pub use tty::MockRawGuard;
pub use wake::MockWake;
pub use watch::MockDirWatch;
