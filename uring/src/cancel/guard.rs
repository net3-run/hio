//! Raw guards that release buffers of cancelled operations.

#![cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]

use super::*;

/// Owning heap guard whose address stays fixed for the whole request.
///
/// The entry points at fields of the boxed value, so the value must not move or
/// be borrowed through a reference that outlives the submission. The guard owns
/// the allocation through a raw pointer and rebuilds the box on drop.
#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
pub(crate) struct BoxRawGuard<T>(NonNull<T>);

#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
impl<T> BoxRawGuard<T> {
  /// Moves `val` to the heap and owns it at its fixed address.
  #[inline]
  pub(crate) fn new(val: T) -> Self {
    Self(NonNull::from(Box::leak(Box::new(val))))
  }

  /// Read-only address of the boxed value.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
  #[inline]
  pub(crate) fn as_ptr(&self) -> *const T {
    self.0.as_ptr()
  }

  /// Writable address of the boxed value.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "fs", feature = "net"))]
  #[inline]
  pub(crate) fn as_mut_ptr(&self) -> *mut T {
    self.0.as_ptr()
  }

  /// Rebuilds the owned value and suppresses this guard's destructor.
  ///
  /// # Safety
  ///
  /// The kernel must no longer read the boxed value, and the guard must not be
  /// used afterwards.
  #[cfg(any(feature = "tcp", feature = "udp", feature = "fs", feature = "net"))]
  #[inline]
  pub(crate) unsafe fn into_inner(self) -> T {
    let me = ManuallyDrop::new(self);
    // SAFETY: `me` suppresses the guard's destructor, so the allocation is
    // rebuilt and released exactly once here.
    unsafe { *Box::from_raw(me.0.as_ptr()) }
  }
}

#[cfg(any(
  feature = "tcp",
  feature = "udp",
  feature = "uds",
  feature = "fs",
  feature = "net"
))]
impl<T> Drop for BoxRawGuard<T> {
  #[inline]
  fn drop(&mut self) {
    // SAFETY: this guard is the only owner of the allocation, and `self` is
    // dropped exactly once.
    unsafe { drop(Box::from_raw(self.0.as_ptr())) };
  }
}

/// Restore callback of one un-restored vector token.
#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
type VecRestore<B> = fn(<B as IoVecBuf>::Raw);

/// Owning guard that rebuilds and drops a decomposed scatter/gather buffer.
///
/// A vector token keeps one heap element token per slice and has no destructor
/// of its own, so an un-restored token dropped on cancellation would leak the
/// element allocations without this wrapper.
#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
pub(crate) struct VecRawGuard<B: IoVecBuf>(RawGuard<<B as IoVecBuf>::Raw, VecRestore<B>>);

#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
impl<B: IoVecBuf> VecRawGuard<B> {
  /// Wraps an un-restored token produced by `into_raw_vec`.
  #[inline]
  pub(crate) fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_vec_raw::<B>))
  }

  /// Rebuilds the owned vector without running the drop guard.
  ///
  /// # Safety
  ///
  /// The inner token must come from one matching `into_raw_vec` call and must
  /// not have been restored yet.
  #[inline]
  pub(crate) unsafe fn into_vec(self) -> B {
    // SAFETY: forwarded from this method's contract; the token is un-restored.
    unsafe { B::from_raw(self.0.disarm()) }
  }
}

/// Rebuilds and drops one un-restored vector token.
#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
fn drop_vec_raw<B: IoVecBuf>(raw: B::Raw) {
  // SAFETY: the guard restores a token produced by one un-restored split call.
  drop(unsafe { B::from_raw(raw) });
}

/// Restore callback of one un-restored writable vector token.
#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
type VecMutRestore<B> = fn(<B as IoVecBufMut>::Raw);

/// Owning guard that rebuilds and drops a decomposed scatter/gather buffer.
///
/// Mirrors [`VecRawGuard`] for the writable vector contract.
#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
pub(crate) struct VecMutRawGuard<B: IoVecBufMut>(
  RawGuard<<B as IoVecBufMut>::Raw, VecMutRestore<B>>,
);

#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
impl<B: IoVecBufMut> VecMutRawGuard<B> {
  /// Wraps an un-restored token produced by `into_raw_mut_vec`.
  #[inline]
  pub(crate) fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_vec_mut_raw::<B>))
  }

  /// Rebuilds the owned vector without running the drop guard.
  ///
  /// # Safety
  ///
  /// The inner token must come from one matching `into_raw_mut_vec` call and
  /// must not have been restored yet.
  #[inline]
  pub(crate) unsafe fn into_vec(self) -> B {
    // SAFETY: forwarded from this method's contract; the token is un-restored.
    unsafe { B::from_raw(self.0.disarm()) }
  }
}

/// Rebuilds and drops one un-restored writable vector token.
#[cfg(any(feature = "tcp", feature = "fs", feature = "net"))]
fn drop_vec_mut_raw<B: IoVecBufMut>(raw: B::Raw) {
  // SAFETY: the guard restores a token produced by one un-restored split call.
  drop(unsafe { B::from_raw(raw) });
}
