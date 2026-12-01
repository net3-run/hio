//! Single-core runtime, explicit core pinning and symmetric multi-core orchestration.
//!
//! The application-facing types are re-exported at the crate root, the primary
//! facade spelling; this module is the explicit `hio::rt::` path. Scheduling
//! tuning knobs live in the hidden [`tuning`] submodule.

mod builder;
mod driver;
mod expand;
mod orch;
mod runtime;

use std::{cell::RefCell, rc::Rc};

#[cfg(feature = "mock")]
pub use builder::MockRuntimeBuilder;
pub use builder::RuntimeBuilder;
pub use driver::Backend;
#[cfg(feature = "mesh")]
pub(crate) use driver::no_numa_local_env;
#[doc(hidden)]
pub use expand::{
  __MacroCoreSpec, __macro_core_all, __macro_core_cnt, __macro_core_perf, __macro_mock_block_on,
  __macro_mock_cfg, __macro_run_each, __macro_run_master,
};
#[cfg(target_os = "linux")]
use hio_linux::{LinuxDriver, LinuxPlatform, LinuxTopo, LinuxWake};
#[cfg(target_os = "macos")]
use hio_mac::{MacDriver, MacPlatform, MacTopo, MacWake};
#[cfg(target_os = "windows")]
use hio_win::{WinDriver, WinPlatform, WinTopo, WinWake};
#[cfg(feature = "mesh")]
pub(crate) use orch::no_cpu_err;
#[cfg(feature = "mock")]
pub use orch::run_each_mock;
pub use orch::{CoreCtx, run_each};
#[cfg(feature = "mock")]
pub use runtime::MockRuntime;
pub use runtime::{CoreRuntime, Runtime};

/// Scheduling weights, preemption and core-state tuning.
///
/// These knobs describe the executor's weighted-fair queue rather than the
/// runtime surface an application needs. They stay out of the documented
/// facade and are reachable here for diagnostics and tests.
#[doc(hidden)]
pub mod tuning {
  pub use hio_exec::{
    CORE_NOTIFIED, CORE_RUNNING, CORE_SLEEPING, CoreState, DEFAULT_PREEMPT_SLICE_NS, DEFAULT_SHARE,
    MAX_SCHED_GROUP, SchedGroup, group_share, maybe_yield, need_preempt, preempt_slice_ns,
    sched_group, set_group_share, set_preempt_slice_ns, try_group_share, try_set_group_share,
  };
}

#[cfg(feature = "dns")]
use crate::dns::Resolver;
#[cfg(feature = "net")]
use crate::net::NetCore;

#[cfg(target_os = "linux")]
/// Static platform selection on Linux.
pub type PlatPlatform = LinuxPlatform;
#[cfg(target_os = "linux")]
/// Static driver type on Linux.
pub type PlatDriver = LinuxDriver;
#[cfg(target_os = "linux")]
/// Static topology probe on Linux.
pub type PlatTopo = LinuxTopo;
#[cfg(target_os = "linux")]
/// Static remote wake handle on Linux.
#[doc(hidden)]
pub type PlatWake = LinuxWake;

#[cfg(target_os = "macos")]
/// Static platform selection on macOS.
pub type PlatPlatform = MacPlatform;
#[cfg(target_os = "macos")]
/// Static driver type on macOS.
pub type PlatDriver = MacDriver;
#[cfg(target_os = "macos")]
/// Static topology probe on macOS.
pub type PlatTopo = MacTopo;
#[cfg(target_os = "macos")]
/// Static remote wake handle on macOS.
#[doc(hidden)]
pub type PlatWake = MacWake;

#[cfg(target_os = "windows")]
/// Static platform selection on Windows.
pub type PlatPlatform = WinPlatform;
#[cfg(target_os = "windows")]
/// Static driver type on Windows.
pub type PlatDriver = WinDriver;
#[cfg(target_os = "windows")]
/// Static topology probe on Windows.
pub type PlatTopo = WinTopo;
#[cfg(target_os = "windows")]
/// Static remote wake handle on Windows.
#[doc(hidden)]
pub type PlatWake = WinWake;

thread_local! {
  /// Active driver handle installed for free I/O calls on this core thread.
  static CURRENT_DRIVER: RefCell<Option<Rc<PlatDriver>>> = const { RefCell::new(None) };
}

#[cfg(feature = "net")]
thread_local! {
  /// Core network context lazily built for the active runtime on this thread.
  static CURRENT_NET_CORE: RefCell<Option<NetCore>> = const { RefCell::new(None) };
}

#[cfg(feature = "dns")]
thread_local! {
  /// DNS resolver lazily built for the active runtime on this thread.
  static CURRENT_RESOLVER: RefCell<Option<Resolver>> = const { RefCell::new(None) };
}

/// Restores the thread-local driver slots when `Runtime::block_on` exits.
pub(crate) struct DriverGuard {
  prev: Option<Rc<PlatDriver>>,
  #[cfg(feature = "net")]
  prev_net: Option<NetCore>,
  #[cfg(feature = "dns")]
  prev_resolver: Option<Resolver>,
}

impl DriverGuard {
  pub(crate) fn enter(driver: Rc<PlatDriver>) -> Self {
    let prev = CURRENT_DRIVER.with(|slot| slot.borrow_mut().replace(driver));
    // The network context belongs to the runtime being entered, so a nested or
    // sequential `block_on` never reuses a context tied to a dropped driver.
    #[cfg(feature = "net")]
    let prev_net = CURRENT_NET_CORE.with(|slot| slot.borrow_mut().take());
    // The resolver holds the same runtime's network core and cache, so a new
    // run must not reuse an answer cache tied to a dropped driver.
    #[cfg(feature = "dns")]
    let prev_resolver = CURRENT_RESOLVER.with(|slot| slot.borrow_mut().take());
    Self {
      prev,
      #[cfg(feature = "net")]
      prev_net,
      #[cfg(feature = "dns")]
      prev_resolver,
    }
  }
}

impl Drop for DriverGuard {
  fn drop(&mut self) {
    let prev = self.prev.take();
    CURRENT_DRIVER.with(|slot| {
      *slot.borrow_mut() = prev;
    });
    #[cfg(feature = "net")]
    {
      let prev_net = self.prev_net.take();
      CURRENT_NET_CORE.with(|slot| {
        *slot.borrow_mut() = prev_net;
      });
    }
    #[cfg(feature = "dns")]
    {
      let prev_resolver = self.prev_resolver.take();
      CURRENT_RESOLVER.with(|slot| {
        *slot.borrow_mut() = prev_resolver;
      });
    }
  }
}

/// Returns the active driver handle if called inside a [`Runtime`] on this thread.
#[inline]
pub fn try_current_driver() -> Option<Rc<PlatDriver>> {
  CURRENT_DRIVER.with(|slot| slot.borrow().as_ref().map(Rc::clone))
}

/// Returns the active driver handle of the current thread's [`Runtime`].
///
/// Panics if called outside [`Runtime::block_on`] or a spawned task on the runtime thread.
#[inline]
pub fn current_driver() -> Rc<PlatDriver> {
  try_current_driver().expect("hio::current_driver called outside a hio::Runtime")
}

/// Returns the network context of the active runtime on this thread.
///
/// The context is built lazily on the first call of one [`Runtime::block_on`]
/// run and then shared by reference counting, so every socket opened through it
/// reuses the same driver handle and buffer pool. `None` means no runtime is
/// active on this thread.
#[cfg(feature = "net")]
#[inline]
pub fn try_current_net_core() -> Option<NetCore> {
  // The hot path clones only the cached context. `DriverGuard::enter` clears
  // the slot when a new runtime is entered, so a cached core always belongs to
  // the active run and no driver lookup is needed to validate it.
  if let Some(core) = CURRENT_NET_CORE.with(|slot| slot.borrow().as_ref().cloned()) {
    return Some(core);
  }
  // Cold path: the first call of a run builds the context from its driver.
  let driver = try_current_driver()?;
  Some(CURRENT_NET_CORE.with(|slot| {
    slot
      .borrow_mut()
      .get_or_insert_with(|| NetCore::new(driver))
      .clone()
  }))
}

/// Returns the network context of the active runtime on this thread.
///
/// Panics if called outside [`Runtime::block_on`] or a spawned task on the runtime thread.
#[cfg(feature = "net")]
#[inline]
pub fn current_net_core() -> NetCore {
  try_current_net_core().expect("hio::net::current_net_core called outside a hio::Runtime")
}

/// Returns the DNS resolver of the active runtime on this thread.
///
/// The resolver is built lazily on the first call of one [`Runtime::block_on`]
/// run, with the host's system configuration loaded once, and then shared by
/// reference counting. Its answer cache therefore lives exactly as long as the
/// active run. `None` means no runtime is active on this thread.
#[cfg(feature = "dns")]
#[inline]
pub fn try_current_resolver() -> Option<Resolver> {
  if let Some(resolver) = CURRENT_RESOLVER.with(|slot| slot.borrow().as_ref().cloned()) {
    return Some(resolver);
  }
  let core = try_current_net_core()?;
  let mut cfg = hio_dns::DnsCfg::new();
  hio_dns::load_system_cfg(&mut cfg);
  Some(CURRENT_RESOLVER.with(|slot| {
    slot
      .borrow_mut()
      .get_or_insert_with(|| hio_dns::Resolver::new(core, cfg))
      .clone()
  }))
}

/// Returns the DNS resolver of the active runtime on this thread.
///
/// Panics if called outside [`Runtime::block_on`] or a spawned task on the
/// runtime thread.
#[cfg(feature = "dns")]
#[inline]
pub fn current_resolver() -> Resolver {
  try_current_resolver().expect("hio::dns::current_resolver called outside a hio::Runtime")
}
