//! Cancellation-safe restore guards for buffers a pooled file call splits.
//!
//! [`hio_slab::RawGuard`] and [`hio_slab::BufRawGuard`] already run the rebuild
//! from their own drop unless the token was disarmed, so these wrappers only
//! name the buffer trait. A call site keeps the `restore` shorthand instead of
//! repeating the rebuild's `unsafe` call on every return path.

use hio_slab::{BufRawGuard, RawGuard};
use hio_trait::{IoBuf, IoVecBuf, IoVecBufMut};

/// Guard of one decomposed [`IoBuf`].
pub(crate) struct BufGuard<B: IoBuf>(BufRawGuard<B>);

impl<B: IoBuf> BufGuard<B> {
  /// Arms the guard around one un-restored token.
  ///
  /// The token must come from one `into_raw` or `into_raw_mut` call that no
  /// other owner can restore.
  #[inline]
  pub(crate) fn new(raw: B::Raw) -> Self {
    // SAFETY: forwarded from this constructor's contract; the token is
    // un-restored and solely owned here.
    Self(unsafe { BufRawGuard::new(raw) })
  }

  /// Rebuilds the buffer and disarms the guard.
  #[inline]
  pub(crate) fn restore(self) -> B {
    // SAFETY: the token was un-restored when the guard was armed and this is
    // its only restore.
    unsafe { self.0.into_buf() }
  }
}

/// Rebuilds one decomposed vector buffer token.
#[inline]
fn rebuild_vec<B: IoVecBuf>(raw: B::Raw) -> B {
  // SAFETY: the token came from one un-restored `into_raw_vec` call.
  unsafe { B::from_raw(raw) }
}

/// Rebuilds and drops one orphaned vector buffer token.
#[inline]
fn drop_vec<B: IoVecBuf>(raw: B::Raw) {
  drop(rebuild_vec::<B>(raw));
}

/// Orphan guard of one decomposed [`IoVecBuf`].
type VecRawGuard<B> = RawGuard<<B as IoVecBuf>::Raw, fn(<B as IoVecBuf>::Raw)>;

/// Guard of one decomposed [`IoVecBuf`].
pub(crate) struct VecGuard<B: IoVecBuf>(VecRawGuard<B>);

impl<B: IoVecBuf> VecGuard<B> {
  /// Arms the guard around one un-restored token.
  #[inline]
  pub(crate) fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_vec::<B> as fn(B::Raw)))
  }

  /// Rebuilds the buffer and disarms the guard.
  #[inline]
  pub(crate) fn restore(self) -> B {
    rebuild_vec(self.0.disarm())
  }
}

/// Rebuilds one decomposed mutable vector buffer token.
#[inline]
fn rebuild_vec_mut<B: IoVecBufMut>(raw: B::Raw) -> B {
  // SAFETY: the token came from one un-restored `into_raw_mut_vec` call.
  unsafe { B::from_raw(raw) }
}

/// Rebuilds and drops one orphaned mutable vector buffer token.
#[inline]
fn drop_vec_mut<B: IoVecBufMut>(raw: B::Raw) {
  drop(rebuild_vec_mut::<B>(raw));
}

/// Orphan guard of one decomposed [`IoVecBufMut`].
type VecMutRawGuard<B> = RawGuard<<B as IoVecBufMut>::Raw, fn(<B as IoVecBufMut>::Raw)>;

/// Guard of one decomposed [`IoVecBufMut`].
pub(crate) struct VecMutGuard<B: IoVecBufMut>(VecMutRawGuard<B>);

impl<B: IoVecBufMut> VecMutGuard<B> {
  /// Arms the guard around one un-restored token.
  #[inline]
  pub(crate) fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_vec_mut::<B> as fn(B::Raw)))
  }

  /// Rebuilds the buffer and disarms the guard.
  #[inline]
  pub(crate) fn restore(self) -> B {
    rebuild_vec_mut(self.0.disarm())
  }
}
