#![cfg(target_os = "linux")]
#![cfg(not(miri))]

//! Linux idle-reclaim integration test for the `has_dirty_reclaim` boundary.
//!
//! The executor only keeps its 1 Hz reclaim timer armed while this predicate
//! reports dirty state, so a wrongly dirty answer costs an idle wake-up and a
//! wrongly clean one leaks an empty slab page until the loop grows again.

use std::{
  ops::Deref,
  rc::Rc,
  time::{Duration, Instant},
};

use hio_linux::{LinuxDriver, LinuxPlatform};
use hio_slab::SlotKey;
use hio_trait::{DriverCfg, IoDriver, Platform};

/// The `io_uring` loop of a test driver.
fn uring<D: Deref<Target = hio_linux::LinuxDriver>>(driver: &D) -> &hio_uring::UringDriver {
  driver.as_uring().expect("the io_uring backend")
}

/// Wall-clock bound of one asynchronous operation in a test.
const OP_TIMEOUT: Duration = Duration::from_secs(5);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(20);

/// Creates one driver with the default geometry.
fn new_driver() -> Rc<LinuxDriver> {
  LinuxPlatform::new_driver(&DriverCfg::new())
    .expect("driver creation failed")
    .0
}

/// Waits until `key` reports its completion.
fn take_until(driver: &LinuxDriver, key: SlotKey) {
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    if uring(&driver).take_slot_res(key).is_some() {
      return;
    }
    assert!(Instant::now() < deadline, "operation did not complete");
    driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
  }
}

#[test]
fn clean_driver_reports_no_dirty_reclaim() {
  let driver = new_driver();
  assert!(
    !driver.has_dirty_reclaim(),
    "a fresh driver holds no reclaimable state"
  );
  assert_eq!(driver.live_slot_cnt(), 0);
  assert_eq!(uring(&driver).live_page_cnt(), 0);
}

#[test]
fn dirty_reclaim_follows_slab_page_lifecycle() {
  let driver = new_driver();
  let key = uring(&driver).submit_nop().expect("submit failed");
  // One in-flight slot on a single page is active work, not idle garbage, so
  // no periodic reclaim is due while the page still owns a live slot.
  assert_eq!(driver.live_slot_cnt(), 1);
  assert_eq!(uring(&driver).live_page_cnt(), 1);
  assert!(
    !driver.has_dirty_reclaim(),
    "a single page with a live slot is not dirty"
  );

  take_until(&driver, key);
  // The page is now fully free but still open, which is exactly the idle
  // garbage a periodic reclaim has to release.
  assert_eq!(driver.live_slot_cnt(), 0);
  assert_eq!(uring(&driver).live_page_cnt(), 1);
  assert!(
    driver.has_dirty_reclaim(),
    "an empty live page must report dirty"
  );

  driver.reclaim_idle();
  assert_eq!(uring(&driver).live_page_cnt(), 0);
  assert!(
    !driver.has_dirty_reclaim(),
    "reclaim must drain the idle page"
  );
}
