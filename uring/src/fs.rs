#![cfg(all(target_os = "linux", feature = "fs"))]

//! Linux `io_uring` file-system primitives.
//!
//! Every operation is one completion-based entry: open, positional read and
//! write, flush, truncate, preallocate, advise, stat and the directory calls.
//! A positional transfer never touches the shared file offset, so many reads
//! and writes of one descriptor stay independent. A kernel too old for
//! `IORING_OP_FTRUNCATE` falls back to one non-blocking `ftruncate`, and a
//! directory flush chains an asynchronous open with an asynchronous fsync while
//! the opened descriptor travels inside the owner token, so a cancelled flush
//! never closes a descriptor the kernel still writes to.
//!
//! Files are opened unbuffered when the caller asks for [`OpenOpt::direct`];
//! the kernel then rejects a misaligned buffer or offset with `EINVAL`, which
//! reaches the caller unchanged instead of being hidden behind a copy.

use std::{
  cell::{Cell, RefCell},
  ffi::CString,
  fs,
  future::Future,
  io,
  mem::{MaybeUninit, replace},
  os::{
    fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    unix::ffi::OsStrExt,
  },
  path::Path,
  ptr,
  rc::{Rc, Weak},
  time::{Duration, Instant},
};

use hio_posix::{
  err::{invalid_input, range_error, retry_eintr, retry_eintr_size},
  fs::{MAX_OFF, TXT_PATH_NUL, path_to_cstring},
};
use hio_slab::SlotKey;
use hio_trait::{
  Advise, BufResult, DirEntry, FileStat, FsDriver, IoBuf, IoBufMut, IoError, IoResult,
  IoSliceMutRaw, IoSliceRaw, OpenOpt, PathOwned, PathView, SyncMode,
  text::{TXT_FILE_CLOSED, TXT_FOREIGN_FILE, TXT_NO_ACCESS},
};

use crate::{
  cancel::{
    BoxRawGuard, BufRawGuard, CTX_BYTE_CNT, CloseOp, MAX_RW_LEN, OpFuture, UringOp, res_len, res_ok,
  },
  fixedfd::{NO_FIXED_IDX, defer_fixed_release},
  scratch::{PATH_BUF_LEN, PooledPath},
  uring::{
    DriverInner, UringDriver,
    abi::{
      IORING_FSYNC_DATASYNC, STATX_BASIC_MASK, STATX_BTIME, Sqe, Statx, StatxTimestamp, op_code,
    },
  },
};

/// Shared descriptor and fixed-table index an asynchronous file operation addresses.
type FileTarget = (Rc<OwnedFd>, Option<u32>);

/// File handle adopted by one loop.
///
/// The value is `!Send` because it holds a weak reference to the loop that owns
/// its descriptor; it lives and dies on that loop's thread.
pub struct UringFile {
  /// Descriptor the loop owns, shared with every in-flight operation so a
  /// cancelled request keeps it open until its completion lands.
  fd: Option<Rc<OwnedFd>>,
  /// Index in the loop's fixed-descriptor table, or [`NO_FIXED_IDX`] when the
  /// table had no room and operations address the raw descriptor instead.
  fixed_idx: u32,
  /// Whether `fixed_idx` is already registered with this loop.
  ///
  /// The slot is reserved when the handle is adopted and registered on the
  /// first operation, so the steady-state path only reads this flag instead of
  /// borrowing the driver and inspecting the table.
  slot_ready: Cell<bool>,
  /// Whether the handle was opened unbuffered.
  ///
  /// A direct transfer keeps the ring path, because its completion is where an
  /// `IORING_OP_*` entry pays off and a synchronous call would block on the
  /// device instead of only on the page cache.
  pub(crate) direct: bool,
  /// Whether this file refused `RWF_NOWAIT`, retiring the inline probe for this
  /// handle only.
  ///
  /// A file system may support the flag on one mount and refuse it on another,
  /// and the answer is a property of the file system rather than of one
  /// direction, so a single flag serves the read and the write probe. The
  /// refusal is remembered per handle instead of disabling the probe for every
  /// file of the loop.
  pub(crate) nowait_off: Cell<bool>,
  /// Consecutive `RWF_NOWAIT` refusals of a buffered write.
  ///
  /// One refusal is a page that is not cached yet; a streak means the file
  /// system cannot complete a buffered write without sleeping.
  nowait_retry: Cell<u8>,
  /// Consecutive inline writes that blocked past [`inline_write_slow`].
  write_slow: Cell<u8>,
  /// Consecutive buffered reads whose inline probe missed.
  read_miss: Cell<u8>,
  /// Set once the inline read probe proved useless for this handle.
  read_probe_off: Cell<bool>,
  /// How this handle submits its buffered writes.
  pub(crate) write_mode: Cell<WriteMode>,
  /// Loop that owns this handle.
  driver: Weak<RefCell<DriverInner>>,
}

/// How one handle submits a buffered write.
///
/// The page cache cannot take a write asynchronously: the call either finds
/// every page ready or it sleeps. The variant records what the handle learned
/// about the file system holding it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum WriteMode {
  /// Probe `RWF_NOWAIT`, then submit to the ring.
  Probe,
  /// Perform the blocking call in the submitting thread.
  ///
  /// Reached once [`NOWAIT_RETRY_MAX`] probes proved that the file system never
  /// completes a buffered write without sleeping; the ring would then hand every
  /// entry to a kernel worker, which costs several times the call itself.
  Inline,
  /// Submit every write to the ring.
  ///
  /// Reached from [`Self::Inline`] once those calls proved slow enough to mean
  /// that the handle was taken over by something the loop must not wait on, such
  /// as a network file system. A blocking call would then stall every other task
  /// of the loop, and a kernel worker hand-off is the lesser cost.
  Ring,
}

/// Entries the inline `RWF_NOWAIT` fast path keeps on the stack.
pub(crate) const FAST_IOV_CNT: usize = 8;

/// Outcome of one inline `RWF_NOWAIT` attempt.
pub(crate) enum Nowait {
  /// The kernel completed the transfer or accepted a write prefix.
  Done(usize),
  /// The file system refuses `RWF_NOWAIT` altogether, so every later write of
  /// the loop can skip the probe.
  Unsupported,
  /// The page is not ready or the file system refuses nowait transfers; the
  /// caller falls back to the ring.
  Retry,
}

/// Byte count from which a buffered read skips the inline `RWF_NOWAIT` probe.
///
/// A read this large would be split by the ring anyway, and the probe would
/// spend a system call to learn that the first page is not ready.
pub(crate) const FAST_READ_MAX: usize = 64 * 1024;

/// Consecutive `RWF_NOWAIT` refusals after which buffered writes leave the ring.
///
/// A file system that keeps answering `EAGAIN` cannot complete a buffered write
/// without sleeping, so `io_uring` punts every such entry to its worker pool and
/// pays one thread hand-off per write. After this many refusals the handle
/// performs the same blocking call the caller of `std::fs` would, without the
/// hand-off.
pub(crate) const NOWAIT_RETRY_MAX: u8 = 3;

/// Consecutive buffered reads whose inline probe missed before it is retired.
///
/// A probe that keeps missing costs one system call on top of the ring entry it
/// still needs, so a handle that streams uncached data stops paying it.
pub(crate) const READ_MISS_MAX: u8 = 8;

/// Blocking time of one inline write after which the handle stops inlining.
///
/// The bound scales with the payload at 100 MB/s, the rate below which a write
/// has left the page cache, with a floor for small payloads. A normal write
/// never trips it; only a call that waited on a device or a remote server does.
#[inline]
fn inline_write_slow(len: usize) -> Duration {
  const FLOOR: Duration = Duration::from_millis(2);
  // 100 MB/s is 10 microseconds per KiB.
  const MICRO_PER_KIB: u64 = 10;
  // Payload above which the bound stays at the 1 MiB value.
  const CAP_LEN: usize = 1 << 20;
  let scaled = Duration::from_micros(len.min(CAP_LEN) as u64 * MICRO_PER_KIB / 1024);
  scaled.max(FLOOR)
}

/// Consecutive slow inline writes that return the handle to the ring.
///
/// One slow call can be scheduler preemption, so it only arms the streak. Two
/// in a row mean the handle is served by something the loop must not wait on.
const INLINE_WRITE_SLOW_STREAK: u8 = 2;

/// Blocking time after which the handle stops opening paths inline.
///
/// A lookup that took this long may have waited on a network file system, so
/// later opens of this loop return to the ring instead of stalling the loop.
const INLINE_OPEN_SLOW: Duration = Duration::from_micros(500);

/// Classifies one `RWF_NOWAIT` refusal.
///
/// Only `EAGAIN` means the operation would have slept, so only that answer
/// counts toward the inline switch. Every other error describes a call the
/// file system or descriptor cannot serve; probing again would repeat it, so
/// the probe retires and the ring reports the error to the caller.
#[inline]
fn nowait_refusal(err: Option<i32>) -> Nowait {
  if err == Some(libc::EAGAIN) {
    Nowait::Retry
  } else {
    Nowait::Unsupported
  }
}

/// Tries one non-blocking positional read into `iov`.
///
/// A page-cache hit returns without sleeping; a miss reports [`Nowait::Retry`]
/// so the caller lets the ring wait for the device.
pub(crate) fn nowait_preadv(fd: RawFd, iov: *const IoSliceMutRaw, cnt: usize, off: u64) -> Nowait {
  loop {
    // SAFETY: `iov` names `cnt` initialized entries backed by live writable
    // buffers, and `RWF_NOWAIT` makes the kernel return without sleeping.
    let n = unsafe {
      libc::preadv2(
        fd,
        iov.cast::<libc::iovec>(),
        cnt as libc::c_int,
        off as libc::off_t,
        libc::RWF_NOWAIT,
      )
    };
    if n >= 0 {
      return Nowait::Done(n as usize);
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
      Some(libc::EINTR) => continue,
      code => return nowait_refusal(code),
    }
  }
}

/// Tries one non-blocking positional vectored write.
///
/// A buffered write to a regular file is otherwise punted to the io-wq worker
/// pool, which costs one thread hand-off per write. `RWF_NOWAIT` asks the kernel
/// to return `EAGAIN` instead of sleeping, so the caller can fall back to the
/// ring only when the page really is not ready. Any other refusal retires the
/// probe, because the ring path reproduces that error through the normal
/// completion.
pub(crate) fn nowait_pwritev(fd: RawFd, iov: *const IoSliceRaw, cnt: usize, off: u64) -> Nowait {
  loop {
    // SAFETY: `iov` names `cnt` initialized entries backed by live buffers, and
    // `RWF_NOWAIT` makes the kernel return without sleeping.
    let n = unsafe {
      libc::pwritev2(
        fd,
        iov.cast::<libc::iovec>(),
        cnt as libc::c_int,
        off as libc::off_t,
        libc::RWF_NOWAIT,
      )
    };
    if n >= 0 {
      return Nowait::Done(n as usize);
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
      Some(libc::EINTR) => continue,
      code => return nowait_refusal(code),
    }
  }
}

impl UringFile {
  /// Adopts an already-validated file descriptor under `driver` ownership.
  ///
  /// The descriptor takes a fixed-table slot when the loop has one, so the
  /// steady-state read and write entries carry an index instead of a raw
  /// descriptor. A loop without a table, or one whose table is full, keeps the
  /// raw descriptor and behaves exactly as before.
  pub(crate) fn from_owned_fd(
    fd: OwnedFd,
    driver: Weak<RefCell<DriverInner>>,
    direct: bool,
  ) -> Self {
    let fixed_idx = driver
      .upgrade()
      .and_then(|rc| {
        let mut inner = rc.try_borrow_mut().ok()?;
        inner.drain_release_fd_li();
        let DriverInner { fixed_fd, ring, .. } = &mut *inner;
        // The index is only reserved here; the kernel learns it when the first
        // operation names it, so a handle that never transfers anything pays no
        // table update.
        fixed_fd.reserve(ring, fd.as_raw_fd())
      })
      .unwrap_or(NO_FIXED_IDX);
    Self {
      fd: Some(Rc::new(fd)),
      fixed_idx,
      slot_ready: Cell::new(false),
      direct,
      nowait_off: Cell::new(false),
      nowait_retry: Cell::new(0),
      write_slow: Cell::new(0),
      read_miss: Cell::new(0),
      read_probe_off: Cell::new(false),
      write_mode: Cell::new(WriteMode::Probe),
      driver,
    }
  }

  /// Records one `RWF_NOWAIT` probe result.
  ///
  /// A success clears the streak, so a page that was merely cold does not retire
  /// the ring path. A streak long enough to prove that the file system refuses
  /// the flag moves the handle to the inline mode.
  pub(crate) fn note_nowait(&self, done: bool) {
    if done {
      self.nowait_retry.set(0);
      return;
    }
    let streak = self.nowait_retry.get().saturating_add(1);
    self.nowait_retry.set(streak);
    if streak >= NOWAIT_RETRY_MAX && self.write_mode.get() == WriteMode::Probe {
      self.write_mode.set(WriteMode::Inline);
    }
  }

  /// Records how long one inline write blocked.
  ///
  /// A page-cache write returns in microseconds, so one write that blocked far
  /// longer can be preemption. A streak means the handle now waits on a device
  /// or a remote server, and the loop must not carry the wait, so the handle
  /// returns to the ring, where a kernel worker absorbs it.
  #[inline]
  pub(crate) fn note_inline_write(&self, elapsed: Duration, len: usize) {
    if elapsed <= inline_write_slow(len) {
      self.write_slow.set(0);
      return;
    }
    let streak = self.write_slow.get().saturating_add(1);
    self.write_slow.set(streak);
    if streak >= INLINE_WRITE_SLOW_STREAK {
      self.write_mode.set(WriteMode::Ring);
    }
  }

  /// Records one buffered read whose inline probe missed.
  ///
  /// A hit clears the streak. A long streak retires the probe for this handle,
  /// because a probe that never hits adds a system call to every read.
  pub(crate) fn note_read_miss(&self, missed: bool) {
    if !missed {
      self.read_miss.set(0);
      return;
    }
    let streak = self.read_miss.get().saturating_add(1);
    self.read_miss.set(streak);
    if streak >= READ_MISS_MAX {
      self.read_probe_off.set(true);
    }
  }

  /// Raw descriptor, or `-1` once an asynchronous close took ownership.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    self.fd.as_ref().map_or(-1, |fd| fd.as_raw_fd())
  }

  /// Index in the fixed-descriptor table, when the table has room.
  #[inline]
  pub fn fixed_idx(&self) -> Option<u32> {
    (self.fixed_idx != NO_FIXED_IDX).then_some(self.fixed_idx)
  }

  /// Whether the fixed slot of this handle is registered in the loop.
  #[inline]
  pub(crate) fn slot_ready(&self) -> bool {
    self.slot_ready.get()
  }

  /// Marks the fixed slot as registered in the loop.
  #[inline]
  pub(crate) fn mark_slot_ready(&self) {
    self.slot_ready.set(true);
  }

  /// Clears the fixed slot and returns its index to the table.
  pub(crate) fn release_fixed_slot(&mut self) {
    if self.fixed_idx == NO_FIXED_IDX {
      return;
    }
    self.slot_ready.set(false);
    let Some(rc) = self.driver.upgrade() else {
      // The loop is gone, so its ring dropped the whole table with it.
      self.fixed_idx = NO_FIXED_IDX;
      return;
    };
    let idx = replace(&mut self.fixed_idx, NO_FIXED_IDX);
    if let Ok(mut inner) = rc.try_borrow_mut() {
      inner.release_or_defer_fixed_slot(idx);
      return;
    }
    // A re-entrant release cannot take the cell; the index returns to the
    // table on the next drain outside that borrow instead of being lost.
    defer_fixed_release(rc, idx);
  }

  /// Whether this handle was adopted by `driver`.
  #[inline]
  pub(crate) fn belongs_to(&self, driver: &Rc<RefCell<DriverInner>>) -> bool {
    ptr::eq(self.driver.as_ptr(), Rc::as_ptr(driver))
  }

  /// Shared descriptor, or the closed error once a close detached it.
  ///
  /// The clone keeps the descriptor open while an operation is in flight, so a
  /// cancelled request never lets the kernel close or reuse it under a
  /// completion that has not been harvested yet.
  #[inline]
  pub(crate) fn cloned_fd(&self) -> IoResult<Rc<OwnedFd>> {
    self
      .fd
      .clone()
      .ok_or_else(|| IoError::from(io::Error::new(io::ErrorKind::InvalidInput, TXT_FILE_CLOSED)))
  }

  /// Detaches the shared descriptor, leaving this handle closed.
  ///
  /// The fixed slot is released first, so the index returns to the table while
  /// the caller still owns the descriptor. The kernel must never resolve a
  /// fixed index to a descriptor number that a close already released.
  pub(crate) fn detach_fd_rc(&mut self) -> Option<Rc<OwnedFd>> {
    self.release_fixed_slot();
    self.fd.take()
  }
}

impl AsRawFd for UringFile {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.raw_fd()
  }
}

impl Drop for UringFile {
  /// The owned descriptor closes with this value.
  ///
  /// An asynchronous close detaches the descriptor first, so the kernel
  /// finishes a release this value no longer owns. Any fixed slot still bound
  /// to this handle is cleared before the descriptor goes away.
  fn drop(&mut self) {
    self.release_fixed_slot();
    // `fd` releases the descriptor when present and is already `None` after a
    // detach, so no explicit close is needed here.
  }
}

/// Truncates `fd` synchronously, retrying an interrupted call.
///
/// Used on kernels without `IORING_OP_FTRUNCATE`. The call is non-blocking for
/// a regular file: it only moves the inode size and drops cached pages.
fn ftruncate_blocking(fd: RawFd, len: u64) -> IoResult<()> {
  retry_eintr(|| {
    // SAFETY: `fd` is an open descriptor owned by the caller, and `ftruncate`
    // only adjusts the length of the file that descriptor names.
    unsafe { libc::ftruncate(fd, len as libc::off_t) }
  })
  .map(|_| ())
}

/// Converts a `StatxTimestamp` to signed nanoseconds since the Unix epoch.
#[inline]
fn statx_ts_ns(ts: &StatxTimestamp) -> i64 {
  ts.tv_sec
    .saturating_mul(1_000_000_000)
    .saturating_add(i64::from(ts.tv_nsec))
}

/// Converts the attributes the kernel filled into the portable metadata value.
fn statx_to_file_stat(st: &Statx) -> FileStat {
  let ftype = u32::from(st.stx_mode) & libc::S_IFMT;
  let birthtime_ns = ((st.stx_mask & STATX_BTIME) != 0).then(|| statx_ts_ns(&st.stx_btime));
  FileStat {
    size: st.stx_size,
    is_file: ftype == libc::S_IFREG,
    is_dir: ftype == libc::S_IFDIR,
    mtime_ns: statx_ts_ns(&st.stx_mtime),
    birthtime_ns,
    atime_ns: statx_ts_ns(&st.stx_atime),
    ctime_ns: statx_ts_ns(&st.stx_ctime),
    ino: st.stx_ino,
    mode: u32::from(st.stx_mode),
    nlink: u64::from(st.stx_nlink),
  }
}

/// Encoded path of an open, staged either in the driver pool or on the heap.
enum OpenPath {
  /// Owned allocation used for a path too long for the pool.
  CStr(CString),
  /// Buffer borrowed from the driver scratch pool.
  Pooled(PooledPath),
}

impl OpenPath {
  /// NUL-terminated address the open entry reads.
  #[inline]
  fn as_ptr(&self) -> *const libc::c_char {
    match self {
      Self::CStr(path) => path.as_ptr(),
      Self::Pooled(path) => path.as_ptr().cast(),
    }
  }
}

/// Encodes `path` for an asynchronous open.
///
/// A short path is staged in the driver's scratch pool, so a repeated open
/// allocates nothing. A path too long for the pool keeps the owned encoding.
fn encode_open_path(inner: &Rc<RefCell<DriverInner>>, path: &Path) -> IoResult<OpenPath> {
  let raw = path.as_os_str().as_bytes();
  if raw.len() < PATH_BUF_LEN {
    if raw.contains(&0) {
      return Err(invalid_input(TXT_PATH_NUL));
    }
    let pool = inner.borrow().scratch.clone();
    return Ok(OpenPath::Pooled(PooledPath::new(pool, raw)));
  }
  path_to_cstring(path).map(OpenPath::CStr)
}

/// Asynchronous open of one path relative to the current directory.
struct OpenAtOp {
  /// Encoded path kept alive until the kernel finishes the request.
  path: OpenPath,
  /// `O_*` access and behaviour flags.
  flag: i32,
  /// Creation permission bits, consulted only when a file is created.
  mode: libc::mode_t,
}

impl UringOp for OpenAtOp {
  type Raw = OpenPath;
  type Output = IoResult<OwnedFd>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_OPENAT
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self { path, flag, mode } = self;
    // `CString` owns a boxed byte slice, so moving the value moves only its
    // pointer and length; the encoded bytes stay at a fixed address.
    let sqe = Sqe::prep_openat(libc::AT_FDCWD, path.as_ptr(), flag, mode, key.encode());
    (sqe, path)
  }

  unsafe fn complete(path: OpenPath, res: i32, _cqe_flag: u32) -> IoResult<OwnedFd> {
    drop(path);
    if res < 0 {
      return Err(IoError::from(io::Error::from_raw_os_error(-res)));
    }
    // SAFETY: the completion just opened `res` and this value is its only owner.
    Ok(unsafe { OwnedFd::from_raw_fd(res) })
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<OwnedFd> {
    Err(err)
  }

  fn drop_completed(path: OpenPath, res: i32, _cqe_flag: u32) {
    drop(path);
    if res >= 0 {
      // SAFETY: the orphaned open created `res` and no other owner exists, so
      // this is the only release of that fresh descriptor.
      unsafe { drop(OwnedFd::from_raw_fd(res)) };
    }
  }
}

/// Positional read from one file into one buffer.
struct ReadAtOp<B: IoBufMut> {
  /// Descriptor the loop owns, shared with the handle.
  fd: Rc<OwnedFd>,
  /// Fixed-table index of the file, when it owns one.
  fixed_idx: Option<u32>,
  /// File offset the read starts at.
  off: u64,
  /// Destination buffer.
  buf: B,
}

impl<B: IoBufMut> UringOp for ReadAtOp<B> {
  type Raw = (BufRawGuard<B>, Rc<OwnedFd>);
  type Output = BufResult<usize, B>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_READ
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      off,
      buf,
    } = self;
    let (raw, ptr, cap) = buf.into_raw_mut();
    // The kernel field is 32 bits wide, so a larger buffer is offered its
    // representable prefix.
    let len = cap.min(MAX_RW_LEN) as u32;
    let sqe =
      Sqe::prep_read(fd.as_raw_fd(), ptr, len, off, key.encode()).with_maybe_fixed(fixed_idx);
    // SAFETY: `raw` is the token of the matching split call and is un-restored.
    (sqe, (unsafe { BufRawGuard::new(raw) }, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // SAFETY: `guard` owns the token from one un-restored `into_raw_mut` on
    // this buffer, and this is its only restore.
    let mut buf = unsafe { guard.into_buf() };
    if res >= 0 {
      // SAFETY: the kernel initialized `res` bytes of the capacity it was
      // offered, so the new length cannot exceed the capacity.
      unsafe { buf.set_len(res as usize) };
    }
    (res_len(res), buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Positional write from one buffer into one file.
struct WriteAtOp<B: IoBuf> {
  /// Descriptor the loop owns, shared with the handle.
  fd: Rc<OwnedFd>,
  /// Fixed-table index of the file, when it owns one.
  fixed_idx: Option<u32>,
  /// File offset the write starts at.
  off: u64,
  /// Source buffer.
  buf: B,
}

impl<B: IoBuf> UringOp for WriteAtOp<B> {
  type Raw = (BufRawGuard<B>, Rc<OwnedFd>);
  type Output = BufResult<usize, B>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_WRITE
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      off,
      buf,
    } = self;
    let (raw, ptr, len) = buf.into_raw();
    let len = len.min(MAX_RW_LEN) as u32;
    let sqe =
      Sqe::prep_write(fd.as_raw_fd(), ptr, len, off, key.encode()).with_maybe_fixed(fixed_idx);
    // SAFETY: `raw` is the token of the matching split call and is un-restored.
    (sqe, (unsafe { BufRawGuard::new(raw) }, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // SAFETY: `guard` owns the token from one un-restored `into_raw` on this
    // buffer, and this is its only restore.
    let buf = unsafe { guard.into_buf() };
    (res_len(res), buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Flush of one open file.
struct SyncOp {
  /// Descriptor the loop owns, shared with the handle.
  fd: Rc<OwnedFd>,
  /// Fixed-table index of the file, when it owns one.
  fixed_idx: Option<u32>,
  /// `IORING_FSYNC_*` flags selecting the durability level.
  flag: u32,
}

impl UringOp for SyncOp {
  type Raw = Rc<OwnedFd>;
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_FSYNC
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let sqe = Sqe::prep_fsync(self.fd.as_raw_fd(), self.flag, key.encode())
      .with_maybe_fixed(self.fixed_idx);
    (sqe, self.fd)
  }

  unsafe fn complete(_raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<()> {
    res_ok(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<()> {
    Err(err)
  }
}

/// Flush of an owned descriptor that is handed back afterwards.
///
/// The descriptor travels inside the owner token, so dropping the future while
/// the request is in flight neither closes it under the kernel nor leaks it: it
/// is released when the completion arrives, and the caller closes it on the
/// normal path.
struct FsyncOwnedOp {
  /// Directory descriptor the kernel flushes.
  fd: OwnedFd,
}

impl UringOp for FsyncOwnedOp {
  type Raw = OwnedFd;
  type Output = (IoResult<()>, OwnedFd);

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_FSYNC
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, OwnedFd) {
    let fd = self.fd;
    let sqe = Sqe::prep_fsync(fd.as_raw_fd(), 0, key.encode());
    (sqe, fd)
  }

  unsafe fn complete(fd: OwnedFd, res: i32, _cqe_flag: u32) -> Self::Output {
    (res_ok(res), fd)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.fd)
  }
}

/// Truncation of one open file.
struct FtruncateOp {
  /// Descriptor the loop owns, shared with the handle.
  fd: Rc<OwnedFd>,
  /// Fixed-table index of the file, when it owns one.
  fixed_idx: Option<u32>,
  /// New length in bytes.
  len: u64,
}

impl UringOp for FtruncateOp {
  type Raw = Rc<OwnedFd>;
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_FTRUNCATE
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let sqe = Sqe::prep_ftruncate(self.fd.as_raw_fd(), self.len, key.encode())
      .with_maybe_fixed(self.fixed_idx);
    (sqe, self.fd)
  }

  unsafe fn complete(_raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<()> {
    res_ok(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<()> {
    Err(err)
  }
}

/// Preallocation of one file range.
struct FallocateOp {
  /// Descriptor the loop owns, shared with the handle.
  fd: Rc<OwnedFd>,
  /// Fixed-table index of the file, when it owns one.
  fixed_idx: Option<u32>,
  /// `FALLOC_FL_*` behaviour flags.
  mode: i32,
  /// First byte of the range.
  off: u64,
  /// Length of the range.
  len: u64,
}

impl UringOp for FallocateOp {
  type Raw = Rc<OwnedFd>;
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_FALLOCATE
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let sqe = Sqe::prep_fallocate(
      self.fd.as_raw_fd(),
      self.mode,
      self.off,
      self.len,
      key.encode(),
    )
    .with_maybe_fixed(self.fixed_idx);
    (sqe, self.fd)
  }

  unsafe fn complete(_raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<()> {
    res_ok(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<()> {
    Err(err)
  }
}

/// Access-pattern hint for one file range.
struct FadviseOp {
  /// Descriptor the loop owns, shared with the handle.
  fd: Rc<OwnedFd>,
  /// Fixed-table index of the file, when it owns one.
  fixed_idx: Option<u32>,
  /// First byte of the range.
  off: u64,
  /// Length of the range, already narrowed to the kernel field.
  len: u32,
  /// `POSIX_FADV_*` advice value.
  advice: i32,
}

impl UringOp for FadviseOp {
  type Raw = Rc<OwnedFd>;
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_FADVISE
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let sqe = Sqe::prep_fadvise(
      self.fd.as_raw_fd(),
      self.off,
      self.len,
      self.advice,
      key.encode(),
    )
    .with_maybe_fixed(self.fixed_idx);
    (sqe, self.fd)
  }

  unsafe fn complete(_raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<()> {
    res_ok(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<()> {
    Err(err)
  }
}

/// Metadata lookup of an open file through an empty path.
struct FileStatxOp {
  /// Descriptor the loop owns, shared with the handle.
  fd: Rc<OwnedFd>,
}

impl UringOp for FileStatxOp {
  type Raw = (BoxRawGuard<Statx>, Rc<OwnedFd>);
  type Output = IoResult<FileStat>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_STATX
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let stat = BoxRawGuard::new(Statx::zeroed());
    // An empty path with `AT_EMPTY_PATH` asks the kernel to describe the
    // descriptor itself instead of a name below the current directory.
    let sqe = Sqe::prep_statx(
      self.fd.as_raw_fd(),
      c"".as_ptr(),
      libc::AT_EMPTY_PATH,
      STATX_BASIC_MASK | STATX_BTIME,
      stat.as_mut_ptr(),
      key.encode(),
    );
    (sqe, (stat, self.fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<FileStat> {
    let (guard, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // SAFETY: the completion proves the kernel no longer writes the buffer, and
    // this guard is its only owner.
    let stat = unsafe { guard.into_inner() };
    if res < 0 {
      return Err(IoError::from(io::Error::from_raw_os_error(-res)));
    }
    Ok(statx_to_file_stat(&stat))
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<FileStat> {
    Err(err)
  }
}

/// Metadata lookup of one path relative to the current directory.
struct PathStatxOp {
  /// Encoded path kept alive until the kernel finishes the request.
  path: OpenPath,
}

impl UringOp for PathStatxOp {
  type Raw = (OpenPath, BoxRawGuard<Statx>);
  type Output = IoResult<FileStat>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_STATX
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let stat = BoxRawGuard::new(Statx::zeroed());
    let sqe = Sqe::prep_statx(
      libc::AT_FDCWD,
      self.path.as_ptr(),
      0,
      STATX_BASIC_MASK | STATX_BTIME,
      stat.as_mut_ptr(),
      key.encode(),
    );
    (sqe, (self.path, stat))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<FileStat> {
    let (path, stat) = raw;
    drop(path);
    // SAFETY: the completion proves the kernel no longer writes the buffer,
    // and this guard is its only owner.
    let stat = unsafe { stat.into_inner() };
    if res < 0 {
      return Err(IoError::from(io::Error::from_raw_os_error(-res)));
    }
    Ok(statx_to_file_stat(&stat))
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<FileStat> {
    Err(err)
  }
}

/// Creation of one directory.
struct MkdirOp {
  /// Encoded path kept alive until the kernel finishes the request.
  path: OpenPath,
}

impl UringOp for MkdirOp {
  type Raw = OpenPath;
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_MKDIRAT
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let sqe = Sqe::prep_mkdirat(libc::AT_FDCWD, self.path.as_ptr(), 0o777, key.encode());
    (sqe, self.path)
  }

  unsafe fn complete(path: OpenPath, res: i32, _cqe_flag: u32) -> IoResult<()> {
    drop(path);
    res_ok(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<()> {
    Err(err)
  }
}

/// Removal of one file or one empty directory.
struct UnlinkOp {
  /// Encoded path kept alive until the kernel finishes the request.
  path: OpenPath,
  /// `AT_REMOVEDIR` for a directory, zero for a file.
  flag: i32,
}

impl UringOp for UnlinkOp {
  type Raw = OpenPath;
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_UNLINKAT
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let sqe = Sqe::prep_unlinkat(libc::AT_FDCWD, self.path.as_ptr(), self.flag, key.encode());
    (sqe, self.path)
  }

  unsafe fn complete(path: OpenPath, res: i32, _cqe_flag: u32) -> IoResult<()> {
    drop(path);
    res_ok(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<()> {
    Err(err)
  }
}

/// Rename of one path onto another.
struct RenameOp {
  /// Encoded source path kept alive until the kernel finishes the request.
  src: OpenPath,
  /// Encoded destination path kept alive until the request completes.
  dst: OpenPath,
}

impl UringOp for RenameOp {
  type Raw = (OpenPath, OpenPath);
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_RENAMEAT
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self { src, dst } = self;
    let sqe = Sqe::prep_renameat(
      libc::AT_FDCWD,
      src.as_ptr(),
      libc::AT_FDCWD,
      dst.as_ptr(),
      0,
      key.encode(),
    );
    (sqe, (src, dst))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<()> {
    let (src, dst) = raw;
    drop(src);
    drop(dst);
    res_ok(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<()> {
    Err(err)
  }
}

impl UringDriver {
  /// Resolves the descriptor a file operation addresses.
  ///
  /// The handle must belong to this loop and still own a descriptor; an
  /// operation submitted after an asynchronous close took the descriptor away
  /// is rejected instead of touching a stale descriptor number.
  pub(crate) fn file_target(&self, file: &UringFile) -> IoResult<FileTarget> {
    if !file.belongs_to(&self.inner) {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_FOREIGN_FILE,
      )));
    }
    let fd = file.cloned_fd()?;
    // A reserved index becomes usable here, before the entry that names it is
    // built; a refused registration falls back to the raw descriptor. Once the
    // slot is registered the steady-state path skips the driver borrow.
    let fixed_idx = file.fixed_idx().and_then(|idx| {
      if file.slot_ready() {
        return Some(idx);
      }
      let mut inner = self.inner.try_borrow_mut().ok()?;
      let DriverInner { fixed_fd, ring, .. } = &mut *inner;
      let ok = fixed_fd.commit(ring, idx);
      if ok {
        file.mark_slot_ready();
      }
      ok.then_some(idx)
    });
    Ok((fd, fixed_idx))
  }
}

impl FsDriver for UringDriver {
  type File = UringFile;

  fn file_open<'a, 'b>(
    &'a self,
    path: PathView<'b>,
    opt: OpenOpt,
  ) -> impl Future<Output = IoResult<Self::File>> + use<'a, 'b> {
    // The path is encoded and the flags are settled before the future is built,
    // so `'b` never reaches the returned value.
    let cpath = encode_open_path(&self.inner, path.as_path());
    let no_access = !opt.read && !opt.write && !opt.append;
    let mut flag = if opt.read && (opt.write || opt.append) {
      libc::O_RDWR
    } else if opt.write || opt.append {
      libc::O_WRONLY
    } else {
      libc::O_RDONLY
    };
    if opt.create || opt.create_new {
      flag |= libc::O_CREAT;
    }
    if opt.create_new {
      flag |= libc::O_EXCL;
    }
    if opt.truncate {
      flag |= libc::O_TRUNC;
    }
    if opt.append {
      flag |= libc::O_APPEND;
    }
    if opt.direct {
      flag |= libc::O_DIRECT;
    }
    // A descriptor created here must never survive an exec of this process.
    flag |= libc::O_CLOEXEC;
    let mode = if opt.create || opt.create_new {
      opt.mode
    } else {
      0
    };
    let direct = opt.direct;
    let driver = Rc::downgrade(&self.inner);
    async move {
      if no_access {
        return Err(IoError::from(io::Error::new(
          io::ErrorKind::InvalidInput,
          TXT_NO_ACCESS,
        )));
      }
      let path = cpath?;
      // A local lookup answers in a few microseconds, so opening inline saves
      // the whole submit/park round trip of the ring. A lookup that blocks past
      // the slow bound may have waited on a network file system, and every
      // later open of this loop uses the ring instead.
      if self.inline_open && !self.open_inline_off.get() {
        let started = Instant::now();
        let raw = retry_eintr(|| {
          // SAFETY: `path` owns a NUL-terminated buffer alive for the call, and
          // the mode is only consulted when a creation flag is set.
          unsafe { libc::openat(libc::AT_FDCWD, path.as_ptr(), flag, mode) }
        })?;
        self.note_open_slow(started.elapsed() > INLINE_OPEN_SLOW);
        // SAFETY: the successful call returned a fresh descriptor that this
        // value now owns exclusively.
        let fd = unsafe { OwnedFd::from_raw_fd(raw) };
        return Ok(UringFile::from_owned_fd(fd, driver, direct));
      }
      let fd = OpFuture::new(&self.inner, OpenAtOp { path, flag, mode }).await?;
      Ok(UringFile::from_owned_fd(fd, driver, direct))
    }
  }

  fn file_read_at<'a, B: IoBufMut>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let bad_off = off > MAX_OFF;
    // A direct read keeps the ring: only a buffered read can be proven
    // non-blocking from user space, and a direct transfer must not wait on the
    // device inside the loop.
    let buffered = !file.direct && self.inline_probe;
    async move {
      let mut buf = buf;
      let (fd, fixed_idx) = match target {
        Ok(pair) => pair,
        Err(err) => return (Err(err), buf),
      };
      if bad_off {
        return (Err(range_error()), buf);
      }
      let cap = buf.buf_cap().min(MAX_RW_LEN);
      if buffered
        && cap != 0
        && cap < FAST_READ_MAX
        && !file.nowait_off.get()
        && !file.read_probe_off.get()
      {
        let iov = IoSliceMutRaw {
          ptr: buf.buf_mut_ptr(),
          len: cap,
        };
        match nowait_preadv(fd.as_raw_fd(), ptr::from_ref(&iov), 1, off) {
          Nowait::Done(n) => {
            file.note_read_miss(false);
            // SAFETY: the kernel filled `n` bytes of the offered capacity, and
            // `n <= cap <= buf_cap`, so the visible prefix stays within the
            // buffer.
            unsafe { buf.set_len(n) };
            return (Ok(n), buf);
          }
          Nowait::Unsupported => file.nowait_off.set(true),
          Nowait::Retry => file.note_read_miss(true),
        }
      }
      OpFuture::new(
        &self.inner,
        ReadAtOp {
          fd,
          fixed_idx,
          off,
          buf,
        },
      )
      .await
    }
  }

  fn file_write_at<'a, B: IoBuf>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let bad_off = off > MAX_OFF;
    async move {
      let (fd, fixed_idx) = match target {
        Ok(pair) => pair,
        Err(err) => return (Err(err), buf),
      };
      if bad_off {
        return (Err(range_error()), buf);
      }
      let len = buf.buf_len().min(MAX_RW_LEN);
      if len != 0 && !file.direct && self.inline_probe {
        if file.write_mode.get() == WriteMode::Probe && !file.nowait_off.get() {
          let iov = IoSliceRaw {
            ptr: buf.buf_ptr(),
            len,
          };
          match nowait_pwritev(fd.as_raw_fd(), ptr::from_ref(&iov), 1, off) {
            Nowait::Done(n) => {
              file.note_nowait(true);
              return (Ok(n), buf);
            }
            Nowait::Unsupported => file.nowait_off.set(true),
            Nowait::Retry => {
              file.note_nowait(false);
            }
          }
        }
        match file.write_mode.get() {
          // The ring submits the entry and waits for its completion.
          WriteMode::Probe | WriteMode::Ring => {}
          // The file system never accepts a buffered write without sleeping, so
          // the call is performed here, exactly as a caller of `std::fs` does,
          // instead of paying a kernel worker hand-off for every entry.
          WriteMode::Inline => {
            let started = Instant::now();
            let res = retry_eintr_size(|| {
              // SAFETY: `buf` owns `len` readable bytes at `buf_ptr`, and
              // `fd` names the open descriptor of this handle.
              unsafe {
                libc::pwrite(
                  fd.as_raw_fd(),
                  buf.buf_ptr().cast(),
                  len,
                  off as libc::off_t,
                )
              }
            });
            file.note_inline_write(started.elapsed(), len);
            return (res, buf);
          }
        }
      }
      OpFuture::new(
        &self.inner,
        WriteAtOp {
          fd,
          fixed_idx,
          off,
          buf,
        },
      )
      .await
    }
  }

  fn file_sync<'a>(
    &'a self,
    file: &'a Self::File,
    mode: SyncMode,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let target = self.file_target(file);
    let flag = match mode {
      // Both levels only promise that the file content reached the device.
      SyncMode::Data | SyncMode::Barrier => IORING_FSYNC_DATASYNC,
      // The strictest level flushes metadata as well.
      SyncMode::Full => 0,
    };
    async move {
      let (fd, fixed_idx) = target?;
      OpFuture::new(
        &self.inner,
        SyncOp {
          fd,
          fixed_idx,
          flag,
        },
      )
      .await
    }
  }

  fn file_set_len<'a>(
    &'a self,
    file: &'a Self::File,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let target = self.file_target(file);
    // The probe decides once whether the kernel knows the asynchronous entry;
    // an older kernel then uses the synchronous call instead of failing.
    let use_uring = self.supports_op(op_code::OP_FTRUNCATE);
    async move {
      let (fd, fixed_idx) = target?;
      if len > MAX_OFF {
        return Err(range_error());
      }
      if use_uring {
        OpFuture::new(&self.inner, FtruncateOp { fd, fixed_idx, len }).await
      } else {
        // The synchronous fallback holds the shared descriptor for the duration
        // of the call, so a close cannot race it.
        ftruncate_blocking(fd.as_raw_fd(), len)
      }
    }
  }

  fn file_alloc<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let target = self.file_target(file);
    let end = off
      .checked_add(len)
      .filter(|&end| off <= MAX_OFF && end <= MAX_OFF);
    async move {
      let (fd, fixed_idx) = target?;
      if end.is_none() {
        return Err(range_error());
      }
      OpFuture::new(
        &self.inner,
        FallocateOp {
          fd,
          fixed_idx,
          // Keeping the size keeps the inode length untouched, so a reservation
          // can never extend a file that the caller did not ask to grow.
          mode: libc::FALLOC_FL_KEEP_SIZE,
          off,
          len,
        },
      )
      .await
    }
  }

  fn file_advise<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
    mode: Advise,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let target = self.file_target(file);
    let advice = match mode {
      Advise::DontNeed => libc::POSIX_FADV_DONTNEED,
      Advise::Sequential => libc::POSIX_FADV_SEQUENTIAL,
      Advise::Random => libc::POSIX_FADV_RANDOM,
    };
    async move {
      let (fd, fixed_idx) = target?;
      if off > MAX_OFF {
        return Err(range_error());
      }
      // A zero length advises `[off, EOF)`, and a range whose end escapes the
      // kernel's signed offset field advises the same tail: one entry covers it
      // instead of looping over an enormous chunk count.
      if len == 0 || off.checked_add(len).is_none_or(|end| end >= MAX_OFF) {
        return OpFuture::new(
          &self.inner,
          FadviseOp {
            fd,
            fixed_idx,
            off,
            len: 0,
            advice,
          },
        )
        .await;
      }
      // The kernel field is 32 bits wide, so a longer range is advised in
      // chunks instead of being narrowed to a wrong (possibly zero) length.
      let mut cur_off = off;
      let mut rem = len;
      while rem > 0 {
        let chunk = rem.min(u64::from(u32::MAX)) as u32;
        OpFuture::new(
          &self.inner,
          FadviseOp {
            fd: Rc::clone(&fd),
            fixed_idx,
            off: cur_off,
            len: chunk,
            advice,
          },
        )
        .await?;
        cur_off = cur_off.saturating_add(u64::from(chunk));
        rem -= u64::from(chunk);
      }
      Ok(())
    }
  }

  fn file_stat<'a>(
    &'a self,
    file: &'a Self::File,
  ) -> impl Future<Output = IoResult<FileStat>> + use<'a> {
    let target = self.file_target(file);
    async move {
      let (fd, _fixed_idx) = target?;
      OpFuture::new(&self.inner, FileStatxOp { fd }).await
    }
  }

  fn file_close<'a>(
    &'a self,
    mut file: Self::File,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    // The handle stops naming the descriptor before the close is submitted, so
    // a later operation cannot reach a number the kernel is releasing.
    let fd_rc = file.detach_fd_rc();
    let async_close = self.supports_op(op_code::OP_CLOSE);
    async move {
      let Some(fd_rc) = fd_rc else {
        return Err(IoError::from(io::Error::new(
          io::ErrorKind::InvalidInput,
          TXT_FILE_CLOSED,
        )));
      };
      // A cancelled request may still hold a clone; its completion then closes
      // the descriptor, so no close entry is submitted here.
      let Some(fd) = Rc::into_inner(fd_rc) else {
        return Ok(());
      };
      if !async_close {
        // Older kernels without `OP_CLOSE` (or probe support) close
        // synchronously and report success.
        drop(fd);
        return Ok(());
      }
      OpFuture::new(&self.inner, CloseOp { fd }).await
    }
  }

  fn fs_stat<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<FileStat>> + use<'a, 'b> {
    let cpath = encode_open_path(&self.inner, path.as_path());
    async move {
      let path = cpath?;
      OpFuture::new(&self.inner, PathStatxOp { path }).await
    }
  }

  fn fs_mkdir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let cpath = encode_open_path(&self.inner, path.as_path());
    async move {
      let path = cpath?;
      OpFuture::new(&self.inner, MkdirOp { path }).await
    }
  }

  async fn fs_mkdir_all(&self, path: PathView<'_>) -> IoResult<()> {
    if path.is_empty() {
      return Ok(());
    }
    match self.fs_mkdir(path).await {
      Ok(()) => Ok(()),
      // An existing entry is fine only when it is the directory the caller
      // asked for; a file in its place is the original error.
      Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
        if self.fs_stat(path).await?.is_dir {
          Ok(())
        } else {
          Err(err)
        }
      }
      // A missing parent is the only other recoverable outcome. The probe walks
      // upwards until it reaches an entry that exists, and only the entries
      // collected below that ancestor are created, so nothing above the
      // requested tree, such as `/` or a read-only parent mount, is written.
      Err(err) if err.kind() == io::ErrorKind::NotFound => {
        let mut missing_li = vec![path.to_owned_path()];
        let mut cur = path.to_owned_path();
        loop {
          let Some(parent) = cur.parent().map(PathOwned::from) else {
            return Err(err);
          };
          // An empty parent means a lone relative component with nothing above
          // it, so the original miss stands.
          if parent.is_empty() {
            return Err(err);
          }
          cur = parent;
          match self.fs_mkdir(cur.as_view()).await {
            Ok(()) => break,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
              if self.fs_stat(cur.as_view()).await?.is_dir {
                break;
              }
              return Err(e);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => missing_li.push(cur.clone()),
            Err(e) => return Err(e),
          }
        }
        // The probe collected the missing entries deepest first; creating them
        // in reverse order restores the parent-before-child sequence.
        for dir in missing_li.into_iter().rev() {
          match self.fs_mkdir(dir.as_view()).await {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
              if !self.fs_stat(dir.as_view()).await?.is_dir {
                return Err(e);
              }
            }
            Err(e) => return Err(e),
          }
        }
        Ok(())
      }
      Err(err) => Err(err),
    }
  }

  fn fs_unlink<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let cpath = encode_open_path(&self.inner, path.as_path());
    async move {
      let path = cpath?;
      OpFuture::new(&self.inner, UnlinkOp { path, flag: 0 }).await
    }
  }

  fn fs_rmdir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let cpath = encode_open_path(&self.inner, path.as_path());
    async move {
      let path = cpath?;
      OpFuture::new(
        &self.inner,
        UnlinkOp {
          path,
          flag: libc::AT_REMOVEDIR,
        },
      )
      .await
    }
  }

  fn fs_rename<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    let csrc = encode_open_path(&self.inner, src.as_path());
    let cdst = encode_open_path(&self.inner, dst.as_path());
    async move {
      let src = csrc?;
      let dst = cdst?;
      OpFuture::new(&self.inner, RenameOp { src, dst }).await
    }
  }

  fn fs_sync_dir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let cpath = encode_open_path(&self.inner, path.as_path());
    let async_close = self.supports_op(op_code::OP_CLOSE);
    async move {
      let path = cpath?;
      let fd = OpFuture::new(
        &self.inner,
        OpenAtOp {
          path,
          flag: libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
          mode: 0,
        },
      )
      .await?;
      let (sync_res, fd) = OpFuture::new(&self.inner, FsyncOwnedOp { fd }).await;
      // The descriptor is released on both outcomes; an fsync failure keeps its
      // own error instead of being masked by the close.
      let close_res = if async_close {
        OpFuture::new(&self.inner, CloseOp { fd }).await
      } else {
        drop(fd);
        Ok(())
      };
      sync_res.and(close_res)
    }
  }

  fn fs_read_dir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<Vec<DirEntry>>> + use<'a, 'b> {
    let path = path.to_path_buf();
    async move {
      let pool = self.fs_pool()?;
      pool
        .run_blocking(move || {
          let mut entry_li = Vec::new();
          for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let ftype = entry.file_type()?;
            entry_li.push(DirEntry {
              name: PathOwned::from(entry.file_name().as_os_str()),
              is_file: ftype.is_file(),
              is_dir: ftype.is_dir(),
            });
          }
          Ok(entry_li)
        })
        .await
    }
  }
}
