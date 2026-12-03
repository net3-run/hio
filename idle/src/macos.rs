//! macOS nested `kqueue` idle batch watch over `MacDriver`.
//!
//! Uses `EV_ONESHOT` so fired knotes self-delete inside the kernel without a
//! follow-up `EV_DELETE`, and piggybacks `rearm` changes onto the next `kevent64`
//! drain syscall.

use std::{
  io,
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
  IdleEvent, IdleKey, IdleParkResult, IdlePollDriver,
  unix::{
    DRAIN_BATCH_CAP, UnixIdleSet, UnixPoller, close_unix, park_unix, rearm_unix, reclaim_unix,
    try_recv_unix, try_send_unix, unpark_unix, wait_unix,
  },
};

/// Filter flags indicating EOF or asynchronous error on a kqueue event.
const KQ_HUP_FLAGS: u16 = EV_EOF | EV_ERROR;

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

/// Builds a one-shot readable `kevent64_s` entry.
#[inline]
const fn one_shot_kev(fd: RawFd, key: u64, extra_flags: u16) -> kevent64_s {
  kevent64_s {
    ident: fd as u64,
    filter: EVFILT_READ,
    flags: EV_ADD | EV_ENABLE | EV_ONESHOT | extra_flags,
    fflags: 0,
    data: 0,
    udata: key,
    ext: [0; 2],
  }
}

/// macOS nested-`kqueue` backend with batched piggybacked `rearm` queue.
pub struct MacPoller {
  /// Pending re-arm registrations flushed on the next `drain_with` or at `DRAIN_BATCH_CAP`.
  rearm_li: Vec<kevent64_s>,
}

impl MacPoller {
  /// Flushes `self.rearm_li` non-blockingly without pulling pending events off the kqueue.
  fn flush_rearm(&mut self, set_fd: RawFd) -> IoResult<()> {
    if self.rearm_li.is_empty() {
      return Ok(());
    }
    let zero = timespec {
      tv_sec: 0,
      tv_nsec: 0,
    };
    let change_cnt = self.rearm_li.len();
    loop {
      // SAFETY: `self.rearm_li` holds `change_cnt` valid changes and `KEVENT_FLAG_IMMEDIATE`
      // with zero events submits changes synchronously without blocking or consuming ready events.
      let res = unsafe {
        kevent64(
          set_fd,
          self.rearm_li.as_ptr(),
          change_cnt as c_int,
          ptr::null_mut(),
          0,
          KEVENT_FLAG_IMMEDIATE,
          &raw const zero,
        )
      };
      if res < 0 && io::Error::last_os_error().raw_os_error() == Some(EINTR) {
        continue;
      }
      self.rearm_li.clear();
      if res < 0 {
        return Err(IoError::from(io::Error::last_os_error()));
      }
      return Ok(());
    }
  }
}

impl UnixPoller for MacPoller {
  const AUTO_DEL_ON_FIRE: bool = true;
  const SEND_FLAG: c_int = 0;

  fn create() -> IoResult<(OwnedFd, Self)> {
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
    Ok((
      fd,
      Self {
        rearm_li: Vec::new(),
      },
    ))
  }

  fn register(&mut self, set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<()> {
    let kev = one_shot_kev(fd, key, EV_RECEIPT);
    let mut receipt = ZERO_KEVENT;
    loop {
      // SAFETY: `kev` and `receipt` each point to one initialized `kevent64_s`, and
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

  #[inline]
  fn rearm(&mut self, set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<bool> {
    if self.rearm_li.len() >= DRAIN_BATCH_CAP {
      self.flush_rearm(set_fd)?;
    }
    self.rearm_li.push(one_shot_kev(fd, key, 0));
    Ok(true)
  }

  #[inline]
  fn cancel_queued(&mut self, fd: RawFd) -> bool {
    let before = self.rearm_li.len();
    let ident = fd as u64;
    self.rearm_li.retain(|kev| kev.ident != ident);
    self.rearm_li.len() != before
  }

  fn unregister(&mut self, set_fd: RawFd, fd: RawFd) {
    self.cancel_queued(fd);
    let kev = kevent64_s {
      ident: fd as u64,
      filter: EVFILT_READ,
      flags: EV_DELETE | EV_RECEIPT,
      fflags: 0,
      data: 0,
      udata: 0,
      ext: [0; 2],
    };
    let mut receipt = ZERO_KEVENT;
    loop {
      // SAFETY: `EV_DELETE | EV_RECEIPT` removes the filter if still present; a
      // fired one-shot entry reports `ENOENT` in `receipt` which we ignore.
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
      if res < 0 && io::Error::last_os_error().raw_os_error() == Some(EINTR) {
        continue;
      }
      break;
    }
  }

  fn drain_with(
    &mut self,
    set_fd: RawFd,
    max_cnt: usize,
    mut on_ev: impl FnMut(u64, bool),
  ) -> IoResult<usize> {
    let want = max_cnt.min(DRAIN_BATCH_CAP);
    if want == 0 && self.rearm_li.is_empty() {
      return Ok(0);
    }
    let mut buf = [ZERO_KEVENT; DRAIN_BATCH_CAP];
    let zero = timespec {
      tv_sec: 0,
      tv_nsec: 0,
    };
    let change_cnt = self.rearm_li.len();
    loop {
      // SAFETY: `self.rearm_li` (if non-empty) supplies `change_cnt` initialized changes,
      // `buf` holds at least `want` slots, and `KEVENT_FLAG_IMMEDIATE` guarantees no block.
      let res = unsafe {
        kevent64(
          set_fd,
          if change_cnt == 0 {
            ptr::null()
          } else {
            self.rearm_li.as_ptr()
          },
          change_cnt as c_int,
          buf.as_mut_ptr(),
          want as c_int,
          KEVENT_FLAG_IMMEDIATE,
          &raw const zero,
        )
      };
      if res >= 0 {
        self.rearm_li.clear();
        let cnt = res as usize;
        for ev in &buf[..cnt] {
          // Receipt ack with `EV_ERROR` + `data == 0` carries no socket readiness.
          if (ev.flags & EV_ERROR) != 0 && ev.data == 0 {
            continue;
          }
          on_ev(ev.udata, (ev.flags & KQ_HUP_FLAGS) != 0);
        }
        return Ok(cnt);
      }
      let err = io::Error::last_os_error();
      if err.raw_os_error() == Some(EINTR) {
        continue;
      }
      self.rearm_li.clear();
      return Err(IoError::from(err));
    }
  }

  #[inline]
  fn reclaim(&mut self) {
    if self.rearm_li.is_empty() && self.rearm_li.capacity() > DRAIN_BATCH_CAP {
      self.rearm_li.shrink_to_fit();
    }
  }
}

/// Batch watch set of parked macOS TCP connections and inline caller state `T`.
pub struct MacIdleSet<T = ()>(UnixIdleSet<MacSock, MacPoller, T>);

impl IdlePollDriver for MacDriver {
  type IdleSet<T> = MacIdleSet<T>;

  fn idle_set_new<T>(&self) -> IoResult<Self::IdleSet<T>> {
    let (kq_fd, ops) = MacPoller::create()?;
    let sock = self.sock_adopt(UnboundSock::from_raw(kq_fd, Domain::V4, SockType::Stream))?;
    Ok(MacIdleSet(UnixIdleSet::new(sock, ops)))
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
    unpark_unix(&mut set.0, key, |fd, domain| {
      self.sock_adopt(UnboundSock::from_raw(fd, domain, SockType::Stream))
    })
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
    wait_unix(self, &mut set.0, out, MacSock::clear_read_ready).await
  }
}
