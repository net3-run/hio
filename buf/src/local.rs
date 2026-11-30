//! Non-atomic local buffers for a thread-per-core runtime.
//!
//! [`LocalBuf`] and [`LocalBufMut`] count their owners with a plain
//! [`Cell<u32>`], so clone, slice, split and drop execute one integer increment
//! or decrement instead of a locked atomic instruction. Both types are pinned
//! to one core through `PhantomData<*mut ()>`, which keeps the non-atomic count
//! sound.
//!
//! A short payload of at most [`INLINE_CAP`] bytes lives inside the value and
//! allocates nothing. A larger payload usually lives in a shared block whose
//! header carries the owner count. [`LocalBufMut`] starts alone, though: its
//! first allocation is a bare block of exactly the requested size, with no
//! header, so a 4 KiB request lands in the 4 KiB allocator size class. Freezing
//! such a block wraps it in a header, and splitting it shares that header with
//! the frozen view.

use alloc::{
  alloc::{Layout, alloc, dealloc, handle_alloc_error},
  boxed::Box,
  vec::Vec,
};
use core::{
  cell::Cell,
  fmt::{self, Debug, Formatter},
  hash::{Hash, Hasher},
  marker::PhantomData,
  mem::{MaybeUninit, align_of, forget, offset_of, replace, size_of, take},
  ops::{Deref, DerefMut, Range, RangeBounds},
  ptr::{self, NonNull, copy_nonoverlapping},
  slice::{from_raw_parts, from_raw_parts_mut},
};

use hio_trait::{IoBuf, IoBufMut, SetLen, assert_align, assert_size};

use crate::{BufError, slice::range_resolve};

/// Largest payload stored inside a [`LocalBuf`] without an allocation.
const INLINE_CAP: usize = 23;

/// Smallest block a grow allocates, so a short append does not allocate twice.
const GROW_MIN: usize = 64;

/// Capacity that marks a detached header in its [`RcShared`] field.
///
/// A plain block reports its real payload capacity and a pooled block reports
/// its size class, so this value identifies a header whose block lives in a
/// separate exact-size allocation.
const DETACHED_CAP: u32 = u32::MAX;

/// Custom release callback installed by a pooled owner.
type DropFn = unsafe fn(NonNull<RcShared>);

/// Header and payload of one shared allocation.
type SharedBlock = (NonNull<RcShared>, NonNull<u8>);

/// Base, whole capacity and detachment state of a solely owned block.
type UniqueBlock = (NonNull<u8>, usize, bool);

/// Header prefixed to every shared allocation.
///
/// The header and the payload form one allocation, so a last-owner drop frees
/// both with a single deallocation. `drop_fn` is `None` for the contiguous
/// block this module allocates; a pooled owner may install a callback that
/// returns the block to its own cache instead.
#[repr(C)]
pub(crate) struct RcShared {
  /// Number of live owners.
  ref_cnt: Cell<u32>,
  /// Payload capacity in bytes, excluding the header.
  ///
  /// Only meaningful with a `None` release callback: a custom owner may read
  /// its payload from somewhere other than the bytes after the header.
  cap: u32,
  /// Custom release callback, or `None` for a plain deallocation.
  drop_fn: Option<DropFn>,
}

// Two 32-bit counts plus the release callback, which is one pointer wide.
#[cfg(target_pointer_width = "64")]
assert_size!(RcShared, 16);
#[cfg(target_pointer_width = "64")]
assert_align!(RcShared, 8);
#[cfg(not(target_pointer_width = "64"))]
assert_size!(RcShared, 12);
#[cfg(not(target_pointer_width = "64"))]
assert_align!(RcShared, 4);

/// Header boxed around a block whose payload the header does not own directly.
///
/// The views point into `base`, a bare allocation of `raw_cap` bytes, so the
/// block keeps its exact-size layout instead of growing by one header. `head`
/// stays the first field, which lets the reference count helpers and
/// [`crate::pool`] treat any header as an [`RcShared`] at offset zero.
#[repr(C)]
struct DetachedShared {
  /// Reference count and release callback seen by every view.
  head: RcShared,
  /// Start of the allocation every view points into.
  base: NonNull<u8>,
  /// Bytes of that allocation.
  raw_cap: usize,
}

const _: () = assert!(offset_of!(DetachedShared, head) == 0);

impl RcShared {
  /// Builds a header for a block whose release a custom owner drives.
  ///
  /// The returned value starts with one owner, so the creator hands that handle
  /// straight to the value that views the block. `cap` is reported to callers
  /// but never drives the payload base, because the custom owner keeps the
  /// data elsewhere.
  #[inline]
  pub(crate) const fn new_custom(cap: u32, drop_fn: DropFn) -> Self {
    Self {
      ref_cnt: Cell::new(1),
      cap,
      drop_fn: Some(drop_fn),
    }
  }
}

/// Allocates one `[RcShared | cap]` block and returns its header and payload.
///
/// `cap` must be positive; the payload base lies immediately after the header.
#[inline]
fn alloc_shared(cap: usize) -> Result<SharedBlock, BufError> {
  debug_assert!(cap > 0, "a shared block requires a positive capacity");
  if cap > u32::MAX as usize {
    return Err(BufError::CapOverflow { cap });
  }
  let head = size_of::<RcShared>();
  let Some(size) = head.checked_add(cap) else {
    return Err(BufError::CapOverflow { cap });
  };
  let Ok(layout) = Layout::from_size_align(size, align_of::<RcShared>()) else {
    return Err(BufError::CapOverflow { cap });
  };
  // SAFETY: `layout` has a non-zero size because `cap > 0`.
  let raw = unsafe { alloc(layout) };
  let Some(shared_nn) = NonNull::new(raw) else {
    handle_alloc_error(layout);
  };
  // `NonNull::cast` retypes the 8-byte-aligned allocation without the
  // alignment-raising `*mut u8` cast the allocator would otherwise need.
  let shared = shared_nn.cast::<RcShared>();
  // SAFETY: the block is at least `size_of::<RcShared>()` bytes and this is the
  // only owner, so the header can be initialized in place.
  unsafe {
    shared.write(RcShared {
      ref_cnt: Cell::new(1),
      cap: cap as u32,
      drop_fn: None,
    });
  }
  // SAFETY: the header occupies the first `head` bytes of the same allocation,
  // so the payload base stays inside it.
  let data = unsafe { shared.cast::<u8>().add(head) };
  Ok((shared, data))
}

/// Allocates one bare block of exactly `cap` bytes and no header.
///
/// # Errors
/// Returns [`BufError::CapOverflow`] when the capacity cannot be represented.
#[inline]
fn alloc_headless(cap: usize) -> Result<(NonNull<u8>, usize), BufError> {
  debug_assert!(cap > 0, "a headless block requires a positive capacity");
  if cap > u32::MAX as usize {
    return Err(BufError::CapOverflow { cap });
  }
  let Ok(layout) = Layout::from_size_align(cap, 1) else {
    return Err(BufError::CapOverflow { cap });
  };
  // SAFETY: `layout` has a non-zero size because `cap > 0`.
  let raw = unsafe { alloc(layout) };
  let Some(ptr) = NonNull::new(raw) else {
    handle_alloc_error(layout);
  };
  Ok((ptr, cap))
}

/// Releases one bare block from [`alloc_headless`].
///
/// # Safety
///
/// `base` must come from one [`alloc_headless`] call with the same `raw_cap`,
/// and no owner may reach it afterwards.
#[inline]
unsafe fn free_headless(base: NonNull<u8>, raw_cap: usize) {
  // SAFETY: the caller owns one allocation of exactly this layout.
  let layout = unsafe { Layout::from_size_align_unchecked(raw_cap, 1) };
  // SAFETY: the layout matches the allocation and the last owner is gone.
  unsafe { dealloc(base.as_ptr(), layout) };
}

/// Boxes a detached header for an existing bare block.
///
/// The returned header starts with one owner, which the caller hands to the
/// value that first views the block.
#[inline]
fn detached_shared(base: NonNull<u8>, raw_cap: usize) -> NonNull<RcShared> {
  debug_assert!(raw_cap > 0, "a detached block holds a payload");
  let boxed = Box::new(DetachedShared {
    // The capacity field tags the header type, because no size class reports
    // this value; the real size lives in `raw_cap`.
    head: RcShared::new_custom(DETACHED_CAP, drop_detached),
    base,
    raw_cap,
  });
  let raw = Box::into_raw(boxed);
  // SAFETY: `Box::into_raw` never returns null and `head` sits at offset zero.
  unsafe { NonNull::new_unchecked(raw) }.cast::<RcShared>()
}

/// Releases the last owner of a detached block: the header box and the block.
///
/// # Safety
///
/// `shared` must come from one [`detached_shared`] call and be its last owner.
unsafe fn drop_detached(shared: NonNull<RcShared>) {
  // SAFETY: the header is the first field of the box `detached_shared` leaked,
  // and this is its last owner.
  let boxed = unsafe { Box::from_raw(shared.cast::<DetachedShared>().as_ptr()) };
  let (base, raw_cap) = (boxed.base, boxed.raw_cap);
  drop(boxed);
  // SAFETY: the box owned one exact-size block at `base`, and its owner is gone.
  unsafe { free_headless(base, raw_cap) };
}

/// Base, whole capacity and detachment of a block this value alone owns.
///
/// Returns `None` while another owner holds a handle, or when a pooled owner
/// reclaims the block instead of the allocator, so neither case may hand the
/// bytes past the visible range back to the caller.
#[inline]
fn unique_block(shared: NonNull<RcShared>) -> Option<UniqueBlock> {
  // SAFETY: the caller owns one live handle, so the header is initialized.
  let head = unsafe { shared.as_ref() };
  if head.ref_cnt.get() != 1 {
    return None;
  }
  match head.drop_fn {
    // SAFETY: a plain block keeps its payload right after the header.
    None => Some((
      unsafe { shared.cast::<u8>().add(size_of::<RcShared>()) },
      head.cap as usize,
      false,
    )),
    Some(_) if head.cap == DETACHED_CAP => {
      // SAFETY: a detached header is the first field of a live `DetachedShared`.
      let detached = unsafe { &*shared.cast::<DetachedShared>().as_ptr() };
      Some((detached.base, detached.raw_cap, true))
    }
    Some(_) => None,
  }
}

/// Builds a value over a block that a custom owner keeps alive.
///
/// # Safety
///
/// `shared` must point at a live header whose reference count already accounts
/// for the returned value, and `ptr..ptr + len` must lie inside its payload and
/// stay initialized while the value lives.
pub(crate) unsafe fn from_custom_shared(
  ptr: NonNull<u8>,
  len: usize,
  shared: NonNull<RcShared>,
) -> LocalBuf {
  LocalBuf::shared(ptr, len, shared)
}

/// Adds one owner to the shared block.
#[inline]
pub(crate) fn inc_ref(shared: NonNull<RcShared>) {
  // SAFETY: the caller owns one live handle, so the header is initialized.
  let head = unsafe { shared.as_ref() };
  let next = head
    .ref_cnt
    .get()
    .checked_add(1)
    .expect("reference count overflows u32");
  head.ref_cnt.set(next);
}

/// Releases a plain block to the allocator.
///
/// # Safety
///
/// `shared` must address a live header of a plain block from [`alloc_shared`]
/// whose payload capacity is `cap`, and no other owner may remain.
unsafe fn free_plain(shared: NonNull<RcShared>, cap: usize) {
  let size = size_of::<RcShared>() + cap;
  // SAFETY: `alloc_shared` allocated exactly this layout, and `cap` never
  // changed since.
  let layout = unsafe { Layout::from_size_align_unchecked(size, align_of::<RcShared>()) };
  // SAFETY: the last handle is gone, so nobody else refers to the block, and
  // the layout matches the allocation.
  unsafe { dealloc(shared.as_ptr().cast::<u8>(), layout) };
}

/// Removes one owner and releases the block when the count reaches zero.
///
/// # Safety
///
/// The caller must own exactly one live handle to `shared`.
#[inline]
pub(crate) unsafe fn dec_ref(shared: NonNull<RcShared>) {
  // SAFETY: the caller owns one live handle, so the header is initialized. Only
  // the count is touched here; the release path reads the remaining fields.
  let cnt = unsafe { shared.as_ref().ref_cnt.get() };
  debug_assert!(cnt > 0, "reference count underflows");
  if cnt > 1 {
    // SAFETY: the handle stays alive, so the header is still initialized.
    unsafe { shared.as_ref().ref_cnt.set(cnt - 1) };
    return;
  }
  // SAFETY: the caller owns the last handle, so the release takes it over.
  unsafe { drop_last_shared(shared) };
}

/// Releases the last owner of a shared block.
///
/// Kept out of line so the hot decrement path never loads `drop_fn` or `cap`.
///
/// # Safety
///
/// The caller must own the only live handle to `shared`, whose count is one.
#[cold]
#[inline(never)]
unsafe fn drop_last_shared(shared: NonNull<RcShared>) {
  // SAFETY: the caller owns the last handle, so the header is initialized and
  // the caller is its sole owner.
  let (drop_fn, cap) = unsafe {
    let head = shared.as_ref();
    (head.drop_fn, head.cap as usize)
  };
  if let Some(func) = drop_fn {
    // SAFETY: the callback was installed by the constructor that produced this
    // header and now owns the whole block.
    unsafe { func(shared) };
    return;
  }
  // SAFETY: the header is plain and this is its last handle.
  unsafe { free_plain(shared, cap) };
}

/// Resolves `range` against a buffer of `len` visible bytes.
fn span_resolve(range: impl RangeBounds<usize>, len: usize) -> Range<usize> {
  // The shared core rejects a bound past the end or without a representable
  // successor instead of saturating to a silently shorter span.
  range_resolve(range.start_bound(), range.end_bound(), len, len)
    .expect("slice range out of bounds")
}

/// Storage strategy of a [`LocalBuf`].
enum LocalRepr {
  /// Payload stored in the value itself.
  Inline {
    /// Visible byte count, at most [`INLINE_CAP`].
    len: u8,
    /// Inline payload storage.
    data: [u8; INLINE_CAP],
  },
  /// Borrowed static payload; cloning and slicing allocate nothing.
  Static(&'static [u8]),
  /// View into a shared `[RcShared | data]` block.
  Shared {
    /// First visible byte.
    ptr: NonNull<u8>,
    /// Visible byte count.
    len: usize,
    /// Header of the block `ptr` lies in.
    shared: NonNull<RcShared>,
  },
}

/// Immutable, cheaply cloneable buffer with a non-atomic owner count.
///
/// The value never crosses a core boundary; `PhantomData<*mut ()>` states that
/// intent explicitly, which makes the [`Cell`] count sound.
pub struct LocalBuf {
  /// Storage strategy.
  repr: LocalRepr,
  /// Marks the value as neither `Send` nor `Sync`.
  _not_send: PhantomData<*mut ()>,
}

assert_size!(LocalBuf <= 32);

impl LocalBuf {
  /// Creates an empty buffer that allocates nothing.
  #[inline]
  pub const fn new() -> Self {
    Self {
      repr: LocalRepr::Inline {
        len: 0,
        data: [0; INLINE_CAP],
      },
      _not_send: PhantomData,
    }
  }

  /// Wraps a static payload without copying it.
  #[inline]
  pub const fn from_static(src: &'static [u8]) -> Self {
    Self {
      repr: LocalRepr::Static(src),
      _not_send: PhantomData,
    }
  }

  /// Builds a buffer from a short payload, or copies it into a shared block.
  ///
  /// # Panics
  /// Panics when the payload is larger than the addressable shared capacity.
  pub fn copy_from_slice(src: &[u8]) -> Self {
    if src.len() <= INLINE_CAP {
      let mut data = [0u8; INLINE_CAP];
      data[..src.len()].copy_from_slice(src);
      Self {
        repr: LocalRepr::Inline {
          len: src.len() as u8,
          data,
        },
        _not_send: PhantomData,
      }
    } else {
      Self::copy_into_shared(src)
    }
  }

  /// Takes ownership of a vector, storing short payloads inline.
  ///
  /// A payload larger than `INLINE_CAP` adopts the vector's heap allocation
  /// without copying, so [`LocalBuf::try_into_mut`] recovers a writable buffer
  /// that still owns the same address. An inline-sized, empty or oversized
  /// vector is copied instead, and the vector releases its own allocation.
  pub fn from_vec(mut src: Vec<u8>) -> Self {
    let len = src.len();
    let cap = src.capacity();
    if len <= INLINE_CAP || cap == 0 || cap > u32::MAX as usize {
      return Self::copy_from_slice(&src);
    }
    let base = src.as_mut_ptr();
    // The adopted block now belongs to the returned value; dropping the vector
    // here would release it.
    forget(src);
    // SAFETY: a vector with a positive capacity never holds a null pointer.
    let base = unsafe { NonNull::new_unchecked(base) };
    Self::detached(base, len, base, cap)
  }

  /// Builds a shared block from `src`, which must be non-empty.
  fn copy_into_shared(src: &[u8]) -> Self {
    debug_assert!(!src.is_empty(), "a shared block requires a payload");
    let (shared, data) = alloc_shared(src.len()).expect("shared capacity overflows");
    // SAFETY: the fresh block holds `src.len()` writable bytes at `data`, and a
    // zero length touches no byte.
    unsafe { copy_nonoverlapping(src.as_ptr(), data.as_ptr(), src.len()) };
    Self::shared(data, src.len(), shared)
  }

  /// Builds a value viewing `len` bytes at `ptr` inside `shared`.
  #[inline]
  fn shared(ptr: NonNull<u8>, len: usize, shared: NonNull<RcShared>) -> Self {
    Self {
      repr: LocalRepr::Shared { ptr, len, shared },
      _not_send: PhantomData,
    }
  }

  /// Builds a value viewing `len` bytes at `ptr` inside the bare block at `base`.
  ///
  /// The block is not copied: the fresh header takes ownership of it.
  #[inline]
  fn detached(ptr: NonNull<u8>, len: usize, base: NonNull<u8>, raw_cap: usize) -> Self {
    Self::shared(ptr, len, detached_shared(base, raw_cap))
  }

  /// Visible byte count.
  #[inline]
  pub fn len(&self) -> usize {
    match &self.repr {
      LocalRepr::Inline { len, .. } => *len as usize,
      LocalRepr::Static(src) => src.len(),
      LocalRepr::Shared { len, .. } => *len,
    }
  }

  /// Whether no byte is visible.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }

  /// Visible bytes.
  #[inline]
  pub fn as_slice(&self) -> &[u8] {
    match &self.repr {
      LocalRepr::Inline { len, data } => &data[..*len as usize],
      LocalRepr::Static(src) => src,
      LocalRepr::Shared { ptr, len, .. } => {
        // SAFETY: the shared block holds `len` initialized bytes at `ptr`, and
        // this value keeps the block alive.
        unsafe { from_raw_parts(ptr.as_ptr(), *len) }
      }
    }
  }

  /// Returns a view of `range`, sharing a static or heap block without a copy.
  ///
  /// # Panics
  /// Panics when `range` is out of bounds.
  #[inline]
  pub fn slice(&self, range: impl RangeBounds<usize>) -> Self {
    let span = span_resolve(range, self.len());
    if span.is_empty() {
      return Self::new();
    }
    match &self.repr {
      LocalRepr::Inline { data, .. } => Self::copy_from_slice(&data[span]),
      LocalRepr::Static(src) => {
        let whole: &'static [u8] = src;
        Self::from_static(&whole[span])
      }
      LocalRepr::Shared { ptr, shared, .. } => {
        inc_ref(*shared);
        // SAFETY: `span` lies inside the visible bytes, so the advanced pointer
        // stays inside the shared allocation.
        let head = unsafe { (*ptr).add(span.start) };
        Self::shared(head, span.len(), *shared)
      }
    }
  }

  /// Removes the first `at` bytes and returns them as a new buffer.
  ///
  /// # Panics
  /// Panics when `at` exceeds the visible length.
  pub fn split_to(&mut self, at: usize) -> Self {
    let total = self.len();
    assert!(at <= total, "split offset out of bounds");
    if at == 0 {
      return Self::new();
    }
    if at == total {
      return take(self);
    }
    match &mut self.repr {
      LocalRepr::Inline { len, data } => {
        let head = Self::copy_from_slice(&data[..at]);
        data.copy_within(at..total, 0);
        *len = (total - at) as u8;
        head
      }
      LocalRepr::Static(src) => {
        let whole: &'static [u8] = src;
        *src = &whole[at..];
        Self::from_static(&whole[..at])
      }
      LocalRepr::Shared { ptr, len, shared } => {
        let shared = *shared;
        inc_ref(shared);
        let head = Self::shared(*ptr, at, shared);
        // SAFETY: `at < total`, so the advanced pointer stays inside the block.
        *ptr = unsafe { (*ptr).add(at) };
        *len = total - at;
        head
      }
    }
  }

  /// Keeps the first `at` bytes and returns the rest as a new buffer.
  ///
  /// # Panics
  /// Panics when `at` exceeds the visible length.
  pub fn split_off(&mut self, at: usize) -> Self {
    let total = self.len();
    assert!(at <= total, "split offset out of bounds");
    if at == total {
      return Self::new();
    }
    if at == 0 {
      return take(self);
    }
    match &mut self.repr {
      LocalRepr::Inline { len, data } => {
        let tail = Self::copy_from_slice(&data[at..total]);
        *len = at as u8;
        tail
      }
      LocalRepr::Static(src) => {
        let whole: &'static [u8] = src;
        *src = &whole[..at];
        Self::from_static(&whole[at..])
      }
      LocalRepr::Shared { ptr, len, shared } => {
        let shared = *shared;
        inc_ref(shared);
        // SAFETY: `at < total`, so the advanced pointer stays inside the block.
        let tail_ptr = unsafe { (*ptr).add(at) };
        let tail = Self::shared(tail_ptr, total - at, shared);
        *len = at;
        tail
      }
    }
  }

  /// Recovers a writable buffer when this is the only owner of a shared block.
  ///
  /// Returns the original value when the payload is inline, static, owned by a
  /// pool, or still shared. On success the whole remaining capacity becomes
  /// writable again, and an empty view reclaims the front bytes it no longer
  /// needs. The recovered buffer keeps the shared header of a detached block,
  /// so the block keeps its exact-size allocation and the header is released
  /// with the last owner.
  pub fn try_into_mut(mut self) -> Result<LocalBufMut, Self> {
    let repr = replace(
      &mut self.repr,
      LocalRepr::Inline {
        len: 0,
        data: [0; INLINE_CAP],
      },
    );
    let (ptr, len, shared) = match repr {
      LocalRepr::Shared { ptr, len, shared } => (ptr, len, shared),
      other => {
        self.repr = other;
        return Err(self);
      }
    };
    let Some((base, total_cap, _detached)) = unique_block(shared) else {
      self.repr = LocalRepr::Shared { ptr, len, shared };
      return Err(self);
    };
    let (data_ptr, cap) = if len == 0 {
      (base, total_cap)
    } else {
      // SAFETY: `ptr` and `base` lie in the same allocation, so their byte
      // distance is defined and never negative.
      let off = unsafe { ptr.as_ptr().offset_from(base.as_ptr()) } as usize;
      (ptr, total_cap - off)
    };
    let out = LocalBufMut {
      ptr: data_ptr,
      len,
      cap,
      backing: Backing::Shared(shared),
      _not_send: PhantomData,
    };
    // The handle moved to `out`; a regular drop would release it a second time.
    forget(self);
    Ok(out)
  }
}

impl Clone for LocalBuf {
  #[inline]
  fn clone(&self) -> Self {
    match &self.repr {
      LocalRepr::Inline { len, data } => Self {
        repr: LocalRepr::Inline {
          len: *len,
          data: *data,
        },
        _not_send: PhantomData,
      },
      LocalRepr::Static(src) => Self::from_static(src),
      LocalRepr::Shared { ptr, len, shared } => {
        inc_ref(*shared);
        Self::shared(*ptr, *len, *shared)
      }
    }
  }
}

impl Default for LocalBuf {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for LocalBuf {
  #[inline]
  fn drop(&mut self) {
    if let LocalRepr::Shared { shared, .. } = &self.repr {
      // SAFETY: this value owns one live handle to the shared block.
      unsafe { dec_ref(*shared) };
    }
  }
}

impl Deref for LocalBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.as_slice()
  }
}

impl AsRef<[u8]> for LocalBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.as_slice()
  }
}

impl PartialEq for LocalBuf {
  #[inline]
  fn eq(&self, other: &Self) -> bool {
    self.as_slice() == other.as_slice()
  }
}

impl Eq for LocalBuf {}

impl Hash for LocalBuf {
  #[inline]
  fn hash<H: Hasher>(&self, state: &mut H) {
    self.as_slice().hash(state);
  }
}

impl Debug for LocalBuf {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("LocalBuf")
      .field("len", &self.len())
      .field("data", &self.as_slice())
      .finish()
  }
}

impl From<&'static [u8]> for LocalBuf {
  #[inline]
  fn from(src: &'static [u8]) -> Self {
    Self::from_static(src)
  }
}

impl From<&'static str> for LocalBuf {
  #[inline]
  fn from(src: &'static str) -> Self {
    Self::from_static(src.as_bytes())
  }
}

impl From<Vec<u8>> for LocalBuf {
  #[inline]
  fn from(src: Vec<u8>) -> Self {
    Self::from_vec(src)
  }
}

/// Owner token of a [`LocalBuf`] handed to the kernel.
#[derive(Debug)]
pub struct LocalRaw(LocalBuf);

// SAFETY: `into_raw` keeps the whole owner in the token and returns an address
// that never moves: an inline payload is promoted into a shared block first, so
// moving the token cannot invalidate the pointer.
unsafe impl IoBuf for LocalBuf {
  type Raw = LocalRaw;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.as_slice()
  }

  fn into_raw(mut self) -> (Self::Raw, *const u8, usize) {
    if let LocalRepr::Inline { len, .. } = &self.repr
      && *len > 0
    {
      let promoted = Self::copy_into_shared(self.as_slice());
      self = promoted;
    }
    let (head, len): (*const u8, usize) = match &self.repr {
      LocalRepr::Inline { .. } => (NonNull::<u8>::dangling().as_ptr(), 0),
      LocalRepr::Static(src) => (src.as_ptr(), src.len()),
      LocalRepr::Shared { ptr, len, .. } => (ptr.as_ptr(), *len),
    };
    (LocalRaw(self), head, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    raw.0
  }
}

/// Storage kind of a [`LocalBufMut`] block.
///
/// A headless block is a bare allocation whose base is the value's `ptr` and
/// whose size is its `cap`, so the pair needs no separate fields. Any other
/// block keeps the shared header whose owner count this value holds, which lets
/// a frozen sibling, a pool or a later view share the same allocation. The
/// `NonNull` niche keeps the enum one word wide, so the whole buffer stays 32
/// bytes on a 64-bit target.
#[derive(Clone, Copy)]
enum Backing {
  /// Bare allocation owned by this value alone.
  Headless,
  /// Block behind a shared header this value owns one handle of.
  Shared(NonNull<RcShared>),
}

/// Mutable buffer with a non-atomic owner count.
///
/// The value is the only writer of its visible range and never crosses a core
/// boundary; `PhantomData<*mut ()>` states that intent explicitly.
///
/// A headless value owns a bare allocation of at least its writable capacity
/// and needs no header or owner count. Freezing it, or sharing it with a frozen
/// sibling, moves it behind a `DetachedShared` header. A unique shared block
/// keeps its header when its front bytes are reclaimed, so the buffer never
/// needs a second allocation to grow.
///
/// `ptr` starts at the payload base of its block exactly while `cap` spans the
/// whole payload: every constructor, growth and front reclaim writes the pair
/// together, so only a view that begins inside the payload, after a frozen
/// split or a slice turned mutable, keeps `ptr` past the base.
pub struct LocalBufMut {
  /// First writable byte.
  ptr: NonNull<u8>,
  /// Visible initialized byte count.
  len: usize,
  /// Writable bytes at `ptr`.
  cap: usize,
  /// Bare allocation or shared header this value owns one handle of.
  backing: Backing,
  /// Marks the value as neither `Send` nor `Sync`.
  _not_send: PhantomData<*mut ()>,
}

#[cfg(target_pointer_width = "64")]
assert_size!(LocalBufMut, 32);
assert_size!(LocalBufMut <= 40);

impl LocalBufMut {
  /// Creates an empty buffer that allocates nothing.
  #[inline]
  pub const fn new() -> Self {
    Self {
      ptr: NonNull::dangling(),
      len: 0,
      cap: 0,
      backing: Backing::Headless,
      _not_send: PhantomData,
    }
  }

  /// Allocates `cap` writable bytes and leaves the visible length at zero.
  ///
  /// The block is bare: it holds no header, so the allocator receives exactly
  /// `cap` bytes and a 4 KiB request fills a 4 KiB size class.
  ///
  /// # Errors
  /// Returns [`BufError::CapOverflow`] when the capacity cannot be represented.
  #[inline]
  pub fn try_with_cap(cap: usize) -> Result<Self, BufError> {
    if cap == 0 {
      return Ok(Self::new());
    }
    let (ptr, raw_cap) = alloc_headless(cap)?;
    Ok(Self {
      ptr,
      len: 0,
      cap: raw_cap,
      backing: Backing::Headless,
      _not_send: PhantomData,
    })
  }

  /// Allocates `cap` writable bytes and leaves the visible length at zero.
  ///
  /// # Panics
  /// Panics when the capacity cannot be represented in the address space.
  #[inline]
  pub fn with_cap(cap: usize) -> Self {
    Self::try_with_cap(cap).expect("buffer capacity overflows")
  }

  /// Allocates a header and payload in one block and leaves the length at zero.
  ///
  /// Crate-internal fallible form behind [`Self::with_shared_cap`], which is
  /// the only public entry point.
  ///
  /// # Errors
  /// Returns [`BufError::CapOverflow`] when the capacity cannot be represented.
  #[inline]
  pub(crate) fn try_with_shared_cap(cap: usize) -> Result<Self, BufError> {
    if cap == 0 {
      return Ok(Self::new());
    }
    let (shared, data) = alloc_shared(cap)?;
    Ok(Self {
      ptr: data,
      len: 0,
      cap,
      backing: Backing::Shared(shared),
      _not_send: PhantomData,
    })
  }

  /// Allocates a header and payload in one block and leaves the length at zero.
  ///
  /// # Panics
  /// Panics when the capacity cannot be represented in the address space.
  #[inline]
  pub fn with_shared_cap(cap: usize) -> Self {
    Self::try_with_shared_cap(cap).expect("buffer capacity overflows")
  }

  /// Visible initialized byte count.
  #[inline]
  pub fn len(&self) -> usize {
    self.len
  }

  /// Writable byte count from the first byte.
  #[inline]
  pub fn cap(&self) -> usize {
    self.cap
  }

  /// Whether no byte is visible.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.len == 0
  }

  /// Writable bytes past the visible prefix.
  #[inline]
  pub fn remaining_mut(&self) -> usize {
    self.cap - self.len
  }

  /// Visible initialized bytes.
  #[inline]
  pub fn as_slice(&self) -> &[u8] {
    // SAFETY: `ptr` starts a block of `cap >= len` writable bytes and the first
    // `len` are initialized.
    unsafe { from_raw_parts(self.ptr.as_ptr(), self.len) }
  }

  /// Mutable view of the visible initialized bytes.
  #[inline]
  pub fn as_mut_slice(&mut self) -> &mut [u8] {
    // SAFETY: this value is the only writer of its visible range, which is
    // disjoint from any read-only sibling produced by `split_to_frozen`.
    unsafe { from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
  }

  /// Hides every visible byte and reclaims the front capacity when it is the
  /// only owner of the block.
  #[inline]
  pub fn clear(&mut self) {
    self.len = 0;
    let Some((base, total_cap)) = self.reclaim_block() else {
      return;
    };
    self.ptr = base;
    self.cap = total_cap;
  }

  /// Base and capacity of the whole block once this value alone owns it.
  ///
  /// A shared header this value alone owns keeps the block and its header: the
  /// payload base and the whole capacity are enough to reclaim the front bytes,
  /// and the header is released with the last handle. Returns `None` while a
  /// sibling or a pool still owns the block.
  #[inline]
  fn reclaim_block(&mut self) -> Option<(NonNull<u8>, usize)> {
    match self.backing {
      // An empty headless value never allocated a block to reclaim.
      Backing::Headless => (self.cap != 0).then_some((self.ptr, self.cap)),
      Backing::Shared(shared) => {
        let (base, total_cap, _detached) = unique_block(shared)?;
        Some((base, total_cap))
      }
    }
  }

  /// Releases the block this value owns, leaving it empty.
  #[inline]
  fn release_block(&mut self) {
    match self.backing {
      // SAFETY: a non-empty headless block is owned by this value alone.
      Backing::Headless if self.cap != 0 => unsafe { free_headless(self.ptr, self.cap) },
      Backing::Headless => {}
      // SAFETY: this value owns one live handle to the shared block.
      Backing::Shared(shared) => unsafe { dec_ref(shared) },
    }
  }

  /// Hides bytes past `len`.
  #[inline]
  pub fn truncate(&mut self, len: usize) {
    self.len = self.len.min(len);
  }

  /// Ensures room for `additional` more bytes.
  ///
  /// When this is the only owner of the shared block, the prefix moves to the
  /// payload base and the reclaimed front bytes count as free space; otherwise
  /// a fresh block is allocated and the old handle released.
  ///
  /// # Panics
  /// Panics when the resulting capacity cannot be represented.
  #[inline]
  pub fn reserve(&mut self, additional: usize) {
    if self.cap - self.len >= additional {
      return;
    }
    self.reserve_slow(additional);
  }

  /// Moves the visible prefix back or grows the block for [`Self::reserve`].
  #[cold]
  fn reserve_slow(&mut self, additional: usize) {
    if let Some((base, total_cap)) = self.reclaim_block()
      && total_cap - self.len >= additional
    {
      if self.len > 0 && self.ptr != base {
        // SAFETY: both ranges lie in the same block, and `copy` accepts the
        // overlap between the prefix and its reclaimed front.
        unsafe { ptr::copy(self.ptr.as_ptr(), base.as_ptr(), self.len) };
      }
      self.ptr = base;
      self.cap = total_cap;
      return;
    }
    let want = self
      .len
      .checked_add(additional)
      .expect("buffer capacity overflows");
    let new_cap = want
      .max(GROW_MIN)
      .max(self.cap.saturating_mul(2).min(u32::MAX as usize));
    let (new_base, new_cap) = alloc_headless(new_cap).expect("buffer capacity overflows");
    if self.len > 0 {
      // SAFETY: the fresh block holds `self.len` writable bytes at `new_base`,
      // and the old prefix is initialized.
      unsafe { copy_nonoverlapping(self.ptr.as_ptr(), new_base.as_ptr(), self.len) };
    }
    self.release_block();
    self.ptr = new_base;
    self.cap = new_cap;
    self.backing = Backing::Headless;
  }

  /// Appends `src`, growing the block when needed.
  #[inline]
  pub fn put_slice(&mut self, src: &[u8]) {
    self.reserve(src.len());
    if !src.is_empty() {
      // SAFETY: `reserve` left at least `src.len()` writable bytes after the
      // visible prefix.
      unsafe { copy_nonoverlapping(src.as_ptr(), self.ptr.as_ptr().add(self.len), src.len()) };
    }
    self.len += src.len();
  }

  /// Appends one byte, growing the block when needed.
  #[inline]
  pub fn put_u8(&mut self, byte: u8) {
    self.reserve(1);
    // SAFETY: `reserve` left at least one writable byte after the visible
    // prefix.
    unsafe { self.ptr.as_ptr().add(self.len).write(byte) };
    self.len += 1;
  }

  /// Freezes the first `at` visible bytes into a read-only sibling.
  ///
  /// The sibling shares the block without copying, and the mutable value keeps
  /// the remaining bytes, so the two ranges stay disjoint. A headless block
  /// gains a detached header on the first split.
  ///
  /// # Panics
  /// Panics when `at` exceeds the visible length.
  pub fn split_to_frozen(&mut self, at: usize) -> LocalBuf {
    assert!(at <= self.len, "split offset out of bounds");
    if at == 0 {
      return LocalBuf::new();
    }
    let shared = match self.backing {
      Backing::Shared(shared) => shared,
      Backing::Headless => {
        debug_assert!(self.cap != 0, "a non-empty buffer owns its block");
        let shared = detached_shared(self.ptr, self.cap);
        self.backing = Backing::Shared(shared);
        shared
      }
    };
    inc_ref(shared);
    let head = LocalBuf::shared(self.ptr, at, shared);
    // SAFETY: `at <= len <= cap`, so the advanced pointer stays inside the
    // block.
    self.ptr = unsafe { self.ptr.add(at) };
    self.len -= at;
    self.cap -= at;
    head
  }

  /// Freezes the whole buffer into a read-only owner.
  ///
  /// A headless block that already holds more than `INLINE_CAP` bytes keeps
  /// its allocation and gains a detached header; a shorter one is copied inline
  /// and its bare block is released.
  pub fn freeze(self) -> LocalBuf {
    if self.len == 0 {
      return LocalBuf::new();
    }
    let (ptr, len) = (self.ptr, self.len);
    match self.backing {
      Backing::Shared(shared) => {
        let out = LocalBuf::shared(ptr, len, shared);
        // The handle moved to `out`; a regular drop would release it twice.
        forget(self);
        out
      }
      Backing::Headless => {
        debug_assert!(self.cap != 0, "a non-empty buffer owns its block");
        if len <= INLINE_CAP {
          // The copy is complete before `self` drops the bare block.
          return LocalBuf::copy_from_slice(self.as_slice());
        }
        let out = LocalBuf::detached(ptr, len, ptr, self.cap);
        forget(self);
        out
      }
    }
  }

  /// Sets the visible initialized length.
  ///
  /// # Safety
  /// Every byte in `len()`..`len` must already be initialized. A value beyond
  /// the capacity is clamped, so no slice can exceed the allocation.
  #[inline]
  pub unsafe fn set_len(&mut self, len: usize) {
    self.len = len.min(self.cap);
  }
}

impl Default for LocalBufMut {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for LocalBufMut {
  #[inline]
  fn drop(&mut self) {
    self.release_block();
  }
}

impl Deref for LocalBufMut {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.as_slice()
  }
}

impl DerefMut for LocalBufMut {
  #[inline]
  fn deref_mut(&mut self) -> &mut Self::Target {
    self.as_mut_slice()
  }
}

impl AsRef<[u8]> for LocalBufMut {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.as_slice()
  }
}

impl AsMut<[u8]> for LocalBufMut {
  #[inline]
  fn as_mut(&mut self) -> &mut [u8] {
    self.as_mut_slice()
  }
}

impl Debug for LocalBufMut {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("LocalBufMut")
      .field("len", &self.len)
      .field("cap", &self.cap)
      .field("data", &self.as_slice())
      .finish()
  }
}

/// Owner token of a [`LocalBufMut`] handed to the kernel.
#[derive(Debug)]
pub struct LocalMutRaw(LocalBufMut);

// SAFETY: `into_raw` moves the whole owner into the token and the data address
// stays stable for the life of the allocation.
unsafe impl IoBuf for LocalBufMut {
  type Raw = LocalMutRaw;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.as_slice()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let head = self.ptr.as_ptr();
    let len = self.len;
    (LocalMutRaw(self), head, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    raw.0
  }
}

// SAFETY: any length up to the capacity is representable, and the caller
// guarantees that the bytes below it are initialized.
unsafe impl SetLen for LocalBufMut {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    // SAFETY: forwarded from this method's contract.
    unsafe { LocalBufMut::set_len(self, len) };
  }
}

// SAFETY: `as_uninit` exposes the whole capacity from the owner's own pointer,
// and `into_raw_mut` moves the whole owner into the token.
unsafe impl IoBufMut for LocalBufMut {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    // SAFETY: `ptr` starts `cap` writable bytes owned by this value, and the
    // empty case keeps a non-null aligned dangling address with a zero length.
    unsafe { from_raw_parts_mut(self.ptr.as_ptr().cast::<MaybeUninit<u8>>(), self.cap) }
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.cap
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let head = self.ptr.as_ptr();
    let cap = self.cap;
    (LocalMutRaw(self), head, cap)
  }
}
