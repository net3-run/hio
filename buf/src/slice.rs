//! Compact owned view of a byte range inside a larger buffer.
//!
//! Offsets are stored as `u32`, so a slice costs eight bytes less than the same
//! view built from two `usize` fields, and slicing again allocates nothing.

use alloc::vec::Vec;
use core::{
  mem::MaybeUninit,
  ops::{Bound, Range, RangeBounds},
};

use hio_trait::{IoBuf, IoBufMut, SetLen, assert_size};

use crate::BufError;

/// Owned view of `start..end` inside `buf`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Slice<B> {
  /// Owner of the whole allocation.
  buf: B,
  /// First visible byte, absolute in `buf`.
  start: u32,
  /// End of the visible span, absolute in `buf`.
  end: u32,
}

// The `Vec` owner plus two `u32` offsets: 32 bytes on a 64-bit target and 20 on a
// 32-bit one.
#[cfg(target_pointer_width = "64")]
assert_size!(Slice<Vec<u8>>, 32);
#[cfg(not(target_pointer_width = "64"))]
assert_size!(Slice<Vec<u8>> <= 20);

/// Resolves `range` into `start..end` with `start <= start_max` and
/// `end <= end_max`.
///
/// Returns `None` when an excluded or included bound at `usize::MAX` has no
/// representable successor, the span is unordered, or a limit is exceeded; the
/// request is rejected instead of saturating to a silently shorter span. The
/// caller styles the failure itself, so the resolution semantics live in
/// exactly one place for the `Result` and the `assert` wrapper.
pub(crate) fn range_resolve(
  start_bound: Bound<&usize>,
  end_bound: Bound<&usize>,
  start_max: usize,
  end_max: usize,
) -> Option<Range<usize>> {
  let start = match start_bound {
    Bound::Included(&start) => start,
    // An excluded bound at `usize::MAX` has no representable successor.
    Bound::Excluded(&start) => start.checked_add(1)?,
    Bound::Unbounded => 0,
  };
  let end = match end_bound {
    Bound::Included(&end) => end.checked_add(1)?,
    Bound::Excluded(&end) => end,
    Bound::Unbounded => end_max,
  };
  if start > start_max || start > end || end > end_max {
    return None;
  }
  Some(start..end)
}

/// Resolves `range` so that `start <= start_max` and `end <= end_max`.
fn bound_resolve(
  range: impl RangeBounds<usize>,
  start_max: usize,
  end_max: usize,
) -> Result<Range<usize>, BufError> {
  range_resolve(range.start_bound(), range.end_bound(), start_max, end_max).ok_or_else(|| {
    // Rebuild the span for the report. A bound without a successor saturates
    // here, which is safe: the core already rejected the request.
    let start = match range.start_bound() {
      Bound::Included(&start) => start,
      Bound::Excluded(&start) => start.saturating_add(1),
      Bound::Unbounded => 0,
    };
    let end = match range.end_bound() {
      Bound::Included(&end) => end.saturating_add(1),
      Bound::Excluded(&end) => end,
      Bound::Unbounded => end_max,
    };
    let limit = if start > start_max {
      start_max
    } else {
      end_max
    };
    BufError::SliceOutOfBound { start, end, limit }
  })
}

impl<B> Slice<B> {
  /// Returns the underlying buffer, dropping the view.
  #[inline]
  pub fn into_inner(self) -> B {
    self.buf
  }

  /// Borrows the underlying buffer; this escapes the view.
  #[inline]
  pub fn as_inner(&self) -> &B {
    &self.buf
  }

  /// Mutably borrows the underlying buffer; this escapes the view.
  #[inline]
  pub fn as_inner_mut(&mut self) -> &mut B {
    &mut self.buf
  }

  /// First visible byte, absolute in the underlying buffer.
  #[inline]
  pub fn start(&self) -> usize {
    self.start as usize
  }

  /// End of the visible span, absolute in the underlying buffer.
  #[inline]
  pub fn end(&self) -> usize {
    self.end as usize
  }

  /// Visible span, absolute in the underlying buffer.
  #[inline]
  pub fn range(&self) -> Range<usize> {
    self.start as usize..self.end as usize
  }
}

impl<B: IoBuf> Slice<B> {
  /// Wraps `buf` and checks that `start..end` lies inside its initialized
  /// prefix.
  ///
  /// # Errors
  /// Returns [`BufError::SliceOutOfBound`] when the span exceeds the prefix, or
  /// [`BufError::CapOverflow`] when the end offset does not fit in `u32`.
  pub fn new(buf: B, start: usize, end: usize) -> Result<Self, BufError> {
    Self::new_keep(buf, start, end).map_err(|(err, _)| err)
  }

  /// Wraps `buf` and checks the span, handing `buf` back on failure so a caller
  /// that owns it never loses the allocation.
  ///
  /// # Errors
  /// Returns [`BufError::SliceOutOfBound`] when the span exceeds the prefix, or
  /// [`BufError::CapOverflow`] when the end offset does not fit in `u32`,
  /// together with the untouched buffer.
  pub(crate) fn new_keep(buf: B, start: usize, end: usize) -> Result<Self, (BufError, B)> {
    let limit = buf.buf_len();
    if end > u32::MAX as usize {
      return Err((BufError::CapOverflow { cap: end }, buf));
    }
    if start > end || end > limit {
      return Err((BufError::SliceOutOfBound { start, end, limit }, buf));
    }
    Ok(Self {
      buf,
      start: start as u32,
      end: end as u32,
    })
  }
}

impl<B: IoBufMut> Slice<B> {
  /// Wraps `buf` and checks that the start lies in the initialized prefix and
  /// the end inside the writable capacity.
  ///
  /// # Errors
  /// Returns [`BufError::SliceOutOfBound`] when the span is outside the prefix
  /// or the capacity, or [`BufError::CapOverflow`] when the end offset does not
  /// fit in `u32`.
  pub fn new_mut(buf: B, start: usize, end: usize) -> Result<Self, BufError> {
    Self::new_mut_keep(buf, start, end).map_err(|(err, _)| err)
  }

  /// Wraps `buf` and checks the writable span, handing `buf` back on failure so
  /// a caller that owns it never loses the allocation.
  ///
  /// # Errors
  /// Returns [`BufError::SliceOutOfBound`] when the span is outside the prefix
  /// or the capacity, or [`BufError::CapOverflow`] when the end offset does not
  /// fit in `u32`, together with the untouched buffer.
  pub(crate) fn new_mut_keep(buf: B, start: usize, end: usize) -> Result<Self, (BufError, B)> {
    let start_max = buf.buf_len();
    let end_max = buf.buf_cap();
    if end > u32::MAX as usize {
      return Err((BufError::CapOverflow { cap: end }, buf));
    }
    if start > start_max {
      return Err((
        BufError::SliceOutOfBound {
          start,
          end,
          limit: start_max,
        },
        buf,
      ));
    }
    if start > end || end > end_max {
      return Err((
        BufError::SliceOutOfBound {
          start,
          end,
          limit: end_max,
        },
        buf,
      ));
    }
    Ok(Self {
      buf,
      start: start as u32,
      end: end as u32,
    })
  }

  /// Visible span clamped to the capacity the owner has right now.
  ///
  /// [`Slice::as_inner_mut`] lets safe code shrink or replace the owner, so the
  /// stored end offset is not a capacity guarantee after the view was built.
  #[inline]
  fn cap_span(&self) -> Range<usize> {
    let cap = self.buf.buf_cap();
    let len = self.buf.buf_len().min(cap);
    let start = self.start as usize;
    if start > len {
      len..len
    } else {
      start..(self.end as usize).min(cap)
    }
  }
}

impl<B> Slice<Slice<B>> {
  /// Collapses two nested views into one view of the outermost buffer.
  ///
  /// Both offsets are clamped against the outer end so a replacement outer view
  /// made through [`Slice::as_inner_mut`] can never push the result outside it.
  #[inline]
  pub fn flatten(self) -> Slice<B> {
    let outer = self.buf;
    Slice {
      buf: outer.buf,
      start: outer.start.saturating_add(self.start).min(outer.end),
      end: outer.start.saturating_add(self.end).min(outer.end),
    }
  }
}

// SAFETY: `into_raw` shifts the buffer's own pointer to the visible start, the
// token keeps the whole allocation alive, and `from_raw` rebuilds exactly the
// same view from that token.
unsafe impl<B: IoBuf> IoBuf for Slice<B> {
  type Raw = (B::Raw, u32, u32);

  #[inline]
  fn as_init(&self) -> &[u8] {
    let init = self.buf.as_init();
    // The underlying prefix may have shrunk through `SetLen` since the view was
    // created, so both offsets are clamped to the bytes that are initialized now.
    let start = (self.start as usize).min(init.len());
    let end = (self.end as usize).min(init.len());
    &init[start..end]
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    // `as_inner_mut` may have replaced the owner by a shorter one, so both
    // offsets are clamped to the prefix that still exists.
    let limit = self.buf.buf_len();
    let start = (self.start as usize).min(limit);
    let end = (self.end as usize).min(limit);
    let visible = end - start;
    let Slice {
      buf,
      start: raw_start,
      end: raw_end,
    } = self;
    let (raw, head, _) = buf.into_raw();
    // SAFETY: `start` lies inside the initialized prefix `head` covers, and the
    // allocation does not move.
    let head = unsafe { head.add(start) };
    ((raw, raw_start, raw_end), head, visible)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    let (raw, start, end) = raw;
    Self {
      // SAFETY: the token came from one un-restored split call on the buffer.
      buf: unsafe { B::from_raw(raw) },
      start,
      end,
    }
  }
}

// SAFETY: the underlying buffer accepts any prefix length up to its capacity,
// and `start + len` stays within the view's own capacity.
unsafe impl<B: IoBufMut> SetLen for Slice<B> {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  ///
  /// A caller that shrank or replaced the owner below the visible start
  /// through [`Slice::as_inner_mut`] loses the extension path: the view can no
  /// longer publish an initialized prefix, so a non-zero length is rejected by
  /// the capacity assertion below in every build profile (the debug-only
  /// ownership assertion would fire second). A zero-length request stays the
  /// harmless no-op it already is.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    let span = self.cap_span();
    assert!(
      len <= span.end - span.start,
      "length exceeds slice capacity"
    );
    let start = self.start as usize;
    // A shrunk or replaced inner owner no longer reaches the visible start, so
    // extending it here would expose bytes no view ever initialized. The path
    // is declared, not repaired: debug builds trap, release builds ignore.
    debug_assert!(
      start <= self.buf.buf_len() || len == 0,
      "set_len cannot extend a slice whose owner no longer reaches its start"
    );
    if start > self.buf.buf_len() {
      return;
    }
    // SAFETY: `span.start + len` stays within the current capacity, and the
    // caller guarantees that the bytes below it are initialized.
    unsafe { self.buf.set_len(span.start + len) };
  }
}

// SAFETY: `as_uninit` exposes exactly the writable span of the view, and
// `into_raw_mut` shifts the buffer's own pointer to the visible start while the
// token keeps the whole allocation alive.
unsafe impl<B: IoBufMut> IoBufMut for Slice<B> {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    let span = self.cap_span();
    &mut self.buf.as_uninit()[span]
  }

  #[inline]
  fn buf_mut_ptr(&mut self) -> *mut u8 {
    let span = self.cap_span();
    // SAFETY: `span.start` lies within the inner buffer's writable capacity.
    unsafe { self.buf.buf_mut_ptr().add(span.start) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    let span = self.cap_span();
    span.end - span.start
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    // `as_inner_mut` may have replaced the owner by a smaller one, so `cap_span`
    // clamps the shift and the writable length to what still exists.
    let span = self.cap_span();
    let base = span.start;
    let cap = span.end - span.start;
    let (raw, head, _) = self.buf.into_raw_mut();
    // SAFETY: `base` lies inside the current capacity `head` covers, and the
    // allocation does not move.
    let head = unsafe { head.add(base) };
    ((raw, self.start, self.end), head, cap)
  }
}

/// Read-side slicing helpers for every [`IoBuf`].
pub trait IoBufExt: IoBuf + Sized {
  /// Slices this buffer without a second allocation.
  ///
  /// # Errors
  /// Returns [`BufError::SliceOutOfBound`] when `range` exceeds the initialized
  /// prefix, or [`BufError::CapOverflow`] when the end offset does not fit in
  /// `u32`.
  fn try_slice(self, range: impl RangeBounds<usize>) -> Result<Slice<Self>, BufError> {
    let limit = self.buf_len();
    let span = bound_resolve(range, limit, limit)?;
    Slice::new(self, span.start, span.end)
  }

  /// Slices this buffer.
  ///
  /// # Panics
  /// Panics when `range` exceeds the initialized prefix or the end offset does
  /// not fit in `u32`; use [`IoBufExt::try_slice`] to handle a bad range.
  fn slice(self, range: impl RangeBounds<usize>) -> Slice<Self> {
    self.try_slice(range).expect("slice range out of bounds")
  }
}

impl<B: IoBuf> IoBufExt for B {}

/// Write-side slicing helpers for every [`IoBufMut`].
pub trait IoBufMutExt: IoBufMut + Sized {
  /// Slices this buffer over its writable capacity without a second allocation.
  ///
  /// # Errors
  /// Returns [`BufError::SliceOutOfBound`] when the start exceeds the
  /// initialized prefix or the end exceeds the writable capacity, or
  /// [`BufError::CapOverflow`] when the end offset does not fit in `u32`.
  fn try_slice_mut(self, range: impl RangeBounds<usize>) -> Result<Slice<Self>, BufError> {
    let start_max = self.buf_len();
    let end_max = self.buf_cap();
    let span = bound_resolve(range, start_max, end_max)?;
    Slice::new_mut(self, span.start, span.end)
  }

  /// Slices this buffer over its writable capacity.
  ///
  /// # Panics
  /// Panics when the span is outside the prefix or the capacity, or the end
  /// offset does not fit in `u32`; use [`IoBufMutExt::try_slice_mut`] to handle
  /// a bad range.
  fn slice_mut(self, range: impl RangeBounds<usize>) -> Slice<Self> {
    self
      .try_slice_mut(range)
      .expect("slice range out of bounds")
  }
}

impl<B: IoBufMut> IoBufMutExt for B {}
