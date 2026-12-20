//! Contract coverage of the driver-bound open, the positional handle and the
//! free file-system operations.
//!
//! The mock half runs under Miri's Tree Borrows checker: it drives every future
//! with a tiny single-core loop and touches no real descriptor. The operating
//! system half opens real files under a temporary tree and is skipped when Miri
//! is the runner.

use std::{
  array,
  ffi::OsString,
  io::{self, ErrorKind},
  mem::MaybeUninit,
  ops::Deref,
  path::Path,
  ptr::NonNull,
  rc::Rc,
  slice::from_raw_parts_mut,
  time::Duration,
};

use hio_exec::CoreContext;
use hio_fs::{
  File, FsError, OpenOpt, Result as FsResult, create_dir, create_dir_all, list_file_li, metadata,
  read, read_dir, remove_dir, remove_file, rename, sync_dir, write,
};
use hio_mock::{MockDriver, MockFile, MockWake};
use hio_trait::{
  Advise, AsDriverFile, BufResult, Cap, DirEntry, DriverCfg, FileStat, FsDriver, FsExtDriver,
  IntoPathView, IoBuf, IoBufMut, IoDriver, IoError, IoResult, OpenOpt as DriverOpenOpt, PathView,
  SetLen, SyncMode,
};

#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
#[path = "support/os.rs"]
mod os_driver;
mod support;

use support::block_on_mock;

/// Payload length of the custom buffer used by the positional tests.
const TINY_LEN: usize = 40;

/// Offset the custom buffer is written at.
const TINY_OFF: u64 = 5;

/// Length the truncation check extends the file to.
const EXTEND_LEN: u64 = 100;

/// Bytes reserved by the preallocation check.
const ALLOC_LEN: u64 = 8192;

/// Directory the mock tests hang their trees under.
const MOCK_ROOT: &str = "/w";

/// Bytes covered by the byte-range locks used by the drop checks.
const LOCK_LEN: u64 = 4096;

/// Iterations of the tight open-and-drop loop.
const DROP_LOOP_CNT: usize = 500;

/// Creates one calm mock driver with its wake handle and its root directory.
fn new_driver() -> (Rc<MockDriver>, MockWake) {
  let (driver, wake) = MockDriver::new(&DriverCfg::new()).expect("create the mock driver");
  block_on_mock(&driver, create_dir_all(&*driver, MOCK_ROOT)).expect("create the mock root");
  (driver, wake)
}

/// Mock driver whose metadata reports a fixed size, to exercise the capacity
/// guard without allocating it. Every other call forwards to the mock.
struct StatDriver {
  /// Underlying mock backend.
  inner: Rc<MockDriver>,
  /// Size every `file_stat` reports.
  size: u64,
}

impl Deref for StatDriver {
  type Target = MockDriver;

  fn deref(&self) -> &MockDriver {
    &self.inner
  }
}

impl IoDriver for StatDriver {
  type Wake = MockWake;

  fn cap(&self) -> Cap {
    self.inner.cap()
  }

  fn flush_submit(&self) -> IoResult<usize> {
    self.inner.flush_submit()
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    self.inner.submit_wait(timeout)
  }

  fn local_wake(&self) -> Self::Wake {
    self.inner.local_wake()
  }
}

impl FsDriver for StatDriver {
  type File = MockFile;

  async fn file_open(&self, path: PathView<'_>, opt: DriverOpenOpt) -> IoResult<MockFile> {
    self.inner.file_open(path, opt).await
  }

  async fn file_read_at<B: IoBufMut>(
    &self,
    file: &MockFile,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    self.inner.file_read_at(file, buf, off).await
  }

  async fn file_write_at<B: IoBuf>(
    &self,
    file: &MockFile,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    self.inner.file_write_at(file, buf, off).await
  }

  async fn file_sync(&self, file: &MockFile, mode: SyncMode) -> IoResult<()> {
    self.inner.file_sync(file, mode).await
  }

  async fn file_set_len(&self, file: &MockFile, len: u64) -> IoResult<()> {
    self.inner.file_set_len(file, len).await
  }

  async fn file_alloc(&self, file: &MockFile, off: u64, len: u64) -> IoResult<()> {
    self.inner.file_alloc(file, off, len).await
  }

  async fn file_advise(&self, file: &MockFile, off: u64, len: u64, mode: Advise) -> IoResult<()> {
    self.inner.file_advise(file, off, len, mode).await
  }

  async fn file_stat(&self, file: &MockFile) -> IoResult<FileStat> {
    let mut stat = self.inner.file_stat(file).await?;
    stat.size = self.size;
    Ok(stat)
  }

  async fn file_close(&self, file: MockFile) -> IoResult<()> {
    self.inner.file_close(file).await
  }

  fn file_drop(&self, file: MockFile) {
    self.inner.file_drop(file);
  }

  async fn fs_stat(&self, path: PathView<'_>) -> IoResult<FileStat> {
    self.inner.fs_stat(path).await
  }

  async fn fs_mkdir(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_mkdir(path).await
  }

  async fn fs_mkdir_all(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_mkdir_all(path).await
  }

  async fn fs_unlink(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_unlink(path).await
  }

  async fn fs_rmdir(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_rmdir(path).await
  }

  async fn fs_rename(&self, src: PathView<'_>, dst: PathView<'_>) -> IoResult<()> {
    self.inner.fs_rename(src, dst).await
  }

  async fn fs_sync_dir(&self, path: PathView<'_>) -> IoResult<()> {
    self.inner.fs_sync_dir(path).await
  }

  async fn fs_read_dir(&self, path: PathView<'_>) -> IoResult<Vec<DirEntry>> {
    self.inner.fs_read_dir(path).await
  }
}

/// Fixed 40-byte buffer with an address that stays put while a driver owns it.
///
/// The payload lives in a boxed array, so the token carries the allocation and
/// the kernel address never moves. Both transfer sides share the token, which is
/// what [`IoBuf::from_raw`] has to accept.
struct TinyBuf {
  /// Owned payload.
  boxed: Box<[u8; TINY_LEN]>,
  /// Visible initialized prefix.
  len: usize,
}

impl TinyBuf {
  /// Buffer holding `data`.
  fn from_slice(data: &[u8; TINY_LEN]) -> Self {
    Self {
      boxed: Box::new(*data),
      len: TINY_LEN,
    }
  }

  /// Empty buffer ready to receive.
  fn empty() -> Self {
    Self {
      boxed: Box::new([0u8; TINY_LEN]),
      len: 0,
    }
  }

  /// Visible bytes.
  fn as_slice(&self) -> &[u8] {
    &self.boxed[..self.len]
  }
}

// SAFETY: the payload is owned by a boxed array, so its address is stable for
// the whole life of the value, and both split calls move the whole owner into
// the token as a raw pointer with write provenance.
unsafe impl IoBuf for TinyBuf {
  type Raw = (NonNull<[u8; TINY_LEN]>, usize);

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.as_slice()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let Self { boxed, len } = self;
    let wide = Box::into_raw(boxed);
    let head = wide.cast::<u8>().cast_const();
    let token = NonNull::new(wide).expect("a boxed allocation is never null");
    ((token, len), head, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let (token, len) = raw;
    // SAFETY: the token came from one un-restored `Box::into_raw` call on this
    // type, so it still owns that live allocation.
    let boxed = unsafe { Box::from_raw(token.as_ptr()) };
    Self { boxed, len }
  }
}

// SAFETY: the visible prefix can be any length up to the array length, and the
// caller guarantees that the bytes below it are initialized.
unsafe impl SetLen for TinyBuf {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    assert!(len <= TINY_LEN, "length exceeds the fixed buffer");
    self.len = len;
  }
}

// SAFETY: `as_uninit` exposes the whole boxed array, whose address is stable,
// and `into_raw_mut` moves the whole owner into the token.
unsafe impl IoBufMut for TinyBuf {
  /// # Safety
  /// The visible prefix must stay initialized until the next `set_len` or
  /// `into_raw_mut`.
  #[inline]
  unsafe fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let head = self.boxed.as_mut_ptr().cast::<MaybeUninit<u8>>();
    // SAFETY: the box owns `TINY_LEN` writable bytes with no other owner, and a
    // byte has no invalid bit pattern.
    unsafe { from_raw_parts_mut(head, TINY_LEN) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    TINY_LEN
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let Self { boxed, len } = self;
    let wide = Box::into_raw(boxed);
    let head = wide.cast::<u8>();
    let token = NonNull::new(wide).expect("a boxed allocation is never null");
    ((token, len), head, TINY_LEN)
  }
}

/// Options that create a missing file for reading and writing.
fn open_create<D: FsDriver>(driver: Rc<D>) -> OpenOpt<D> {
  OpenOpt::new(driver).read(true).write(true).create(true)
}

#[test]
fn open_opt_covers_every_flag() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/flags.bin");
  let opt = open_create(Rc::clone(&driver))
    .create_new(true)
    .truncate(false)
    .append(false)
    .direct(false)
    .no_cache(true)
    .mode(0o640);
  assert_eq!(
    opt.raw_opt(),
    DriverOpenOpt::new()
      .with_read(true)
      .with_write(true)
      .with_create(true)
      .with_create_new(true)
      .with_no_cache(true)
      .with_mode(0o640)
  );
  assert!(Rc::ptr_eq(opt.driver(), &driver));

  // Exclusive creation succeeds once, then reports the existing file.
  let file = block_on_mock(&driver, opt.open(path)).expect("create the file");
  assert!(file.driver().cap().direct_io);
  let again = block_on_mock(
    &driver,
    open_create(Rc::clone(&driver)).create_new(true).open(path),
  );
  assert_eq!(
    again.expect_err("the file already exists").kind(),
    ErrorKind::AlreadyExists
  );

  // A missing file is an error unless creation is requested.
  let missing = block_on_mock(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .open("/w/none.bin"),
  );
  assert_eq!(
    missing.expect_err("the file does not exist").kind(),
    ErrorKind::NotFound
  );

  // An unbuffered open is refused while the backend withholds support.
  driver.set_direct_io(false);
  assert!(!driver.cap().direct_io);
  let refused = block_on_mock(
    &driver,
    open_create(Rc::clone(&driver)).direct(true).open(path),
  );
  assert_eq!(
    refused.expect_err("the backend rejects direct I/O").kind(),
    ErrorKind::Unsupported
  );
  driver.set_direct_io(true);
  let direct = block_on_mock(
    &driver,
    open_create(Rc::clone(&driver)).direct(true).open(path),
  )
  .expect("the backend now honours direct I/O");
  assert!(direct.driver().cap().direct_io);
  block_on_mock(&driver, direct.close()).expect("release the direct handle");

  // A truncating open clears the stored bytes.
  let plain = block_on_mock(&driver, open_create(Rc::clone(&driver)).open(path))
    .expect("reopen the file for writing");
  let (res, _buf) = block_on_mock(&driver, plain.write_at(b"payload".to_vec(), 0));
  assert_eq!(res.expect("store the payload"), 7);
  let truncated = block_on_mock(
    &driver,
    open_create(Rc::clone(&driver)).truncate(true).open(path),
  )
  .expect("truncate the file");
  assert_eq!(
    block_on_mock(&driver, truncated.stat()).expect("stat").size,
    0
  );
  block_on_mock(&driver, truncated.close()).expect("close the truncated file");

  // An appending handle places every write at the end.
  let appending = block_on_mock(
    &driver,
    open_create(Rc::clone(&driver)).append(true).open(path),
  )
  .expect("open for appending");
  let (res, _buf) = block_on_mock(&driver, appending.write_at(b"tail".to_vec(), 0));
  assert_eq!(res.expect("append the payload"), 4);
  assert_eq!(
    block_on_mock(&driver, appending.stat()).expect("stat").size,
    4
  );
  block_on_mock(&driver, appending.close()).expect("close the appending file");
  block_on_mock(&driver, plain.close()).expect("close the plain file");
}

#[test]
fn file_positional_transfer_and_storage_op() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/tiny.bin");
  let file =
    block_on_mock(&driver, open_create(Rc::clone(&driver)).open(path)).expect("create the file");
  let payload: [u8; TINY_LEN] = array::from_fn(|idx| (idx as u8).wrapping_mul(7));

  let (res, _buf) = block_on_mock(
    &driver,
    file.write_all_at(TinyBuf::from_slice(&payload), TINY_OFF),
  );
  res.expect("store the custom buffer");
  let (res, buf) = block_on_mock(&driver, file.read_exact_at(TinyBuf::empty(), TINY_OFF));
  res.expect("read the custom buffer back");
  assert_eq!(buf.as_slice(), payload, "the stored bytes must come back");

  let stat = block_on_mock(&driver, file.stat()).expect("stat the open file");
  assert_eq!(stat.size, TINY_OFF + TINY_LEN as u64);
  assert!(stat.is_file);

  block_on_mock(&driver, file.set_len(EXTEND_LEN)).expect("extend the file");
  assert_eq!(
    block_on_mock(&driver, file.stat()).expect("stat").size,
    EXTEND_LEN
  );
  block_on_mock(&driver, file.allocate(0, ALLOC_LEN)).expect("reserve storage");
  block_on_mock(&driver, file.advise(0, ALLOC_LEN, Advise::Sequential)).expect("hint the range");
  block_on_mock(&driver, file.sync_data()).expect("flush content");
  block_on_mock(&driver, file.sync_barrier()).expect("flush content and metadata");
  block_on_mock(&driver, file.sync_all()).expect("flush through the device");

  // A second handle may be adopted without reopening through the builder.
  let raw = block_on_mock(
    &driver,
    driver.file_open(path.into_path_view(), DriverOpenOpt::new().with_read(true)),
  )
  .expect("open the raw handle");
  let adopted = File::from_raw(Rc::clone(&driver), raw);
  assert!(Rc::ptr_eq(adopted.driver(), &driver));
  let (res, buf) = block_on_mock(&driver, adopted.read_exact_at(TinyBuf::empty(), TINY_OFF));
  res.expect("read through the adopted handle");
  assert_eq!(buf.as_slice(), payload);
  block_on_mock(&driver, adopted.close()).expect("release the adopted handle");
  block_on_mock(&driver, file.close()).expect("release the first handle");
}

#[test]
fn free_op_covers_the_directory_lifecycle() {
  let (driver, _wake) = new_driver();
  let root = Path::new("/w/tree");
  let nested = root.join("nested");
  let file = nested.join("entry.bin");
  let moved = nested.join("moved.bin");

  block_on_mock(&driver, create_dir_all(&*driver, &nested)).expect("create the tree");
  block_on_mock(&driver, create_dir(&*driver, root.join("extra"))).expect("create one directory");
  let stat = block_on_mock(&driver, metadata(&*driver, &nested)).expect("stat the directory");
  assert!(stat.is_dir);

  block_on_mock(&driver, write(&driver, &file, b"body")).expect("write the file");
  assert_eq!(
    block_on_mock(&driver, read(&driver, &file)).expect("read the file"),
    b"body"
  );
  let entry_li = block_on_mock(&driver, read_dir(&*driver, &nested)).expect("list the directory");
  assert!(
    entry_li
      .iter()
      .any(|entry| entry.name_str() == Some("entry.bin")),
    "the listing must hold the written file"
  );
  let name_li = block_on_mock(&driver, list_file_li(&*driver, &nested)).expect("list the files");
  assert_eq!(name_li, vec![OsString::from("entry.bin")]);

  block_on_mock(&driver, rename(&*driver, &file, &moved)).expect("rename the file");
  assert_eq!(
    block_on_mock(&driver, read(&driver, &moved)).expect("read the renamed file"),
    b"body"
  );
  block_on_mock(&driver, sync_dir(&*driver, &nested)).expect("flush the directory entry");
  block_on_mock(&driver, remove_file(&*driver, &moved)).expect("remove the file");
  assert_eq!(
    block_on_mock(&driver, metadata(&*driver, &moved))
      .expect_err("the file is gone")
      .kind(),
    ErrorKind::NotFound
  );
  block_on_mock(&driver, remove_dir(&*driver, &nested)).expect("remove the directory");
  block_on_mock(&driver, remove_dir(&*driver, root.join("extra")))
    .expect("remove the second directory");
}

#[test]
fn read_to_end_honours_offset_and_prealloc_bound() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/tail.bin");
  block_on_mock(&driver, write(&driver, path, b"0123456789")).expect("write the file");

  let file = block_on_mock(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  assert_eq!(
    block_on_mock(&driver, file.read_to_end(0, u64::MAX)).expect("read the whole file"),
    b"0123456789"
  );
  // A bound below the recorded size only caps the upfront reservation; the
  // read still reaches EOF.
  let tail = block_on_mock(&driver, file.read_to_end(4, 2)).expect("read the tail");
  assert_eq!(tail, b"456789");
  assert!(
    block_on_mock(&driver, file.read_to_end(10, u64::MAX))
      .expect("read past the end")
      .is_empty()
  );
  block_on_mock(&driver, file.close()).expect("release the handle");
}

#[test]
fn read_to_end_rejects_a_size_past_the_vector_limit() {
  let (mock, _wake) = new_driver();
  let path = Path::new("/w/lying.bin");
  block_on_mock(&mock, write(&mock, path, b"abcd")).expect("write the file");
  // Metadata alone lies about the size; the payload stays four bytes.
  let driver = Rc::new(StatDriver {
    inner: Rc::clone(&mock),
    size: u64::MAX,
  });

  let file = block_on_mock(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
  let err = block_on_mock(&driver, file.read_to_end(0, u64::MAX)).expect_err("lying size");
  assert_eq!(err.kind(), ErrorKind::InvalidData);

  // A prealloc bound below the limit still reads the real bytes to EOF.
  let body = block_on_mock(&driver, file.read_to_end(0, 8)).expect("read with a bound");
  assert_eq!(body, b"abcd");
  block_on_mock(&driver, file.close()).expect("release the handle");
}

#[test]
fn fs_error_maps_to_an_io_kind() {
  let sector: IoError = FsError::InvalidSectorSize(3).into();
  assert_eq!(sector.kind(), ErrorKind::InvalidInput);
  let mismatch: IoError = FsError::DriverMismatch.into();
  assert_eq!(mismatch.kind(), ErrorKind::InvalidInput);
  let forwarded: IoError = FsError::Io(io::Error::from(ErrorKind::NotFound)).into();
  assert_eq!(forwarded.kind(), ErrorKind::NotFound);
  let alias: FsResult<()> = Ok(());
  assert!(alias.is_ok());
}

#[test]
fn file_create_makes_a_fresh_file() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/created.bin");
  let file =
    block_on_mock(&driver, File::create(Rc::clone(&driver), path)).expect("create the file");
  let (res, _buf) = block_on_mock(&driver, file.write_all_at(b"fresh".to_vec(), 0));
  res.expect("store the payload");
  block_on_mock(&driver, file.close()).expect("close the file");
  assert_eq!(
    block_on_mock(&driver, read(&driver, path)).expect("read the stored bytes"),
    b"fresh"
  );

  // Creating an existing file truncates it.
  let file =
    block_on_mock(&driver, File::create(Rc::clone(&driver), path)).expect("recreate the file");
  assert_eq!(
    block_on_mock(&driver, file.stat())
      .expect("stat the recreated file")
      .size,
    0,
    "create must truncate the stored bytes"
  );
  block_on_mock(&driver, file.close()).expect("close the recreated file");
}

#[test]
fn drop_inside_a_core_releases_at_once() {
  let (driver, _wake) = new_driver();
  let ctx = CoreContext::new();
  let path = Path::new("/w/core_drop.bin");
  let file =
    block_on_mock(&driver, open_create(Rc::clone(&driver)).open(path)).expect("create the file");
  {
    let _guard = ctx.enter();
    drop(file);
    assert!(
      !ctx.has_active(),
      "a synchronous drop must not schedule work on the core"
    );
  }
  // The handle is already released, and the stored file itself stays untouched.
  let again = block_on_mock(
    &driver,
    open_create(Rc::clone(&driver)).create_new(true).open(path),
  );
  assert_eq!(
    again.expect_err("the file still exists").kind(),
    ErrorKind::AlreadyExists
  );
}

#[test]
fn drop_outside_a_core_leaves_the_stored_file() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/dropped.bin");
  let file =
    block_on_mock(&driver, open_create(Rc::clone(&driver)).open(path)).expect("create the file");
  // No `CoreContext` is entered, yet the handle is released synchronously; the
  // stored file itself stays untouched.
  drop(file);
  let again = block_on_mock(
    &driver,
    open_create(Rc::clone(&driver)).create_new(true).open(path),
  );
  assert_eq!(
    again.expect_err("the file still exists").kind(),
    ErrorKind::AlreadyExists
  );
}

#[test]
fn drop_releases_the_handle_and_its_range_lock() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/locked.bin");
  let file =
    block_on_mock(&driver, File::create(Rc::clone(&driver), path)).expect("create the file");
  assert!(
    block_on_mock(
      &driver,
      driver.file_try_lock_range(file.driver_file(), 0, LOCK_LEN, true)
    )
    .expect("lock the range on the first handle"),
    "the first handle must acquire the range"
  );
  // No core is entered and no executor is driven between the drop and the next
  // attempt, so the release has to happen on this thread.
  drop(file);
  let probe =
    block_on_mock(&driver, File::open(Rc::clone(&driver), path)).expect("reopen the file");
  assert!(
    block_on_mock(
      &driver,
      driver.file_try_lock_range(probe.driver_file(), 0, LOCK_LEN, true)
    )
    .expect("lock the range on the second handle"),
    "dropping the file must release its byte-range lock"
  );
  drop(probe);
}

#[test]
fn open_drop_loop_releases_every_handle() {
  let (driver, _wake) = new_driver();
  let path = Path::new("/w/loop.bin");
  drop(block_on_mock(&driver, File::create(Rc::clone(&driver), path)).expect("create the file"));
  for _ in 0..DROP_LOOP_CNT {
    let file = block_on_mock(&driver, File::open(Rc::clone(&driver), path)).expect("open the file");
    // The lock only succeeds when the previous drop released its handle: a
    // leaked handle would still own the range and report a conflict.
    assert!(
      block_on_mock(
        &driver,
        driver.file_try_lock_range(file.driver_file(), 0, LOCK_LEN, true)
      )
      .expect("lock the range"),
      "a dropped handle must not keep the range locked"
    );
    drop(file);
  }
}

#[cfg(all(
  not(miri),
  any(target_os = "macos", target_os = "linux", target_os = "windows")
))]
mod os {
  use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    rc::Rc,
  };

  use hio_buf::AlignedBuf;
  use hio_fs::{
    File, OpenOpt, create_dir_all, metadata, read, read_dir, remove_dir, remove_file, rename,
    sync_dir,
  };
  #[cfg(target_os = "linux")]
  use hio_linux::LinuxPlatform as OsPlatform;
  #[cfg(target_os = "macos")]
  use hio_mac::MacPlatform as OsPlatform;
  use hio_trait::{Advise, DriverCfg, ErrorKind as HioTraitErrorKind, IoDriver, Platform};
  #[cfg(target_os = "windows")]
  use hio_win::WinPlatform as OsPlatform;

  use super::os_driver::block_on_os;

  /// Driver of the operating system under test.
  type OsDriver = <OsPlatform as Platform>::Driver;

  /// Bytes of the aligned payload written to an unbuffered file.
  const DIRECT_LEN: usize = 4096;

  /// Length the truncation check extends the file to.
  const EXTEND_LEN: u64 = 8192;

  /// Tree removed when the test that owns it ends.
  struct TempDir {
    /// Root of the tree.
    path: PathBuf,
  }

  impl TempDir {
    /// Creates one empty tree named after `tag`.
    fn new(tag: &str) -> Self {
      let path = env::temp_dir().join(format!("hio_fs_{tag}_{}", process::id()));
      let _ = fs::remove_dir_all(&path);
      fs::create_dir_all(&path).expect("create the temporary directory");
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

  /// Creates one driver of the operating system under test.
  fn new_driver() -> Rc<OsDriver> {
    OsPlatform::new_driver(&DriverCfg::new())
      .expect("create the operating-system driver")
      .0
  }

  #[test]
  fn real_file_lifecycle() {
    let driver = new_driver();
    let dir = TempDir::new("file_lifecycle");
    let nested = dir.path().join("a").join("b");
    block_on_os(&driver, create_dir_all(&*driver, &nested)).expect("create the tree");
    block_on_os(&driver, sync_dir(&*driver, dir.path())).expect("flush the parent entry");
    assert!(
      block_on_os(&driver, metadata(&*driver, &nested))
        .expect("stat")
        .is_dir
    );

    let path = nested.join("payload.bin");
    let direct_opt = OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true);
    let mut direct_file: Option<File<OsDriver>> = None;
    match block_on_os(&driver, direct_opt.open(&path)) {
      Ok(file) => {
        assert!(
          file.driver().cap().direct_io,
          "a backend that opens unbuffered must claim support"
        );
        direct_file = Some(file);
      }
      Err(err) => assert!(
        matches!(
          err.kind(),
          HioTraitErrorKind::Unsupported | HioTraitErrorKind::InvalidInput
        ),
        "an unbuffered open may only fail as unsupported or invalid input, got {err}"
      ),
    }
    let writer = match direct_file.take() {
      Some(file) => file,
      None => block_on_os(
        &driver,
        OpenOpt::new(Rc::clone(&driver))
          .read(true)
          .write(true)
          .create(true)
          .truncate(true)
          .open(&path),
      )
      .expect("open the file through the page cache"),
    };

    let mut payload = AlignedBuf::with_zeroed(DIRECT_LEN);
    for (idx, slot) in payload.as_mut_slice().iter_mut().enumerate() {
      *slot = (idx as u8).wrapping_mul(11);
    }
    let expect = payload.as_slice().to_vec();
    let (res, _buf) = block_on_os(&driver, writer.write_all_at(payload, 0));
    res.expect("store the aligned payload");
    block_on_os(&driver, writer.allocate(0, 2 * DIRECT_LEN as u64)).expect("reserve storage");
    block_on_os(
      &driver,
      writer.advise(0, DIRECT_LEN as u64, Advise::Sequential),
    )
    .expect("hint");
    block_on_os(&driver, writer.sync_all()).expect("flush through the device");
    block_on_os(&driver, writer.set_len(EXTEND_LEN)).expect("extend the file");
    assert_eq!(
      block_on_os(&driver, writer.stat()).expect("stat").size,
      EXTEND_LEN
    );
    block_on_os(&driver, writer.close()).expect("close the writer");

    let stored = block_on_os(&driver, read(&driver, &path)).expect("read the whole file");
    assert_eq!(&stored[..DIRECT_LEN], expect.as_slice());
    assert_eq!(
      &stored[DIRECT_LEN..],
      vec![0u8; EXTEND_LEN as usize - DIRECT_LEN].as_slice(),
      "the extended range must read back as zeros"
    );

    let reader = block_on_os(
      &driver,
      OpenOpt::new(Rc::clone(&driver)).read(true).open(&path),
    )
    .expect("reopen file for stat+read");
    let (stat, whole) =
      block_on_os(&driver, reader.read_to_end_with_stat(0, 4096)).expect("read_to_end_with_stat");
    assert_eq!(stat.size, EXTEND_LEN);
    assert_eq!(whole, stored);
    block_on_os(&driver, reader.close()).expect("close reader");

    let moved = nested.join("moved.bin");
    block_on_os(&driver, rename(&*driver, &path, &moved)).expect("rename the file");
    let entry_li = block_on_os(&driver, read_dir(&*driver, &nested)).expect("list the directory");
    assert!(
      entry_li
        .iter()
        .any(|entry| entry.name_str() == Some("moved.bin")),
      "the listing must hold the renamed file"
    );
    block_on_os(&driver, remove_file(&*driver, &moved)).expect("remove the file");
    block_on_os(&driver, remove_dir(&*driver, &nested)).expect("remove the leaf directory");
    block_on_os(
      &driver,
      remove_dir(&*driver, nested.parent().expect("parent")),
    )
    .expect("remove the middle");
  }
}
