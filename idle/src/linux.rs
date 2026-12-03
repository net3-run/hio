//! Linux `epoll` idle batch watch over `LinuxDriver` (`io_uring` and `epoll`).

use std::{
  io,
  os::fd::{FromRawFd, OwnedFd, RawFd},
  ptr,
};

use hio_linux::{LinuxDriver, LinuxSock};
use hio_trait::{Domain, IoError, IoResult};
use libc::{
  EINTR, EPOLL_CLOEXEC, EPOLL_CTL_ADD, EPOLL_CTL_DEL, EPOLLERR, EPOLLHUP, EPOLLIN, EPOLLONESHOT,
  EPOLLRDHUP, c_int, epoll_create1, epoll_ctl, epoll_event, epoll_wait,
};

use crate::{
  IdleEvent, IdleParkResult, IdlePollDriver,
  unix::{
    DRAIN_BATCH_CAP, UnixIdleSet, UnixIdleSock, UnixPoller, close_unix, park_unix, unpark_unix,
    wait_unix,
  },
};

/// Zeroed `epoll_event` template used to stack-allocate batch drain buffers.
const ZERO_EPOLL_EVENT: epoll_event = epoll_event { events: 0, u64: 0 };

/// Flags indicating peer close or socket error on an epoll readiness event.
const EP_HUP_MASK: u32 = (EPOLLRDHUP | EPOLLHUP | EPOLLERR) as u32;

/// Flags armed on each parked socket for one-shot readability and half-close.
const EP_PARK_EVENTS: u32 = (EPOLLIN | EPOLLRDHUP | EPOLLONESHOT) as u32;

/// Linux nested-`epoll` backend implementing [`UnixPoller`].
pub struct LinuxPoller;

impl UnixPoller for LinuxPoller {
  fn create() -> IoResult<OwnedFd> {
    // SAFETY: `EPOLL_CLOEXEC` is the sole flag accepted by `epoll_create1`.
    let raw = unsafe { epoll_create1(EPOLL_CLOEXEC) };
    if raw < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `raw` is a newly created descriptor owned exclusively here.
    Ok(unsafe { OwnedFd::from_raw_fd(raw) })
  }

  fn register(set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<()> {
    let mut ev = epoll_event {
      events: EP_PARK_EVENTS,
      u64: key,
    };
    // SAFETY: `set_fd` is our open epoll fd and `fd` stays open across the call.
    let res = unsafe { epoll_ctl(set_fd, EPOLL_CTL_ADD, fd, &raw mut ev) };
    if res < 0 {
      Err(IoError::from(io::Error::last_os_error()))
    } else {
      Ok(())
    }
  }

  fn unregister(set_fd: RawFd, fd: RawFd) {
    // SAFETY: `set_fd` and `fd` are live descriptors; error on double removal is harmless.
    unsafe { epoll_ctl(set_fd, EPOLL_CTL_DEL, fd, ptr::null_mut()) };
  }

  fn drain(set_fd: RawFd, out: &mut [(u64, bool)]) -> IoResult<usize> {
    let want = out.len().min(DRAIN_BATCH_CAP);
    if want == 0 {
      return Ok(0);
    }
    let mut buf = [ZERO_EPOLL_EVENT; DRAIN_BATCH_CAP];
    loop {
      // SAFETY: `buf` is stack-pinned with at least `want` slots, and `timeout = 0`
      // guarantees a non-blocking drain.
      let res = unsafe { epoll_wait(set_fd, buf.as_mut_ptr(), want as c_int, 0) };
      if res >= 0 {
        let cnt = res as usize;
        for (dst, ev) in out[..cnt].iter_mut().zip(&buf[..cnt]) {
          *dst = (ev.u64, (ev.events & EP_HUP_MASK) != 0);
        }
        return Ok(cnt);
      }
      let err = io::Error::last_os_error();
      if err.raw_os_error() == Some(EINTR) {
        continue;
      }
      return Err(IoError::from(err));
    }
  }
}

/// Batch watch set of parked Linux TCP connections.
pub struct LinuxIdleSet(UnixIdleSet<LinuxSock, LinuxPoller>);

/// Handle naming one Linux connection parked in [`LinuxIdleSet`].
pub struct LinuxIdleSock(UnixIdleSock);

impl IdlePollDriver for LinuxDriver {
  type IdleSet = LinuxIdleSet;
  type IdleSock = LinuxIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    let ep_fd = LinuxPoller::create()?;
    let sock = self.adopt_raw_fd(ep_fd, Domain::V4)?;
    Ok(LinuxIdleSet(UnixIdleSet::new(sock)))
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    let domain = sock.domain();
    park_unix(&mut set.0, sock, domain, token, |sock| {
      self.try_detach_sock(sock)
    })
    .map(LinuxIdleSock)
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    unpark_unix(&mut set.0, idle.0, |fd, domain| {
      self.adopt_raw_fd(fd, domain)
    })
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    close_unix(&mut set.0, idle.0);
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    wait_unix(self, &mut set.0, out, LinuxSock::clear_read_ready).await
  }
}
