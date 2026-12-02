//! Linux-only OS primitives shared by the `io_uring` and `epoll` backends.
//!
//! Every capability module is gated on `cfg(target_os = "linux")` and on the
//! feature that needs it, so a non-Linux target compiles this package to an
//! empty library that still satisfies the workspace manifest checks.

#[cfg(target_os = "linux")]
pub mod eventfd;
#[cfg(target_os = "linux")]
pub mod topo;

#[cfg(all(target_os = "linux", feature = "fs"))]
pub mod fs_bulk;
#[cfg(all(target_os = "linux", feature = "idle-poll"))]
pub mod idle;
#[cfg(all(target_os = "linux", feature = "ktls"))]
pub mod ktls;
#[cfg(all(target_os = "linux", feature = "watch"))]
pub mod mount;
#[cfg(all(target_os = "linux", feature = "proc"))]
pub mod proc;
#[cfg(all(target_os = "linux", feature = "shm"))]
pub mod shm;
#[cfg(all(target_os = "linux", feature = "signal"))]
pub mod signal;
#[cfg(all(target_os = "linux", any(feature = "fs", feature = "watch")))]
mod volume;
#[cfg(all(target_os = "linux", feature = "watch"))]
pub mod watch;
