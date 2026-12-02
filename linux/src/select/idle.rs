//! Batch watch of idle connections over the compiled Linux backends.
//!
//! The selector keeps one enum per associated type, so a caller sees a single
//! `IdleTcpSet` whichever loop serves the process. A handle of the other loop
//! is rejected instead of reaching a descriptor the owning loop never registered.

use hio_trait::{IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult};
#[cfg(feature = "poll")]
use hio_epoll::EpollDriver;
#[cfg(feature = "uring")]
use hio_uring::UringDriver;

use super::LinuxDriver;
#[cfg(all(feature = "uring", feature = "poll"))]
use super::foreign_handle;
use super::LinuxSock;

/// Batch watch state of the backend that owns the driver.
pub enum LinuxIdleSet {
  /// `io_uring` completion backend.
  #[cfg(feature = "uring")]
  Uring(<UringDriver as IdlePollDriver>::IdleSet),
  /// `epoll` readiness backend.
  #[cfg(feature = "poll")]
  Poll(<EpollDriver as IdlePollDriver>::IdleSet),
}

/// One parked connection of the backend that owns it.
pub enum LinuxIdleSock {
  /// `io_uring` completion backend.
  #[cfg(feature = "uring")]
  Uring(<UringDriver as IdlePollDriver>::IdleSock),
  /// `epoll` readiness backend.
  #[cfg(feature = "poll")]
  Poll(<EpollDriver as IdlePollDriver>::IdleSock),
}

impl IdlePollDriver for LinuxDriver {
  type IdleSet = LinuxIdleSet;
  type IdleSock = LinuxIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.idle_set_new().map(LinuxIdleSet::Uring),
      #[cfg(feature = "poll")]
      Self::Poll(driver) => driver.idle_set_new().map(LinuxIdleSet::Poll),
    }
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    match (self, set, sock) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxIdleSet::Uring(set), LinuxSock::Uring(sock)) => driver
        .idle_park(set, sock, token)
        .map(LinuxIdleSock::Uring)
        .map_err(|(sock, err)| (LinuxSock::Uring(sock), err)),
      #[cfg(feature = "poll")]
      (Self::Poll(driver), LinuxIdleSet::Poll(set), LinuxSock::Poll(sock)) => driver
        .idle_park(set, sock, token)
        .map(LinuxIdleSock::Poll)
        .map_err(|(sock, err)| (LinuxSock::Poll(sock), err)),
      #[cfg(all(feature = "uring", feature = "poll"))]
      (_, _, sock) => Err((sock, foreign_handle())),
    }
  }

  fn idle_unpark(
    &self,
    set: &mut Self::IdleSet,
    idle: Self::IdleSock,
  ) -> IoResult<Self::Sock> {
    match (self, set, idle) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxIdleSet::Uring(set), LinuxIdleSock::Uring(idle)) => driver
        .idle_unpark(set, idle)
        .map(LinuxSock::Uring),
      #[cfg(feature = "poll")]
      (Self::Poll(driver), LinuxIdleSet::Poll(set), LinuxIdleSock::Poll(idle)) => {
        driver.idle_unpark(set, idle).map(LinuxSock::Poll)
      }
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    match (self, set, idle) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxIdleSet::Uring(set), LinuxIdleSock::Uring(idle)) => {
        driver.idle_close(set, idle);
      }
      #[cfg(feature = "poll")]
      (Self::Poll(driver), LinuxIdleSet::Poll(set), LinuxIdleSock::Poll(idle)) => {
        driver.idle_close(set, idle);
      }
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => {}
    }
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    match (self, set) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxIdleSet::Uring(set)) => driver.idle_wait(set, out).await,
      #[cfg(feature = "poll")]
      (Self::Poll(driver), LinuxIdleSet::Poll(set)) => driver.idle_wait(set, out).await,
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle()),
    }
  }
}
