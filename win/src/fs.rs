#![cfg(all(target_os = "windows", feature = "fs"))]

//! Windows file-system primitives on an I/O ring and overlapped handles.
//!
//! A Windows 11 kernel can drive positional transfers through its `IoRing`
//! while older kernels, appending handles and every metadata call fall back to
//! ordinary overlapped I/O on the loop's private completion port. Both paths
//! share one slot table, so a cancellation always ends at the completion that
//! releases the buffer and the file handle the kernel may still reference.
//!
//! Calls that can park for a long time, such as opening a path on a network
//! share, resizing a file or listing a directory, run on one lazily started
//! offload thread. A pure network loop therefore owns neither a disk thread nor
//! a ring at all, and the first blocking file call creates the worker that the
//! loop later joins during shutdown.
//!
//! Durability and allocation are expressed through
//! `SetFileInformationByHandle`, because Windows has no `ftruncate`/`fallocate`
//! analogue: `FileEndOfFileInfo` moves the logical length and
//! `FileAllocationInfo` reserves clusters without moving it. The latter sets the
//! allocation size exactly, so the implementation only raises a reservation that
//! is smaller than the requested end and never shrinks one.

use core::{
  hint,
  ops::Deref,
  sync::atomic::{AtomicBool, Ordering},
};
use std::{
  any::Any,
  cell::RefCell,
  fmt, fs,
  future::Future,
  io,
  marker::PhantomData,
  mem::{self, size_of},
  os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
  panic::{AssertUnwindSafe, catch_unwind},
  path::Path,
  pin::Pin,
  ptr,
  rc::{Rc, Weak},
  sync::Arc,
  task::{Context, Poll, Waker},
  thread::{self, JoinHandle},
};

use hio_queue::{RawQueue, SpscSeg, park::Doorbell};
#[cfg(feature = "tcp")]
use hio_trait::SendFileDriver;
use hio_trait::{
  Advise, AuxDrain, BufResult, DirEntry, FileStat, FsDriver, IoBuf, IoBufMut, IoDriver, IoError,
  IoResult, OpenOpt, PathOwned, PathView, RemoteWake, SyncMode,
  text::{TXT_FILE_CLOSED, TXT_FOREIGN_FILE, TXT_NO_ACCESS},
};
use windows_sys::Win32::{
  Foundation::{
    ERROR_HANDLE_EOF, ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, FILETIME, GENERIC_READ,
    GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
  },
  Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CREATE_ALWAYS, CREATE_NEW, CreateDirectoryW, CreateFileW,
    DeleteFileW, FILE_ALLOCATION_INFO, FILE_APPEND_DATA, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO,
    FILE_END_OF_FILE_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_NO_BUFFERING,
    FILE_FLAG_OVERLAPPED, FILE_FLUSH_DATA, FILE_FLUSH_DEFAULT, FILE_GENERIC_READ,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_STANDARD_INFO,
    FILE_WRITE_ATTRIBUTES, FileAllocationInfo, FileBasicInfo, FileEndOfFileInfo, FileStandardInfo,
    FlushFileBuffers, GetFileInformationByHandle, GetFileInformationByHandleEx,
    MOVEFILE_REPLACE_EXISTING, MoveFileExW, OPEN_ALWAYS, OPEN_EXISTING, ReadFile, RemoveDirectoryW,
    SYNCHRONIZE, SetFileCompletionNotificationModes, SetFileInformationByHandle, TRUNCATE_EXISTING,
    WriteFile,
  },
  System::{
    IO::{GetOverlappedResult, OVERLAPPED},
    WindowsProgramming::{FILE_SKIP_COMPLETION_PORT_ON_SUCCESS, FILE_SKIP_SET_EVENT_ON_HANDLE},
  },
};

use crate::{
  iocp::{CancelTarget, DriverInner, OvState, OverlappedFuture, WinDriver, submit_ov_state},
  ioring::{BufRef, FileRef},
  key::SLOT_COMPLETION_KEY,
  raw_guard::{IoBufOwner, RawGuard, guard_new, guard_restore},
  topo::set_eco_qos,
  wake::WinWake,
};

/// Message returned for a path carrying an interior NUL unit.
const TXT_PATH_NUL: &str = "path contains an interior NUL unit";

/// Message returned when creation or truncation is requested without write access.
const TXT_WRITE_REQUIRED: &str = "creating or truncating a file requires write access";

/// Message returned for an append handle that also asks for truncation.
const TXT_APPEND_TRUNCATE: &str = "an append handle cannot be truncated without a new file";

/// Message returned when the offload worker no longer accepts a job.
const TXT_WORKER_STOPPED: &str = "file offload worker stopped";

/// Message recorded when an offload job panicked.
const TXT_OFFLOAD_PANICKED: &str = "file offload worker panicked";

/// Message returned when an offload result has an unexpected type.
const TXT_RESULT_MISMATCH: &str = "file offload result type mismatch";

/// Message returned when the probed ring disappeared before an operation.
const TXT_RING_GONE: &str = "the I/O ring disappeared after it was probed";

/// Largest byte count one positional transfer offers the kernel.
///
/// Both `ReadFile`/`WriteFile` and the ring builders carry a 32-bit count, so a
/// wider buffer is submitted through its representable prefix and the caller
/// sees a short transfer.
pub(crate) const MAX_RW_LEN: usize = u32::MAX as usize;

/// Largest offset the signed file offset field can represent.
pub(crate) const MAX_OFF: u64 = i64::MAX as u64;

/// 100 ns ticks between 1601-01-01 and the Unix epoch.
pub(crate) const UNIX_EPOCH_TICK: i64 = 116_444_736_000_000_000;

/// Length of one `FILETIME` tick in nanoseconds.
pub(crate) const NS_PER_TICK: i128 = 100;

/// Share mode every handle is opened with.
const SHARE_MODE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

/// Completion notification modes of an overlapped file handle.
///
/// An inline success posts no port record, so the submission path reads the
/// transferred count from the overlay directly.
pub(crate) const NOTIFY_MODE: u8 =
  (FILE_SKIP_COMPLETION_PORT_ON_SUCCESS | FILE_SKIP_SET_EVENT_ON_HANDLE) as u8;

/// Slot kind of a positional transfer.
pub(crate) const KIND_FS_RW: u8 = 0x40;

/// Slot kind of a ring flush.
const KIND_FS_FLUSH: u8 = 0x41;

/// Builder flag value of a ring operation.
const RING_FLAG_NONE: u32 = 0;

/// POSIX mode bits of a directory.
const MODE_DIR: u32 = 0o040755;

/// POSIX mode bits of a writable regular file.
const MODE_FILE: u32 = 0o100644;

/// POSIX mode bits of a read-only regular file.
const MODE_FILE_READONLY: u32 = 0o100444;

/// File handle adopted by one loop.
///
/// The handle is shared through an `Rc` because every in-flight operation keeps
/// its own clone: a caller may cancel the future and drop this value while the
/// kernel still reads or writes the file, and the last clone closes the handle
/// only after the completion that releases it. The value is `!Send` because it
/// holds a weak reference to the loop that owns it.
pub struct WinFile {
  /// Handle the loop owns, taken away by a close.
  handle: Option<Rc<OwnedHandle>>,
  /// Whether every write is placed at the current end of the file.
  pub(crate) append: bool,
  /// Whether the handle was opened for unbuffered direct I/O.
  pub(crate) direct: bool,
  /// Whether an inline completion posts no record on the loop's port.
  pub(crate) skip_iocp: bool,
  /// Loop that adopted this handle.
  driver: Weak<RefCell<DriverInner>>,
  /// The value belongs to the thread of the loop that created it.
  _no_send: PhantomData<*mut ()>,
}

impl WinFile {
  /// Wraps one freshly opened handle under the ownership of `driver`.
  #[inline]
  pub(crate) fn new(
    handle: OwnedHandle,
    append: bool,
    direct: bool,
    skip_iocp: bool,
    driver: Weak<RefCell<DriverInner>>,
  ) -> Self {
    Self {
      handle: Some(Rc::new(handle)),
      append,
      direct,
      skip_iocp,
      driver,
      _no_send: PhantomData,
    }
  }

  /// Raw handle, or `INVALID_HANDLE_VALUE` once the handle was closed.
  #[inline]
  pub(crate) fn raw_handle(&self) -> HANDLE {
    self
      .handle
      .as_ref()
      .map_or(INVALID_HANDLE_VALUE, |handle| handle.as_raw_handle())
  }

  /// Whether this handle was adopted by `driver`.
  #[inline]
  fn belongs_to(&self, driver: &Rc<RefCell<DriverInner>>) -> bool {
    ptr::eq(self.driver.as_ptr(), Rc::as_ptr(driver))
  }

  /// Clones the handle this value still owns.
  #[inline]
  fn cloned_handle(&self) -> IoResult<Rc<OwnedHandle>> {
    self
      .handle
      .clone()
      .ok_or_else(|| invalid_input(TXT_FILE_CLOSED))
  }
}

impl AsRawHandle for WinFile {
  #[inline]
  fn as_raw_handle(&self) -> RawHandle {
    self.raw_handle()
  }
}

impl fmt::Debug for WinFile {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.debug_struct("WinFile")
      .field("handle", &self.raw_handle())
      .field("append", &self.append)
      .finish()
  }
}

impl Drop for WinFile {
  /// Every pending operation or offload job holds its own clone, so the handle
  /// closes with the last one instead of under a live kernel request.
  fn drop(&mut self) {
    drop(self.handle.take());
  }
}

/// Builds one invalid-input error for a rejected argument.
#[inline]
pub(crate) fn invalid_input(txt: &'static str) -> IoError {
  IoError::from(io::Error::new(io::ErrorKind::InvalidInput, txt))
}

/// Builds the error the kernel reports for a range outside its offset field.
#[inline]
pub(crate) fn range_error() -> IoError {
  IoError::from(io::Error::from_raw_os_error(ERROR_INVALID_PARAMETER as i32))
}

/// Whether a ring builder rejected the operation for this handle.
///
/// A handle the ring cannot carry still has a working overlapped fallback, so
/// the submission is retried there instead of failing the caller.
#[inline]
fn ring_unsupported(err: &IoError) -> bool {
  err.kind() == io::ErrorKind::Unsupported
    || matches!(
      err.raw_os_error(),
      Some(code) if code == ERROR_INVALID_PARAMETER as i32 || code == ERROR_NOT_SUPPORTED as i32
    )
}

/// UTF-16 units a path keeps on the stack before it moves to the heap.
///
/// `MAX_PATH` is 260 units including the terminator, so every ordinary file
/// name of at most 259 units stays inline and an open, stat or unlink of it
/// allocates nothing for the encoded name.
const WIDE_INLINE_LEN: usize = 260;

/// NUL-terminated UTF-16 form of one path.
///
/// The conversion runs before any future is built, so the path lifetime never
/// reaches the returned value. A name that fits [`WIDE_INLINE_LEN`] units stays
/// inline, because the value travels into the offload job as one argument and a
/// heap buffer would cost an allocation per call for no benefit.
pub(crate) struct WidePath {
  /// Inline storage of a name that fits, terminated by one NUL unit.
  inline: [u16; WIDE_INLINE_LEN],
  /// Length of the path in units, terminator included.
  len: usize,
  /// Heap storage of a name too long for `inline`.
  owned: Option<Box<[u16]>>,
}

impl WidePath {
  /// Encodes `path` with its terminating NUL unit.
  fn new(path: &Path) -> IoResult<Self> {
    Self::from_encoded(path.as_os_str().as_encoded_bytes())
  }

  /// Encodes platform path bytes with their terminating NUL unit.
  ///
  /// Windows stores an `OsStr` as WTF-8, the exact form a [`PathView`] borrows,
  /// so the bytes decode in place and no owned standard path is built.
  fn from_encoded(src: &[u8]) -> IoResult<Self> {
    let mut this = Self {
      inline: [0; WIDE_INLINE_LEN],
      len: 0,
      owned: None,
    };
    let mut i = 0;
    while i < src.len() {
      let (head, tail) = wtf8_pair(src, &mut i)?;
      // The last slot is reserved for the terminator, so a name that fills the
      // whole buffer takes the owned form as well.
      let need = 1 + usize::from(tail.is_some());
      if this.len + need + 1 > WIDE_INLINE_LEN {
        return Self::from_encoded_long(src);
      }
      this.inline[this.len] = head;
      this.len += 1;
      if let Some(unit) = tail {
        this.inline[this.len] = unit;
        this.len += 1;
      }
    }
    this.inline[this.len] = 0;
    this.len += 1;
    Ok(this)
  }

  /// Encodes a byte name that does not fit the inline buffer.
  fn from_encoded_long(src: &[u8]) -> IoResult<Self> {
    let mut wide = Vec::new();
    let mut i = 0;
    while i < src.len() {
      let (head, tail) = wtf8_pair(src, &mut i)?;
      wide.push(head);
      if let Some(unit) = tail {
        wide.push(unit);
      }
    }
    wide.push(0);
    let len = wide.len();
    Ok(Self {
      inline: [0; WIDE_INLINE_LEN],
      len,
      owned: Some(wide.into_boxed_slice()),
    })
  }
}

/// Decodes one WTF-8 code point into its UTF-16 unit pair.
///
/// A malformed or truncated sequence becomes U+FFFD, matching the decoding a
/// byte path performs before it is turned into a standard path, and an interior
/// NUL is rejected because a Windows path ends at its first NUL.
#[inline]
fn wtf8_pair(src: &[u8], i: &mut usize) -> IoResult<(u16, Option<u16>)> {
  let b0 = src[*i];
  let continuation = |j: usize| src.get(j).map(|b| u32::from(b & 0x3F));
  let (code, step) = if b0 < 0x80 {
    (u32::from(b0), 1)
  } else if b0 & 0xE0 == 0xC0 {
    match continuation(*i + 1) {
      Some(b1) if b0 & 0x1E != 0 => ((u32::from(b0 & 0x1F) << 6) | b1, 2),
      _ => (0xFFFD, 1),
    }
  } else if b0 & 0xF0 == 0xE0 {
    match (continuation(*i + 1), continuation(*i + 2)) {
      (Some(b1), Some(b2)) => ((u32::from(b0 & 0x0F) << 12) | (b1 << 6) | b2, 3),
      _ => (0xFFFD, 1),
    }
  } else if b0 & 0xF8 == 0xF0 {
    match (
      continuation(*i + 1),
      continuation(*i + 2),
      continuation(*i + 3),
    ) {
      (Some(b1), Some(b2), Some(b3)) => (
        (u32::from(b0 & 0x07) << 18) | (b1 << 12) | (b2 << 6) | b3,
        4,
      ),
      _ => (0xFFFD, 1),
    }
  } else {
    (0xFFFD, 1)
  };
  *i += step;
  if code == 0 {
    return Err(invalid_input(TXT_PATH_NUL));
  }
  if code <= 0xFFFF {
    Ok((code as u16, None))
  } else {
    let value = code - 0x1_0000;
    Ok((
      0xD800 | (value >> 10) as u16,
      Some(0xDC00 | (value & 0x3FF) as u16),
    ))
  }
}

impl Deref for WidePath {
  type Target = [u16];

  #[inline]
  fn deref(&self) -> &[u16] {
    match &self.owned {
      Some(wide) => &wide[..self.len],
      None => &self.inline[..self.len],
    }
  }
}

/// Encodes `path` as a NUL-terminated UTF-16 value the offload worker can own.
pub(crate) fn path_to_wide(path: &Path) -> IoResult<WidePath> {
  WidePath::new(path)
}

/// Encodes a borrowed byte path without copying it into a `PathBuf`.
///
/// A [`PathView`] already holds the WTF-8 bytes Windows uses, so the encoding
/// stays on the stack for every name that fits [`WIDE_INLINE_LEN`].
pub(crate) fn path_view_to_wide(path: PathView<'_>) -> IoResult<WidePath> {
  WidePath::from_encoded(path.as_bytes())
}

/// Converts one 100 ns tick count since 1601 to signed nanoseconds.
#[inline]
pub(crate) fn tick_to_ns(tick: i64) -> i64 {
  let ns = (i128::from(tick) - i128::from(UNIX_EPOCH_TICK)) * NS_PER_TICK;
  ns.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
}

/// Converts one `FILETIME` value to signed nanoseconds.
#[inline]
fn filetime_to_ns(time: &FILETIME) -> i64 {
  let tick = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
  tick_to_ns(i64::try_from(tick).unwrap_or(i64::MAX))
}

/// Reads the metadata of an open handle.
fn stat_handle(handle: HANDLE) -> IoResult<FileStat> {
  // SAFETY: `info` is a plain-old-data out-parameter that the successful call
  // below fills completely.
  let mut info = unsafe { mem::zeroed::<BY_HANDLE_FILE_INFORMATION>() };
  // SAFETY: `handle` is a live handle kept open by the caller or the offload
  // payload, and `info` is one writable record for the duration of the call.
  if unsafe { GetFileInformationByHandle(handle, &raw mut info) } == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // SAFETY: `basic` is a plain-old-data out-parameter that the successful call
  // below fills completely.
  let mut basic = unsafe { mem::zeroed::<FILE_BASIC_INFO>() };
  // SAFETY: `handle` is still live and `basic` is one writable record for the
  // duration of the call.
  let have_basic = unsafe {
    GetFileInformationByHandleEx(
      handle,
      FileBasicInfo,
      ptr::from_mut(&mut basic).cast(),
      size_of::<FILE_BASIC_INFO>() as u32,
    )
  } != 0;
  // A handle that refuses the newer query keeps the write time as the closest
  // available change time instead of failing the whole metadata request.
  let change_ns = if have_basic {
    tick_to_ns(basic.ChangeTime)
  } else {
    filetime_to_ns(&info.ftLastWriteTime)
  };
  let file_attr = info.dwFileAttributes;
  let is_dir = file_attr & FILE_ATTRIBUTE_DIRECTORY != 0;
  let readonly = file_attr & FILE_ATTRIBUTE_READONLY != 0;
  let mode = if is_dir {
    MODE_DIR
  } else if readonly {
    MODE_FILE_READONLY
  } else {
    MODE_FILE
  };
  // A file system without creation times reports an all-zero `FILETIME`, which
  // never names a real instant and is reported as unavailable.
  let creation_tick = (u64::from(info.ftCreationTime.dwHighDateTime) << 32)
    | u64::from(info.ftCreationTime.dwLowDateTime);
  Ok(FileStat {
    size: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow),
    is_file: !is_dir && file_attr & FILE_ATTRIBUTE_REPARSE_POINT == 0,
    is_dir,
    mtime_ns: filetime_to_ns(&info.ftLastWriteTime),
    birthtime_ns: (creation_tick != 0).then(|| filetime_to_ns(&info.ftCreationTime)),
    atime_ns: filetime_to_ns(&info.ftLastAccessTime),
    ctime_ns: change_ns,
    ino: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
    mode,
    nlink: u64::from(info.nNumberOfLinks),
  })
}

/// Access, disposition and attribute values of one `CreateFileW` call.
struct OpenParam {
  /// Requested access rights.
  access: u32,
  /// Creation disposition.
  disposition: u32,
  /// Flags and attributes of the new handle.
  file_attr: u32,
}

/// Validates `opt` and maps it onto `CreateFileW` arguments.
///
/// The access and disposition rules match `std::fs::OpenOptions`, so a caller
/// moving an open from the standard library keeps its validation behaviour.
fn open_param(opt: OpenOpt) -> IoResult<OpenParam> {
  let access = match (opt.read, opt.write, opt.append) {
    (true, false, false) => GENERIC_READ,
    (false, true, false) => GENERIC_WRITE,
    (true, true, false) => GENERIC_READ | GENERIC_WRITE,
    // An appending handle must carry `FILE_APPEND_DATA`; a plain write right
    // would let a positional write overwrite the file.
    (true, _, true) => FILE_APPEND_DATA | FILE_GENERIC_READ,
    (false, _, true) => FILE_APPEND_DATA | FILE_WRITE_ATTRIBUTES | SYNCHRONIZE,
    (false, false, false) => return Err(invalid_input(TXT_NO_ACCESS)),
  };
  match (opt.write, opt.append) {
    (true, false) => {}
    (false, false) if opt.truncate || opt.create || opt.create_new => {
      return Err(invalid_input(TXT_WRITE_REQUIRED));
    }
    (_, true) if opt.truncate && !opt.create_new => {
      return Err(invalid_input(TXT_APPEND_TRUNCATE));
    }
    _ => {}
  }
  let disposition = match (opt.create, opt.truncate, opt.create_new) {
    (_, _, true) => CREATE_NEW,
    (false, false, false) => OPEN_EXISTING,
    (true, false, false) => OPEN_ALWAYS,
    (false, true, false) => TRUNCATE_EXISTING,
    (true, true, false) => CREATE_ALWAYS,
  };
  let mut file_attr = FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OVERLAPPED;
  // `FILE_FLAG_NO_BUFFERING` requires sector-aligned buffers and offsets, so it
  // is only set for the explicit direct request; a bare cache hint keeps the
  // ordinary buffered path.
  if opt.direct {
    file_attr |= FILE_FLAG_NO_BUFFERING;
  }
  Ok(OpenParam {
    access,
    disposition,
    file_attr,
  })
}

/// Opens one path synchronously and wraps the result in an owned handle.
fn open_handle(
  wide: &[u16],
  access: u32,
  disposition: u32,
  file_attr: u32,
) -> IoResult<OwnedHandle> {
  // SAFETY: `wide` owns a NUL-terminated buffer alive for the call, both
  // optional pointers are null, and a success is a fresh handle owned here.
  let raw = unsafe {
    CreateFileW(
      wide.as_ptr(),
      access,
      SHARE_MODE,
      ptr::null(),
      disposition,
      file_attr,
      ptr::null_mut(),
    )
  };
  if raw == INVALID_HANDLE_VALUE {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // SAFETY: the fresh handle is owned by this value exclusively.
  Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

/// Reads the metadata of a path without opening it as a file.
fn stat_path(wide: &[u16]) -> IoResult<FileStat> {
  // A zero access mask with backup semantics opens files and directories alike
  // for attribute queries and never requires read permission on the content.
  let owned = open_handle(wide, 0, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS)?;
  stat_handle(owned.as_raw_handle())
}

/// Creates one directory.
fn mkdir_wide(wide: &[u16]) -> IoResult<()> {
  // SAFETY: `wide` owns a NUL-terminated buffer alive for the call and the
  // default security descriptor is requested with a null pointer.
  if unsafe { CreateDirectoryW(wide.as_ptr(), ptr::null()) } == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Removes one file.
fn unlink_wide(wide: &[u16]) -> IoResult<()> {
  // SAFETY: `wide` owns a NUL-terminated buffer alive for the call.
  if unsafe { DeleteFileW(wide.as_ptr()) } == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Removes one empty directory.
fn rmdir_wide(wide: &[u16]) -> IoResult<()> {
  // SAFETY: `wide` owns a NUL-terminated buffer alive for the call.
  if unsafe { RemoveDirectoryW(wide.as_ptr()) } == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Renames one entry, replacing an existing target.
fn rename_wide(src: &[u16], dst: &[u16]) -> IoResult<()> {
  // SAFETY: both buffers own NUL-terminated paths alive for the call.
  if unsafe { MoveFileExW(src.as_ptr(), dst.as_ptr(), MOVEFILE_REPLACE_EXISTING) } == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Flushes one directory entry table.
///
/// `FlushFileBuffers` only accepts a writable handle, so the directory is
/// reopened with `GENERIC_WRITE` and backup semantics; a directory the caller
/// may not write reports the access failure instead of pretending the entry
/// reached the device.
fn sync_dir_wide(wide: &[u16]) -> IoResult<()> {
  let owned = open_handle(
    wide,
    GENERIC_WRITE,
    OPEN_EXISTING,
    FILE_FLAG_BACKUP_SEMANTICS,
  )?;
  // SAFETY: `owned` is a live writable handle for the whole call.
  if unsafe { FlushFileBuffers(owned.as_raw_handle()) } == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Lists one directory into portable entries.
fn read_dir_entry_li(path: &Path) -> IoResult<Vec<DirEntry>> {
  let mut entry_li = Vec::new();
  for entry in fs::read_dir(path)? {
    let entry = entry?;
    let file_type = entry.file_type()?;
    entry_li.push(DirEntry {
      name: PathOwned::from(entry.file_name().as_os_str()),
      is_file: file_type.is_file(),
      is_dir: file_type.is_dir(),
    });
  }
  Ok(entry_li)
}

/// Flushes one file handle through the device write cache.
fn sync_handle(handle: HANDLE) -> IoResult<()> {
  // SAFETY: the handle is kept open by the payload of the offload job for the
  // whole call and `FlushFileBuffers` reads no other argument.
  if unsafe { FlushFileBuffers(handle) } == 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Reserves storage up to `end` without moving the logical length.
///
/// `FileAllocationInfo` sets the allocation size exactly, so the query below
/// protects a reservation that already outgrew `end` from being shrunk by a
/// later, smaller request.
fn alloc_handle(handle: HANDLE, end: u64) -> IoResult<()> {
  // SAFETY: `standard` is a plain-old-data out-parameter that the successful
  // call below fills completely.
  let mut standard = unsafe { mem::zeroed::<FILE_STANDARD_INFO>() };
  // SAFETY: `handle` is kept open by the payload and `standard` is one writable
  // record for the duration of the call.
  if unsafe {
    GetFileInformationByHandleEx(
      handle,
      FileStandardInfo,
      ptr::from_mut(&mut standard).cast(),
      size_of::<FILE_STANDARD_INFO>() as u32,
    )
  } == 0
  {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  if end <= u64::try_from(standard.AllocationSize).unwrap_or(0) {
    return Ok(());
  }
  // `end` was narrowed to the signed field before the job was submitted.
  let alloc = FILE_ALLOCATION_INFO {
    AllocationSize: end as i64,
  };
  // SAFETY: `handle` is kept open by the payload and `alloc` is one initialized
  // record the call only reads.
  if unsafe {
    SetFileInformationByHandle(
      handle,
      FileAllocationInfo,
      ptr::from_ref(&alloc).cast(),
      size_of::<FILE_ALLOCATION_INFO>() as u32,
    )
  } == 0
  {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Moves the logical end of `handle` to `len`.
fn set_len_handle(handle: HANDLE, len: u64) -> IoResult<()> {
  // `len` was narrowed to the signed field before the job was submitted.
  let info = FILE_END_OF_FILE_INFO {
    EndOfFile: len as i64,
  };
  // SAFETY: `handle` is kept open by the payload and `info` is one initialized
  // record the call only reads.
  if unsafe {
    SetFileInformationByHandle(
      handle,
      FileEndOfFileInfo,
      ptr::from_ref(&info).cast(),
      size_of::<FILE_END_OF_FILE_INFO>() as u32,
    )
  } == 0
  {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  Ok(())
}

/// Raw handle value the offload worker may touch while the payload keeps it open.
///
/// The owning `Rc<OwnedHandle>` stays on the loop thread as the job payload, so
/// only the bare value crosses to the worker and only for the duration of the
/// job.
#[derive(Clone, Copy)]
pub(crate) struct OffloadHandle(HANDLE);

// SAFETY: the value only reaches the offload worker, and every job that carries
// it also travels with a payload holding the owning handle open until the job
// completes or its orphan drops.
unsafe impl Send for OffloadHandle {}

impl OffloadHandle {
  /// Raw handle value of `handle`'s owner.
  #[inline]
  pub(crate) fn new(handle: &Rc<OwnedHandle>) -> Self {
    Self(handle.as_raw_handle())
  }

  /// Raw handle value handed to the worker.
  #[inline]
  pub(crate) fn raw(self) -> HANDLE {
    self.0
  }
}

/// Result one offload job produced on the worker.
type JobOutcome = Result<Box<dyn Any + Send>, IoError>;

/// Worker-side body of one offload job.
type JobRun = Box<dyn FnOnce() -> JobOutcome + Send>;

/// One job handed to the offload worker.
struct OffloadJob {
  /// Slot the completion belongs to.
  id: usize,
  /// Work the worker runs.
  run: JobRun,
}

/// One finished job waiting for the loop to harvest it.
struct OffloadDone {
  /// Slot the completion belongs to.
  id: usize,
  /// Outcome the worker produced.
  outcome: JobOutcome,
}

/// Result and waker of one slot, written by the loop and read by its future.
struct SlotState {
  /// Outcome once the worker reported it.
  outcome: Option<JobOutcome>,
  /// Task waiting for the outcome.
  waker: Option<Waker>,
}

impl SlotState {
  /// Creates a slot without an outcome or a waiter.
  #[inline]
  fn new() -> Self {
    Self {
      outcome: None,
      waker: None,
    }
  }
}

/// Loop-side state of the offload worker.
struct OffloadState {
  /// Slot of each identifier, empty while the identifier is free.
  slot_li: Vec<Option<Rc<RefCell<SlotState>>>>,
  /// Free identifiers ready for reuse.
  free_li: Vec<usize>,
  /// Payload of each cancelled future, kept alive until its completion.
  orphan_li: Vec<Option<Box<dyn Any>>>,
  /// Slots currently owned by a caller.
  live_cnt: usize,
  /// Payloads waiting for a completion.
  orphan_cnt: usize,
  /// Waker list of the last harvest, reused by the next one.
  waker_buf: Vec<Waker>,
  /// Payload list of the last harvest, reused by the next one.
  release_buf: Vec<Box<dyn Any>>,
}

impl OffloadState {
  /// Creates the empty loop-side state.
  #[inline]
  fn new() -> Self {
    Self {
      slot_li: Vec::new(),
      free_li: Vec::new(),
      orphan_li: Vec::new(),
      live_cnt: 0,
      orphan_cnt: 0,
      waker_buf: Vec::new(),
      release_buf: Vec::new(),
    }
  }
}

/// Unbounded lock-free job queue shared with the offload worker via `hio_queue`.
struct JobPipe {
  queue: SpscSeg<OffloadJob>,
  bell: Doorbell,
  closed: AtomicBool,
}

impl JobPipe {
  fn new() -> Self {
    Self {
      queue: SpscSeg::new(),
      bell: Doorbell::new(),
      closed: AtomicBool::new(false),
    }
  }

  #[inline]
  fn push(&self, job: OffloadJob) {
    self.queue.push(job);
    self.bell.ring();
  }

  fn close(&self) {
    self.closed.store(true, Ordering::Release);
    self.bell.ring();
  }

  fn pop_wait(&self) -> Option<OffloadJob> {
    loop {
      if let Some(job) = self.queue.try_pop() {
        return Some(job);
      }
      if self.closed.load(Ordering::Acquire) {
        return self.queue.try_pop();
      }
      self.bell.arm();
      if let Some(job) = self.queue.try_pop() {
        self.bell.disarm();
        return Some(job);
      }
      if self.closed.load(Ordering::Acquire) {
        self.bell.disarm();
        return self.queue.try_pop();
      }
      self.bell.wait_if_armed();
      self.bell.disarm();
    }
  }
}

/// Lazily started single-thread worker that runs blocking file calls.
///
/// The loop owns every slot and every payload; the worker only receives a boxed
/// closure and returns its outcome through lock-free `hio_queue::SpscSeg`
/// queues, so no standard mutex or channel sits on the path.
pub(crate) struct FsOffload {
  /// Jobs the loop hands to the worker.
  job_pipe: Option<Arc<JobPipe>>,
  /// Outcomes the worker reports back to the loop.
  done_rx: Arc<SpscSeg<OffloadDone>>,
  /// Slots and payloads owned by the loop.
  state: RefCell<OffloadState>,
  /// Worker thread, joined before the loop state is released.
  worker: Option<JoinHandle<()>>,
}

impl FsOffload {
  /// Starts the worker thread and returns the loop-side handle.
  fn start(wake: WinWake) -> IoResult<Rc<Self>> {
    let job_pipe = Arc::new(JobPipe::new());
    let done_rx = Arc::new(SpscSeg::<OffloadDone>::new());
    let job_worker = Arc::clone(&job_pipe);
    let done_tx = Arc::clone(&done_rx);
    let worker = thread::Builder::new()
      .name("hio-win-fs".into())
      .spawn(move || {
        // The file worker trades throughput for power so it never competes
        // with the event loop for a performance core.
        let _ = set_eco_qos();
        worker_loop(&job_worker, &done_tx, &wake)
      })?;
    Ok(Rc::new(Self {
      job_pipe: Some(job_pipe),
      done_rx,
      state: RefCell::new(OffloadState::new()),
      worker: Some(worker),
    }))
  }

  /// Reserves one slot and reports its identifier and shared state.
  fn alloc_slot(&self) -> (usize, Rc<RefCell<SlotState>>) {
    let mut state = self.state.borrow_mut();
    let id = match state.free_li.pop() {
      Some(id) => id,
      None => {
        state.slot_li.push(None);
        state.orphan_li.push(None);
        state.slot_li.len() - 1
      }
    };
    let slot = Rc::new(RefCell::new(SlotState::new()));
    state.slot_li[id] = Some(Rc::clone(&slot));
    state.live_cnt += 1;
    (id, slot)
  }

  /// Returns `id` to the free list once its completion was harvested.
  fn release_slot(&self, id: usize) {
    let mut state = self.state.borrow_mut();
    let Some(entry) = state.slot_li.get_mut(id) else {
      return;
    };
    if entry.take().is_some() {
      state.live_cnt -= 1;
      state.free_li.push(id);
    }
  }

  /// Parks the payload of a cancelled future until its completion arrives.
  fn park_orphan<O: 'static>(&self, id: usize, owner: O) {
    let mut state = self.state.borrow_mut();
    if state.orphan_li.len() <= id {
      state.orphan_li.resize_with(id + 1, || None);
    }
    if state.orphan_li[id].is_none() {
      state.orphan_cnt += 1;
    }
    state.orphan_li[id] = Some(Box::new(owner));
  }

  /// Hands one job to the worker and returns its future.
  fn run<O: 'static, T: Send + 'static>(
    self: &Rc<Self>,
    owner: O,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> OffloadFuture<T, O> {
    let (id, slot) = self.alloc_slot();
    let run: JobRun = Box::new(move || f().map(|value| Box::new(value) as Box<dyn Any + Send>));
    if let Err(err) = self.send(OffloadJob { id, run }) {
      // The worker is already gone; the caller still observes the failure
      // through the normal slot and the identifier is released right here.
      slot.borrow_mut().outcome = Some(Err(err));
      self.release_slot(id);
    }
    OffloadFuture {
      offload: Rc::clone(self),
      id,
      slot: Some(slot),
      owner: Some(owner),
      _result: PhantomData,
    }
  }

  /// Runs `f` on the worker while `owner` keeps its resources alive.
  pub(crate) async fn run_blocking_with<O: 'static, T: Send + 'static>(
    self: &Rc<Self>,
    owner: O,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> (IoResult<T>, O) {
    self.run(owner, f).await
  }

  /// Runs `f` on the worker and awaits its result.
  pub(crate) async fn run_blocking<T: Send + 'static>(
    self: &Rc<Self>,
    f: impl FnOnce() -> IoResult<T> + Send + 'static,
  ) -> IoResult<T> {
    self.run((), f).await.0
  }

  /// Sends one job to the worker.
  #[inline]
  fn send(&self, job: OffloadJob) -> IoResult<()> {
    let pipe = self
      .job_pipe
      .as_ref()
      .ok_or_else(|| io::Error::other(TXT_WORKER_STOPPED))?;
    if pipe.closed.load(Ordering::Acquire) {
      return Err(IoError::from(io::Error::other(TXT_WORKER_STOPPED)));
    }
    pipe.push(job);
    Ok(())
  }

  /// Slots currently owned by a caller.
  #[inline]
  fn pending_cnt(&self) -> usize {
    self.state.borrow().live_cnt
  }

  /// Payloads of cancelled futures still waiting for their completion.
  #[inline]
  fn orphan_cnt(&self) -> usize {
    self.state.borrow().orphan_cnt
  }
}

impl Drop for FsOffload {
  fn drop(&mut self) {
    // Closing the job pipe wakes the worker so it finishes any queued job and
    // exits; the join then runs on this thread before any slot is released.
    if let Some(pipe) = self.job_pipe.take() {
      pipe.close();
    }
    if let Some(worker) = self.worker.take() {
      let _ = worker.join();
    }
  }
}

impl AuxDrain for FsOffload {
  fn drain(&self) -> usize {
    // Payloads and wakers leave the state borrow before they are touched: a
    // payload destructor may call back into the driver. Both lists come out of
    // the state instead of being allocated per drain, so a turn that harvests
    // nothing moves two empty vectors and a busy loop reuses the capacity it
    // already grew.
    let (mut release_li, mut waker_li, done_cnt) = {
      let mut state = self.state.borrow_mut();
      let mut release_li = mem::take(&mut state.release_buf);
      let mut waker_li = mem::take(&mut state.waker_buf);
      let mut done_cnt = 0;
      while let Some(done) = self.done_rx.try_pop() {
        done_cnt += 1;
        let Some(slot) = state.slot_li.get_mut(done.id).and_then(Option::take) else {
          continue;
        };
        let waker = {
          let mut slot = slot.borrow_mut();
          slot.outcome = Some(done.outcome);
          slot.waker.take()
        };
        if let Some(waker) = waker {
          waker_li.push(waker);
        }
        state.live_cnt -= 1;
        state.free_li.push(done.id);
        if let Some(orphan) = state.orphan_li.get_mut(done.id).and_then(Option::take) {
          state.orphan_cnt -= 1;
          release_li.push(orphan);
        }
      }
      (release_li, waker_li, done_cnt)
    };
    // Dropping the list releases every payload, which may re-enter the driver.
    release_li.clear();
    // An empty harvest wakes nothing, so an idle turn costs one empty loop.
    for waker in waker_li.drain(..) {
      waker.wake();
    }
    // A destructor or waker may have drained re-entrantly and installed its own
    // buffers, so an emptied slot is the only one this turn refills.
    let mut state = self.state.borrow_mut();
    if state.release_buf.capacity() == 0 {
      state.release_buf = release_li;
    }
    if state.waker_buf.capacity() == 0 {
      state.waker_buf = waker_li;
    }
    done_cnt
  }
}

/// Polls the job queue this many times before the worker parks.
///
/// A caller that opens one file and immediately issues another hands the second
/// job over within a few hundred nanoseconds, so a short spin keeps the worker
/// from arming and disarming its doorbell once per job.
const JOB_SPIN_CNT: u32 = 64;

/// Takes a queued job, spinning briefly so a burst never parks the worker
/// between two submissions.
fn spin_job(job_pipe: &JobPipe) -> Option<OffloadJob> {
  for _ in 0..JOB_SPIN_CNT {
    if let Some(job) = job_pipe.queue.try_pop() {
      return Some(job);
    }
    if job_pipe.closed.load(Ordering::Acquire) {
      return job_pipe.queue.try_pop();
    }
    hint::spin_loop();
  }
  None
}

/// Runs one job on the worker and reports its outcome.
fn worker_loop(job_pipe: &JobPipe, done_tx: &SpscSeg<OffloadDone>, wake: &WinWake) {
  loop {
    let job = match spin_job(job_pipe) {
      Some(job) => Some(job),
      None => job_pipe.pop_wait(),
    };
    let Some(job) = job else {
      return;
    };
    // A panicking operation must still report a completion, otherwise its slot
    // and payload would never be released.
    let outcome = match catch_unwind(AssertUnwindSafe(job.run)) {
      Ok(outcome) => outcome,
      Err(_) => Err(IoError::from(io::Error::other(TXT_OFFLOAD_PANICKED))),
    };
    done_tx.push(OffloadDone {
      id: job.id,
      outcome,
    });
    let _ = wake.wake();
  }
}

/// Future of one offload job.
///
/// The payload travels with the future and, when the future is dropped before
/// the completion, with the orphan entry that the loop releases afterwards, so
/// a file handle or path the job needs stays alive across a cancellation.
#[must_use = "dropping the future leaves the job running to completion"]
struct OffloadFuture<T: 'static, O: 'static> {
  /// Worker the slot belongs to.
  offload: Rc<FsOffload>,
  /// Identifier of the reserved slot.
  id: usize,
  /// Slot the completion is written into, or `None` once it was handed back.
  slot: Option<Rc<RefCell<SlotState>>>,
  /// Payload the caller keeps alive until the job completes.
  owner: Option<O>,
  /// Result type rebuilt from the type-erased outcome.
  _result: PhantomData<fn() -> T>,
}

// The future never pins its payload, so the whole value may move even after it
// was pinned.
impl<T: 'static, O: 'static> Unpin for OffloadFuture<T, O> {}

impl<T: 'static, O: 'static> Future for OffloadFuture<T, O> {
  type Output = (IoResult<T>, O);

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let slot = this
      .slot
      .as_ref()
      .expect("an offload future is not polled after it completed");
    let outcome = {
      let mut state = slot.borrow_mut();
      match state.outcome.take() {
        Some(outcome) => outcome,
        None => {
          state.waker = Some(cx.waker().clone());
          return Poll::Pending;
        }
      }
    };
    this.slot = None;
    let owner = this
      .owner
      .take()
      .expect("an offload payload is handed back exactly once");
    let result = outcome.and_then(|value| {
      value
        .downcast::<T>()
        .map(|boxed| *boxed)
        .map_err(|_| IoError::from(io::Error::other(TXT_RESULT_MISMATCH)))
    });
    Poll::Ready((result, owner))
  }
}

impl<T: 'static, O: 'static> Drop for OffloadFuture<T, O> {
  fn drop(&mut self) {
    let Some(slot) = self.slot.take() else {
      return;
    };
    let pending = {
      let mut state = slot.borrow_mut();
      state.waker = None;
      state.outcome.is_none()
    };
    if pending && let Some(owner) = self.owner.take() {
      // The worker still holds the job, so the payload waits beside the slot
      // until the completion drain releases it on this thread.
      self.offload.park_orphan(self.id, owner);
    }
    // An outcome that already arrived drops with the slot; its registry entry
    // was released by the same drain that wrote it.
  }
}

/// Restores a destination buffer and applies the bytes the kernel produced.
fn finish_read<B: IoBufMut>(res: IoResult<usize>, guard: RawGuard<B::Raw>) -> BufResult<usize, B> {
  let mut buf = guard_restore::<IoBufOwner<B>>(guard);
  let got = match res {
    Ok(got) => got,
    // A read that starts at or past the end reports end-of-file instead of a
    // zero byte count.
    Err(err) if err.raw_os_error() == Some(ERROR_HANDLE_EOF as i32) => 0,
    Err(err) => return (Err(err), buf),
  };
  // SAFETY: the kernel initialized exactly `got` bytes of the offered
  // capacity, and `got` never exceeds it.
  unsafe { buf.set_len(got) };
  (Ok(got), buf)
}

/// Restores a source buffer after its transfer.
#[inline]
fn finish_write<B: IoBuf>(res: IoResult<usize>, guard: RawGuard<B::Raw>) -> BufResult<usize, B> {
  (res, guard_restore::<IoBufOwner<B>>(guard))
}

/// Byte count of a request that completed inside the submission call.
///
/// A skip-mode handle posts no port record for an inline success, so the count
/// is read from the overlay's status block. A synchronous out-parameter that
/// already carries the value is preferred, and a zero count on a non-empty
/// request is settled through the documented query instead of being mistaken
/// for an empty transfer.
fn inline_cnt(handle: HANDLE, ov: *mut OVERLAPPED, len: u32, sync_cnt: u32) -> IoResult<usize> {
  let mut cnt = sync_cnt;
  if cnt == 0 && len != 0 {
    // SAFETY: the operation completed inline, so `ov` holds the status block the
    // kernel wrote and reading it touches no other slot.
    cnt = unsafe { (*ov).InternalHigh as u32 };
  }
  if cnt == 0 && len != 0 {
    // SAFETY: the operation completed inline, `ov` is its live overlay, and a
    // zero wait only reads the status already recorded there.
    if unsafe { GetOverlappedResult(handle, ov.cast_const(), &raw mut cnt, 0) } == 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
  }
  Ok(cnt as usize)
}

/// One overlapped file submission.
///
/// The target, the slot offset and the requested length travel together, so a
/// submission names them once instead of through four positional arguments.
pub(crate) struct FileOv {
  /// File handle the kernel reads or writes.
  pub(crate) handle: HANDLE,
  /// Offset stored in the inline overlay, or `u64::MAX` for an append.
  pub(crate) slot_off: u64,
  /// Byte count requested.
  pub(crate) len: u32,
  /// Whether an inline success posts no completion record.
  pub(crate) skip_iocp: bool,
}

/// Submits one overlapped file request and awaits its completion.
///
/// `call` performs the kernel request with the inline overlay of a freshly
/// allocated slot and reports the synchronous byte count on success. A
/// skip-mode handle posts no record for an inline success, so that path frees
/// the slot here and reads the count from the overlay instead of losing it.
/// `payload` keeps every kernel-visible allocation alive across a cancellation.
pub(crate) async fn submit_file_ov<P: 'static>(
  driver: &WinDriver,
  req: FileOv,
  payload: P,
  call: impl FnOnce(*mut OVERLAPPED) -> IoResult<u32>,
) -> (IoResult<usize>, P) {
  let FileOv {
    handle,
    slot_off,
    len,
    skip_iocp,
  } = req;
  let (key, ov) = driver.alloc_slot_with_off(KIND_FS_RW, 0, slot_off);
  let state = match call(ov) {
    Ok(sync_cnt) => {
      if skip_iocp {
        let res = inline_cnt(handle, ov, len, sync_cnt);
        driver.free_slot(key);
        return (res, payload);
      }
      // A non-skip handle still receives the record of an inline success, and
      // that completion carries the authoritative byte count.
      submit_ov_state(driver, key, Ok(0), false)
    }
    Err(err) => submit_ov_state(driver, key, Err(err), false),
  };
  OverlappedFuture::new(driver, CancelTarget::Overlapped(handle), state, payload).await
}

/// One positional transfer offered to the completion port.
struct OvRw {
  /// Data address handed to the kernel.
  ptr: *mut u8,
  /// Byte count requested.
  len: usize,
  /// Absolute file offset; an appending write ignores it.
  off: u64,
  /// Whether every write is placed at the current end of the file.
  append: bool,
  /// Whether this is a read rather than a write.
  is_read: bool,
}

/// Submits one guarded positional transfer and awaits its completion.
///
/// The guard travels in the payload, so a cancelled future keeps the buffer
/// alive until the completion that releases it.
async fn guarded_rw_at<B: IoBuf>(
  driver: &WinDriver,
  file_rc: Rc<OwnedHandle>,
  guard: RawGuard<B::Raw>,
  io: OvRw,
  skip_iocp: bool,
) -> (IoResult<usize>, RawGuard<B::Raw>) {
  let handle = file_rc.as_raw_handle();
  let slot_off = if io.append { u64::MAX } else { io.off };
  let len = io.len.min(MAX_RW_LEN) as u32;
  let ptr = io.ptr;
  let is_read = io.is_read;
  let (res, (guard, _rc)) = submit_file_ov(
    driver,
    FileOv {
      handle,
      slot_off,
      len,
      skip_iocp,
    },
    (guard, file_rc),
    |ov| {
      let mut got = 0u32;
      // SAFETY: `ptr` names `len` bytes kept alive by the guard in the payload,
      // `got` is one writable count, and `ov` is the overlay of the slot just
      // allocated.
      let ok = if is_read {
        // SAFETY: the block above names the writable buffer and count.
        unsafe { ReadFile(handle, ptr, len, &raw mut got, ov) }
      } else {
        // SAFETY: the block above names the readable buffer and count.
        unsafe { WriteFile(handle, ptr.cast_const(), len, &raw mut got, ov) }
      };
      if ok != 0 {
        Ok(got)
      } else {
        Err(IoError::from(io::Error::last_os_error()))
      }
    },
  )
  .await;
  (res, guard)
}

/// Reads through the completion-port fallback.
async fn read_ov_at<B: IoBufMut + 'static>(
  driver: &WinDriver,
  file_rc: Rc<OwnedHandle>,
  buf: B,
  off: u64,
  len: usize,
  skip_iocp: bool,
) -> BufResult<usize, B> {
  let (raw, ptr, _cap) = buf.into_raw_mut();
  let guard = guard_new::<IoBufOwner<B>>(raw);
  let io = OvRw {
    ptr,
    len,
    off,
    append: false,
    is_read: true,
  };
  let (res, guard) = guarded_rw_at::<B>(driver, file_rc, guard, io, skip_iocp).await;
  finish_read(res, guard)
}

/// One positional write offered to the completion port.
#[derive(Clone, Copy)]
struct OvWrite {
  /// Absolute file offset; an appending write ignores it.
  off: u64,
  /// Byte count requested.
  len: usize,
  /// Whether every write is placed at the current end of the file.
  append: bool,
  /// Whether an inline success posts no completion record.
  skip_iocp: bool,
}

/// Writes through the completion-port fallback.
async fn write_ov_at<B: IoBuf + 'static>(
  driver: &WinDriver,
  file_rc: Rc<OwnedHandle>,
  buf: B,
  req: OvWrite,
) -> BufResult<usize, B> {
  let (raw, ptr, _len) = buf.into_raw();
  let guard = guard_new::<IoBufOwner<B>>(raw);
  let io = OvRw {
    ptr: ptr.cast_mut(),
    len: req.len,
    off: req.off,
    append: req.append,
    is_read: false,
  };
  let (res, guard) = guarded_rw_at::<B>(driver, file_rc, guard, io, req.skip_iocp).await;
  finish_write(res, guard)
}

/// Builds one read into the ring and awaits its completion.
async fn ring_read_at<B: IoBufMut + 'static>(
  driver: &WinDriver,
  file_rc: Rc<OwnedHandle>,
  buf: B,
  off: u64,
  len: usize,
  skip_iocp: bool,
) -> BufResult<usize, B> {
  let handle = file_rc.as_raw_handle();
  let (raw, ptr, _cap) = buf.into_raw_mut();
  let guard = guard_new::<IoBufOwner<B>>(raw);
  let (key, _ov) = driver.alloc_slot(KIND_FS_RW, 0);
  let built = {
    let mut inner = driver.inner().borrow_mut();
    match inner.ioring.as_mut() {
      Some(ring) => ring.build_read(
        FileRef::Raw(handle),
        BufRef::Raw(ptr),
        len as u32,
        off,
        key,
        RING_FLAG_NONE,
      ),
      None => Err(IoError::from(io::Error::other(TXT_RING_GONE))),
    }
  };
  if let Err(err) = built {
    driver.free_slot(key);
    if ring_unsupported(&err) {
      return read_ov_at(
        driver,
        file_rc,
        guard_restore::<IoBufOwner<B>>(guard),
        off,
        len,
        skip_iocp,
      )
      .await;
    }
    return (Err(err), guard_restore::<IoBufOwner<B>>(guard));
  }
  let (res, (guard, file_rc)) = OverlappedFuture::new(
    driver,
    CancelTarget::IoRing(handle),
    OvState::Pending(key),
    (guard, file_rc),
  )
  .await;
  if let Err(err) = &res
    && ring_unsupported(err)
  {
    // The ring refused this handle at completion time as well, so the transfer
    // is retried through the port with the untouched buffer.
    return read_ov_at(
      driver,
      file_rc,
      guard_restore::<IoBufOwner<B>>(guard),
      off,
      len,
      skip_iocp,
    )
    .await;
  }
  finish_read(res, guard)
}

/// Builds one write into the ring and awaits its completion.
async fn ring_write_at<B: IoBuf + 'static>(
  driver: &WinDriver,
  file_rc: Rc<OwnedHandle>,
  buf: B,
  off: u64,
  len: usize,
  skip_iocp: bool,
) -> BufResult<usize, B> {
  let handle = file_rc.as_raw_handle();
  let (raw, ptr, _len) = buf.into_raw();
  let guard = guard_new::<IoBufOwner<B>>(raw);
  let (key, _ov) = driver.alloc_slot(KIND_FS_RW, 0);
  let built = {
    let mut inner = driver.inner().borrow_mut();
    match inner.ioring.as_mut() {
      Some(ring) => ring.build_write(
        FileRef::Raw(handle),
        BufRef::Raw(ptr.cast_mut()),
        len as u32,
        off,
        key,
        RING_FLAG_NONE,
      ),
      None => Err(IoError::from(io::Error::other(TXT_RING_GONE))),
    }
  };
  if let Err(err) = built {
    driver.free_slot(key);
    if ring_unsupported(&err) {
      return write_ov_at(
        driver,
        file_rc,
        guard_restore::<IoBufOwner<B>>(guard),
        OvWrite {
          off,
          len,
          append: false,
          skip_iocp,
        },
      )
      .await;
    }
    return (Err(err), guard_restore::<IoBufOwner<B>>(guard));
  }
  let (res, (guard, file_rc)) = OverlappedFuture::new(
    driver,
    CancelTarget::IoRing(handle),
    OvState::Pending(key),
    (guard, file_rc),
  )
  .await;
  if let Err(err) = &res
    && ring_unsupported(err)
  {
    // The ring refused this handle at completion time as well, so the transfer
    // is retried through the port with the untouched buffer.
    return write_ov_at(
      driver,
      file_rc,
      guard_restore::<IoBufOwner<B>>(guard),
      OvWrite {
        off,
        len,
        append: false,
        skip_iocp,
      },
    )
    .await;
  }
  finish_write(res, guard)
}

/// Fixed-table coordinates of one ring operation.
///
/// The pair of indices names an entry of the ring's registered file and buffer
/// tables, and `buf_off` is the byte offset inside that registered buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedIoRef {
  /// Position of the file handle in the ring's registered table.
  pub file_idx: u32,
  /// Position of the buffer in the ring's registered table.
  pub buf_idx: u32,
  /// Byte offset inside the registered buffer.
  pub buf_off: u32,
}

impl WinDriver {
  /// Reads into the registered buffer `fixed` names and returns its byte count.
  ///
  /// The references name entries of the ring's fixed tables instead of a raw
  /// handle and user pointer, so the kernel resolves neither on submission. The
  /// bytes land in the storage the caller registered, not in a buffer owned by
  /// this call, so the call returns only the transferred count.
  ///
  /// # Safety
  ///
  /// `fixed.file_idx` must name a file handle registered on this loop's ring and
  /// still open, and `fixed.buf_idx`/`fixed.buf_off` must name a registered range
  /// that covers `len` bytes and stays mapped until the returned future
  /// completes.
  pub async unsafe fn ioring_read_fixed(
    &self,
    fixed: FixedIoRef,
    len: usize,
    off: u64,
  ) -> IoResult<usize> {
    let len = len.min(MAX_RW_LEN);
    let (key, _ov) = self.alloc_slot(KIND_FS_RW, 0);
    let built = {
      let mut inner = self.inner().borrow_mut();
      match inner.ioring.as_mut() {
        Some(ring) => ring.build_read(
          FileRef::Fixed(fixed.file_idx),
          BufRef::Fixed {
            idx: fixed.buf_idx,
            off: fixed.buf_off,
          },
          len as u32,
          off,
          key,
          RING_FLAG_NONE,
        ),
        None => Err(IoError::from(io::Error::other(TXT_RING_GONE))),
      }
    };
    if let Err(err) = built {
      self.free_slot(key);
      return Err(err);
    }
    let (res, ()) =
      OverlappedFuture::new(self, CancelTarget::None, OvState::Pending(key), ()).await;
    finish_fixed_read(res)
  }

  /// Writes from the registered buffer `fixed` names and returns its byte count.
  ///
  /// # Safety
  ///
  /// `fixed.file_idx` must name a file handle registered on this loop's ring and
  /// still open, and `fixed.buf_idx`/`fixed.buf_off` must name a registered range
  /// that covers `len` bytes and stays mapped and unchanged until the returned
  /// future completes.
  pub async unsafe fn ioring_write_fixed(
    &self,
    fixed: FixedIoRef,
    len: usize,
    off: u64,
  ) -> IoResult<usize> {
    let len = len.min(MAX_RW_LEN);
    let (key, _ov) = self.alloc_slot(KIND_FS_RW, 0);
    let built = {
      let mut inner = self.inner().borrow_mut();
      match inner.ioring.as_mut() {
        Some(ring) => ring.build_write(
          FileRef::Fixed(fixed.file_idx),
          BufRef::Fixed {
            idx: fixed.buf_idx,
            off: fixed.buf_off,
          },
          len as u32,
          off,
          key,
          RING_FLAG_NONE,
        ),
        None => Err(IoError::from(io::Error::other(TXT_RING_GONE))),
      }
    };
    if let Err(err) = built {
      self.free_slot(key);
      return Err(err);
    }
    let (res, ()) =
      OverlappedFuture::new(self, CancelTarget::None, OvState::Pending(key), ()).await;
    res
  }
}

/// Applies the end-of-file rule to a fixed-buffer read completion.
#[inline]
fn finish_fixed_read(res: IoResult<usize>) -> IoResult<usize> {
  match res {
    Err(err) if err.raw_os_error() == Some(ERROR_HANDLE_EOF as i32) => Ok(0),
    other => other,
  }
}

/// Submits one ring flush and awaits its completion.
async fn ring_flush(driver: &WinDriver, file_rc: &Rc<OwnedHandle>, mode: SyncMode) -> IoResult<()> {
  let handle = file_rc.as_raw_handle();
  let (key, _ov) = driver.alloc_slot(KIND_FS_FLUSH, 0);
  // `SyncMode::Barrier` requires metadata flush as well as data, matching
  // `FlushFileBuffers` / `FILE_FLUSH_DEFAULT`. Only `SyncMode::Data` maps to the
  // data-only flush, and `SyncMode::Full` uses the same strongest flush.
  let flush_mode = match mode {
    SyncMode::Data => FILE_FLUSH_DATA,
    SyncMode::Barrier | SyncMode::Full => FILE_FLUSH_DEFAULT,
  };
  let built = {
    let mut inner = driver.inner().borrow_mut();
    match inner.ioring.as_mut() {
      Some(ring) => ring.build_flush(FileRef::Raw(handle), key, flush_mode, RING_FLAG_NONE),
      None => Err(IoError::from(io::Error::other(TXT_RING_GONE))),
    }
  };
  if let Err(err) = built {
    driver.free_slot(key);
    return Err(err);
  }
  let (res, _file_rc) = OverlappedFuture::new(
    driver,
    CancelTarget::IoRing(handle),
    OvState::Pending(key),
    Rc::clone(file_rc),
  )
  .await;
  res.map(|_| ())
}

/// Submits one positional read and dispatches it to the fastest path.
async fn read_at_with<B: IoBufMut + 'static>(
  driver: &WinDriver,
  target: IoResult<Rc<OwnedHandle>>,
  buf: B,
  off: u64,
  skip_iocp: bool,
  use_ring: bool,
) -> BufResult<usize, B> {
  let file_rc = match target {
    Ok(file_rc) => file_rc,
    Err(err) => return (Err(err), buf),
  };
  if off > MAX_OFF {
    return (Err(range_error()), buf);
  }
  let cap = buf.buf_cap();
  if cap == 0 {
    return (Ok(0), buf);
  }
  let len = cap.min(MAX_RW_LEN);
  if use_ring {
    return ring_read_at(driver, file_rc, buf, off, len, skip_iocp).await;
  }
  read_ov_at(driver, file_rc, buf, off, len, skip_iocp).await
}

/// One positional write request.
///
/// The target, buffer and path flags travel together, so the dispatcher takes
/// one request instead of six positional arguments.
struct WriteReq<B> {
  /// Handle the write targets, or the error that resolving it produced.
  target: IoResult<Rc<OwnedHandle>>,
  /// Buffer handed to the selected path.
  buf: B,
  /// Absolute file offset.
  off: u64,
  /// Whether the handle appends and ignores the offset.
  append: bool,
  /// Whether an inline success posts no completion record.
  skip_iocp: bool,
  /// Whether the unbuffered ring path may carry the write.
  use_ring: bool,
}

/// Submits one positional write and dispatches it to the fastest path.
async fn write_at_with<B: IoBuf + 'static>(
  driver: &WinDriver,
  req: WriteReq<B>,
) -> BufResult<usize, B> {
  let WriteReq {
    target,
    buf,
    off,
    append,
    skip_iocp,
    use_ring,
  } = req;
  let file_rc = match target {
    Ok(file_rc) => file_rc,
    Err(err) => return (Err(err), buf),
  };
  // An appending handle places every write at the end and ignores the offset.
  if !append && off > MAX_OFF {
    return (Err(range_error()), buf);
  }
  let len = buf.buf_len();
  if len == 0 {
    return (Ok(0), buf);
  }
  let len = len.min(MAX_RW_LEN);
  if use_ring {
    return ring_write_at(driver, file_rc, buf, off, len, skip_iocp).await;
  }
  write_ov_at(
    driver,
    file_rc,
    buf,
    OvWrite {
      off,
      len,
      append,
      skip_iocp,
    },
  )
  .await
}

impl WinDriver {
  /// Adopts the handle of `file` for one operation of this loop.
  ///
  /// The returned clone keeps the handle open until the completion is drained,
  /// even when the caller cancels the future and drops the handle.
  pub(crate) fn file_target(&self, file: &WinFile) -> IoResult<Rc<OwnedHandle>> {
    if !file.belongs_to(self.inner()) {
      return Err(invalid_input(TXT_FOREIGN_FILE));
    }
    file.cloned_handle()
  }

  /// The offload worker of this loop, or `None` before the first blocking call.
  fn find_offload(&self) -> Option<Rc<FsOffload>> {
    self.inner().borrow().fs_offload.clone()
  }

  /// The offload worker of this loop, started on the first blocking call.
  pub(crate) fn offload(&self) -> IoResult<Rc<FsOffload>> {
    if let Some(offload) = self.find_offload() {
      return Ok(offload);
    }
    let wake = self.local_wake();
    let offload = FsOffload::start(wake)?;
    self.register_aux_drain(Rc::downgrade(&offload) as Weak<dyn AuxDrain>);
    self.inner().borrow_mut().fs_offload = Some(offload.clone());
    Ok(offload)
  }

  /// Whether the probed ring can read files.
  fn ring_read_supported(&self) -> bool {
    self.ioring_info().is_some_and(|info| info.can_read)
  }

  /// Whether the probed ring can write files.
  fn ring_write_supported(&self) -> bool {
    self.ioring_info().is_some_and(|info| info.can_write)
  }

  /// Whether the probed ring can flush files.
  fn ring_flush_supported(&self) -> bool {
    self.ioring_info().is_some_and(|info| info.can_flush)
  }

  /// Reads at `off` through the completion-port fallback.
  ///
  /// The ring path is bypassed on purpose, so an integration test can pin the
  /// fallback on a kernel that also owns a ring.
  pub fn overlapped_read_at<'a, B: IoBufMut>(
    &'a self,
    file: &'a WinFile,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let skip_iocp = file.skip_iocp;
    async move { read_at_with(self, target, buf, off, skip_iocp, false).await }
  }

  /// Writes at `off` through the completion-port fallback.
  ///
  /// The ring path is bypassed on purpose, so an integration test can pin the
  /// fallback on a kernel that also owns a ring.
  pub fn overlapped_write_at<'a, B: IoBuf>(
    &'a self,
    file: &'a WinFile,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let skip_iocp = file.skip_iocp;
    let append = file.append;
    async move {
      write_at_with(
        self,
        WriteReq {
          target,
          buf,
          off,
          append,
          skip_iocp,
          use_ring: false,
        },
      )
      .await
    }
  }

  /// Jobs the offload worker still owns for this loop.
  pub fn fs_offload_pending_cnt(&self) -> usize {
    self
      .find_offload()
      .map_or(0, |offload| offload.pending_cnt())
  }

  /// Payloads of cancelled offload jobs still waiting for their completion.
  pub fn fs_offload_orphan_cnt(&self) -> usize {
    self
      .find_offload()
      .map_or(0, |offload| offload.orphan_cnt())
  }
}

impl FsDriver for WinDriver {
  type File = WinFile;

  fn file_open<'a, 'b>(
    &'a self,
    path: PathView<'b>,
    opt: OpenOpt,
  ) -> impl Future<Output = IoResult<Self::File>> + use<'a, 'b> {
    // The path and the parameters are settled before the future is built, so
    // `'b` never reaches the returned value.
    let wide = path_view_to_wide(path);
    let param = open_param(opt);
    let append = opt.append;
    let direct = opt.direct;
    let driver = Rc::downgrade(self.inner());
    async move {
      let param = param?;
      let wide = wide?;
      let offload = self.offload()?;
      let owned = offload
        .run_blocking(move || open_handle(&wide, param.access, param.disposition, param.file_attr))
        .await?;
      let handle = owned.as_raw_handle();
      self.associate_handle(handle, SLOT_COMPLETION_KEY)?;
      // SAFETY: the handle is live, associated with this loop's port, and not
      // touched by another thread for the duration of the call.
      let skip_iocp = unsafe { SetFileCompletionNotificationModes(handle, NOTIFY_MODE) } != 0;
      Ok(WinFile::new(owned, append, direct, skip_iocp, driver))
    }
  }

  fn file_read_at<'a, B: IoBufMut>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let skip_iocp = file.skip_iocp;
    // A buffered handle usually hits the page cache, so its overlapped request
    // completes inline inside this turn and costs neither a ring submission nor
    // a second wait. The ring stays for an unbuffered handle, whose transfer
    // really is asynchronous, and for the explicit ring entry points.
    let use_ring = file.direct && self.ring_read_supported();
    async move { read_at_with(self, target, buf, off, skip_iocp, use_ring).await }
  }

  fn file_write_at<'a, B: IoBuf>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let skip_iocp = file.skip_iocp;
    let append = file.append;
    // The ring has no append offset, and a buffered write completes inline on
    // the overlapped path, so only an unbuffered positional write takes the ring.
    let use_ring = !append && file.direct && self.ring_write_supported();
    async move {
      write_at_with(
        self,
        WriteReq {
          target,
          buf,
          off,
          append,
          skip_iocp,
          use_ring,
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
    async move {
      let file_rc = target?;
      if self.ring_flush_supported() {
        match ring_flush(self, &file_rc, mode).await {
          Ok(()) => return Ok(()),
          Err(err) if ring_unsupported(&err) => {}
          Err(err) => return Err(err),
        }
      }
      let offload = self.offload()?;
      let handle = OffloadHandle::new(&file_rc);
      offload
        .run_blocking_with(file_rc, move || sync_handle(handle.raw()))
        .await
        .0
    }
  }

  fn file_set_len<'a>(
    &'a self,
    file: &'a Self::File,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let target = self.file_target(file);
    let valid = len <= MAX_OFF;
    async move {
      let file_rc = target?;
      if !valid {
        return Err(range_error());
      }
      let offload = self.offload()?;
      let handle = OffloadHandle::new(&file_rc);
      offload
        .run_blocking_with(file_rc, move || set_len_handle(handle.raw(), len))
        .await
        .0
    }
  }

  fn file_alloc<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let target = self.file_target(file);
    let end = off.checked_add(len).filter(|&end| end <= MAX_OFF);
    async move {
      let file_rc = target?;
      let Some(end) = end else {
        return Err(range_error());
      };
      if len == 0 {
        return Ok(());
      }
      let offload = self.offload()?;
      let handle = OffloadHandle::new(&file_rc);
      offload
        .run_blocking_with(file_rc, move || alloc_handle(handle.raw(), end))
        .await
        .0
    }
  }

  fn file_advise<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
    _mode: Advise,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    let target = self.file_target(file);
    let valid = off.checked_add(len).is_some_and(|end| end <= MAX_OFF);
    async move {
      let _file_rc = target?;
      if !valid {
        return Err(range_error());
      }
      // Windows has no page-cache advice that matches the portable hint, and
      // the data stays correct without one.
      Ok(())
    }
  }

  fn file_stat<'a>(
    &'a self,
    file: &'a Self::File,
  ) -> impl Future<Output = IoResult<FileStat>> + use<'a> {
    let target = self.file_target(file);
    async move {
      let file_rc = target?;
      let offload = self.offload()?;
      let handle = OffloadHandle::new(&file_rc);
      offload
        .run_blocking_with(file_rc, move || stat_handle(handle.raw()))
        .await
        .0
    }
  }

  fn file_close<'a>(
    &'a self,
    mut file: Self::File,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    // The handle stops naming the file before the future is returned, so no
    // later operation of this loop can reach it. A rejected handle is consumed
    // as well: its handle is released when this body drops it, even though the
    // future reports why the close was refused.
    let result = if !file.belongs_to(self.inner()) {
      Err(invalid_input(TXT_FOREIGN_FILE))
    } else if file.handle.take().is_none() {
      Err(invalid_input(TXT_FILE_CLOSED))
    } else {
      Ok(())
    };
    async move { result }
  }

  fn fs_stat<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<FileStat>> + use<'a, 'b> {
    let wide = path_view_to_wide(path);
    async move {
      let wide = wide?;
      let offload = self.offload()?;
      offload.run_blocking(move || stat_path(&wide)).await
    }
  }

  fn fs_mkdir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let wide = path_view_to_wide(path);
    async move {
      let wide = wide?;
      let offload = self.offload()?;
      offload.run_blocking(move || mkdir_wide(&wide)).await
    }
  }

  fn fs_mkdir_all<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let path = path.to_path_buf();
    async move {
      // An empty path names the tree that already exists, so nothing is
      // created and no worker is started.
      if path.as_os_str().is_empty() {
        return Ok(());
      }
      let offload = self.offload()?;
      offload
        .run_blocking(move || fs::create_dir_all(&path).map_err(IoError::from))
        .await
    }
  }

  fn fs_unlink<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let wide = path_view_to_wide(path);
    async move {
      let wide = wide?;
      let offload = self.offload()?;
      offload.run_blocking(move || unlink_wide(&wide)).await
    }
  }

  fn fs_rmdir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let wide = path_view_to_wide(path);
    async move {
      let wide = wide?;
      let offload = self.offload()?;
      offload.run_blocking(move || rmdir_wide(&wide)).await
    }
  }

  fn fs_rename<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    let src = path_view_to_wide(src);
    let dst = path_view_to_wide(dst);
    async move {
      let src = src?;
      let dst = dst?;
      let offload = self.offload()?;
      offload.run_blocking(move || rename_wide(&src, &dst)).await
    }
  }

  fn fs_sync_dir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let wide = path_view_to_wide(path);
    async move {
      let wide = wide?;
      let offload = self.offload()?;
      offload.run_blocking(move || sync_dir_wide(&wide)).await
    }
  }

  fn fs_read_dir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<Vec<DirEntry>>> + use<'a, 'b> {
    let path = path.to_path_buf();
    async move {
      let offload = self.offload()?;
      offload.run_blocking(move || read_dir_entry_li(&path)).await
    }
  }
}

#[cfg(feature = "tcp")]
impl SendFileDriver for WinDriver {
  fn send_file_raw<'a>(
    &'a self,
    file: &'a Self::File,
    sock: &'a Self::Sock,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<u64>> + use<'a> {
    let target = self.file_target(file);
    async move {
      // The clone keeps the handle valid for reads until the transfer
      // completes or the driver drains its abandoned cancellation.
      let file_rc = target?;
      // SAFETY: the clone above upholds the contract that keeps the raw handle
      // readable until the transfer or its cancellation finished.
      unsafe {
        self
          .send_file_with_owner(file_rc.as_raw_handle(), sock, off, len, file_rc)
          .await
      }
    }
  }
}

#[cfg(test)]
#[path = "../tests/unit/fs.rs"]
mod test;
