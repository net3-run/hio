//! In-crate assertions of the Windows mount watch.
//!
//! The snapshot normalizer, the loop-side watch table and the
//! configuration-manager filter are private, so these tests run from inside the
//! crate; the public `MountWatchDriver` path is covered by `tests/mount.rs`.

use core::mem::size_of;

use hio_trait::{MountEvent, assert_align, assert_size};

use super::*;

/// Builds one snapshot entry with the attributes the diff compares.
fn mount_event(kind: MountEventKind, mount_point: &str, fs_type: &str) -> MountEvent {
  MountEvent {
    kind,
    mount_point: PathOwned::from(mount_point),
    fs_type: String::from(fs_type),
    vol_info: VolumeInfo {
      block_size: 4096,
      ..VolumeInfo::default()
    },
  }
}

#[test]
fn normalize_drops_repeated_drive() {
  let mut event_li = vec![
    mount_event(MountEventKind::Mounted, "D:\\", "FAT32"),
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
  ];
  normalize_mount_li(&mut event_li);
  assert_eq!(
    event_li.len(),
    2,
    "a drive reported twice collapses into one entry: {event_li:?}"
  );
  assert!(
    event_li.is_sorted_by(|a, b| a.mount_point.as_bytes() < b.mount_point.as_bytes()),
    "the snapshot stays strictly increasing: {event_li:?}"
  );
  let mut out_li = Vec::new();
  diff_mount_li(&event_li, &event_li, &mut out_li);
  assert!(
    out_li.is_empty(),
    "identical snapshots report nothing: {out_li:?}"
  );
}

#[test]
fn generation_gap_reports_overflow() {
  let mut state = MountState::new();
  let id = state.alloc_id();
  state.on_notify(&mut Vec::new());
  assert_eq!(
    state.take_notify(id),
    Some(false),
    "one pending notification is a plain wake"
  );
  state.on_notify(&mut Vec::new());
  state.on_notify(&mut Vec::new());
  assert_eq!(
    state.take_notify(id),
    Some(true),
    "two notifications behind one poll are an overflow"
  );
  assert_eq!(
    state.take_notify(id),
    None,
    "a drained watch reports nothing until the next notification"
  );
}

#[test]
fn cm_notify_filter_matches_the_windows_abi() {
  assert_size!(CmNotifyFilter, CM_NOTIFY_FILTER_BYTE);
  #[cfg(target_pointer_width = "64")]
  assert_align!(CmNotifyFilter, 8);
  #[cfg(target_pointer_width = "32")]
  assert_align!(CmNotifyFilter, 4);
  let filter = CmNotifyFilter::volume_interface();
  assert_eq!(
    usize::try_from(filter.cb_size).expect("the filter size fits a u32"),
    size_of::<CmNotifyFilter>()
  );
  assert_eq!(filter.filter_type, CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE);
}

#[test]
fn mount_notify_context_is_send_sync() {
  fn assert_send_sync<T: Send + Sync>() {}
  assert_send_sync::<MountNotifyCtx>();
}
