use std::{
  fs,
  future::Future,
  io,
  os::windows::io::{AsRawHandle, OwnedHandle},
  rc::{Rc, Weak},
  time::{Duration, Instant},
};

#[cfg(feature = "tcp")]
use hio_trait::SendFileDriver;
use hio_trait::{
  Advise, AuxDrain, BufResult, DirEntry, FileStat, FsDriver, IoBuf, IoBufMut, IoDriver, IoError,
  IoResult, OpenOpt, PathView, SyncMode,
  text::{TXT_FILE_CLOSED, TXT_FOREIGN_FILE},
};
use windows_sys::Win32::{
  Foundation::ERROR_HANDLE_EOF,
  Storage::FileSystem::{FILE_FLUSH_DATA, FILE_FLUSH_DEFAULT, SetFileCompletionNotificationModes},
};

use super::{
  ov::{OvWrite, read_ov_at, ring_read_at, ring_write_at, write_ov_at},
  *,
};
use crate::{
  iocp::{CancelTarget, OvState, OverlappedFuture, WinDriver},
  ioring::{BufRef, FileRef},
  key::SLOT_COMPLETION_KEY,
};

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
    let offload = FsOffload::new(wake);
    self.register_aux_drain(Rc::downgrade(&offload) as Weak<dyn AuxDrain>);
    self.inner().borrow_mut().fs_offload = Some(offload.clone());
    Ok(offload)
  }

  /// Whether a file open runs on the loop thread.
  #[inline]
  fn open_inline_now(&self) -> bool {
    let inner = self.inner().borrow();
    inner.cfg.inline_open && inner.open_inline_armed.get() && !inner.open_inline_off.get()
  }

  /// Whether offload opens still need timing samples to arm or monitor inline open.
  #[inline]
  fn open_time_needed(&self) -> bool {
    let inner = self.inner().borrow();
    inner.cfg.inline_open && !inner.open_inline_off.get()
  }

  /// Records how long one file open took.
  ///
  /// A fast open through the worker arms the inline path, because a lookup that
  /// answered that quickly is a local one. Once armed, [`SLOW_OPEN_STREAK`]
  /// consecutive slow opens retire it for the rest of the loop's life, which is
  /// what a share that starts answering late looks like. The loop therefore
  /// never runs an open inline before one open has already come back fast, so a
  /// path that blocks for a whole redirector timeout cannot stall it.
  fn note_open_time(&self, elapsed: Duration) {
    let inner = self.inner().borrow();
    let fast = elapsed <= INLINE_OPEN_SLOW;
    if !inner.open_inline_armed.get() {
      inner.open_inline_armed.set(fast);
      return;
    }
    if fast {
      inner.open_slow_streak.set(0);
      return;
    }
    let streak = inner.open_slow_streak.get().saturating_add(1);
    inner.open_slow_streak.set(streak);
    if streak >= SLOW_OPEN_STREAK {
      inner.open_inline_off.set(true);
    }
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

  /// Jobs, staged inline completions and unpolled results still owned here.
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
      let owned = if self.open_inline_now() {
        // A lookup that already answered quickly through the worker answers
        // just as quickly on this thread, so running it here saves the whole
        // hand-off. The outcome still travels through the offload drain, so a
        // caller that drops the future has its handle closed by the loop
        // exactly like a job that ran on the worker.
        let started = Instant::now();
        let opened = open_handle(&wide, param.access, param.disposition, param.file_attr);
        self.note_open_time(started.elapsed());
        offload.complete_inline(opened).await?
      } else if self.open_time_needed() {
        // Time only `open_handle` inside the worker closure so cold worker
        // thread startup cannot mask a fast local path and prevent arming.
        let (opened, elapsed) = offload
          .run_blocking(move || {
            let started = Instant::now();
            let opened = open_handle(&wide, param.access, param.disposition, param.file_attr);
            Ok((opened, started.elapsed()))
          })
          .await?;
        let owned = opened?;
        self.note_open_time(elapsed);
        owned
      } else {
        offload
          .run_blocking(move || {
            open_handle(&wide, param.access, param.disposition, param.file_attr)
          })
          .await?
      };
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
