#![cfg(all(target_os = "windows", feature = "fs"))]

//! Single-pass Windows bulk directory scan and volume properties
//! ([`FsBulkDirDriver`]).
//!
//! One directory handle opened with `FILE_LIST_DIRECTORY` is drained through
//! `GetFileInformationByHandleEx` with `FileIdBothDirectoryRestartInfo` and
//! `FileIdBothDirectoryInfo`, so a 64 KiB batch returns the name, file
//! identifier, attributes, reparse tag, size and three timestamps of hundreds of
//! entries per kernel call instead of one `stat` per entry.
//!
//! Every call parks on the driver's offload worker, the same single thread that
//! already handles the other blocking file calls, so a pure network loop keeps
//! its core free for the completion port. The batch buffer is one `Vec<u64>`
//! whose elements keep the 8-byte alignment `FILE_ID_BOTH_DIR_INFO` expects;
//! entries are decoded through unaligned reads and bounds-checked byte offsets.

use core::mem::{offset_of, size_of};
use std::{
  ffi::OsString,
  future::Future,
  io,
  os::windows::{
    ffi::OsStringExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle},
  },
  ptr, slice,
};

use hio_trait::{
  BulkDirEntry, FsBulkDirDriver, IoError, IoResult, PathOwned, PathView, VolumeInfo,
};
use windows_sys::Win32::{
  Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_FILES, HANDLE, INVALID_HANDLE_VALUE},
  Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_READONLY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_CASE_SENSITIVE_INFO, FILE_FLAG_BACKUP_SEMANTICS, FILE_ID_BOTH_DIR_INFO,
    FILE_LIST_DIRECTORY, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FileCaseSensitiveInfo, FileIdBothDirectoryInfo,
    FileIdBothDirectoryRestartInfo, GetDiskFreeSpaceExW, GetDiskFreeSpaceW,
    GetFileInformationByHandleEx, GetVolumeInformationByHandleW, GetVolumePathNameW, OPEN_EXISTING,
    SYNCHRONIZE,
  },
};

use crate::{
  fs::{path_to_wide, tick_to_ns},
  iocp::WinDriver,
};

/// Size of one batch read requested from the kernel (64 KiB).
const BULK_BUF_BYTE: usize = 64 * 1024;

/// Number of `u64` elements backing [`BULK_BUF_BYTE`], holding the alignment.
const BULK_BUF_U64_CNT: usize = BULK_BUF_BYTE / size_of::<u64>();

/// Share mode every directory handle is opened with.
const SHARE_MODE: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

/// POSIX mode of a directory.
const MODE_DIR: u32 = 0o040000 | 0o755;

/// POSIX mode of a symbolic link.
const MODE_SYMLINK: u32 = 0o120000 | 0o777;

/// POSIX mode of a writable regular file.
const MODE_FILE: u32 = 0o100000 | 0o644;

/// POSIX mode of a read-only regular file.
const MODE_FILE_READONLY: u32 = 0o100000 | 0o444;

/// Block size reported when the volume refuses the cluster query.
const DEFAULT_BLOCK_BYTE: u64 = 4096;

/// Length of the buffer `GetVolumePathNameW` fills.
///
/// The mount point prefix of any path is far shorter than this, and a longer
/// answer simply falls back to the queried path.
const ROOT_BUF_LEN: usize = 260;

/// UTF-16LE bytes of the `.` entry name.
const NAME_DOT: &[u8] = &[b'.', 0];

/// UTF-16LE bytes of the `..` entry name.
const NAME_DOT_DOT: &[u8] = &[b'.', 0, b'.', 0];

/// `FILE_CASE_SENSITIVE_SEARCH` from `Win32/System/SystemServices.h`.
///
/// The value is repeated here because the `SystemServices` feature is outside
/// the `fs` feature set, and importing the module would pull in a second Win32
/// surface for one constant.
const FILE_CASE_SENSITIVE_SEARCH: u32 = 1;

/// `FILE_CS_FLAG_CASE_SENSITIVE_DIR` from `Win32/Storage/FileSystem.h`.
const FILE_CS_FLAG_CASE_SENSITIVE_DIR: u32 = 1;

/// Reparse tag of a symbolic link (`IO_REPARSE_TAG_SYMLINK`).
const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;

/// Reparse tag of a mount point (`IO_REPARSE_TAG_MOUNT_POINT`).
const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;

/// Bytes a record needs before its `FileName` starts.
///
/// The struct is 112 bytes because its trailing `FileName` field declares one
/// code unit, but the last record of a batch carries no tail alignment padding:
/// a one-unit name therefore ends after only 106 bytes.
const FIXED_INFO_SIZE: usize = offset_of!(FILE_ID_BOTH_DIR_INFO, FileName);

/// Message returned when a batch entry points outside the scratch buffer.
const TXT_BAD_ENTRY: &str = "directory entry outside the batch buffer";

/// Builds one invalid-data error for a malformed kernel batch.
#[inline]
fn bad_entry() -> IoError {
  IoError::from(io::Error::new(io::ErrorKind::InvalidData, TXT_BAD_ENTRY))
}

/// Reads one record field without requiring the record's full 112-byte size.
///
/// # Safety
///
/// The caller must prove `base + field_off + size_of::<T>() <= buf.len()`.
#[inline]
unsafe fn read_field<T: Copy>(buf: &[u8], base: usize, field_off: usize) -> T {
  // SAFETY: the proof above keeps the read inside `buf`, and `read_unaligned`
  // accepts any byte alignment.
  unsafe { ptr::read_unaligned(buf.as_ptr().add(base + field_off).cast::<T>()) }
}

/// Opens `wide` for attribute queries with backup semantics.
///
/// Backup semantics let the same call open a directory and a file, so the two
/// entry points differ only in the access mask they request.
fn open_backup(wide: &[u16], access: u32) -> IoResult<OwnedHandle> {
  // SAFETY: `wide` owns a NUL-terminated buffer alive for the call, both
  // optional pointers are null, and a success is a fresh handle owned here.
  let raw = unsafe {
    CreateFileW(
      wide.as_ptr(),
      access,
      SHARE_MODE,
      ptr::null(),
      OPEN_EXISTING,
      FILE_FLAG_BACKUP_SEMANTICS,
      ptr::null_mut(),
    )
  };
  if raw == INVALID_HANDLE_VALUE {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // SAFETY: the fresh handle is owned by this value exclusively.
  Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

/// Decodes the UTF-16LE units of `byte_li` into the owned path form.
///
/// The middle of an aligned byte slice is reinterpreted without a copy, which
/// is exact on the little-endian Windows targets; a rare unaligned head or
/// trailing odd byte is decoded unit by unit instead.
pub(crate) fn name_of_wide(byte_li: &[u8]) -> PathOwned {
  let unit_byte = size_of::<u16>();
  // SAFETY: `align_to` hands back only the aligned middle as `&[u16]`, and
  // every bit pattern is a valid `u16`, so reading those units is always
  // sound; the unaligned head and tail come back as plain bytes.
  let (head, wide, tail) = unsafe { byte_li.align_to::<u16>() };
  if head.is_empty() && tail.is_empty() {
    return PathOwned::from(OsString::from_wide(wide).as_os_str());
  }
  let mut unit_li = Vec::with_capacity(byte_li.len() / unit_byte);
  unit_li.extend(
    byte_li
      .chunks_exact(unit_byte)
      .map(|pair| u16::from_le_bytes([pair[0], pair[1]])),
  );
  PathOwned::from(OsString::from_wide(&unit_li).as_os_str())
}

/// Whether `name_raw` names the current or the parent directory.
#[inline]
fn is_dot(name_raw: &[u8]) -> bool {
  name_raw == NAME_DOT || name_raw == NAME_DOT_DOT
}

/// Builds one bulk entry from its fixed header and raw name bytes.
#[inline]
fn entry_of(info: &FILE_ID_BOTH_DIR_INFO, name_raw: &[u8]) -> BulkDirEntry {
  let attr = info.FileAttributes;
  let is_dir = attr & FILE_ATTRIBUTE_DIRECTORY != 0;
  let is_symlink = attr & FILE_ATTRIBUTE_REPARSE_POINT != 0
    && (info.EaSize == IO_REPARSE_TAG_SYMLINK || info.EaSize == IO_REPARSE_TAG_MOUNT_POINT);
  let is_file = !is_dir && !is_symlink;
  let mode = if is_dir {
    MODE_DIR
  } else if is_symlink {
    MODE_SYMLINK
  } else if attr & FILE_ATTRIBUTE_READONLY != 0 {
    MODE_FILE_READONLY
  } else {
    MODE_FILE
  };
  BulkDirEntry {
    name: name_of_wide(name_raw),
    size: if is_dir {
      0
    } else {
      info.EndOfFile.max(0) as u64
    },
    mtime_ns: tick_to_ns(info.LastWriteTime),
    // A volume without creation times reports an all-zero tick count.
    birthtime_ns: (info.CreationTime > 0).then(|| tick_to_ns(info.CreationTime)),
    ino: info.FileId.max(0) as u64,
    mode,
    is_file,
    is_dir,
    is_symlink,
  }
}

/// Walks one kernel batch and appends every entry except `.` and `..`.
///
/// Entries are chained by `NextEntryOffset`, and the last one of a batch carries
/// zero there. Every name and every next offset is bounds-checked inside `buf`
/// before it is touched.
fn parse_batch(buf: &[u8], out_li: &mut Vec<BulkDirEntry>) -> IoResult<()> {
  let unit_byte = size_of::<u16>();
  let mut off = 0usize;
  loop {
    // Only the fixed prefix must be present: the last record of a batch can end
    // right after its name, before the struct's own tail padding.
    if buf.len().saturating_sub(off) < FIXED_INFO_SIZE {
      return Err(bad_entry());
    }
    let mut info = FILE_ID_BOTH_DIR_INFO::default();
    // SAFETY: the length check above proves the whole fixed prefix of this
    // record fits at `off`, so every field read below stays inside `buf`.
    unsafe {
      info.NextEntryOffset =
        read_field(buf, off, offset_of!(FILE_ID_BOTH_DIR_INFO, NextEntryOffset));
      info.CreationTime = read_field(buf, off, offset_of!(FILE_ID_BOTH_DIR_INFO, CreationTime));
      info.LastWriteTime = read_field(buf, off, offset_of!(FILE_ID_BOTH_DIR_INFO, LastWriteTime));
      info.EndOfFile = read_field(buf, off, offset_of!(FILE_ID_BOTH_DIR_INFO, EndOfFile));
      info.FileAttributes = read_field(buf, off, offset_of!(FILE_ID_BOTH_DIR_INFO, FileAttributes));
      info.FileNameLength = read_field(buf, off, offset_of!(FILE_ID_BOTH_DIR_INFO, FileNameLength));
      info.EaSize = read_field(buf, off, offset_of!(FILE_ID_BOTH_DIR_INFO, EaSize));
      info.FileId = read_field(buf, off, offset_of!(FILE_ID_BOTH_DIR_INFO, FileId));
    }
    let name_byte = info.FileNameLength as usize;
    if !name_byte.is_multiple_of(unit_byte) {
      return Err(bad_entry());
    }
    let name_start = off.checked_add(FIXED_INFO_SIZE).ok_or_else(bad_entry)?;
    let name_end = name_start.checked_add(name_byte).ok_or_else(bad_entry)?;
    if name_end > buf.len() {
      return Err(bad_entry());
    }
    let name_raw = &buf[name_start..name_end];
    if !is_dot(name_raw) {
      out_li.push(entry_of(&info, name_raw));
    }
    let next_byte = info.NextEntryOffset as usize;
    if next_byte == 0 {
      return Ok(());
    }
    off = off.checked_add(next_byte).ok_or_else(bad_entry)?;
    if off >= buf.len() {
      return Err(bad_entry());
    }
  }
}

/// Reads one directory batch and appends its entries.
///
/// `class` restarts the enumeration on the first call and continues it on every
/// later one. A batch that reports the end of the directory returns `false`.
fn read_dir_batch(
  handle: HANDLE,
  class: i32,
  buf: &mut [u8],
  out_li: &mut Vec<BulkDirEntry>,
) -> IoResult<bool> {
  // SAFETY: `handle` is an open directory handle, and `buf` owns `buf.len()`
  // writable bytes the kernel fills with whole entries.
  if unsafe {
    GetFileInformationByHandleEx(handle, class, buf.as_mut_ptr().cast(), buf.len() as u32)
  } == 0
  {
    let err = io::Error::last_os_error();
    return match err.raw_os_error() {
      // An empty directory and the batch after the last entry both end here.
      Some(code) if code == ERROR_NO_MORE_FILES as i32 || code == ERROR_FILE_NOT_FOUND as i32 => {
        Ok(false)
      }
      _ => Err(IoError::from(err)),
    };
  }
  parse_batch(buf, out_li)?;
  Ok(true)
}

/// Enumerates one directory through a single handle.
fn read_dir_wide(wide: &[u16]) -> IoResult<Vec<BulkDirEntry>> {
  let owned = open_backup(wide, FILE_LIST_DIRECTORY | SYNCHRONIZE)?;
  let mut scratch = vec![0u64; BULK_BUF_U64_CNT];
  // SAFETY: `scratch` owns `BULK_BUF_BYTE` initialized bytes, so the byte view
  // covers the same allocation and stays valid for reads and writes.
  let buf = unsafe { slice::from_raw_parts_mut(scratch.as_mut_ptr().cast::<u8>(), BULK_BUF_BYTE) };
  let mut out_li = Vec::new();
  let mut class = FileIdBothDirectoryRestartInfo;
  while read_dir_batch(owned.as_raw_handle(), class, buf, &mut out_li)? {
    class = FileIdBothDirectoryInfo;
  }
  Ok(out_li)
}

/// Preferred transfer size of the volume mounted at `root`, or the fallback.
fn block_size_byte(root: &[u16]) -> u64 {
  let mut per_cluster = 0u32;
  let mut per_sector = 0u32;
  let mut free_cnt = 0u32;
  let mut total_cnt = 0u32;
  // SAFETY: `root` is NUL-terminated, and every out-parameter is one writable
  // `u32` for the duration of the call.
  if unsafe {
    GetDiskFreeSpaceW(
      root.as_ptr(),
      &raw mut per_cluster,
      &raw mut per_sector,
      &raw mut free_cnt,
      &raw mut total_cnt,
    )
  } == 0
  {
    return DEFAULT_BLOCK_BYTE;
  }
  let block_byte = u64::from(per_sector).saturating_mul(u64::from(per_cluster));
  if block_byte == 0 {
    DEFAULT_BLOCK_BYTE
  } else {
    block_byte
  }
}

/// Queries case sensitivity, block size and capacity of the volume hosting
/// `wide`.
fn volume_info_wide(wide: &[u16]) -> IoResult<VolumeInfo> {
  let owned = open_backup(wide, FILE_READ_ATTRIBUTES)?;
  let handle = owned.as_raw_handle();
  let mut serial = 0u32;
  let mut max_component = 0u32;
  let mut vol_flag = 0u32;
  // SAFETY: `handle` is live for the call, both name buffers are null with a
  // zero size, and every other out-parameter is one writable `u32`.
  if unsafe {
    GetVolumeInformationByHandleW(
      handle,
      ptr::null_mut(),
      0,
      &raw mut serial,
      &raw mut max_component,
      &raw mut vol_flag,
      ptr::null_mut(),
      0,
    )
  } == 0
  {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // Both capacity calls document a volume root, so the mount point is resolved
  // once and the queried path is used unchanged when that call refuses.
  let mut root = [0u16; ROOT_BUF_LEN];
  // SAFETY: `wide` is NUL-terminated, and `root` owns `ROOT_BUF_LEN` writable
  // units for the call.
  let root_wide =
    if unsafe { GetVolumePathNameW(wide.as_ptr(), root.as_mut_ptr(), ROOT_BUF_LEN as u32) } != 0 {
      &root[..]
    } else {
      wide
    };
  let mut avail_byte = 0u64;
  let mut total_byte = 0u64;
  let mut free_byte = 0u64;
  // SAFETY: `root_wide` is NUL-terminated, and every out-parameter is one
  // writable `u64` for the duration of the call.
  if unsafe {
    GetDiskFreeSpaceExW(
      root_wide.as_ptr(),
      &raw mut avail_byte,
      &raw mut total_byte,
      &raw mut free_byte,
    )
  } == 0
  {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  let mut case_info = FILE_CASE_SENSITIVE_INFO::default();
  // SAFETY: `handle` is live, and `case_info` is one writable record of the
  // size the call is told about.
  let case_ok = unsafe {
    GetFileInformationByHandleEx(
      handle,
      FileCaseSensitiveInfo,
      ptr::from_mut(&mut case_info).cast(),
      size_of::<FILE_CASE_SENSITIVE_INFO>() as u32,
    )
  } != 0;
  // A volume that cannot answer the per-directory query falls back to the
  // volume-wide capability flag.
  let case_insensitive = if case_ok {
    case_info.Flags & FILE_CS_FLAG_CASE_SENSITIVE_DIR == 0
  } else {
    vol_flag & FILE_CASE_SENSITIVE_SEARCH == 0
  };
  Ok(VolumeInfo {
    case_insensitive,
    block_size: block_size_byte(root_wide),
    total_byte,
    avail_byte,
  })
}

impl FsBulkDirDriver for WinDriver {
  fn fs_read_dir_bulk<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<Vec<BulkDirEntry>>> + use<'a, 'b> {
    let wide = path_to_wide(&path.to_path_buf());
    async move {
      let wide = wide?;
      let offload = self.offload()?;
      offload.run_blocking(move || read_dir_wide(&wide)).await
    }
  }

  fn fs_volume_info<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<VolumeInfo>> + use<'a, 'b> {
    let wide = path_to_wide(&path.to_path_buf());
    async move {
      let wide = wide?;
      let offload = self.offload()?;
      offload.run_blocking(move || volume_info_wide(&wide)).await
    }
  }
}

#[cfg(test)]
#[path = "../tests/unit/fs_bulk.rs"]
mod test;
