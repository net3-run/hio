//! Shared Unix batch watch core backed by a nested OS poller descriptor.
//!
//! Parked sockets leave the main loop's slab entirely and store only a compact
//! 8-byte header (`OwnedFd` + `u8` state flags) plus caller metadata `T` inside
//! a zero-tag [`PagedGenSlab`]. Fast request/response traffic can run directly
//! through `try_recv`/`try_send`/`rearm` without detaching or re-adopting.

use std::{
  io::{self, ErrorKind as StdErrorKind},
  mem::size_of,
  os::fd::{AsRawFd, OwnedFd, RawFd},
};

use hio_slab::{PagedGenSlab, SlabKey};
use hio_trait::{Domain, ErrorKind, IoError, IoResult, TcpDriver};
use libc::{EINTR, EWOULDBLOCK, c_int, recv, send};

use crate::{IdleEvent, IdleKey, IdleParkResult};

/// Maximum raw OS events drained into the stack scratch array per call.
pub(crate) const DRAIN_BATCH_CAP: usize = 64;

/// Parked socket address family is IPv6 (`Domain::V6`); clear implies `Domain::V4`.
const BIT_V6: u8 = 1 << 0;
/// One-shot readiness has fired and is not currently armed in the kernel poller.
const BIT_FIRED: u8 = 1 << 1;
/// macOS deferred `rearm` sits in `rearm_li` awaiting the next `drain_with`.
const BIT_REARM_QUEUED: u8 = 1 << 2;

/// One parked socket detached from the main loop plus inline caller metadata.
struct ParkedUnix<T> {
  /// Detached kernel descriptor.
  fd: OwnedFd,
  /// Compact bitflags (`BIT_V6`, `BIT_FIRED`, `BIT_REARM_QUEUED`).
  meta: u8,
  /// Caller-supplied per-connection state stored inline without secondary lookup.
  user: T,
}

const _: () = assert!(size_of::<ParkedUnix<()>>() == 8);

impl<T> ParkedUnix<T> {
  /// Extracts stored [`Domain`] without issuing a `getsockname` syscall.
  #[inline]
  fn domain(&self) -> Domain {
    if (self.meta & BIT_V6) != 0 {
      Domain::V6
    } else {
      Domain::V4
    }
  }
}

/// Platform operations over a nested OS poller descriptor (`epoll` or `kqueue`).
pub(crate) trait UnixPoller: Sized {
  /// Whether the kernel deletes the interest automatically upon delivery (`kqueue` `EV_ONESHOT`).
  const AUTO_DEL_ON_FIRE: bool;

  /// Send flag suppressing `SIGPIPE` where supported (`MSG_NOSIGNAL` on Linux).
  const SEND_FLAG: c_int;

  /// Creates a new close-on-exec poller descriptor alongside per-set poller state.
  fn create() -> IoResult<(OwnedFd, Self)>;

  /// Arms `fd` for one-shot readability keyed by `key`.
  fn register(&mut self, set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<()>;

  /// Re-arms `fd` for one-shot readability keyed by `key`.
  ///
  /// Returns `true` if queued lazily (e.g. piggybacked onto next `drain_with`).
  fn rearm(&mut self, set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<bool>;

  /// Cancels any unsubmitted queued `rearm` entry for `fd`.
  ///
  /// Returns `true` when an unsubmitted queued change was removed so the
  /// kernel registration does not need an explicit delete syscall.
  fn cancel_queued(&mut self, fd: RawFd) -> bool;

  /// Removes `fd` from the kernel poller when re-adopting it back to the main loop.
  fn unregister(&mut self, set_fd: RawFd, fd: RawFd);

  /// Drains up to `max_cnt` events non-blockingly, invoking `on_ev(raw_key, hup)`.
  fn drain_with(
    &mut self,
    set_fd: RawFd,
    max_cnt: usize,
    on_ev: impl FnMut(u64, bool),
  ) -> IoResult<usize>;

  /// Releases excess capacity inside per-set poller buffers.
  fn reclaim(&mut self);
}

/// Batch watch set pairing an adopted poller handle with a reclaimable slot table.
pub(crate) struct UnixIdleSet<S, P, T> {
  /// Parked sockets indexed by generation-checked slot keys.
  ///
  /// Declared before `poller` so every parked socket descriptor closes before
  /// the poller descriptor itself closes.
  slot_slab: PagedGenSlab<ParkedUnix<T>>,
  /// Nested poller fd adopted as a driver socket so `tcp_readable` awaits it.
  poller: S,
  /// Backend-specific poller state (ZST on Linux, queued batch changes on macOS).
  poller_state: P,
}

impl<S, P: UnixPoller, T> UnixIdleSet<S, P, T> {
  /// Creates a batch set around an already-adopted poller socket.
  #[inline]
  pub(crate) fn new(poller: S, poller_state: P) -> Self {
    Self {
      slot_slab: PagedGenSlab::new(),
      poller,
      poller_state,
    }
  }

  /// Number of live parked connections.
  #[inline]
  pub(crate) fn len(&self) -> usize {
    self.slot_slab.len()
  }

  /// Backing slab page count currently allocated.
  #[inline]
  pub(crate) fn page_cnt(&self) -> usize {
    self.slot_slab.page_cnt()
  }

  /// Borrows caller metadata for `key`.
  #[inline]
  pub(crate) fn get(&self, key: IdleKey) -> Option<&T> {
    self.slot_slab.get(key.0).map(|entry| &entry.user)
  }

  /// Mutably borrows caller metadata for `key`.
  #[inline]
  pub(crate) fn get_mut(&mut self, key: IdleKey) -> Option<&mut T> {
    self.slot_slab.get_mut(key.0).map(|entry| &mut entry.user)
  }
}

/// Parks `sock` with caller `user` data, rolling back with zero allocations on failure.
pub(crate) fn park_unix<S: AsRawFd, P: UnixPoller, T>(
  set: &mut UnixIdleSet<S, P, T>,
  sock: S,
  domain: Domain,
  user: T,
  detach: impl FnOnce(S) -> Result<(OwnedFd, Domain), (S, IoError)>,
) -> IdleParkResult<(S, T), IdleKey> {
  let set_fd = set.poller.as_raw_fd();
  let raw_fd = sock.as_raw_fd();
  if set_fd < 0 || raw_fd < 0 {
    return Err(((sock, user), IoError::closed()));
  }
  let UnixIdleSet {
    slot_slab,
    poller_state,
    ..
  } = set;
  let meta = match domain {
    Domain::V6 => BIT_V6,
    Domain::V4 => 0,
  };
  let mut sock_opt = Some(sock);
  let mut user_opt = Some(user);
  let mut detach_opt = Some(detach);
  match slot_slab.try_insert_with(|key| {
    let raw_key = key.to_u64();
    poller_state.register(set_fd, raw_fd, raw_key)?;
    let Some(sock) = sock_opt.take() else {
      unreachable!("sock_opt was initialized above");
    };
    let Some(detach_fn) = detach_opt.take() else {
      unreachable!("detach_opt was initialized above");
    };
    match detach_fn(sock) {
      Ok((fd, _)) => {
        let Some(val) = user_opt.take() else {
          unreachable!("user_opt was initialized above");
        };
        Ok(ParkedUnix {
          fd,
          meta,
          user: val,
        })
      }
      Err((back, err)) => {
        poller_state.unregister(set_fd, raw_fd);
        sock_opt = Some(back);
        Err(err)
      }
    }
  }) {
    Ok(key) => Ok(IdleKey(key)),
    Err(err) => {
      let Some(sock) = sock_opt.take() else {
        unreachable!("sock returned on detach error or never moved on register error");
      };
      let Some(val) = user_opt.take() else {
        unreachable!("user_opt never taken on error");
      };
      Err(((sock, val), err))
    }
  }
}

/// Maps `EAGAIN` / `EWOULDBLOCK` to [`ErrorKind::WouldBlock`].
#[inline]
fn map_nb_io_err(err: io::Error) -> IoError {
  if err.kind() == StdErrorKind::WouldBlock || err.raw_os_error() == Some(EWOULDBLOCK) {
    IoError::new(ErrorKind::WouldBlock)
  } else {
    IoError::from(err)
  }
}

/// Non-blocking `recv` directly on a parked descriptor.
pub(crate) fn try_recv_unix<S, P, T>(
  set: &mut UnixIdleSet<S, P, T>,
  key: IdleKey,
  buf: &mut [u8],
) -> IoResult<usize> {
  let Some(entry) = set.slot_slab.get(key.0) else {
    return Err(IoError::closed());
  };
  let fd = entry.fd.as_raw_fd();
  if fd < 0 {
    return Err(IoError::closed());
  }
  loop {
    // SAFETY: `fd` is a live non-blocking socket and `buf` offers `buf.len()` writable bytes.
    let res = unsafe { recv(fd, buf.as_mut_ptr().cast(), buf.len(), 0) };
    if res >= 0 {
      return Ok(res as usize);
    }
    let err = io::Error::last_os_error();
    if err.raw_os_error() == Some(EINTR) {
      continue;
    }
    return Err(map_nb_io_err(err));
  }
}

/// Non-blocking `send` directly on a parked descriptor.
pub(crate) fn try_send_unix<S, P: UnixPoller, T>(
  set: &mut UnixIdleSet<S, P, T>,
  key: IdleKey,
  buf: &[u8],
) -> IoResult<usize> {
  let Some(entry) = set.slot_slab.get(key.0) else {
    return Err(IoError::closed());
  };
  let fd = entry.fd.as_raw_fd();
  if fd < 0 {
    return Err(IoError::closed());
  }
  loop {
    // SAFETY: `fd` is a live non-blocking socket and `buf` offers `buf.len()` readable bytes.
    let res = unsafe { send(fd, buf.as_ptr().cast(), buf.len(), P::SEND_FLAG) };
    if res >= 0 {
      return Ok(res as usize);
    }
    let err = io::Error::last_os_error();
    if err.raw_os_error() == Some(EINTR) {
      continue;
    }
    return Err(map_nb_io_err(err));
  }
}

/// Re-arms one-shot readiness on `key` in place without unparking/re-adopting.
pub(crate) fn rearm_unix<S: AsRawFd, P: UnixPoller, T>(
  set: &mut UnixIdleSet<S, P, T>,
  key: IdleKey,
) -> IoResult<()> {
  let set_fd = set.poller.as_raw_fd();
  let Some(entry) = set.slot_slab.get_mut(key.0) else {
    return Err(IoError::closed());
  };
  if (entry.meta & BIT_REARM_QUEUED) != 0 {
    return Ok(());
  }
  let fd = entry.fd.as_raw_fd();
  entry.meta &= !BIT_FIRED;
  if set.poller_state.rearm(set_fd, fd, key.to_u64())? {
    entry.meta |= BIT_REARM_QUEUED;
  } else {
    entry.meta &= !BIT_REARM_QUEUED;
  }
  Ok(())
}

/// Removes `key` from `set`, deletes any remaining poller interest, and re-adopts it.
pub(crate) fn unpark_unix<S: AsRawFd, P: UnixPoller, T>(
  set: &mut UnixIdleSet<S, P, T>,
  key: IdleKey,
  adopt: impl FnOnce(OwnedFd, Domain) -> IoResult<S>,
) -> IoResult<(S, T)> {
  let Some(parked) = set.slot_slab.remove(key.0) else {
    return Err(IoError::closed());
  };
  let domain = parked.domain();
  let raw_fd = parked.fd.as_raw_fd();
  if (parked.meta & BIT_REARM_QUEUED) != 0 {
    if !set.poller_state.cancel_queued(raw_fd) {
      set.poller_state.unregister(set.poller.as_raw_fd(), raw_fd);
    }
  } else if !(P::AUTO_DEL_ON_FIRE && (parked.meta & BIT_FIRED) != 0) {
    set.poller_state.unregister(set.poller.as_raw_fd(), raw_fd);
  }
  let sock = adopt(parked.fd, domain)?;
  Ok((sock, parked.user))
}

/// Removes `key` from `set` and drops its unique descriptor directly (zero `DEL` syscall).
pub(crate) fn close_unix<S: AsRawFd, P: UnixPoller, T>(
  set: &mut UnixIdleSet<S, P, T>,
  key: IdleKey,
) -> Option<T> {
  let parked = set.slot_slab.remove(key.0)?;
  if (parked.meta & BIT_REARM_QUEUED) != 0 {
    let _ = set.poller_state.cancel_queued(parked.fd.as_raw_fd());
  }
  Some(parked.user)
}

/// Drains live ready events directly into `out`, returning the number written.
fn drain_live<S: AsRawFd, P: UnixPoller, T>(
  set: &mut UnixIdleSet<S, P, T>,
  out: &mut [IdleEvent],
) -> IoResult<usize> {
  let set_fd = set.poller.as_raw_fd();
  if set_fd < 0 {
    return Err(IoError::closed());
  }
  let UnixIdleSet {
    slot_slab,
    poller_state,
    ..
  } = set;
  let mut emitted = 0usize;
  while emitted < out.len() {
    let want = (out.len() - emitted).min(DRAIN_BATCH_CAP);
    let raw_cnt = poller_state.drain_with(set_fd, want, |raw_key, hup| {
      let key = SlabKey::from_u64(raw_key);
      if let Some(entry) = slot_slab.get_mut(key) {
        entry.meta = (entry.meta | BIT_FIRED) & !BIT_REARM_QUEUED;
        out[emitted] = IdleEvent {
          key: IdleKey(key),
          hup,
        };
        emitted += 1;
      }
    })?;
    if raw_cnt < want {
      break;
    }
  }
  Ok(emitted)
}

/// Reclaims completely empty slab pages and trims idle poller scratch buffers.
#[inline]
pub(crate) fn reclaim_unix<S, P: UnixPoller, T>(set: &mut UnixIdleSet<S, P, T>) -> usize {
  set.poller_state.reclaim();
  set.slot_slab.reclaim_idle()
}

/// Waits until at least one parked connection on `set` is ready.
pub(crate) async fn wait_unix<D, P, T>(
  driver: &D,
  set: &mut UnixIdleSet<D::Sock, P, T>,
  out: &mut [IdleEvent],
  clear_ready: impl Fn(&D::Sock) -> bool,
) -> IoResult<usize>
where
  D: TcpDriver,
  D::Sock: AsRawFd,
  P: UnixPoller,
{
  if out.is_empty() {
    return Ok(0);
  }
  loop {
    let cnt = drain_live(set, out)?;
    if cnt > 0 {
      return Ok(cnt);
    }
    // Only re-drain when a cached edge bit was actually dropped (e.g. epoll/kqueue
    // on host), skipping the redundant syscall when clear_read_ready is a no-op (io_uring).
    if clear_ready(&set.poller) {
      let cnt = drain_live(set, out)?;
      if cnt > 0 {
        return Ok(cnt);
      }
    }
    driver.tcp_readable(&set.poller).await?;
  }
}
