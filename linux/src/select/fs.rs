//! File and filesystem driver over the two Linux backends.

use std::os::fd::{AsRawFd, RawFd};

#[cfg(feature = "poll")]
use hio_epoll::EpollFile;
use hio_trait::{
  Advise, BufResult, BulkDirEntry, DirEntry, FileStat, FsBulkDirDriver, FsDriver, FsExtDriver,
  IoBuf, IoBufMut, IoResult, IoSliceRaw, IoVecBuf, IoVecBufMut, OpenOpt, PathOwned, PathView,
  SyncMode, VolumeInfo,
};
#[cfg(feature = "uring")]
use hio_uring::UringFile;

use super::LinuxDriver;
#[cfg(all(feature = "uring", feature = "poll"))]
use super::foreign_handle;
#[cfg(feature = "poll")]
use super::unsupported;

/// Message reported when fixed-buffer I/O is requested from a readiness loop.
#[cfg(feature = "poll")]
const TXT_NO_FIXED_BUF: &str = "the epoll backend does not support fixed buffers";

/// File handle adopted by one loop.
pub enum LinuxFile {
  /// File driven by an `io_uring` loop.
  #[cfg(feature = "uring")]
  Uring(UringFile),
  /// File driven by an `epoll` loop.
  #[cfg(feature = "poll")]
  Poll(EpollFile),
}

impl LinuxFile {
  /// Raw descriptor, or `-1` once the handle was closed.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(file) => file.raw_fd(),
      #[cfg(feature = "poll")]
      Self::Poll(file) => file.raw_fd(),
    }
  }
}

impl AsRawFd for LinuxFile {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.raw_fd()
  }
}

impl LinuxDriver {
  /// Registers `buf_li` as the fixed buffers of this driver.
  ///
  /// # Safety
  ///
  /// Every buffer in `buf_li` must stay valid, and neither be freed nor
  /// reallocated, until [`Self::unregister_buf_li`] returns or the driver is
  /// dropped.
  pub unsafe fn register_buf_li(&self, buf_li: &[IoSliceRaw]) -> IoResult<()> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { driver.register_buf_li(buf_li) }
      }
      // The readiness loop keeps no fixed-buffer table at all, so it reports
      // the capability instead of accepting a registration it would ignore.
      #[cfg(feature = "poll")]
      Self::Poll(_) => {
        let _ = buf_li;
        Err(unsupported(TXT_NO_FIXED_BUF))
      }
    }
  }

  /// Drops the fixed-buffer registration of this driver.
  pub fn unregister_buf_li(&self) -> IoResult<()> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.unregister_buf_li(),
      // Nothing was ever registered on the readiness loop.
      #[cfg(feature = "poll")]
      Self::Poll(_) => Ok(()),
    }
  }

  /// Reads into registered fixed buffer `buf_index` at `off`.
  ///
  /// # Safety
  ///
  /// `[ptr, ptr + len)` must lie within the buffer registered at `buf_index`
  /// and stay unaliased until the returned future finishes or is cancelled and
  /// reaped.
  pub async unsafe fn file_read_fixed_at(
    &self,
    file: &LinuxFile,
    buf_index: u16,
    ptr: *mut u8,
    len: usize,
    off: u64,
  ) -> IoResult<usize> {
    match (self, file) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxFile::Uring(file)) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { driver.file_read_fixed_at(file, buf_index, ptr, len, off) }.await
      }
      #[cfg(feature = "poll")]
      (Self::Poll(_), LinuxFile::Poll(_)) => {
        let _ = (buf_index, ptr, len, off);
        Err(unsupported(TXT_NO_FIXED_BUF))
      }
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }

  /// Writes from registered fixed buffer `buf_index` at `off`.
  ///
  /// # Safety
  ///
  /// `[ptr, ptr + len)` must lie within the buffer registered at `buf_index`
  /// and stay valid and immutable until the returned future finishes or is
  /// cancelled and reaped.
  pub async unsafe fn file_write_fixed_at(
    &self,
    file: &LinuxFile,
    buf_index: u16,
    ptr: *const u8,
    len: usize,
    off: u64,
  ) -> IoResult<usize> {
    match (self, file) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxFile::Uring(file)) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { driver.file_write_fixed_at(file, buf_index, ptr, len, off) }.await
      }
      #[cfg(feature = "poll")]
      (Self::Poll(_), LinuxFile::Poll(_)) => {
        let _ = (buf_index, ptr, len, off);
        Err(unsupported(TXT_NO_FIXED_BUF))
      }
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }

  /// Idle short-path buffers held by the scratch pool.
  #[inline]
  pub fn path_scratch_idle_cnt(&self) -> usize {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.path_scratch_idle_cnt(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => 0,
    }
  }

  /// Idle read-side scatter/gather tables held by the scratch pool.
  #[inline]
  pub fn iov_mut_scratch_idle_cnt(&self) -> usize {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.iov_mut_scratch_idle_cnt(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => 0,
    }
  }

  /// Idle write-side scatter/gather tables held by the scratch pool.
  #[inline]
  pub fn iov_scratch_idle_cnt(&self) -> usize {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.iov_scratch_idle_cnt(),
      #[cfg(feature = "poll")]
      Self::Poll(_) => 0,
    }
  }
}

impl FsDriver for LinuxDriver {
  type File = LinuxFile;

  async fn file_open<'a, 'b>(&'a self, path: PathView<'b>, opt: OpenOpt) -> IoResult<Self::File> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.file_open(path, opt).await.map(LinuxFile::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver.file_open(path, opt).await.map(LinuxFile::Poll),
    }
  }

  async fn file_read_at<B: IoBufMut>(
    &self,
    file: &Self::File,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_read_at(file, buf, off).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn file_write_at<B: IoBuf>(
    &self,
    file: &Self::File,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_write_at(file, buf, off).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn file_sync(&self, file: &Self::File, mode: SyncMode) -> IoResult<()> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_sync(file, mode).await,
      Err(foreign_handle())
    )
  }

  async fn file_set_len(&self, file: &Self::File, len: u64) -> IoResult<()> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_set_len(file, len).await,
      Err(foreign_handle())
    )
  }

  async fn file_alloc(&self, file: &Self::File, off: u64, len: u64) -> IoResult<()> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_alloc(file, off, len).await,
      Err(foreign_handle())
    )
  }

  async fn file_advise(&self, file: &Self::File, off: u64, len: u64, mode: Advise) -> IoResult<()> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_advise(file, off, len, mode).await,
      Err(foreign_handle())
    )
  }

  async fn file_stat(&self, file: &Self::File) -> IoResult<FileStat> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_stat(file).await,
      Err(foreign_handle())
    )
  }

  async fn file_close(&self, file: Self::File) -> IoResult<()> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_close(file).await,
      Err(foreign_handle())
    )
  }

  async fn fs_stat<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<FileStat> {
    forward!(self, |driver| driver.fs_stat(path).await)
  }

  async fn fs_mkdir<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<()> {
    forward!(self, |driver| driver.fs_mkdir(path).await)
  }

  async fn fs_mkdir_all<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<()> {
    forward!(self, |driver| driver.fs_mkdir_all(path).await)
  }

  async fn fs_unlink<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<()> {
    forward!(self, |driver| driver.fs_unlink(path).await)
  }

  async fn fs_rmdir<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<()> {
    forward!(self, |driver| driver.fs_rmdir(path).await)
  }

  async fn fs_rename<'a, 'b, 'c>(&'a self, src: PathView<'b>, dst: PathView<'c>) -> IoResult<()> {
    forward!(self, |driver| driver.fs_rename(src, dst).await)
  }

  async fn fs_sync_dir<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<()> {
    forward!(self, |driver| driver.fs_sync_dir(path).await)
  }

  async fn fs_read_dir<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<Vec<DirEntry>> {
    forward!(self, |driver| driver.fs_read_dir(path).await)
  }
}

impl FsExtDriver for LinuxDriver {
  type RawHandle = RawFd;

  /// # Safety
  /// Forwarded from [`hio_trait::FsExtDriver::register_buf_li`]: every buffer
  /// must stay valid until unregistration or driver drop.
  unsafe fn register_buf_li(&self, buf_li: &[IoSliceRaw]) -> IoResult<()> {
    // SAFETY: forwarded from this method's contract.
    unsafe { LinuxDriver::register_buf_li(self, buf_li) }
  }

  /// # Safety
  /// No fixed transfer may still reference a registered buffer.
  unsafe fn unregister_buf_li(&self) -> IoResult<()> {
    LinuxDriver::unregister_buf_li(self)
  }

  /// # Safety
  /// `raw` must be an open descriptor whose exclusive ownership moves into the
  /// driver on success, exactly as the contract of the inner backend requires.
  unsafe fn file_from_raw(&self, raw: Self::RawHandle) -> IoResult<Self::File> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => {
        // SAFETY: the caller transferred ownership of `raw` per this method's
        // contract.
        unsafe { driver.file_from_raw(raw) }.map(LinuxFile::Uring)
      }
      #[cfg(feature = "poll")]
      Self::Poll(driver) => {
        // SAFETY: same contract as above.
        unsafe { driver.file_from_raw(raw) }.map(LinuxFile::Poll)
      }
    }
  }

  async fn file_readv_at<B: IoVecBufMut>(
    &self,
    file: &Self::File,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_readv_at(file, buf, off).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn file_writev_at<B: IoVecBuf>(
    &self,
    file: &Self::File,
    buf: B,
    off: u64,
  ) -> BufResult<usize, B> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_writev_at(file, buf, off).await,
      (Err(foreign_handle()), buf)
    )
  }

  async fn file_try_lock_range(
    &self,
    file: &Self::File,
    off: u64,
    len: u64,
    exclusive: bool,
  ) -> IoResult<bool> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_try_lock_range(file, off, len, exclusive).await,
      Err(foreign_handle())
    )
  }

  async fn file_unlock_range(&self, file: &Self::File, off: u64, len: u64) -> IoResult<()> {
    forward_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_unlock_range(file, off, len).await,
      Err(foreign_handle())
    )
  }

  async fn fs_read_link<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<PathOwned> {
    forward!(self, |driver| driver.fs_read_link(path).await)
  }

  async fn fs_symlink<'a, 'b, 'c>(&'a self, src: PathView<'b>, dst: PathView<'c>) -> IoResult<()> {
    forward!(self, |driver| driver.fs_symlink(src, dst).await)
  }

  async fn fs_hard_link<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> IoResult<()> {
    forward!(self, |driver| driver.fs_hard_link(src, dst).await)
  }

  async fn fs_set_time<'a, 'b>(
    &'a self,
    path: PathView<'b>,
    atime_ns: Option<i64>,
    mtime_ns: Option<i64>,
  ) -> IoResult<()> {
    forward!(self, |driver| driver
      .fs_set_time(path, atime_ns, mtime_ns)
      .await)
  }
}

impl FsBulkDirDriver for LinuxDriver {
  async fn fs_read_dir_bulk<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<Vec<BulkDirEntry>> {
    forward!(self, |driver| driver.fs_read_dir_bulk(path).await)
  }

  async fn fs_volume_info<'a, 'b>(&'a self, path: PathView<'b>) -> IoResult<VolumeInfo> {
    forward!(self, |driver| driver.fs_volume_info(path).await)
  }
}
