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
  mem::size_of,
  os::fd::{AsRawFd, OwnedFd},
};

use hio_linux_sys::idle::{create_idle_ep, del_fd, drain_idle, park_fd};
use hio_reactor::{
  READ_KERNEL_MASK, READ_MASK, ReactorHost,
  net::{UnboundSock as ReactorUnbound, sock_adopt, wait_read},
};
use hio_trait::{
  Domain, ErrorKind, IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, SockType,
  text::TXT_FOREIGN_SOCK,
};

use crate::{epoll::EpollDriver, net::EpollSock};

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

impl IdlePollDriver for EpollDriver {
  type IdleSet = EpollIdleSet;
  type IdleSock = EpollIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    let fd = create_idle_ep()?;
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
    if !sock.0.belongs_to(self.inner_rc()) || !set.poll.0.belongs_to(self.inner_rc()) {
      return Err((sock, IoError::invalid_input(TXT_FOREIGN_SOCK)));
    }
    if self.inner_rc().try_borrow_mut().is_err() {
      return Err((sock, IoError::new(ErrorKind::WouldBlock)));
    }
    let ep_fd = set.poll.raw_fd();
    let fd = sock.raw_fd();
    if ep_fd < 0 || fd < 0 {
      return Err((sock, IoError::closed()));
    }
    let domain = sock.domain();
    if let Err(err) = park_fd(ep_fd, fd, token) {
      return Err((sock, err));
    }
    // The nested registration is in place, so the core loop may drop its own.
    // `detach_fd` gives the descriptor back without closing it; a handle that
    // was already closed comes back unchanged and the nested entry is undone.
    match sock.0.detach_fd() {
      Ok(detached) => {
        if detached.as_raw_fd() != fd {
          del_fd(ep_fd, fd);
          let _ = park_fd(ep_fd, detached.as_raw_fd(), token);
        }
        Ok(EpollIdleSock(detached, domain))
      }
      Err(back) => {
        del_fd(ep_fd, fd);
        Err((EpollSock(back), IoError::closed()))
      }
    }
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let (fd, domain) = idle.into_parts();
    del_fd(set.poll.raw_fd(), fd.as_raw_fd());
    let unbound = ReactorUnbound::from_raw(fd, domain, SockType::Stream);
    sock_adopt(self, unbound).map(EpollSock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    del_fd(set.poll.raw_fd(), idle.0.as_raw_fd());
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    let ep_fd = set.poll.raw_fd();
    loop {
      let cnt = drain_idle(ep_fd, out)?;
      if cnt > 0 || out.is_empty() {
        return Ok(cnt);
      }
      // A stale cached readiness would satisfy the next wait without a kernel
      // report, so it is dropped before parking.
      set.poll.0.ready().clear(READ_MASK);
      let cnt = drain_idle(ep_fd, out)?;
      if cnt > 0 {
        return Ok(cnt);
      }
      wait_read(&set.poll.0, READ_KERNEL_MASK).await?;
    }
  }
}

const _: () = assert!(size_of::<EpollIdleSock>() <= 8);
const _: () = assert!(size_of::<(OwnedFd, Domain)>() <= 8);
