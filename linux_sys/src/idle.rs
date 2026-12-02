#![cfg(all(target_os = "linux", feature = "idle-poll"))]

//! Shared nested-`epoll` helpers for the Linux idle connection batch watches.
//!
//! Both the `epoll` and `io_uring` drivers park idle sockets onto a single
//! nested `epoll` descriptor under caller tokens and harvest ready events in
//! batches without zero-initializing large stack arrays.

use std::{
  io,
  mem::MaybeUninit,
  os::fd::{FromRawFd, OwnedFd, RawFd},
  ptr,
};

use hio_trait::{IdleEvent, IoError, IoResult};
use libc::{
  EEXIST, EINTR, EPOLL_CLOEXEC, EPOLL_CTL_ADD, EPOLL_CTL_DEL, EPOLL_CTL_MOD, EPOLLERR, EPOLLHUP,
  EPOLLIN, EPOLLONESHOT, EPOLLRDHUP, c_int, epoll_create1, epoll_ctl, epoll_event, epoll_wait,
};

/// Largest batch harvested per `epoll_wait` syscall.
const EVENT_BATCH_MAX: usize = 256;

/// Interest a parked connection registers.
const IDLE_INTEREST: u32 = (EPOLLIN | EPOLLRDHUP | EPOLLONESHOT) as u32;

/// Bits that mark a peer hang-up or error in one event.
const HUP_MASK: u32 = (EPOLLHUP | EPOLLRDHUP | EPOLLERR) as u32;

/// Creates a new close-on-exec nested `epoll` descriptor.
pub fn create_idle_ep() -> IoResult<OwnedFd> {
  // SAFETY: `EPOLL_CLOEXEC` takes no pointer argument and returns a fresh
  // descriptor that this value owns exclusively.
  let raw = unsafe { epoll_create1(EPOLL_CLOEXEC) };
  if raw < 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // SAFETY: `raw` is a fresh descriptor with no other owner.
  Ok(unsafe { OwnedFd::from_raw_fd(raw) })
}

/// Applies one `epoll_ctl` operation on `ep_fd`.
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

/// Registers or replaces `fd` on `ep_fd` under `token`.
///
/// Only an existing registration (`EEXIST`) falls back to `EPOLL_CTL_MOD`, so
/// resource or descriptor errors reach the caller unchanged.
pub fn park_fd(ep_fd: RawFd, fd: RawFd, token: u64) -> IoResult<()> {
  let mut ev = epoll_event {
    events: IDLE_INTEREST,
    u64: token,
  };
  match ctl(ep_fd, EPOLL_CTL_ADD, fd, &mut ev) {
    Ok(()) => Ok(()),
    Err(err) if err.raw_os_error() == Some(EEXIST) => ctl(ep_fd, EPOLL_CTL_MOD, fd, &mut ev),
    Err(err) => Err(err),
  }
}

/// Removes `fd` from `ep_fd`, ignoring an already absent interest.
pub fn del_fd(ep_fd: RawFd, fd: RawFd) {
  let mut ev = epoll_event { events: 0, u64: 0 };
  // SAFETY: `ep_fd` is a live epoll descriptor and `fd` names an interest this
  // set attempted to register; a missing entry is ignored by the caller.
  let _ = unsafe { epoll_ctl(ep_fd, EPOLL_CTL_DEL, fd, &raw mut ev) };
}

/// Harvests ready events from `ep_fd` without blocking, filling up to `out.len()`.
pub fn drain_idle(ep_fd: RawFd, out: &mut [IdleEvent]) -> IoResult<usize> {
  if out.is_empty() {
    return Ok(0);
  }
  let mut ev_li = [const { MaybeUninit::<epoll_event>::uninit() }; EVENT_BATCH_MAX];
  let mut total = 0usize;
  while total < out.len() {
    let cap = (out.len() - total).min(EVENT_BATCH_MAX);
    // SAFETY: `ev_li` holds `EVENT_BATCH_MAX >= cap` writable slots and `ep_fd`
    // is a live epoll descriptor; a zero timeout makes the call non-blocking.
    let rc = unsafe {
      epoll_wait(
        ep_fd,
        ev_li.as_mut_ptr().cast::<epoll_event>(),
        cap as c_int,
        0,
      )
    };
    if rc < 0 {
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() == Some(EINTR) {
        continue;
      }
      if total > 0 {
        return Ok(total);
      }
      return Err(err);
    }
    let cnt = rc as usize;
    for (slot, ev) in out[total..].iter_mut().zip(&ev_li[..cnt]) {
      // SAFETY: the kernel initialized `ev_li[..cnt]` with `cnt <= cap`.
      let ev = unsafe { ev.assume_init_ref() };
      *slot = IdleEvent {
        token: ev.u64,
        hup: ev.events & HUP_MASK != 0,
      };
    }
    total += cnt;
    if cnt < cap {
      break;
    }
  }
  Ok(total)
}
