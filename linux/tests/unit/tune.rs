use std::{fs, path::Path};

use hio_linux_sys::topo::LinuxTopo;
use hio_trait::Topology;

use super::*;

/// Classifies one logical CPU as a performance or efficiency core.
///
/// The kernel's `topology/core_type` wins when it exists; every other kernel
/// is classified by `cpu_capacity` against `max_capacity`, and a CPU the
/// kernel cannot describe is a performance core. Only a capacity strictly
/// below the widest one marks an efficiency core, matching the hybrid rule of
/// the shared topology probe. No runtime consumer needs this single-CPU
/// entry point yet, so it lives beside its tests.
fn core_kind(cpu: u16, max_capacity: u32) -> CoreKind {
  classify(cpu, cpu_capacity(cpu), max_capacity, CoreKind::Perf)
}

/// Classifies every allowed logical CPU, ordered by id.
///
/// Each capacity is read once. The shared topology probe already knows the
/// hybrid lists some kernels export, so its classification is the fallback
/// when neither `core_type` nor a distinct capacity describes the core. No
/// runtime consumer needs this list form yet, so it lives beside its tests.
fn probe_core_kind_li() -> Vec<(u16, CoreKind)> {
  let Ok(cpu_li) = probe_cpu_li() else {
    return Vec::new();
  };
  cpu_kind_li(&cpu_li)
    .into_iter()
    .map(|(cpu, kind)| (cpu.id, kind))
    .collect()
}

#[test]
fn the_core_list_matches_the_allowed_snapshot() {
  let topo = LinuxTopo::probe().expect("topology probe failed");
  let allowed_li = topo.allowed_cpu_li();
  let kind_li = probe_core_kind_li();
  assert_eq!(
    kind_li.len(),
    allowed_li.len(),
    "the classification covers exactly the allowed CPUs"
  );
  let id_li: Vec<u16> = kind_li.iter().map(|&(id, _)| id).collect();
  let want_li: Vec<u16> = allowed_li.iter().map(|cpu| cpu.id).collect();
  assert_eq!(id_li, want_li, "the classification keeps CPU id order");

  // A machine with one capacity or no capacity at all is not hybrid, so every
  // core must be a performance core.
  let cap_li: Vec<Option<u32>> = allowed_li
    .iter()
    .map(|cpu| {
      fs::read_to_string(format!(
        "/sys/devices/system/cpu/cpu{}/cpu_capacity",
        cpu.id
      ))
      .ok()
      .and_then(|txt| txt.trim().parse().ok())
    })
    .collect();
  let max_cap = cap_li.iter().flatten().copied().max();
  let uniform = cap_li.iter().all(|cap| *cap == max_cap || cap.is_none());
  // A hybrid kernel also exports a core list or a per-CPU core type; without
  // one of those, equal capacities mean a uniform performance machine.
  let hybrid = Path::new("/sys/devices/cpu_atom/cpus").exists()
    || Path::new("/sys/devices/cpu_core/cpus").exists()
    || allowed_li.iter().any(|cpu| {
      Path::new(&format!(
        "/sys/devices/system/cpu/cpu{}/topology/core_type",
        cpu.id
      ))
      .exists()
    });
  if uniform && !hybrid {
    assert!(
      kind_li.iter().all(|&(_, kind)| kind == CoreKind::Perf),
      "a non-hybrid machine must report every core as performance"
    );
  }
}

#[test]
fn the_eff_core_probe_agrees_with_the_classification() {
  let topo = LinuxTopo::probe().expect("topology probe failed");
  let want_li: Vec<u16> = probe_core_kind_li()
    .into_iter()
    .filter_map(|(id, kind)| (kind == CoreKind::Eff).then_some(id))
    .collect();
  let snapshot_li: Vec<u16> = eff_cpu_li(topo.allowed_cpu_li())
    .iter()
    .map(|cpu| cpu.id)
    .collect();
  let probed_li: Vec<u16> = probe_eff_cpu_li().iter().map(|cpu| cpu.id).collect();
  assert_eq!(
    snapshot_li, want_li,
    "the topology snapshot must classify the same cores as the full probe"
  );
  assert_eq!(
    probed_li, want_li,
    "a fresh probe must classify the same cores"
  );
}

#[test]
fn a_missing_hybrid_file_falls_back_to_performance() {
  // A CPU id no kernel exports has neither `core_type` nor `cpu_capacity`.
  assert_eq!(core_kind(u16::MAX, 1_024), CoreKind::Perf);
}
