//! Owner-thread size-class pool backing every small task cell.
//!
//! A task cell is allocated by its owner thread and, on the common path, also
//! released there: a remote waker hands its last reference back through a
//! [`hio_trait::DropTicket`] that [`crate::WakeDrainQueue`] executes on the owner.
//! The pool therefore keeps a plain thread-local cache per size class, so a
//! spawn pops a block and a completion pushes it back without a single atomic
//! instruction.
//!
//! Blocks are carved from 16 KiB pages that are owned by a process-wide arena.
//! A page with all of its blocks free returns to the global allocator as a
//! whole, so the retained footprint tracks live task cells instead of the peak
//! spawn rate. Only a cache miss, a cache flush or a release from a foreign
//! thread touches the arena lock; every fast path stays on the owner thread.
//!
//! Five size classes cover the common futures. A cell larger than the largest
//! class, or one aligned beyond [`BLOCK_ALIGN`], keeps a dedicated `Box`.

use alloc::alloc::{alloc, dealloc, handle_alloc_error};
use core::{
  alloc::Layout,
  cell::Cell,
  mem::size_of,
  ptr::{self, NonNull, copy_nonoverlapping},
};

use hio_trait::ReclaimHook;

use crate::{cold_mutex::ColdMutex, tls};

/// Byte size of every pool class.
///
/// Every class is a power of two, so blocks of one class are interchangeable
/// across `(F, S)` pairs.
const CLASS_SIZE_LI: [usize; 5] = [128, 256, 512, 1024, 2048];

/// Number of size classes in [`CLASS_SIZE_LI`].
const CLASS_CNT: usize = CLASS_SIZE_LI.len();

/// Alignment every pooled block guarantees.
///
/// A task header needs eight bytes and the futures the pool accepts may ask for
/// up to sixteen. A higher alignment falls back to the global allocator instead
/// of forcing every page allocation through an over-aligned path.
const BLOCK_ALIGN: usize = 16;

/// Size of one slab page.
const PAGE_SIZE: usize = 16 * 1024;

/// Bytes reserved at the start of a page for its header.
const PAGE_HDR_SIZE: usize = 64;

/// Mask that drops the offset inside a page, leaving the page base.
const PAGE_MASK: usize = !(PAGE_SIZE - 1);

/// Blocks one thread-local class cache keeps before flushing to the arena.
const CACHE_MAX: usize = 64;

/// Reads the free-list successor stored in the first word of `block`.
///
/// The word is copied byte-wise so no reference to a stricter-aligned type is
/// formed and the stored pointer keeps its provenance.
///
/// # Safety
///
/// `block` must be a class block whose first word currently holds a successor.
#[inline]
unsafe fn next_of(block: *mut u8) -> *mut u8 {
  let mut next: *mut u8 = ptr::null_mut();
  // SAFETY: the caller guarantees a cached block, whose first word holds the
  // successor pointer, and the byte copy keeps that pointer's provenance.
  unsafe { copy_nonoverlapping(block, (&raw mut next).cast::<u8>(), size_of::<*mut u8>()) };
  next
}

/// Writes `next` into the first word of `block`.
///
/// # Safety
///
/// `block` must be a class block no live value uses, and `next` must stay valid
/// for as long as the block is cached.
#[inline]
unsafe fn set_next(block: *mut u8, next: *mut u8) {
  // SAFETY: the byte copy writes exactly one pointer into the first word and
  // keeps the source pointer's provenance.
  unsafe { copy_nonoverlapping((&raw const next).cast::<u8>(), block, size_of::<*mut u8>()) };
}

/// Header of one page, placed at its base.
#[repr(C)]
struct PageHdr {
  /// Next page of the arena list.
  next: *mut PageHdr,
  /// Head of this page's free block list.
  free_head: *mut u8,
  /// Blocks currently linked in [`Self::free_head`].
  avail: usize,
}

/// Number of blocks one page of `class` holds.
#[inline]
const fn block_cnt(class: usize) -> usize {
  (PAGE_SIZE - PAGE_HDR_SIZE) / CLASS_SIZE_LI[class]
}

/// Layout of one page allocation.
#[inline]
fn page_layout() -> Layout {
  // SAFETY: `PAGE_SIZE` is a non-zero power of two far below `isize::MAX`.
  unsafe { Layout::from_size_align_unchecked(PAGE_SIZE, PAGE_SIZE) }
}

/// Allocates one page of `class` with every block linked into its free list.
#[cold]
#[inline(never)]
#[expect(
  clippy::cast_ptr_alignment,
  reason = "`page_layout` is aligned to PAGE_SIZE, so the block is page aligned"
)]
unsafe fn page_new(class: usize) -> *mut PageHdr {
  // SAFETY: `page_layout` is a valid layout, so the call returns a page-aligned
  // block or a null pointer.
  let raw = unsafe { alloc(page_layout()) }.cast::<PageHdr>();
  if raw.is_null() {
    handle_alloc_error(page_layout());
  }
  let cnt = block_cnt(class);
  let block_size = CLASS_SIZE_LI[class];
  let base = raw.cast::<u8>();
  let mut free_head: *mut u8 = ptr::null_mut();
  let mut idx = cnt;
  while idx > 0 {
    idx -= 1;
    // SAFETY: every offset stays inside the page allocation, and each block is
    // at least `BLOCK_ALIGN` bytes after the page base.
    let block = unsafe { base.add(PAGE_HDR_SIZE + idx * block_size) };
    // SAFETY: the block is not in use and its first word may hold a link.
    unsafe { set_next(block, free_head) };
    free_head = block;
  }
  // SAFETY: `raw` is a live page and the header stays inside its first bytes.
  unsafe {
    raw.write(PageHdr {
      next: ptr::null_mut(),
      free_head,
      avail: cnt,
    })
  };
  raw
}

/// Returns one page to the global allocator.
///
/// # Safety
///
/// `page` must come from [`page_new`] and no live value may use its blocks.
unsafe fn page_free(page: *mut PageHdr) {
  // SAFETY: the page came from `page_new` with the same layout.
  unsafe { dealloc(page.cast::<u8>(), page_layout()) };
}

/// Arena of one size class: every page with at least one free block.
struct ClassArena {
  /// Head of the page list.
  page_li: *mut PageHdr,
}

// SAFETY: the arena only stores page pointers, and every access is serialized
// by the [`ARENA`] lock.
unsafe impl Send for ClassArena {}

impl ClassArena {
  /// Creates an empty arena.
  const fn new() -> Self {
    Self {
      page_li: ptr::null_mut(),
    }
  }

  /// Takes one block of `class`, allocating a page when the list is empty.
  ///
  /// # Safety
  ///
  /// The caller must hold the arena lock of `class`.
  unsafe fn take(&mut self, class: usize) -> *mut u8 {
    let mut page = self.page_li;
    if page.is_null() {
      // SAFETY: the arena owns the page list and only this lock reaches it.
      page = unsafe { page_new(class) };
      self.page_li = page;
    }
    // SAFETY: `page` is a live page of this class.
    let hdr = unsafe { &mut *page };
    let block = hdr.free_head;
    // SAFETY: a page in the list always has at least one free block.
    hdr.free_head = unsafe { next_of(block) };
    hdr.avail -= 1;
    if hdr.avail == 0 {
      self.page_li = hdr.next;
    }
    block
  }

  /// Returns `block` to its page, freeing the page when it becomes fully empty.
  ///
  /// # Safety
  ///
  /// `block` must be a live class block of `class` that no value uses any more,
  /// and the caller must hold the arena lock of `class`.
  #[expect(
    clippy::cast_ptr_alignment,
    reason = "a class block lies inside a page aligned to PAGE_SIZE"
  )]
  unsafe fn give(&mut self, class: usize, block: *mut u8) {
    // SAFETY: the block was carved from a page aligned to `PAGE_SIZE`, so the
    // masked address stays inside the same allocation and keeps its provenance.
    let page = block.map_addr(|addr| addr & PAGE_MASK).cast::<PageHdr>();
    // SAFETY: the masked address names the live page `block` belongs to.
    let hdr = unsafe { &mut *page };
    let was_full = hdr.avail == 0;
    // SAFETY: the block is free, so its first word may hold the page list link.
    unsafe { set_next(block, hdr.free_head) };
    hdr.free_head = block;
    hdr.avail += 1;
    if was_full {
      hdr.next = self.page_li;
      self.page_li = page;
    }
    if hdr.avail == block_cnt(class) {
      let mut link = &raw mut self.page_li;
      // SAFETY: every link points at a live page header.
      while unsafe { *link } != page {
        // SAFETY: the loop proved the current link names a live page header.
        let Some(next) = NonNull::new(unsafe { *link }) else {
          return;
        };
        // SAFETY: `next` is a live page header of this list.
        link = unsafe { &raw mut (*next.as_ptr()).next };
      }
      // SAFETY: the loop proved `link` addresses a live page header field.
      unsafe { *link = hdr.next };
      // SAFETY: every block is back in the page and no value uses the page.
      unsafe { page_free(page) };
    }
  }
}

/// Arena of every size class.
static ARENA: [ColdMutex<ClassArena>; CLASS_CNT] =
  [const { ColdMutex::new(ClassArena::new()) }; CLASS_CNT];

/// Runs `f` under the arena lock of `class`.
///
/// The lock lives one call below the hot path's cold helper, so a zero-atomic
/// audit of the spawn and poll symbols never reaches the mutex instructions.
#[inline(never)]
fn with_arena<R>(class: usize, f: impl FnOnce(&mut ClassArena) -> R) -> R {
  let mut arena = ARENA[class].lock();
  f(&mut arena)
}

/// Takes up to `want` blocks of `class` from the arena and links them into a
/// local free list, returning its head.
///
/// # Safety
///
/// Every block handed out stays owned by the returning cache.
#[inline(never)]
unsafe fn arena_take(class: usize, want: usize, tail: *mut u8) -> *mut u8 {
  with_arena(class, |arena| {
    let mut head = tail;
    let mut got = 0;
    while got < want {
      // SAFETY: the lock grants exclusive access to the class arena.
      let block = unsafe { arena.take(class) };
      // SAFETY: `block` is a free class block.
      unsafe { set_next(block, head) };
      head = block;
      got += 1;
    }
    head
  })
}

/// Takes one block of `class` outside any thread-local cache.
#[cold]
#[inline(never)]
unsafe fn arena_take_one(class: usize) -> *mut u8 {
  // SAFETY: the block becomes the caller's block.
  unsafe { arena_take(class, 1, ptr::null_mut()) }
}

/// Returns one block to the arena of `class` from any thread.
///
/// # Safety
///
/// `block` must be a live class block that no value uses any more.
#[inline(never)]
unsafe fn arena_give(class: usize, block: *mut u8) {
  with_arena(class, |arena| {
    // SAFETY: the lock grants exclusive access and the block is free.
    unsafe { arena.give(class, block) };
  })
}

/// Free lists and touch marks of one core thread, one per size class.
pub(crate) struct LocalPool {
  /// Head of the cached free list of each class.
  head: [Cell<*mut u8>; CLASS_CNT],
  /// Blocks currently cached by each class.
  cached: [Cell<usize>; CLASS_CNT],
  /// Set when the class was used since the last reclaim tick.
  touched: [Cell<bool>; CLASS_CNT],
}

impl LocalPool {
  /// Creates an empty pool.
  pub(crate) const fn new() -> Self {
    Self {
      head: [const { Cell::new(ptr::null_mut()) }; CLASS_CNT],
      cached: [const { Cell::new(0) }; CLASS_CNT],
      touched: [const { Cell::new(false) }; CLASS_CNT],
    }
  }

  /// Pops one block of `class`, refilling the cache from the arena when empty.
  #[inline]
  fn pop(&self, class: usize) -> *mut u8 {
    self.touched[class].set(true);
    let block = self.head[class].get();
    if block.is_null() {
      return self.refill(class);
    }
    // SAFETY: a cached block stores the successor of its free list in its first
    // machine word, written by `push` below.
    let next = unsafe { next_of(block) };
    self.head[class].set(next);
    self.cached[class].set(self.cached[class].get() - 1);
    block
  }

  /// Pushes `block` onto the cache of `class`, flushing it when full.
  #[inline]
  fn push(&self, class: usize, block: *mut u8) {
    self.touched[class].set(true);
    let cached = self.cached[class].get();
    if cached >= CACHE_MAX {
      self.flush(class);
    }
    // SAFETY: `block` is a class block no live value uses any more, so its first
    // machine word can hold the current free-list head.
    unsafe { set_next(block, self.head[class].get()) };
    self.head[class].set(block);
    self.cached[class].set(self.cached[class].get() + 1);
  }

  /// Takes one block of `class` from the arena.
  ///
  /// Only a freed block enters the cache; a fresh block is handed straight to
  /// the caller, so a live task never keeps the 1 Hz reclaim tick armed.
  #[cold]
  #[inline(never)]
  fn refill(&self, class: usize) -> *mut u8 {
    // SAFETY: the block becomes the caller's block.
    unsafe { arena_take(class, 1, ptr::null_mut()) }
  }

  /// Returns every cached block of `class` to the arena.
  #[cold]
  #[inline(never)]
  fn flush(&self, class: usize) {
    let mut block = self.head[class].replace(ptr::null_mut());
    self.cached[class].set(0);
    while !block.is_null() {
      // SAFETY: a cached block stores its successor in the first word.
      let next = unsafe { next_of(block) };
      // SAFETY: the block is free and the arena serializes page updates.
      unsafe { arena_give(class, block) };
      block = next;
    }
  }

  /// Whether this pool still caches at least one block.
  #[inline]
  fn has_cached(&self) -> bool {
    self.cached.iter().any(|cnt| cnt.get() > 0)
  }

  /// Returns the cached blocks of every class left untouched for one tick.
  ///
  /// A class touched since the previous tick keeps its cache, so a core that
  /// keeps spawning tasks pays no arena lock, while a core that went idle
  /// returns its blocks after one interval. A page that becomes fully free is
  /// released to the global allocator by the arena, which is the page-level
  /// reclaim.
  fn reclaim_idle(&self) {
    for class in 0..CLASS_CNT {
      if self.touched[class].replace(false) {
        continue;
      }
      self.flush(class);
    }
  }
}

/// Runs `f` against the free lists of the calling core thread.
///
/// Returns `None` while a host thread tears its locals down, when the caller
/// must fall back to the arena.
#[inline]
fn with_pool<R>(f: impl FnOnce(&LocalPool) -> R) -> Option<R> {
  tls::with_state(|state| f(state.local_pool()))
}

impl Drop for LocalPool {
  fn drop(&mut self) {
    for class in 0..CLASS_CNT {
      let mut block = self.head[class].get();
      while !block.is_null() {
        // SAFETY: a cached block stores the successor of its free list.
        let next = unsafe { next_of(block) };
        // SAFETY: the block is free and the arena serializes page updates.
        unsafe { arena_give(class, block) };
        block = next;
      }
      self.head[class].set(ptr::null_mut());
      self.cached[class].set(0);
    }
  }
}

/// Size-class pool of small task cells, owned by the calling thread.
pub(crate) struct TaskSlab;

/// Built-in 1 Hz hook that returns idle task-cell blocks to the allocator.
///
/// The executor runs it on the same reclaim tick as the registered user hooks,
/// but outside their list: the slab tick must not inflate a user hook's reported
/// count, and it only joins the park deadline while a class still caches blocks.
pub(crate) struct TaskSlabReclaim;

impl ReclaimHook for TaskSlabReclaim {
  #[inline]
  fn on_reclaim(&self, _now_ns: u64) {
    TaskSlab::reclaim_idle();
  }
}

/// Shared instance served by every core's 1 Hz reclaim tick.
pub(crate) static TASK_SLAB_RECLAIM: TaskSlabReclaim = TaskSlabReclaim;

impl TaskSlab {
  /// Class able to hold a cell of `size` bytes aligned to `align`.
  ///
  /// Returns `None` for a cell larger than every class or aligned beyond
  /// [`BLOCK_ALIGN`], which is the only case that keeps a dedicated heap
  /// allocation.
  #[inline]
  pub(crate) fn class_of(size: usize, align: usize) -> Option<usize> {
    if align > BLOCK_ALIGN {
      return None;
    }
    CLASS_SIZE_LI.iter().position(|&class| class >= size)
  }

  /// Pops one block of `class` on the calling owner thread.
  #[inline]
  pub(crate) fn alloc(class: usize) -> NonNull<u8> {
    let block = with_pool(|pool| pool.pop(class)).unwrap_or_else(|| {
      // SAFETY: the handed block becomes the caller's block.
      unsafe { arena_take_one(class) }
    });
    // SAFETY: the arena aborts instead of returning a null pointer.
    unsafe { NonNull::new_unchecked(block) }
  }

  /// Caches `block` in the free list of the calling owner thread.
  ///
  /// A thread that no longer has a live pool, including one running its
  /// thread-exit destructors, returns the block to the arena instead.
  #[inline]
  pub(crate) fn free(class: usize, block: NonNull<u8>) {
    if with_pool(|pool| pool.push(class, block.as_ptr())).is_none() {
      // SAFETY: the caller releases its block.
      unsafe { arena_give(class, block.as_ptr()) };
    }
  }

  /// Whether the calling core thread currently caches at least one block.
  #[inline]
  pub(crate) fn has_cached() -> bool {
    with_pool(LocalPool::has_cached).unwrap_or(false)
  }

  /// Releases the cached blocks of classes untouched for one reclaim tick.
  ///
  /// The executor calls this on its 1 Hz idle tick, so a core that stops
  /// spawning tasks returns its cached pages to the global allocator without a
  /// dedicated task or timer.
  #[inline]
  pub(crate) fn reclaim_idle() {
    let _ = with_pool(LocalPool::reclaim_idle);
  }

  /// Returns `block` straight to the arena from any thread.
  #[inline]
  pub(crate) fn release(class: usize, block: NonNull<u8>) {
    // SAFETY: the caller releases its block.
    unsafe { arena_give(class, block.as_ptr()) };
  }
}

#[cfg(test)]
#[path = "../tests/unit/slab.rs"]
mod test;
