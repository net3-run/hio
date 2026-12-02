//! Mount-snapshot compaction and watch-id reuse assertions.
//!
//! The compaction pass and the id allocator are private to the crate, so the
//! tests compile only through the `#[path]` include of `src/mount.rs` and
//! keep their private access.

use super::*;

/// Block size used by the synthetic records.
///
/// The diff only compares the field, so the base page keeps the fixtures on
/// the same granularity as a real 16 KiB-page host instead of pinning 4 KiB.
fn block_byte() -> u64 {
  page_byte() as u64
}

/// Builds a mounted record for one mount point.
fn mount_ev(
  mount_point: impl Into<PathOwned>,
  fs_type: &str,
  block_size: u64,
  total_byte: u64,
  avail_byte: u64,
) -> MountEvent {
  MountEvent {
    kind: MountEventKind::Mounted,
    mount_point: mount_point.into(),
    fs_type: fs_type.to_owned(),
    vol_info: VolumeInfo {
      case_insensitive: false,
      block_size,
      total_byte,
      avail_byte,
    },
  }
}

#[test]
fn compact_keeps_last_stacked_record() {
  let mut entry_li = vec![
    mount_ev("/v", "hfs", 512, 100, 10),
    mount_ev("/w", "apfs", block_byte(), 200, 20),
    mount_ev("/v", "apfs", block_byte(), 300, 30),
  ];
  compact_mount_li(&mut entry_li);
  assert_eq!(entry_li.len(), 2);
  assert_eq!(entry_li[0].mount_point.as_bytes(), b"/v");
  assert_eq!(entry_li[0].fs_type, "apfs");
  assert_eq!(entry_li[0].vol_info.total_byte, 300);
  assert_eq!(entry_li[1].mount_point.as_bytes(), b"/w");
}

#[test]
fn compact_keeps_last_stacked_record_in_long_snapshot() {
  // 48 records exceed the insertion-sort partition of an unstable sort, so a
  // reordered duplicate would surface as a wrong top-most record here.
  let mut entry_li = Vec::new();
  for idx in 0..24u64 {
    entry_li.push(mount_ev(
      format!("/vol{idx:02}").as_str(),
      "hfs",
      512,
      idx,
      0,
    ));
  }
  for idx in 0..24u64 {
    entry_li.push(mount_ev(
      format!("/vol{idx:02}").as_str(),
      "apfs",
      block_byte(),
      1000 + idx,
      0,
    ));
  }
  compact_mount_li(&mut entry_li);
  assert_eq!(entry_li.len(), 24);
  for (idx, entry) in entry_li.iter().enumerate() {
    let idx = idx as u64;
    assert_eq!(
      entry.mount_point.as_bytes(),
      format!("/vol{idx:02}").as_bytes()
    );
    assert_eq!(entry.fs_type, "apfs");
    assert_eq!(entry.vol_info.block_size, block_byte());
    assert_eq!(entry.vol_info.total_byte, 1000 + idx);
  }
}

#[test]
fn compact_preserves_non_utf8_mount_point() {
  let mut entry_li = vec![
    mount_ev(b"/stack\xff".to_vec(), "hfs", 512, 100, 10),
    mount_ev(
      OsStr::from_bytes(b"/other\xfe"),
      "apfs",
      block_byte(),
      200,
      20,
    ),
    mount_ev(b"/stack\xff".to_vec(), "apfs", block_byte(), 300, 30),
  ];
  compact_mount_li(&mut entry_li);
  assert_eq!(entry_li.len(), 2);
  assert_eq!(entry_li[0].mount_point.as_bytes(), b"/other\xfe");
  assert_eq!(entry_li[1].mount_point.as_bytes(), b"/stack\xff");
  assert_eq!(entry_li[1].fs_type, "apfs");
  assert_eq!(entry_li[1].vol_info.total_byte, 300);
}

#[test]
fn mount_state_reuses_released_id() {
  let mut state = MountState::new();
  let first = state.alloc_id();
  let second = state.alloc_id();
  assert_ne!(first, second);
  assert!(state.remove(first).is_some());
  assert!(state.remove(first).is_none());
  let third = state.alloc_id();
  // The released index is reused under a new generation, so the old id can
  // never resolve to the new watch.
  assert_eq!(third as u32, first as u32);
  assert_ne!(third, first);
  assert!(!state.is_empty());
  assert!(state.remove(second).is_some());
  assert!(state.remove(third).is_some());
  assert!(state.is_empty());
}
