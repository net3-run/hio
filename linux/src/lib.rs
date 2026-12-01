//! Linux backend selector for hio.
//!
//! The crate carries no event-loop implementation of its own. It compiles the
//! `io_uring` completion loop from `hio_uring` and the `epoll` readiness loop
//! from `hio_epoll`, then lets `LinuxDriver` select one of them through
//! `LinuxBackend` or the `HIO_LINUX_BACKEND` environment variable. Every public
//! handle type is an enum over the compiled backends, so a caller sees a single
//! API no matter which loop serves the process.

#[cfg(all(target_os = "linux", not(any(feature = "uring", feature = "poll"))))]
compile_error!("hio_linux requires at least one of the `uring` or `poll` features on Linux");

/// Native-platform gate for the backend implementation.
#[cfg(target_os = "linux")]
pub mod platform {
  /// True when this build targets linux.
  pub const IS_NATIVE: bool = true;
}

#[cfg(target_os = "linux")]
pub use hio_linux_sys::topo::{LinuxClock, LinuxTopo, mono_now_ns};

/// Hardware and environment probes that feed a tuning profile.
#[cfg(target_os = "linux")]
pub mod tune;

#[cfg(target_os = "linux")]
mod select;

#[cfg(all(target_os = "linux", feature = "ktls"))]
pub use hio_linux_sys::ktls::{
  SOL_TLS, TCP_ULP, TLS_1_2_VERSION, TLS_1_3_VERSION, TLS_CIPHER_AES_GCM_128,
  TLS_CIPHER_AES_GCM_256, TLS_CIPHER_CHACHA20_POLY1305, TLS_RX, TLS_TX, Tls12CryptoInfoAesGcm128,
  Tls12CryptoInfoAesGcm256, Tls12CryptoInfoChacha20Poly1305, TlsCryptoInfo, install_ktls_key,
};
#[cfg(all(target_os = "linux", feature = "watch"))]
pub use hio_linux_sys::mount::LinuxMountWatch;
#[cfg(all(target_os = "linux", feature = "shm"))]
pub use hio_linux_sys::shm::LinuxShm;
#[cfg(all(target_os = "linux", feature = "signal"))]
pub use hio_linux_sys::signal::LinuxSignal;
#[cfg(all(target_os = "linux", feature = "watch"))]
pub use hio_linux_sys::watch::LinuxDirWatch;
#[cfg(all(target_os = "linux", feature = "tty"))]
pub use hio_posix::tty::PosixRawGuard as LinuxRawGuard;
#[cfg(all(target_os = "linux", feature = "uds"))]
pub use hio_posix::uds_pass::MAX_PASS_FD;
#[cfg(all(target_os = "linux", feature = "uring"))]
pub use hio_uring::op_code;
#[cfg(all(target_os = "linux", feature = "fs"))]
pub use select::LinuxFile;
#[cfg(all(target_os = "linux", feature = "watch"))]
pub use select::LinuxMountWatchHandle;
#[cfg(target_os = "linux")]
pub use select::{LinuxBackend, LinuxDriver, LinuxPlatform, LinuxWake};
#[cfg(all(target_os = "linux", feature = "net"))]
pub use select::{LinuxBufPool, LinuxManagedBuf, LinuxManagedBufRaw, LinuxSock, UnboundSock};
