#![cfg(all(target_os = "macos", feature = "net"))]

//! Batch watch of idle connections on the macOS readiness loop.
//!
//! The set owns one nested `kqueue` descriptor registered on the core loop as
//! an ordinary socket. Parking a connection removes it from the core loop and
//! adds a one-shot read filter on the nested descriptor under the caller token;
//! the core loop only wakes when the nested descriptor becomes readable.

use std::{
  io,
  mem::{MaybeUninit, size_of},
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr,
};

use hio_reactor::{
  READ_KERNEL_MASK, READ_MASK, ReactorHost,
  net::{UnboundSock as ReactorUnbound, sock_adopt, wait_read},
};
use hio_trait::{
  Domain, ErrorKind, IdleEvent, IdleParkResult, IdlePollDriver, IoError, IoResult, SockType,
  text::TXT_FOREIGN_SOCK,
};
use libc::{
  EINTR, EV_ADD, EV_DELETE, EV_EOF, EV_ERROR, EV_ONESHOT, EVFILT_READ, EVFILT_WRITE, F_SETFD,
  FD_CLOEXEC, KEVENT_FLAG_ERROR_EVENTS, KEVENT_FLAG_IMMEDIATE, c_int, fcntl, kevent64, kevent64_s,
  kqueue, timespec,
};

use crate::{
  kqueue::{EMPTY_EVENT, MacDriver},
  net::MacSock,
};

/// Largest batch one nested `kevent64` harvests.
const EVENT_BATCH_MAX: usize = 256;

/// One parked connection and the family it was adopted with.
pub struct MacIdleSock(OwnedFd, Domain);

impl MacIdleSock {
  /// Takes the descriptor and the family back.
  #[inline]
  fn into_parts(self) -> (OwnedFd, Domain) {
    (self.0, self.1)
  }
}

/// Batch watch state of one loop.
pub struct MacIdleSet {
  /// Nested `kqueue` descriptor registered on the core loop.
  poll: MacSock,
}

/// Submits one change and reports a kernel rejection.
fn submit(kq_fd: RawFd, change: &kevent64_s) -> IoResult<()> {
  let mut receipt = [kevent64_s {
    ident: 0,
    filter: 0,
    flags: 0,
    fflags: 0,
    data: 0,
    udata: 0,
    ext: [0, 0],
  }; 1];
  loop {
    // SAFETY: `kq_fd` is a live kqueue, `change` names one readable change, and
    // `receipt` holds one writable event slot for the duration of the call.
    let rc = unsafe {
      kevent64(
        kq_fd,
        change,
        1,
        receipt.as_mut_ptr(),
        1,
        KEVENT_FLAG_IMMEDIATE | KEVENT_FLAG_ERROR_EVENTS,
        ptr::null(),
      )
    };
    if rc < 0 {
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() == Some(EINTR) {
        continue;
      }
      return Err(err);
    }
    // The kernel consumed the change and answered it with one receipt; a
    // non-zero payload names the rejection.
    return match receipt[0].flags & EV_ERROR {
      0 => Ok(()),
      _ if receipt[0].data == 0 => Ok(()),
      _ => Err(IoError::from(io::Error::from_raw_os_error(
        receipt[0].data as c_int,
      ))),
    };
  }
}

/// Removes both socket filters of `fd`, ignoring an absent filter.
///
/// A parked descriptor stays open, so closing it cannot be relied on to drop
/// the knotes of the main loop; both filters must be deleted explicitly.
fn delete(kq_fd: RawFd, fd: RawFd) {
  let change_li = [
    kevent64_s {
      ident: fd as u64,
      filter: EVFILT_READ,
      flags: EV_DELETE,
      fflags: 0,
      data: 0,
      udata: 0,
      ext: [0, 0],
    },
    kevent64_s {
      ident: fd as u64,
      filter: EVFILT_WRITE,
      flags: EV_DELETE,
      fflags: 0,
      data: 0,
      udata: 0,
      ext: [0, 0],
    },
  ];
  // A receipt slot per change keeps XNU from stopping at the first `ENOENT`,
  // so the write filter is deleted even when the read filter is already gone.
  let mut receipt = [EMPTY_EVENT; 2];
  loop {
    // SAFETY: `kq_fd` is a live kqueue, `change_li` names two readable changes,
    // and `receipt` offers one writable event slot per change for the duration
    // of the call.
    let rc = unsafe {
      kevent64(
        kq_fd,
        change_li.as_ptr(),
        change_li.len() as c_int,
        receipt.as_mut_ptr(),
        receipt.len() as c_int,
        KEVENT_FLAG_IMMEDIATE | KEVENT_FLAG_ERROR_EVENTS,
        ptr::null(),
      )
    };
    if rc < 0 {
      let err = IoError::from(io::Error::last_os_error());
      if err.raw_os_error() == Some(EINTR) {
        continue;
      }
      return;
    }
    // Every returned receipt names a filter that was already absent or another
    // best-effort rejection, and the kernel evaluated both changes regardless.
    return;
  }
}

/// Harvests the events the nested descriptor already holds.
fn drain(kq_fd: RawFd, out: &mut [IdleEvent]) -> IoResult<usize> {
  if out.is_empty() {
    return Ok(0);
  }
  let mut ev_li = [const { MaybeUninit::<kevent64_s>::uninit() }; EVENT_BATCH_MAX];
  let ts = timespec {
    tv_sec: 0,
    tv_nsec: 0,
  };
  let mut total = 0usize;
  while total < out.len() {
    let cap = (out.len() - total).min(EVENT_BATCH_MAX);
    // SAFETY: `kq_fd` is a live kqueue, no changes are submitted, `ev_li` holds
    // `EVENT_BATCH_MAX >= cap` writable slots, and `ts` names a zero timeout.
    let rc = unsafe {
      kevent64(
        kq_fd,
        ptr::null(),
        0,
        ev_li.as_mut_ptr().cast::<kevent64_s>(),
        cap as c_int,
        KEVENT_FLAG_IMMEDIATE,
        &raw const ts,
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
        token: ev.udata,
        hup: ev.flags & (EV_EOF | EV_ERROR) != 0,
      };
    }
    total += cnt;
    if cnt < cap {
      break;
    }
  }
  Ok(total)
}

impl IdlePollDriver for MacDriver {
  type IdleSet = MacIdleSet;
  type IdleSock = MacIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    // SAFETY: `kqueue` takes no pointer argument and returns a fresh descriptor
    // or a negative error.
    let raw = unsafe { kqueue() };
    if raw < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `raw` is a fresh descriptor that this function now owns.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    // SAFETY: `fd` is live and `F_SETFD` only writes its descriptor flags.
    let res = unsafe { fcntl(fd.as_raw_fd(), F_SETFD, FD_CLOEXEC) };
    if res < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    let unbound = ReactorUnbound::from_raw(fd, Domain::V4, SockType::Stream);
    Ok(MacIdleSet {
      poll: MacSock(sock_adopt(self, unbound)?),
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
    let kq_fd = set.poll.raw_fd();
    let fd = sock.raw_fd();
    if kq_fd < 0 || fd < 0 {
      return Err((sock, IoError::closed()));
    }
    let domain = sock.domain();
    let change = kevent64_s {
      ident: fd as u64,
      filter: EVFILT_READ,
      flags: EV_ADD | EV_ONESHOT,
      fflags: 0,
      data: 0,
      udata: token,
      ext: [0, 0],
    };
    // The nested registration runs first, so a rejected change can hand the
    // untouched handle back. The main filters are then deleted immediately once
    // the detach succeeds, before this call returns and before the loop can
    // wait, so the descriptor never wakes its previous loop.
    if let Err(err) = submit(kq_fd, &change) {
      return Err((sock, err));
    }
    match sock.0.detach_fd() {
      Ok(detached) => {
        if detached.as_raw_fd() == fd {
          delete(self.kq_fd(), fd);
        } else {
          delete(kq_fd, fd);
          let dup_change = kevent64_s {
            ident: detached.as_raw_fd() as u64,
            ..change
          };
          let _ = submit(kq_fd, &dup_change);
        }
        Ok(MacIdleSock(detached, domain))
      }
      Err(back) => {
        delete(kq_fd, fd);
        Err((MacSock(back), IoError::closed()))
      }
    }
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    let (fd, domain) = idle.into_parts();
    delete(set.poll.raw_fd(), fd.as_raw_fd());
    let unbound = ReactorUnbound::from_raw(fd, domain, SockType::Stream);
    sock_adopt(self, unbound).map(MacSock)
  }

  fn idle_close(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) {
    delete(set.poll.raw_fd(), idle.0.as_raw_fd());
  }

  async fn idle_wait<'a>(
    &'a self,
    set: &'a mut Self::IdleSet,
    out: &'a mut [IdleEvent],
  ) -> IoResult<usize> {
    let kq_fd = set.poll.raw_fd();
    loop {
      let cnt = drain(kq_fd, out)?;
      if cnt > 0 || out.is_empty() {
        return Ok(cnt);
      }
      // A stale cached readiness would satisfy the next wait without a kernel
      // report, so it is dropped before parking.
      set.poll.0.ready().clear(READ_MASK);
      let cnt = drain(kq_fd, out)?;
      if cnt > 0 {
        return Ok(cnt);
      }
      wait_read(&set.poll.0, READ_KERNEL_MASK).await?;
    }
  }
}

const _: () = assert!(size_of::<MacIdleSock>() <= 8);
const _: () = assert!(size_of::<(OwnedFd, Domain)>() <= 8);
