//! Generic file-handle operations.

use std::{
  future::Future,
  io,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  rc::Rc,
  time::Instant,
};

use hio_posix::{
  err::{cancelled_error, invalid_input, iov_limit_err, range_error, retry_eintr},
  fs::{
    MAX_OFF, MAX_RW_LEN, advise_fd, alloc_range, build_flock, fd_is_append, open_file, open_flag,
    stat_retry, stat_to_file_stat, sync_fd, try_lock_fd, unlock_fd,
  },
  guard::{check_raw_fd, set_cloexec},
};
use hio_slab::{BufRawGuard, VecMutRawGuard, VecRawGuard};
use hio_trait::{
  Advise, BufResult, FileStat, IoBuf, IoBufMut, IoError, IoResult, IoSliceMutRaw, IoSliceRaw,
  IoVecBuf, IoVecBufMut, OpenOpt, PathView, SyncMode,
  text::{TXT_FILE_CLOSED, TXT_FOREIGN_FILE, TXT_NO_ACCESS},
};
use libc::{F_RDLCK, F_UNLCK, F_WRLCK, c_int, c_short, fstat, ftruncate, off_t};

use super::host::{FsBlockHost, IOV_CAP, TXT_OPEN_NO_FD, file_target, run_fd_blocking};
use crate::{
  file::BlockFile,
  pool::{FsOp, FsOutcome, INLINE_IOV_CAP, OpenPath},
};

/// Path preparation for [`file_open`]: pooled C path for inline open, or worker job.
enum OpenPrep {
  /// Fast core-thread inline path once worker opens proved fast.
  Inline(Box<OpenPath>, c_int, libc::c_uint),
  /// Pooled worker job for initial timing probe or slow filesystems.
  Worker(FsOp),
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
  let prep = match (&flag_mode, no_access) {
    (Ok((flag, mode)), false) => {
      if let Some(pool) = started_pool.filter(|pool| pool.open_inline_now()) {
        let mut inline_path = pool.take_path_box();
        Some(match inline_path.fill(path.as_path()) {
          Ok(()) => Ok(OpenPrep::Inline(inline_path, *flag, *mode)),
          Err(err) => {
            pool.recycle_path_box(inline_path);
            Err(err)
          }
        })
      } else {
        Some(
          FsOp::open_with_pool(
            started_pool.map(|pool| &**pool),
            &path,
            *flag,
            *mode,
            direct,
            no_cache,
          )
          .map(OpenPrep::Worker),
        )
      }
    }
    _ => None,
  };
  let append = opt.append;
  let driver = Rc::downgrade(host.owner());
  async move {
    let Some(prep) = prep else {
      // A rejected flag pair reports its own reason; anything else is the
      // no-access request the caller made.
      return Err(match flag_mode {
        Err(err) => err,
        Ok(_) => invalid_input(TXT_NO_ACCESS),
      });
    };
    let prep = prep?;
    let pool = match started_pool {
      Some(pool) => pool,
      None => host.fs_pool()?,
    };
    let (outcome, ()) = match prep {
      OpenPrep::Inline(inline_path, flag, mode) => {
        let started = Instant::now();
        let opened = open_file(inline_path.as_c_str(), flag, mode, direct, no_cache);
        pool.recycle_path_box(inline_path);
        pool.note_open_time(started.elapsed());
        let staged = opened.map_or_else(FsOutcome::Err, FsOutcome::Opened);
        pool.complete_inline(staged, ()).await
      }
      OpenPrep::Worker(op) => {
        let res = pool.submit(op, ()).await;
        if pool.open_time_needed() {
          pool.note_open_time(pool.last_worker_open_dur());
        }
        res
      }
    };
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
    // SAFETY: `raw` is the token of the matching `into_raw_mut` call and is un-restored.
    let guard = unsafe { BufRawGuard::<B>::new(raw) };
    // SAFETY: `guard` keeps the destination allocation alive and owns its only
    // token, `fd_rc` keeps the descriptor from being closed, and both travel as
    // the owner of the submitted job, so the worker writes `ptr..ptr + len`
    // without an alias until the completion is drained or the orphan drops.
    let op = unsafe { FsOp::read_at(fd_rc.as_raw_fd(), ptr, len, off) };
    let (outcome, (guard, _fd_rc)) = pool.submit(op, (guard, fd_rc)).await;
    // SAFETY: `guard` owns the only token produced by the decomposition above.
    let mut buf = unsafe { guard.into_buf() };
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
    // SAFETY: `raw` is the token of the matching `into_raw` call and is un-restored.
    let guard = unsafe { BufRawGuard::<B>::new(raw) };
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
    // SAFETY: `guard` owns the only token produced by the decomposition above.
    (outcome.into_cnt(), unsafe { guard.into_buf() })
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
    // SAFETY: `raw` is the token of the matching `into_raw_mut_vec` call and is un-restored.
    let guard = unsafe { VecMutRawGuard::<B>::new(raw) };
    if wrote > IOV_CAP || c_int::try_from(wrote).is_err() {
      // SAFETY: `guard` owns the only token produced by the decomposition above.
      return (Err(iov_limit_err()), unsafe { guard.into_vec() });
    }
    let raw_fd = fd_rc.as_raw_fd();
    // SAFETY: `raw_fd` is pinned by `fd_rc`, and every segment of
    // `slice_li[..wrote]` stays valid and writable through `guard` until the
    // pool job drains or joins.
    let op = unsafe { FsOp::readv_at_with_pool(Some(&**pool), raw_fd, &slice_li[..wrote], off) };
    let (outcome, (guard, _fd_rc)) = pool.submit(op, (guard, fd_rc)).await;
    let res = outcome.into_cnt();
    // SAFETY: `guard` owns the only token produced by the decomposition above.
    let mut out_buf = unsafe { guard.into_vec() };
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
    // SAFETY: `raw` is the token of the matching `into_raw_vec` call and is un-restored.
    let guard = unsafe { VecRawGuard::<B>::new(raw) };
    if wrote > IOV_CAP || c_int::try_from(wrote).is_err() {
      // SAFETY: `guard` owns the only token produced by the decomposition above.
      return (Err(iov_limit_err()), unsafe { guard.into_vec() });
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
    // SAFETY: `guard` owns the only token produced by the decomposition above.
    (outcome.into_cnt(), unsafe { guard.into_vec() })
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
