#![cfg(all(target_os = "linux", feature = "fs"))]

//! Extended Linux file operations implementing [`FsExtDriver`] (`readv`/`writev`,
//! raw fd adoption, advisory locking, links and fixed-buffer I/O).

use std::{
  future::Future,
  mem::MaybeUninit,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  rc::Rc,
  time::Instant,
};

use hio_posix::{
  MAX_IOV_CNT,
  err::{iov_limit_err, range_error, retry_eintr, retry_eintr_size},
  fs::{
    MAX_OFF, build_flock, hard_link_path, path_to_cstring, read_link, set_time, symlink_path,
    try_lock_fd, unlock_fd,
  },
  guard::{check_raw_fd, set_cloexec},
};
use hio_slab::SlotKey;
use hio_trait::{
  BufResult, FsExtDriver, IoError, IoResult, IoSliceRaw, IoVecBuf, IoVecBufMut, PathOwned, PathView,
};
use libc::{F_RDLCK, F_UNLCK, F_WRLCK, c_short};

use crate::{
  cancel::{CTX_BYTE_CNT, OpFuture, UringOp, VecMutRawGuard, VecRawGuard, res_len},
  fs::{FAST_IOV_CNT, Nowait, UringFile, WriteMode, nowait_pwritev},
  scratch::{IovTable, PoolRef, PooledIov, PooledIovMut, stage_iov},
  uring::{
    UringDriver,
    abi::{IORING_FEAT_SUBMIT_STABLE, Sqe, op_code},
  },
};

/// Scatter/gather positional read via `IORING_OP_READV`.
struct ReadVecAtOp<B: IoVecBufMut> {
  fd: Rc<OwnedFd>,
  fixed_idx: Option<u32>,
  off: u64,
  buf: B,
  seg_cnt: usize,
  use_inline: bool,
  pool: PoolRef,
}

impl<B: IoVecBufMut> ReadVecAtOp<B> {
  fn new(
    fd: Rc<OwnedFd>,
    fixed_idx: Option<u32>,
    off: u64,
    buf: B,
    use_inline: bool,
    pool: PoolRef,
  ) -> Self {
    let seg_cnt = buf.vec_len();
    Self {
      fd,
      fixed_idx,
      off,
      buf,
      seg_cnt,
      use_inline,
      pool,
    }
  }
}

impl<B: IoVecBufMut> UringOp for ReadVecAtOp<B> {
  type Raw = (VecMutRawGuard<B>, IovTable<PooledIovMut>, Rc<OwnedFd>);
  type Output = BufResult<usize, B>;

  const USES_SLOT_CTX: bool = true;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_READV
  }

  fn submit(
    self,
    key: SlotKey,
    slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      off,
      buf,
      seg_cnt,
      use_inline,
      pool,
    } = self;
    let (guard, table, written) =
      stage_iov::<PooledIovMut, _>(pool, seg_cnt, use_inline, slot_ctx_ptr, |dst_li| {
        let (raw, written) = buf.into_raw_mut_vec(dst_li);
        // SAFETY: `raw` is the token of the matching `into_raw_mut_vec` call and is un-restored.
        (unsafe { VecMutRawGuard::new(raw) }, written)
      });
    let sqe = Sqe::prep_readv_at(
      fd.as_raw_fd(),
      table.table_ptr(slot_ctx_ptr),
      written as u32,
      off,
      key.encode(),
    )
    .with_maybe_fixed(fixed_idx);
    (sqe, (guard, table, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, table, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    drop(table);
    // SAFETY: `guard` came from one `into_raw_mut_vec` on this `B`.
    let mut buf = unsafe { guard.into_vec() };
    let got = res_len(res);
    if let Ok(n) = got {
      // SAFETY: `io_uring` filled `n` contiguous bytes across the offered slices.
      unsafe { buf.set_vec_len(n) };
    }
    (got, buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Scatter/gather positional write via `IORING_OP_WRITEV`.
struct WriteVecAtOp<B: IoVecBuf> {
  fd: Rc<OwnedFd>,
  fixed_idx: Option<u32>,
  off: u64,
  buf: B,
  seg_cnt: usize,
  use_inline: bool,
  pool: PoolRef,
}

impl<B: IoVecBuf> WriteVecAtOp<B> {
  fn new(
    fd: Rc<OwnedFd>,
    fixed_idx: Option<u32>,
    off: u64,
    buf: B,
    use_inline: bool,
    pool: PoolRef,
  ) -> Self {
    let seg_cnt = buf.vec_len();
    Self {
      fd,
      fixed_idx,
      off,
      buf,
      seg_cnt,
      use_inline,
      pool,
    }
  }
}

impl<B: IoVecBuf> UringOp for WriteVecAtOp<B> {
  type Raw = (VecRawGuard<B>, IovTable<PooledIov>, Rc<OwnedFd>);
  type Output = BufResult<usize, B>;

  const USES_SLOT_CTX: bool = true;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_WRITEV
  }

  fn submit(
    self,
    key: SlotKey,
    slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      off,
      buf,
      seg_cnt,
      use_inline,
      pool,
    } = self;
    let (guard, table, written) =
      stage_iov::<PooledIov, _>(pool, seg_cnt, use_inline, slot_ctx_ptr, |dst_li| {
        let (raw, written) = buf.into_raw_vec(dst_li);
        // SAFETY: `raw` is the token of the matching `into_raw_vec` call and is un-restored.
        (unsafe { VecRawGuard::new(raw) }, written)
      });
    let sqe = Sqe::prep_writev_at(
      fd.as_raw_fd(),
      table.table_ptr(slot_ctx_ptr),
      written as u32,
      off,
      key.encode(),
    )
    .with_maybe_fixed(fixed_idx);
    (sqe, (guard, table, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, table, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    drop(table);
    // SAFETY: `guard` came from one `into_raw_vec` on this `B`.
    let buf = unsafe { guard.into_vec() };
    (res_len(res), buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Fixed-buffer positional read operation on registered buffers.
struct FixedReadAtOp {
  fd: Rc<OwnedFd>,
  fixed_idx: Option<u32>,
  ptr: *mut u8,
  len: u32,
  off: u64,
  buf_index: u16,
}

impl UringOp for FixedReadAtOp {
  type Raw = Rc<OwnedFd>;
  type Output = IoResult<usize>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_READ_FIXED
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let sqe = Sqe::prep_read_fixed(
      self.fd.as_raw_fd(),
      self.ptr,
      self.len,
      self.off,
      self.buf_index,
      key.encode(),
    )
    .with_maybe_fixed(self.fixed_idx);
    (sqe, self.fd)
  }

  unsafe fn complete(_raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<usize> {
    res_len(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<usize> {
    Err(err)
  }
}

/// Fixed-buffer positional write operation on registered buffers.
struct FixedWriteAtOp {
  fd: Rc<OwnedFd>,
  fixed_idx: Option<u32>,
  ptr: *const u8,
  len: u32,
  off: u64,
  buf_index: u16,
}

impl UringOp for FixedWriteAtOp {
  type Raw = Rc<OwnedFd>;
  type Output = IoResult<usize>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_WRITE_FIXED
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let sqe = Sqe::prep_write_fixed(
      self.fd.as_raw_fd(),
      self.ptr,
      self.len,
      self.off,
      self.buf_index,
      key.encode(),
    )
    .with_maybe_fixed(self.fixed_idx);
    (sqe, self.fd)
  }

  unsafe fn complete(_raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<usize> {
    res_len(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<usize> {
    Err(err)
  }
}

impl UringDriver {
  /// Submits a positional read into registered fixed buffer `buf_index`.
  ///
  /// # Safety
  ///
  /// `[ptr, ptr + len)` must lie within registered slot `buf_index` and remain
  /// unaliased until the returned future finishes or is cancelled and reaped.
  pub async unsafe fn file_read_fixed_at(
    &self,
    file: &UringFile,
    buf_index: u16,
    ptr: *mut u8,
    len: usize,
    off: u64,
  ) -> IoResult<usize> {
    let (fd, fixed_idx) = self.file_target(file)?;
    if off > MAX_OFF {
      return Err(range_error());
    }
    let len = len.min(i32::MAX as usize) as u32;
    OpFuture::new(
      &self.inner,
      FixedReadAtOp {
        fd,
        fixed_idx,
        ptr,
        len,
        off,
        buf_index,
      },
    )
    .await
  }

  /// Submits a positional write from registered fixed buffer `buf_index`.
  ///
  /// # Safety
  ///
  /// `[ptr, ptr + len)` must lie within registered slot `buf_index` and remain
  /// valid and immutable until the returned future finishes or is cancelled and reaped.
  pub async unsafe fn file_write_fixed_at(
    &self,
    file: &UringFile,
    buf_index: u16,
    ptr: *const u8,
    len: usize,
    off: u64,
  ) -> IoResult<usize> {
    let (fd, fixed_idx) = self.file_target(file)?;
    if off > MAX_OFF {
      return Err(range_error());
    }
    let len = len.min(i32::MAX as usize) as u32;
    OpFuture::new(
      &self.inner,
      FixedWriteAtOp {
        fd,
        fixed_idx,
        ptr,
        len,
        off,
        buf_index,
      },
    )
    .await
  }
}

impl FsExtDriver for UringDriver {
  type RawHandle = RawFd;

  unsafe fn file_from_raw(&self, raw: Self::RawHandle) -> IoResult<Self::File> {
    check_raw_fd(raw)?;
    // SAFETY: `raw` is a live file descriptor exclusively adopted below after
    // `check_raw_fd` proved it open.
    let owned = unsafe { OwnedFd::from_raw_fd(raw) };
    let _ = set_cloexec(owned.as_raw_fd());
    // The adopted descriptor may have been opened unbuffered, and nothing in this
    // interface says so, so the flag is read back from the descriptor. A direct
    // handle keeps the ring: an inline transfer would wait on the device inside
    // the loop instead of on a kernel worker.
    let flags = retry_eintr(|| {
      // SAFETY: `owned` is a live descriptor, and `F_GETFL` only reads its flags.
      unsafe { libc::fcntl(owned.as_raw_fd(), libc::F_GETFL) }
    });
    let direct = matches!(flags, Ok(flags) if flags & libc::O_DIRECT != 0);
    Ok(UringFile::from_owned_fd(
      owned,
      Rc::downgrade(&self.inner),
      direct,
    ))
  }

  fn file_readv_at<'a, B: IoVecBufMut>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let bad_off = off > MAX_OFF;
    let use_inline = self.has_feat(IORING_FEAT_SUBMIT_STABLE);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(pair) => pair,
        Err(err) => return (Err(err), buf),
      };
      if bad_off {
        return (Err(range_error()), buf);
      }
      if buf.vec_len() == 0 || buf.total_cap() == 0 {
        return (Ok(0), buf);
      }
      // The kernel caps one vectored entry at its own table size; a wider
      // vector is invalid input instead of a silently shortened read.
      if buf.vec_len() > MAX_IOV_CNT {
        return (Err(iov_limit_err()), buf);
      }
      let pool = self.inner.borrow().scratch.clone();
      OpFuture::new(
        &self.inner,
        ReadVecAtOp::new(fd, fixed_idx, off, buf, use_inline, pool),
      )
      .await
    }
  }

  fn file_writev_at<'a, B: IoVecBuf>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    let target = self.file_target(file);
    let bad_off = off > MAX_OFF;
    let use_inline = self.has_feat(IORING_FEAT_SUBMIT_STABLE);
    async move {
      let (fd, fixed_idx) = match target {
        Ok(pair) => pair,
        Err(err) => return (Err(err), buf),
      };
      if bad_off {
        return (Err(range_error()), buf);
      }
      if buf.vec_len() == 0 || buf.total_len() == 0 {
        return (Ok(0), buf);
      }
      // The kernel caps one vectored entry at its own table size; a wider
      // vector is invalid input instead of a truncated write reporting success.
      if buf.vec_len() > MAX_IOV_CNT {
        return (Err(iov_limit_err()), buf);
      }
      let seg_cnt = buf.vec_len();
      let total = buf.total_len();
      let mut buf = buf;
      if seg_cnt <= FAST_IOV_CNT && !file.direct && self.inline_probe {
        if file.write_mode.get() == WriteMode::Probe && !file.nowait_off.get() {
          let mut iov = [IoSliceRaw::EMPTY; FAST_IOV_CNT];
          let (raw, cnt) = buf.into_raw_vec(&mut iov[..seg_cnt]);
          let res = nowait_pwritev(fd.as_raw_fd(), iov.as_ptr(), cnt, off);
          // SAFETY: `raw` comes from the matching decompose call, and no other
          // owner touched the buffers while the system call ran.
          buf = unsafe { B::from_raw(raw) };
          match res {
            Nowait::Done(n) => {
              file.note_nowait(true);
              return (Ok(n), buf);
            }
            Nowait::Unsupported => file.nowait_off.set(true),
            Nowait::NotSupported => {
              file.nowait_off.set(true);
              file.write_mode.set(WriteMode::Inline);
            }
            Nowait::Retry => {
              file.note_nowait(false);
            }
          }
        }
        match file.write_mode.get() {
          WriteMode::Probe | WriteMode::Ring => {}
          // The file system never accepts a buffered write without sleeping, so
          // the call is performed here, exactly as a caller of `std::fs` does,
          // instead of paying a kernel worker hand-off for every entry.
          WriteMode::Inline => {
            let mut iov = [IoSliceRaw::EMPTY; FAST_IOV_CNT];
            let (raw, cnt) = buf.into_raw_vec(&mut iov[..seg_cnt]);
            let started = Instant::now();
            let res = retry_eintr_size(|| {
              // SAFETY: `iov[..cnt]` names the live segment buffers, and `fd`
              // names the open descriptor of this handle.
              unsafe {
                libc::pwritev(
                  fd.as_raw_fd(),
                  iov.as_ptr().cast(),
                  // The branch only runs for a vector up to `FAST_IOV_CNT`.
                  cnt as i32,
                  off as libc::off_t,
                )
              }
            });
            file.note_inline_write(started.elapsed(), total);
            // SAFETY: `raw` comes from the matching decompose call.
            let back = unsafe { B::from_raw(raw) };
            return (res, back);
          }
        }
      }
      let pool = self.inner.borrow().scratch.clone();
      OpFuture::new(
        &self.inner,
        WriteVecAtOp::new(fd, fixed_idx, off, buf, use_inline, pool),
      )
      .await
    }
  }

  async fn file_try_lock_range(
    &self,
    file: &Self::File,
    off: u64,
    len: u64,
    exclusive: bool,
  ) -> IoResult<bool> {
    let (fd, _fixed_idx) = self.file_target(file)?;
    let fl = build_flock(
      off,
      len,
      if exclusive {
        F_WRLCK as c_short
      } else {
        F_RDLCK as c_short
      },
    )?;
    try_lock_fd(fd.as_raw_fd(), &fl)
  }

  async fn file_unlock_range(&self, file: &Self::File, off: u64, len: u64) -> IoResult<()> {
    let (fd, _fixed_idx) = self.file_target(file)?;
    let fl = build_flock(off, len, F_UNLCK as c_short)?;
    unlock_fd(fd.as_raw_fd(), &fl)
  }

  fn fs_read_link<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<PathOwned>> + use<'a, 'b> {
    let cpath = path_to_cstring(path.as_path());
    async move {
      let cpath = cpath?;
      let pool = self.fs_pool()?;
      pool.run_blocking(move || read_link(&cpath)).await
    }
  }

  fn fs_symlink<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    let csrc = path_to_cstring(src.as_path());
    let cdst = path_to_cstring(dst.as_path());
    async move {
      let csrc = csrc?;
      let cdst = cdst?;
      let pool = self.fs_pool()?;
      pool.run_blocking(move || symlink_path(&csrc, &cdst)).await
    }
  }

  fn fs_hard_link<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    let csrc = path_to_cstring(src.as_path());
    let cdst = path_to_cstring(dst.as_path());
    async move {
      let csrc = csrc?;
      let cdst = cdst?;
      let pool = self.fs_pool()?;
      pool
        .run_blocking(move || hard_link_path(&csrc, &cdst))
        .await
    }
  }

  fn fs_set_time<'a, 'b>(
    &'a self,
    path: PathView<'b>,
    atime_ns: Option<i64>,
    mtime_ns: Option<i64>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    let cpath = path_to_cstring(path.as_path());
    async move {
      let cpath = cpath?;
      let pool = self.fs_pool()?;
      pool
        .run_blocking(move || set_time(&cpath, atime_ns, mtime_ns))
        .await
    }
  }
}
