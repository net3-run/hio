#![cfg(all(unix, feature = "idle-poll"))]

//! Shared readiness helpers for Unix idle-connection batch watches.
//!
//! Both the Linux `epoll` loop and the macOS `kqueue` loop park idle sockets in
//! a nested poller descriptor and adopt them back into the core loop on wake.
//! Extracting the detach, rollback and wait loop here keeps every safety check
//! and readiness clear identical across backends.

use std::os::fd::{AsRawFd, OwnedFd, RawFd};

use hio_trait::{
  Domain, ErrorKind, IdleEvent, IdleParkResult, IoError, IoResult, SockType,
  text::TXT_FOREIGN_SOCK,
};

use crate::{
  host::ReactorHost,
  net::{Sock, UnboundSock, sock_adopt, wait_read},
  ready::{READ_KERNEL_MASK, READ_MASK},
};

impl<H: ReactorHost> Sock<H> {
  /// Releases this handle's loop registration and returns the descriptor.
  ///
  /// The kernel interest and the readiness slot are dropped without closing the
  /// descriptor, so another owner may register it again, as the idle-connection
  /// batch watch does. The handle is consumed either way; the descriptor comes
  /// back untouched on success, or the unchanged handle comes back when it was
  /// already closed.
  pub fn detach_fd(self) -> Result<OwnedFd, Self> {
    let Some(fd) = self.ready.take_fd() else {
      return Err(self);
    };
    self.ready.closed.set(true);
    let key = self.ready.key();
    let registered = self.ready.registered();
    let mut fd = Some(fd);
    if let Some(owner) = self.owner.upgrade() {
      match owner.try_borrow_mut() {
        Ok(mut inner) => H::unregister_sock(
          &mut inner,
          key,
          fd.as_ref().map(AsRawFd::as_raw_fd),
          registered,
        ),
        // A detach from inside a loop callback cannot reach the borrow. The
        // release is queued, and the caller receives a duplicate so the
        // descriptor stays open until that queued release runs.
        Err(_) => {
          if let Some(original) = fd.take() {
            match original.try_clone() {
              Ok(clone) => {
                H::defer_unregister(&self.owner, key, original);
                fd = Some(clone);
              }
              // The duplicate failed, so the original stays with the caller and
              // the queued release is skipped to avoid closing it twice.
              Err(_) => fd = Some(original),
            }
          }
        }
      }
    }
    let mut waker_li = Vec::new();
    self.ready.take_waker(&mut waker_li);
    for waker in waker_li {
      waker.wake();
    }
    match fd {
      Some(fd) => Ok(fd),
      None => Err(self),
    }
  }
}

/// Registers `sock` onto the nested poller `poll` and detaches it from `host`.
///
/// The caller checks ownership and loop-borrow preconditions here so every
/// backend rejects foreign loops, re-entrant loop borrows, and closed handles
/// consistently before detaching the handle from the core loop.
pub fn park_sock<H: ReactorHost>(
  host: &H,
  poll: &Sock<H>,
  sock: Sock<H>,
  register: impl FnOnce(RawFd, RawFd) -> IoResult<()>,
  rollback: impl FnOnce(RawFd, RawFd),
  after_detach: impl FnOnce(RawFd),
) -> IdleParkResult<Sock<H>, (OwnedFd, Domain)> {
  if !sock.belongs_to(host.inner_rc()) || !poll.belongs_to(host.inner_rc()) {
    return Err((sock, IoError::invalid_input(TXT_FOREIGN_SOCK)));
  }
  if host.inner_rc().try_borrow_mut().is_err() {
    return Err((sock, IoError::new(ErrorKind::WouldBlock)));
  }
  let set_fd = poll.raw_fd();
  let fd = sock.raw_fd();
  if set_fd < 0 || fd < 0 {
    return Err((sock, IoError::closed()));
  }
  let domain = sock.domain();
  if let Err(err) = register(set_fd, fd) {
    return Err((sock, err));
  }
  match sock.detach_fd() {
    Ok(detached) => {
      debug_assert_eq!(detached.as_raw_fd(), fd);
      after_detach(fd);
      Ok((detached, domain))
    }
    Err(back) => {
      rollback(set_fd, fd);
      Err((back, IoError::closed()))
    }
  }
}

/// Removes `fd` from the nested poller and re-adopts it onto `host`.
#[inline]
pub fn unpark_sock<H: ReactorHost>(
  host: &H,
  set_fd: RawFd,
  fd: OwnedFd,
  domain: Domain,
  remove: impl FnOnce(RawFd, RawFd),
) -> IoResult<Sock<H>> {
  remove(set_fd, fd.as_raw_fd());
  let unbound = UnboundSock::from_raw(fd, domain, SockType::Stream);
  sock_adopt(host, unbound)
}

/// Drains queued events from `poll`, parking the task until readable when empty.
pub async fn wait_idle<H: ReactorHost>(
  poll: &Sock<H>,
  out: &mut [IdleEvent],
  mut drain: impl FnMut(RawFd, &mut [IdleEvent]) -> IoResult<usize>,
) -> IoResult<usize> {
  let set_fd = poll.raw_fd();
  loop {
    let cnt = drain(set_fd, out)?;
    if cnt > 0 || out.is_empty() {
      return Ok(cnt);
    }
    // A stale cached readiness would satisfy the next wait without a kernel
    // report, so it is dropped before parking.
    poll.ready().clear(READ_MASK);
    let cnt = drain(set_fd, out)?;
    if cnt > 0 {
      return Ok(cnt);
    }
    wait_read(poll, READ_KERNEL_MASK).await?;
  }
}
