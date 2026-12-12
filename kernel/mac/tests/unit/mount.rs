//! Mount-snapshot compaction and watch-id reuse assertions.
//!
//! The compaction pass and the id allocator are private to the crate, so the
//! tests compile only through the `#[path]` include of `src/mount.rs` and
//! keep their private access.
#![expect(
  clippy::disallowed_types,
  reason = "the test counts wakes from a shared waker"
)]

use std::{
  pin::pin,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Context, Wake},
};

use hio_buf::page_byte;
use hio_trait::{DriverCfg, VolumeInfo, sort_mount_li};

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
  sort_mount_li(&mut entry_li);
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
  sort_mount_li(&mut entry_li);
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
  sort_mount_li(&mut entry_li);
  assert_eq!(entry_li.len(), 2);
  assert_eq!(entry_li[0].mount_point.as_bytes(), b"/other\xfe");
  assert_eq!(entry_li[1].mount_point.as_bytes(), b"/stack\xff");
  assert_eq!(entry_li[1].fs_type, "apfs");
  assert_eq!(entry_li[1].vol_info.total_byte, 300);
}

/// Two waits of one task install indistinguishable wakers, so cancelling the
/// first one must leave the second install in place.
#[test]
fn cancelled_wait_keeps_the_other_install_of_one_task() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let waker = Waker::noop().clone();
  {
    let mut inner = driver.inner().borrow_mut();
    let slot = inner.mount.slot_mut(watch.slot).expect("live slot");
    slot.waker_gen = 2;
    slot.waker = Some(waker);
  }
  // The first wait was cancelled; its install count is older than the live one.
  drop(MountWaitGuard {
    driver: &driver,
    slot: watch.slot,
    waker_gen: 1,
  });
  assert!(
    driver
      .inner()
      .borrow_mut()
      .mount
      .slot_mut(watch.slot)
      .expect("live slot")
      .waker
      .is_some(),
    "a cancelled wait must not clear a concurrent wait's waker"
  );
  // Cancelling the live wait removes exactly its own install.
  drop(MountWaitGuard {
    driver: &driver,
    slot: watch.slot,
    waker_gen: 2,
  });
  assert!(
    driver
      .inner()
      .borrow_mut()
      .mount
      .slot_mut(watch.slot)
      .expect("live slot")
      .waker
      .is_none()
  );
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

#[test]
fn mount_state_reuses_released_slot() {
  let mut state = MountState::new();
  let first = state.alloc_slot();
  let second = state.alloc_slot();
  assert_ne!(first, second);
  assert!(state.remove(first).is_some());
  assert!(state.remove(first).is_none());
  let third = state.alloc_slot();
  // The released index is reused under a new generation, so the old handle can
  // never resolve to the new watch.
  assert_eq!(third.idx, first.idx);
  assert_ne!(third, first);
  assert!(!state.is_empty());
  assert!(state.remove(second).is_some());
  assert!(state.remove(third).is_some());
  assert!(state.is_empty());
}

/// Wakes a parked task and counts the calls.
struct CountWake(Arc<AtomicUsize>);

impl Wake for CountWake {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// A re-poll that switches wakers must replace the parked one, so the next
/// mount event wakes the current waker and not the stale one.
#[test]
fn re_poll_with_another_waker_replaces_the_parked_waker() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let stale_cnt = Arc::new(AtomicUsize::new(0));
  let live_cnt = Arc::new(AtomicUsize::new(0));
  let stale_waker = Waker::from(Arc::new(CountWake(Arc::clone(&stale_cnt))));
  let live_waker = Waker::from(Arc::new(CountWake(Arc::clone(&live_cnt))));
  let mut stale_cx = Context::from_waker(&stale_waker);
  let mut live_cx = Context::from_waker(&live_waker);
  {
    let mut fut = pin!(wait_change(&driver, &watch));
    assert!(fut.as_mut().poll(&mut stale_cx).is_pending());
    assert!(fut.as_mut().poll(&mut live_cx).is_pending());
    let ev = kevent64_s {
      ident: 0,
      filter: EVFILT_FS,
      flags: 0,
      fflags: VQ_MOUNT,
      data: 0,
      udata: 0,
      ext: [0, 0],
    };
    let mut waker_li = Vec::new();
    driver
      .inner()
      .borrow_mut()
      .mount
      .on_event(&ev, &mut waker_li);
    for waker in waker_li {
      waker.wake();
    }
    assert_eq!(stale_cnt.load(Ordering::Relaxed), 0);
    assert_eq!(live_cnt.load(Ordering::Relaxed), 1);
    assert!(fut.as_mut().poll(&mut stale_cx).is_ready());
  }
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}
