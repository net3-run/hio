#![cfg(all(target_os = "linux", feature = "net"))]

//! Batch watch of idle connections on the Linux readiness loop.
//!
//! The set owns one nested `epoll` descriptor, registered on the core loop as
//! an ordinary socket. Parking a connection removes it from the core loop and
//! adds it to the nested descriptor under the caller token; one `epoll_wait`
//! on the nested descriptor then reports every connection that became ready.
//! The core loop only wakes when the nested descriptor becomes readable, so a
//! thousand idle connections cost one interest instead of a thousand.

use std::{
  io,
  mem::size_of,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr,
};

use hio_reactor::{
  READ_KERNEL_MASK, READ_MASK,
  net::{UnboundSock as ReactorUnbound, sock_adopt, wait_read},
};
use hio_trait::{Domain, IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, SockType};
use libc::{
  EEXIST, EINTR, EPOLL_CLOEXEC, EPOLL_CTL_ADD, EPOLL_CTL_DEL, EPOLL_CTL_MOD, EPOLLERR, EPOLLHUP,
  EPOLLIN, EPOLLONESHOT, EPOLLRDHUP, c_int, epoll_create1, epoll_ctl, epoll_event, epoll_wait,
};

use crate::{epoll::EpollDriver, net::EpollSock};

/// Largest batch one nested `epoll_wait` harvests.
const EVENT_BATCH_MAX: usize = 1024;

/// Interest a parked connection registers.
const IDLE_INTEREST: u32 = (EPOLLIN | EPOLLRDHUP | EPOLLONESHOT) as u32;

/// Bits that mark a peer hang-up or error in one event.
const HUP_MASK: u32 = (EPOLLHUP | EPOLLRDHUP | EPOLLERR) as u32;

/// One parked connection and the family it was adopted with.
pub struct EpollIdleSock(OwnedFd, Domain);

impl EpollIdleSock {
  /// Takes the descriptor and the family back.
  #[inline]
  fn into_parts(self) -> (OwnedFd, Domain) {
    (self.0, self.1)
  }
}

/// Batch watch state of one loop.
pub struct EpollIdleSet {
  /// Nested `epoll` descriptor registered on the core loop.
  poll: EpollSock,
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

impl IdlePollDriver for EpollDriver {
  type IdleSet = EpollIdleSet;
  type IdleSock = EpollIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    // SAFETY: `EPOLL_CLOEXEC` is a flag with no pointer argument; a successful
    // call returns a fresh descriptor that no other owner holds.
    let raw = unsafe { epoll_create1(EPOLL_CLOEXEC) };
    if raw < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `raw` is fresh and this value is its only owner.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    // The nested descriptor is driven by the same loop as every socket, so the
    // set pays one registration and one readiness slot for the whole batch.
    let unbound = ReactorUnbound::from_raw(fd, Domain::V4, SockType::Stream);
    Ok(Self::IdleSet {
      poll: EpollSock(sock_adopt(self, unbound)?),
    })
  }

  fn idle_park(
    &self,
    set: &mut Self::IdleSet,
    sock: Self::Sock,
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
    match ctl(set.poll.raw_fd(), EPOLL_CTL_ADD, fd, &mut ev) {
      Ok(()) => {}
      // Only an interest the kernel already holds is replaced, so an unrelated
      // failure such as `ENOMEM`, `ENOSPC` or `EBADF` reaches the caller.
      Err(err) if err.raw_os_error() == Some(EEXIST) => {
        if let Err(mod_err) = ctl(set.poll.raw_fd(), EPOLL_CTL_MOD, fd, &mut ev) {
          return Err((sock, mod_err));
        }
      }
      Err(err) => return Err((sock, err)),
    }
    // The nested registration is in place, so the core loop may drop its own.
    // `detach_fd` gives the descriptor back without closing it; a handle that
    // was already closed comes back unchanged and the nested entry is undone.
    match sock.0.detach_fd() {
      Ok(fd) => Ok(EpollIdleSock(fd, domain)),
      Err(back) => {
        del(set.poll.raw_fd(), fd);
        Err((EpollSock(back), IoError::closed()))
      }
    }
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let (fd, domain) = idle.into_parts();
    del(set.poll.raw_fd(), fd.as_raw_fd());
    let unbound = ReactorUnbound::from_raw(fd, domain, SockType::Stream);
    sock_adopt(self, unbound).map(EpollSock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    del(set.poll.raw_fd(), idle.0.as_raw_fd());
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    let ep_fd = set.poll.raw_fd();
    loop {
      let cnt = drain(ep_fd, out)?;
      if cnt > 0 || out.is_empty() {
        return Ok(cnt);
      }
      // A stale cached readiness would satisfy the next wait without a kernel
      // report, so it is dropped before parking.
      set.poll.0.ready().clear(READ_MASK);
      let cnt = drain(ep_fd, out)?;
      if cnt > 0 {
        return Ok(cnt);
      }
      wait_read(&set.poll.0, READ_KERNEL_MASK).await?;
    }
  }
}

const _: () = assert!(size_of::<EpollIdleSock>() <= 8);
const _: () = assert!(size_of::<(OwnedFd, Domain)>() <= 8);
