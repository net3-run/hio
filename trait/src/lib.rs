#![cfg_attr(not(feature = "std"), no_std)]
//! Pure contract layer shared by every hio backend.
//!
//! The crate compiles under `#![no_std]` with `alloc` by default. The optional
//! `std` feature adds lossless conversions between [`IoError`], the path views
//! and the standard library types; it changes no contract signature.

#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

extern crate alloc;

#[cfg(test)]
extern crate std;

mod aux;
mod bitdir;
mod buf;
mod cap;
mod driver;
mod error;
mod ewma;
mod fs;
mod io_class;
mod mount;
mod net;
#[cfg(feature = "std")]
pub mod net_ext;
mod path;
mod proc;
mod profile;
mod sched;
mod shm;
mod signal;
mod stream;
mod tcp;
pub mod text;
mod topo;
mod tty;
mod udp;
mod uds;
mod wake;
mod watch;

pub use aux::AuxDrain;
pub use bitdir::BitDir;
pub use buf::{
  IoBuf, IoBufMut, IoSliceMutRaw, IoSliceRaw, IoVecBuf, IoVecBufMut, SetLen, UdpBatch, UdpBatchMut,
  UdpPktMeta,
};
pub use cap::{Cap, ReactorKind};
pub use driver::{DriverCfg, DriverCfgError, DriverPair, IoDriver, Platform, PollMode, SetupTier};
#[cfg(feature = "std")]
pub use error::foreign_handle;
/// Completion result that hands the buffer back together with the outcome.
pub use error::{BufResult, ErrorKind, IoError, IoResult};
pub use ewma::EwmaWatermark;
pub use fs::{
  Advise, AsDriverFile, BulkDirEntry, DirEntry, FileStat, FsBulkDirDriver, FsDriver, FsExtDriver,
  OpenOpt, SendFileDriver, SyncMode, VolumeInfo,
};
pub use io_class::{DEFAULT_IO_SHARE, IoClass, IoClassCfg, IoOpKind, MAX_IO_CLASS};
pub use mount::{
  MountEvent, MountEventKind, MountWatchDriver, diff_mount_li, diff_mount_snapshot, overflow_event,
};
#[cfg(feature = "std")]
pub use net::NetStdDriver;
pub use net::{Domain, NetDriver, NetExtDriver, Shutdown, SockCfg, SockKeepAlive, SockType};
#[cfg(all(feature = "std", not(unix)))]
pub use path::PathConvError;
pub use path::{IntoPathView, PathOwned, PathView};
pub use proc::{ProcSignal, ProcSpawnDriver, SpawnOpt, SpawnedProc, StdioMode};
pub use profile::{HardwareProfile, PlacePolicy, ProfileEnv, ProfilePreset};
pub use sched::{Clock, LocalSpawn, ReclaimHook};
pub use shm::{SharedPark, ShmDriver, ShmRegion, SyncScope, WaitOutcome};
pub use signal::{SignalDriver, SignalKind, SignalSet, SignalSetIter};
pub use stream::{
  AsyncReadAtRent, AsyncReadManaged, AsyncReadRent, AsyncWriteAtRent, AsyncWriteRent,
};
pub use tcp::{AsDriverSock, AsKtlsFd, KtlsCipher, KtlsKey, KtlsVersion, TcpDriver};
pub use topo::{CoreId, CoreKind, CpuInfo, NumaId, Placement, Topology};
pub use tty::{TtyDriver, TtyInfo};
pub use udp::{UdpDriver, check_udp_batch_cap, check_udp_cap, udp_empty_cap_err};
pub use uds::{UdsDriver, UdsHandlePassDriver};
pub use wake::{DropReturn, DropTicket, RemoteWake, UiWakeAdapter, WakeRaw, WakeSink};
pub use watch::{
  DirEvent, DirEventKind, ProcExitStatus, RawPollKind, RawPollReady, WatchDriver, WatchFilter,
};

/// Byte size of `T`, reached through the 2024 prelude.
///
/// Keeps the exported macros free of absolute paths such as
/// `::core::mem::size_of` in their expansion.
#[doc(hidden)]
pub const fn __size_of<T>() -> usize {
  size_of::<T>()
}

/// Byte alignment of `T`, reached through the 2024 prelude.
#[doc(hidden)]
pub const fn __align_of<T>() -> usize {
  align_of::<T>()
}

/// Fails compilation when `$ty` violates its pinned byte count.
///
/// Two forms share one check:
///
/// - `assert_size!(T, 64)` pins the size to exactly 64 bytes.
/// - `assert_size!(T <= 24)` allows shrinking but forbids growth past 24 bytes.
///
/// Expands to an anonymous constant, so it costs nothing at run time. It works
/// at module scope and inside a function body, but `$ty` must be concrete: a
/// const item cannot name a generic parameter. Both forms accept any type: the
/// upper-bound form munches the type as token trees up to the `<=` separator
/// and re-parses it as a whole, so module paths, generics and arrays all work,
/// as in `inner::Pair<u64> <= 16` or `[u8; 24] <= 24`.
#[macro_export]
macro_rules! assert_size {
  (@check $ty:ty, $size:expr, $op:tt $(,)?) => {
    const _: () = assert!(
      $crate::__size_of::<$ty>() $op $size,
      "type size violates the pinned layout bound",
    );
  };
  // A `ty` fragment cannot be followed by `<=`, so munch one token tree per
  // step until the separator, then re-parse the accumulated tokens as one type.
  (@split [ $($ty:tt)* ] <= $bound:expr $(,)?) => {
    $crate::assert_size!(@check $($ty)*, $bound, <=);
  };
  (@split [ $($ty:tt)* ] $head:tt $($rest:tt)*) => {
    $crate::assert_size!(@split [ $($ty)* $head ] $($rest)*);
  };
  ($ty:ty, $size:expr $(,)?) => {
    $crate::assert_size!(@check $ty, $size, ==);
  };
  ($($ty:tt)+) => {
    $crate::assert_size!(@split [] $($ty)+);
  };
}

/// Fails compilation when `$ty` is not aligned to exactly `$align` bytes.
#[macro_export]
macro_rules! assert_align {
  ($ty:ty, $align:expr $(,)?) => {
    const _: () = assert!(
      $crate::__align_of::<$ty>() == $align,
      "type alignment differs from the pinned alignment",
    );
  };
}
