#![cfg(all(target_os = "macos", feature = "net"))]

//! macOS socket handles on top of the shared readiness engine.
//!
//! Darwin's `kqueue` reports readiness on an edge, so a socket registers both
//! filters exactly once when it is adopted and keeps them for its whole life:
//! readiness arrives only when the kernel state changes, and a wait never
//! issues a change call. The shared engine owns the cached readiness, the slot
//! table and every stream, datagram and Unix-domain operation; this module
//! supplies the `kevent64` staging calls and the public handle types.

use std::{
  cell::RefCell,
  mem::size_of,
  os::fd::{OwnedFd, RawFd},
  rc::{Rc, Weak},
};

use hio_buf::{ManagedBuf, ManagedBufPool};
#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_reactor::{RD_ASSUMED, RD_READY};
use hio_reactor::{
  RD_EOF, RD_ERR, READ_KERNEL_MASK, READ_MASK, ReactorHost, ReadyEvent, Sock as ReactorSock,
  SockReady, UnboundSock as ReactorUnbound, WR_READY,
};
use hio_slab::ReadyKey;
use hio_trait::{IoResult, ReclaimHook};
use libc::{EV_ADD, EV_CLEAR, EVFILT_READ, EVFILT_WRITE, c_int, kevent64_s};

use crate::kqueue::{DriverInner, MacDriver, PendingReg, defer_release, defer_write_interest};

/// Largest size a socket handle may occupy, asserted to stay at or under
/// 24 bytes so a stream keeps its slab footprint small.
const SOCK_BYTE_MAX: usize = 24;

/// Cached read bits consumed by a completed short stream read.
///
/// Clearing `RD_ASSUMED` alongside `RD_READY` prevents the next read from
/// issuing a speculative `recv` after a short read already drained the buffer.
#[cfg(any(feature = "tcp", feature = "uds"))]
const READ_SPEC: u8 = RD_READY | RD_ASSUMED;

/// Configured socket that no loop owns yet.
///
/// The handle carries linear ownership and is `Send`, so it moves by value to
/// the core that adopts it. Dropping it only closes the descriptor.
pub struct UnboundSock(pub(crate) ReactorUnbound);

/// Socket handle adopted by one loop.
///
/// The value is `!Send` because it holds the single-core readiness state of its
/// socket and a weak reference to the loop that owns its slot; it lives and
/// dies on that loop's thread. The descriptor and the two registered filters
/// share one [`ReadyKey`], so the kernel event of either filter resolves to the
/// same [`SockReady`].
pub struct MacSock(pub(crate) ReactorSock<MacDriver>);

const _: () = assert!(size_of::<MacSock>() <= SOCK_BYTE_MAX);

/// Handle to one managed buffer pool owned by a loop.
pub type MacBufPool = ManagedBufPool;

/// Buffer borrowed from a [`MacBufPool`] and returned on drop.
pub type MacManagedBuf = ManagedBuf;

hio_reactor::net_driver_impl!(MacDriver, MacSock, UnboundSock, MacBufPool, MacManagedBuf);

/// `kqueue` has no kernel TLS record layer, so the handle answers the default
/// unsupported view without naming a platform crate.
#[cfg(feature = "tcp")]
impl hio_trait::AsKtlsFd for MacSock {}

/// Builds the readiness report of one `kevent64` event.
pub(crate) fn ready_event(filter: i16, eof: bool, err: bool, hint: Option<u32>) -> ReadyEvent {
  ReadyEvent {
    readable: filter == EVFILT_READ,
    writable: filter == EVFILT_WRITE,
    eof,
    err,
    hint,
  }
}

impl ReactorHost for MacDriver {
  type Inner = DriverInner;

  fn inner_rc(&self) -> &Rc<RefCell<DriverInner>> {
    self.inner()
  }

  fn register_sock(
    inner: &mut DriverInner,
    fd: RawFd,
    ready: &Rc<SockReady>,
  ) -> IoResult<ReadyKey> {
    // One adoption stages both filters for the whole life of the handle:
    // `EV_CLEAR` turns each filter edge triggered, so steady-state traffic
    // needs no further change call. The changes ride the next wait instead of
    // a dedicated `kevent64` call, which folds a fresh connection into the turn
    // that already has to wait. `EV_RECEIPT` is omitted on purpose: a receipt
    // would force that turn to flush the list separately.
    let key = inner.reactor.ready.register(Rc::downgrade(ready));
    // Recorded so the watch layer can reject a raw-descriptor knote that would
    // silently replace one of the staged socket filters below.
    inner.sock_key_by_fd.insert(fd, key);
    let udata = key.encode();
    let flag = EV_ADD | EV_CLEAR;
    // The pair is recorded beside the changes, so the turn that submits them
    // marks the socket through the pointer it already holds instead of
    // decoding every change and looking its slot up again. The index is relative
    // to the staged front, which the consumed prefix of an earlier submission
    // leaves untouched.
    // Arm `EVFILT_READ` upfront and register `EVFILT_WRITE` lazily on the first
    // blocked write so write-light sockets avoid an extra filter setup/teardown.
    let end_idx = inner.change_li.len() - inner.change_head;
    inner.pending_reg_li.push(PendingReg {
      key,
      ready: Rc::clone(ready),
      end_idx,
    });
    inner.stage_change(kevent64_s {
      ident: fd as u64,
      filter: EVFILT_READ,
      flags: flag,
      fflags: 0,
      data: 0,
      udata,
      ext: [0, 0],
    });
    Ok(key)
  }

  fn unregister_sock(inner: &mut DriverInner, key: ReadyKey, fd: Option<RawFd>, registered: bool) {
    if !registered || inner.change_li.len() > inner.change_head {
      inner.purge_pending(key);
    }
    // Only a key match drops the entry: the descriptor number may already
    // belong to a later adoption.
    if let Some(fd) = fd
      && inner
        .sock_key_by_fd
        .get(&fd)
        .is_some_and(|&held| held == key)
    {
      inner.sock_key_by_fd.remove(&fd);
    }
    inner.reactor.ready.unregister(key);
  }

  fn detach_sock(inner: &mut DriverInner, key: ReadyKey, fd: RawFd, registered: bool) {
    Self::unregister_sock(inner, key, Some(fd), registered);
    inner.delete_fd_filters(fd);
  }

  fn defer_unregister(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, fd: OwnedFd) {
    defer_release(owner, key, fd);
  }

  fn set_write_interest(
    inner: &mut DriverInner,
    key: ReadyKey,
    fd: RawFd,
    on: bool,
  ) -> IoResult<()> {
    if on {
      inner.stage_change(kevent64_s {
        ident: fd as u64,
        filter: EVFILT_WRITE,
        flags: EV_ADD | EV_CLEAR,
        fflags: 0,
        data: 0,
        udata: key.encode(),
        ext: [0, 0],
      });
    }
    Ok(())
  }

  fn defer_write_interest(owner: &Weak<RefCell<DriverInner>>, key: ReadyKey, on: bool) {
    defer_write_interest(owner, key, on);
  }

  fn add_reclaim(inner: &mut DriverInner, hook: Weak<dyn ReclaimHook>) {
    inner.reactor.add_reclaim(hook);
  }

  const WRITE_MASK: u8 = WR_READY | RD_EOF | RD_ERR;
  const CLEAR_READ: u8 = READ_MASK;
  const CLEAR_READ_KERNEL: u8 = READ_KERNEL_MASK;
  const CLEAR_WRITE: u8 = WR_READY | RD_EOF | RD_ERR;
  const SEND_FLAG: c_int = 0;
  const RECV_FLAG: c_int = 0;

  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  fn note_stream_read(ready: &SockReady, read: usize, cap: usize) {
    if read == 0 {
      return;
    }
    let hint = ready.take_rd_hint() as usize;
    if read < cap {
      ready.clear(READ_SPEC);
      return;
    }
    // `EVFILT_READ` carries the kernel's buffered byte count in `ev.data`.
    // When a full-buffer read consumes all announced bytes, clearing `READ_SPEC`
    // avoids a doomed follow-up `recv() -> EAGAIN` round trip; if bytes remain,
    // carry the residual estimate forward.
    if hint > read {
      ready.set_rd_hint((hint - read).min(u32::MAX as usize) as u32);
    } else if hint != 0 {
      ready.clear(READ_SPEC);
    }
  }
}

#[cfg(test)]
#[path = "../tests/unit/net.rs"]
pub(crate) mod test;
