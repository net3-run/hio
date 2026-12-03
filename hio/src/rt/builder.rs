//! Builder shared by the host and mock single-core runtimes.
//!
//! [`CoreBuilder`] owns the geometry and affinity options once; the plan
//! parameter carries the parts that differ between the platform runtimes
//! ([`HostPlan`]) and the deterministic backend ([`MockPlan`]).

#[cfg(feature = "mock")]
use std::rc::Rc;
use std::{io, time::Duration};

#[cfg(feature = "mock")]
use hio_exec::NS_PER_TICK;
use hio_exec::{BlockingCfg, Executor, PollBudget, set_backoff_from_profile};
#[cfg(feature = "mock")]
use hio_mock::{MockPlatform, MockTopo};
#[cfg(feature = "mock")]
use hio_trait::Topology;
use hio_trait::{
  DriverCfg, HardwareProfile, IoDriver, Platform, PollMode, ProfileEnv, ProfilePreset,
};

#[cfg(target_os = "linux")]
use super::driver::init_eff_cpu_li;
#[cfg(feature = "mock")]
use super::runtime::MockRuntime;
use super::{
  PlatPlatform, PlatTopo,
  driver::{
    Backend, apply_numa_local, build_driver, env_flag, low_power, no_numa_local_env, page_byte_u32,
    pin_with, platform_cgroup_cpu_quota, platform_worker_init, resolve_backend, sync_poll_with_cap,
  },
  runtime::Runtime,
};

/// Host-specific builder state: the event loop and hardware profile policy.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct HostPlan {
  backend: Backend,
  profile: Option<HardwareProfile>,
  preset: ProfilePreset,
  preset_set: bool,
  /// Whether [`CoreBuilder::sq_cap`] pinned the submission ring depth.
  sq_cap_set: bool,
  /// Whether [`CoreBuilder::cq_mult`] pinned the completion multiplier.
  cq_mult_set: bool,
}

impl Default for HostPlan {
  #[inline]
  fn default() -> Self {
    Self {
      backend: Backend::Auto,
      profile: None,
      preset: ProfilePreset::Balanced,
      preset_set: false,
      sq_cap_set: false,
      cq_mult_set: false,
    }
  }
}

/// Mock-specific builder state: the deterministic plan carries no tuning knobs.
#[cfg(feature = "mock")]
#[doc(hidden)]
#[derive(Debug, Clone, Copy, Default)]
pub struct MockPlan;

/// Builder over one plan, holding every option two single-core runtimes share.
///
/// The common setters live in one implementation, so a new option reaches both
/// [`RuntimeBuilder`] and [`MockRuntimeBuilder`] without a second copy.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct CoreBuilder<P> {
  cfg: DriverCfg,
  pin_cpu: Option<u16>,
  pin_li: Option<Vec<u16>>,
  numa_local: bool,
  tick_ns: u64,
  plan: P,
}

/// Builder for a single-core [`Runtime`] with explicit driver geometry and CPU affinity.
pub type RuntimeBuilder = CoreBuilder<HostPlan>;

/// Builder for a single-core [`MockRuntime`] with simulated CPU affinity.
#[cfg(feature = "mock")]
pub type MockRuntimeBuilder = CoreBuilder<MockPlan>;

impl<P: Default> CoreBuilder<P> {
  /// Creates a builder with default [`DriverCfg`] and no CPU pinning.
  #[inline]
  pub fn new() -> Self {
    Self {
      cfg: DriverCfg::new(),
      pin_cpu: None,
      pin_li: None,
      numa_local: false,
      tick_ns: 0,
      plan: P::default(),
    }
  }
}

impl<P> CoreBuilder<P> {
  /// Requests pinning the runtime thread to logical CPU `cpu`.
  #[inline]
  pub fn pin_cpu(mut self, cpu: u16) -> Self {
    self.pin_cpu = Some(cpu);
    self
  }

  /// Requests pinning to the first eligible logical CPU in `li`.
  #[inline]
  pub fn pin_li(mut self, li: Vec<u16>) -> Self {
    self.pin_li = Some(li);
    self
  }

  /// Prefers a CPU on the NUMA node of the first allowed CPU when resolving
  /// [`Self::pin_li`].
  ///
  /// An explicit [`Self::pin_cpu`] is always honoured. A single-core runtime
  /// keeps every allocation and the event loop on the pinned core, so choosing
  /// a node-local CPU keeps the whole core inside one NUMA domain.
  #[inline]
  pub fn numa_local(mut self, enabled: bool) -> Self {
    self.numa_local = enabled;
    self
  }

  /// Configures the timer-wheel tick resolution in nanoseconds (`0` uses the
  /// backend default).
  #[inline]
  pub fn tick_ns(mut self, tick_ns: u64) -> Self {
    self.tick_ns = tick_ns;
    self
  }

  /// Resolves the pin against `topo` with the builder's affinity policy.
  #[cfg(feature = "mock")]
  #[inline]
  fn resolve_pin<T: Topology>(&self, topo: &T) -> Option<u16> {
    pin_with(topo, self.pin_cpu, self.pin_li.as_deref(), self.numa_local)
  }
}

impl CoreBuilder<HostPlan> {
  /// Sets the submission queue capacity.
  #[inline]
  pub fn sq_cap(mut self, n: u32) -> Self {
    self.cfg = self.cfg.with_sq_cap(n);
    self.plan.sq_cap_set = true;
    self
  }

  /// Sets the completion queue capacity multiplier.
  #[inline]
  pub fn cq_mult(mut self, mult: u32) -> Self {
    self.cfg = self.cfg.with_cq_mult(mult);
    self.plan.cq_mult_set = true;
    self
  }

  /// Installs a fully derived hardware profile.
  ///
  /// An explicit profile wins over the automatic derivation, except where the
  /// driver or kernel reports the request unsupported: [`Runtime::profile`]
  /// then returns the effective value.
  #[inline]
  pub fn profile(mut self, profile: HardwareProfile) -> Self {
    self.plan.profile = Some(profile);
    self
  }

  /// Selects a coarse tuning preset when no explicit profile is installed.
  ///
  /// On an explicit profile the preset rewrites the resource fields through
  /// [`HardwareProfile::with_preset`] during build; an explicit wait policy
  /// survives.
  #[inline]
  pub fn preset(mut self, preset: ProfilePreset) -> Self {
    self.plan.preset = preset;
    self.plan.preset_set = true;
    self
  }

  /// Selects the event loop to build.
  ///
  /// A variant that names another platform's loop is rejected by [`Self::build`]
  /// with [`io::ErrorKind::Unsupported`]; [`Backend::Auto`] is always accepted.
  #[inline]
  pub fn backend(mut self, backend: Backend) -> Self {
    self.plan.backend = backend;
    self
  }

  /// Sets the fixed file descriptor table capacity.
  #[inline]
  pub fn fixed_fd_cap(mut self, cap: u32) -> Self {
    self.cfg = self.cfg.with_fixed_fd_cap(cap);
    self
  }

  /// Controls whether every queued operation is submitted on each loop turn.
  #[inline]
  pub fn submit_all(mut self, enabled: bool) -> Self {
    self.cfg = self.cfg.with_submit_all(enabled);
    self
  }

  /// Controls whether a small buffered transfer may complete in the runtime thread.
  #[inline]
  pub fn inline_probe(mut self, enabled: bool) -> Self {
    self.cfg = self.cfg.with_inline_probe(enabled);
    self
  }

  /// Controls whether a file open may run in the runtime thread.
  ///
  /// Disabling it keeps every open an in-flight ring entry, which a caller needs
  /// when it must be able to cancel or time out an open of a special file.
  #[inline]
  pub fn inline_open(mut self, enabled: bool) -> Self {
    self.cfg = self.cfg.with_inline_open(enabled);
    self
  }

  /// Pins the calling thread (best effort) and builds the single-core [`Runtime`].
  ///
  /// The hardware profile is derived from the topology (or taken from
  /// [`Self::profile`]) before the driver is created, so ring depth, wait mode,
  /// timer tick and blocking-pool bound all come from one source. The power and
  /// cgroup gates combine the `HIO_LOW_POWER` / `HIO_CGROUP_CPU_QUOTA`
  /// environment switches with the platform's own probes, and the driver and
  /// blocking pool receive the timer tick and worker policy derived here. After
  /// the driver exists, the profile is rewritten with the geometry and
  /// capabilities the backend actually settled on, and [`Runtime::profile`]
  /// reports those effective values.
  pub fn build(self) -> io::Result<Runtime> {
    let topo = PlatPlatform::probe_topo().ok();
    self.build_with_topo(topo.as_ref())
  }

  /// Builds the runtime over an already probed topology.
  ///
  /// [`Self::build`] probes once and forwards the snapshot here; a caller that
  /// already owns one (the `#[hio::main]` entry points do) reuses it instead of
  /// walking the hardware again.
  pub(crate) fn build_with_topo(self, topo: Option<&PlatTopo>) -> io::Result<Runtime> {
    // Reject a backend this platform can never run before touching affinity, so
    // that request leaves the thread unpinned. A backend this build or kernel
    // lacks still fails in `build_driver` below, after pinning, which keeps the
    // ring memory and descriptors on the pinned NUMA node.
    let backend = resolve_backend(self.plan.backend)?;
    // Read the switch once for the whole build: the pin, the NUMA policy and
    // the profile resolution below must all see the same answer.
    let no_numa_local = no_numa_local_env();
    // Classify the process-wide efficiency-core list while this thread still
    // sees every allowed CPU: a lazily probed list inside a blocking worker
    // would inherit the mask of whichever runtime spawned it first, and a
    // P-core pinned runtime would then freeze a list without any efficiency
    // core. The build's topology snapshot answers it without a second probe.
    #[cfg(target_os = "linux")]
    init_eff_cpu_li(topo);
    let (mut profile, cfg, tick_ns) = self.resolve(topo, no_numa_local)?;
    // Pin first, so the ring memory and descriptors the driver allocates below
    // stay on the pinned NUMA node. The pin itself keeps the historical opt-in:
    // a profile preference alone never pins a thread the caller did not ask to
    // pin.
    let pin_numa_local = self.numa_local && !no_numa_local;
    let pinned_cpu =
      topo.and_then(|topo| pin_with(topo, self.pin_cpu, self.pin_li.as_deref(), pin_numa_local));
    // Apply the profile's local-node preference before the driver allocates:
    // Linux sets the thread memory policy, Windows hints the ideal processor
    // and macOS has no per-thread equivalent. The policy is best effort: a
    // rejected request leaves the default in place instead of failing build.
    if profile.numa_local && !no_numa_local {
      apply_numa_local(topo, pinned_cpu);
    }
    let (driver, _wake) = build_driver(&cfg, backend, tick_ns)?;
    // The driver may have widened or narrowed the requested geometry.
    let actual = driver.cfg();
    profile.sq_cap = actual.sq_cap;
    profile.cq_mult = actual.cq_mult;
    profile.poll_mode = actual.poll_mode;
    profile.napi = actual.napi;
    profile.net_busy_poll_us = actual.net_busy_poll_us;
    profile = sync_poll_with_cap(profile, driver.cap());
    profile.timer_tick_ns = tick_ns;
    // Hand the profile's spin/yield depths to the one process-wide backoff word
    // the executor and queue hot paths read through `Backoff::new`. Without a
    // build the word keeps the measured default its lazy probe installs, so a
    // queue or channel used on its own is unchanged. The word is process-wide
    // rather than per-core, and the last writer wins: a later build, or an
    // explicit `set_cfg`, replaces these depths.
    set_backoff_from_profile(&profile);
    let exec = Executor::with_tick_ns(driver, tick_ns);
    exec.set_poll_budget(PollBudget::from_mode(profile.poll_mode));
    exec.set_blocking_cfg(
      BlockingCfg::new()
        .with_max_thread(profile.max_blocking_thread)
        .with_idle_timeout(Duration::from_secs(u64::from(profile.max_blocking_idle_s)))
        .with_worker_init(platform_worker_init()),
    );
    Ok(Runtime::from_parts(exec, pinned_cpu, profile))
  }

  /// Resolves the hardware profile, the driver geometry and the timer tick.
  ///
  /// This is the part of [`Self::build`] that decides how a driver is shaped. A
  /// caller that installs its own drivers, such as the pinned shard workers of
  /// `hio::mesh::Sharded`, resolves them once through this method so its rings and
  /// waits follow the same tuning as a [`Runtime`] without pinning the calling
  /// thread here.
  pub(crate) fn resolve(
    &self,
    topo: Option<&PlatTopo>,
    no_numa_local: bool,
  ) -> io::Result<(HardwareProfile, DriverCfg, u64)> {
    let no_auto_poll = env_flag("HIO_NO_AUTO_POLL");
    // A launcher that already knows the power or cgroup state can state it
    // through the environment; otherwise the platform probe answers. Each
    // source is read once per build and is off when neither reports.
    let low_power = low_power();
    let cgroup_cpu_quota = env_flag("HIO_CGROUP_CPU_QUOTA") || platform_cgroup_cpu_quota();
    let env = ProfileEnv {
      page_byte: page_byte_u32(),
      preset: self.plan.preset,
    };
    let mut profile = match self.plan.profile {
      // The preset is applied here rather than in the setter, so
      // `.preset(..).profile(..)` and `.profile(..).preset(..)` agree.
      Some(profile) if self.plan.preset_set => profile.with_preset(self.plan.preset),
      Some(profile) => profile,
      None => topo.map_or_else(
        || HardwareProfile::derive(&[], env),
        |topo| HardwareProfile::auto_from_topo(topo, env),
      ),
    };
    if no_auto_poll || low_power {
      profile.poll_mode = PollMode::Interrupt;
      profile.napi = false;
      profile.net_busy_poll_us = 0;
    }
    // A cgroup CPU quota makes a kernel polling thread compete with the
    // throttled process itself, so an explicit `SqPoll` falls back too.
    if cgroup_cpu_quota && profile.poll_mode.is_sq_poll() {
      profile.poll_mode = PollMode::Interrupt;
    }
    if no_numa_local {
      profile.numa_local = false;
    } else if self.numa_local {
      profile.numa_local = true;
    }
    let cfg = self.resolve_cfg(&profile);
    cfg.validate().map_err(|err| {
      io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("invalid driver configuration: {err}"),
      )
    })?;
    // The timer tick is known before the driver exists so a backend whose waits
    // must round up to the wheel (macOS `kevent64`) receives it at construction.
    let tick_ns = if self.tick_ns != 0 {
      self.tick_ns
    } else {
      profile.timer_tick_ns
    };
    Ok((profile, cfg, tick_ns))
  }

  /// Resolves the driver configuration from the profile and explicit builder geometry.
  fn resolve_cfg(&self, profile: &HardwareProfile) -> DriverCfg {
    let mut cfg = profile.to_driver_cfg(self.cfg);
    // An explicit builder choice wins over the derived geometry, so a caller
    // that tunes the ring keeps its value while the profile still supplies the
    // wait policy.
    if self.plan.sq_cap_set {
      cfg.sq_cap = self.cfg.sq_cap;
    }
    if self.plan.cq_mult_set {
      cfg.cq_mult = self.cfg.cq_mult;
    }
    cfg
  }
}

#[cfg(feature = "mock")]
impl CoreBuilder<MockPlan> {
  /// Pins the calling thread in the mock topology and builds the runtime.
  pub fn build(self) -> io::Result<MockRuntime> {
    let topo = <MockTopo as Topology>::probe()?;
    self.build_with_topo(&topo)
  }

  /// Builds over an already probed mock topology.
  ///
  /// The symmetric mock orchestration probes once and shapes every worker from
  /// the same snapshot.
  pub(crate) fn build_with_topo(self, topo: &MockTopo) -> io::Result<MockRuntime> {
    let pinned_cpu = self.resolve_pin(topo);
    let (driver, _wake) = <MockPlatform as Platform>::new_driver(&self.cfg)?;
    let tick_ns = if self.tick_ns == 0 {
      NS_PER_TICK
    } else {
      self.tick_ns
    };
    let clock = Rc::clone(&driver);
    Ok(MockRuntime::from_parts(
      Executor::with_clock_and_tick_ns(driver, clock, tick_ns),
      pinned_cpu,
    ))
  }
}

impl<P: Default> Default for CoreBuilder<P> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
