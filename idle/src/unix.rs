//! Shared Unix batch watch core backed by a nested OS poller descriptor.
//!
//! Both Linux (`epoll`) and macOS (`kqueue`) wrap a nested poller fd as a
//! driver socket so the main event loop watches only that single descriptor
//! with [`TcpDriver::tcp_readable`]. Parked sockets detach from the main loop,
//! live in a reclaimable [`PagedGenSlab`], and re-adopt only when awakened.

use std::{
  marker::PhantomData,
  os::fd::{AsRawFd, OwnedFd, RawFd},
};

use hio_slab::{PagedGenSlab, SlabKey};
use hio_trait::{Domain, IoError, IoResult, TcpDriver};

use crate::{IdleEvent, IdleParkResult};

/// Maximum raw OS events drained into the stack scratch array per call.
pub(crate) const DRAIN_BATCH_CAP: usize = 64;

/// One parked socket detached from the main loop.
struct ParkedUnix {
  /// Detached kernel descriptor, `None` only during the pre-detach registration step.
  fd: Option<OwnedFd>,
  /// Socket address family preserved across detach/re-adopt without a syscall.
  domain: Domain,
  /// Caller token reported when the descriptor fires.
  token: u64,
}

/// Platform operations over a nested OS poller descriptor (`epoll` or `kqueue`).
pub(crate) trait UnixPoller {
  /// Creates a new close-on-exec poller descriptor.
  fn create() -> IoResult<OwnedFd>;

  /// Arms `fd` for one-shot readability keyed by `key`.
  fn register(set_fd: RawFd, fd: RawFd, key: u64) -> IoResult<()>;

  /// Removes `fd` from the poller (best-effort if a one-shot already removed it).
  fn unregister(set_fd: RawFd, fd: RawFd);

  /// Drains pending events non-blockingly into `out`, returning `(key, hup)` count.
  fn drain(set_fd: RawFd, out: &mut [(u64, bool)]) -> IoResult<usize>;
}

/// Opaque handle to one connection parked in [`UnixIdleSet`].
pub(crate) struct UnixIdleSock {
  /// Generation-checked slot key matching the `udata`/`u64` tag given to the OS poller.
  key: SlabKey,
}

/// Batch watch set pairing an adopted poller handle with a reclaimable slot table.
pub(crate) struct UnixIdleSet<S, P> {
  /// Parked sockets indexed by generation-checked slot keys.
  ///
  /// Declared before `poller` so every parked socket descriptor closes before
  /// the poller descriptor itself closes.
  slot_slab: PagedGenSlab<ParkedUnix>,
  /// Nested poller fd adopted as a driver socket so `tcp_readable` awaits it.
  poller: S,
  /// Phantom marker binding the backend poller operations.
  _ops: PhantomData<P>,
}

impl<S, P> UnixIdleSet<S, P> {
  /// Creates a batch set around an already-adopted poller socket.
  #[inline]
  pub(crate) fn new(poller: S) -> Self {
    Self {
      slot_slab: PagedGenSlab::new(),
      poller,
      _ops: PhantomData,
    }
  }
}

/// Parks `sock` onto `set` by registering on the nested poller before detaching.
pub(crate) fn park_unix<S: AsRawFd, P: UnixPoller>(
  set: &mut UnixIdleSet<S, P>,
  sock: S,
  domain: Domain,
  token: u64,
  detach: impl FnOnce(S) -> Result<(OwnedFd, Domain), (S, IoError)>,
) -> IdleParkResult<S, UnixIdleSock> {
  let set_fd = set.poller.as_raw_fd();
  let raw_fd = sock.as_raw_fd();
  if set_fd < 0 || raw_fd < 0 {
    return Err((sock, IoError::closed()));
  }

  let key = set.slot_slab.insert(ParkedUnix {
    fd: None,
    domain,
    token,
  });
  if let Err(err) = P::register(set_fd, raw_fd, key.to_u64()) {
    let _ = set.slot_slab.remove(key);
    return Err((sock, err));
  }
  match detach(sock) {
    Ok((owned_fd, _)) => {
      if let Some(entry) = set.slot_slab.get_mut(key) {
        entry.fd = Some(owned_fd);
      }
      Ok(UnixIdleSock { key })
    }
    Err((back, err)) => {
      P::unregister(set_fd, raw_fd);
      let _ = set.slot_slab.remove(key);
      Err((back, err))
    }
  }
}

/// Removes `idle` from `set`, deletes its poller interest, and re-adopts it.
pub(crate) fn unpark_unix<S: AsRawFd, P: UnixPoller>(
  set: &mut UnixIdleSet<S, P>,
  idle: UnixIdleSock,
  adopt: impl FnOnce(OwnedFd, Domain) -> IoResult<S>,
) -> IoResult<S> {
  let Some(parked) = set.slot_slab.remove(idle.key) else {
    return Err(IoError::closed());
  };
  let Some(fd) = parked.fd else {
    return Err(IoError::closed());
  };
  P::unregister(set.poller.as_raw_fd(), fd.as_raw_fd());
  adopt(fd, parked.domain)
}

/// Removes `idle` from `set`, deletes its poller interest, and closes its descriptor.
pub(crate) fn close_unix<S: AsRawFd, P: UnixPoller>(
  set: &mut UnixIdleSet<S, P>,
  idle: UnixIdleSock,
) {
  let Some(parked) = set.slot_slab.remove(idle.key) else {
    return;
  };
  if let Some(fd) = parked.fd {
    P::unregister(set.poller.as_raw_fd(), fd.as_raw_fd());
  }
}

/// Drains live ready events into `out`, returning the number written.
fn drain_live<S: AsRawFd, P: UnixPoller>(
  set: &UnixIdleSet<S, P>,
  out: &mut [IdleEvent],
) -> IoResult<usize> {
  let set_fd = set.poller.as_raw_fd();
  if set_fd < 0 {
    return Err(IoError::closed());
  }
  let mut scratch = [(0u64, false); DRAIN_BATCH_CAP];
  let mut emitted = 0usize;
  while emitted < out.len() {
    let want = (out.len() - emitted).min(DRAIN_BATCH_CAP);
    let raw_cnt = P::drain(set_fd, &mut scratch[..want])?;
    if raw_cnt == 0 {
      break;
    }
    for &(raw_key, hup) in &scratch[..raw_cnt] {
      let key = SlabKey::from_u64(raw_key);
      let Some(entry) = set.slot_slab.get(key) else {
        continue;
      };
      out[emitted] = IdleEvent {
        token: entry.token,
        hup,
      };
      emitted += 1;
    }
    if raw_cnt < want {
      break;
    }
  }
  Ok(emitted)
}

/// Waits until at least one parked connection on `set` is ready.
pub(crate) async fn wait_unix<D, P>(
  driver: &D,
  set: &mut UnixIdleSet<D::Sock, P>,
  out: &mut [IdleEvent],
  clear_ready: impl Fn(&D::Sock),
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
    // Clear cached edge readiness before parking so a stale bit never wakes
    // the next turn without a fresh kernel report, then re-drain once to avoid
    // missing an event that arrived between drain and clear.
    clear_ready(&set.poller);
    let cnt = drain_live(set, out)?;
    if cnt > 0 {
      return Ok(cnt);
    }
    driver.tcp_readable(&set.poller).await?;
  }
}
