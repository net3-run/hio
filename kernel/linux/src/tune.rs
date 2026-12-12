//! Linux hardware and environment probes used to derive a tuning profile.
//!
//! The shared [`LinuxTopo`] probe already reports the allowed CPUs with their
//! Perf/Eff classification and NUMA node. This module adds the facts a
//! [`hio_trait::ProfileEnv`] still needs, such as the cgroup CPU quota. It also
//! selects the efficiency cores from a topology snapshot, confines a blocking
//! worker to that class, and exposes the first-allocation NUMA policy, all as
//! best-effort calls so a runtime never treats an unsupported kernel as an
//! error.
//!
//! Every probe is read-only and falls back silently: a missing sysfs file, an
//! unknown value or a rejected syscall leaves the conservative answer (all
//! performance cores, no quota, no NUMA binding).

use std::{fs, path::Path};

use hio_linux_sys::topo::{self, confine_current, probe_cpu_li, read_trim};
use hio_trait::{CoreKind, CpuInfo};

/// Root of the cgroup v2 hierarchy.
const CGROUP_ROOT: &str = "/sys/fs/cgroup";

/// Collects the efficiency cores of `cpu_li` with their node and SMT sibling.
///
/// `cpu_li` is an allowed-CPU snapshot such as [`probe_cpu_li`] returns, so a
/// caller that already holds the topology classifies it here without touching
/// sysfs again: the snapshot's `kind` is already the shared topology answer. The
/// result keeps the input order and is empty on a machine whose cores are all
/// performance cores.
pub fn eff_cpu_li(cpu_li: &[CpuInfo]) -> Vec<CpuInfo> {
  cpu_li
    .iter()
    .copied()
    .filter(|cpu| cpu.kind == CoreKind::Eff)
    .collect()
}

/// Collects the allowed efficiency cores of this process.
///
/// A caller that already probed the topology passes its snapshot to
/// [`eff_cpu_li`] instead; both apply the same single rule.
pub fn probe_eff_cpu_li() -> Vec<CpuInfo> {
  let Ok(cpu_li) = probe_cpu_li() else {
    return Vec::new();
  };
  eff_cpu_li(&cpu_li)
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
    if read_trim(root.join(path).join(file))
      .ok()
      .is_some_and(|text| finite(&text))
    {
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
  if let Some(profile) = read_trim("/sys/firmware/acpi/platform_profile").ok()
    && matches!(profile.as_str(), "low-power" | "quiet")
  {
    return true;
  }
  let Ok(dir) = fs::read_dir("/sys/class/power_supply") else {
    return false;
  };
  dir.flatten().any(|entry| {
    let path = entry.path();
    read_trim(path.join("type"))
      .ok()
      .is_some_and(|ty| ty == "Battery")
      && read_trim(path.join("status"))
        .ok()
        .is_some_and(|status| status == "Discharging")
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
  topo::set_numa_policy(node).is_ok()
}

#[cfg(test)]
#[path = "../tests/unit/tune.rs"]
mod test;
