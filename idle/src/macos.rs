//! macOS nested `kqueue` idle batch watch over `MacDriver`.

use std::{
  io,
  mem::zeroed,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr,
};

use hio_mac::{MacDriver, MacSock, UnboundSock};
use hio_trait::{Domain, IoError, IoResult, NetDriver, SockType};
use libc::{
  EINTR, EV_ADD, EV_DELETE, EV_ENABLE, EV_EOF, EV_ERROR, EV_ONESHOT, EV_RECEIPT, EVFILT_READ,
  F_SETFD, FD_CLOEXEC, KEVENT_FLAG_IMMEDIATE, KEVENT_FLAG_NONE, c_int, fcntl, kevent64, kevent64_s,
  kqueue, timespec,
};

use crate::{
  IdleEvent, IdleParkResult, IdlePollDriver,
  unix::{
    DRAIN_BATCH_CAP, UnixIdleSet, UnixIdleSock, UnixPoller, close_unix, park_unix, unpark_unix,
    wait_unix,
  },
};

/// Zeroed `kevent64_s` template for stack-allocated drain batches.
const ZERO_KEVENT: kevent64_s = kevent64_s {
  ident: 0,
  filter: 0,
  flags: 0,
  fflags: 0,
  data: 0,
  udata: 0,
  ext: [0; 2],
};

/// Filter flags indicating EOF or asynchronous error on a kqueue event.
const KQ_HUP_FLAGS: u16 = EV_EOF | EV_ERROR;

/// macOS nested-`kqueue` backend implementing [`UnixPoller`].
pub struct MacPoller;

impl UnixPoller for MacPoller {
  fn create() -> IoResult<OwnedFd> {
    // SAFETY: `kqueue()` takes no pointers and returns a fresh descriptor or `-1`.
    let raw = unsafe { kqueue() };
    if raw < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `raw` is a fresh kqueue descriptor owned exclusively by `fd`.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    // SAFETY: setting `FD_CLOEXEC` on a valid open descriptor has no memory side effects.
    if unsafe { fcntl(fd.as_raw_fd(), F_SETFD, FD_CLOEXEC) } < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    Ok(fd)
  }

  fn register(set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<()> {
    let kev = kevent64_s {
      ident: fd as u64,
      filter: EVFILT_READ,
      flags: EV_ADD | EV_ENABLE | EV_ONESHOT | EV_RECEIPT,
      fflags: 0,
      data: 0,
      udata: key,
      ext: [0; 2],
    };
    // SAFETY: `kevent64_s` is a plain C struct valid when zeroed.
    let mut receipt: kevent64_s = unsafe { zeroed() };
    loop {
      // SAFETY: `kev` and `receipt` each point to one valid `kevent64_s`, and
      // `set_fd` is our open nested kqueue descriptor.
      let res = unsafe {
        kevent64(
          set_fd,
          &raw const kev,
          1,
          &raw mut receipt,
          1,
          KEVENT_FLAG_NONE,
          ptr::null(),
        )
      };
      if res < 0 {
        let err = io::Error::last_os_error();
        if err.raw_os_error() == Some(EINTR) {
          continue;
        }
        return Err(IoError::from(err));
      }
      if (receipt.flags & EV_ERROR) != 0 && receipt.data != 0 {
        return Err(IoError::from(io::Error::from_raw_os_error(
          receipt.data as i32,
        )));
      }
      return Ok(());
    }
  }

  fn unregister(set_fd: RawFd, fd: RawFd) {
    let kev = kevent64_s {
      ident: fd as u64,
      filter: EVFILT_READ,
      flags: EV_DELETE | EV_RECEIPT,
      fflags: 0,
      data: 0,
      udata: 0,
      ext: [0; 2],
    };
    // SAFETY: `kevent64_s` is plain C data valid when zeroed.
    let mut receipt: kevent64_s = unsafe { zeroed() };
    // SAFETY: `EV_DELETE | EV_RECEIPT` removes the filter if still present; a
    // fired one-shot entry reports `ENOENT` in `receipt` which we ignore.
    unsafe {
      kevent64(
        set_fd,
        &raw const kev,
        1,
        &raw mut receipt,
        1,
        KEVENT_FLAG_NONE,
        ptr::null(),
      );
    }
  }

  fn drain(set_fd: RawFd, out: &mut [(u64, bool)]) -> IoResult<usize> {
    let want = out.len().min(DRAIN_BATCH_CAP);
    if want == 0 {
      return Ok(0);
    }
    let mut buf = [ZERO_KEVENT; DRAIN_BATCH_CAP];
    let zero = timespec {
      tv_sec: 0,
      tv_nsec: 0,
    };
    loop {
      // SAFETY: `buf` is stack-allocated with at least `want` slots and
      // `KEVENT_FLAG_IMMEDIATE` with zero timeout guarantees no blocking.
      let res = unsafe {
        kevent64(
          set_fd,
          ptr::null(),
          0,
          buf.as_mut_ptr(),
          want as c_int,
          KEVENT_FLAG_IMMEDIATE,
          &raw const zero,
        )
      };
      if res >= 0 {
        let cnt = res as usize;
        for (dst, ev) in out[..cnt].iter_mut().zip(&buf[..cnt]) {
          *dst = (ev.udata, (ev.flags & KQ_HUP_FLAGS) != 0);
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

/// Batch watch set of parked macOS TCP connections.
pub struct MacIdleSet(UnixIdleSet<MacSock, MacPoller>);

/// Handle naming one macOS connection parked in [`MacIdleSet`].
pub struct MacIdleSock(UnixIdleSock);

impl IdlePollDriver for MacDriver {
  type IdleSet = MacIdleSet;
  type IdleSock = MacIdleSock;

  fn idle_set_new(&self) -> IoResult<Self::IdleSet> {
    let kq_fd = MacPoller::create()?;
    let sock = self.sock_adopt(UnboundSock::from_raw(kq_fd, Domain::V4, SockType::Stream))?;
    Ok(MacIdleSet(UnixIdleSet::new(sock)))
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
    .map(MacIdleSock)
  }

  fn idle_unpark(&self, set: &mut Self::IdleSet, idle: Self::IdleSock) -> IoResult<Self::Sock> {
    unpark_unix(&mut set.0, idle.0, |fd, domain| {
      self.sock_adopt(UnboundSock::from_raw(fd, domain, SockType::Stream))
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
    wait_unix(self, &mut set.0, out, MacSock::clear_read_ready).await
  }
}
