//! Shared POSIX base of the hio Linux and macOS backends.
//!
//! Every module is gated on `cfg(unix)` and on the capability feature that
//! needs it, so a non-Unix target compiles this package to an empty library
//! that still satisfies the workspace manifest checks.

#[cfg(unix)]
pub mod aux;
#[cfg(unix)]
pub mod err;
#[cfg(all(unix, feature = "fs"))]
pub mod fs;
#[cfg(unix)]
pub mod guard;
#[cfg(all(unix, feature = "net"))]
pub mod net;
/// Maximum number of `iovec` entries one scatter/gather call may carry.
///
/// Scatter/gather is shared by sockets and files, so the limit lives beside the
/// crate root instead of inside the socket-only module.
#[cfg(all(unix, target_os = "macos"))]
pub const MAX_IOV_CNT: usize = libc::IOV_MAX as usize;
/// Maximum number of `iovec` entries one scatter/gather call may carry.
#[cfg(all(unix, not(target_os = "macos")))]
pub const MAX_IOV_CNT: usize = libc::UIO_MAXIOV as usize;

#[cfg(all(unix, feature = "net"))]
pub mod net_ext;
#[cfg(all(unix, feature = "proc"))]
pub mod proc;
#[cfg(all(unix, feature = "shm"))]
pub mod shm;
#[cfg(all(unix, feature = "signal"))]
pub mod signal;
#[cfg(all(unix, feature = "tty"))]
pub mod tty;
#[cfg(all(unix, target_os = "linux", feature = "udp"))]
pub mod udp;
#[cfg(all(unix, feature = "uds"))]
pub mod uds;
#[cfg(all(unix, feature = "uds"))]
pub mod uds_pass;
