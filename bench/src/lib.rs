//! Measurement framework of the hio cross-runtime benchmark suite.
//!
//! The crate turns every registered [`SyncCase`] into one result row: the
//! harness calibrates the iteration count until one batch fills the sample
//! window, then times a fixed number of samples and reports the median, the
//! median absolute deviation and the throughput figures as machine readable
//! JSON, ready for the multi-host `rs.bench` collection flow.

#![deny(clippy::disallowed_types)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(clippy::undocumented_unsafe_blocks)]
#![expect(
  clippy::disallowed_methods,
  reason = "the benchmark harness spawns real producer/consumer threads and keeps std channels as comparison baselines"
)]
#![expect(
  clippy::disallowed_macros,
  reason = "the benchmark CLI reports progress and skipped cases on stderr"
)]

use std::{
  any::Any,
  borrow::Cow,
  cell::RefCell,
  env::consts::{ARCH, OS},
  fs::write,
  hint::black_box,
  panic::{AssertUnwindSafe, catch_unwind},
  rc::Rc,
  thread::available_parallelism,
  time::{Duration, Instant},
};
#[cfg(feature = "spin-stats")]
use std::{
  env,
  sync::atomic::{AtomicU64, Ordering as AtomicOrdering},
};

use base::{Drive, SyncCase, Work};
use hio::{Cap, HardwareProfile, PollMode, ProfilePreset};
use hio_queue::barrier;
#[cfg(feature = "spin-stats")]
use hio_queue::spin_stats;

/// Units every measured batch of this process reported, so a counter dump can
/// be normalised per unit instead of per batch.
#[cfg(feature = "spin-stats")]
static RUN_WORK: AtomicU64 = AtomicU64::new(0);
use sonic_rs::{Deserialize, Serialize};

pub mod base;
pub(crate) mod case;
pub(crate) mod lib_meta;
pub(crate) mod rt;

/// Number of timed samples taken per case.
const SAMPLE_CNT: usize = 15;
/// Iterations of the very first calibration batch.
const CAL_FIRST: u64 = 1;
/// Upper bound of the calibration loop.
pub(crate) const CAL_MAX: u64 = 1 << 26;
/// Default seconds one timed sample aims for.
pub const SAMPLE_SEC: f64 = 0.05;
/// Shortest sample window `--sec` accepts.
const SEC_MIN: f64 = 0.001;
/// Longest sample window `--sec` accepts.
const SEC_MAX: f64 = 1.0;
/// Nanoseconds of one second, the base of `ns_med` and `ops_s`.
const NS_PER_SEC: f64 = 1e9;
/// Prefix marking a row that stopped because the case itself failed.
const PANIC_PREFIX: &str = "panicked: ";
/// Longest panic message kept in `meta.skip_reason`, in bytes.
const PANIC_REASON_LEN: usize = 160;
/// Rank of the fifth percentile in the sorted sample array: the nearest rank
/// of 0.05 * (15 - 1) is index 1, computed here once by hand.
const P05_IDX: usize = 1;
/// Extra sample sets a noisy row may spend before its result is accepted.
const NOISE_RETRY_CNT: u32 = 2;
/// MAD above this fraction of the median marks a sample set as noisy.
const NOISE_RATIO: f64 = 0.1;
/// `p95 / median` above which a set counts as noisy. The MAD of a bimodal set
/// can be zero when one value fills half the samples, so this ratio catches the
/// sparse stalls that the deviation misses.
const NOISE_SPREAD: f64 = 1.5;
/// Single-operation probes of the tail latency pass.
const LAT_SAMPLE_CNT: usize = 128;
/// Wall time one tail probe should span so a coarse platform clock can resolve
/// it. macOS advances `mach_absolute_time` every ~41.7 ns, so a 2 ns operation
/// would otherwise quantise to zero.
const LAT_PROBE_MIN_NS: f64 = 1_000.0;
/// Upper bound of operations one tail probe may batch.
const LAT_PROBE_MAX_ITER: u64 = 1 << 10;
/// Nearest-rank index of the 50th percentile among [`LAT_SAMPLE_CNT`] probes.
const LAT_P50_IDX: usize = 63;
/// Nearest-rank index of the 99th percentile among [`LAT_SAMPLE_CNT`] probes.
const LAT_P99_IDX: usize = 126;
/// Highest probe index, which is the 99.9th percentile of the pass.
const LAT_P999_IDX: usize = 127;

// The median and MAD indexes assume an odd sample count.
const _: () = assert!(SAMPLE_CNT % 2 == 1);

/// Coarse tuning intent a row was measured with.
///
/// The tag mirrors [`hio::ProfilePreset`] and adds nothing to the runtime; it
/// only makes the preset a first-class grouping dimension for `mdGen.js`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetTag {
  /// Conservative defaults derived from the detected topology.
  #[default]
  Balanced,
  /// Tail-latency oriented tick and in-flight budget.
  Latency,
  /// Bulk-throughput oriented ring and in-flight budget.
  Throughput,
  /// Resident-memory oriented ring and blocking-pool bound.
  LowMemory,
}

/// Wait policy a row's runtime actually used.
///
/// This mirrors [`hio::PollMode`] without its payload, so the polling budget
/// lives in [`ProfileMeta::poll_us`] and the enum stays a plain JSON tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PollTag {
  /// Park in the kernel until a completion arrives.
  #[default]
  Interrupt,
  /// Reap completions from user space for a bounded budget.
  BusyPoll,
  /// Let a kernel submission-polling thread reap completions.
  SqPoll,
  /// Poll the completion queue from the submission path.
  IoPoll,
}

/// Effective hardware profile and backend capabilities of one measured row.
///
/// [`hio::Runtime::profile`] reports what the driver and kernel accepted, not
/// what the caller requested, and [`hio::Runtime::cap`] reports the probed
/// capability set. `mdGen.js` puts these fields into its fairness key, so rows
/// measured under a different page size, preset, wait policy, NAPI state or
/// ring geometry never enter the same average.
///
/// Every field has a serde default, so a row meta written before this summary
/// existed still deserializes: the missing object becomes `None` on
/// [`RowMeta::profile`], and a partially written object keeps its zero values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileMeta {
  /// Preset the row requested; the effective values below may differ.
  pub preset: PresetTag,
  /// Base page size the kernel maps and reclaims.
  pub page_byte: u32,
  /// Alignment a direct or unbuffered transfer needs.
  pub io_align: u32,
  /// Logical CPUs whose physical core is a performance core.
  pub perf_cpu_cnt: u32,
  /// Logical CPUs whose physical core is an efficiency core.
  pub eff_cpu_cnt: u32,
  /// Upper bound of blocking worker threads.
  pub max_blocking: u32,
  /// Effective submission queue depth.
  pub sq_cap: u32,
  /// Effective wait policy.
  pub poll_mode: PollTag,
  /// Busy-poll or submission-poll budget in microseconds; zero otherwise.
  pub poll_us: u32,
  /// Socket busy-poll budget in microseconds.
  pub net_busy_poll_us: u32,
  /// Whether the network completion path actually uses NAPI polling.
  pub napi: bool,
  /// Whether the backend can run an in-kernel submission-polling thread.
  pub cap_sqpoll: bool,
  /// Whether the backend can poll file completions.
  pub cap_iopoll: bool,
  /// Whether the backend advertises NAPI busy polling.
  pub cap_napi: bool,
}

impl From<ProfilePreset> for PresetTag {
  #[inline]
  fn from(preset: ProfilePreset) -> Self {
    match preset {
      ProfilePreset::Balanced => Self::Balanced,
      ProfilePreset::Latency => Self::Latency,
      ProfilePreset::Throughput => Self::Throughput,
      ProfilePreset::LowMemory => Self::LowMemory,
    }
  }
}

impl ProfileMeta {
  /// Captures the effective profile and capabilities one runtime reports.
  pub(crate) fn capture(preset: PresetTag, profile: HardwareProfile, cap: Cap) -> Self {
    let (poll_mode, poll_us) = match profile.poll_mode {
      PollMode::Interrupt => (PollTag::Interrupt, 0),
      PollMode::BusyPoll { us } => (PollTag::BusyPoll, us),
      PollMode::SqPoll { idle_us } => (PollTag::SqPoll, idle_us),
      PollMode::IoPoll => (PollTag::IoPoll, 0),
    };
    Self {
      preset,
      page_byte: profile.page_byte,
      io_align: profile.io_align,
      perf_cpu_cnt: profile.perf_cpu_cnt as u32,
      eff_cpu_cnt: profile.eff_cpu_cnt as u32,
      max_blocking: profile.max_blocking_thread as u32,
      sq_cap: profile.sq_cap,
      poll_mode,
      poll_us,
      net_busy_poll_us: profile.net_busy_poll_us,
      napi: profile.napi,
      cap_sqpoll: cap.sqpoll,
      cap_iopoll: cap.iopoll,
      cap_napi: cap.napi,
    }
  }
}

/// Compile-time and host conditions one result row was measured under.
///
/// Two rows of the same scene are only comparable when the fair dimensions
/// match, so `mdGen.js` groups by the `direct`, `thread` and `profile` fields
/// instead of averaging a direct row with a buffered one, a single-thread row
/// with a multi-thread one, or one hardware preset with another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RowMeta {
  /// Library and version tag of the measured implementation.
  pub version: Cow<'static, str>,
  /// Cargo feature that compiled this implementation in.
  pub feature: Cow<'static, str>,
  /// Worker threads of the runtime the row was measured on, zero when the
  /// implementation has no runtime of its own.
  pub thread: u64,
  /// Event reactor below the runtime: `io_uring`, `epoll`, `kqueue`, `iocp`,
  /// `hio_exec` or `none` for a pure userspace path.
  pub reactor: Cow<'static, str>,
  /// Whether the file path bypasses the page cache.
  pub direct: bool,
  /// Whether the implementation was built with a SIMD backend.
  pub simd: bool,
  /// Why this row was not measured on the current host; empty when measured.
  pub skip_reason: Cow<'static, str>,
  /// Effective hardware profile and capabilities, absent for rows whose
  /// implementation has no hio hardware profile.
  #[serde(default)]
  pub profile: Option<ProfileMeta>,
}

impl RowMeta {
  /// Builds a measured row meta tag.
  #[inline]
  pub const fn new(
    version: &'static str,
    feature: &'static str,
    thread: u64,
    reactor: &'static str,
    direct: bool,
  ) -> Self {
    Self {
      version: Cow::Borrowed(version),
      feature: Cow::Borrowed(feature),
      thread,
      reactor: Cow::Borrowed(reactor),
      direct,
      simd: false,
      skip_reason: Cow::Borrowed(""),
      profile: None,
    }
  }

  /// Marks this row as skipped with `reason` on the current host.
  #[inline]
  pub fn skipped(mut self, reason: &'static str) -> Self {
    self.skip_reason = Cow::Borrowed(reason);
    self
  }

  /// Attaches the effective runtime profile of this row.
  #[inline]
  pub const fn with_profile(mut self, profile: ProfileMeta) -> Self {
    self.profile = Some(profile);
    self
  }
}

impl Default for RowMeta {
  fn default() -> Self {
    Self::new("", "", 0, "", false)
  }
}

/// One measurable entry held by the [`Registry`].
pub struct CaseEntry {
  /// Scenario identity shared by every implementation, as `group/name`.
  pub scene: &'static str,
  /// Implementation name of the measured library or runtime.
  pub imp: &'static str,
  /// Unit of the secondary work amount.
  pub work: Work,
  /// Machine readable parameter stamps recorded beside the row.
  pub unit_li: Vec<(&'static str, u64)>,
  /// Conditions this row was measured under.
  pub meta: RowMeta,
  /// Resets long-lived state before a timed batch.
  pub prep: Box<dyn FnMut()>,
  /// Runs `iter` rounds and returns the secondary work amount.
  pub run: Box<dyn FnMut(u64) -> u64>,
  /// Upper bound of the calibration loop; virtual-clock scenes need a far
  /// smaller one, or one batch would grow into millions of spawned tasks.
  pub iter_max: u64,
  /// `false` when the host cannot run this case (its runtime is missing). The
  /// entry still counts for [`Registry::parity`], but the runner reports it as
  /// skipped with its `meta.skip_reason` instead of measuring it, so a host
  /// with fewer kernel facilities reports a marked subset of the case list.
  pub available: bool,
}

/// Ordered collection of every registered case.
pub struct Registry {
  /// Entry list, in registration order.
  pub entry_li: Vec<CaseEntry>,
  /// Availability stamped into cases registered while set.
  avail: bool,
  /// Conditions stamped into cases registered while set.
  meta: RowMeta,
  /// Skip reason stamped into unavailable cases registered while set.
  skip_reason: &'static str,
}

impl Registry {
  /// Creates an empty registry.
  pub fn new() -> Self {
    Self {
      entry_li: Vec::new(),
      avail: true,
      meta: RowMeta::default(),
      skip_reason: "",
    }
  }

  /// Whether cases registered now are measured on this host.
  #[inline]
  pub(crate) fn is_available(&self) -> bool {
    self.avail
  }

  /// Reason stamped into cases registered while unavailable.
  #[inline]
  pub(crate) fn skip_reason(&self) -> &'static str {
    self.skip_reason
  }

  /// Marks the cases registered from now on as available on this host or not.
  ///
  /// A case registered while unavailable is recorded for [`Self::parity`] but
  /// its constructor is never called, so a host whose kernel lacks a facility
  /// (such as `io_uring` before Linux 5.1) does not abort the whole run while
  /// the registry is built.
  pub(crate) fn set_available(&mut self, available: bool) {
    self.set_avail(
      available,
      if available { "" } else { "runtime unavailable" },
    );
  }

  /// Like [`Self::set_available`], recording why the cases are unavailable.
  pub(crate) fn set_avail(&mut self, available: bool, reason: &'static str) {
    self.avail = available;
    self.skip_reason = if available { "" } else { reason };
  }

  /// Stamps the conditions of the cases registered from now on.
  pub fn set_meta(&mut self, meta: RowMeta) {
    self.meta = meta;
  }

  /// Meta of one entry, falling back to the implementation name so no row is
  /// published without a version tag and a worker count.
  fn meta_of(&self, imp: &'static str) -> RowMeta {
    if self.meta.version.is_empty() {
      RowMeta::new(imp, "", 1, "none", false)
    } else {
      self.meta.clone()
    }
  }

  /// Records a case that this host cannot run, without constructing its runtime.
  fn stub(
    &mut self,
    scene: &'static str,
    imp: &'static str,
    work: Work,
    unit_li: Vec<(&'static str, u64)>,
  ) {
    self.skip(scene, imp, work, unit_li, self.skip_reason);
  }

  /// Registers a case this host cannot run, using the current metadata or
  /// falling back to `imp` with reason shown in the report.
  pub(crate) fn skip(
    &mut self,
    scene: &'static str,
    imp: &'static str,
    work: Work,
    unit_li: Vec<(&'static str, u64)>,
    reason: &'static str,
  ) {
    let meta = self.meta_of(imp);
    self.entry_li.push(CaseEntry {
      scene,
      imp,
      work,
      unit_li,
      meta: meta.skipped(reason),
      prep: Box::new(|| {}),
      run: Box::new(|_| 0),
      iter_max: 1,
      available: false,
    });
  }

  /// Adds one synchronous case built by `mk`.
  pub fn sync<C, F>(
    &mut self,
    scene: &'static str,
    work: Work,
    unit_li: Vec<(&'static str, u64)>,
    mk: F,
  ) where
    C: SyncCase + 'static,
    F: FnOnce() -> C,
  {
    self.sync_capped(scene, work, unit_li, CAL_MAX, mk);
  }

  /// Adds one fixed-work synchronous case that always measures `iter = 1` per sample.
  pub fn sync_once<C, F>(
    &mut self,
    scene: &'static str,
    work: Work,
    unit_li: Vec<(&'static str, u64)>,
    mk: F,
  ) where
    C: SyncCase + 'static,
    F: FnOnce() -> C,
  {
    self.sync_capped(scene, work, unit_li, 1, mk);
  }

  /// Adds one synchronous case with an explicit calibration ceiling `iter_max`.
  pub fn sync_capped<C, F>(
    &mut self,
    scene: &'static str,
    work: Work,
    unit_li: Vec<(&'static str, u64)>,
    iter_max: u64,
    mk: F,
  ) where
    C: SyncCase + 'static,
    F: FnOnce() -> C,
  {
    if !self.avail {
      self.stub(scene, C::NAME, work, unit_li);
      return;
    }
    let case = Rc::new(RefCell::new(mk()));
    let mut meta = self.meta_of(C::NAME);
    if let Some(profile) = case.borrow().profile_meta() {
      meta = meta.with_profile(profile);
    }
    let prep_case = Rc::clone(&case);
    self.entry_li.push(CaseEntry {
      scene,
      imp: C::NAME,
      work,
      unit_li,
      meta,
      prep: Box::new(move || prep_case.borrow_mut().prep()),
      run: Box::new(move |iter| {
        let work = case.borrow_mut().run(black_box(iter));
        #[cfg(feature = "spin-stats")]
        RUN_WORK.fetch_add(work, AtomicOrdering::Relaxed);
        work
      }),
      iter_max,
      available: true,
    });
  }

  /// Adds one runtime-generic scenario instantiated on adapter `D`.
  ///
  /// The scenario body is a plain function pointer, so one scenario written
  /// against [`Drive`] measures every adapter without duplication.
  #[expect(
    clippy::too_many_arguments,
    reason = "the scene signature carries its label, unit table and adapters side by side"
  )]
  pub fn r#async<D, F, M>(
    &mut self,
    scene: &'static str,
    work: Work,
    unit_li: Vec<(&'static str, u64)>,
    iter_max: u64,
    f: F,
    mk: M,
  ) where
    D: Drive,
    F: Fn(&mut D, u64) -> u64 + 'static,
    M: FnOnce() -> D,
  {
    if !self.avail {
      self.stub(scene, D::NAME, work, unit_li);
      return;
    }
    let mut rt = Box::new(mk());
    self.entry_li.push(CaseEntry {
      scene,
      imp: D::NAME,
      work,
      unit_li,
      meta: self.meta_of(D::NAME),
      prep: Box::new(|| {}),
      run: Box::new(move |iter| f(&mut *rt, black_box(iter))),
      iter_max,
      available: true,
    });
  }

  /// Deterministic fingerprint of the registered case set.
  ///
  /// Hosts merged into one report must agree on it, so a partial re-run
  /// against cached results of a different build fails loudly. The row identity
  /// alone is not enough: a scene whose work unit or unit stamps changed
  /// measures something else under the same `scene/imp` name, so those fields
  /// join the hash and a semantic change cannot be merged with an older result
  /// silently.
  ///
  /// Only names join the hash, never values or the iteration cap. A unit stamp
  /// such as the detected mesh core count legitimately differs between hosts,
  /// and a capability difference (NAPI, io_uring, a platform-only scene) turns
  /// an available case into a stub with a different cap; hashing either would
  /// make two hosts of the same build disagree.
  pub fn parity(&self) -> String {
    let mut id_li: Vec<String> = self
      .entry_li
      .iter()
      .map(|e| {
        let unit = e
          .unit_li
          .iter()
          .map(|(name, _)| *name)
          .collect::<Vec<_>>()
          .join(",");
        format!("{}/{}#{}#{unit}", e.scene, e.imp, e.work.tag())
      })
      .collect();
    id_li.sort_unstable();
    let joined = id_li.join("\n");
    format!("{:016x}", ihash::hash64(joined.as_bytes()))
  }
}

impl Default for Registry {
  fn default() -> Self {
    Self::new()
  }
}

/// Builds the registry with every case the current features provide.
pub fn registry() -> Registry {
  let mut reg = Registry::new();
  case::reg(&mut reg);
  reg
}

/// One measured result row.
#[derive(Serialize)]
pub struct Row {
  /// Full row identity, `scene/imp`.
  pub id: String,
  /// Scenario identity shared by every implementation.
  pub scene: &'static str,
  /// Implementation name.
  pub imp: &'static str,
  /// Work unit tag of the secondary amount.
  pub work: &'static str,
  /// Machine readable parameter stamps.
  pub unit_li: Vec<(&'static str, u64)>,
  /// Conditions this row was measured under, including the skip reason.
  pub meta: RowMeta,
  /// Iterations of one timed sample.
  pub iter: u64,
  /// Median nanoseconds per iteration.
  pub ns_med: f64,
  /// Median absolute deviation of the retained samples.
  pub ns_mad: f64,
  /// Fifth percentile of the retained samples.
  pub ns_p05: f64,
  /// Ninety-fifth percentile of the retained samples.
  pub ns_p95: f64,
  /// Median single-operation tail probe.
  pub ns_p50: f64,
  /// Ninety-ninth percentile single-operation tail probe.
  pub ns_p99: f64,
  /// Ninety-nine point ninth percentile single-operation tail probe.
  pub ns_p999: f64,
  /// Operations one tail probe batched; zero when the row is a fixed-work
  /// batch and its tail comes from the retained batch samples.
  pub lat_iter: u64,
  /// Sample sets spent before the retained one; above zero marks a row that
  /// was noisy and measured again.
  pub retry_cnt: u32,
  /// Operations per second derived from the median.
  pub ops_s: f64,
  /// Secondary throughput per second, zero when not applicable.
  pub thr_s: f64,
}

/// Host description recorded beside every report.
#[derive(Serialize)]
pub struct Meta {
  /// Operating system tag of `std::env::consts`.
  pub os: &'static str,
  /// Architecture tag of `std::env::consts`.
  pub arch: &'static str,
  /// Available parallelism reported by the runtime.
  pub cpu: usize,
  /// Whether the asymmetric wake protocol's hot half costs no hardware fence.
  ///
  /// `hio_chan` bounded endpoints above `ASYNC_SC_MAX_BOUND` pick the
  /// asymmetric pair only when this holds; otherwise the whole process stays on
  /// the symmetric SC protocol, so the `_sc` control rows stop pricing anything.
  pub light_barrier_free: bool,
}

/// Whole report written by one benchmark binary run.
#[derive(Serialize)]
pub struct Report {
  /// Registry fingerprint every merged host must agree on.
  pub parity: String,
  /// Host description.
  pub meta: Meta,
  /// Measured rows.
  pub row_li: Vec<Row>,
}

/// Borrowed view of [`Report`] written as a checkpoint during a run.
#[derive(Serialize)]
struct PartialReport<'a> {
  /// Registry fingerprinted before the first case ran.
  parity: &'a str,
  /// Host description.
  meta: &'a Meta,
  /// Rows finished so far.
  row_li: &'a [Row],
}

/// One sorted sample set with the statistics derived from it.
struct Sample {
  /// Sorted per-iteration nanoseconds.
  sorted: [f64; SAMPLE_CNT],
  /// Median.
  med: f64,
  /// Median absolute deviation.
  mad: f64,
  /// `p95 / median`, the scale-free spread used to compare sample sets.
  spread: f64,
}

/// Collects one sample set, sorts it and derives its statistics.
fn sample(entry: &mut CaseEntry, iter: u64) -> Sample {
  let mut sorted = [0.0_f64; SAMPLE_CNT];
  for slot in &mut sorted {
    (entry.prep)();
    let t0 = Instant::now();
    (entry.run)(iter);
    *slot = t0.elapsed().as_secs_f64() * NS_PER_SEC / iter as f64;
  }
  sorted.sort_unstable_by(|a, b| a.total_cmp(b));
  let mid = SAMPLE_CNT / 2;
  let med = sorted[mid];
  let p95 = sorted[SAMPLE_CNT - 1 - P05_IDX];
  let mut dev_li = sorted.map(|x| (x - med).abs());
  dev_li.sort_unstable_by(|a, b| a.total_cmp(b));
  Sample {
    sorted,
    med,
    mad: dev_li[mid],
    spread: if med > 0.0 { p95 / med } else { 1.0 },
  }
}

/// Single-operation tail percentiles of one entry.
///
/// A scalable scene is probed with as many iterations as one measurement needs
/// to outlast the platform clock tick, then normalised back to one request,
/// spawn or message. A fixed-work scene cannot be split, so its tail comes from
/// the retained batch samples and describes one whole batch.
fn lat_probe(entry: &mut CaseEntry, set: &Sample) -> (f64, f64, f64, u64) {
  if entry.iter_max <= 1 {
    // A fixed-work batch cannot be split, so its two tail columns both name
    // the slowest retained batch instead of pretending to resolve finer ranks.
    let worst = set.sorted[SAMPLE_CNT - 1];
    return (set.med, worst, worst, 0);
  }
  // A probe shorter than the clock tick would quantise to zero on macOS and
  // produce a meaningless P50. Batch enough iterations to span a microsecond,
  // cap the batch so a slow scene does not spend the whole budget on probes,
  // and divide the result back to one operation.
  let probe_iter = if set.med > 0.0 {
    (LAT_PROBE_MIN_NS / set.med).ceil() as u64
  } else {
    1
  }
  .clamp(1, LAT_PROBE_MAX_ITER);
  let mut lat = [0.0_f64; LAT_SAMPLE_CNT];
  for slot in &mut lat {
    (entry.prep)();
    let t0 = Instant::now();
    let work = (entry.run)(probe_iter);
    let spent = t0.elapsed().as_secs_f64() * NS_PER_SEC;
    // Op and Msg scenes report how many operations one probe executed, so a
    // minimum batch of 4 or 64 is normalised back to one operation. Byte rows
    // report bytes instead, so their probe divides by the iteration count.
    *slot = match entry.work {
      Work::Byte => spent / probe_iter as f64,
      _ if work > 1 => spent / work as f64,
      _ => spent / probe_iter as f64,
    };
  }
  lat.sort_unstable_by(|a, b| a.total_cmp(b));
  (
    lat[LAT_P50_IDX],
    lat[LAT_P99_IDX],
    lat[LAT_P999_IDX],
    probe_iter,
  )
}

/// Whether one set carries too much interference to accept as measured.
#[inline]
fn noisy(sample: &Sample) -> bool {
  sample.med > 0.0 && (sample.mad > sample.med * NOISE_RATIO || sample.spread > NOISE_SPREAD)
}

/// Reports one entry this host cannot run, with every measurement at zero.
fn skip_row(entry: CaseEntry) -> Row {
  let reason = entry.meta.skip_reason.clone();
  zero_row(
    entry.scene,
    entry.imp,
    entry.work,
    entry.unit_li,
    entry.meta,
    reason,
  )
}

/// Reports one entry as a zero row tagged with `reason`.
fn zero_row(
  scene: &'static str,
  imp: &'static str,
  work: Work,
  unit_li: Vec<(&'static str, u64)>,
  meta: RowMeta,
  reason: Cow<'static, str>,
) -> Row {
  Row {
    id: format!("{scene}/{imp}"),
    scene,
    imp,
    work: work.tag(),
    unit_li,
    meta: RowMeta {
      skip_reason: reason,
      ..meta
    },
    iter: 0,
    ns_med: 0.0,
    ns_mad: 0.0,
    ns_p05: 0.0,
    ns_p95: 0.0,
    ns_p50: 0.0,
    ns_p99: 0.0,
    ns_p999: 0.0,
    lat_iter: 0,
    retry_cnt: 0,
    ops_s: 0.0,
    thr_s: 0.0,
  }
}

/// Single-line, length-capped form of a panic payload for the report.
///
/// The reason lands in a Markdown table cell, so line breaks collapse to one
/// space and an over-long message is cut with an ellipsis.
fn panic_reason(payload: &(dyn Any + Send)) -> Cow<'static, str> {
  let text = payload
    .downcast_ref::<String>()
    .map(String::as_str)
    .or_else(|| payload.downcast_ref::<&str>().copied())
    .unwrap_or_default();
  let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
  if flat.is_empty() {
    return Cow::Borrowed(PANIC_PREFIX);
  }
  if flat.len() <= PANIC_REASON_LEN {
    return Cow::Owned(format!("{PANIC_PREFIX}{flat}"));
  }
  let mut cut = PANIC_REASON_LEN;
  while !flat.is_char_boundary(cut) {
    cut -= 1;
  }
  Cow::Owned(format!("{PANIC_PREFIX}{}…", &flat[..cut]))
}

/// Measures one entry and returns its row.
///
/// A case can fail on the host itself: a socket the kernel refuses, a device
/// that is absent. That must cost one row, not the whole matrix, so the panic
/// is caught here and the row is reported as skipped together with the reason.
pub fn measure(entry: CaseEntry, sec: f64) -> Row {
  let scene = entry.scene;
  let imp = entry.imp;
  // Kept outside the guarded region: a row that panicked still reports the
  // implementation it would have measured.
  let work = entry.work;
  let unit_li = entry.unit_li.clone();
  let meta = entry.meta.clone();
  match catch_unwind(AssertUnwindSafe(move || measure_inner(entry, sec))) {
    Ok(row) => row,
    Err(payload) => {
      let reason = panic_reason(&*payload);
      eprintln!("skip {scene}/{imp} ({reason})");
      zero_row(scene, imp, work, unit_li, meta, reason)
    }
  }
}

/// Runs the warm-up, the calibration and the samples of one entry.
fn measure_inner(mut entry: CaseEntry, sec: f64) -> Row {
  // Warm-up and lazy runtime initialisation outside the timed region.
  (entry.prep)();
  (entry.run)(1);

  // Calibrate the iteration count until one batch fills the sample window.
  let target = Duration::from_secs_f64(sec.max(SEC_MIN));
  let mut iter = CAL_FIRST;
  let mut work_per_op;
  loop {
    (entry.prep)();
    let t0 = Instant::now();
    let work = (entry.run)(iter);
    let spent = t0.elapsed();
    work_per_op = work as f64 / iter as f64;
    if spent >= target || iter >= entry.iter_max {
      break;
    }
    let scaled = u128::from(iter) * target.as_nanos() / spent.as_nanos().max(1);
    // The cap wins even when the doubling floor would pass it, so a fast
    // first batch can never push the next one past iter_max.
    iter = (scaled as u64).max(iter * 2).min(entry.iter_max);
  }

  // Timed samples: every batch starts from the prep hook.
  let mut set = sample(&mut entry, iter);
  let mut retry_cnt = 0;
  // A shared machine can perturb one sample set. A noisy set is measured again
  // and the one with the smaller spread wins. The retry count is recorded, so a
  // row that needed several attempts stays visible instead of looking clean.
  while retry_cnt < NOISE_RETRY_CNT && noisy(&set) {
    let retry = sample(&mut entry, iter);
    if retry.spread < set.spread {
      set = retry;
    }
    retry_cnt += 1;
  }

  let ops_s = if set.med > 0.0 {
    NS_PER_SEC / set.med
  } else {
    0.0
  };
  let thr_s = match entry.work {
    Work::Op => 0.0,
    _ => ops_s * work_per_op,
  };
  #[cfg(feature = "spin-stats")]
  if env::var_os("HIO_SPIN_STATS").is_some() {
    let work = RUN_WORK.swap(0, AtomicOrdering::Relaxed);
    // Opt-in per-row counter dump: the counters are thread local, and a `rt`
    // row drives every task on the calling thread, so one read covers the
    // whole round. Printed to stderr so `--json` stays parseable.
    eprintln!(
      "spin-stats {}/{} iter={} units={} {:?}",
      entry.scene,
      entry.imp,
      iter,
      work,
      spin_stats::take()
    );
  }
  let (ns_p50, ns_p99, ns_p999, lat_iter) = lat_probe(&mut entry, &set);
  Row {
    id: format!("{}/{}", entry.scene, entry.imp),
    scene: entry.scene,
    imp: entry.imp,
    work: entry.work.tag(),
    unit_li: entry.unit_li,
    meta: entry.meta,
    iter,
    ns_med: set.med,
    ns_mad: set.mad,
    ns_p05: set.sorted[P05_IDX],
    ns_p95: set.sorted[SAMPLE_CNT - 1 - P05_IDX],
    ns_p50,
    ns_p99,
    ns_p999,
    lat_iter,
    retry_cnt,
    ops_s,
    thr_s,
  }
}

/// Command line options of the example binary.
pub struct Opt {
  /// Prints the case list instead of measuring.
  pub list: bool,
  /// Emits the report as one JSON document on stdout.
  pub json: bool,
  /// Keeps only scenes containing this substring.
  pub filter: String,
  /// Keeps only implementations whose name contains this substring.
  pub imp: String,
  /// Matches `filter` / `imp` against the whole name instead of a substring.
  ///
  /// Substring matching is what a human types. A scene whose name is a prefix
  /// of a sibling (`chan/rt_spsc_b100` and `chan/rt_spsc_b100_sc`) cannot be
  /// selected alone that way, so a measurement that has to attribute a whole
  /// process to one row asks for the exact form.
  pub exact: bool,
  /// Seconds one timed sample aims for.
  pub sec: f64,
  /// Writes the JSON report to this path when non-empty.
  pub out: String,
}

impl Opt {
  /// `true` when the `scene` / `imp` row passes both filters.
  ///
  /// An empty filter keeps everything. A non-empty one matches a substring by
  /// default and the whole name under [`Self::exact`].
  pub fn keep(&self, scene: &str, imp: &str) -> bool {
    let hit = |name: &str, pat: &str| {
      if self.exact {
        name == pat
      } else {
        name.contains(pat)
      }
    };
    (self.filter.is_empty() || hit(scene, &self.filter))
      && (self.imp.is_empty() || hit(imp, &self.imp))
  }
}

/// Parses the example argument list; unknown flags and missing or invalid
/// values fail loudly.
///
/// # Panics
///
/// Panics on any malformed flag, which is a caller error on a developer tool.
pub fn opt_parse(arg_li: &[String]) -> Opt {
  let mut opt = Opt {
    list: false,
    json: false,
    filter: String::new(),
    imp: String::new(),
    exact: false,
    sec: SAMPLE_SEC,
    out: String::new(),
  };
  let mut it = arg_li.iter();
  while let Some(arg) = it.next() {
    match arg.as_str() {
      "--list" => opt.list = true,
      "--json" => opt.json = true,
      "--exact" => opt.exact = true,
      "--filter" | "--imp" => {
        let val = it.next().unwrap_or_else(|| panic!("{arg} needs a name"));
        if arg == "--filter" {
          opt.filter = val.clone();
        } else {
          opt.imp = val.clone();
        }
      }
      "--out" => {
        opt.out = it
          .next()
          .unwrap_or_else(|| panic!("--out needs a path"))
          .clone();
      }
      "--sec" => {
        let val = it
          .next()
          .unwrap_or_else(|| panic!("--sec needs a positive number"));
        let sec = val
          .parse::<f64>()
          .unwrap_or_else(|_| panic!("--sec is not a number: {val}"));
        // Clamping would silently time a different window than the caller
        // asked for, and every run would then look reproducible at the bound.
        if !(SEC_MIN..=SEC_MAX).contains(&sec) {
          panic!("--sec must be within {SEC_MIN}s and {SEC_MAX}s, got {val}");
        }
        opt.sec = sec;
      }
      other => panic!("unknown bench flag: {other}"),
    }
  }
  opt
}

/// Runs the filtered suite and returns the report.
///
/// Progress lines go to stderr, so stdout stays pure for the JSON collector.
///
/// # Panics
///
/// Panics when no selected case was measurable, so a mistyped `--filter` or
/// `--imp` fails the run instead of publishing an empty report with a success
/// status.
pub fn run(opt: &Opt) -> Report {
  // The shared data files outlive every single case, so the run owns their
  // removal: the guard deletes them on return and on unwinding, which keeps a
  // temp directory from collecting one 64 MiB file per run.
  let _clean = case::fs::DataGuard;
  let reg = registry();
  let parity = reg.parity();
  let meta = Meta {
    os: OS,
    arch: ARCH,
    cpu: available_parallelism().map_or(1, usize::from),
    light_barrier_free: barrier::light_barrier_free(),
  };
  let kept_li: Vec<CaseEntry> = reg
    .entry_li
    .into_iter()
    .filter(|e| opt.keep(e.scene, e.imp))
    .collect();
  let mut row_li = Vec::new();
  let total = kept_li.len();
  let mut measured = 0_usize;
  for (idx, entry) in kept_li.into_iter().enumerate() {
    if !entry.available {
      // The entry still counts for `parity`, so the case list stays comparable
      // across hosts. It is reported as a zero row carrying `skip_reason`, so a
      // chart shows "not applicable" instead of a fake zero measurement.
      eprintln!(
        "skip {}/{} {} {} ({})",
        idx + 1,
        total,
        entry.scene,
        entry.imp,
        entry.meta.skip_reason
      );
      row_li.push(skip_row(entry));
      checkpoint(&opt.out, &parity, &meta, &row_li);
      continue;
    }
    eprintln!("run {}/{} {} {}", idx + 1, total, entry.scene, entry.imp);
    let row = measure(entry, opt.sec);
    // A caught panic reports zero iterations, so it must not count as measured:
    // otherwise a host where every case failed would publish an all-zero report
    // with a success exit code.
    if row.iter > 0 {
      measured += 1;
    }
    row_li.push(row);
    // A single wedged case must not discard the rows finished before it. The
    // checkpoint is rewritten after every case; a killed run leaves a partial
    // report whose rows can be merged with a category rerun.
    checkpoint(&opt.out, &parity, &meta, &row_li);
  }
  eprintln!("measured {measured}/{total} case(s)");
  if measured == 0 {
    panic!(
      "no case ran: {total} case(s) matched `--filter`/`--imp`, none was measured; retry with a wider `--filter <substring>` or list the names with `--list`"
    );
  }
  Report {
    parity,
    meta,
    row_li,
  }
}

/// Writes the rows finished so far to `out`, when a path was given.
///
/// Progress lines already go to stderr; the partial report goes to the same
/// `--out` file the final report overwrites, so a hung or killed run keeps
/// every completed row instead of losing the whole suite.
fn checkpoint(out: &str, parity: &str, meta: &Meta, row_li: &[Row]) {
  if out.is_empty() {
    return;
  }
  let json = sonic_rs::to_string(&PartialReport {
    parity,
    meta,
    row_li,
  })
  .expect("serialize partial report");
  write(out, json).expect("write partial report");
}
