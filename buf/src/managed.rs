//! Loop-owned managed buffer pool shared by every network backend.

use core::{mem::MaybeUninit, ops::Deref};

use hio_trait::{ErrorKind, IoBuf, IoBufMut, IoError, IoResult, SetLen};

use crate::pool::{BufPool, PooledBuf, SizeClass};

/// Handle to one managed buffer pool owned by a loop.
pub struct ManagedBufPool {
  /// Arenas serving the blocks. `BufPool` already shares its state through one
  /// `Rc`, so holding it by value avoids a second pointer hop per allocation.
  pool: BufPool,
  /// Buffers the pool may hand out at once.
  buf_cap: u16,
  /// Requested visible length of every buffer.
  buf_len: u32,
  /// Size class covering `buf_len`, resolved once at construction.
  class: Option<SizeClass>,
}

impl ManagedBufPool {
  /// Wraps the shared arenas and the requested buffer geometry.
  #[inline]
  pub fn new(pool: BufPool, buf_cap: u16, buf_len: u32) -> Self {
    Self {
      pool,
      buf_cap,
      buf_len,
      class: SizeClass::for_size(buf_len as usize),
    }
  }

  /// Buffers the pool may hand out at once.
  #[inline]
  pub fn buf_cap(&self) -> u16 {
    self.buf_cap
  }

  /// Requested visible length of every buffer.
  #[inline]
  pub fn buf_len(&self) -> u32 {
    self.buf_len
  }

  /// Blocks of `class` currently owned by a buffer.
  #[inline]
  pub fn live_block_cnt(&self, class: SizeClass) -> usize {
    self.pool.live_block_cnt(class)
  }

  /// Arenas currently mapped by the backing pool.
  #[inline]
  pub fn total_arena_cnt(&self) -> usize {
    self.pool.total_arena_cnt()
  }

  /// Bytes currently mapped by the backing pool.
  #[inline]
  pub fn mapped_byte_cnt(&self) -> usize {
    self.pool.mapped_byte_cnt()
  }

  /// Borrows one block of `class` with a zero visible length.
  #[inline]
  pub fn alloc_class(&self, class: SizeClass) -> ManagedBuf {
    ManagedBuf {
      buf: self.pool.alloc(class),
    }
  }

  /// Borrows one block covering the requested buffer length.
  ///
  /// Reports [`ErrorKind::Unsupported`] when the length exceeds the largest
  /// block, because such a pool can never offer a receive buffer of the size it
  /// was created with.
  #[inline]
  pub fn acquire(&self) -> IoResult<ManagedBuf> {
    let class = self
      .class
      .ok_or_else(|| IoError::new(ErrorKind::Unsupported))?;
    Ok(self.alloc_class(class))
  }
}

/// Buffer borrowed from a [`ManagedBufPool`] and returned on drop.
///
/// The wrapper owns no storage of its own: every decomposition hands the
/// pooled block's own token to the kernel, so a managed receive reaches the
/// kernel without an intermediate allocation.
pub struct ManagedBuf {
  /// Block borrowed from the shared pool.
  buf: PooledBuf,
}

impl ManagedBuf {
  /// Visible initialized byte count.
  #[inline]
  pub fn len(&self) -> usize {
    self.buf.len()
  }

  /// Bytes in the whole block.
  #[inline]
  pub fn cap(&self) -> usize {
    self.buf.cap()
  }

  /// Whether no byte is visible.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.buf.is_empty()
  }

  /// Size class of the block.
  #[inline]
  pub fn class(&self) -> SizeClass {
    self.buf.class()
  }

  /// Visible initialized bytes.
  #[inline]
  pub fn as_slice(&self) -> &[u8] {
    self.buf.as_slice()
  }
}

impl Deref for ManagedBuf {
  type Target = [u8];

  #[inline]
  fn deref(&self) -> &Self::Target {
    self.buf.as_slice()
  }
}

impl AsRef<[u8]> for ManagedBuf {
  #[inline]
  fn as_ref(&self) -> &[u8] {
    self.buf.as_slice()
  }
}

// SAFETY: the pooled block never moves while the pool keeps its arena mapped,
// and the wrapper forwards both decomposition directions unchanged, so the
// token owns exactly the allocation the kernel was offered.
unsafe impl IoBuf for ManagedBuf {
  type Raw = <PooledBuf as IoBuf>::Raw;

  #[inline]
  fn as_init(&self) -> &[u8] {
    self.buf.as_slice()
  }

  #[inline]
  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    IoBuf::into_raw(self.buf)
  }

  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn from_raw(raw: Self::Raw) -> Self {
    // SAFETY: the token comes from one decomposition of this wrapper, which
    // always delegates to the pooled block.
    let buf = unsafe { <PooledBuf as IoBuf>::from_raw(raw) };
    Self { buf }
  }
}

// SAFETY: the pooled block represents any prefix up to its capacity, and the
// caller guarantees that every byte below the new length is initialized.
unsafe impl SetLen for ManagedBuf {
  /// # Safety
  /// Inherits the contract of the corresponding trait method.
  #[inline]
  unsafe fn set_len(&mut self, len: usize) {
    // SAFETY: forwarded from this method's contract.
    unsafe { SetLen::set_len(&mut self.buf, len) };
  }
}

// SAFETY: `as_uninit` exposes the whole block from the owner's own base
// address, and `into_raw_mut` moves the whole owner into the pooled token.
unsafe impl IoBufMut for ManagedBuf {
  #[inline]
  fn as_uninit(&mut self) -> &mut [MaybeUninit<u8>] {
    IoBufMut::as_uninit(&mut self.buf)
  }

  #[inline]
  fn buf_cap(&self) -> usize {
    self.buf.cap()
  }

  #[inline]
  fn into_raw_mut(self) -> (Self::Raw, *mut u8, usize) {
    IoBufMut::into_raw_mut(self.buf)
  }
}
