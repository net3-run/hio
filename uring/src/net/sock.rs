#[cfg(all(feature = "tcp", feature = "ktls"))]
use std::io;
use std::{
  cell::{Cell, RefCell},
  mem::{replace, size_of},
  os::fd::{AsRawFd, BorrowedFd, OwnedFd, RawFd},
  ptr,
  rc::Rc,
};

#[cfg(all(feature = "tcp", feature = "ktls"))]
use hio_linux_sys::ktls::install_ktls_key;
#[cfg(all(feature = "tcp", not(feature = "ktls")))]
use hio_trait::AsKtlsFd;
#[cfg(all(feature = "tcp", feature = "ktls"))]
use hio_trait::{AsKtlsFd, IoError, KtlsKey};
use hio_trait::{Domain, IoResult, SockType};

use super::{
  fd::{PendingFdRelease, push_pending_fd_release},
  *,
};
use crate::{
  fixedfd::{NO_FIXED_IDX, decode_fixed_idx},
  uring::DriverInner,
};

/// Operations a socket resolves before its reserved fixed slot is registered.
///
/// A connection that only pairs `connect` with one send and one receive
/// resolves at most four operations, while registering and clearing a table
/// entry costs two `io_uring_register` calls. Eight keeps every short-lived
/// socket on the raw-descriptor path for its whole life and still registers a
/// stream that keeps transferring before its first round trips are over, so
/// the slot only pays for itself.
pub(crate) const FIXED_SLOT_PROMOTE: u8 = 8;

/// `fixed_state` of a handle whose index the kernel table names.
pub(super) const FIXED_SLOT_READY: u8 = u8::MAX;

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
    decode_fixed_idx(self.fixed_idx)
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

  /// Descriptor slot index, or [`NO_FD_SLOT`] once closed.
  #[inline]
  pub(crate) fn fd_slot(&self) -> u32 {
    self.fd_slot
  }

  /// Cached raw descriptor without re-checking driver liveness.
  #[inline]
  pub(crate) fn fd_raw_unchecked(&self) -> RawFd {
    self.fd_raw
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
        push_pending_fd_release(PendingFdRelease {
          driver: rc,
          slot,
          fixed_idx,
          #[cfg(any(feature = "tcp", feature = "uds"))]
          drop_multi: slot != NO_FD_SLOT,
          release_fd: false,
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
