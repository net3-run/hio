//! Auxiliary driver traits: signals, processes, shared memory, terminals and
//! filesystem watch.

#[cfg(any(feature = "proc", feature = "shm", feature = "tty", feature = "watch"))]
use std::os::fd::RawFd;

#[cfg(feature = "proc")]
use hio_linux_sys::proc::{proc_kill, proc_spawn};
#[cfg(feature = "shm")]
use hio_linux_sys::shm::{LinuxShm, shm_create, shm_from_raw};
#[cfg(feature = "signal")]
use hio_linux_sys::signal::LinuxSignal;
#[cfg(feature = "watch")]
use hio_linux_sys::watch::LinuxDirWatch;
#[cfg(feature = "tty")]
use hio_posix::tty::{PosixRawGuard, tty_info, tty_set_raw};
use hio_trait::IoResult;
#[cfg(any(feature = "proc", feature = "watch"))]
use hio_trait::PathView;
#[cfg(feature = "shm")]
use hio_trait::ShmDriver;
#[cfg(feature = "watch")]
use hio_trait::{
  DirEvent, MountEvent, MountWatchDriver, ProcExitStatus, RawPollKind, RawPollReady, WatchDriver,
  WatchFilter,
};
#[cfg(feature = "proc")]
use hio_trait::{ProcSignal, ProcSpawnDriver, SpawnOpt, SpawnedProc};
#[cfg(feature = "signal")]
use hio_trait::{SignalDriver, SignalKind, SignalSet};
#[cfg(feature = "tty")]
use hio_trait::{TtyDriver, TtyInfo};

use super::LinuxDriver;
#[cfg(feature = "watch")]
use super::LinuxMountWatchHandle;
#[cfg(all(feature = "uring", feature = "poll", feature = "watch"))]
use super::foreign_handle;

#[cfg(feature = "signal")]
impl SignalDriver for LinuxDriver {
  type Signal = LinuxSignal;

  #[inline]
  fn signal_open(&self, set: SignalSet) -> IoResult<Self::Signal> {
    forward!(self, |driver| driver.signal_open(set))
  }

  async fn signal_next(&self, sig: &Self::Signal) -> IoResult<SignalKind> {
    forward!(self, |driver| driver.signal_next(sig).await)
  }

  #[inline]
  fn signal_close(&self, sig: Self::Signal) -> IoResult<()> {
    forward!(self, |driver| driver.signal_close(sig))
  }
}

#[cfg(feature = "proc")]
impl ProcSpawnDriver for LinuxDriver {
  type RawHandle = RawFd;

  #[inline]
  fn proc_spawn(
    &self,
    program: PathView<'_>,
    opt: &SpawnOpt<'_>,
    inherit_li: &[Self::RawHandle],
  ) -> IoResult<SpawnedProc<Self::RawHandle>> {
    proc_spawn(program, opt, inherit_li)
  }

  #[inline]
  fn proc_kill(&self, pid: u32, sig: ProcSignal) -> IoResult<()> {
    proc_kill(pid, sig)
  }
}

#[cfg(feature = "shm")]
impl ShmDriver for LinuxDriver {
  type Shm = LinuxShm;
  type RawHandle = RawFd;

  #[inline]
  fn shm_create(&self, len: usize) -> IoResult<Self::Shm> {
    shm_create(len)
  }

  /// # Safety
  ///
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn shm_from_raw(&self, raw: Self::RawHandle, len: usize) -> IoResult<Self::Shm> {
    // SAFETY: forwarded from this method's contract.
    unsafe { shm_from_raw(raw, len) }
  }

  #[inline]
  fn shm_raw_handle(&self, shm: &Self::Shm) -> Self::RawHandle {
    shm.raw_fd()
  }
}

#[cfg(feature = "tty")]
impl TtyDriver for LinuxDriver {
  type RawHandle = RawFd;
  type RawGuard = PosixRawGuard;

  #[inline]
  fn tty_info(&self, handle: Self::RawHandle) -> IoResult<TtyInfo> {
    tty_info(handle)
  }

  #[inline]
  fn tty_set_raw(&self, handle: Self::RawHandle) -> IoResult<Self::RawGuard> {
    tty_set_raw(handle)
  }
}

#[cfg(feature = "watch")]
impl WatchDriver for LinuxDriver {
  type DirWatch = LinuxDirWatch;
  type WatchRawHandle = RawFd;

  fn dir_watch_open(&self, path: PathView<'_>, filter: WatchFilter) -> IoResult<Self::DirWatch> {
    forward!(self, |driver| driver.dir_watch_open(path, filter))
  }

  async fn dir_watch_next(
    &self,
    watch: &Self::DirWatch,
    out_li: &mut Vec<DirEvent>,
  ) -> IoResult<usize> {
    forward!(self, |driver| driver.dir_watch_next(watch, out_li).await)
  }

  fn dir_watch_close(&self, watch: Self::DirWatch) -> IoResult<()> {
    forward!(self, |driver| driver.dir_watch_close(watch))
  }

  async fn proc_wait_exit(&self, pid: u32) -> IoResult<ProcExitStatus> {
    forward!(self, |driver| driver.proc_wait_exit(pid).await)
  }

  async fn raw_fd_wait(
    &self,
    handle: Self::WatchRawHandle,
    kind: RawPollKind,
  ) -> IoResult<RawPollReady> {
    forward!(self, |driver| driver.raw_fd_wait(handle, kind).await)
  }
}

#[cfg(feature = "watch")]
impl MountWatchDriver for LinuxDriver {
  type MountWatch = LinuxMountWatchHandle;

  fn mount_watch_open(&self) -> IoResult<Self::MountWatch> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.mount_watch_open().map(LinuxMountWatchHandle::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver.mount_watch_open().map(LinuxMountWatchHandle::Poll),
    }
  }

  async fn mount_watch_next(
    &self,
    watch: &Self::MountWatch,
    out_li: &mut Vec<MountEvent>,
  ) -> IoResult<usize> {
    forward_pair!(
      self,
      watch,
      LinuxMountWatchHandle,
      |driver, watch| driver.mount_watch_next(watch, out_li).await,
      Err(foreign_handle())
    )
  }

  fn mount_watch_close(&self, watch: Self::MountWatch) -> IoResult<()> {
    forward_pair!(
      self,
      watch,
      LinuxMountWatchHandle,
      |driver, watch| driver.mount_watch_close(watch),
      Err(foreign_handle())
    )
  }

  async fn mount_list(&self) -> IoResult<Vec<MountEvent>> {
    forward!(self, |driver| driver.mount_list().await)
  }
}
