//! Static platform assembly facade for hio.
//!
//! Cross-platform application code depends on this facade and nothing below it.
//! The south-side isolation layer of a host (`openos::host_linux`,
//! `openos::host_macos`, `openos::host_win`, `openos::host_bare`) may depend on
//! the matching standalone backend directly when it has to mix a backend
//! primitive such as a raw poll handle into the host loop. Business code above
//! that layer consumes capabilities through `hio` only, so a platform choice
//! stays a compile-time alias here instead of a conditional at every call site.
//!
//! Hosted targets keep the standard-library assembly and the full `Runtime`
//! loop. A `target_os = "none"` build instead compiles the facade under
//! `#![no_std]` with `alloc`: [`rt`] statically binds the bare-metal driver,
//! and the `net`, `fs` and `watch` slices expose their backend-neutral types
//! without the host-only convenience functions that enter a runtime implicitly.

#![cfg_attr(target_os = "none", no_std)]
#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]

extern crate alloc;

/// Curated buffer traits and aligned/pooled buffer types.
pub mod buf {
  pub use hio_buf::{
    ALIGN_4K, AlignedBuf, BufError, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut,
    PageArena, PoolCfg, PooledBuf, ReadAtRentExt, ReadRentExt, SizeClass, Slice, WriteAtRentExt,
    WriteRentExt, io_align, page_byte, page_round_down, page_round_up,
  };
  #[cfg(feature = "bytes")]
  pub use hio_buf::{ByteBuf, ByteBufMut};
  pub use hio_trait::{
    AsyncReadAtRent, AsyncReadRent, AsyncWriteAtRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut,
    IoVecBuf, IoVecBufMut, SetLen,
  };
}
// The `bare` feature may be enabled on a hosted build, where the `rt` aliases
// below bind the host backend instead, so nothing else names the crate there.
// Keeping the import conditional is what stops the optional dependency from
// being reported as unused on exactly those builds.
// The `chan`, `dns`, `mesh`, `signal` and `tls` layers are std-hosted only:
// their crates enter `std` directly, so a `target_os = "none"` build with any
// of them enabled cannot link. The gate here and the `compile_error!` below
// turn that combination into a precise diagnosis instead of a missing-std
// error cascade. The same policy keeps the `mock` re-export off bare metal.
#[cfg(all(feature = "bare", not(target_os = "none")))]
use hio_bare as _;
#[cfg(all(feature = "chan", not(target_os = "none")))]
/// Curated hybrid lock-free channel facade for top-level `hio` users (`ikv`, `mpath`).
pub mod chan {
  pub use hio_chan::{
    AsyncRx, AsyncRxOp, AsyncTx, AsyncTxOp, BlockRx, BlockTx, CloseHandle, DEFAULT_WEIGHT,
    InlineWaitGroup, MAsyncRx, MAsyncTx, MRx, MTx, Multiplex, Mux, OneshotRx, OneshotTx, RecvErr,
    RecvTimeoutErr, Rx, Select, SelectMode, SelectRx, SelectToken, SendErr, SendTimeoutErr,
    SinkErr, TryRecvErr, TrySendErr, Tx, WaitGroup, WaitGuard, error, mpmc, mpsc, mux, null,
    oneshot, select, spsc, stream, wg,
  };
  // Flavor tags, gate bookkeeping, spare trimming and downgraded handles are
  // wiring between `hio_chan` primitives. The sub-crates and `bench` reach them
  // through `hio_chan` itself, so they stay out of the documented facade.
  #[doc(hidden)]
  pub use hio_chan::{
    ChanUiGate, Flavor, FlavorMc, FlavorMp, FlavorNew, FlavorSelect, NullQueue, OneshotPool,
    TrimSpare, UI_ARMED, UI_IDLE, UI_SIGNALED, WeakAsyncRx, WeakAsyncTx, WeakRx, WeakTx, ui_wake,
  };
}
#[cfg(all(feature = "dns", not(target_os = "none")))]
pub mod dns;
#[cfg(feature = "fs")]
pub mod fs;
#[cfg(feature = "macro")]
pub use hio_macro::{main, test};
#[cfg(all(feature = "mesh", not(target_os = "none")))]
pub mod mesh;
#[cfg(feature = "net")]
pub mod net;
#[cfg(feature = "proc")]
/// Child process spawning and signal control contracts.
pub mod proc {
  pub use hio_trait::{ProcSignal, ProcSpawnDriver, SpawnOpt, SpawnedProc, StdioMode};
}
#[cfg(feature = "req")]
pub mod req;
// Advanced entry: the application-facing types are re-exported at the crate
// root below, while this module is the documented explicit `hio::rt::` path.
// Its module documentation lives in `rt/mod.rs`.
#[cfg(not(target_os = "none"))]
pub mod rt;
// Same policy on bare metal: the root re-export at the bottom is the primary
// spelling of these aliases, and this module is the explicit path.
#[cfg(all(target_os = "none", feature = "bare"))]
pub mod rt {
  //! Static platform selection on bare metal.
  //!
  //! The aliases below are the only runtime surface a bare-metal build needs:
  //! the domain packages specialize on [`PlatDriver`], while the host-only
  //! `Runtime` and its builder stay out of this target.

  /// Static platform selection on bare metal.
  pub type PlatPlatform = hio_bare::BarePlatform;
  /// Static driver type on bare metal.
  pub type PlatDriver = hio_bare::BareDriver;
  /// Static topology probe on bare metal.
  pub type PlatTopo = hio_bare::BareTopo;
  /// Static remote wake handle on bare metal.
  #[doc(hidden)]
  pub type PlatWake = hio_bare::BareWake;

  /// Scheduling weights, preemption and core-state tuning.
  #[doc(hidden)]
  pub mod tuning {
    pub use hio_exec::{
      CORE_NOTIFIED, CORE_RUNNING, CORE_SLEEPING, CoreState, DEFAULT_PREEMPT_SLICE_NS,
      DEFAULT_SHARE, MAX_SCHED_GROUP, SchedGroup, group_share, maybe_yield, need_preempt,
      preempt_slice_ns, sched_group, set_group_share, set_preempt_slice_ns, try_group_share,
      try_set_group_share,
    };
  }
}
#[cfg(feature = "shm")]
/// Shared-memory queues, seqlock slabs and cross-process address parking.
///
/// Physical OS shared-memory allocation and adoption belong to the host
/// isolation layer (`openos::host_*`), which maps the region through
/// [`hio_trait::ShmDriver`] on the matching backend and hands the resulting
/// slice to this facade. The module itself issues no mapping syscall: it
/// exposes lock-free ring buffers, paged slabs and [`hio_trait::SharedPark`]
/// primitives that overlay caller-mapped bytes.
pub mod shm {
  pub use hio_queue::{
    OsSharedPark, ShmError, ShmHandle, ShmMpscRing, ShmPagedSlab, ShmParkCtx, ShmParkTable,
    ShmSpscRing,
  };
  pub use hio_trait::{SharedPark, ShmDriver, ShmRegion, SyncScope, WaitOutcome};
}
#[cfg(all(feature = "signal", not(target_os = "none")))]
/// Signal streams, one-shot waits, reload/shutdown latches and channel bridges.
pub mod signal {
  pub use hio_signal::{
    Control, ControlEvent, ReloadFlag, ShutdownFlag, Signal, SignalError, SignalWatch, ctrl_c,
    reload, shutdown, shutdown_all, wait, wait_any, watch_control_with, watch_reload_with,
    watch_shutdown_all_with, watch_shutdown_with, watch_with,
  };
  // The channel bridge exists only when `hio_signal/chan` is on, which this
  // facade ties to its own `chan` feature.
  #[cfg(feature = "chan")]
  pub use hio_signal::{
    ControlChan, SignalKindChan, watch_chan, watch_control_chan, watch_shutdown_all_close,
    watch_shutdown_close, watch_to_chan,
  };
  pub use hio_trait::{SignalDriver, SignalKind, SignalSet};
}
/// Slot, paged allocation and readiness-key primitives.
pub mod slab {
  // Intrusive-list links, page internals and completion actions are the
  // building blocks the drivers and `hio_sync` assemble themselves from. They
  // stay reachable here for compatibility but are hidden from the documented
  // facade; those crates depend on `hio_slab` directly.
  #[doc(hidden)]
  pub use hio_slab::{
    CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, Page,
    SLOT_PER_PAGE, SignalPoll, SignalTable, SlotCtx,
  };
  pub use hio_slab::{PagedSlab, SlotKey, SlotState};
}
/// Driver configuration, placement and reactor policy contracts.
///
/// These types belong to the backend contract rather than to the day-to-day
/// runtime handle, so they live behind the `r#trait` path instead of being
/// flattened onto the crate root. `trait` is a Rust keyword, hence the raw
/// identifier: callers write `hio::r#trait::DriverCfg`.
pub mod r#trait {
  pub use hio_trait::{
    DriverCfg, DriverCfgError, PlacePolicy, PollMode, ProfileEnv, ReactorKind, ReclaimHook,
    RemoteWake, SetupTier,
  };
}
#[cfg(feature = "sync")]
/// Single-core zero-allocation synchronization primitives.
pub mod sync {
  pub use hio_sync::{
    AbortFut, AbortSource, AbortToken, AbortedError, AcquireFut, AcquireTimeoutError, ClosedError,
    Gate, GateCloseFut, GateClosed, GateGuard, GateGuardOwned, MAX_PERMIT, Mutex, MutexGuard,
    MutexLockFut, Notified, Notify, OwnedSemaphorePermit, RecvError, RwLock, RwLockReadFut,
    RwLockReadGuard, RwLockWriteFut, RwLockWriteGuard, Semaphore, SemaphorePermit, SendError,
    TryAcquireError, TryLockError, TryRecvError, TrySendError, acquire_pair, acquire_pair_timeout,
    mpsc, oneshot, try_acquire_pair,
  };
}
#[cfg(feature = "tcp")]
pub mod tcp;
/// Timing primitives backed by the active runtime's 4 KB hierarchical wheel.
pub mod time {
  pub use hio_exec::{
    Deadline, Elapsed, Interval, Sleep, Timeout, interval, sleep, sleep_until, timeout, timeout_at,
  };
}
#[cfg(all(feature = "tls", not(target_os = "none")))]
/// Unbuffered TLS over any ownership-lending transport.
///
/// The transport stays a type parameter: `hio::tls` does not depend on the TCP
/// slice, so the same stream wraps a TCP connection, a Unix socket or a test
/// transport without pulling a protocol stack into the build.
pub mod tls {
  // Raw key derivation and the userspace record buffer size are internal to
  // `hio_tls`. `KtlsState` stays visible because it is the return type of
  // `TlsStream::ktls_state()`, and matching its variants is how a caller reads
  // the offload result.
  pub use hio_tls::{
    KtlsState, Result, SecretExtract, TlsAcceptor, TlsConnector, TlsError, TlsIo, TlsReadHalf,
    TlsStream, TlsWriteHalf, ktls_compiled,
  };
  #[doc(hidden)]
  pub use hio_tls::{
    USER_TLS_SIZE, ktls_cipher, ktls_key_of_raw, ktls_key_of_secret, ktls_version,
  };
}
#[cfg(not(target_os = "none"))]
pub mod topo;
#[cfg(feature = "tty")]
/// Terminal capability inspection and RAII raw-mode guards.
pub mod tty {
  pub use hio_trait::{TtyDriver, TtyInfo};
}
#[cfg(feature = "udp")]
pub mod udp;
#[cfg(feature = "uds")]
pub mod uds;
#[cfg(feature = "watch")]
pub mod watch;

#[cfg(not(target_os = "none"))]
pub use hio_exec::{BlockingHandle, spawn_blocking, try_spawn_blocking};
pub use hio_exec::{
  Either, JoinHandle, ReclaimId, join, register_reclaim, select, spawn_local, spawn_local_in,
  try_join, try_register_reclaim, try_spawn_local, try_spawn_local_in, unregister_reclaim,
  yield_now,
};
pub use hio_trait::{Cap, HardwareProfile, IoError, IoResult, ProfilePreset};
// Weighted-fair-queue shares, preemption and core-state words are tuning knobs.
// The documented path is `hio::rt::tuning`; this hidden glob keeps the existing
// root call sites in the integration tests compiling without a second list to
// maintain.
#[doc(hidden)]
pub use rt::tuning::*;
#[cfg(not(target_os = "none"))]
pub use rt::{
  Backend, CoreCtx, PlatDriver, PlatPlatform, Runtime, RuntimeBuilder, current_driver, run_each,
  try_current_driver,
};
#[cfg(all(feature = "mock", not(target_os = "none")))]
pub use rt::{MockRuntime, MockRuntimeBuilder, run_each_mock};
#[cfg(all(target_os = "none", feature = "bare"))]
pub use rt::{PlatDriver, PlatPlatform};
// Topology probes and remote-wake handles are platform-selection details rather
// than part of the root facade; `hio::rt` documents them.
#[cfg(any(not(target_os = "none"), all(target_os = "none", feature = "bare")))]
#[doc(hidden)]
pub use rt::{PlatTopo, PlatWake};
// Driver, placement and profile contracts are documented under `hio::r#trait`.
// The root aliases stay hidden because `bench` and the integration tests still
// name these types at the root.
#[doc(hidden)]
pub use r#trait::{
  DriverCfg, DriverCfgError, PlacePolicy, PollMode, ProfileEnv, ReactorKind, ReclaimHook,
  RemoteWake, SetupTier,
};

#[cfg(not(any(
  target_os = "linux",
  target_os = "macos",
  target_os = "windows",
  target_os = "none"
)))]
compile_error!("hio requires linux, macos, windows, or a bare-metal target");

#[cfg(all(target_os = "none", not(feature = "bare")))]
compile_error!("hio on a bare-metal target requires the `bare` feature for its static driver");

#[cfg(all(
  target_os = "none",
  any(
    feature = "chan",
    feature = "dns",
    feature = "mesh",
    feature = "mock",
    feature = "signal",
    feature = "tls"
  )
))]
compile_error!(
  "hio on a bare-metal target cannot enable the hosted-only features \
   `chan`, `dns`, `mesh`, `mock`, `signal` and `tls`; their crates need std"
);
