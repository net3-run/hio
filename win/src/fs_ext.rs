#![cfg(all(target_os = "windows", feature = "fs"))]

//! Extended Windows file operations implementing [`FsExtDriver`].
//!
//! Direct unbuffered handles aligned to the 4 KiB system page boundary use native
//! `ReadFileScatter` / `WriteFileGather` via a single overlapped request, while
//! buffered or unaligned scatter/gather vectors run sequentially across slices on
//! the driver's completion port without intermediate allocation. A direct handle
//! still enforces the kernel's alignment rules in that fallback, so an unaligned
//! slice of such a handle reports the transfer error instead of being buffered.

use std::{
  fs,
  future::Future,
  io, mem,
  os::windows::{
    fs as win_fs,
    io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
  },
  ptr,
  rc::Rc,
};

use hio_slab::RawGuard;
use hio_trait::{
  BufResult, FsExtDriver, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, IoVecBuf, IoVecBufMut,
  PathOwned, PathView,
};
use windows_sys::Win32::{
  Foundation::{ERROR_HANDLE_EOF, ERROR_LOCK_VIOLATION, FILETIME, INVALID_HANDLE_VALUE},
  Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_SEGMENT_ELEMENT,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_WRITE_ATTRIBUTES,
    GetFileInformationByHandle, LOCKFILE_EXCLUSIVE_LOCK, LOCKFILE_FAIL_IMMEDIATELY, LockFileEx,
    OPEN_EXISTING, ReadFile, ReadFileScatter, SetFileCompletionNotificationModes, SetFileTime,
    UnlockFileEx, WriteFile, WriteFileGather,
  },
  System::IO::OVERLAPPED,
};

use crate::{
  fs::{
    FileOv, MAX_OFF, MAX_RW_LEN, NOTIFY_MODE, NS_PER_TICK, OffloadHandle, UNIX_EPOCH_TICK, WinFile,
    invalid_input, range_error, submit_file_ov,
  },
  iocp::WinDriver,
  key::SLOT_COMPLETION_KEY,
  path::path_view_to_wide,
};

/// Page size the scatter/gather page table is built from.
const WIN_PAGE_SIZE: usize = 4096;

/// Mask of the low bits a page-aligned address or length must leave clear.
const WIN_PAGE_MASK: usize = WIN_PAGE_SIZE - 1;

/// Message returned when an adopted handle is not a valid one.
const TXT_INVALID_HANDLE: &str = "invalid Windows file handle";

/// Converts signed nanoseconds since the Unix epoch to one `FILETIME` value.
fn ns_to_filetime(ns: i64) -> FILETIME {
  // `div_euclid` floors toward the past, so a time before the epoch keeps its
  // sign instead of being truncated up to the next whole tick.
  let tick = (i128::from(ns).div_euclid(NS_PER_TICK) + i128::from(UNIX_EPOCH_TICK)).max(0) as u64;
  FILETIME {
    dwLowDateTime: tick as u32,
    dwHighDateTime: (tick >> 32) as u32,
  }
}

/// Builds the page table `ReadFileScatter` / `WriteFileGather` expects.
///
/// Every non-empty segment must start and end on a system page boundary, and
/// the resulting byte count must fit the 32-bit count and stay inside the
/// signed file offset. `None` sends the caller to the per-segment fallback.
fn build_page_li(
  off: u64,
  seg_li: impl Iterator<Item = (usize, usize)>,
) -> Option<(Vec<FILE_SEGMENT_ELEMENT>, u32)> {
  if off & (WIN_PAGE_MASK as u64) != 0 {
    return None;
  }
  let mut page_li = Vec::new();
  let mut total = 0usize;
  for (base, len) in seg_li {
    if len == 0 {
      continue;
    }
    if base & WIN_PAGE_MASK != 0 || len & WIN_PAGE_MASK != 0 {
      return None;
    }
    total = total.checked_add(len)?;
    if total > u32::MAX as usize {
      return None;
    }
    let mut addr = base;
    for _ in 0..len / WIN_PAGE_SIZE {
      page_li.push(FILE_SEGMENT_ELEMENT {
        Alignment: addr as u64,
      });
      addr += WIN_PAGE_SIZE;
    }
  }
  if total == 0 || off.checked_add(total as u64)? > MAX_OFF {
    return None;
  }
  page_li.push(FILE_SEGMENT_ELEMENT { Alignment: 0 });
  Some((page_li, total as u32))
}

#[inline]
fn scatter_page_li(
  slice_li: &[IoSliceMutRaw],
  off: u64,
) -> Option<(Vec<FILE_SEGMENT_ELEMENT>, u32)> {
  build_page_li(off, slice_li.iter().map(|seg| (seg.ptr.addr(), seg.len)))
}

#[inline]
fn gather_page_li(slice_li: &[IoSliceRaw], off: u64) -> Option<(Vec<FILE_SEGMENT_ELEMENT>, u32)> {
  build_page_li(off, slice_li.iter().map(|seg| (seg.ptr.addr(), seg.len)))
}

impl FsExtDriver for WinDriver {
  type RawHandle = RawHandle;

  unsafe fn file_from_raw(&self, raw: Self::RawHandle) -> IoResult<Self::File> {
    if raw.is_null() || raw == INVALID_HANDLE_VALUE {
      return Err(invalid_input(TXT_INVALID_HANDLE));
    }
    // SAFETY: probing handle validity before wrapping into `OwnedHandle`.
    let mut info = unsafe { mem::zeroed::<BY_HANDLE_FILE_INFORMATION>() };
    // SAFETY: caller transferred ownership of a handle to be validated here.
    if unsafe { GetFileInformationByHandle(raw, &raw mut info) } == 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: validated exclusive handle ownership transferred by caller.
    let owned = unsafe { OwnedHandle::from_raw_handle(raw) };
    let handle = owned.as_raw_handle();
    self.associate_handle(handle, SLOT_COMPLETION_KEY)?;
    // SAFETY: handle is live and associated with this loop's completion port.
    let skip_iocp = unsafe { SetFileCompletionNotificationModes(handle, NOTIFY_MODE) } != 0;
    Ok(WinFile::new(
      owned,
      false,
      false,
      skip_iocp,
      Rc::downgrade(self.inner()),
    ))
  }

  fn file_readv_at<'a, B: IoVecBufMut>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let direct = file.direct;
    let skip_iocp = file.skip_iocp;
    async move {
      let file_rc = match target {
        Ok(rc) => rc,
        Err(err) => return (Err(err), buf),
      };
      if off > MAX_OFF {
        return (Err(range_error()), buf);
      }
      let seg_cnt = buf.vec_len();
      if seg_cnt == 0 || buf.total_cap() == 0 {
        return (Ok(0), buf);
      }
      let mut slice_li = vec![IoSliceMutRaw::EMPTY; seg_cnt];
      let (raw, wrote) = buf.into_raw_mut_vec(&mut slice_li);
      slice_li.truncate(wrote);
      let mut hold = RawGuard::new(raw, |r| {
        // SAFETY: un-restored token came from `into_raw_mut_vec` on `B`.
        drop(unsafe { <B as IoVecBufMut>::from_raw(r) });
      });

      if direct && let Some((elem_li, total)) = scatter_page_li(&slice_li, off) {
        let handle = file_rc.as_raw_handle();
        let elem_ptr = elem_li.as_ptr();
        // The element table, the vector token and the handle all travel in the
        // payload, so a cancellation keeps the kernel's inputs alive.
        let (res, (hold, ..)) = submit_file_ov(
          self,
          FileOv {
            handle,
            slot_off: off,
            len: total,
            skip_iocp,
          },
          (hold, elem_li, file_rc),
          |ov| {
            // SAFETY: `elem_ptr` names the page elements kept alive by the
            // payload, and `ov` is the overlay of the slot just allocated.
            let ok = unsafe { ReadFileScatter(handle, elem_ptr, total, ptr::null(), ov) };
            if ok != 0 {
              Ok(0)
            } else {
              Err(IoError::from(io::Error::last_os_error()))
            }
          },
        )
        .await;
        // SAFETY: the payload owns the live token from `into_raw_mut_vec`.
        let mut out_buf = unsafe { <B as IoVecBufMut>::from_raw(hold.disarm()) };
        let res = res.map(|n| n.min(total as usize));
        return match res {
          Ok(n) => {
            // SAFETY: the kernel initialized `n` bytes across `out_buf`.
            unsafe { out_buf.set_vec_len(n) };
            (Ok(n), out_buf)
          }
          Err(err) if err.raw_os_error() == Some(ERROR_HANDLE_EOF as i32) => {
            // SAFETY: no byte of the vector was filled.
            unsafe { out_buf.set_vec_len(0) };
            (Ok(0), out_buf)
          }
          Err(err) => (Err(err), out_buf),
        };
      }

      // Sequential positional requests over each non-empty slice, preserving a
      // short transfer exactly where the kernel stopped.
      let mut total = 0usize;
      let mut cur_off = off;
      let handle = file_rc.as_raw_handle();
      'seg: for seg in slice_li {
        let mut done = 0usize;
        while done < seg.len {
          if cur_off >= MAX_OFF {
            break 'seg;
          }
          // Keep the request inside the signed file offset as well as the
          // 32-bit kernel count, so a chunk never wraps the overlay fields.
          let room = usize::try_from(MAX_OFF - cur_off).unwrap_or(usize::MAX);
          let chunk = (seg.len - done).min(MAX_RW_LEN).min(room);
          let chunk32 = chunk as u32;
          // SAFETY: `done` stays below `seg.len`, so the pointer remains inside
          // the same allocation.
          let chunk_ptr = unsafe { seg.ptr.add(done) };
          // The token moves through every request and comes back, so a
          // cancellation abandons it with the request instead of dropping the
          // vector while the kernel still fills it.
          let (res, (hold_back, _)) = submit_file_ov(
            self,
            FileOv {
              handle,
              slot_off: cur_off,
              len: chunk32,
              skip_iocp,
            },
            (hold, Rc::clone(&file_rc)),
            |ov| {
              let mut got = 0u32;
              // SAFETY: `chunk_ptr` names `chunk32` writable bytes kept alive by
              // the payload, and `ov` is the overlay of the slot just allocated.
              let ok = unsafe { ReadFile(handle, chunk_ptr, chunk32, &raw mut got, ov) };
              if ok != 0 {
                Ok(got)
              } else {
                Err(IoError::from(io::Error::last_os_error()))
              }
            },
          )
          .await;
          hold = hold_back;
          match res {
            Ok(0) => break 'seg,
            Ok(n) => {
              let n = n.min(chunk);
              total = total.saturating_add(n);
              done += n;
              cur_off = cur_off.saturating_add(n as u64);
              if n < chunk {
                break 'seg;
              }
            }
            Err(err) if err.raw_os_error() == Some(ERROR_HANDLE_EOF as i32) => break 'seg,
            Err(err) => {
              // SAFETY: the payload owns the live token from `into_raw_mut_vec`.
              let mut out_buf = unsafe { <B as IoVecBufMut>::from_raw(hold.disarm()) };
              if total > 0 {
                // SAFETY: `total` bytes were filled before the failure.
                unsafe { out_buf.set_vec_len(total) };
                return (Ok(total), out_buf);
              }
              return (Err(err), out_buf);
            }
          }
        }
      }
      // SAFETY: the payload owns the live token from `into_raw_mut_vec`.
      let mut out_buf = unsafe { <B as IoVecBufMut>::from_raw(hold.disarm()) };
      // SAFETY: `total` bytes were filled sequentially across the vector slices.
      unsafe { out_buf.set_vec_len(total) };
      (Ok(total), out_buf)
    }
  }

  fn file_writev_at<'a, B: IoVecBuf>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let append = file.append;
    let direct = file.direct;
    let skip_iocp = file.skip_iocp;
    async move {
      let file_rc = match target {
        Ok(rc) => rc,
        Err(err) => return (Err(err), buf),
      };
      // An appending handle places every write at the end and ignores the offset.
      if !append && off > MAX_OFF {
        return (Err(range_error()), buf);
      }
      let seg_cnt = buf.vec_len();
      if seg_cnt == 0 || buf.total_len() == 0 {
        return (Ok(0), buf);
      }
      let mut slice_li = vec![IoSliceRaw::EMPTY; seg_cnt];
      let (raw, wrote) = buf.into_raw_vec(&mut slice_li);
      slice_li.truncate(wrote);
      let mut hold = RawGuard::new(raw, |r| {
        // SAFETY: un-restored token came from `into_raw_vec` on `B`.
        drop(unsafe { <B as IoVecBuf>::from_raw(r) });
      });

      if direct
        && !append
        && let Some((elem_li, total)) = gather_page_li(&slice_li, off)
      {
        let handle = file_rc.as_raw_handle();
        let elem_ptr = elem_li.as_ptr();
        let (res, (hold, ..)) = submit_file_ov(
          self,
          FileOv {
            handle,
            slot_off: off,
            len: total,
            skip_iocp,
          },
          (hold, elem_li, file_rc),
          |ov| {
            // SAFETY: `elem_ptr` names the page elements kept alive by the
            // payload, and `ov` is the overlay of the slot just allocated.
            let ok = unsafe { WriteFileGather(handle, elem_ptr, total, ptr::null(), ov) };
            if ok != 0 {
              Ok(0)
            } else {
              Err(IoError::from(io::Error::last_os_error()))
            }
          },
        )
        .await;
        // SAFETY: the payload owns the live token from `into_raw_vec`.
        let out_buf = unsafe { <B as IoVecBuf>::from_raw(hold.disarm()) };
        return (res.map(|n| n.min(total as usize)), out_buf);
      }

      let mut total = 0usize;
      let mut cur_off = off;
      let handle = file_rc.as_raw_handle();
      'seg: for seg in slice_li {
        let mut done = 0usize;
        while done < seg.len {
          // An appending write accepts any offset; a positional one keeps each
          // request inside the signed file offset and the 32-bit kernel count.
          let mut chunk = (seg.len - done).min(MAX_RW_LEN);
          if !append {
            if cur_off >= MAX_OFF {
              break 'seg;
            }
            chunk = chunk.min(usize::try_from(MAX_OFF - cur_off).unwrap_or(usize::MAX));
          }
          let chunk32 = chunk as u32;
          // SAFETY: `done` stays below `seg.len`, so the pointer remains inside
          // the same allocation.
          let chunk_ptr = unsafe { seg.ptr.add(done).cast_mut() };
          let slot_off = if append { u64::MAX } else { cur_off };
          let (res, (hold_back, _)) = submit_file_ov(
            self,
            FileOv {
              handle,
              slot_off,
              len: chunk32,
              skip_iocp,
            },
            (hold, Rc::clone(&file_rc)),
            |ov| {
              let mut got = 0u32;
              // SAFETY: `chunk_ptr` names `chunk32` readable bytes kept alive by
              // the payload, and `ov` is the overlay of the slot just allocated.
              let ok = unsafe { WriteFile(handle, chunk_ptr, chunk32, &raw mut got, ov) };
              if ok != 0 {
                Ok(got)
              } else {
                Err(IoError::from(io::Error::last_os_error()))
              }
            },
          )
          .await;
          hold = hold_back;
          match res {
            Ok(0) => break 'seg,
            Ok(n) => {
              let n = n.min(chunk);
              total = total.saturating_add(n);
              done += n;
              if !append {
                cur_off = cur_off.saturating_add(n as u64);
              }
              if n < chunk {
                break 'seg;
              }
            }
            Err(err) => {
              // SAFETY: the payload owns the live token from `into_raw_vec`.
              let out_buf = unsafe { <B as IoVecBuf>::from_raw(hold.disarm()) };
              if total > 0 {
                return (Ok(total), out_buf);
              }
              return (Err(err), out_buf);
            }
          }
        }
      }
      // SAFETY: the payload owns the live token from `into_raw_vec`.
      let out_buf = unsafe { <B as IoVecBuf>::from_raw(hold.disarm()) };
      (Ok(total), out_buf)
    }
  }

  async fn file_try_lock_range(
    &self,
    file: &Self::File,
    off: u64,
    len: u64,
    exclusive: bool,
  ) -> IoResult<bool> {
    let valid = off.checked_add(len).is_some_and(|end| end <= MAX_OFF);
    let file_rc = self.file_target(file)?;
    if !valid {
      return Err(range_error());
    }
    let handle = OffloadHandle::new(&file_rc);
    let offload = self.offload()?;
    offload
      .run_blocking_with(file_rc, move || {
        // SAFETY: zeroed `OVERLAPPED` specifies the lock range offset below.
        let mut ov = unsafe { mem::zeroed::<OVERLAPPED>() };
        ov.Anonymous.Anonymous.Offset = off as u32;
        ov.Anonymous.Anonymous.OffsetHigh = (off >> 32) as u32;
        let flag = LOCKFILE_FAIL_IMMEDIATELY
          | if exclusive {
            LOCKFILE_EXCLUSIVE_LOCK
          } else {
            0
          };
        let len_lo = len as u32;
        let len_hi = (len >> 32) as u32;
        // SAFETY: `handle` stays pinned by `file_rc`.
        if unsafe { LockFileEx(handle.raw(), flag, 0, len_lo, len_hi, &raw mut ov) } != 0 {
          Ok(true)
        } else {
          let err = IoError::from(io::Error::last_os_error());
          if err.raw_os_error() == Some(ERROR_LOCK_VIOLATION as i32) {
            Ok(false)
          } else {
            Err(err)
          }
        }
      })
      .await
      .0
  }

  async fn file_unlock_range(&self, file: &Self::File, off: u64, len: u64) -> IoResult<()> {
    let valid = off.checked_add(len).is_some_and(|end| end <= MAX_OFF);
    let file_rc = self.file_target(file)?;
    if !valid {
      return Err(range_error());
    }
    let handle = OffloadHandle::new(&file_rc);
    let offload = self.offload()?;
    offload
      .run_blocking_with(file_rc, move || {
        // SAFETY: zeroed `OVERLAPPED` specifies the unlock offset.
        let mut ov = unsafe { mem::zeroed::<OVERLAPPED>() };
        ov.Anonymous.Anonymous.Offset = off as u32;
        ov.Anonymous.Anonymous.OffsetHigh = (off >> 32) as u32;
        // SAFETY: `handle` stays pinned by `file_rc`.
        if unsafe { UnlockFileEx(handle.raw(), 0, len as u32, (len >> 32) as u32, &raw mut ov) }
          == 0
        {
          Err(IoError::from(io::Error::last_os_error()))
        } else {
          Ok(())
        }
      })
      .await
      .0
  }

  async fn fs_read_link(&self, path: PathView<'_>) -> IoResult<PathOwned> {
    let owned = path.to_path_buf();
    let offload = self.offload()?;
    offload
      .run_blocking(move || {
        fs::read_link(&owned)
          .map(|path| PathOwned::from(path.as_path()))
          .map_err(IoError::from)
      })
      .await
  }

  async fn fs_symlink(&self, src: PathView<'_>, dst: PathView<'_>) -> IoResult<()> {
    let src = src.to_path_buf();
    let dst = dst.to_path_buf();
    let offload = self.offload()?;
    offload
      .run_blocking(move || {
        let is_dir = fs::metadata(&src).is_ok_and(|m| m.is_dir());
        if is_dir {
          win_fs::symlink_dir(&src, &dst).map_err(IoError::from)
        } else {
          win_fs::symlink_file(&src, &dst).map_err(IoError::from)
        }
      })
      .await
  }

  async fn fs_hard_link(&self, src: PathView<'_>, dst: PathView<'_>) -> IoResult<()> {
    let src = src.to_path_buf();
    let dst = dst.to_path_buf();
    let offload = self.offload()?;
    offload
      .run_blocking(move || fs::hard_link(&src, &dst).map_err(IoError::from))
      .await
  }

  async fn fs_set_time(
    &self,
    path: PathView<'_>,
    atime_ns: Option<i64>,
    mtime_ns: Option<i64>,
  ) -> IoResult<()> {
    let wide = path_view_to_wide(path)?;
    let offload = self.offload()?;
    offload
      .run_blocking(move || {
        // SAFETY: `wide` is NUL-terminated UTF-16.
        let raw = unsafe {
          CreateFileW(
            wide.as_ptr(),
            FILE_WRITE_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            ptr::null_mut(),
          )
        };
        if raw == INVALID_HANDLE_VALUE {
          return Err(IoError::from(io::Error::last_os_error()));
        }
        // SAFETY: newly opened exclusive handle.
        let owned = unsafe { OwnedHandle::from_raw_handle(raw) };
        let at = atime_ns.map(ns_to_filetime);
        let mt = mtime_ns.map(ns_to_filetime);
        let at_ptr = at.as_ref().map_or(ptr::null(), ptr::from_ref);
        let mt_ptr = mt.as_ref().map_or(ptr::null(), ptr::from_ref);
        // SAFETY: `owned` stays live across `SetFileTime`.
        if unsafe { SetFileTime(owned.as_raw_handle(), ptr::null(), at_ptr, mt_ptr) } == 0 {
          Err(IoError::from(io::Error::last_os_error()))
        } else {
          Ok(())
        }
      })
      .await
  }
}
