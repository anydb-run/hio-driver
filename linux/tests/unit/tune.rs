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

/// Splits a snapshot and reports both paths as plain strings for assertion.
fn rel_of(text: &str) -> (Option<&str>, Option<&str>) {
  let rel = cgroup_rel(text);
  (rel.v2, rel.v1)
}

#[test]
fn cgroup_rel_reads_a_pure_v2_snapshot() {
  assert_eq!(
    rel_of("0::/user.slice/app\n"),
    (Some("user.slice/app"), None),
    "an empty controller list is the unified hierarchy"
  );
}

#[test]
fn cgroup_rel_reads_a_pure_v1_snapshot() {
  assert_eq!(
    rel_of("4:cpu,cpuacct:/docker/abc\n2:memory:/docker/abc\n"),
    (None, Some("docker/abc")),
    "the cpu line supplies the v1 path"
  );
}

#[test]
fn cgroup_rel_finds_both_paths_in_either_order() {
  let v1_first = "4:cpu,cpuacct:/svc\n0::/svc\n";
  let v2_first = "0::/svc\n4:cpu,cpuacct:/svc\n";
  assert_eq!(rel_of(v1_first), (Some("svc"), Some("svc")));
  assert_eq!(rel_of(v2_first), (Some("svc"), Some("svc")));
}

#[test]
fn cgroup_rel_keeps_colons_in_the_path() {
  assert_eq!(
    rel_of("0::/svc:blue/leaf\n"),
    (Some("svc:blue/leaf"), None),
    "only the first two separators delimit the fields"
  );
}

#[test]
fn cgroup_rel_ignores_a_snapshot_without_the_cpu_controller() {
  let text = "2:memory:/svc\n1:name=systemd:/init.scope\n0::/svc\n";
  assert_eq!(
    rel_of(text),
    (Some("svc"), None),
    "a foreign controller is not a cpu mount"
  );
}

#[test]
fn cgroup_rel_keeps_the_first_matching_line() {
  let text = "0::/first\n0::/second\n3:cpu:/v1-first\n3:cpu:/v1-second\n";
  assert_eq!(rel_of(text), (Some("first"), Some("v1-first")));
}
