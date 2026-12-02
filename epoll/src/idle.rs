#![cfg(all(target_os = "linux", feature = "idle-poll"))]

//! Batch watch of idle connections on the Linux readiness loop.
//!
//! The set owns one nested `epoll` descriptor, registered on the core loop as
//! an ordinary socket. Parking a connection removes it from the core loop and
//! adds it to the nested descriptor under the caller token; one `epoll_wait`
//! on the nested descriptor then reports every connection that became ready.
//! The core loop only wakes when the nested descriptor becomes readable, so a
//! thousand idle connections cost one interest instead of a thousand.

use std::{mem::size_of, os::fd::OwnedFd};

use hio_linux_sys::idle::{create_idle_ep, del_fd, drain_idle, park_fd};
use hio_reactor::{
  idle::{park_sock, unpark_sock, wait_idle},
  net::{UnboundSock as ReactorUnbound, sock_adopt},
};
use hio_trait::{Domain, IdleEvent, IdleParkResult, IdlePollDriver, IoResult, SockType};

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
    park_sock(
      self,
      &set.poll.0,
      sock.0,
      |ep_fd, fd| park_fd(ep_fd, fd, token),
      del_fd,
      |_| {},
    )
    .map(|(fd, domain)| EpollIdleSock(fd, domain))
    .map_err(|(back, err)| (EpollSock(back), err))
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let (fd, domain) = idle.into_parts();
    unpark_sock(self, set.poll.raw_fd(), fd, domain, del_fd).map(EpollSock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    use std::os::fd::AsRawFd;

    del_fd(set.poll.raw_fd(), idle.0.as_raw_fd());
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    wait_idle(&set.poll.0, out, drain_idle).await
  }
}

const _: () = assert!(size_of::<EpollIdleSock>() <= 8);
