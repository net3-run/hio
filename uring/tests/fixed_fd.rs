#![cfg(all(target_os = "linux", feature = "fs"))]
#![cfg(not(miri))]

//! Fixed-descriptor registration of opened files.
//!
//! The file layer takes a slot in the loop's fixed table when one is free, so
//! its transfers address an index instead of a descriptor. The cases below walk
//! the lifecycle: a full table falls back to the raw descriptor, and a close
//! returns its index to the table so the next open can reuse it.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
use std::{
  env, fs,
  future::Future,
  path::{Path, PathBuf},
  pin::pin,
  process,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use hio_trait::{DriverCfg, ErrorKind, FsDriver, IoDriver, OpenOpt, PathOwned};
use hio_uring::UringDriver;

/// Wall-clock bound of one asynchronous operation.
const OP_TIMEOUT: Duration = Duration::from_secs(5);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(5);

/// Creates one completion-loop driver, or `None` when the host cannot run it.
fn new_driver(cap: u32) -> Option<Rc<UringDriver>> {
  match UringDriver::new(&DriverCfg::new().with_fixed_fd_cap(cap)) {
    Ok((driver, _wake)) => Some(driver),
    Err(err)
      if matches!(
        err.kind(),
        ErrorKind::Unsupported | ErrorKind::PermissionDenied
      ) || matches!(
        err.raw_os_error(),
        Some(libc::ENOSYS | libc::EPERM | libc::EACCES | libc::ENOMEM)
      ) =>
    {
      eprintln!("skipping io_uring: {err}");
      None
    }
    Err(err) => panic!("io_uring driver creation failed: {err}"),
  }
}

/// Drives `fut` to completion on `driver`, waiting between polls.
fn block_on<F: Future>(driver: &UringDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => {
        assert!(Instant::now() < deadline, "operation did not complete");
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
      }
    }
  }
}

/// Unique temporary path that the test removes afterwards.
fn temp_path(tag: &str) -> PathBuf {
  let nanos = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .expect("clock")
    .as_nanos();
  env::temp_dir().join(format!(
    "hio_uring_fixedfd_{}_{tag}_{nanos}.bin",
    process::id()
  ))
}

/// Opens one file with read and write access, creating it when missing.
fn open_rw(driver: &UringDriver, path: &Path) -> hio_uring::UringFile {
  let owned = PathOwned::from(path);
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  block_on(driver, driver.file_open(owned.as_view(), opt)).expect("open")
}

/// Writes and reads back one payload through the file handle.
fn round_trip(driver: &UringDriver, file: &hio_uring::UringFile, payload: &[u8]) {
  let (res, _buf) = block_on(driver, driver.file_write_at(file, payload.to_vec(), 0));
  assert_eq!(res.expect("write"), payload.len());
  let (res, buf) = block_on(
    driver,
    driver.file_read_at(file, vec![0u8; payload.len()], 0),
  );
  let read = res.expect("read");
  assert_eq!(&buf[..read], payload);
}

#[test]
fn a_full_table_falls_back_and_a_close_reuses_the_slot() {
  let Some(driver) = new_driver(1) else {
    return;
  };
  let first = temp_path("a");
  let second = temp_path("b");
  let third = temp_path("c");

  let file_a = open_rw(&driver, &first);
  // A kernel without fixed-file registration keeps the raw-descriptor path,
  // which the rest of the case still exercises; its table stays empty.
  let active_cnt = u32::from(driver.fixed_fd_active());
  if active_cnt == 0 {
    eprintln!("fixed-file registration unavailable; checking the fallback");
  }
  assert_eq!(
    driver.fixed_fd_live_cnt(),
    active_cnt,
    "the first file takes a slot exactly when the table is registered"
  );

  // The table has one slot, so the second file keeps its raw descriptor while
  // every operation still succeeds.
  let file_b = open_rw(&driver, &second);
  assert_eq!(
    driver.fixed_fd_live_cnt(),
    active_cnt,
    "a full table must not hand out a second slot"
  );
  round_trip(&driver, &file_a, b"first-payload");
  round_trip(&driver, &file_b, b"second-payload");

  block_on(&driver, driver.file_close(file_a)).expect("close first");
  assert_eq!(driver.fixed_fd_live_cnt(), 0, "the close returns its slot");

  // The released index is handed to the next open instead of growing the table.
  let file_c = open_rw(&driver, &third);
  assert_eq!(
    driver.fixed_fd_live_cnt(),
    active_cnt,
    "the slot is reused exactly when the table is registered"
  );
  round_trip(&driver, &file_c, b"third-payload");

  block_on(&driver, driver.file_close(file_b)).expect("close second");
  block_on(&driver, driver.file_close(file_c)).expect("close third");
  assert_eq!(driver.fixed_fd_live_cnt(), 0);

  let _ = fs::remove_file(first);
  let _ = fs::remove_file(second);
  let _ = fs::remove_file(third);
}
