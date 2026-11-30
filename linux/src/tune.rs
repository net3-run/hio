//! Linux hardware and environment probes used to derive a tuning profile.
//!
//! The shared [`LinuxTopo`] probe already reports the allowed CPUs, their NUMA
//! node and a first Perf/Eff classification. This module adds the facts a
//! [`hio_trait::ProfileEnv`] still needs: the kernel's own hybrid core type and
//! the cgroup CPU quota. It also classifies the efficiency cores from either a
//! fresh probe or a topology snapshot, confines a blocking worker to that class,
//! and exposes the first-allocation NUMA policy, all as best-effort calls so a
//! runtime never treats an unsupported kernel as an error.
//!
//! Every probe is read-only and falls back silently: a missing sysfs file, an
//! unknown value or a rejected syscall leaves the conservative answer (all
//! performance cores, no quota, no NUMA binding).

use std::{fs, path::Path};

use hio_linux_sys::topo::{confine_current, probe_cpu_li};
use hio_trait::{CoreKind, CpuInfo};
use libc::{MPOL_PREFERRED, SYS_set_mempolicy, c_ulong, syscall};

/// Root of the sysfs CPU topology tree.
const CPU_ROOT: &str = "/sys/devices/system/cpu";

/// Root of the cgroup v2 hierarchy.
const CGROUP_ROOT: &str = "/sys/fs/cgroup";

/// Words of the stack NUMA node mask.
const NODE_WORD_CNT: usize = 16;

/// Bits in one mask word.
const WORD_BIT_CNT: usize = c_ulong::BITS as usize;

/// `topology/core_type` value of an efficiency core.
const CORE_TYPE_EFF: &str = "0";

/// `topology/core_type` value of a performance core.
const CORE_TYPE_PERF: &str = "1";

/// Collects the efficiency cores of `cpu_li` with their node and SMT sibling.
///
/// `cpu_li` is an allowed-CPU snapshot such as [`probe_cpu_li`] returns, so a
/// caller that already holds the topology classifies it here instead of walking
/// sysfs a second time. The result keeps the input order and is empty on a
/// machine whose cores are all performance cores.
pub fn eff_cpu_li(cpu_li: &[CpuInfo]) -> Vec<CpuInfo> {
  cpu_kind_li(cpu_li)
    .into_iter()
    .filter_map(|(cpu, kind)| matches!(kind, CoreKind::Eff).then_some(cpu))
    .collect()
}

/// Collects the allowed efficiency cores of this process.
///
/// A caller that already probed the topology passes its snapshot to
/// [`eff_cpu_li`] instead; both classify through the same single pass.
pub fn probe_eff_cpu_li() -> Vec<CpuInfo> {
  let Ok(cpu_li) = probe_cpu_li() else {
    return Vec::new();
  };
  eff_cpu_li(&cpu_li)
}

/// Classifies `cpu_li` once, pairing every CPU with its core class.
///
/// An unreadable CPU capacity and the shared probe's own classification are both
/// accepted inputs, so a kernel that exports only the hybrid CPU list is still
/// classified.
fn cpu_kind_li(cpu_li: &[CpuInfo]) -> Vec<(CpuInfo, CoreKind)> {
  let cap_li: Vec<Option<u32>> = cpu_li.iter().map(|cpu| cpu_capacity(cpu.id)).collect();
  let max_capacity = cap_li.iter().flatten().copied().max().unwrap_or(0);
  cpu_li
    .iter()
    .zip(cap_li)
    .map(|(cpu, cap)| (*cpu, classify(cpu.id, cap, max_capacity, cpu.kind)))
    .collect()
}

/// Classifies one core from its kernel facts.
fn classify(cpu: u16, capacity: Option<u32>, max_capacity: u32, fallback: CoreKind) -> CoreKind {
  if let Some(kind) = core_type(cpu) {
    return kind;
  }
  match capacity {
    Some(cap) if cap < max_capacity => CoreKind::Eff,
    _ => fallback,
  }
}

/// Reports whether this process is capped by a cgroup CPU quota.
///
/// Cgroup v2 stores the answer in `cpu.max` as `$MAX $PERIOD`, where `max`
/// means unlimited; the walk covers every ancestor cgroup because a parent may
/// carry the only finite quota. A cgroup v1 hierarchy is read from the
/// `cpu.cfs_quota_us` file of the `cpu` controller, where a negative value is
/// unlimited. A host without either file reports no quota.
pub fn cgroup_cpu_quota() -> bool {
  if let Some(rel) = self_cgroup_rel("") {
    let root = Path::new(CGROUP_ROOT);
    if walk_quota(root, &rel, "cpu.max", v2_quota_finite) {
      return true;
    }
  }
  // The process has one v1 path, which every candidate mount point shares.
  let Some(rel) = self_cgroup_rel("cpu") else {
    return false;
  };
  // A v1 hierarchy mounts the controller at one combined or plain directory.
  ["cpu,cpuacct", "cpu"].into_iter().any(|mount| {
    let root = Path::new(CGROUP_ROOT).join(mount);
    walk_quota(&root, &rel, "cpu.cfs_quota_us", v1_quota_finite)
  })
}

/// Whether a cgroup v2 `cpu.max` value limits the process.
fn v2_quota_finite(text: &str) -> bool {
  text
    .split_whitespace()
    .next()
    .is_some_and(|max| max != "max")
}

/// Whether a cgroup v1 `cpu.cfs_quota_us` value limits the process.
fn v1_quota_finite(text: &str) -> bool {
  text.trim().parse::<i64>().is_ok_and(|quota| quota > 0)
}

/// Checks the quota file of `rel` and of every ancestor cgroup.
fn walk_quota(root: &Path, rel: &str, file: &str, finite: impl Fn(&str) -> bool) -> bool {
  let mut cur = Some(rel);
  while let Some(path) = cur {
    if read_trim(root.join(path).join(file)).is_some_and(|text| finite(&text)) {
      return true;
    }
    cur = if path.is_empty() {
      None
    } else {
      Some(path.rsplit_once('/').map_or("", |(parent, _)| parent))
    };
  }
  false
}

/// Relative cgroup path of this process under `controller`.
///
/// An empty controller selects the cgroup v2 line; a named one selects the v1
/// line whose controller list contains it.
fn self_cgroup_rel(controller: &str) -> Option<String> {
  let text = fs::read_to_string("/proc/self/cgroup").ok()?;
  text.lines().find_map(|line| {
    let mut field_li = line.splitn(3, ':');
    let _id = field_li.next()?;
    let ctrl = field_li.next()?;
    let rel = field_li.next()?;
    let matches = if controller.is_empty() {
      ctrl.is_empty()
    } else {
      ctrl.split(',').any(|name| name == controller)
    };
    matches.then(|| rel.trim_start_matches('/').to_owned())
  })
}

/// Reports whether the machine currently runs on battery or low-power mode.
///
/// The check follows the platform profile first, then every battery the kernel
/// exposes; a desktop without either file is never low power.
pub fn low_power() -> bool {
  if let Some(profile) = read_trim("/sys/firmware/acpi/platform_profile")
    && matches!(profile.as_str(), "low-power" | "quiet")
  {
    return true;
  }
  let Ok(dir) = fs::read_dir("/sys/class/power_supply") else {
    return false;
  };
  dir.flatten().any(|entry| {
    let path = entry.path();
    read_trim(path.join("type")).is_some_and(|ty| ty == "Battery")
      && read_trim(path.join("status")).is_some_and(|status| status == "Discharging")
  })
}

/// Confines a blocking worker to `eff_li`, the machine's efficiency cores.
///
/// The whole class stays in the affinity mask, so a burst of blocking work
/// spreads over every efficiency core instead of serialising on the first one,
/// and the explicit mask still reaches cores outside the affinity a pinned
/// runtime passed down to the worker. Returns `false` when the list is empty or
/// the kernel rejects the mask, leaving the worker on its inherited affinity.
pub fn confine_eff_cpu(eff_li: &[CpuInfo]) -> bool {
  confine_current(eff_li).is_ok()
}

/// Prefers the NUMA node of the first allowed CPU for later allocations.
///
/// A caller that already holds the topology passes the node to
/// [`bind_local_numa_node`] instead of re-probing sysfs here.
pub fn bind_local_numa() -> bool {
  let Ok(cpu_li) = probe_cpu_li() else {
    return false;
  };
  cpu_li
    .first()
    .is_some_and(|cpu| bind_local_numa_node(cpu.numa.0))
}

/// Prefers `node` for the allocations this thread makes next.
///
/// The policy is an optimisation: a kernel without NUMA, a seccomp filter or a
/// mask that cannot hold the node id reports `false` instead of failing the
/// caller, and the caller keeps its default allocation policy.
pub fn bind_local_numa_node(node: u16) -> bool {
  let word_ix = usize::from(node) / WORD_BIT_CNT;
  if word_ix >= NODE_WORD_CNT {
    return false;
  }
  let mut nodemask = [0 as c_ulong; NODE_WORD_CNT];
  nodemask[word_ix] |= 1 << (usize::from(node) % WORD_BIT_CNT);
  // `get_nodes()` decrements `maxnode` before copying, so one bit past the
  // requested id keeps that id inside the copied mask.
  let maxnode = usize::from(node) + 2;
  // SAFETY: the kernel reads at most `BITS_TO_LONGS(maxnode - 1)` bits, which
  // stays inside the 16-word mask, and only reads the bitmap.
  let res = unsafe {
    syscall(
      SYS_set_mempolicy,
      MPOL_PREFERRED,
      nodemask.as_ptr(),
      maxnode,
    )
  };
  res == 0
}

/// Reads the hybrid core type of `cpu`, when the kernel exposes one.
fn core_type(cpu: u16) -> Option<CoreKind> {
  let text = read_trim(format!("{CPU_ROOT}/cpu{cpu}/topology/core_type"))?;
  match text.as_str() {
    CORE_TYPE_EFF => Some(CoreKind::Eff),
    CORE_TYPE_PERF => Some(CoreKind::Perf),
    other if other.eq_ignore_ascii_case("atom") => Some(CoreKind::Eff),
    other if other.eq_ignore_ascii_case("core") => Some(CoreKind::Perf),
    _ => None,
  }
}

/// Reads the relative capacity of `cpu`, if the kernel exports it.
fn cpu_capacity(cpu: u16) -> Option<u32> {
  read_trim(format!("{CPU_ROOT}/cpu{cpu}/cpu_capacity"))?
    .parse()
    .ok()
}

/// Reads a sysfs or cgroup attribute and drops its trailing whitespace.
fn read_trim(path: impl AsRef<Path>) -> Option<String> {
  let mut text = fs::read_to_string(path).ok()?;
  let len = text.trim_end().len();
  text.truncate(len);
  Some(text)
}

#[cfg(test)]
#[path = "../tests/unit/tune.rs"]
mod test;
