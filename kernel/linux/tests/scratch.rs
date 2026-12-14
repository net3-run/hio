#![cfg(all(target_os = "linux", feature = "fs"))]
#![cfg(not(miri))]

//! Scratch-pool integration tests for short-path opens and small
//! scatter/gather transfers.
//!
//! Every test drives one private driver, so the pool counters it reads belong
//! to that driver alone. A buffer leaves the pool for the whole request and
//! returns only when its owner token is released, which is what the counters
//! observe across completion, cancellation and idle reclamation.

use std::{
  env, fs,
  future::Future,
  ops::Deref,
  path::{Path, PathBuf},
  pin::pin,
  process,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use hio_linux::{LinuxDriver, LinuxPlatform};
use hio_trait::{DriverCfg, FsDriver, FsExtDriver, IoDriver, OpenOpt, PathView, Platform};

/// The `io_uring` loop of a test driver.
fn uring<D: Deref<Target = hio_linux::LinuxDriver>>(driver: &D) -> &hio_uring::UringDriver {
  driver.as_uring().expect("the io_uring backend")
}

/// Wall-clock bound of one asynchronous operation in a test.
const OP_TIMEOUT: Duration = Duration::from_secs(5);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(20);

/// Shortest path byte length that no longer fits the pooled buffer.
const LONG_PATH_LEN: usize = 256;

/// Components used to build a path longer than the pooled buffer.
const LONG_DIR: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

/// Borrows `path` as the contract view.
fn vp<T: AsRef<Path> + ?Sized>(path: &T) -> PathView<'_> {
  PathView::from(path.as_ref())
}

/// Creates one driver with the default geometry and every open on the ring.
///
/// These tests observe the path buffer a submitted open holds, so they keep the
/// inline open, which completes before a buffer could be observed, out of the
/// way.
fn new_driver() -> Rc<LinuxDriver> {
  LinuxPlatform::new_driver(&DriverCfg::new().with_inline_open(false))
    .expect("driver creation failed")
    .0
}

/// Drives `fut` to completion on `driver`, waiting between polls.
fn block_on<F: Future>(driver: &LinuxDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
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

/// Waits until every slot is released after canceled or orphaned operations.
fn pump_until_idle(driver: &LinuxDriver) {
  let deadline = Instant::now() + OP_TIMEOUT;
  while driver.live_slot_cnt() > 0 {
    driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
    assert!(
      Instant::now() < deadline,
      "orphaned operation never completed"
    );
  }
}

/// Directory removed when the test that created it ends.
struct TempDir {
  /// Root of the tree this guard owns.
  path: PathBuf,
}

impl TempDir {
  /// Creates one empty tree named after the test that owns it.
  fn new(tag: &str) -> Self {
    let path = base_dir().join(format!("hio_scratch_{tag}_{}", process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("temporary directory creation failed");
    Self { path }
  }

  /// Root of the tree.
  fn path(&self) -> &Path {
    &self.path
  }
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.path);
  }
}

/// Candidate root directories for the per-test temporary trees.
fn base_dir() -> PathBuf {
  let mut cand_li = Vec::new();
  if let Some(dir) = env::var_os("CARGO_TARGET_DIR") {
    cand_li.push(PathBuf::from(dir));
  }
  if let Ok(cwd) = env::current_dir() {
    cand_li.push(cwd.join("target"));
  }
  cand_li.push(PathBuf::from("/var/tmp"));
  cand_li.push(PathBuf::from("/tmp"));
  for dir in cand_li {
    if fs::create_dir_all(&dir).is_ok() {
      return dir;
    }
  }
  env::temp_dir()
}

/// Options that open a file for reading and writing, creating it when missing.
fn open_opt() -> OpenOpt {
  OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true)
}

/// Builds one path whose byte length exceeds the pooled buffer size.
fn long_path(dir: &Path) -> PathBuf {
  let mut cur = dir.to_path_buf();
  for _ in 0..4 {
    cur.push(LONG_DIR);
  }
  fs::create_dir_all(&cur).expect("long directory creation failed");
  let path = cur.join("long.bin");
  assert!(
    path.as_os_str().as_encoded_bytes().len() >= LONG_PATH_LEN,
    "test path is not long enough"
  );
  path
}

#[test]
fn short_path_open_reuses_the_pool_and_long_path_falls_back() {
  let dir = TempDir::new("path");
  let driver = new_driver();
  let short = dir.path().join("short.bin");
  assert!(short.as_os_str().as_encoded_bytes().len() < LONG_PATH_LEN);
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 0);

  let file =
    block_on(&driver, driver.file_open(vp(&short), open_opt())).expect("short open failed");
  block_on(&driver, driver.file_close(file)).expect("close failed");
  // The completed open handed its pooled buffer back.
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 1);

  let long = long_path(dir.path());
  let file = block_on(&driver, driver.file_open(vp(&long), open_opt())).expect("long open failed");
  block_on(&driver, driver.file_close(file)).expect("close failed");
  // A path too long for the pool keeps the owned encoding instead of taking
  // another pooled buffer.
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 1);
}

#[test]
fn orphaned_open_returns_its_path_buffer() {
  let dir = TempDir::new("orphan");
  let driver = new_driver();
  let path = dir.path().join("orphan.bin");

  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  // The future is boxed so dropping it really drops the in-flight request.
  let mut fut = Box::pin(driver.file_open(vp(&path), open_opt()));
  assert!(
    fut.as_mut().poll(&mut cx).is_pending(),
    "open completed before it could be orphaned"
  );
  // The buffer is owned by the in-flight request, not by the pool.
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 0);
  drop(fut);

  pump_until_idle(&driver);
  // The orphan completion released the token back to the pool.
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 1);
}

#[test]
fn reclaim_trims_idle_path_buffers_to_the_keep_limit() {
  let dir = TempDir::new("trim");
  let driver = new_driver();
  let path = dir.path().join("trim.bin");

  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  let mut fut_li = Vec::new();
  // Nine concurrent opens take nine distinct buffers, one above the retention
  // limit, so the pool reports dirty until reclamation trims it.
  for _ in 0..9 {
    let mut fut = Box::pin(driver.file_open(vp(&path), open_opt()));
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    fut_li.push(fut);
  }
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 0);
  drop(fut_li);

  pump_until_idle(&driver);
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 9);
  assert!(
    driver.has_dirty_reclaim(),
    "idle buffers above the keep limit must report dirty"
  );

  driver.reclaim_idle();
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 8);
  // The slab smooths its live water mark over several samples, so the idle
  // page it kept from the burst may need more than one pass to drain.
  for _ in 0..8 {
    if !driver.has_dirty_reclaim() {
      break;
    }
    driver.reclaim_idle();
  }
  assert_eq!(uring(&driver).path_scratch_idle_cnt(), 8);
  assert!(
    !driver.has_dirty_reclaim(),
    "reclaim must leave every pool within its keep limit"
  );
}

#[test]
fn small_vectors_use_the_pool_and_large_vectors_fall_back() {
  let dir = TempDir::new("iov");
  let driver = new_driver();
  let path = dir.path().join("iov.bin");
  let file = block_on(&driver, driver.file_open(vp(&path), open_opt())).expect("open failed");

  let seg_li = [b"aaaa".to_vec(), b"bb".to_vec(), b"ccc".to_vec()];
  let (res, seg_li) = block_on(&driver, driver.file_writev_at(&file, seg_li, 0));
  assert_eq!(res.expect("writev failed"), 9);
  assert_eq!(seg_li.len(), 3);
  // The synchronous fast path may finish without borrowing the scratch table.
  let small_idle = uring(&driver).iov_scratch_idle_cnt();
  assert!(small_idle <= 1);

  let dst_li = [vec![0u8; 4], vec![0u8; 2], vec![0u8; 3]];
  let (res, dst_li) = block_on(&driver, driver.file_readv_at(&file, dst_li, 0));
  assert_eq!(res.expect("readv failed"), 9);
  assert_eq!(dst_li[0], b"aaaa");
  assert_eq!(dst_li[1], b"bb");
  assert_eq!(dst_li[2], b"ccc");
  assert_eq!(uring(&driver).iov_mut_scratch_idle_cnt(), 1);

  // Nine segments exceed the pooled table, so the owned heap table is used and
  // the scratch pool never grows past its small-vector water mark.
  let big_li = [
    vec![1u8],
    vec![2u8],
    vec![3u8],
    vec![4u8],
    vec![5u8],
    vec![6u8],
    vec![7u8],
    vec![8u8],
    vec![9u8],
  ];
  let (res, _big_li) = block_on(&driver, driver.file_writev_at(&file, big_li, 0));
  assert_eq!(res.expect("large writev failed"), 9);
  assert_eq!(uring(&driver).iov_scratch_idle_cnt(), small_idle);
}

#[test]
fn orphaned_vector_transfer_returns_its_table() {
  let dir = TempDir::new("iov_orphan");
  let driver = new_driver();
  let path = dir.path().join("iov_orphan.bin");
  let file = block_on(&driver, driver.file_open(vp(&path), open_opt())).expect("open failed");

  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  let buf_li = [vec![0u8; 8], vec![0u8; 8], vec![0u8; 8], vec![0u8; 8]];
  let mut fut = Box::pin(driver.file_readv_at(&file, buf_li, 0));
  assert!(
    fut.as_mut().poll(&mut cx).is_pending(),
    "readv completed before it could be orphaned"
  );
  assert_eq!(uring(&driver).iov_mut_scratch_idle_cnt(), 0);
  drop(fut);

  pump_until_idle(&driver);
  assert_eq!(uring(&driver).iov_mut_scratch_idle_cnt(), 1);
}
