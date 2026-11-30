#![cfg(all(target_os = "linux", feature = "watch"))]

//! `io_uring` watch layer: directory, process-exit and raw-descriptor waits.
//!
//! Each wait submits one `POLL_ADD` entry through [`OpFuture`], so the ring
//! wakes the parked task and no background watcher thread exists. A descriptor
//! owned by the watch travels inside the operation token, which keeps it open
//! until the completion lands even when the future is dropped and cancelled.

use std::{
  io,
  mem::MaybeUninit,
  os::fd::{AsRawFd, OwnedFd, RawFd},
  rc::Rc,
};

use hio_linux_sys::watch::{
  LinuxDirWatch, decode_poll_ready, drive_dir_watch, open_pidfd, raw_poll_mask, reap_pidfd,
  try_reap_pid,
};
use hio_slab::SlotKey;
use hio_trait::{
  DirEvent, IoError, IoResult, PathView, ProcExitStatus, RawPollKind, RawPollReady, WatchDriver,
  WatchFilter,
};
use libc::{ESRCH, POLLIN};

use crate::{
  cancel::{CTX_BYTE_CNT, OpFuture, UringOp},
  uring::{UringDriver, abi::Sqe, op_code},
};

/// Error reported once the registration behind a wait is gone.
#[inline]
fn closed_error() -> IoError {
  IoError::closed()
}

/// One `POLL_ADD` wait registered on the ring.
pub(crate) struct PollFdOp {
  /// Descriptor polled by the entry.
  fd: RawFd,
  /// Poll mask the kernel reports readiness for.
  mask: u32,
  /// Descriptor owner kept alive until the completion lands.
  hold: Option<Rc<OwnedFd>>,
}

impl PollFdOp {
  /// Polls a descriptor owned by `fd`, keeping it open for the whole wait.
  #[inline]
  pub(crate) fn owned(fd: Rc<OwnedFd>, mask: u32) -> Self {
    Self {
      fd: fd.as_raw_fd(),
      mask,
      hold: Some(fd),
    }
  }

  /// Polls a descriptor the caller owns for the whole wait.
  #[inline]
  fn raw(fd: RawFd, mask: u32) -> Self {
    Self {
      fd,
      mask,
      hold: None,
    }
  }
}

impl UringOp for PollFdOp {
  type Raw = Option<Rc<OwnedFd>>;
  type Output = IoResult<u32>;

  #[inline]
  fn kind(&self) -> u8 {
    op_code::OP_POLL_ADD
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self { fd, mask, hold } = self;
    (Sqe::prep_poll_add(fd, mask, key.encode()), hold)
  }

  /// # Safety
  ///
  /// Inherits the contract of the corresponding trait method.
  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> IoResult<u32> {
    drop(raw);
    if res < 0 {
      Err(IoError::from(io::Error::from_raw_os_error(-res)))
    } else {
      Ok(res as u32)
    }
  }

  #[inline]
  fn fail(self, err: IoError) -> IoResult<u32> {
    Err(err)
  }
}

impl WatchDriver for UringDriver {
  type DirWatch = LinuxDirWatch;
  type WatchRawHandle = RawFd;

  fn dir_watch_open(&self, path: PathView<'_>, filter: WatchFilter) -> IoResult<Self::DirWatch> {
    self.inotify_mux()?.add_watch(path, filter)
  }

  async fn dir_watch_next(
    &self,
    watch: &Self::DirWatch,
    out_li: &mut Vec<DirEvent>,
  ) -> IoResult<usize> {
    drive_dir_watch(watch, out_li, || async {
      OpFuture::new(&self.inner, PollFdOp::owned(watch.fd_rc(), POLLIN as u32)).await?;
      Ok(())
    })
    .await
  }

  fn dir_watch_close(&self, watch: Self::DirWatch) -> IoResult<()> {
    watch.close();
    drop(watch);
    Ok(())
  }

  async fn proc_wait_exit(&self, pid: u32) -> IoResult<ProcExitStatus> {
    let fd = match open_pidfd(pid) {
      Ok(fd) => Rc::new(fd),
      Err(err) => {
        if err.raw_os_error() == Some(ESRCH)
          && let Some(status) = try_reap_pid(pid)?
        {
          return Ok(status);
        }
        return Err(err);
      }
    };
    loop {
      if let Some(status) = reap_pidfd(fd.as_raw_fd(), pid)? {
        return Ok(status);
      }
      OpFuture::new(&self.inner, PollFdOp::owned(Rc::clone(&fd), POLLIN as u32)).await?;
    }
  }

  async fn raw_fd_wait(
    &self,
    handle: Self::WatchRawHandle,
    kind: RawPollKind,
  ) -> IoResult<RawPollReady> {
    if handle < 0 {
      return Err(closed_error());
    }
    // `POLL_ADD` reports `EBADF` itself, so no extra `fcntl` probe is needed.
    let revent_mask =
      OpFuture::new(&self.inner, PollFdOp::raw(handle, raw_poll_mask(kind))).await?;
    Ok(decode_poll_ready(revent_mask))
  }
}
