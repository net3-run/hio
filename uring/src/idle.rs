#![cfg(all(target_os = "linux", feature = "net"))]

//! Batch watch of idle connections on the Linux completion loop.
//!
//! Idle connections do not need a ring entry each. The set keeps one nested
//! `epoll` descriptor, parks a connection by registering it there under the
//! caller token, and waits for the nested descriptor through a single readable
//! poll on the ring. A thousand parked connections therefore cost one ring
//! entry while they wait, instead of one poll per connection.

use std::{
  io,
  mem::size_of,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr,
};

use hio_trait::{Domain, IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, SockType};
use libc::{
  EEXIST, EINTR, EPOLL_CLOEXEC, EPOLL_CTL_ADD, EPOLL_CTL_DEL, EPOLL_CTL_MOD, EPOLLERR, EPOLLHUP,
  EPOLLIN, EPOLLONESHOT, EPOLLRDHUP, c_int, epoll_create1, epoll_ctl, epoll_event, epoll_wait,
};

use crate::{
  cancel::{OpFuture, PollInOp},
  net::UringSock,
  uring::UringDriver,
};

/// Largest batch one nested `epoll_wait` harvests.
const EVENT_BATCH_MAX: usize = 1024;

/// Interest a parked connection registers.
const IDLE_INTEREST: u32 = (EPOLLIN | EPOLLRDHUP | EPOLLONESHOT) as u32;

/// Bits that mark a peer hang-up or error in one event.
const HUP_MASK: u32 = (EPOLLHUP | EPOLLRDHUP | EPOLLERR) as u32;

/// One parked connection and the family it was adopted with.
pub struct UringIdleSock(OwnedFd, Domain);

impl UringIdleSock {
  /// Takes the descriptor and the family back.
  #[inline]
  fn into_parts(self) -> (OwnedFd, Domain) {
    (self.0, self.1)
  }
}

/// Batch watch state of one loop.
pub struct UringIdleSet {
  /// Nested `epoll` descriptor the ring polls for the whole batch.
  ep_fd: OwnedFd,
}

/// Applies one `epoll_ctl` call on `ep_fd`.
fn ctl(ep_fd: RawFd, op: c_int, fd: RawFd, ev: &mut epoll_event) -> IoResult<()> {
  // SAFETY: `ep_fd` is a live epoll descriptor, `fd` is open for this call, and
  // `ev` is one fully initialized event.
  let rc = unsafe { epoll_ctl(ep_fd, op, fd, ptr::from_mut(ev)) };
  if rc == 0 {
    Ok(())
  } else {
    Err(IoError::from(io::Error::last_os_error()))
  }
}

/// Removes `fd` from `ep_fd`, treating an already absent interest as success.
fn del(ep_fd: RawFd, fd: RawFd) {
  let mut ev = epoll_event { events: 0, u64: 0 };
  // SAFETY: `ep_fd` is a live epoll descriptor and `fd` names an interest this
  // set attempted to register; a missing entry is ignored by the caller.
  let _ = unsafe { epoll_ctl(ep_fd, EPOLL_CTL_DEL, fd, &raw mut ev) };
}

/// Harvests the events the nested descriptor already holds.
fn drain(ep_fd: RawFd, out: &mut [IdleEvent]) -> IoResult<usize> {
  if out.is_empty() {
    return Ok(0);
  }
  let cap = out.len().min(EVENT_BATCH_MAX);
  let mut ev_li = [epoll_event { events: 0, u64: 0 }; EVENT_BATCH_MAX];
  loop {
    // SAFETY: `ev_li` names `cap` writable events and `ep_fd` is a live epoll
    // descriptor; a zero timeout makes the call non-blocking.
    let rc = unsafe { epoll_wait(ep_fd, ev_li.as_mut_ptr(), cap as c_int, 0) };
    if rc < 0 {
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() == Some(EINTR) {
        continue;
      }
      return Err(err);
    }
    let cnt = rc as usize;
    for (slot, ev) in out.iter_mut().zip(ev_li.iter()).take(cnt) {
      *slot = IdleEvent {
        token: ev.u64,
        hup: ev.events & HUP_MASK != 0,
      };
    }
    return Ok(cnt);
  }
}

impl IdlePollDriver for UringDriver {
  type IdleSet = UringIdleSet;
  type IdleSock = UringIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    // SAFETY: `EPOLL_CLOEXEC` is a flag with no pointer argument; a successful
    // call returns a fresh descriptor that no other owner holds.
    let raw = unsafe { epoll_create1(EPOLL_CLOEXEC) };
    if raw < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `raw` is fresh and this value is its only owner.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    Ok(UringIdleSet { ep_fd: fd })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    mut sock: UringSock,
    token: u64,
  ) -> IdleParkResult<Self::Sock, Self::IdleSock> {
    let fd = sock.raw_fd();
    if fd < 0 {
      return Err((sock, IoError::closed()));
    }
    let domain = sock.domain();
    let mut ev = epoll_event {
      events: IDLE_INTEREST,
      u64: token,
    };
    match ctl(set.ep_fd.as_raw_fd(), EPOLL_CTL_ADD, fd, &mut ev) {
      Ok(()) => {}
      // Only an interest the kernel already holds is replaced, so an unrelated
      // failure such as `ENOMEM`, `ENOSPC` or `EBADF` reaches the caller.
      Err(err) if err.raw_os_error() == Some(EEXIST) => {
        if let Err(mod_err) = ctl(set.ep_fd.as_raw_fd(), EPOLL_CTL_MOD, fd, &mut ev) {
          return Err((sock, mod_err));
        }
      }
      Err(err) => return Err((sock, err)),
    }
    match sock.try_detach_fd() {
      // The ring slot and fixed-table index are released, and the descriptor
      // moves into the parked handle without being closed.
      Ok(fd) => Ok(UringIdleSock(fd, domain)),
      // A descriptor still shared with an in-flight request cannot be detached,
      // so the nested entry is undone and the intact handle returns.
      Err(err) => {
        del(set.ep_fd.as_raw_fd(), fd);
        Err((sock, err))
      }
    }
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let (fd, domain) = idle.into_parts();
    del(set.ep_fd.as_raw_fd(), fd.as_raw_fd());
    Ok(self.adopt_owned(fd, domain, SockType::Stream))
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    del(set.ep_fd.as_raw_fd(), idle.0.as_raw_fd());
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    let ep_fd = set.ep_fd.as_raw_fd();
    loop {
      let cnt = drain(ep_fd, out)?;
      if cnt > 0 || out.is_empty() {
        return Ok(cnt);
      }
      // A level poll on the nested descriptor resolves once it becomes
      // readable; the loop then harvests every queued event without blocking.
      OpFuture::new(&self.inner, PollInOp::new(ep_fd)).await?;
    }
  }
}

const _: () = assert!(size_of::<UringIdleSock>() <= 8);
const _: () = assert!(size_of::<(OwnedFd, Domain)>() <= 8);
