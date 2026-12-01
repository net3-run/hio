//! Pooled buffer handle and its buffer traits.

use super::*;
use crate::local::from_custom_shared;

/// Header and pool identity stored in the box a frozen buffer hands out.
#[repr(C)]
struct PooledShared {
  /// Header seen by every [`LocalBuf`] view of the block.
  header: RcShared,
  /// Pool that owns the arena, cloned so it outlives every handle.
  pool: Rc<PoolInner>,
  /// Class the block belongs to.
  class: SizeClass,
  /// Arena the block came from.
  arena_idx: u32,
  /// Slot the block occupies inside its arena.
  slot_idx: u8,
  /// Whether any byte in the block may be uninitialized.
  maybe_uninit: bool,
}

const _: () = assert!(offset_of!(PooledShared, header) == 0);

/// Returns a frozen block to its pool and frees the header box.
///
/// # Safety
///
/// `shared` must come from one [`PooledBuf::freeze`] call that installed this
/// callback, and this must be the last owner of its header.
unsafe fn drop_pooled_shared(shared: NonNull<RcShared>) {
  // SAFETY: the header sits at offset zero of the box leaked by `freeze`, and
  // the last owner is calling now, so the box is rebuilt exactly once.
  let boxed = unsafe { Box::from_raw(shared.as_ptr().cast::<PooledShared>()) };
  boxed.pool.release_block(
    boxed.class,
    boxed.arena_idx,
    boxed.slot_idx,
    boxed.maybe_uninit,
  );
}

/// Writable buffer borrowed from a [`BufPool`].
///
/// The block returns to its pool when the value, a frozen view, or a token is
/// dropped, so a cancelled operation cannot leak it. The value is
/// `!Send + !Sync` because the pool state is single-core.
pub struct PooledBuf {
  /// First byte of the block.
  pub(super) ptr: NonNull<u8>,
  /// Bytes in the whole block.
  pub(super) cap: usize,
  /// Visible initialized prefix.
  pub(super) len: usize,
  /// Pool the block returns to.
  pub(super) pool: Rc<PoolInner>,
  /// Class of the block.
  pub(super) class: SizeClass,
  /// Arena the block came from.
  pub(super) arena_idx: u32,
  /// Slot the block occupies inside its arena.
  pub(super) slot_idx: u8,
  /// Whether `as_uninit_mut` exposed `&mut [MaybeUninit<u8>]` since allocation.
  pub(super) maybe_uninit: bool,
}

impl PooledBuf {
  /// Visible initialized byte count.
  #[inline]
  pub fn len(&self) -> usize {
    self.len
  }

  /// Bytes in the whole block.
  #[inline]
  pub fn cap(&self) -> usize {
    self.cap
  }

  /// Size class of the block.
  #[inline]
  pub fn class(&self) -> SizeClass {
    self.class
  }

  /// Whether no byte is visible.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.len == 0
  }

  /// Hides every visible byte without returning the block.
  #[inline]
  pub fn clear(&mut self) {
    self.len = 0;
  }

  /// Hides bytes past `len`.
  #[inline]
  pub fn truncate(&mut self, len: usize) {
    self.len = self.len.min(len);
  }

  /// Visible initialized bytes.
  #[inline]
  pub fn as_slice(&self) -> &[u8] {
    // SAFETY: `ptr` starts a block of `cap >= len` bytes owned by this value,
    // and the first `len` are initialized.
    unsafe { from_raw_parts(self.ptr.as_ptr(), self.len) }
  }

  /// Mutable view of the visible initialized bytes.
  #[inline]
  pub fn as_mut_slice(&mut self) -> &mut [u8] {
    // SAFETY: this value is the only writer of its block, and the first `len`
    // bytes are initialized.
    unsafe { from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
  }

  /// Whole block as possibly uninitialized bytes, independent of [`Self::len`].
  ///
  /// The returned slice starts at the block base and spans [`Self::cap`] bytes,
  /// so a caller that keeps headroom or tailroom can address any offset without
  /// caching the base pointer itself.
  #[inline]
  pub fn as_uninit_slice(&self) -> &[MaybeUninit<u8>] {
    // SAFETY: `ptr` starts a block of `cap` bytes owned by this value, and a
    // `MaybeUninit<u8>` has the same layout as the byte it may hold.
    unsafe { from_raw_parts(self.ptr.as_ptr().cast::<MaybeUninit<u8>>(), self.cap) }
  }

  /// Mutable whole block as possibly uninitialized bytes, independent of [`Self::len`].
  ///
  /// The returned slice starts at the block base and spans [`Self::cap`] bytes,
  /// so writes below or above the visible range keep the current length.
  /// Callers may write anywhere in the block, but they must not leave any byte
  /// below [`Self::len`] uninitialized while it remains visible.
  #[inline]
  pub fn as_uninit_mut(&mut self) -> &mut [MaybeUninit<u8>] {
    self.maybe_uninit = true;
    // SAFETY: this value is the only writer of its block, which spans `cap`
    // writable bytes, and a `MaybeUninit<u8>` has the same layout as a byte.
    unsafe { from_raw_parts_mut(self.ptr.as_ptr().cast::<MaybeUninit<u8>>(), self.cap) }
  }

  /// Zero-fills `self.len..self.cap` once when a caller may have written `MaybeUninit::uninit`.
  #[cold]
  #[inline(never)]
  fn init_all_cold(&mut self) {
    let tail = self.cap - self.len;
    if tail > 0 {
      // SAFETY: `0..self.len` is already initialized; writing zeroes across `self.len..self.cap`
      // initializes every remaining byte of the block.
      unsafe { ptr::write_bytes(self.ptr.as_ptr().add(self.len), 0, tail) };
    }
    self.maybe_uninit = false;
  }

  /// Exposes `offset..end` (`end = (offset + need).min(cap)`) as an initialized
  /// mutable byte slice, extending the visible length to `end`.
  ///
  /// Blocks freshly mapped from the kernel or recycled without `as_uninit_mut`
  /// already contain initialized bytes, avoiding a per-record zero-fill; only
  /// blocks tainted by an exclusive `MaybeUninit` view are cleared on demand.
  ///
  /// # Panics
  /// Panics when `offset > self.cap()`.
  #[inline]
  pub fn open_mut(&mut self, offset: usize, need: usize) -> &mut [u8] {
    assert!(
      offset <= self.cap,
      "offset {offset} exceeds buffer capacity {}",
      self.cap
    );
    let end = offset.saturating_add(need).min(self.cap);
    if self.maybe_uninit {
      self.init_all_cold();
    }
    self.len = end;
    // SAFETY: either all `cap` bytes remained initialized from allocation and
    // subsequent byte writes, or `init_all_cold` just initialized the block.
    unsafe { from_raw_parts_mut(self.ptr.as_ptr().add(offset), end - offset) }
  }

  /// First byte of the whole block.
  ///
  /// The pointer stays valid for [`Self::cap`] bytes for as long as this value
  /// owns the block, even while [`Self::len`] is zero.
  #[inline]
  pub fn as_ptr(&self) -> *const u8 {
    self.ptr.as_ptr()
  }

  /// Mutable first byte of the whole block.
  ///
  /// The pointer stays valid for [`Self::cap`] bytes and is the only writable
  /// view while this value owns the block.
  #[inline]
  pub fn as_mut_ptr(&mut self) -> *mut u8 {
    self.ptr.as_ptr()
  }

  /// Sets the visible initialized length.
  ///
  /// # Safety
  /// Every byte in `len()`..`len` must already be initialized. A value beyond
  /// the block size is clamped, so no slice can exceed the block.
  #[inline]
  pub unsafe fn set_len(&mut self, len: usize) {
    self.len = len.min(self.cap);
  }

  /// Freezes the visible bytes into a read-only buffer that shares the block.
  ///
  /// The header keeps the pool alive, so the block returns to the right arena
  /// even when every [`BufPool`] handle is already dropped. An empty value
  /// returns the block immediately.
  pub fn freeze(self) -> LocalBuf {
    if self.len == 0 {
      return LocalBuf::new();
    }
    let cap = self.cap;
    let len = self.len;
    let head = self.ptr;
    let me = ManuallyDrop::new(self);
    // SAFETY: the value is never dropped, so its pool handle is moved into the
    // header exactly once; every other field is `Copy` and read in place.
    let pool = unsafe { ptr::read(&raw const me.pool) };
    let boxed = Box::new(PooledShared {
      header: RcShared::new_custom(cap as u32, drop_pooled_shared),
      pool,
      class: me.class,
      arena_idx: me.arena_idx,
      slot_idx: me.slot_idx,
      maybe_uninit: me.maybe_uninit,
    });
    let raw = Box::into_raw(boxed);
    // SAFETY: `Box::into_raw` never returns a null pointer.
    let shared = unsafe { NonNull::new_unchecked(raw) }.cast::<RcShared>();
    // SAFETY: the header owns one handle to the live block, `head..head + len`
    // is initialized inside it, and the header keeps the pool alive.
    unsafe { from_custom_shared(head, len, shared) }
  }
}

impl Debug for PooledBuf {
  fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
    f.debug_struct("PooledBuf")
      .field("class", &self.class)
      .field("len", &self.len)
      .field("cap", &self.cap)
      .field("data", &self.as_slice())
      .finish()
  }
}

impl Drop for PooledBuf {
  #[inline]
  fn drop(&mut self) {
    self
      .pool
      .release_block(self.class, self.arena_idx, self.slot_idx, self.maybe_uninit);
  }
}

impl Deref for PooledBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.as_slice()
  }
}

impl DerefMut for PooledBuf {
  #[inline]
  fn deref_mut(&mut self) -> &mut Self::Target {
    self.as_mut_slice()
  }
}

impl AsRef<[u8]> for PooledBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.as_slice()
  }
}

impl AsMut<[u8]> for PooledBuf {
  #[inline]
  fn as_mut(&mut self) -> &mut [u8] {
    self.as_mut_slice()
  }
}

/// Owner token of a [`PooledBuf`] handed to the kernel.
#[derive(Debug)]
pub struct PooledRaw(PooledBuf);

// SAFETY: `into_raw` moves the whole owner into the token and the block address
// never moves while the pool keeps the mapping alive.
unsafe impl IoBuf for PooledBuf {
  type Raw = PooledRaw;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.as_slice()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let head = self.ptr.as_ptr();
    let len = self.len;
    (PooledRaw(self), head, len)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    raw.0
  }
}

// SAFETY: any length up to the block size is representable, and the caller
// guarantees that the bytes below it are initialized.
unsafe impl SetLen for PooledBuf {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    // SAFETY: forwarded from this method's contract.
    unsafe { PooledBuf::set_len(self, len) };
  }
}

// SAFETY: `as_uninit` exposes the whole block from the owner's own pointer, and
// `into_raw_mut` moves the whole owner into the token.
unsafe impl IoBufMut for PooledBuf {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    self.as_uninit_mut()
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.cap
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    let head = self.ptr.as_ptr();
    let cap = self.cap;
    (PooledRaw(self), head, cap)
  }
}
