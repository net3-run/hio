#![cfg(all(target_os = "linux", feature = "net"))]

//! Linux socket handles, sparse fixed-descriptor table and managed buffers.
//!
//! Every socket adopted by a loop can own an index in one sparse
//! `IORING_REGISTER_FILES2` table, which removes the per-operation descriptor
//! reference counting from the kernel hot path. A table that the kernel cannot
//! register, or that is already full, degrades to plain descriptors without
//! rejecting the connection.
//!
//! The managed pool wraps [`BufPool`] and registers itself as an idle-memory
//! hook of the owning loop, so a quiet loop shrinks mapped arenas without a
//! timer of its own.

use std::{
  cell::{Cell, RefCell},
  future::Future,
  io,
  mem::{MaybeUninit, forget, replace, size_of, take},
  net::{TcpStream, UdpSocket},
  ops::Deref,
  os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd, RawFd},
  ptr,
  rc::{Rc, Weak},
  slice::{from_raw_parts, from_raw_parts_mut},
};

use hio_buf::{BufPool, PooledBuf};
#[cfg(all(feature = "tcp", feature = "ktls"))]
use hio_linux_sys::ktls::install_ktls_key;
#[cfg(feature = "udp")]
use hio_posix::net::enable_dgram_ecn;
use hio_posix::net::{apply_sock_cfg, apply_sock_cfg_best_effort, opt_int, sock_domain};
#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_slab::{Slab, SlotKey};
#[cfg(all(feature = "tcp", not(feature = "ktls")))]
use hio_trait::AsKtlsFd;
#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_trait::BufResult;
#[cfg(any(feature = "tcp", feature = "uds"))]
use hio_trait::Shutdown;
#[cfg(all(feature = "tcp", feature = "ktls"))]
use hio_trait::{AsKtlsFd, KtlsKey};
use hio_trait::{
  Domain, IoBuf, IoBufMut, IoError, IoResult, NetDriver, NetStdDriver, ReclaimHook, SetLen,
  SockCfg, SockType,
  text::{TXT_POOL_CFG, TXT_POOL_EMPTY},
};
use libc::{AF_INET, AF_INET6, SOCK_CLOEXEC, SOCK_DGRAM, SOCK_NONBLOCK, SOCK_STREAM, socket};
#[cfg(any(feature = "tcp", feature = "uds"))]
use libc::{MSG_NOSIGNAL, c_int};

#[cfg(feature = "tcp")]
use crate::bufring::PbufRing;
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::cancel::BufRawGuard;
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::cancel::{CTX_BYTE_CNT, UringOp};
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::cancel::{MAX_RW_LEN, res_len, res_ok};
#[cfg(any(feature = "tcp", feature = "udp", feature = "uds", feature = "net"))]
use crate::uring::TXT_FOREIGN_SOCK;
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::uring::abi::Sqe;
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::uring::abi::op_code::{OP_RECV, OP_SEND, OP_SHUTDOWN};
#[cfg(any(feature = "tcp", feature = "uds"))]
use crate::uring::inner::{FdEntry, release_fd_slot};
use crate::{
  cancel::{CloseOp, OpFuture},
  fixedfd::NO_FIXED_IDX,
  uring::{DriverInner, UringDriver, abi::op_code},
};

/// Shared descriptor and fixed-table index an asynchronous socket operation addresses.
type SockTarget = (SharedFd, Option<u32>);

/// Slot value of a handle that owns no descriptor.
pub(crate) const NO_FD_SLOT: u32 = u32::MAX;

/// Largest block the shared [`BufPool`] serves; longer requests use the heap.
const POOL_BUF_MAX: usize = 65_536;

/// Error of a handle whose descriptor was already detached.
#[inline]
fn closed_input() -> IoError {
  IoError::closed()
}

/// Message returned when kernel TLS is requested on a datagram socket.
#[cfg(all(feature = "tcp", feature = "ktls"))]
const TXT_KTLS_STREAM: &str = "kernel TLS is only supported on stream sockets";

/// Configured socket that no loop owns yet.
///
/// The handle carries linear ownership and is `Send`, so it moves by value to
/// the core that adopts it. Dropping it only closes the descriptor.
pub struct UringUnboundSock {
  /// Descriptor opened and configured by [`NetDriver::sock_open`].
  fd: OwnedFd,
  /// Address family the descriptor was opened with.
  domain: Domain,
  /// Transport kind the descriptor was opened with.
  ty: SockType,
}

impl UringUnboundSock {
  /// Wraps a descriptor an accept opened, before any loop owns it.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn from_fd(fd: OwnedFd, domain: Domain, ty: SockType) -> Self {
    Self { fd, domain, ty }
  }

  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    self.domain
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    self.ty
  }
}

impl AsRawFd for UringUnboundSock {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.fd.as_raw_fd()
  }
}

impl AsFd for UringUnboundSock {
  #[inline]
  fn as_fd(&self) -> BorrowedFd<'_> {
    self.fd.as_fd()
  }
}

/// Counted reference to a socket descriptor owned by the driver's slot table.
///
/// The handle carries no allocation of its own: it names the slot plus a
/// reference count the driver tracks, so an in-flight operation keeps the
/// descriptor open without an `Rc<OwnedFd>` box per socket. The weak loop
/// reference lets a handle that outlives the driver observe that case without
/// touching released state.
pub(crate) struct SharedFd {
  /// Loop that owns the slot table.
  driver: Weak<RefCell<DriverInner>>,
  /// Slot of the descriptor entry.
  slot: u32,
  /// Number the entry owns, cached so a submission never resolves it.
  raw: RawFd,
}

impl SharedFd {
  /// Raw descriptor the entry owns.
  #[inline]
  pub(crate) fn as_raw_fd(&self) -> RawFd {
    self.raw
  }

  /// Slot of the descriptor entry.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn slot(&self) -> u32 {
    self.slot
  }

  /// Whether this reference names `slot`.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn eq_slot(&self, slot: u32) -> bool {
    self.slot == slot
  }

  /// Adds one reference while the caller already holds the driver borrow.
  ///
  /// Use this instead of [`Clone`] from a method that runs under
  /// `DriverInner`'s `RefCell` borrow.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn clone_in(&self, inner: &mut DriverInner) -> Self {
    inner.retain_fd(self.slot);
    Self {
      driver: self.driver.clone(),
      slot: self.slot,
      raw: self.raw,
    }
  }

  /// Consumes this reference and returns the descriptor when it was the only
  /// one, or drops the reference and reports `None` while a clone remains.
  pub(crate) fn into_inner(self) -> Option<OwnedFd> {
    let fd = match self.driver.upgrade() {
      Some(rc) => {
        let mut inner = rc.borrow_mut();
        inner.release_fd(self.slot)
      }
      // The loop already released the table, so the descriptor is closed.
      None => None,
    };
    forget(self);
    fd
  }

  /// Drops this reference directly into a borrowed slot table.
  ///
  /// Methods that already hold `DriverInner` use this instead of letting the
  /// value drop, which would try to borrow the driver again.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  pub(crate) fn release_in(self, fd_slab: &mut Slab<FdEntry>) -> Option<OwnedFd> {
    let fd = release_fd_slot(fd_slab, self.slot);
    forget(self);
    fd
  }

  /// Builds a handle over a descriptor the test process leaves open.
  ///
  /// State-machine tests run without a loop, so the number has no slot to
  /// release; the process owns it until it exits.
  #[cfg(all(test, not(miri), any(feature = "tcp", feature = "uds")))]
  pub(crate) fn from_test_fd(fd: OwnedFd) -> Self {
    use std::os::fd::IntoRawFd;
    Self {
      driver: Weak::new(),
      slot: NO_FD_SLOT,
      raw: fd.into_raw_fd(),
    }
  }
}

impl Clone for SharedFd {
  fn clone(&self) -> Self {
    // Cloning happens before a driver borrow is taken, so the table is usually
    // reachable; a loop that is already gone released the entry and the clone
    // only keeps the number for diagnostics.
    if let Some(rc) = self.driver.upgrade() {
      let pending = match rc.try_borrow_mut() {
        Ok(mut inner) => {
          inner.retain_fd(self.slot);
          false
        }
        // A clone inside the completion pass cannot take the cell; the
        // reference rises on the next drain instead of panicking or losing
        // the retain.
        Err(_) => true,
      };
      if pending {
        PENDING_FD_RETAIN.with(|li| {
          li.borrow_mut().push(PendingFdRetain {
            driver: rc,
            slot: self.slot,
          });
        });
      }
    }
    Self {
      driver: self.driver.clone(),
      slot: self.slot,
      raw: self.raw,
    }
  }
}

thread_local! {
  /// References whose release landed while the driver was mutably borrowed.
  ///
  /// An orphan reclaim runs inside the completion pass, which already holds the
  /// driver borrow. The reference is queued here and released once that borrow
  /// ends, so no descriptor destructor re-enters the cell.
  static PENDING_FD_RELEASE: RefCell<Vec<PendingFdRelease>> =
    const { RefCell::new(Vec::new()) };
  /// Reference retains whose driver was mutably borrowed.
  ///
  /// A `SharedFd` clone that ran inside the completion pass queues its
  /// reference rise here; applying it before any queued release keeps the
  /// descriptor alive for the clone.
  static PENDING_FD_RETAIN: RefCell<Vec<PendingFdRetain>> =
    const { RefCell::new(Vec::new()) };
}

/// One queued reference rise waiting for the driver borrow to end.
struct PendingFdRetain {
  /// Loop that owns the slot.
  driver: Rc<RefCell<DriverInner>>,
  /// Slot whose reference count must rise.
  slot: u32,
}

/// Applies every queued reference rise whose driver is no longer borrowed.
///
/// The release drain runs this first, so a descriptor whose clone and its
/// owner left during the same borrow is never closed under the clone.
fn drain_pending_fd_retain() {
  PENDING_FD_RETAIN.with(|li| {
    let mut li = li.borrow_mut();
    let mut idx = 0;
    while idx < li.len() {
      // The handle is cloned so the retain below never holds a borrow of the
      // queue while the driver cell is taken.
      let driver = Rc::clone(&li[idx].driver);
      let Ok(mut inner) = driver.try_borrow_mut() else {
        // A driver that is still borrowed keeps its retain for a later drain.
        idx += 1;
        continue;
      };
      let slot = li[idx].slot;
      inner.retain_fd(slot);
      // The borrow ends before the queue is mutated again.
      drop(inner);
      li.swap_remove(idx);
    }
  });
}

/// One queued descriptor reference or handle teardown waiting for the driver borrow to end.
struct PendingFdRelease {
  /// Loop that owns the slot.
  driver: Rc<RefCell<DriverInner>>,
  /// Slot whose descriptor reference or multishot state must be released.
  slot: u32,
  /// Fixed-descriptor slot to return, or [`NO_FIXED_IDX`] when none.
  fixed_idx: u32,
  /// Whether multishot entries bound to `slot` must be cancelled and drained.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  drop_multi: bool,
  /// Whether one reference to `slot` in `fd_slab` must be released.
  release_fd: bool,
}

/// Releases every queued reference whose driver is no longer borrowed.
///
/// The owner calls this after it drops its driver borrow, so a completion that
/// reclaimed an orphan descriptor inside the borrow is settled here.
pub(crate) fn drain_pending_fd_release() {
  // A retain queued by a clone under the borrow is applied first, so the
  // releases below never drop a descriptor its clone still names.
  drain_pending_fd_retain();
  loop {
    let batch = PENDING_FD_RELEASE.with(|li| take(&mut *li.borrow_mut()));
    if batch.is_empty() {
      return;
    }
    let mut retry_li = Vec::new();
    let mut made_progress = false;
    for item in batch {
      let Ok(mut inner) = item.driver.try_borrow_mut() else {
        // A driver that is still borrowed keeps its entry for a later drain.
        retry_li.push(item);
        continue;
      };
      made_progress = true;
      if item.fixed_idx != NO_FIXED_IDX {
        inner.release_or_defer_fixed_slot(item.fixed_idx);
      }
      #[cfg(any(feature = "tcp", feature = "uds"))]
      let waker_li = if item.drop_multi && item.slot != NO_FD_SLOT {
        #[cfg(feature = "tcp")]
        {
          let mut li = inner.drop_multi_accept(item.slot);
          li.extend(inner.drop_multi_recv(item.slot));
          #[cfg(feature = "udp")]
          li.extend(inner.drop_multi_recvmsg(item.slot));
          li
        }
        #[cfg(not(feature = "tcp"))]
        {
          inner.drop_multi_accept(item.slot)
        }
      } else {
        Vec::new()
      };
      let fd = (item.release_fd && item.slot != NO_FD_SLOT)
        .then(|| inner.release_fd(item.slot))
        .flatten();
      // Drop the driver borrow before closing the descriptor or waking tasks,
      // because either may re-enter the driver.
      drop(inner);
      drop(fd);
      #[cfg(any(feature = "tcp", feature = "uds"))]
      for waker in waker_li {
        waker.wake();
      }
    }
    if !retry_li.is_empty() {
      PENDING_FD_RELEASE.with(|li| {
        let mut q = li.borrow_mut();
        if q.is_empty() {
          *q = retry_li;
        } else {
          retry_li.extend(q.drain(..));
          *q = retry_li;
        }
      });
    }
    if !made_progress {
      return;
    }
  }
}

impl Drop for SharedFd {
  fn drop(&mut self) {
    let Some(rc) = self.driver.upgrade() else {
      // The loop and its table are gone, so the descriptor is already closed.
      return;
    };
    let slot = self.slot;
    let pending = match rc.try_borrow_mut() {
      Ok(mut inner) => {
        let fd = inner.release_fd(slot);
        // The descriptor closes after the slot borrow ended.
        drop(inner);
        drop(fd);
        false
      }
      // The completion pass reclaims orphan tokens under the driver borrow, so
      // the reference waits for the next drain outside that borrow.
      Err(_) => true,
    };
    if pending {
      PENDING_FD_RELEASE.with(|li| {
        li.borrow_mut().push(PendingFdRelease {
          driver: rc,
          slot,
          fixed_idx: NO_FIXED_IDX,
          #[cfg(any(feature = "tcp", feature = "uds"))]
          drop_multi: false,
          release_fd: true,
        });
      });
    }
  }
}

/// Socket handle adopted by one loop.
///
/// The value is `!Send` because it holds a weak reference to the loop state
/// that owns its fixed slot; it lives and dies on that loop's thread.
///
/// Fields are ordered widest first to keep the handle within its 32-byte
/// bound.
pub struct UringSock {
  /// Loop that owns this handle.
  driver: Weak<RefCell<DriverInner>>,
  /// Cached multishot entry identifier of this handle, or zero when it owns
  /// none. The key carries a generation, so a recycled slot never resolves.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  multi_slot: Cell<u64>,
  /// Descriptor number the driver's slot table keeps open.
  fd_raw: RawFd,
  /// Slot of the descriptor entry, or [`NO_FD_SLOT`] once a close detached it.
  fd_slot: u32,
  /// Index in the fixed-descriptor table, or [`NO_FIXED_IDX`] when none was
  /// assigned.
  fixed_idx: u32,
  /// Address family the socket was opened with.
  domain: Domain,
  /// Transport kind the socket was opened with.
  ty: SockType,
  /// Generic segmentation offload probe state (`0` unknown, `1` ok, `2` off).
  #[cfg(feature = "udp")]
  gso_state: Cell<u8>,
  /// Operations this handle resolved, or [`FIXED_SLOT_READY`] once its
  /// reserved index reached the kernel table.
  fixed_state: Cell<u8>,
}

/// Operations a socket resolves before its reserved fixed slot is registered.
///
/// A connection that only pairs `connect` with one send and one receive
/// resolves at most four operations, while registering and clearing a table
/// entry costs two `io_uring_register` calls. Eight keeps every short-lived
/// socket on the raw-descriptor path for its whole life and still registers a
/// stream that keeps transferring before its first round trips are over, so
/// the slot only pays for itself.
const FIXED_SLOT_PROMOTE: u8 = 8;

/// `fixed_state` of a handle whose index the kernel table names.
const FIXED_SLOT_READY: u8 = u8::MAX;

/// Largest size the handle may occupy, so one stream stays under 128 bytes.
const SOCK_BYTE_MAX: usize = 32;

const _: () = assert!(size_of::<UringSock>() <= SOCK_BYTE_MAX);

/// Cached `UDP_SEGMENT` probe states shared with the readiness engine.
#[cfg(feature = "udp")]
pub(crate) use hio_posix::net_ext::{GSO_OFF, GSO_OK, GSO_UNKNOWN};

impl UringSock {
  /// Cached generic segmentation offload state.
  #[cfg(feature = "udp")]
  #[inline]
  pub(crate) fn gso_state(&self) -> u8 {
    self.gso_state.get()
  }

  /// Whether generic segmentation offload was disabled for this socket.
  #[cfg(feature = "udp")]
  #[inline]
  pub(crate) fn gso_disabled(&self) -> bool {
    self.gso_state.get() == GSO_OFF
  }

  /// Records that generic segmentation offload is supported.
  #[cfg(feature = "udp")]
  #[inline]
  pub(crate) fn enable_gso(&self) {
    self.gso_state.set(GSO_OK);
  }

  /// Records that generic segmentation offload no longer applies.
  #[cfg(feature = "udp")]
  #[inline]
  pub(crate) fn disable_gso(&self) {
    self.gso_state.set(GSO_OFF);
  }

  /// Cache of the multishot entry this handle joined.
  #[cfg(any(feature = "tcp", feature = "uds"))]
  #[inline]
  pub(crate) fn multi_slot(&self) -> &Cell<u64> {
    &self.multi_slot
  }

  /// Index reserved in the fixed-descriptor table, when the table has room.
  ///
  /// The index is reserved at adoption and only registered in the kernel once
  /// the handle proved long-lived. It is exposed for diagnostics: a ring entry
  /// must only be built from the loop's own target resolution, which reports
  /// the index after the kernel table names it.
  #[inline]
  pub fn fixed_idx(&self) -> Option<u32> {
    (self.fixed_idx != NO_FIXED_IDX).then_some(self.fixed_idx)
  }

  /// Reserved index whose registration already reached the kernel.
  #[inline]
  pub(crate) fn ready_fixed_idx(&self) -> Option<u32> {
    self
      .fixed_idx()
      .filter(|_| self.fixed_state.get() == FIXED_SLOT_READY)
  }

  /// Records the promotion state of the reserved fixed slot.
  #[inline]
  pub(crate) fn set_fixed_state(&self, state: u8) {
    self.fixed_state.set(state);
  }

  /// Borrowed descriptor, or `None` once a close took it or the loop is gone.
  #[inline]
  pub(crate) fn borrowed_fd(&self) -> Option<BorrowedFd<'_>> {
    if self.fd_slot == NO_FD_SLOT || self.driver.strong_count() == 0 {
      return None;
    }
    // SAFETY: the slot table owns `fd_raw` for as long as this handle keeps
    // `fd_slot`, and a live strong count proves the table was not released with
    // the loop, so the descriptor stays open for at least `&self`'s lifetime.
    Some(unsafe { BorrowedFd::borrow_raw(self.fd_raw) })
  }

  /// Raw descriptor, or `-1` once an asynchronous close took ownership.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    self.borrowed_fd().map_or(-1, |fd| fd.as_raw_fd())
  }

  /// Detaches the descriptor, leaving this handle closed.
  ///
  /// The fixed slot is released first, so the index returns to the table
  /// immediately while the caller still owns the descriptor. An asynchronous
  /// close and a protocol layer that hands the descriptor to another owner
  /// both start here. A descriptor still shared with an in-flight request
  /// stays alive there and closes when that request completes.
  pub fn detach_fd(&mut self) -> Option<OwnedFd> {
    // The detached reference owns the handle's slot reference, so taking it back
    // is the unique detach: it yields the descriptor only when no in-flight
    // request shares it, and the borrow ends before the value is returned.
    self.detach_fd_shared()?.into_inner()
  }

  /// Detaches the descriptor and transfers this handle's reference into it.
  ///
  /// The returned value owns the reference the handle held, so its reference
  /// count does not change. A close keeps the value instead of unwrapping it,
  /// because an orphaned request may still hold a clone.
  pub(crate) fn detach_fd_shared(&mut self) -> Option<SharedFd> {
    let (slot, raw) = self.detach_fd_inner()?;
    Some(SharedFd {
      driver: self.driver.clone(),
      slot,
      raw,
    })
  }

  /// Releases the fixed slot and multishot entries, then clears the descriptor
  /// slot and reports it with the raw number it named.
  fn detach_fd_inner(&mut self) -> Option<(u32, RawFd)> {
    let fixed_idx = replace(&mut self.fixed_idx, NO_FIXED_IDX);
    let slot = replace(&mut self.fd_slot, NO_FD_SLOT);
    let raw = replace(&mut self.fd_raw, -1);
    if (slot != NO_FD_SLOT || fixed_idx != NO_FIXED_IDX)
      && let Some(rc) = self.driver.upgrade()
    {
      let deferred = match rc.try_borrow_mut() {
        Ok(mut inner) => {
          if fixed_idx != NO_FIXED_IDX {
            inner.release_or_defer_fixed_slot(fixed_idx);
          }
          // A listener that leaves takes its multishot accept entry with it, so
          // the kernel stops accepting and every parked caller observes the
          // close; a connection likewise drops its multishot receive entry.
          #[cfg(any(feature = "tcp", feature = "uds"))]
          let waker_li = if slot != NO_FD_SLOT {
            #[cfg(feature = "tcp")]
            {
              let mut li = inner.drop_multi_accept(slot);
              li.extend(inner.drop_multi_recv(slot));
              #[cfg(feature = "udp")]
              li.extend(inner.drop_multi_recvmsg(slot));
              li
            }
            #[cfg(not(feature = "tcp"))]
            {
              inner.drop_multi_accept(slot)
            }
          } else {
            Vec::new()
          };
          drop(inner);
          #[cfg(any(feature = "tcp", feature = "uds"))]
          for waker in waker_li {
            waker.wake();
          }
          false
        }
        Err(_) => true,
      };
      if deferred {
        // A re-entrant drop queues fixed-slot and multishot cleanup for the
        // post-borrow drain, preserving the fixed slot table and cancelling
        // any active kernel multishot entry outside the borrow.
        PENDING_FD_RELEASE.with(|li| {
          li.borrow_mut().push(PendingFdRelease {
            driver: rc,
            slot,
            fixed_idx,
            #[cfg(any(feature = "tcp", feature = "uds"))]
            drop_multi: slot != NO_FD_SLOT,
            release_fd: false,
          });
        });
      }
    }
    (slot != NO_FD_SLOT).then_some((slot, raw))
  }

  /// Shared descriptor, or the closed error once a close detached it.
  ///
  /// The reference keeps the descriptor open while an operation is in flight,
  /// so a cancelled request never lets the kernel close or reuse it under a
  /// completion that has not been harvested yet.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "uds", feature = "net"))]
  #[inline]
  pub(crate) fn cloned_fd(&self) -> IoResult<SharedFd> {
    if self.fd_slot == NO_FD_SLOT {
      return Err(closed_input());
    }
    let Some(rc) = self.driver.upgrade() else {
      // The loop released the table, so the descriptor no longer exists.
      return Err(closed_input());
    };
    rc.borrow_mut().retain_fd(self.fd_slot);
    Ok(SharedFd {
      driver: self.driver.clone(),
      slot: self.fd_slot,
      raw: self.fd_raw,
    })
  }

  /// Address family of this socket.
  #[inline]
  pub fn domain(&self) -> Domain {
    self.domain
  }

  /// Transport kind of this socket.
  #[inline]
  pub fn sock_type(&self) -> SockType {
    self.ty
  }

  /// Whether this handle was adopted by `driver`.
  #[inline]
  pub(crate) fn belongs_to(&self, driver: &Rc<RefCell<DriverInner>>) -> bool {
    ptr::eq(self.driver.as_ptr(), Rc::as_ptr(driver))
  }
}

impl Drop for UringSock {
  fn drop(&mut self) {
    // A handle can leave re-entrantly, from a completion pass or a released
    // owner token that runs inside the driver borrow. The detached reference
    // queues its release on that borrow instead of taking the cell again, so the
    // drop never panics and the descriptor still closes on the next drain.
    //
    // Detaching also drops a listener's multishot entry and returns the fixed
    // slot, so a handle that leaves without `sock_close` leaks neither.
    drop(self.detach_fd_shared());
  }
}

impl AsRawFd for UringSock {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.raw_fd()
  }
}

#[cfg(all(feature = "tcp", feature = "ktls"))]
impl AsKtlsFd for UringSock {
  #[inline]
  fn ktls_raw_fd(&self) -> Option<RawFd> {
    if self.ty != SockType::Stream {
      return None;
    }
    let fd = self.raw_fd();
    (fd >= 0).then_some(fd)
  }

  #[inline]
  fn install_ktls(&self, tx: &KtlsKey, rx: &KtlsKey) -> IoResult<()> {
    if self.ty != SockType::Stream {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::Unsupported,
        TXT_KTLS_STREAM,
      )));
    }
    let fd = self.raw_fd();
    if fd < 0 {
      return Err(IoError::closed());
    }
    install_ktls_key(fd, tx, rx)
  }
}

#[cfg(all(feature = "tcp", not(feature = "ktls")))]
impl AsKtlsFd for UringSock {}

/// Shared state behind every [`UringBufPool`] handle and managed buffer.
pub(crate) struct UringBufPoolInner {
  /// Arenas serving the blocks.
  pool: BufPool,
  /// Buffers the pool may hand out at once.
  buf_cap: u16,
  /// Requested visible length of every buffer.
  buf_len: u32,
  /// Buffers currently rented.
  live_cnt: Cell<usize>,
  /// Blocks owned by the rentals handed out so far.
  ///
  /// A block stays in its slot for the whole rental, including while the kernel
  /// owns it, so a managed buffer is only a slot index and a rental never moves
  /// the block itself.
  rent_li: RefCell<Vec<RentSlot>>,
  /// Slot indices ready for the next rental.
  free_li: RefCell<Vec<u32>>,
  /// Loop that owns the provided buffer ring, when one is used.
  #[cfg(feature = "tcp")]
  driver: Weak<RefCell<DriverInner>>,
  /// Provided buffer ring created on the first managed receive.
  #[cfg(feature = "tcp")]
  pbuf: RefCell<Option<Rc<PbufRing>>>,
  /// Whether a provided buffer ring was already attempted.
  #[cfg(feature = "tcp")]
  pbuf_tried: Cell<bool>,
}

impl UringBufPoolInner {
  /// Rents one plain block without counting it as handed to a caller.
  ///
  /// The zero-copy and provided-buffer paths own blocks before a caller sees
  /// them, so the rental count moves only when such a block is wrapped.
  pub(crate) fn alloc_plain_store(&self) -> Option<PlainBufStore> {
    let want = self.buf_len as usize;
    match self.pool.alloc_for(want) {
      Some(buf) => Some(PlainBufStore::Pooled(buf)),
      // A length beyond the largest class is served directly from the heap.
      None if want > POOL_BUF_MAX => Some(PlainBufStore::Heap(Vec::with_capacity(want))),
      None => None,
    }
  }

  /// Rents a heap block copied from `byte_li`.
  ///
  /// Incremental provided-buffer completions only expose the freshly written
  /// range while the kernel keeps the block, so the driver hands out a copy
  /// without consuming a pool block.
  #[cfg(feature = "tcp")]
  pub(crate) fn rent_copy(self: &Rc<Self>, byte_li: &[u8]) -> UringManagedBuf {
    let mut vec = Vec::with_capacity(byte_li.len());
    vec.extend_from_slice(byte_li);
    let len = vec.len() as u32;
    self.rent(BufStore::Plain(PlainBufStore::Heap(vec)), len)
  }

  /// Rents one block that does not belong to a provided buffer ring.
  pub(crate) fn alloc_direct(self: &Rc<Self>) -> Option<UringManagedBuf> {
    // Only a direct rental is capped: blocks the kernel selects from the
    // provided ring come from that ring's own depth.
    if self.live_cnt.get() >= usize::from(self.buf_cap) {
      return None;
    }
    let store = BufStore::Plain(self.alloc_plain_store()?);
    Some(self.rent(store, self.buf_len))
  }

  /// Wraps a provided-ring block as a managed buffer rented by the caller.
  #[cfg(feature = "tcp")]
  pub(crate) fn wrap_pbuf_buf(
    pool_inner: &Weak<Self>,
    mut store: PlainBufStore,
    bid: u16,
    pbuf: Rc<PbufRing>,
    len: usize,
  ) -> Option<UringManagedBuf> {
    // SAFETY: the completion initialized `len` bytes of the offered block, and
    // `len` cannot exceed the block it was offered from.
    unsafe { store.set_len(len) };
    let inner = pool_inner.upgrade()?;
    let store = BufStore::Pbuf(PbufSlot {
      inner: Some(store),
      bid,
      ring: pbuf,
    });
    let max_len = inner.buf_len;
    Some(inner.rent(store, max_len))
  }

  /// Builds a zero-allocation buffer that only signals a graceful end of
  /// stream while keeping the pool alive and counted as rented.
  #[cfg(feature = "tcp")]
  pub(crate) fn empty_buf(pool_inner: &Weak<Self>) -> Option<UringManagedBuf> {
    let inner = pool_inner.upgrade()?;
    Some(inner.rent(BufStore::Plain(PlainBufStore::Heap(Vec::new())), 0))
  }

  /// Rents one zero-copy window into a provided-ring block.
  ///
  /// The view owns no block: its drop only releases the rental and reports the
  /// reader gone, so the ring recycles the block once its last window closed.
  #[cfg(feature = "tcp")]
  pub(crate) fn rent_view(
    self: &Rc<Self>,
    ring: Rc<PbufRing>,
    bid: u16,
    ptr: *const u8,
    len: usize,
  ) -> UringManagedBuf {
    self.rent(
      BufStore::PbufView(PbufViewSlot {
        ring,
        bid,
        ptr,
        len,
      }),
      0,
    )
  }

  /// Rents `store` through one free slot with `max_len` writable bytes.
  ///
  /// The slot table grows with the rentals handed out and is reused from the
  /// free list afterwards, so a steady-state pool allocates nothing here.
  fn rent(self: &Rc<Self>, store: BufStore, max_len: u32) -> UringManagedBuf {
    let idx = match self.free_li.borrow_mut().pop() {
      Some(idx) => idx,
      None => {
        let mut rent_li = self.rent_li.borrow_mut();
        let idx = rent_li.len() as u32;
        rent_li.push(RentSlot::FREE);
        idx
      }
    };
    {
      let mut rent_li = self.rent_li.borrow_mut();
      // Every index in the table is either fresh or came back through the free
      // list, so it always names one slot.
      let slot = &mut rent_li[idx as usize];
      slot.store = Some(store);
      slot.max_len = max_len;
    }
    self.live_cnt.set(self.live_cnt.get() + 1);
    UringManagedBuf {
      guard: RentGuard {
        inner: Rc::clone(self),
        idx,
      },
    }
  }

  /// Releases the block of rental `idx` and returns its slot to the free list.
  fn release(&self, idx: u32) {
    let store = match self.rent_li.borrow_mut().get_mut(idx as usize) {
      Some(slot) => {
        slot.max_len = 0;
        slot.store.take()
      }
      None => return,
    };
    self.free_li.borrow_mut().push(idx);
    let cnt = self.live_cnt.get();
    self.live_cnt.set(cnt.saturating_sub(1));
    // A block returns to its ring or arena only after the slot borrow ended,
    // because that release re-enters the ring this pool owns.
    drop(store);
  }

  /// Address and visible length of rental `idx`, absent while it holds no block.
  #[inline]
  fn rent_addr_len(&self, idx: u32) -> Option<(*const u8, usize)> {
    let rent_li = self.rent_li.borrow();
    let store = rent_li
      .get(idx as usize)
      .and_then(|slot| slot.store.as_ref())?;
    let init = store.as_slice();
    Some((init.as_ptr(), init.len()))
  }

  /// Writable capacity rental `idx` advertises.
  #[inline]
  fn rent_cap(&self, idx: u32) -> usize {
    self
      .rent_li
      .borrow()
      .get(idx as usize)
      .map_or(0, |slot| slot.max_len as usize)
  }

  /// Sets the visible length of rental `idx`, clamped to its capacity.
  #[inline]
  fn rent_set_len(&self, idx: u32, len: usize) {
    let mut rent_li = self.rent_li.borrow_mut();
    let Some(slot) = rent_li.get_mut(idx as usize) else {
      return;
    };
    let len = len.min(slot.max_len as usize);
    if let Some(store) = slot.store.as_mut() {
      // SAFETY: forwarded from the caller, clamped to the advertised capacity.
      unsafe { store.set_len(len) };
    }
  }

  /// Writable address and capacity of rental `idx`, absent while it holds no
  /// block.
  #[inline]
  fn rent_uninit_addr_len(&self, idx: u32) -> Option<(*mut MaybeUninit<u8>, usize)> {
    let mut rent_li = self.rent_li.borrow_mut();
    let slot = rent_li.get_mut(idx as usize)?;
    let len = slot.max_len as usize;
    let ptr = slot.store.as_mut()?.as_uninit(len).as_mut_ptr();
    // The slot borrow ends before the address is handed out: the block lives in
    // the arena or the ring mapping, never inside the slot table.
    drop(rent_li);
    Some((ptr, len))
  }

  /// Visible bytes of rental `idx`.
  #[inline]
  fn rent_slice(&self, idx: u32) -> &[u8] {
    let Some((ptr, len)) = self.rent_addr_len(idx) else {
      return &[];
    };
    // SAFETY: the block owner keeps `ptr..ptr + len` alive until this rental
    // drops, and no other owner can replace the block while it is rented.
    unsafe { from_raw_parts(ptr, len) }
  }
}

impl ReclaimHook for UringBufPoolInner {
  #[inline]
  fn on_reclaim(&self, now_ns: u64) {
    self.pool.on_reclaim(now_ns);
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    self.pool.has_reclaim()
  }
}

/// One rental slot of a managed pool.
struct RentSlot {
  /// Block owned by the rental, absent while the slot is free.
  store: Option<BufStore>,
  /// Writable capacity the rental advertises.
  max_len: u32,
}

impl RentSlot {
  /// Slot that owns no block.
  const FREE: Self = Self {
    store: None,
    max_len: 0,
  };
}

/// Counts down one rented buffer and frees its slot, whether the buffer or its
/// raw token drops.
struct RentGuard {
  /// Pool owning the slot.
  inner: Rc<UringBufPoolInner>,
  /// Slot of this rental.
  idx: u32,
}

impl Drop for RentGuard {
  #[inline]
  fn drop(&mut self) {
    self.inner.release(self.idx);
  }
}

/// Handle to one managed buffer pool owned by a loop.
#[derive(Clone)]
pub struct UringBufPool {
  /// Shared state also referenced by every rented buffer.
  inner: Rc<UringBufPoolInner>,
}

impl UringBufPool {
  /// Buffers the pool may hand out at once.
  #[inline]
  pub fn buf_cap(&self) -> u16 {
    self.inner.buf_cap
  }

  /// Requested visible length of every buffer.
  #[inline]
  pub fn buf_len(&self) -> u32 {
    self.inner.buf_len
  }

  /// Buffers currently rented.
  #[inline]
  pub fn live_buf_cnt(&self) -> usize {
    self.inner.live_cnt.get()
  }

  /// Arenas currently mapped by the backing pool.
  #[inline]
  pub fn live_arena_cnt(&self) -> usize {
    self.inner.pool.total_arena_cnt()
  }

  /// Bytes currently mapped by the backing pool.
  #[inline]
  pub fn mapped_byte_cnt(&self) -> usize {
    self.inner.pool.mapped_byte_cnt()
  }

  /// Rents one buffer, or reports `None` when the pool is exhausted.
  pub fn alloc(&self) -> Option<UringManagedBuf> {
    self.inner.alloc_direct()
  }

  /// Rents one buffer covering the requested buffer length.
  ///
  /// This is the pool side of [`hio_trait::NetDriver::buf_acquire`], so a
  /// selector that forwards to this backend needs no error construction of its
  /// own.
  pub fn acquire(&self) -> IoResult<UringManagedBuf> {
    self
      .alloc()
      .ok_or_else(|| IoError::from(io::Error::new(io::ErrorKind::OutOfMemory, TXT_POOL_EMPTY)))
  }

  /// Rents one buffer that does not belong to a provided buffer ring.
  ///
  /// The managed receive path uses this when the kernel cannot select from the
  /// ring, preserving the pool capacity limit of [`UringBufPool::alloc`].
  #[cfg(feature = "tcp")]
  pub(crate) fn alloc_direct(&self) -> Option<UringManagedBuf> {
    self.inner.alloc_direct()
  }

  /// Returns the provided buffer ring, creating it on first use.
  ///
  /// A kernel that rejects the registration leaves the pool on the plain path,
  /// and the attempt is not repeated.
  #[cfg(feature = "tcp")]
  pub(crate) fn ensure_pbuf_ring(&self) -> Option<Rc<PbufRing>> {
    let inner = &self.inner;
    if let Some(pbuf) = inner.pbuf.borrow().as_ref() {
      return Some(Rc::clone(pbuf));
    }
    if inner.pbuf_tried.replace(true) {
      return None;
    }
    let driver = inner.driver.upgrade()?;
    let tail_dirty = driver.borrow().pbuf_tail_dirty.clone();
    let pbuf = PbufRing::try_register(
      &driver,
      Rc::downgrade(inner),
      inner.buf_cap,
      inner.buf_len,
      tail_dirty,
    )?;
    *inner.pbuf.borrow_mut() = Some(Rc::clone(&pbuf));
    Some(pbuf)
  }

  /// Whether a provided buffer ring is active for this pool.
  #[cfg(feature = "tcp")]
  pub fn pbuf_active(&self) -> bool {
    self
      .inner
      .pbuf
      .borrow()
      .as_ref()
      .is_some_and(|pbuf| pbuf.is_active())
  }

  /// Whether the ring lets the kernel consume blocks incrementally.
  ///
  /// An incremental ring keeps a partially filled block across several
  /// completions, so the driver copies the fresh range out and the block only
  /// returns to the ring when the kernel reports its last completion.
  #[cfg(feature = "tcp")]
  pub fn pbuf_inc(&self) -> bool {
    self
      .inner
      .pbuf
      .borrow()
      .as_ref()
      .is_some_and(|pbuf| pbuf.is_inc())
  }

  /// Bursts the kernel rejected with `-ENOBUFS` that the ring tried to absorb.
  #[cfg(feature = "tcp")]
  pub fn enobuf_cnt(&self) -> u64 {
    self
      .inner
      .pbuf
      .borrow()
      .as_ref()
      .map_or(0, |pbuf| pbuf.enobuf_cnt())
  }
}

/// Backing storage of one managed buffer.
pub(crate) enum BufStore {
  /// Block borrowed directly from the shared pool or the heap.
  Plain(PlainBufStore),
  /// Block selected by the kernel from a provided buffer ring.
  #[cfg(feature = "tcp")]
  Pbuf(PbufSlot),
  /// Read-only window into a provided-ring block the kernel still owns.
  #[cfg(feature = "tcp")]
  PbufView(PbufViewSlot),
}

impl BufStore {
  /// Visible initialized bytes.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    match self {
      Self::Plain(store) => store.as_slice(),
      #[cfg(feature = "tcp")]
      Self::Pbuf(slot) => slot.as_slice(),
      #[cfg(feature = "tcp")]
      Self::PbufView(view) => view.as_slice(),
    }
  }

  /// Writable view of `len` bytes starting at the storage base.
  #[inline]
  pub(crate) fn as_uninit(&mut self, len: usize) -> &mut [MaybeUninit<u8>] {
    match self {
      Self::Plain(store) => store.as_uninit(len),
      #[cfg(feature = "tcp")]
      Self::Pbuf(slot) => slot.as_uninit(len),
      // A window is read-only, so it advertises no writable bytes.
      #[cfg(feature = "tcp")]
      Self::PbufView(_) => &mut [],
    }
  }

  /// Sets the visible length, which the caller guarantees is initialized.
  #[inline]
  pub(crate) unsafe fn set_len(&mut self, len: usize) {
    match self {
      Self::Plain(store) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { store.set_len(len) };
      }
      #[cfg(feature = "tcp")]
      Self::Pbuf(slot) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { slot.set_len(len) };
      }
      // A window advertises a zero capacity, so the caller's clamped length
      // is zero and the read-only bytes stay untouched.
      #[cfg(feature = "tcp")]
      Self::PbufView(_) => {}
    }
  }
}

/// Storage of a block that does not belong to a provided buffer ring.
pub(crate) enum PlainBufStore {
  /// Block borrowed from the shared pool.
  Pooled(PooledBuf),
  /// Heap vector used when the requested length exceeds the largest class.
  Heap(Vec<u8>),
}

impl PlainBufStore {
  /// Visible initialized bytes.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    match self {
      Self::Pooled(buf) => buf.as_slice(),
      Self::Heap(vec) => vec.as_slice(),
    }
  }

  /// Base address and byte capacity of the underlying storage without taking
  /// a unique mutable slice over bytes that live zero-copy views may still read.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn base_ptr_cap(&self) -> (*const u8, usize) {
    match self {
      Self::Pooled(buf) => (buf.as_ptr(), buf.cap()),
      Self::Heap(vec) => (vec.as_ptr(), vec.capacity()),
    }
  }

  /// Writable view of `len` bytes starting at the storage base.
  #[inline]
  pub(crate) fn as_uninit(&mut self, len: usize) -> &mut [MaybeUninit<u8>] {
    match self {
      Self::Pooled(buf) => &mut IoBufMut::as_uninit(buf)[..len],
      Self::Heap(vec) => {
        let ptr = vec.as_mut_ptr().cast::<MaybeUninit<u8>>();
        let cap = vec.capacity();
        // SAFETY: `ptr` addresses `cap` writable bytes owned by the vector.
        let all = unsafe { from_raw_parts_mut(ptr, cap) };
        &mut all[..len]
      }
    }
  }

  /// Sets the visible length, which the caller guarantees is initialized.
  #[inline]
  pub(crate) unsafe fn set_len(&mut self, len: usize) {
    match self {
      Self::Pooled(buf) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { buf.set_len(len) };
      }
      Self::Heap(vec) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { vec.set_len(len) };
      }
    }
  }
}

/// Managed-buffer storage for a block taken from a provided buffer ring.
#[cfg(feature = "tcp")]
pub(crate) struct PbufSlot {
  /// Block owned while this buffer is alive.
  inner: Option<PlainBufStore>,
  /// Identifier the kernel selected.
  bid: u16,
  /// Ring the block returns to on drop.
  ring: Rc<PbufRing>,
}

#[cfg(feature = "tcp")]
impl PbufSlot {
  /// Visible initialized bytes.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    match self.inner.as_ref() {
      Some(store) => store.as_slice(),
      None => &[],
    }
  }

  /// Writable view of `len` bytes starting at the storage base.
  #[inline]
  fn as_uninit(&mut self, len: usize) -> &mut [MaybeUninit<u8>] {
    match self.inner.as_mut() {
      Some(store) => store.as_uninit(len),
      None => &mut [],
    }
  }

  /// Sets the visible length, which the caller guarantees is initialized.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    if let Some(store) = self.inner.as_mut() {
      // SAFETY: forwarded from this method's contract.
      unsafe { store.set_len(len) };
    }
  }
}

#[cfg(feature = "tcp")]
impl Drop for PbufSlot {
  #[inline]
  fn drop(&mut self) {
    let Some(store) = self.inner.take() else {
      return;
    };
    self.ring.recycle_store(self.bid, store);
  }
}

/// Read-only window into a provided-ring block the kernel still owns.
///
/// Incremental rings hand small completions out without a copy: the window
/// reads the fresh range of a block that stays in the ring, and its drop only
/// tells the ring that one reader left. The bytes must be consumed before the
/// entry harvests the block's last completion, which is when the block may be
/// re-published to the kernel and its bytes overwritten.
#[cfg(feature = "tcp")]
pub(crate) struct PbufViewSlot {
  /// Ring whose mapping holds the viewed bytes.
  ring: Rc<PbufRing>,
  /// Block the window reads.
  bid: u16,
  /// First byte of the window.
  ptr: *const u8,
  /// Bytes in the window.
  len: usize,
}

#[cfg(feature = "tcp")]
impl PbufViewSlot {
  /// Viewed bytes.
  #[inline]
  fn as_slice(&self) -> &[u8] {
    // SAFETY: the ring keeps its mapping alive while this handle holds it, and
    // the block cannot be re-published while a view counter names it, so the
    // window stays stable until this slot drops.
    unsafe { from_raw_parts(self.ptr, self.len) }
  }
}

#[cfg(feature = "tcp")]
impl Drop for PbufViewSlot {
  #[inline]
  fn drop(&mut self) {
    self.ring.release_view(self.bid);
  }
}

/// Buffer rented from a [`UringBufPool`] and returned on drop.
///
/// The block itself lives in the pool's rental table for the whole rental, so a
/// handle is only the pool and its slot: 16 bytes, no matter which storage the
/// rental uses.
pub struct UringManagedBuf {
  /// Keeps the pool alive, counts the rental and frees its slot on drop.
  guard: RentGuard,
}

impl Deref for UringManagedBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &[u8] {
    self.guard.inner.rent_slice(self.guard.idx)
  }
}

impl AsRef<[u8]> for UringManagedBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.guard.inner.rent_slice(self.guard.idx)
  }
}

/// Owner token of one [`UringManagedBuf`] handed to the kernel.
///
/// The block stays in the pool table while the kernel owns it, so an orphaned
/// token only has to free its slot instead of rebuilding a storage token.
pub struct ManagedBufRaw {
  /// Keeps the pool alive and frees the slot when the token is never restored.
  guard: RentGuard,
}

// SAFETY: every access addresses the block the pool table owns for this exact
// rental, and that block address stays fixed until the rental drops.
unsafe impl IoBuf for UringManagedBuf {
  type Raw = ManagedBufRaw;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.guard.inner.rent_slice(self.guard.idx)
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let Self { guard } = self;
    let (ptr, len) = guard
      .inner
      .rent_addr_len(guard.idx)
      .unwrap_or((ptr::NonNull::dangling().as_ptr(), 0));
    (ManagedBufRaw { guard }, ptr, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let ManagedBufRaw { guard } = raw;
    Self { guard }
  }
}

// SAFETY: any length up to the advertised capacity is representable, and the
// caller guarantees that the bytes below it are initialized.
unsafe impl SetLen for UringManagedBuf {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    self.guard.inner.rent_set_len(self.guard.idx, len);
  }
}

// SAFETY: `as_uninit` exposes the advertised capacity of the block this rental
// owns, and `into_raw_mut` moves the whole owner into the token.
unsafe impl IoBufMut for UringManagedBuf {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let Some((ptr, len)) = self.guard.inner.rent_uninit_addr_len(self.guard.idx) else {
      return &mut [];
    };
    // SAFETY: the pool owns `len` writable bytes at `ptr` for this rental, and
    // the exclusive borrow of the handle keeps every other writer away.
    unsafe { from_raw_parts_mut(ptr, len) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.guard.inner.rent_cap(self.guard.idx)
  }

  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let Self { guard } = self;
    // The writable view is taken through the exclusive borrow of the rental,
    // so the returned address carries write provenance instead of being derived
    // from a read-only slice.
    let (ptr, cap) = guard.inner.rent_uninit_addr_len(guard.idx).map_or(
      (ptr::NonNull::<u8>::dangling().as_ptr(), 0),
      |(ptr, len)| (ptr.cast::<u8>(), len),
    );
    (ManagedBufRaw { guard }, ptr, cap)
  }
}

/// Receive of one contiguous buffer.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) struct RecvOp<B: IoBufMut> {
  /// Connected descriptor, shared with the handle.
  pub(crate) fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  pub(crate) fixed_idx: Option<u32>,
  /// Destination buffer.
  pub(crate) buf: B,
}

#[cfg(any(feature = "tcp", feature = "uds"))]
impl<B: IoBufMut> UringOp for RecvOp<B> {
  type Raw = (BufRawGuard<B>, SharedFd);
  type Output = BufResult<usize, B>;

  #[inline]
  fn kind(&self) -> u8 {
    OP_RECV
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let (raw, ptr, cap) = self.buf.into_raw_mut();
    // The kernel field is 32 bits wide, so a larger buffer is offered its
    // representable prefix.
    let len = cap.min(MAX_RW_LEN) as u32;
    let sqe = Sqe::prep_recv(self.fd.as_raw_fd(), ptr, len, 0, key.encode())
      .with_maybe_fixed(self.fixed_idx);
    // SAFETY: `raw` is the token of the matching split call and is un-restored.
    (sqe, (unsafe { BufRawGuard::new(raw) }, self.fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // SAFETY: `guard` owns the token from one un-restored `into_raw_mut` on
    // this buffer, and this is its only restore.
    let mut buf = unsafe { guard.into_buf() };
    if res >= 0 {
      // SAFETY: the kernel initialized `res` bytes of the buffer it was
      // offered, and `res` cannot exceed the capacity handed over.
      unsafe { buf.set_len(res as usize) };
    }
    (res_len(res), buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Send of one contiguous buffer.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) struct SendOp<B: IoBuf> {
  /// Connected descriptor, shared with the handle.
  pub(crate) fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  pub(crate) fixed_idx: Option<u32>,
  /// Source buffer.
  pub(crate) buf: B,
}

#[cfg(any(feature = "tcp", feature = "uds"))]
impl<B: IoBuf> UringOp for SendOp<B> {
  type Raw = (BufRawGuard<B>, SharedFd);
  type Output = BufResult<usize, B>;

  #[inline]
  fn kind(&self) -> u8 {
    OP_SEND
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let (raw, ptr, len) = self.buf.into_raw();
    let len = len.min(MAX_RW_LEN) as u32;
    // `MSG_NOSIGNAL` keeps a closed peer from raising `SIGPIPE` in the loop.
    let sqe = Sqe::prep_send(self.fd.as_raw_fd(), ptr, len, MSG_NOSIGNAL, key.encode())
      .with_maybe_fixed(self.fixed_idx);
    // SAFETY: `raw` is the token of the matching split call and is un-restored.
    (sqe, (unsafe { BufRawGuard::new(raw) }, self.fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // SAFETY: `guard` owns the token from one un-restored `into_raw` on this
    // buffer, and this is its only restore.
    let buf = unsafe { guard.into_buf() };
    (res_len(res), buf)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.buf)
  }
}

/// Shutdown of one or both halves of a connected socket.
#[cfg(any(feature = "tcp", feature = "uds"))]
pub(crate) struct ShutdownOp {
  /// Connected descriptor, shared with the handle.
  pub(crate) fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  pub(crate) fixed_idx: Option<u32>,
  /// `SHUT_*` constant the kernel applies.
  pub(crate) how: c_int,
}

#[cfg(any(feature = "tcp", feature = "uds"))]
impl UringOp for ShutdownOp {
  type Raw = SharedFd;
  type Output = IoResult<()>;

  #[inline]
  fn kind(&self) -> u8 {
    OP_SHUTDOWN
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    (
      Sqe::prep_shutdown(self.fd.as_raw_fd(), self.how, key.encode())
        .with_maybe_fixed(self.fixed_idx),
      self.fd,
    )
  }

  unsafe fn complete(_raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    res_ok(res)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    Err(err)
  }
}

/// Kernel shutdown constant for `how`.
#[cfg(any(feature = "tcp", feature = "uds"))]
#[inline]
pub(crate) fn shutdown_how(how: Shutdown) -> c_int {
  match how {
    Shutdown::Read => libc::SHUT_RD,
    Shutdown::Write => libc::SHUT_WR,
    Shutdown::Both => libc::SHUT_RDWR,
  }
}

impl UringDriver {
  /// Resolves the descriptor a direct system call addresses.
  ///
  /// The handle must belong to this loop and still own a descriptor; an
  /// operation submitted after an asynchronous close took the descriptor away
  /// is rejected instead of touching a stale descriptor number. Direct calls
  /// never promote the reserved fixed slot, so the index is reported only once
  /// the kernel table names it.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "uds", feature = "net"))]
  pub(crate) fn sock_target(&self, sock: &UringSock) -> IoResult<(RawFd, Option<u32>)> {
    if !sock.belongs_to(&self.inner) {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_FOREIGN_SOCK,
      )));
    }
    let fd = sock.raw_fd();
    if fd < 0 {
      return Err(IoError::closed());
    }
    Ok((fd, sock.ready_fixed_idx()))
  }

  /// Resolves the shared descriptor and fixed index an asynchronous operation
  /// addresses.
  ///
  /// The clone travels inside the operation token, so a close that follows a
  /// cancelled request cannot release the descriptor under the kernel. The
  /// reserved fixed slot is registered once the handle reaches
  /// [`FIXED_SLOT_PROMOTE`] operations, and a refused registration keeps this
  /// operation on the raw descriptor while the next one retries.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "uds", feature = "net"))]
  pub(crate) fn sock_target_rc(&self, sock: &UringSock) -> IoResult<SockTarget> {
    if !sock.belongs_to(&self.inner) {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_FOREIGN_SOCK,
      )));
    }
    let fd = sock.cloned_fd()?;
    Ok((fd, self.promote_fixed(sock)))
  }

  /// Advances the promotion counter of `sock` and registers its reserved slot
  /// once the handle proved long-lived.
  ///
  /// Returns the index only when the kernel table names it, so an operation
  /// above the threshold during a failed registration falls back to the raw
  /// descriptor instead of naming an index the kernel does not know. A caller
  /// that resolves a target and then submits nothing still advances the
  /// counter, which only promotes a handle slightly early; the threshold is a
  /// heuristic, not an exact operation count.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "uds", feature = "net"))]
  pub(crate) fn promote_fixed(&self, sock: &UringSock) -> Option<u32> {
    let idx = sock.fixed_idx()?;
    let state = sock.fixed_state.get();
    if state == FIXED_SLOT_READY {
      return Some(idx);
    }
    if state < FIXED_SLOT_PROMOTE {
      sock.set_fixed_state(state + 1);
      if state + 1 < FIXED_SLOT_PROMOTE {
        return None;
      }
    }
    // The registration is a system call, so it runs under the driver borrow.
    // Should the borrow be unavailable, the slot stays reserved and this
    // operation uses the raw descriptor while a later one retries.
    let mut inner = self.inner.try_borrow_mut().ok()?;
    let DriverInner { fixed_fd, ring, .. } = &mut *inner;
    if !fixed_fd.commit(ring, idx) {
      return None;
    }
    sock.set_fixed_state(FIXED_SLOT_READY);
    Some(idx)
  }

  /// Registers `fd` in this loop's fixed table and slot table, then wraps it as
  /// a handle.
  ///
  /// The descriptor number is captured before the value moves into the slot
  /// table, and both tables are updated under one driver borrow, so adoption
  /// allocates nothing per socket.
  pub(crate) fn adopt_owned(&self, fd: OwnedFd, domain: Domain, ty: SockType) -> UringSock {
    let raw = fd.as_raw_fd();
    let (fixed_idx, fd_slot) = {
      let mut inner = self.inner.borrow_mut();
      inner.drain_release_fd_li();
      let fixed_idx = {
        let DriverInner { fixed_fd, ring, .. } = &mut *inner;
        // The index is only reserved here; the kernel learns it when the
        // handle reaches its submission threshold, so a socket that lives for
        // one connection pays no table update at all.
        fixed_fd.reserve(ring, raw).unwrap_or(NO_FIXED_IDX)
      };
      (fixed_idx, inner.alloc_fd(fd))
    };
    UringSock {
      driver: Rc::downgrade(&self.inner),
      #[cfg(any(feature = "tcp", feature = "uds"))]
      multi_slot: Cell::new(0),
      fd_raw: raw,
      fd_slot,
      fixed_idx,
      domain,
      ty,
      #[cfg(feature = "udp")]
      gso_state: Cell::new(GSO_UNKNOWN),
      fixed_state: Cell::new(0),
    }
  }
}

impl NetDriver for UringDriver {
  type UnboundSock = UringUnboundSock;
  type Sock = UringSock;
  type BufPool = UringBufPool;
  type ManagedBuf = UringManagedBuf;

  fn sock_open(&self, domain: Domain, ty: SockType, cfg: &SockCfg) -> IoResult<Self::UnboundSock> {
    let family = match domain {
      Domain::V4 => AF_INET,
      Domain::V6 => AF_INET6,
    };
    let kind = match ty {
      SockType::Stream => SOCK_STREAM,
      SockType::Dgram => SOCK_DGRAM,
    };
    // Reject an out-of-range buffer option before the kernel allocates a
    // descriptor, so the failure costs nothing to undo.
    let _ = opt_int(cfg.snd_buf)?;
    let _ = opt_int(cfg.rcv_buf)?;
    // SAFETY: the three arguments are plain integers, and a successful call
    // returns a fresh descriptor that no other owner holds.
    let raw = unsafe { socket(family, kind | SOCK_NONBLOCK | SOCK_CLOEXEC, 0) };
    if raw < 0 {
      return Err(IoError::from(io::Error::last_os_error()));
    }
    // SAFETY: `raw` is fresh and this value is its only owner.
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    // A rejected option closes the descriptor through `fd` on return.
    apply_sock_cfg(fd.as_raw_fd(), domain, ty, cfg)?;
    #[cfg(feature = "udp")]
    if ty == SockType::Dgram {
      enable_dgram_ecn(fd.as_raw_fd(), domain);
    }
    Ok(UringUnboundSock { fd, domain, ty })
  }

  fn sock_adopt(&self, unbound: Self::UnboundSock) -> IoResult<Self::Sock> {
    let UringUnboundSock { fd, domain, ty } = unbound;
    Ok(self.adopt_owned(fd, domain, ty))
  }

  fn buf_pool_new(&self, buf_cap: u16, buf_len: u32) -> IoResult<Self::BufPool> {
    if buf_cap == 0 || buf_len == 0 {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::InvalidInput,
        TXT_POOL_CFG,
      )));
    }
    let inner = Rc::new(UringBufPoolInner {
      pool: BufPool::new(),
      buf_cap,
      buf_len,
      live_cnt: Cell::new(0),
      // The table starts at the direct-rental capacity, so the steady state
      // never grows it; a provided-ring burst may extend it once and reuse the
      // extended table afterwards.
      rent_li: RefCell::new(Vec::with_capacity(usize::from(buf_cap))),
      free_li: RefCell::new(Vec::with_capacity(usize::from(buf_cap))),
      #[cfg(feature = "tcp")]
      driver: Rc::downgrade(&self.inner),
      #[cfg(feature = "tcp")]
      pbuf: RefCell::new(None),
      #[cfg(feature = "tcp")]
      pbuf_tried: Cell::new(false),
    });
    // Unsize one clone so the registry sees the hook trait instead of the pool
    // type, then keep only a weak reference to it.
    let hook_rc: Rc<dyn ReclaimHook> = inner.clone();
    self
      .inner
      .borrow_mut()
      .reclaim_li
      .register(Rc::downgrade(&hook_rc));
    Ok(UringBufPool { inner })
  }

  #[inline]
  fn buf_acquire(&self, pool: &UringBufPool) -> IoResult<UringManagedBuf> {
    pool.acquire()
  }

  fn sock_close<'a>(
    &'a self,
    mut sock: Self::Sock,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    // The slot must be cleared before the close is submitted, so the index is
    // free for the next adopt even while the kernel still finishes this close.
    let fd_shared = sock.detach_fd_shared();
    let async_close = self.supports_op(op_code::OP_CLOSE);
    async move {
      let Some(fd_shared) = fd_shared else {
        return Err(closed_input());
      };
      // A cancelled request may still hold a reference; its completion then
      // closes the descriptor, so no close entry is submitted here.
      let Some(fd) = fd_shared.into_inner() else {
        return Ok(());
      };
      if !async_close {
        // Older kernels without `OP_CLOSE` (or probe support) close
        // synchronously and report success.
        drop(fd);
        return Ok(());
      }
      OpFuture::new(&self.inner, CloseOp { fd }).await
    }
  }
}

impl NetStdDriver for UringDriver {
  fn sock_from_std_tcp(&self, sock: TcpStream) -> IoResult<Self::Sock> {
    sock.set_nonblocking(true)?;
    let fd: OwnedFd = sock.into();
    let domain = sock_domain(fd.as_raw_fd())?;
    Ok(self.adopt_owned(fd, domain, SockType::Stream))
  }

  fn sock_from_std_udp(&self, sock: UdpSocket) -> IoResult<Self::Sock> {
    sock.set_nonblocking(true)?;
    let fd: OwnedFd = sock.into();
    let domain = sock_domain(fd.as_raw_fd())?;
    #[cfg(feature = "udp")]
    enable_dgram_ecn(fd.as_raw_fd(), domain);
    Ok(self.adopt_owned(fd, domain, SockType::Dgram))
  }

  fn sock_from_std_udp_with_cfg(&self, sock: UdpSocket, cfg: &SockCfg) -> IoResult<Self::Sock> {
    sock.set_nonblocking(true)?;
    let fd: OwnedFd = sock.into();
    let raw_fd = fd.as_raw_fd();
    let domain = sock_domain(raw_fd)?;
    apply_sock_cfg_best_effort(raw_fd, domain, SockType::Dgram, cfg);
    Ok(self.adopt_owned(fd, domain, SockType::Dgram))
  }
}

#[cfg(all(test, not(miri)))]
#[path = "../tests/unit/net.rs"]
mod test;
