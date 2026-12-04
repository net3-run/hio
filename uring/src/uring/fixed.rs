//! Driver fixed-buffer registration and its zero-copy send lookup.
//!
//! The registered table pins the buffers once so a repeated fixed transfer or a
//! zero-copy send pays no per-page pinning; the range table answers whether a
//! payload lies wholly inside one registered slot.

use super::*;

/// Largest fixed-buffer table the kernel accepts, `IORING_MAX_FIXEDBUFS`.
const FIXED_BUF_MAX: usize = 1 << 15;

/// Message returned when no buffer was offered for registration.
const TXT_FIXED_BUF_EMPTY: &str = "the fixed buffer list is empty";

/// Message returned when a buffer entry could not be registered.
const TXT_FIXED_BUF_ENTRY: &str = "a fixed buffer needs a non-null address and a non-zero length";

/// Message returned when the list exceeds the kernel fixed-buffer table size.
const TXT_FIXED_BUF_CNT: &str = "the fixed buffer list exceeds the kernel table size";

/// Message returned when fixed buffers are already registered.
const TXT_FIXED_BUF_DUP: &str = "fixed buffers are already registered";
impl UringDriver {
  /// Registers `buf_li` as the fixed-buffer table of this loop.
  ///
  /// Slot `idx` of the registered table backs `buf_index = idx` of the file
  /// fixed-buffer calls and of a zero-copy send whose payload lies inside the
  /// slot, so a repeated transfer pays no per-page pinning.
  ///
  /// # Safety
  ///
  /// Every buffer in `buf_li` must stay valid, and neither be freed nor
  /// reallocated, until [`Self::unregister_buf_li`] returns or the driver is
  /// dropped. The kernel also writes through the readable buffers while a
  /// fixed read is in flight.
  pub unsafe fn register_buf_li(&self, buf_li: &[IoSliceRaw]) -> IoResult<()> {
    if buf_li.is_empty() {
      return Err(fixed_buf_invalid(TXT_FIXED_BUF_EMPTY));
    }
    if buf_li.len() > FIXED_BUF_MAX {
      return Err(fixed_buf_invalid(TXT_FIXED_BUF_CNT));
    }
    if buf_li
      .iter()
      .any(|entry| entry.ptr.is_null() || entry.len == 0)
    {
      return Err(fixed_buf_invalid(TXT_FIXED_BUF_ENTRY));
    }
    let mut inner = self.inner.borrow_mut();
    if inner.fixed_buf_registered {
      return Err(fixed_buf_invalid(TXT_FIXED_BUF_DUP));
    }
    // SAFETY: the caller keeps every address in `buf_li` valid for the whole
    // registration, and `IoSliceRaw` has the kernel `iovec` layout pinned by
    // the size and alignment assertions.
    inner
      .ring
      .register_buf_li(buf_li.as_ptr().cast::<libc::iovec>(), buf_li.len() as u32)?;
    inner.fixed_buf_registered = true;
    inner.fixed_buf_range_li = buf_li
      .iter()
      .map(|entry| {
        let start = entry.ptr.addr() as u64;
        (start, start.saturating_add(entry.len as u64))
      })
      .collect();
    Ok(())
  }

  /// Drops the fixed-buffer registration of this loop.
  ///
  /// The buffers are only unpinned, so no transfer may still reference them.
  /// Calling this on a loop without a registration is a no-op.
  pub fn unregister_buf_li(&self) -> IoResult<()> {
    let mut inner = self.inner.borrow_mut();
    if !inner.fixed_buf_registered {
      return Ok(());
    }
    inner.ring.unregister_buf_li()?;
    inner.fixed_buf_registered = false;
    inner.fixed_buf_range_li.clear();
    Ok(())
  }

  /// Registered slot whose range contains `[ptr, ptr + len)`.
  ///
  /// A fixed transfer uses the fixed form only when the whole payload lies in
  /// one registered slot; a payload spanning slots keeps the plain form.
  #[cfg(any(feature = "fs", feature = "tcp"))]
  #[inline]
  pub(crate) fn fixed_buf_index(&self, ptr: *const u8, len: usize) -> Option<u16> {
    if len == 0 {
      return None;
    }
    let inner = self.inner.borrow();
    if !inner.fixed_buf_registered {
      return None;
    }
    let start = ptr.addr() as u64;
    let end = start.saturating_add(len as u64);
    inner
      .fixed_buf_range_li
      .iter()
      .position(|&(lo, hi)| start >= lo && end <= hi)
      .and_then(|idx| u16::try_from(idx).ok())
  }

  /// Registered slot whose range contains `[ptr, ptr + len)`.
  ///
  /// A zero-copy send uses the fixed form only when the whole payload lies in
  /// one registered slot; a payload spanning slots keeps the plain form.
  #[cfg(feature = "tcp")]
  #[inline]
  pub(crate) fn send_buf_index(&self, ptr: *const u8, len: usize) -> Option<u16> {
    self.fixed_buf_index(ptr, len)
  }
}

/// Builds an invalid-input error of the fixed-buffer API.
#[cold]
fn fixed_buf_invalid(text: &'static str) -> IoError {
  IoError::invalid_input(text)
}
