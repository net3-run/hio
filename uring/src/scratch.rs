#![cfg(all(target_os = "linux", any(feature = "fs", feature = "tcp")))]

//! Driver-owned scratch buffers reused by short-path opens and the small
//! scatter/gather tables of file and vectored TCP transfers.
//!
//! A pooled buffer keeps one fixed heap address for the whole request, so a
//! kernel entry may keep pointing at it after the owning future moves. The pool
//! lives behind its own reference-counted cell instead of the driver cell, so a
//! token may be released from inside `reap` (while the driver is borrowed) or
//! while the driver is being torn down without re-entering a borrowed state.
//!
//! Idle buffers are bounded by [`SCRATCH_KEEP`] between reclamations, and the
//! periodic idle reclaim trims each pool back to its own retention limit.

use std::{
  cell::RefCell,
  mem::{ManuallyDrop, MaybeUninit, align_of, size_of},
  ptr,
  rc::Rc,
};

use hio_trait::{IoSliceMutRaw, IoSliceRaw};
use libc::iovec;

use crate::{cancel::CTX_BYTE_CNT, uring::SCRATCH_KEEP};

/// Pooled short-path buffer size: a path shorter than this fits with its NUL.
#[cfg(feature = "fs")]
pub(crate) const PATH_BUF_LEN: usize = 256;

/// Entries in one pooled scatter/gather table.
pub(crate) const IOV_BUF_LEN: usize = 8;

/// `iovec` entries kept inside the slot context instead of a staged table.
const INLINE_IOV_CNT: usize = 2;

/// Alignment the slot context guarantees for its overlay.
const SLOT_CTX_ALIGN: usize = 8;

const _: () = assert!(size_of::<IoSliceRaw>() == size_of::<iovec>());
const _: () = assert!(align_of::<IoSliceRaw>() == align_of::<iovec>());
const _: () = assert!(size_of::<IoSliceMutRaw>() == size_of::<iovec>());
const _: () = assert!(align_of::<IoSliceMutRaw>() == align_of::<iovec>());
const _: () = assert!(size_of::<[IoSliceRaw; INLINE_IOV_CNT]>() <= CTX_BYTE_CNT);
const _: () = assert!(size_of::<[IoSliceMutRaw; INLINE_IOV_CNT]>() <= CTX_BYTE_CNT);
const _: () = assert!(align_of::<[IoSliceRaw; INLINE_IOV_CNT]>() <= SLOT_CTX_ALIGN);
const _: () = assert!(align_of::<[IoSliceMutRaw; INLINE_IOV_CNT]>() <= SLOT_CTX_ALIGN);

/// Idle short-path buffers retained after one idle reclamation.
#[cfg(feature = "fs")]
const PATH_KEEP: usize = 8;

/// Idle scatter/gather tables retained per direction after one reclamation.
const IOV_KEEP: usize = 16;

/// Shared handle to the scratch pools of one driver.
pub(crate) type PoolRef = Rc<RefCell<ScratchPool>>;

/// One pooled allocation whose address must stay fixed while the kernel reads it.
#[cfg(feature = "fs")]
struct PinnedPath(Box<[u8; PATH_BUF_LEN]>);

/// One pooled read-side table whose address must stay fixed while the kernel reads it.
struct PinnedIovMut(Box<[IoSliceMutRaw; IOV_BUF_LEN]>);

/// One pooled write-side table whose address must stay fixed while the kernel reads it.
struct PinnedIov(Box<[IoSliceRaw; IOV_BUF_LEN]>);

/// Idle buffers owned by one driver.
#[derive(Default)]
pub(crate) struct ScratchPool {
  /// Short path buffers available for an open.
  #[cfg(feature = "fs")]
  path_buf_li: Vec<PinnedPath>,
  /// Read-side scatter/gather tables available for one transfer.
  iov_mut_buf_li: Vec<PinnedIovMut>,
  /// Write-side scatter/gather tables available for one transfer.
  iov_buf_li: Vec<PinnedIov>,
}

impl ScratchPool {
  /// Builds an empty pool behind its shared handle.
  pub(crate) fn new() -> PoolRef {
    Rc::new(RefCell::new(Self::default()))
  }

  /// Takes one short-path buffer, allocating when the pool is empty.
  #[cfg(feature = "fs")]
  fn take_path(&mut self) -> PinnedPath {
    self
      .path_buf_li
      .pop()
      .unwrap_or_else(|| PinnedPath(Box::new([0u8; PATH_BUF_LEN])))
  }

  /// Returns one short-path buffer to the pool.
  #[cfg(feature = "fs")]
  fn give_path(&mut self, buf: PinnedPath) {
    if self.path_buf_li.len() < SCRATCH_KEEP {
      self.path_buf_li.push(buf);
    }
  }

  /// Takes one read-side table, allocating when the pool is empty.
  fn take_iov_mut(&mut self) -> PinnedIovMut {
    self
      .iov_mut_buf_li
      .pop()
      .unwrap_or_else(|| PinnedIovMut(Box::new([IoSliceMutRaw::EMPTY; IOV_BUF_LEN])))
  }

  /// Returns one read-side table to the pool.
  fn give_iov_mut(&mut self, buf: PinnedIovMut) {
    if self.iov_mut_buf_li.len() < SCRATCH_KEEP {
      self.iov_mut_buf_li.push(buf);
    }
  }

  /// Takes one write-side table, allocating when the pool is empty.
  fn take_iov(&mut self) -> PinnedIov {
    self
      .iov_buf_li
      .pop()
      .unwrap_or_else(|| PinnedIov(Box::new([IoSliceRaw::EMPTY; IOV_BUF_LEN])))
  }

  /// Returns one write-side table to the pool.
  fn give_iov(&mut self, buf: PinnedIov) {
    if self.iov_buf_li.len() < SCRATCH_KEEP {
      self.iov_buf_li.push(buf);
    }
  }

  /// Idle short-path buffers, for observability and tests.
  #[inline]
  #[cfg(feature = "fs")]
  pub(crate) fn path_idle_cnt(&self) -> usize {
    self.path_buf_li.len()
  }

  /// Idle read-side tables, for observability and tests.
  #[inline]
  pub(crate) fn iov_mut_idle_cnt(&self) -> usize {
    self.iov_mut_buf_li.len()
  }

  /// Idle write-side tables, for observability and tests.
  #[inline]
  pub(crate) fn iov_idle_cnt(&self) -> usize {
    self.iov_buf_li.len()
  }

  /// Whether idle reclamation can release any pooled buffer.
  ///
  /// A pool is only dirty when [`Self::trim`] would actually give something
  /// back: more idle entries than its retention limit, or a slab larger than
  /// [`SCRATCH_KEEP`]. One path buffer, or one table per direction, waiting for
  /// the next request is therefore clean at rest, so a loop that merely opened
  /// one file never keeps the periodic reclaim tick armed.
  pub(crate) fn is_dirty(&self) -> bool {
    #[cfg(feature = "fs")]
    let path_dirty = pool_dirty(
      self.path_buf_li.len(),
      self.path_buf_li.capacity(),
      PATH_KEEP,
    );
    #[cfg(not(feature = "fs"))]
    let path_dirty = false;
    path_dirty
      || pool_dirty(self.iov_buf_li.len(), self.iov_buf_li.capacity(), IOV_KEEP)
      || pool_dirty(
        self.iov_mut_buf_li.len(),
        self.iov_mut_buf_li.capacity(),
        IOV_KEEP,
      )
  }

  /// Trims every pool back to its retention limit.
  pub(crate) fn trim(&mut self) {
    #[cfg(feature = "fs")]
    trim_li(&mut self.path_buf_li, PATH_KEEP);
    trim_li(&mut self.iov_buf_li, IOV_KEEP);
    trim_li(&mut self.iov_mut_buf_li, IOV_KEEP);
  }
}

/// Whether a pool holds an idle buffer above `keep` or an oversized slab.
#[inline]
fn pool_dirty(len: usize, cap: usize, keep: usize) -> bool {
  len > keep || cap > SCRATCH_KEEP
}

/// Drops the idle buffers above `keep` and releases excess slab capacity.
fn trim_li<T>(li: &mut Vec<T>, keep: usize) {
  if li.len() > keep {
    li.truncate(keep);
  }
  if li.capacity() > SCRATCH_KEEP {
    li.shrink_to(keep);
  }
}

/// Short-path buffer that returns itself to the pool when its request is done.
#[cfg(feature = "fs")]
pub(crate) struct PooledPath {
  /// Backing buffer, released through [`Drop`] exactly once.
  buf: ManuallyDrop<PinnedPath>,
  /// Pool that lent this buffer.
  pool: PoolRef,
}

#[cfg(feature = "fs")]
impl PooledPath {
  /// Stages `raw` and a terminating NUL in a pooled buffer.
  ///
  /// `raw` must be shorter than [`PATH_BUF_LEN`] and carry no interior NUL.
  pub(crate) fn new(pool: PoolRef, raw: &[u8]) -> Self {
    debug_assert!(raw.len() < PATH_BUF_LEN, "path does not fit the pool");
    let mut buf = pool.borrow_mut().take_path();
    buf.0[..raw.len()].copy_from_slice(raw);
    buf.0[raw.len()] = 0;
    Self {
      buf: ManuallyDrop::new(buf),
      pool,
    }
  }

  /// NUL-terminated address the open entry reads.
  #[inline]
  pub(crate) fn as_ptr(&self) -> *const u8 {
    self.buf.0.as_ptr()
  }
}

#[cfg(feature = "fs")]
impl Drop for PooledPath {
  fn drop(&mut self) {
    // SAFETY: `buf` is initialized once in `new` and taken exactly once here,
    // because this owner is dropping.
    let buf = unsafe { ManuallyDrop::take(&mut self.buf) };
    // The pool cell is independent of the driver cell, so this borrow cannot
    // conflict with a driver turn that is dropping the token.
    self.pool.borrow_mut().give_path(buf);
  }
}

/// Read-side scatter/gather table that returns to the pool when released.
pub(crate) struct PooledIovMut {
  /// Backing table, released through [`Drop`] exactly once.
  buf: ManuallyDrop<PinnedIovMut>,
  /// Pool that lent this table.
  pool: PoolRef,
}

impl PooledIovMut {
  /// Takes one table from `pool`, allocating when the pool is empty.
  pub(crate) fn new(pool: PoolRef) -> Self {
    let buf = pool.borrow_mut().take_iov_mut();
    Self {
      buf: ManuallyDrop::new(buf),
      pool,
    }
  }

  /// Full table the buffer decomposes into.
  #[inline]
  pub(crate) fn table_mut(&mut self) -> &mut [IoSliceMutRaw; IOV_BUF_LEN] {
    &mut self.buf.0
  }

  /// Address of the table the kernel reads.
  #[inline]
  pub(crate) fn as_ptr(&self) -> *const IoSliceMutRaw {
    self.buf.0.as_ptr()
  }
}

impl Drop for PooledIovMut {
  fn drop(&mut self) {
    // SAFETY: `buf` is initialized once in `new` and taken exactly once here,
    // because this owner is dropping.
    let buf = unsafe { ManuallyDrop::take(&mut self.buf) };
    self.pool.borrow_mut().give_iov_mut(buf);
  }
}

/// Write-side scatter/gather table that returns to the pool when released.
pub(crate) struct PooledIov {
  /// Backing table, released through [`Drop`] exactly once.
  buf: ManuallyDrop<PinnedIov>,
  /// Pool that lent this table.
  pool: PoolRef,
}

impl PooledIov {
  /// Takes one table from `pool`, allocating when the pool is empty.
  pub(crate) fn new(pool: PoolRef) -> Self {
    let buf = pool.borrow_mut().take_iov();
    Self {
      buf: ManuallyDrop::new(buf),
      pool,
    }
  }

  /// Full table the buffer decomposes into.
  #[inline]
  pub(crate) fn table_mut(&mut self) -> &mut [IoSliceRaw; IOV_BUF_LEN] {
    &mut self.buf.0
  }

  /// Address of the table the kernel reads.
  #[inline]
  pub(crate) fn as_ptr(&self) -> *const IoSliceRaw {
    self.buf.0.as_ptr()
  }
}

impl Drop for PooledIov {
  fn drop(&mut self) {
    // SAFETY: `buf` is initialized once in `new` and taken exactly once here,
    // because this owner is dropping.
    let buf = unsafe { ManuallyDrop::take(&mut self.buf) };
    self.pool.borrow_mut().give_iov(buf);
  }
}

/// One entry of a staged scatter/gather table.
///
/// Read and write tables differ only in the entry type, so one staging helper
/// serves both and names the entry through this shared trait.
pub(crate) trait IovSlot: Copy + 'static {
  /// Entry with a null address and zero length.
  const EMPTY: Self;
}

impl IovSlot for IoSliceRaw {
  const EMPTY: Self = Self::EMPTY;
}

impl IovSlot for IoSliceMutRaw {
  const EMPTY: Self = Self::EMPTY;
}

/// Scratch storage that lends one fixed-address scatter/gather table.
pub(crate) trait IovPool {
  /// Entry type the lent table holds.
  type Entry: IovSlot;

  /// Takes one table from `pool`, allocating when the pool is empty.
  fn take(pool: PoolRef) -> Self;

  /// Full table the buffer decomposes into.
  fn entry_mut(&mut self) -> &mut [Self::Entry; IOV_BUF_LEN];

  /// Address of the table the kernel reads.
  fn entry_ptr(&self) -> *const Self::Entry;
}

impl IovPool for PooledIovMut {
  type Entry = IoSliceMutRaw;

  #[inline]
  fn take(pool: PoolRef) -> Self {
    Self::new(pool)
  }

  #[inline]
  fn entry_mut(&mut self) -> &mut [Self::Entry; IOV_BUF_LEN] {
    self.table_mut()
  }

  #[inline]
  fn entry_ptr(&self) -> *const Self::Entry {
    self.as_ptr()
  }
}

impl IovPool for PooledIov {
  type Entry = IoSliceRaw;

  #[inline]
  fn take(pool: PoolRef) -> Self {
    Self::new(pool)
  }

  #[inline]
  fn entry_mut(&mut self) -> &mut [Self::Entry; IOV_BUF_LEN] {
    self.table_mut()
  }

  #[inline]
  fn entry_ptr(&self) -> *const Self::Entry {
    self.as_ptr()
  }
}

/// Where one scatter/gather table lives while its request runs.
pub(crate) enum IovTable<P: IovPool> {
  /// Entries copied into the slot context overlay.
  Inline,
  /// Table borrowed from the driver scratch pool.
  Pooled(P),
  /// Table allocated for this request.
  Heap(Box<[P::Entry]>),
}

impl<P: IovPool> IovTable<P> {
  /// Address of the table the kernel reads.
  #[inline]
  pub(crate) fn table_ptr(
    &self,
    slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> *const iovec {
    match self {
      Self::Inline => slot_ctx_ptr.cast::<iovec>().cast_const(),
      Self::Pooled(table) => table.entry_ptr().cast::<iovec>(),
      Self::Heap(table) => table.as_ptr().cast::<iovec>(),
    }
  }
}

/// Stages the scatter/gather table of one request and decomposes its buffer.
///
/// A table of at most [`INLINE_IOV_CNT`] entries travels in the slot context
/// overlay, a small table borrows a pooled buffer so a repeated transfer pays
/// no allocation, and a large one allocates for the request. `split` decomposes
/// the buffer into the staged entries and returns its owner token together
/// with the number of entries written.
pub(crate) fn stage_iov<P, T>(
  pool: PoolRef,
  seg_cnt: usize,
  use_inline: bool,
  slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  split: impl FnOnce(&mut [P::Entry]) -> (T, usize),
) -> (T, IovTable<P>, usize)
where
  P: IovPool,
{
  if use_inline && seg_cnt <= INLINE_IOV_CNT {
    let mut iov = [P::Entry::EMPTY; INLINE_IOV_CNT];
    let (raw, written) = split(&mut iov[..seg_cnt]);
    // SAFETY: the slot context holds at least
    // `size_of::<[P::Entry; INLINE_IOV_CNT]>()` bytes with a matching
    // alignment, as asserted for both entry types above, and `iov` is a live
    // local the copy reads from.
    unsafe {
      ptr::copy_nonoverlapping(
        (&raw const iov).cast::<u8>(),
        slot_ctx_ptr.cast::<u8>(),
        size_of::<[P::Entry; INLINE_IOV_CNT]>(),
      );
    }
    (raw, IovTable::Inline, written)
  } else if seg_cnt <= IOV_BUF_LEN {
    let mut table = P::take(pool);
    let (raw, written) = split(table.entry_mut());
    (raw, IovTable::Pooled(table), written)
  } else {
    // The entry points reject a vector beyond the kernel table, so the full
    // count stages here.
    let mut heap_li = vec![P::Entry::EMPTY; seg_cnt];
    let (raw, written) = split(&mut heap_li);
    heap_li.truncate(written);
    (raw, IovTable::Heap(heap_li.into_boxed_slice()), written)
  }
}
