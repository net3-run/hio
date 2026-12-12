use std::{fs, path::Path};

use hio_linux_sys::topo::LinuxTopo;
use hio_trait::Topology;

use super::*;

/// Classifies every allowed logical CPU, ordered by id.
///
/// The snapshot kind already folds in the kernel's hybrid facts, so the test
/// only reads it back to check coverage and the non-hybrid fallback.
fn probe_core_kind_li() -> Vec<(u16, CoreKind)> {
  let Ok(cpu_li) = probe_cpu_li() else {
    return Vec::new();
  };
  cpu_li.iter().map(|cpu| (cpu.id, cpu.kind)).collect()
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
  // A hybrid kernel also exports an atom or performance core list; without
  // one of those, equal capacities mean a uniform performance machine.
  let hybrid = Path::new("/sys/devices/cpu_atom/cpus").exists()
    || Path::new("/sys/devices/cpu_core/cpus").exists();
  if uniform && !hybrid {
    assert!(
      kind_li.iter().all(|&(_, kind)| kind == CoreKind::Perf),
      "a non-hybrid machine must report every core as performance"
    );
  }
}

#[test]
fn a_probe_and_a_snapshot_select_the_same_eff_cores() {
  let topo = LinuxTopo::probe().expect("topology probe failed");
  let snapshot_li: Vec<u16> = eff_cpu_li(topo.allowed_cpu_li())
    .iter()
    .map(|cpu| cpu.id)
    .collect();
  let probed_li: Vec<u16> = probe_eff_cpu_li().iter().map(|cpu| cpu.id).collect();
  assert_eq!(
    snapshot_li, probed_li,
    "a snapshot and a fresh probe must select the same efficiency cores"
  );
}
