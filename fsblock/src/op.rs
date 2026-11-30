//! Generic file operations layered on the shared blocking pool.
//!
//! Each readiness backend implements [`FsBlockHost`] for its driver and forwards
//! the `FsDriver` and `FsExtDriver` contract here, so the POSIX calls, the
//! pool handoff, the cancellation-safe buffer guards and the macOS/Linux cache
//! differences live in one place.

use std::{
  future::Future,
  io,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  rc::Rc,
};

use hio_posix::{
  err::{cancelled_error, invalid_input, iov_limit_err, range_error, retry_eintr},
  fs::{
    MAX_OFF, MAX_RW_LEN, MODE_DIR, advise_fd, alloc_range, build_flock, fd_is_append,
    hard_link_path, open_flag, path_to_cstring, read_dir_entry_li, read_link, set_time, stat_retry,
    stat_to_file_stat, symlink_path, sync_dir, sync_fd, try_lock_fd, unlock_fd,
  },
  guard::{check_raw_fd, set_cloexec},
};
use hio_trait::{
  Advise, BufResult, DirEntry, FileStat, IoBuf, IoBufMut, IoError, IoResult, IoSliceMutRaw,
  IoSliceRaw, IoVecBuf, IoVecBufMut, OpenOpt, PathOwned, PathView, SyncMode,
  text::{TXT_FILE_CLOSED, TXT_FOREIGN_FILE, TXT_NO_ACCESS},
};
use libc::{
  F_RDLCK, F_UNLCK, F_WRLCK, c_int, c_short, fstat, ftruncate, mkdir, off_t, rename, rmdir, stat,
  unlink,
};

use crate::{
  file::BlockFile,
  guard::{BufGuard, VecGuard, VecMutGuard},
  pool::{FsOp, FsOutcome, FsPool, INLINE_IOV_CAP},
};

/// Kernel cap of one scatter/gather call.
#[cfg(target_os = "macos")]
const IOV_CAP: usize = libc::IOV_MAX as usize;
/// Kernel cap of one scatter/gather call on a non-Darwin target.
#[cfg(not(target_os = "macos"))]
const IOV_CAP: usize = libc::UIO_MAXIOV as usize;

/// Message returned when an open job finished without a descriptor.
const TXT_OPEN_NO_FD: &str = "open finished without a descriptor";

/// Backend state the generic file operations need from a readiness driver.
///
/// An implementation hands out the loop the handle belongs to and the lazily
/// started disk pool of that loop, so one operation body serves every backend
/// without naming its concrete driver type.
pub trait FsBlockHost {
  /// Type wrapped in the weak reference of a [`BlockFile`].
  type Owner;

  /// Owner shared with the file handles adopted by this loop.
  fn owner(&self) -> &Rc<Self::Owner>;

  /// Whether the disk pool of this loop has been started.
  fn fs_pool_started(&self) -> bool;

  /// Disk pool of this loop, started on its first file operation.
  fn fs_pool(&self) -> IoResult<&Rc<FsPool>>;

  /// Widens an allocation request to the granularity the platform requires.
  ///
  /// Darwin `F_PREALLOCATE` works on whole file-system blocks, so its host
  /// rounds the span; every other host keeps the exact requested range.
  #[inline]
  fn alloc_span(off: u64, len: u64) -> (u64, u64) {
    (off, len)
  }
}

/// Runs `f` on the disk worker against the descriptor of `fd_rc`.
///
/// The job carries `fd_rc` as its payload, so the core keeps the descriptor
/// open for the whole call without a duplicate: an in-flight operation pins it
/// even when the future is cancelled and the caller drops its handle.
pub async fn run_fd_blocking<T: Send + 'static>(
  pool: &Rc<FsPool>,
  fd_rc: Rc<OwnedFd>,
  f: impl FnOnce(RawFd) -> IoResult<T> + Send + 'static,
) -> IoResult<T> {
  let raw_fd = fd_rc.as_raw_fd();
  pool.run_blocking_with(fd_rc, move || f(raw_fd)).await
}

/// Adopts the descriptor of `file` for one operation of `host`.
pub fn file_target<H: FsBlockHost>(host: &H, file: &BlockFile<H::Owner>) -> IoResult<Rc<OwnedFd>> {
  if !file.belongs_to(host.owner()) {
    return Err(invalid_input(TXT_FOREIGN_FILE));
  }
  file.cloned_fd()
}

/// Opens one path and adopts the descriptor under `host`.
pub fn file_open<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
  opt: OpenOpt,
) -> impl Future<Output = IoResult<BlockFile<H::Owner>>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  // The path and the flags are settled before the future is built, so `'b`
  // never reaches the returned value and a short path stays inline in the job.
  let no_access = !opt.read && !opt.write && !opt.append;
  let flag_mode = open_flag(&opt);
  let direct = opt.direct;
  let no_cache = opt.no_cache;
  // An idle buffer is reused only when the pool already runs; the pool itself
  // is still started lazily by the first submitted operation. The same handle
  // then serves the submission, so a running loop resolves the pool once per
  // open instead of once before and once inside the future. A rejected call
  // takes no buffer from the pool because it never reaches the worker.
  let started_pool = if no_access || !host.fs_pool_started() {
    None
  } else {
    host.fs_pool().ok()
  };
  let op = flag_mode.as_ref().ok().and_then(|(flag, mode)| {
    (!no_access).then(|| {
      FsOp::open_with_pool(
        started_pool.map(|pool| &**pool),
        &path,
        *flag,
        *mode,
        direct,
        no_cache,
      )
    })
  });
  let append = opt.append;
  let driver = Rc::downgrade(host.owner());
  async move {
    let Some(op) = op else {
      // A rejected flag pair reports its own reason; anything else is the
      // no-access request the caller made.
      return Err(match flag_mode {
        Err(err) => err,
        Ok(_) => invalid_input(TXT_NO_ACCESS),
      });
    };
    let op = op?;
    let pool = match started_pool {
      Some(pool) => pool,
      None => host.fs_pool()?,
    };
    let (outcome, ()) = pool.submit(op, ()).await;
    let owned = match outcome {
      FsOutcome::Opened(fd) => fd,
      FsOutcome::Err(err) => return Err(err),
      FsOutcome::Cancelled => return Err(cancelled_error()),
      // An open job always answers with a descriptor or an error.
      FsOutcome::Ok(_) => {
        return Err(IoError::from(io::Error::other(TXT_OPEN_NO_FD)));
      }
    };
    Ok(BlockFile::from_owned_fd(owned, append, driver))
  }
}

/// Reads at `off` into `buf`.
pub fn file_read_at<'a, H, B>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  buf: B,
  off: u64,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B>
where
  H: FsBlockHost,
  B: IoBufMut,
{
  let target = file_target(host, file);
  let bad_off = off > MAX_OFF;
  async move {
    let fd_rc = match target {
      Ok(fd_rc) => fd_rc,
      Err(err) => return (Err(err), buf),
    };
    if bad_off {
      return (Err(range_error()), buf);
    }
    let cap = buf.buf_cap();
    if cap == 0 {
      return (Ok(0), buf);
    }
    let pool = match host.fs_pool() {
      Ok(pool) => pool,
      Err(err) => return (Err(err), buf),
    };
    // The kernel reports a byte count in a signed word, so a wider buffer is
    // offered only its representable prefix and the caller sees a short read.
    let len = cap.min(MAX_RW_LEN);
    let (raw, ptr, _cap) = buf.into_raw_mut();
    let guard = BufGuard::<B>::new(raw);
    // SAFETY: `guard` keeps the destination allocation alive and owns its only
    // token, `fd_rc` keeps the descriptor from being closed, and both travel as
    // the owner of the submitted job, so the worker writes `ptr..ptr + len`
    // without an alias until the completion is drained or the orphan drops.
    let op = unsafe { FsOp::read_at(fd_rc.as_raw_fd(), ptr, len, off) };
    let (outcome, (guard, _fd_rc)) = pool.submit(op, (guard, fd_rc)).await;
    let mut buf = guard.restore();
    match outcome.into_cnt() {
      Ok(n) => {
        // SAFETY: the kernel initialized `n` bytes of the offered capacity and
        // `n <= len <= cap`, so the visible prefix stays within the buffer.
        unsafe { buf.set_len(n) };
        (Ok(n), buf)
      }
      // A cancelled job never started, so the destination still holds the
      // bytes it arrived with.
      Err(err) => (Err(err), buf),
    }
  }
}

/// Writes at `off` from `buf`.
pub fn file_write_at<'a, H, B>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  buf: B,
  off: u64,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B>
where
  H: FsBlockHost,
  B: IoBuf,
{
  let target = file_target(host, file);
  let bad_off = off > MAX_OFF;
  let append = file.is_append();
  async move {
    let fd_rc = match target {
      Ok(fd_rc) => fd_rc,
      Err(err) => return (Err(err), buf),
    };
    if bad_off {
      return (Err(range_error()), buf);
    }
    let len = buf.buf_len();
    if len == 0 {
      return (Ok(0), buf);
    }
    let pool = match host.fs_pool() {
      Ok(pool) => pool,
      Err(err) => return (Err(err), buf),
    };
    let len = len.min(MAX_RW_LEN);
    let (raw, ptr, _len) = buf.into_raw();
    let guard = BufGuard::<B>::new(raw);
    let raw_fd = fd_rc.as_raw_fd();
    // An appending handle must use `write`, because `pwrite` strips `O_APPEND`
    // on XNU and the offset would overwrite the file.
    let op = if append {
      // SAFETY: `guard` keeps the source allocation alive and owns its only
      // token, `fd_rc` keeps the descriptor from being closed, and both travel
      // as the owner of the submitted job, so the worker reads `ptr..ptr + len`
      // without an alias until the completion is drained or the orphan drops.
      unsafe { FsOp::write_append(raw_fd, ptr, len) }
    } else {
      // SAFETY: forwarded from the note above.
      unsafe { FsOp::write_at(raw_fd, ptr, len, off) }
    };
    let (outcome, (guard, _fd_rc)) = pool.submit(op, (guard, fd_rc)).await;
    (outcome.into_cnt(), guard.restore())
  }
}

/// Flushes `file` at the requested durability level.
pub fn file_sync<'a, H>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  mode: SyncMode,
) -> impl Future<Output = IoResult<()>> + use<'a, H>
where
  H: FsBlockHost,
{
  let target = file_target(host, file);
  async move {
    let fd_rc = target?;
    let pool = host.fs_pool()?;
    run_fd_blocking(pool, fd_rc, move |fd| sync_fd(fd, mode)).await
  }
}

/// Truncates or extends `file` to `len` bytes.
pub fn file_set_len<'a, H>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  len: u64,
) -> impl Future<Output = IoResult<()>> + use<'a, H>
where
  H: FsBlockHost,
{
  let target = file_target(host, file);
  async move {
    let fd_rc = target?;
    if len > MAX_OFF {
      return Err(range_error());
    }
    let pool = host.fs_pool()?;
    run_fd_blocking(pool, fd_rc, move |fd| {
      // SAFETY: `fd` is the live descriptor kept open by the job payload and
      // `len` was narrowed to the signed offset type above.
      retry_eintr(|| unsafe { ftruncate(fd, len as off_t) }).map(|_| ())
    })
    .await
  }
}

/// Reserves storage for `len` bytes from `off` without extending the file.
pub fn file_alloc<'a, H>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  off: u64,
  len: u64,
) -> impl Future<Output = IoResult<()>> + use<'a, H>
where
  H: FsBlockHost,
{
  let target = file_target(host, file);
  async move {
    let fd_rc = target?;
    let (off, len) = H::alloc_span(off, len);
    let end = off.checked_add(len).filter(|&end| end <= MAX_OFF);
    if end.is_none() {
      return Err(range_error());
    }
    if len == 0 {
      return Ok(());
    }
    let pool = host.fs_pool()?;
    run_fd_blocking(pool, fd_rc, move |fd| alloc_range(fd, off, len)).await
  }
}

/// Applies an access-pattern hint to `len` bytes from `off`.
pub fn file_advise<'a, H>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  off: u64,
  len: u64,
  mode: Advise,
) -> impl Future<Output = IoResult<()>> + use<'a, H>
where
  H: FsBlockHost,
{
  let target = file_target(host, file);
  async move {
    let fd_rc = target?;
    if off > MAX_OFF {
      return Err(range_error());
    }
    #[cfg(target_os = "macos")]
    {
      // Darwin has no call that drops a page range, so the request is already
      // satisfied and never reaches the disk worker.
      if matches!(mode, Advise::DontNeed) {
        return Ok(());
      }
    }
    let pool = host.fs_pool()?;
    run_fd_blocking(pool, fd_rc, move |fd| advise_fd(fd, off, len, mode)).await
  }
}

/// Reads metadata of an open `file`.
pub fn file_stat<'a, H>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
) -> impl Future<Output = IoResult<FileStat>> + use<'a, H>
where
  H: FsBlockHost,
{
  let target = file_target(host, file);
  async move {
    let fd_rc = target?;
    let pool = host.fs_pool()?;
    run_fd_blocking(pool, fd_rc, |fd| {
      let st = stat_retry(|slot| {
        // SAFETY: `slot` is the writable `stat` slot of `stat_retry` and `fd`
        // is the live descriptor kept open by the job payload.
        unsafe { fstat(fd, slot) }
      })?;
      Ok(stat_to_file_stat(&st))
    })
    .await
  }
}

/// Releases a file handle.
pub fn file_close<'a, H>(
  host: &'a H,
  mut file: BlockFile<H::Owner>,
) -> impl Future<Output = IoResult<()>> + use<'a, H>
where
  H: FsBlockHost,
{
  // The handle stops naming the descriptor before the close is submitted, so
  // no later operation of this loop can reach it. A rejected handle is consumed
  // as well: its descriptor is released when this body drops it, even though
  // the future reports why the close was refused.
  let detached = if file.belongs_to(host.owner()) {
    file
      .detach_fd()
      .ok_or_else(|| invalid_input(TXT_FILE_CLOSED))
  } else {
    Err(invalid_input(TXT_FOREIGN_FILE))
  };
  async move {
    let fd_rc = detached?;
    let pool = host.fs_pool()?;
    match Rc::into_inner(fd_rc) {
      // A release can block on a network file system, so the last owner hands
      // the descriptor to the worker instead of closing it on the core.
      Some(owned) => {
        let (outcome, ()) = pool.submit(FsOp::close(owned), ()).await;
        outcome.into_cnt().map(|_| ())
      }
      // An in-flight operation still holds a clone; the descriptor closes when
      // that last owner drops on this core after the completion is drained.
      None => Ok(()),
    }
  }
}

/// Reads metadata of `path` without opening it as a file.
pub fn fs_stat<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<FileStat>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        let st = stat_retry(|slot| {
          // SAFETY: `slot` is the writable `stat` slot of `stat_retry` and
          // `path` owns a NUL-terminated buffer alive for the call.
          unsafe { stat(path.as_ptr(), slot) }
        })?;
        Ok(stat_to_file_stat(&st))
      })
      .await
  }
}

/// Creates one directory.
pub fn fs_mkdir<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        retry_eintr(|| {
          // SAFETY: `path` owns a NUL-terminated buffer alive for the call and
          // the permission bits are the only argument `mkdir` reads.
          unsafe { mkdir(path.as_ptr(), MODE_DIR) }
        })
        .map(|_| ())
      })
      .await
  }
}

/// Creates a directory together with any missing parent.
pub async fn fs_mkdir_all<H: FsBlockHost>(host: &H, path: PathView<'_>) -> IoResult<()> {
  if path.is_empty() {
    return Ok(());
  }
  match fs_mkdir(host, path).await {
    Ok(()) => Ok(()),
    // An existing entry is fine only when it is the directory the caller asked
    // for; a file in its place is the original error.
    Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
      if fs_stat(host, path).await?.is_dir {
        Ok(())
      } else {
        Err(err)
      }
    }
    // A missing parent is the only other recoverable outcome. Walking upwards
    // collects the missing entries until an existing ancestor is reached, and
    // only the collected entries are created, so nothing above the requested
    // tree, such as `/` or a read-only mount, is touched.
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
        match fs_mkdir(host, cur.as_view()).await {
          Ok(()) => break,
          Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if fs_stat(host, cur.as_view()).await?.is_dir {
              break;
            }
            return Err(e);
          }
          Err(e) if e.kind() == io::ErrorKind::NotFound => missing_li.push(cur.clone()),
          Err(e) => return Err(e),
        }
      }
      // The probe collected the missing entries deepest first; creating them in
      // reverse order restores the parent-before-child sequence.
      for dir in missing_li.into_iter().rev() {
        match fs_mkdir(host, dir.as_view()).await {
          Ok(()) => {}
          Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            if !fs_stat(host, dir.as_view()).await?.is_dir {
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

/// Removes one file.
pub fn fs_unlink<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        retry_eintr(|| {
          // SAFETY: `path` owns a NUL-terminated buffer alive for the call and
          // `unlink` takes no other argument.
          unsafe { unlink(path.as_ptr()) }
        })
        .map(|_| ())
      })
      .await
  }
}

/// Removes one empty directory.
pub fn fs_rmdir<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        retry_eintr(|| {
          // SAFETY: `path` owns a NUL-terminated buffer alive for the call and
          // `rmdir` takes no other argument.
          unsafe { rmdir(path.as_ptr()) }
        })
        .map(|_| ())
      })
      .await
  }
}

/// Renames `src` to `dst`, replacing an existing target.
pub fn fs_rename<'a, 'b, 'c, H>(
  host: &'a H,
  src: PathView<'b>,
  dst: PathView<'c>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c, H>
where
  H: FsBlockHost,
{
  let csrc = path_to_cstring(&src);
  let cdst = path_to_cstring(&dst);
  async move {
    let src = csrc?;
    let dst = cdst?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || {
        retry_eintr(|| {
          // SAFETY: both paths own NUL-terminated buffers alive for the call,
          // and `rename` reads nothing else.
          unsafe { rename(src.as_ptr(), dst.as_ptr()) }
        })
        .map(|_| ())
      })
      .await
  }
}

/// Flushes a directory entry so a creation or rename survives a crash.
pub fn fs_sync_dir<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let path = cpath?;
    let pool = host.fs_pool()?;
    pool.run_blocking(move || sync_dir(&path)).await
  }
}

/// Lists `path` in the order the backend returns entries.
pub fn fs_read_dir<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<Vec<DirEntry>>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let path = path.to_path_buf();
  async move {
    let pool = host.fs_pool()?;
    pool.run_blocking(move || read_dir_entry_li(&path)).await
  }
}

/// Adopts a pre-opened native file handle under `host`.
///
/// # Safety
///
/// `raw` must be an open descriptor whose exclusive ownership moves into the
/// returned handle on success; an invalid descriptor is rejected without
/// closing an unrelated handle.
pub unsafe fn file_from_raw<H: FsBlockHost>(host: &H, raw: RawFd) -> IoResult<BlockFile<H::Owner>> {
  check_raw_fd(raw)?;
  let append = fd_is_append(raw)?;
  // SAFETY: caller transferred exclusive ownership of the validated open
  // descriptor.
  let owned = unsafe { OwnedFd::from_raw_fd(raw) };
  let _ = set_cloexec(owned.as_raw_fd());
  Ok(BlockFile::from_owned_fd(
    owned,
    append,
    Rc::downgrade(host.owner()),
  ))
}

/// Scatter-gather positional read into `buf` at offset `off`.
pub fn file_readv_at<'a, H, B>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  buf: B,
  off: u64,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B>
where
  H: FsBlockHost,
  B: IoVecBufMut,
{
  let target = file_target(host, file);
  async move {
    let fd_rc = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), buf),
    };
    if off > MAX_OFF {
      return (Err(range_error()), buf);
    }
    let vec_len = buf.vec_len();
    if vec_len == 0 || buf.total_cap() == 0 {
      return (Ok(0), buf);
    }
    if vec_len > IOV_CAP {
      return (Err(iov_limit_err()), buf);
    }
    let pool = match host.fs_pool() {
      Ok(pool) => pool,
      Err(err) => return (Err(err), buf),
    };
    // Keep the slice table on the stack for the common short vector; only a
    // vector wider than the inline table needs the heap.
    let mut stack_li = [IoSliceMutRaw::EMPTY; INLINE_IOV_CAP];
    let mut spill_li;
    let slice_li: &mut [IoSliceMutRaw] = if vec_len <= INLINE_IOV_CAP {
      &mut stack_li[..vec_len]
    } else {
      spill_li = vec![IoSliceMutRaw::EMPTY; vec_len];
      &mut spill_li
    };
    let (raw, wrote) = buf.into_raw_mut_vec(&mut *slice_li);
    let guard = VecMutGuard::<B>::new(raw);
    if wrote > IOV_CAP || c_int::try_from(wrote).is_err() {
      return (Err(iov_limit_err()), guard.restore());
    }
    let raw_fd = fd_rc.as_raw_fd();
    // SAFETY: `raw_fd` is pinned by `fd_rc`, and every segment of
    // `slice_li[..wrote]` stays valid and writable through `guard` until the
    // pool job drains or joins.
    let op = unsafe { FsOp::readv_at_with_pool(Some(&**pool), raw_fd, &slice_li[..wrote], off) };
    let (outcome, (guard, _fd_rc)) = pool.submit(op, (guard, fd_rc)).await;
    let res = outcome.into_cnt();
    let mut out_buf = guard.restore();
    if let Ok(n) = res {
      // SAFETY: `preadv` initialized `n` bytes across `out_buf` slices.
      unsafe { out_buf.set_vec_len(n) };
    }
    (res, out_buf)
  }
}

/// Scatter-gather positional write from `buf` at offset `off`.
pub fn file_writev_at<'a, H, B>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  buf: B,
  off: u64,
) -> impl Future<Output = BufResult<usize, B>> + use<'a, H, B>
where
  H: FsBlockHost,
  B: IoVecBuf,
{
  let target = file_target(host, file);
  let append = file.is_append();
  async move {
    let fd_rc = match target {
      Ok(fd) => fd,
      Err(err) => return (Err(err), buf),
    };
    if off > MAX_OFF {
      return (Err(range_error()), buf);
    }
    let vec_len = buf.vec_len();
    if vec_len == 0 || buf.total_len() == 0 {
      return (Ok(0), buf);
    }
    if vec_len > IOV_CAP {
      return (Err(iov_limit_err()), buf);
    }
    let pool = match host.fs_pool() {
      Ok(pool) => pool,
      Err(err) => return (Err(err), buf),
    };
    // Keep the slice table on the stack for the common short vector; only a
    // vector wider than the inline table needs the heap.
    let mut stack_li = [IoSliceRaw::EMPTY; INLINE_IOV_CAP];
    let mut spill_li;
    let slice_li: &mut [IoSliceRaw] = if vec_len <= INLINE_IOV_CAP {
      &mut stack_li[..vec_len]
    } else {
      spill_li = vec![IoSliceRaw::EMPTY; vec_len];
      &mut spill_li
    };
    let (raw, wrote) = buf.into_raw_vec(&mut *slice_li);
    let guard = VecGuard::<B>::new(raw);
    if wrote > IOV_CAP || c_int::try_from(wrote).is_err() {
      return (Err(iov_limit_err()), guard.restore());
    }
    let raw_fd = fd_rc.as_raw_fd();
    // An appending handle must use `writev`, because `pwritev` strips
    // `O_APPEND` on XNU and the offset would overwrite the file.
    let op = if append {
      // SAFETY: `raw_fd` is pinned by `fd_rc`, and every segment of
      // `slice_li[..wrote]` stays valid and readable through `guard` until the
      // pool job drains or joins.
      unsafe { FsOp::writev_append_with_pool(Some(&**pool), raw_fd, &slice_li[..wrote]) }
    } else {
      // SAFETY: forwarded from the note above.
      unsafe { FsOp::writev_at_with_pool(Some(&**pool), raw_fd, &slice_li[..wrote], off) }
    };
    let (outcome, (guard, _fd_rc)) = pool.submit(op, (guard, fd_rc)).await;
    (outcome.into_cnt(), guard.restore())
  }
}

/// Attempts a non-blocking byte-range advisory lock.
pub fn file_try_lock_range<'a, H>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  off: u64,
  len: u64,
  exclusive: bool,
) -> impl Future<Output = IoResult<bool>> + use<'a, H>
where
  H: FsBlockHost,
{
  let target = file_target(host, file);
  let fl_res = build_flock(
    off,
    len,
    if exclusive {
      F_WRLCK as c_short
    } else {
      F_RDLCK as c_short
    },
  );
  async move {
    let fd_rc = target?;
    let fl = fl_res?;
    let pool = host.fs_pool()?;
    run_fd_blocking(pool, fd_rc, move |fd| try_lock_fd(fd, &fl)).await
  }
}

/// Releases a previously held byte-range lock on `[off, off + len)`.
pub fn file_unlock_range<'a, H>(
  host: &'a H,
  file: &'a BlockFile<H::Owner>,
  off: u64,
  len: u64,
) -> impl Future<Output = IoResult<()>> + use<'a, H>
where
  H: FsBlockHost,
{
  let target = file_target(host, file);
  let fl_res = build_flock(off, len, F_UNLCK as c_short);
  async move {
    let fd_rc = target?;
    let fl = fl_res?;
    let pool = host.fs_pool()?;
    run_fd_blocking(pool, fd_rc, move |fd| unlock_fd(fd, &fl)).await
  }
}

/// Reads the target of symbolic link `path`.
pub fn fs_read_link<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
) -> impl Future<Output = IoResult<PathOwned>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let cpath = cpath?;
    let pool = host.fs_pool()?;
    pool.run_blocking(move || read_link(&cpath)).await
  }
}

/// Creates a symbolic link at `dst` pointing to `src`.
pub fn fs_symlink<'a, 'b, 'c, H>(
  host: &'a H,
  src: PathView<'b>,
  dst: PathView<'c>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c, H>
where
  H: FsBlockHost,
{
  let csrc = path_to_cstring(&src);
  let cdst = path_to_cstring(&dst);
  async move {
    let csrc = csrc?;
    let cdst = cdst?;
    let pool = host.fs_pool()?;
    pool.run_blocking(move || symlink_path(&csrc, &cdst)).await
  }
}

/// Creates a hard link at `dst` referring to existing `src`.
pub fn fs_hard_link<'a, 'b, 'c, H>(
  host: &'a H,
  src: PathView<'b>,
  dst: PathView<'c>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c, H>
where
  H: FsBlockHost,
{
  let csrc = path_to_cstring(&src);
  let cdst = path_to_cstring(&dst);
  async move {
    let csrc = csrc?;
    let cdst = cdst?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || hard_link_path(&csrc, &cdst))
      .await
  }
}

/// Sets access and modification timestamps without following a trailing link.
pub fn fs_set_time<'a, 'b, H>(
  host: &'a H,
  path: PathView<'b>,
  atime_ns: Option<i64>,
  mtime_ns: Option<i64>,
) -> impl Future<Output = IoResult<()>> + use<'a, 'b, H>
where
  H: FsBlockHost,
{
  let cpath = path_to_cstring(&path);
  async move {
    let cpath = cpath?;
    let pool = host.fs_pool()?;
    pool
      .run_blocking(move || set_time(&cpath, atime_ns, mtime_ns))
      .await
  }
}

/// Implements [`hio_trait::FsExtDriver`] for one blocking-file backend driver.
///
/// The readiness backends differ only in the driver type and the public file
/// handle they return, so one declarative expansion keeps the forwarded
/// contract from drifting between them.
#[macro_export]
macro_rules! fs_ext_driver_impl {
  ($driver:ty, $file:ty) => {
    impl ::hio_trait::FsExtDriver for $driver {
      type RawHandle = ::core::ffi::c_int;

      unsafe fn file_from_raw(&self, raw: Self::RawHandle) -> ::hio_trait::IoResult<Self::File> {
        // SAFETY: the caller transferred exclusive ownership of the validated
        // open descriptor, and `op::file_from_raw` takes that ownership over.
        unsafe { $crate::op::file_from_raw(self, raw) }.map(<$file>::from_block)
      }

      fn file_readv_at<'a, B: ::hio_trait::IoVecBufMut>(
        &'a self,
        file: &'a Self::File,
        buf: B,
        off: u64,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::op::file_readv_at(self, file.inner_block(), buf, off)
      }

      fn file_writev_at<'a, B: ::hio_trait::IoVecBuf>(
        &'a self,
        file: &'a Self::File,
        buf: B,
        off: u64,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::op::file_writev_at(self, file.inner_block(), buf, off)
      }

      fn file_try_lock_range<'a>(
        &'a self,
        file: &'a Self::File,
        off: u64,
        len: u64,
        exclusive: bool,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<bool>> + use<'a> {
        $crate::op::file_try_lock_range(self, file.inner_block(), off, len, exclusive)
      }

      fn file_unlock_range<'a>(
        &'a self,
        file: &'a Self::File,
        off: u64,
        len: u64,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a> {
        $crate::op::file_unlock_range(self, file.inner_block(), off, len)
      }

      fn fs_read_link<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<::hio_trait::PathOwned>>
      + use<'a, 'b> {
        $crate::op::fs_read_link(self, path)
      }

      fn fs_symlink<'a, 'b, 'c>(
        &'a self,
        src: ::hio_trait::PathView<'b>,
        dst: ::hio_trait::PathView<'c>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b, 'c> {
        $crate::op::fs_symlink(self, src, dst)
      }

      fn fs_hard_link<'a, 'b, 'c>(
        &'a self,
        src: ::hio_trait::PathView<'b>,
        dst: ::hio_trait::PathView<'c>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b, 'c> {
        $crate::op::fs_hard_link(self, src, dst)
      }

      fn fs_set_time<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
        atime_ns: Option<i64>,
        mtime_ns: Option<i64>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b> {
        $crate::op::fs_set_time(self, path, atime_ns, mtime_ns)
      }
    }
  };
}

/// Implements [`hio_trait::FsDriver`] for one blocking-file backend driver.
///
/// The readiness backends differ only in the driver type and the public file
/// handle they wrap, so one declarative expansion keeps the forwarded contract
/// from drifting between them, exactly like [`fs_ext_driver_impl`].
#[macro_export]
macro_rules! fs_driver_impl {
  ($driver:ty, $file:ty) => {
    impl ::hio_trait::FsDriver for $driver {
      type File = $file;

      fn file_open<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
        opt: ::hio_trait::OpenOpt,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<Self::File>> + use<'a, 'b>
      {
        let opened = $crate::op::file_open(self, path, opt);
        async move { opened.await.map(<$file>::from_block) }
      }

      fn file_read_at<'a, B: ::hio_trait::IoBufMut>(
        &'a self,
        file: &'a Self::File,
        buf: B,
        off: u64,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::op::file_read_at(self, file.inner_block(), buf, off)
      }

      fn file_write_at<'a, B: ::hio_trait::IoBuf>(
        &'a self,
        file: &'a Self::File,
        buf: B,
        off: u64,
      ) -> impl ::core::future::Future<Output = ::hio_trait::BufResult<usize, B>> + use<'a, B> {
        $crate::op::file_write_at(self, file.inner_block(), buf, off)
      }

      fn file_sync<'a>(
        &'a self,
        file: &'a Self::File,
        mode: ::hio_trait::SyncMode,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a> {
        $crate::op::file_sync(self, file.inner_block(), mode)
      }

      fn file_set_len<'a>(
        &'a self,
        file: &'a Self::File,
        len: u64,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a> {
        $crate::op::file_set_len(self, file.inner_block(), len)
      }

      fn file_alloc<'a>(
        &'a self,
        file: &'a Self::File,
        off: u64,
        len: u64,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a> {
        $crate::op::file_alloc(self, file.inner_block(), off, len)
      }

      fn file_advise<'a>(
        &'a self,
        file: &'a Self::File,
        off: u64,
        len: u64,
        mode: ::hio_trait::Advise,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a> {
        $crate::op::file_advise(self, file.inner_block(), off, len, mode)
      }

      fn file_stat<'a>(
        &'a self,
        file: &'a Self::File,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<::hio_trait::FileStat>> + use<'a>
      {
        $crate::op::file_stat(self, file.inner_block())
      }

      fn file_close<'a>(
        &'a self,
        file: Self::File,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a> {
        $crate::op::file_close(self, file.into_block())
      }

      fn fs_stat<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<::hio_trait::FileStat>>
      + use<'a, 'b> {
        $crate::op::fs_stat(self, path)
      }

      fn fs_mkdir<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b> {
        $crate::op::fs_mkdir(self, path)
      }

      fn fs_mkdir_all<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b> {
        $crate::op::fs_mkdir_all(self, path)
      }

      fn fs_unlink<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b> {
        $crate::op::fs_unlink(self, path)
      }

      fn fs_rmdir<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b> {
        $crate::op::fs_rmdir(self, path)
      }

      fn fs_rename<'a, 'b, 'c>(
        &'a self,
        src: ::hio_trait::PathView<'b>,
        dst: ::hio_trait::PathView<'c>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b, 'c> {
        $crate::op::fs_rename(self, src, dst)
      }

      fn fs_sync_dir<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<()>> + use<'a, 'b> {
        $crate::op::fs_sync_dir(self, path)
      }

      fn fs_read_dir<'a, 'b>(
        &'a self,
        path: ::hio_trait::PathView<'b>,
      ) -> impl ::core::future::Future<Output = ::hio_trait::IoResult<::std::vec::Vec<::hio_trait::DirEntry>>>
      + use<'a, 'b> {
        $crate::op::fs_read_dir(self, path)
      }
    }
  };
}
