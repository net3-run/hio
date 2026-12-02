#![cfg(all(target_os = "linux", feature = "fs"))]

//! Linux single-pass bulk directory scan and volume probing.
//!
//! One directory descriptor collects entries through a 32 KiB `getdents64`
//! buffer, and every entry is then described by its own `statx` call on the
//! same descriptor. A scan of `n` entries therefore costs one `open`, about
//! `n` metadata calls and one `getdents64` batch per 32 KiB — still cheaper
//! than the classic `readdir` walk, which re-resolves every name through the
//! VFS from a second path. `AT_SYMLINK_NOFOLLOW` keeps a symbolic link
//! described by its own inode rather than its target.
//!
//! A kernel older than 4.11 rejects `statx` with `ENOSYS`; that entry is then
//! described by `fstatat`, which simply reports no birth time. `statfs`
//! supplies the block geometry, and `FS_IOC_GETFLAGS` plus the mount magic
//! decide whether lookups on the volume fold case.

use std::{
  ffi::{CString, OsString},
  io,
  mem::MaybeUninit,
  os::{
    fd::{AsRawFd, FromRawFd, OwnedFd},
    unix::ffi::OsStringExt,
  },
  path::Path,
};

use hio_posix::{
  err::retry_eintr,
  fs::{path_to_cstring, to_ns},
};
use hio_trait::{BulkDirEntry, ErrorKind, IoError, IoResult, PathOwned, VolumeInfo};
use libc::{
  AT_SYMLINK_NOFOLLOW, DT_DIR, DT_LNK, DT_REG, EINTR, ENOSYS, O_CLOEXEC, O_DIRECTORY, O_RDONLY,
  S_IFDIR, S_IFLNK, S_IFMT, S_IFREG, STATX_BASIC_STATS, STATX_BTIME, SYS_getdents64, fstatat, open,
  stat, statx, syscall,
};

use crate::volume::volume_info_of;

/// Byte length of one `getdents64` batch.
const BULK_BUF_BYTE: usize = 32 * 1024;

/// Fixed part of `linux_dirent64`, up to the first byte of `d_name`.
const DIRENT_MIN: usize = 19;

/// Builds the error for a corrupted directory record or entry name.
#[inline]
fn dirent_err() -> IoError {
  IoError::new(ErrorKind::InvalidData)
}

/// Reads one native-endian `u16` at `off`.
#[inline]
fn read_u16_ne(buf: &[u8], off: usize) -> Option<u16> {
  let slot = buf.get(off..off + 2)?;
  Some(u16::from_ne_bytes([slot[0], slot[1]]))
}

/// Reads one native-endian `u64` at `off`.
#[inline]
fn read_u64_ne(buf: &[u8], off: usize) -> Option<u64> {
  let slot = buf.get(off..off + 8)?;
  Some(u64::from_ne_bytes([
    slot[0], slot[1], slot[2], slot[3], slot[4], slot[5], slot[6], slot[7],
  ]))
}

/// Runs one `getdents64` batch and retries a signal interruption.
fn getdents64(fd: i32, buf: &mut [u8]) -> IoResult<usize> {
  loop {
    // SAFETY: `fd` is an open directory descriptor owned by the caller and
    // `buf` offers its whole length as writable memory for the kernel.
    let n = unsafe { syscall(SYS_getdents64, fd, buf.as_mut_ptr(), buf.len()) };
    if n >= 0 {
      return Ok(n as usize);
    }
    let err = IoError::from(io::Error::last_os_error());
    if err.raw_os_error() != Some(EINTR) {
      return Err(err);
    }
  }
}

/// Resolves the entry kind from `d_type` when the mode reports no type.
#[inline]
fn dirent_kind(d_type: u8) -> (bool, bool, bool) {
  (d_type == DT_REG, d_type == DT_DIR, d_type == DT_LNK)
}

/// Builds one entry name while preserving every raw non-UTF-8 byte.
#[inline]
fn entry_name(name: &[u8]) -> PathOwned {
  let os = OsString::from_vec(name.to_vec());
  PathOwned::from(os.as_os_str())
}

/// Describes one entry of `dir_fd` by `name`.
///
/// `ino_hint` is the `d_ino` the directory record already carried; it only
/// answers when the metadata call reports no inode of its own.
fn describe(dir_fd: i32, name: &[u8], d_type: u8, ino_hint: u64) -> IoResult<BulkDirEntry> {
  let cname = CString::new(name).map_err(|_| dirent_err())?;
  let mut stx = MaybeUninit::<statx>::uninit();
  let statx_res = retry_eintr(|| {
    // SAFETY: `dir_fd` is an open directory descriptor, `cname` owns a
    // NUL-terminated buffer alive for the call, and `stx` is writable storage
    // for exactly one `statx`.
    unsafe {
      statx(
        dir_fd,
        cname.as_ptr(),
        AT_SYMLINK_NOFOLLOW,
        STATX_BASIC_STATS | STATX_BTIME,
        stx.as_mut_ptr(),
      )
    }
  });
  match statx_res {
    Ok(_) => {
      // SAFETY: the successful call initialized `stx`.
      let stx = unsafe { stx.assume_init() };
      let mode = u32::from(stx.stx_mode);
      let (is_file, is_dir, is_symlink) = entry_kind(mode, d_type);
      Ok(BulkDirEntry {
        name: entry_name(name),
        size: stx.stx_size,
        mtime_ns: to_ns(stx.stx_mtime.tv_sec, i64::from(stx.stx_mtime.tv_nsec)),
        birthtime_ns: (stx.stx_mask & STATX_BTIME != 0)
          .then(|| to_ns(stx.stx_btime.tv_sec, i64::from(stx.stx_btime.tv_nsec))),
        ino: if stx.stx_ino == 0 {
          ino_hint
        } else {
          stx.stx_ino
        },
        mode,
        is_file,
        is_dir,
        is_symlink,
      })
    }
    // A kernel without `statx` still has `fstatat`; only the birth time is
    // lost, which the portable metadata already models as `None`.
    Err(err) if err.raw_os_error() == Some(ENOSYS) => {
      let mut st = MaybeUninit::<stat>::uninit();
      retry_eintr(|| {
        // SAFETY: `dir_fd` is open, `cname` is NUL-terminated for the call, and
        // `st` is writable storage for exactly one `stat`.
        unsafe { fstatat(dir_fd, cname.as_ptr(), st.as_mut_ptr(), AT_SYMLINK_NOFOLLOW) }
      })?;
      // SAFETY: the successful call initialized `st`.
      let st = unsafe { st.assume_init() };
      let mode = st.st_mode;
      let (is_file, is_dir, is_symlink) = entry_kind(mode, d_type);
      Ok(BulkDirEntry {
        name: entry_name(name),
        size: st.st_size.max(0) as u64,
        mtime_ns: to_ns(st.st_mtime, st.st_mtime_nsec),
        birthtime_ns: None,
        ino: if st.st_ino == 0 { ino_hint } else { st.st_ino },
        mode,
        is_file,
        is_dir,
        is_symlink,
      })
    }
    Err(err) => Err(err),
  }
}

/// Resolves the three type flags from the mode, falling back to `d_type`.
#[inline]
fn entry_kind(mode: u32, d_type: u8) -> (bool, bool, bool) {
  let ftype = mode & S_IFMT;
  if ftype == 0 {
    return dirent_kind(d_type);
  }
  (ftype == S_IFREG, ftype == S_IFDIR, ftype == S_IFLNK)
}

/// Parses one `getdents64` batch into `out_li`.
fn parse_batch(dir_fd: i32, buf: &[u8], out_li: &mut Vec<BulkDirEntry>) -> IoResult<()> {
  let mut off = 0usize;
  while off < buf.len() {
    let ino = read_u64_ne(buf, off).ok_or_else(dirent_err)?;
    let reclen = usize::from(read_u16_ne(buf, off + 16).ok_or_else(dirent_err)?);
    let d_type = *buf.get(off + 18).ok_or_else(dirent_err)?;
    // `d_reclen` spans the fixed header plus the padded name. A record shorter
    // than the header or reaching past the batch means the buffer was corrupted.
    if reclen < DIRENT_MIN || off + reclen > buf.len() {
      return Err(dirent_err());
    }
    let field = &buf[off + DIRENT_MIN..off + reclen];
    let name = match field.iter().position(|&b| b == 0) {
      Some(nul) => &field[..nul],
      None => field,
    };
    off += reclen;
    if name.is_empty() || name == b"." || name == b".." {
      continue;
    }
    out_li.push(describe(dir_fd, name, d_type, ino)?);
  }
  Ok(())
}

/// Enumerates every entry of `path` with its metadata in one pass.
pub fn read_dir_bulk(path: &Path) -> IoResult<Vec<BulkDirEntry>> {
  let cpath = path_to_cstring(path)?;
  let fd = retry_eintr(|| {
    // SAFETY: `cpath` owns a NUL-terminated buffer alive for the call.
    unsafe { open(cpath.as_ptr(), O_RDONLY | O_DIRECTORY | O_CLOEXEC) }
  })?;
  // SAFETY: the successful call returned a fresh descriptor owned here.
  let fd = unsafe { OwnedFd::from_raw_fd(fd) };
  let dir_fd = fd.as_raw_fd();
  let mut buf = vec![0u8; BULK_BUF_BYTE];
  let mut entry_li = Vec::new();
  loop {
    let n = getdents64(dir_fd, &mut buf)?;
    if n == 0 {
      break;
    }
    parse_batch(dir_fd, &buf[..n], &mut entry_li)?;
  }
  Ok(entry_li)
}

/// Queries the space geometry and case sensitivity of the volume at `path`.
pub fn volume_info(path: &Path) -> IoResult<VolumeInfo> {
  let cpath = path_to_cstring(path)?;
  volume_info_of(&cpath)
}

/// Implements [`hio_trait::FsBulkDirDriver`] for one Linux backend driver.
///
/// Both Linux loops hand the same scan and volume probe to their disk worker,
/// so one declarative expansion keeps the forwarding calls identical.
#[macro_export]
macro_rules! fs_bulk_driver_impl {
  ($driver:ty) => {
    impl ::hio_trait::FsBulkDirDriver for $driver {
      fn fs_read_dir_bulk<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<
        Output = ::hio_trait::IoResult<::std::vec::Vec<::hio_trait::BulkDirEntry>>,
      > + use<'a, 'b> {
        let path = path.to_path_buf();
        async move {
          let pool = self.fs_pool()?;
          pool
            .run_blocking(move || $crate::fs_bulk::read_dir_bulk(&path))
            .await
        }
      }

      fn fs_volume_info<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<::hio_trait::VolumeInfo>>
      + use<'a, 'b> {
        let path = path.to_path_buf();
        async move {
          let pool = self.fs_pool()?;
          pool
            .run_blocking(move || $crate::fs_bulk::volume_info(&path))
            .await
        }
      }
    }
  };
}
