//! Linux `epoll` idle batch watch over `LinuxDriver` (`io_uring` and `epoll`).

use std::{
  io,
  os::fd::{FromRawFd, OwnedFd, RawFd},
  ptr,
};

use hio_linux::{LinuxDriver, LinuxSock};
use hio_trait::{Domain, IoError, IoResult};
use libc::{
  EINTR, EPOLL_CLOEXEC, EPOLL_CTL_ADD, EPOLL_CTL_DEL, EPOLL_CTL_MOD, EPOLLERR, EPOLLHUP, EPOLLIN,
  EPOLLONESHOT, EPOLLRDHUP, MSG_NOSIGNAL, c_int, epoll_create1, epoll_ctl, epoll_event, epoll_wait,
};

use crate::{
  IdleEvent, IdleKey, IdleParkResult, IdlePollDriver,
  unix::{
    DRAIN_BATCH_CAP, UnixIdleSet, UnixPoller, close_unix, park_unix, rearm_unix, reclaim_unix,
    try_recv_unix, try_send_unix, unpark_unix, wait_unix,
  },
};

/// Flags indicating peer close or socket error on an epoll readiness event.
const EP_HUP_MASK: u32 = (EPOLLRDHUP | EPOLLHUP | EPOLLERR) as u32;

/// Flags armed on each parked socket for one-shot readability and half-close.
const EP_PARK_EVENTS: u32 = (EPOLLIN | EPOLLRDHUP | EPOLLONESHOT) as u32;

/// Zeroed `epoll_event` template used to stack-allocate batch drain buffers.
const ZERO_EPOLL_EVENT: epoll_event = epoll_event { events: 0, u64: 0 };

/// Linux nested-`epoll` backend implementing [`UnixPoller`] as a zero-sized type.
pub struct LinuxPoller;

impl LinuxPoller {
  /// Issues `epoll_ctl(op, fd)` with one-shot readiness keyed by `key`.
  #[inline]
  fn ctl(set_fd: RawFd, op: c_int, fd: RawFd, key: u64) -> IoResult<()> {
    let mut ev = epoll_event {
      events: EP_PARK_EVENTS,
      u64: key,
    };
    // SAFETY: `set_fd` is our open epoll fd and `fd` stays open across the call.
    let res = unsafe { epoll_ctl(set_fd, op, fd, &raw mut ev) };
    if res < 0 {
      Err(IoError::from(io::Error::last_os_error()))
    } else {
      Ok(())
    }
  }
}

impl UnixPoller for LinuxPoller {
  const AUTO_DEL_ON_FIRE: bool = false;
  const SEND_FLAG: c_int = MSG_NOSIGNAL;

  fn create() -> IoResult<(OwnedFd, Self)> {
    // SAFETY: `EPOLL_CLOEXEC` is the sole flag accepted by `epoll_create1`.
    let raw = unsafe { epoll_create1(EPOLL_CLOEXEC) };
    if raw < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `raw` is a newly created descriptor owned exclusively here.
    Ok((unsafe { OwnedFd::from_raw_fd(raw) }, Self))
  }

  #[inline]
  fn register(&mut self, set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<()> {
    Self::ctl(set_fd, EPOLL_CTL_ADD, fd, key)
  }

  #[inline]
  fn rearm(&mut self, set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<bool> {
    Self::ctl(set_fd, EPOLL_CTL_MOD, fd, key)?;
    Ok(false)
  }

  #[inline]
  fn cancel_queued(&mut self, _fd: RawFd) -> bool {
    false
  }

  #[inline]
  fn unregister(&mut self, set_fd: RawFd, fd: RawFd) {
    // SAFETY: `set_fd` and `fd` are live descriptors; error on double removal is harmless.
    unsafe { epoll_ctl(set_fd, EPOLL_CTL_DEL, fd, ptr::null_mut()) };
  }

  fn drain_with(
    &mut self,
    set_fd: RawFd,
    max_cnt: usize,
    mut on_ev: impl FnMut(u64, bool),
  ) -> IoResult<usize> {
    let want = max_cnt.min(DRAIN_BATCH_CAP);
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
        for ev in &buf[..cnt] {
          on_ev(ev.u64, (ev.events & EP_HUP_MASK) != 0);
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

  #[inline]
  fn reclaim(&mut self) {}
}

/// Batch watch set of parked Linux TCP connections and inline caller state `T`.
pub struct LinuxIdleSet<T = ()>(UnixIdleSet<LinuxSock, LinuxPoller, T>);

impl IdlePollDriver for LinuxDriver {
  type IdleSet<T> = LinuxIdleSet<T>;

  fn idle_set_new<T>(&self) -> IoResult<Self::IdleSet<T>> {
    let (ep_fd, ops) = LinuxPoller::create()?;
    let sock = self.adopt_raw_fd(ep_fd, Domain::V4)?;
    Ok(LinuxIdleSet(UnixIdleSet::new(sock, ops)))
  }

  #[inline]
  fn idle_len<T>(set: &Self::IdleSet<T>) -> usize {
    set.0.len()
  }

  #[inline]
  fn idle_page_cnt<T>(set: &Self::IdleSet<T>) -> usize {
    set.0.page_cnt()
  }

  fn idle_park<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    sock: Self::Sock,
    meta: T,
  ) -> IdleParkResult<(Self::Sock, T)> {
    let domain = sock.domain();
    park_unix(&mut set.0, sock, domain, meta, |sock| {
      self.try_detach_sock(sock)
    })
  }

  #[inline]
  fn idle_get<T>(set: &Self::IdleSet<T>, key: IdleKey) -> Option<&T> {
    set.0.get(key)
  }

  #[inline]
  fn idle_get_mut<T>(set: &mut Self::IdleSet<T>, key: IdleKey) -> Option<&mut T> {
    set.0.get_mut(key)
  }

  #[inline]
  fn idle_try_recv<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    key: IdleKey,
    buf: &mut [u8],
  ) -> IoResult<usize> {
    try_recv_unix(&mut set.0, key, buf)
  }

  #[inline]
  fn idle_try_send<T>(
    &self,
    set: &mut Self::IdleSet<T>,
    key: IdleKey,
    buf: &[u8],
  ) -> IoResult<usize> {
    try_send_unix(&mut set.0, key, buf)
  }

  #[inline]
  fn idle_rearm<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> IoResult<()> {
    rearm_unix(&mut set.0, key)
  }

  fn idle_unpark<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> IoResult<(Self::Sock, T)> {
    unpark_unix(&mut set.0, key, |fd, domain| self.adopt_raw_fd(fd, domain))
  }

  #[inline]
  fn idle_close<T>(&self, set: &mut Self::IdleSet<T>, key: IdleKey) -> Option<T> {
    close_unix(&mut set.0, key)
  }

  #[inline]
  fn idle_reclaim<T>(&self, set: &mut Self::IdleSet<T>) -> usize {
    reclaim_unix(&mut set.0)
  }

  async fn idle_wait<'a, T>(
    &'a self,
    set: &'a mut Self::IdleSet<T>,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    wait_unix(self, &mut set.0, out, LinuxSock::clear_read_ready).await
  }
}
