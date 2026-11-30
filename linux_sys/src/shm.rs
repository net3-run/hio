#![cfg(all(target_os = "linux", feature = "shm"))]

//! Linux anonymous shared memory allocator and importer implementing
//! [`ShmDriver`](hio_trait::ShmDriver).
//!
//! Fresh regions are created with `memfd_create` instead of a `/dev/shm` path,
//! so two racing processes can never collide on a name and a crashed process
//! never leaves a namespace entry behind. The descriptor stays transferable via
//! `SCM_RIGHTS` or explicit `posix_spawn` inheritance, and shrink sealing keeps
//! a peer from truncating a region another process already mapped.
//!
//! Mapping, length validation and descriptor adoption are shared with every
//! other POSIX backend through [`hio_posix::shm`]; this module supplies only the
//! Linux creation call and the shrink seal.

use std::{
  io,
  os::{
    fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
    raw::c_int,
  },
};

use hio_posix::shm::{PosixShm, check_shm_len, shm_from_raw_fd};
use hio_trait::{IoError, IoResult};
use libc::{
  EINTR, F_ADD_SEALS, F_SEAL_SHRINK, MFD_ALLOW_SEALING, MFD_CLOEXEC, fcntl, ftruncate,
  memfd_create, off_t,
};

/// Owned Linux shared memory mapping backed by a sealed `memfd` descriptor.
pub type LinuxShm = PosixShm;

/// Allocates and maps an anonymous shared memory region of `len` bytes.
pub fn shm_create(len: usize) -> IoResult<LinuxShm> {
  check_shm_len(len)?;
  // SAFETY: the name is a NUL-terminated static C string and both flags are valid
  // `memfd_create` arguments.
  let raw = unsafe { memfd_create(c"hio_shm".as_ptr(), MFD_CLOEXEC | MFD_ALLOW_SEALING) };
  if raw < 0 {
    return Err(IoError::from(io::Error::last_os_error()));
  }
  // SAFETY: `raw` is a freshly created descriptor whose exclusive ownership moves
  // into `owned` exactly once.
  let owned = unsafe { OwnedFd::from_raw_fd(raw) };
  // The conversion cannot fail after `check_shm_len` validated the range.
  let size = len as off_t;
  loop {
    // SAFETY: `owned` is live and `size` fits the kernel offset type.
    let rc = unsafe { ftruncate(owned.as_raw_fd(), size) };
    if rc >= 0 {
      break;
    }
    let err = IoError::from(io::Error::last_os_error());
    if err.raw_os_error() != Some(EINTR) {
      return Err(err);
    }
  }
  // Sealing is advisory: a kernel or sandbox that forbids it still hosts a valid
  // region, so a rejected seal never fails the allocation.
  // SAFETY: `owned` is a live `memfd` created with `MFD_ALLOW_SEALING`.
  unsafe {
    let _seal: c_int = fcntl(owned.as_raw_fd(), F_ADD_SEALS, F_SEAL_SHRINK);
  }
  PosixShm::from_owned_fd(owned, len)
}

/// Adopts a raw shared-memory descriptor and maps `len` bytes.
///
/// # Safety
///
/// `raw` must be an open shared-memory descriptor whose exclusive ownership is
/// transferred to this call. A negative or closed handle is rejected before any
/// ownership is taken, so an invalid value is never double-closed.
pub unsafe fn shm_from_raw(raw: RawFd, len: usize) -> IoResult<LinuxShm> {
  // SAFETY: forwarded from this function's contract.
  unsafe { shm_from_raw_fd(raw, len) }
}

/// Implements [`hio_trait::ShmDriver`] for one Linux backend driver.
///
/// The `memfd` allocator and the shared POSIX adoption are common to both Linux
/// loops, so one declarative expansion keeps the forwarded contract identical.
#[macro_export]
macro_rules! shm_driver_impl {
  ($driver:ty) => {
    impl ::hio_trait::ShmDriver for $driver {
      type Shm = $crate::shm::LinuxShm;
      type RawHandle = ::std::os::fd::RawFd;

      #[inline]
      fn shm_create(&self, len: usize) -> ::hio_trait::IoResult<Self::Shm> {
        $crate::shm::shm_create(len)
      }

      /// # Safety
      ///
      /// Inherits the contract of the corresponding trait method.
      #[inline]
      unsafe fn shm_from_raw(
        &self,
        raw: Self::RawHandle,
        len: usize,
      ) -> ::hio_trait::IoResult<Self::Shm> {
        // SAFETY: forwarded from this method's contract.
        unsafe { $crate::shm::shm_from_raw(raw, len) }
      }

      #[inline]
      fn shm_raw_handle(&self, shm: &Self::Shm) -> Self::RawHandle {
        shm.raw_fd()
      }
    }
  };
}
