#![cfg(all(target_os = "windows", feature = "watch"))]

//! Integration tests for [`MountWatchDriver`] on Windows.
//!
//! The suite pins the live mount table snapshot and the reference-counted
//! volume-interface registration: no test spawns a watcher thread, because the
//! configuration-manager callback only posts a completion record into the same
//! loop that a production future would drive. The diff of two snapshots is
//! pinned directly as well, because it decides what `mount_watch_next` reports.

use std::{
  future::Future,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use hio_trait::{
  DriverCfg, IoDriver, MountEvent, MountEventKind, MountWatchDriver, PathOwned, VolumeInfo,
  diff_mount_li,
};
use hio_win::WinDriver;

/// Wall-clock bound of one asynchronous test step.
const TEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Creates one driver whose completion port only this test harvests.
fn new_driver() -> Rc<WinDriver> {
  WinDriver::new(&DriverCfg::new())
    .expect("create the Windows driver")
    .0
}

/// Drives `future` on this core until it is ready.
fn block_on<F: Future>(driver: &WinDriver, future: F) -> F::Output {
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  let mut future = pin!(future);
  let deadline = Instant::now() + TEST_TIMEOUT;
  loop {
    if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
      return out;
    }
    let remain = deadline.saturating_duration_since(Instant::now());
    assert!(!remain.is_zero(), "an operation exceeded the test deadline");
    driver.submit_wait(Some(remain)).expect("drive the loop");
  }
}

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

/// Collects the kinds reported for `mount_point`.
fn kind_of(event_li: &[MountEvent], mount_point: &str) -> Option<MountEventKind> {
  event_li
    .iter()
    .find(|event| event.mount_point.as_bytes() == mount_point.as_bytes())
    .map(|event| event.kind)
}

#[test]
fn mount_list_reports_a_mounted_drive() {
  let driver = new_driver();
  let event_li = block_on(&driver, driver.mount_list()).expect("snapshot the mount table");
  assert!(
    !event_li.is_empty(),
    "a Windows host always exposes at least one mounted drive"
  );
  for event in &event_li {
    assert_eq!(
      event.kind,
      MountEventKind::Mounted,
      "a snapshot entry is a mount: {event:?}"
    );
    assert!(
      !event.mount_point.is_empty(),
      "a mount point is never empty: {event:?}"
    );
    assert_eq!(
      event.mount_point.as_bytes().last(),
      Some(&b'\\'),
      "a drive root ends with a separator: {event:?}"
    );
    assert!(
      event.vol_info.block_size > 0,
      "a volume reports its transfer block size: {event:?}"
    );
  }
  let mut point_li: Vec<&[u8]> = event_li
    .iter()
    .map(|event| event.mount_point.as_bytes())
    .collect();
  point_li.sort_unstable();
  point_li.dedup();
  assert_eq!(
    point_li.len(),
    event_li.len(),
    "every drive appears exactly once"
  );
}

#[test]
fn mount_watch_refcount_open_close_and_drop() {
  let driver = new_driver();
  assert_eq!(driver.mount_watch_cnt(), 0, "a fresh loop owns no watch");
  assert!(
    !driver.mount_notify_active(),
    "a fresh loop registers no volume notification"
  );

  let watch_a = driver
    .mount_watch_open()
    .expect("open the first mount watch");
  assert!(
    driver.mount_notify_active(),
    "the first watch registers the volume notification"
  );
  assert_eq!(driver.mount_watch_cnt(), 1);

  let watch_b = driver
    .mount_watch_open()
    .expect("open the second mount watch");
  assert_eq!(
    driver.mount_watch_cnt(),
    2,
    "a second watch shares the one registration"
  );

  driver
    .mount_watch_close(watch_a)
    .expect("close the first mount watch");
  assert_eq!(driver.mount_watch_cnt(), 1);
  assert!(
    driver.mount_notify_active(),
    "the registration lives while a watch remains"
  );

  // Dropping a watch must release its reference exactly like an explicit close.
  drop(watch_b);
  assert_eq!(driver.mount_watch_cnt(), 0);
  assert!(
    !driver.mount_notify_active(),
    "the last reference unregisters the volume notification"
  );

  // A fresh watch proves the 0 -> 1 transition registers again.
  let watch_c = driver
    .mount_watch_open()
    .expect("reopen after the registration closed");
  assert!(driver.mount_notify_active());
  assert_eq!(driver.mount_watch_cnt(), 1);
  driver
    .mount_watch_close(watch_c)
    .expect("close the reopened watch");
  assert_eq!(driver.mount_watch_cnt(), 0);
  assert!(!driver.mount_notify_active());
}

#[test]
fn mount_watch_close_is_idempotent_and_snapshot_survives() {
  let driver = new_driver();
  let watch = driver.mount_watch_open().expect("open the mount watch");
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch once");
  assert!(!driver.mount_notify_active());

  // Closing the last watch must leave the driver fully usable for a scan.
  let event_li = block_on(&driver, driver.mount_list()).expect("snapshot after closing the watch");
  assert!(
    !event_li.is_empty(),
    "the mount table stays readable after the watch closes"
  );

  // A watch dropped without an explicit close also releases the registration.
  let watch = driver.mount_watch_open().expect("reopen the mount watch");
  assert!(driver.mount_notify_active());
  drop(watch);
  assert_eq!(driver.mount_watch_cnt(), 0);
  assert!(!driver.mount_notify_active());
}

#[test]
fn mount_watch_close_releases_parked_wait() {
  let driver = new_driver();
  let watch = driver.mount_watch_open().expect("open the mount watch");

  // The first read consumes the initial dirty slot and returns the full
  // snapshot, so the very next read has nothing to diff and parks.
  let mut out = Vec::new();
  let added = block_on(&driver, driver.mount_watch_next(&watch, &mut out))
    .expect("the initial snapshot read");
  assert_eq!(added, out.len(), "the first read reports the snapshot");

  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  let mut parked_out = Vec::new();
  {
    let mut future = pin!(driver.mount_watch_next(&watch, &mut parked_out));
    assert!(
      future.as_mut().poll(&mut cx).is_pending(),
      "an unchanged mount table parks the watch"
    );
    // Dropping the parked read cancels the wait and clears its waker.
  }

  // Closing the parked watch must release both the slot and the registration.
  driver
    .mount_watch_close(watch)
    .expect("close the parked mount watch");
  assert_eq!(
    driver.mount_watch_cnt(),
    0,
    "closing a parked watch releases its slot"
  );
  assert!(
    !driver.mount_notify_active(),
    "closing the last parked watch unregisters the volume notification"
  );
}

#[test]
fn diff_reports_mount_unmount_and_remount() {
  let prev_li = vec![
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
    mount_event(MountEventKind::Mounted, "D:\\", "FAT32"),
  ];
  let cur_li = vec![
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
    mount_event(MountEventKind::Mounted, "E:\\", "exFAT"),
  ];
  let mut out_li = Vec::new();
  diff_mount_li(&prev_li, &cur_li, &mut out_li);
  assert_eq!(
    out_li.len(),
    2,
    "only the changed drives are reported: {out_li:?}"
  );
  assert_eq!(
    kind_of(&out_li, "D:\\"),
    Some(MountEventKind::Unmounted),
    "a vanished drive is unmounted"
  );
  assert_eq!(
    kind_of(&out_li, "E:\\"),
    Some(MountEventKind::Mounted),
    "a new drive is mounted"
  );

  let remount_li = vec![
    mount_event(MountEventKind::Mounted, "C:\\", "ReFS"),
    mount_event(MountEventKind::Mounted, "E:\\", "exFAT"),
  ];
  let mut out_li = Vec::new();
  diff_mount_li(&cur_li, &remount_li, &mut out_li);
  assert_eq!(
    out_li.len(),
    1,
    "an unchanged drive reports nothing: {out_li:?}"
  );
  assert_eq!(
    kind_of(&out_li, "C:\\"),
    Some(MountEventKind::Remounted),
    "a filesystem change of a surviving drive is a remount"
  );

  // Free and total capacity move on every write. Changing only those two
  // counters must produce no event at all, in particular no `Remounted`.
  let space_li = vec![
    MountEvent {
      vol_info: VolumeInfo {
        block_size: 4096,
        total_byte: 1 << 40,
        avail_byte: 1 << 39,
        ..VolumeInfo::default()
      },
      ..mount_event(MountEventKind::Mounted, "C:\\", "ReFS")
    },
    MountEvent {
      vol_info: VolumeInfo {
        block_size: 4096,
        total_byte: 1 << 41,
        avail_byte: 1 << 38,
        ..VolumeInfo::default()
      },
      ..mount_event(MountEventKind::Mounted, "E:\\", "exFAT")
    },
  ];
  let mut out_li = Vec::new();
  diff_mount_li(&remount_li, &space_li, &mut out_li);
  assert!(
    out_li.is_empty(),
    "capacity movement alone is not a remount: {out_li:?}"
  );
}
