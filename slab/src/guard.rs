//! Restore guard for a raw value that must be handed back exactly once.
//!
//! A backend that decomposes an owner into a raw token hands the token to an
//! operation and rebuilds the owner on completion. If the future is cancelled
//! the rebuild never runs, so the token would leak its allocation. This guard
//! runs the rebuild from its own drop unless the caller explicitly disarms it.

use hio_trait::{IoBuf, IoVecBuf, IoVecBufMut, UdpBatch, UdpBatchMut};

/// Holds one raw value and restores it on drop unless disarmed.
///
/// `R` is the token a `split`/`into_raw` call produced and `F` rebuilds the
/// original owner from it. The guard is safe code on purpose: a backend only
/// names the reconstruction function, and the token is always released exactly
/// once whether the operation completes or its future is dropped.
pub struct RawGuard<R, F: FnOnce(R)> {
  /// Token waiting for its single restore, or `None` once handed back.
  raw: Option<R>,
  /// Rebuild callback, or `None` after a disarm.
  restore: Option<F>,
}

impl<R, F: FnOnce(R)> RawGuard<R, F> {
  /// Arms the guard around one un-restored token.
  #[inline]
  pub const fn new(raw: R, restore: F) -> Self {
    Self {
      raw: Some(raw),
      restore: Some(restore),
    }
  }

  /// Borrows the token without restoring it.
  ///
  /// A caller uses this to read a field of the token, such as the address of a
  /// split buffer, while the guard still owns it.
  #[inline]
  pub fn raw(&self) -> &R {
    match &self.raw {
      Some(raw) => raw,
      None => unreachable!("a restored guard holds no token"),
    }
  }

  /// Mutably borrows the token without restoring it.
  #[inline]
  pub fn raw_mut(&mut self) -> &mut R {
    match &mut self.raw {
      Some(raw) => raw,
      None => unreachable!("a restored guard holds no token"),
    }
  }

  /// Hands the token back to the caller and disarms the guard.
  #[inline]
  pub fn disarm(mut self) -> R {
    self.restore = None;
    match self.raw.take() {
      Some(raw) => raw,
      None => unreachable!("a restored guard holds no token"),
    }
  }
}

impl<R, F: FnOnce(R)> Drop for RawGuard<R, F> {
  fn drop(&mut self) {
    if let (Some(raw), Some(restore)) = (self.raw.take(), self.restore.take()) {
      restore(raw);
    }
  }
}

/// Restore guard for one buffer decomposed into its raw token.
///
/// Some raw tokens, such as `Vec<u8>`'s pointer parts, carry no destructor, so
/// an un-restored token dropped on cancellation or teardown would leak. This
/// wrapper names the buffer type once and rebuilds it on drop or on the
/// explicit [`Self::into_buf`] call, so every backend releases it exactly once.
pub struct BufRawGuard<B: IoBuf>(RawGuard<<B as IoBuf>::Raw, BufRestore<B>>);

/// Restore callback of one un-restored buffer token.
type BufRestore<B> = fn(<B as IoBuf>::Raw);

impl<B: IoBuf> BufRawGuard<B> {
  /// Wraps an un-restored token produced by `into_raw` or `into_raw_mut`.
  ///
  /// # Safety
  ///
  /// `raw` must come from one [`IoBuf::into_raw`] or
  /// [`hio_trait::IoBufMut::into_raw_mut`] call on an `B` that has not been
  /// restored, and no other owner may free or write to that allocation. An
  /// arbitrary token would make the drop rebuild and release memory the caller
  /// never owned.
  #[inline]
  pub unsafe fn new(raw: B::Raw) -> Self {
    Self(RawGuard::new(raw, drop_buf_raw::<B>))
  }

  /// Rebuilds the owned buffer without running the drop guard.
  ///
  /// # Safety
  ///
  /// The inner token must come from one matching split call and must not have
  /// been restored yet.
  #[inline]
  pub unsafe fn into_buf(self) -> B {
    // SAFETY: forwarded from this method's contract; the token is un-restored.
    unsafe { B::from_raw(self.0.disarm()) }
  }
}

/// Rebuilds and drops one un-restored buffer token.
fn drop_buf_raw<B: IoBuf>(raw: B::Raw) {
  // SAFETY: the guard restores a token produced by one un-restored split call.
  drop(unsafe { B::from_raw(raw) });
}

/// Generates a typed raw restore guard wrapping [`RawGuard`].
macro_rules! raw_guard_kind {
  (
    $(#[$meta:meta])*
    pub struct $name:ident<$trait:ident, $restore_fn:ident, $drop_fn:ident, $from_raw:ident>,
    $new_doc:expr,
    $restore_doc:expr
  ) => {
    $(#[$meta])*
    pub struct $name<B: $trait>(RawGuard<<B as $trait>::Raw, fn(<B as $trait>::Raw)>);

    impl<B: $trait> $name<B> {
      #[doc = $new_doc]
      #[inline]
      pub unsafe fn new(raw: B::Raw) -> Self {
        Self(RawGuard::new(raw, $drop_fn::<B> as fn(B::Raw)))
      }

      #[doc = $restore_doc]
      #[inline]
      pub unsafe fn $restore_fn(self) -> B {
        // SAFETY: forwarded from this method's contract; the token is un-restored.
        unsafe { B::$from_raw(self.0.disarm()) }
      }
    }

    /// Rebuilds and drops one un-restored token on orphan cleanup.
    fn $drop_fn<B: $trait>(raw: B::Raw) {
      // SAFETY: the guard restores a token produced by one un-restored split call.
      drop(unsafe { B::$from_raw(raw) });
    }
  };
}

raw_guard_kind!(
  /// Restore guard for one scatter/gather readable vector decomposed into its raw token.
  pub struct VecRawGuard<IoVecBuf, into_vec, drop_vec_raw, from_raw>,
  "Wraps an un-restored token produced by `IoVecBuf::into_raw_vec`.\n\n# Safety\n\n`raw` must come from one `into_raw_vec` call on `B` that has not been restored yet.",
  "Rebuilds the owned vector without running the drop guard.\n\n# Safety\n\nThe inner token must come from one matching split call and must not have been restored yet."
);

raw_guard_kind!(
  /// Restore guard for one scatter/gather writable vector decomposed into its raw token.
  pub struct VecMutRawGuard<IoVecBufMut, into_vec, drop_vec_mut_raw, from_raw>,
  "Wraps an un-restored token produced by `IoVecBufMut::into_raw_mut_vec`.\n\n# Safety\n\n`raw` must come from one `into_raw_mut_vec` call on `B` that has not been restored yet.",
  "Rebuilds the owned vector without running the drop guard.\n\n# Safety\n\nThe inner token must come from one matching split call and must not have been restored yet."
);

raw_guard_kind!(
  /// Restore guard for one send datagram batch decomposed into its raw token.
  pub struct BatchRawGuard<UdpBatch, into_batch, drop_batch_raw, from_raw_batch>,
  "Wraps an un-restored token produced by `UdpBatch::into_raw_batch`.\n\n# Safety\n\n`raw` must come from one `into_raw_batch` call on `B` that has not been restored yet.",
  "Rebuilds the owned batch without running the drop guard.\n\n# Safety\n\nThe inner token must come from one matching split call and must not have been restored yet."
);

raw_guard_kind!(
  /// Restore guard for one receive datagram batch decomposed into its raw token.
  pub struct BatchMutRawGuard<UdpBatchMut, into_batch, drop_batch_mut_raw, from_raw_mut_batch>,
  "Wraps an un-restored token produced by `UdpBatchMut::into_raw_mut_batch`.\n\n# Safety\n\n`raw` must come from one `into_raw_mut_batch` call on `B` that has not been restored yet.",
  "Rebuilds the owned batch without running the drop guard.\n\n# Safety\n\nThe inner token must come from one matching split call and must not have been restored yet."
);
