//! Cancellation-safe restore guards for buffers a transfer decomposes.
//!
//! [`hio_slab::RawGuard`] already runs the rebuild from its own drop unless the
//! token was disarmed, so these wrappers only name the buffer trait. A transfer
//! site keeps the `restore` shorthand instead of repeating the rebuild's
//! `unsafe` call at every return path.

use hio_slab::RawGuard;
use hio_trait::{IoVecBuf, IoVecBufMut, UdpBatch, UdpBatchMut};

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

/// Rebuilds one decomposed send batch token.
#[inline]
fn rebuild_batch<B: UdpBatch>(raw: B::Raw) -> B {
  // SAFETY: the token came from one un-restored `into_raw_batch` call.
  unsafe { B::from_raw_batch(raw) }
}

/// Rebuilds and drops one orphaned send batch token.
#[inline]
fn drop_batch<B: UdpBatch>(raw: B::Raw) {
  drop(rebuild_batch::<B>(raw));
}

/// Orphan guard of one decomposed [`UdpBatch`].
type BatchRawGuard<B> = RawGuard<<B as UdpBatch>::Raw, fn(<B as UdpBatch>::Raw)>;

/// Guard of one decomposed [`UdpBatch`].
pub(crate) struct BatchGuard<B: UdpBatch>(BatchRawGuard<B>);

impl<B: UdpBatch> BatchGuard<B> {
  /// Arms the guard around one un-restored token.
  #[inline]
  pub(crate) fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_batch::<B> as fn(B::Raw)))
  }

  /// Rebuilds the batch and disarms the guard.
  #[inline]
  pub(crate) fn restore(self) -> B {
    rebuild_batch(self.0.disarm())
  }
}

/// Rebuilds one decomposed receive batch token.
#[inline]
fn rebuild_batch_mut<B: UdpBatchMut>(raw: B::Raw) -> B {
  // SAFETY: the token came from one un-restored `into_raw_mut_batch` call.
  unsafe { B::from_raw_mut_batch(raw) }
}

/// Rebuilds and drops one orphaned receive batch token.
#[inline]
fn drop_batch_mut<B: UdpBatchMut>(raw: B::Raw) {
  drop(rebuild_batch_mut::<B>(raw));
}

/// Orphan guard of one decomposed [`UdpBatchMut`].
type BatchMutRawGuard<B> = RawGuard<<B as UdpBatchMut>::Raw, fn(<B as UdpBatchMut>::Raw)>;

/// Guard of one decomposed [`UdpBatchMut`].
pub(crate) struct BatchMutGuard<B: UdpBatchMut>(BatchMutRawGuard<B>);

impl<B: UdpBatchMut> BatchMutGuard<B> {
  /// Arms the guard around one un-restored token.
  #[inline]
  pub(crate) fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_batch_mut::<B> as fn(B::Raw)))
  }

  /// Rebuilds the batch and disarms the guard.
  #[inline]
  pub(crate) fn restore(self) -> B {
    rebuild_batch_mut(self.0.disarm())
  }
}
