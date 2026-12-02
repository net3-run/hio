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
  cell::RefCell,
  fmt, fs, io,
  marker::PhantomData,
  mem::{self, size_of},
  os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
  path::Path,
  ptr,
  rc::{Rc, Weak},
  time::Duration,
};

use hio_trait::{
  DirEntry, FileStat, IoError, IoResult, OpenOpt, PathOwned, PathView,
  text::{TXT_FILE_CLOSED, TXT_NO_ACCESS},
};
use windows_sys::Win32::{
  Foundation::{
    ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, FILETIME, GENERIC_READ, GENERIC_WRITE, HANDLE,
    INVALID_HANDLE_VALUE,
  },
  Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CREATE_ALWAYS, CREATE_NEW, CreateDirectoryW, CreateFileW,
    DeleteFileW, FILE_ALLOCATION_INFO, FILE_APPEND_DATA, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_BASIC_INFO,
    FILE_END_OF_FILE_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_NO_BUFFERING,
    FILE_FLAG_OVERLAPPED, FILE_GENERIC_READ, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    FILE_STANDARD_INFO, FILE_WRITE_ATTRIBUTES, FileAllocationInfo, FileBasicInfo,
    FileEndOfFileInfo, FileStandardInfo, FlushFileBuffers, GetFileInformationByHandle,
    GetFileInformationByHandleEx, MOVEFILE_REPLACE_EXISTING, MoveFileExW, OPEN_ALWAYS,
    OPEN_EXISTING, RemoveDirectoryW, SYNCHRONIZE, SetFileInformationByHandle, TRUNCATE_EXISTING,
  },
  System::WindowsProgramming::{
    FILE_SKIP_COMPLETION_PORT_ON_SUCCESS, FILE_SKIP_SET_EVENT_ON_HANDLE,
  },
};

use crate::iocp::DriverInner;

mod buf;
mod driver;
mod offload;
mod ov;

pub(crate) use buf::{FileOv, submit_file_ov};
pub(crate) use offload::FsOffload;
pub use ov::FixedIoRef;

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

/// Longest inline open that still counts as a local lookup.
///
/// A local `CreateFileW` answers well below this bound, while a path that waits
/// on a redirector or a disconnected volume takes orders of magnitude longer.
pub(crate) const INLINE_OPEN_SLOW: Duration = Duration::from_micros(500);

/// Consecutive slow inline opens that retire the inline path of a loop.
///
/// One slow lookup may be a cold start; two in a row mean the loop is looking
/// at a path it must not wait on, so every later open of that loop uses the
/// offload worker.
pub(crate) const SLOW_OPEN_STREAK: u32 = 2;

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
  IoError::invalid_input(txt)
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

#[cfg(test)]
#[path = "../tests/unit/fs.rs"]
mod test;
