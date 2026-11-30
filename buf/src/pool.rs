//! Five-size-class page-aligned arena buffer pool.
//!
//! Every size class owns whole page-aligned chunks mapped straight from the
//! kernel, and a `u64` free bitmap per chunk hands a block out or takes it back
//! with two bit operations and no atomic instruction. A [`PooledBuf`] never
//! exposes its whole chunk as one slice, so two buffers of the same chunk stay
//! independent allocations to Tree Borrows.
//!
//! [`BufPool::trim_idle_rss`] follows the high-water mark of each class with an
//! exponentially weighted moving average. A chunk that stayed completely idle
//! for enough low-frequency ticks is either unmapped (`munmap`,
//! `VirtualFree`) or, when the class must keep chunks, has its resident pages
//! dropped in place (`madvise`, `MEM_RESET`), so a burst of connections does not
//! pin the resident set at its historical peak.

use alloc::{
  boxed::Box,
  rc::{Rc, Weak},
  vec::Vec,
};
use core::{
  array,
  cell::{Cell, UnsafeCell},
  fmt::{self, Debug, Formatter},
  marker::PhantomData,
  mem::{ManuallyDrop, MaybeUninit, offset_of, take},
  ops::{Deref, DerefMut},
  ptr::{self, NonNull},
  slice::{from_raw_parts, from_raw_parts_mut},
};

use hio_trait::{BitDir, EwmaWatermark, IoBuf, IoBufMut, ReclaimHook, SetLen};

use crate::{
  LocalBuf,
  local::{RcShared, from_custom_shared},
  sys,
};

/// Number of size classes.
pub const CLASS_CNT: usize = 5;

/// Every size class in ascending order, indexed by `class as usize`.
const CLASS_LI: [SizeClass; CLASS_CNT] = [
  SizeClass::K1,
  SizeClass::K2,
  SizeClass::K4,
  SizeClass::K16,
  SizeClass::K64,
];

/// One block size served by the pool.
///
/// Blocks of a class share one size, so a returned block always fits the slot
/// it came from regardless of which buffer allocated it.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SizeClass {
  /// 1 KB blocks.
  K1 = 0,
  /// 2 KB blocks, sized for an Ethernet frame plus protocol headers.
  K2 = 1,
  /// 4 KB blocks.
  K4 = 2,
  /// 16 KB blocks.
  K16 = 3,
  /// 64 KB blocks.
  K64 = 4,
}

impl SizeClass {
  /// Bytes handed out per block.
  #[inline]
  pub const fn block_size(self) -> usize {
    match self {
      Self::K1 => 1024,
      Self::K2 => 2048,
      Self::K4 => 4096,
      Self::K16 => 16384,
      Self::K64 => 65536,
    }
  }

  /// Blocks carved out of one arena.
  #[inline]
  pub const fn block_per_arena(self) -> usize {
    match self {
      Self::K1 | Self::K2 | Self::K4 => 64,
      Self::K16 => 32,
      Self::K64 => 16,
    }
  }

  /// Bytes mapped per arena, always a whole number of 4 KB pages.
  #[inline]
  pub const fn arena_byte_len(self) -> usize {
    self.block_size() * self.block_per_arena()
  }

  /// Bit word whose set bits name the free blocks of a completely idle arena.
  #[inline]
  const fn full_mask(self) -> u64 {
    let cnt = self.block_per_arena();
    if cnt >= u64::BITS as usize {
      u64::MAX
    } else {
      (1u64 << cnt) - 1
    }
  }

  /// Smallest class that can hold `size` bytes.
  ///
  /// Returns `None` for a zero payload and for one larger than the biggest
  /// block, so the caller decides how to serve it.
  #[inline]
  pub const fn for_size(size: usize) -> Option<Self> {
    let class = if size == 0 {
      return None;
    } else if size <= Self::K1.block_size() {
      Self::K1
    } else if size <= Self::K2.block_size() {
      Self::K2
    } else if size <= Self::K4.block_size() {
      Self::K4
    } else if size <= Self::K16.block_size() {
      Self::K16
    } else if size <= Self::K64.block_size() {
      Self::K64
    } else {
      return None;
    };
    Some(class)
  }
}

/// Policy of one [`BufPool`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoolCfg {
  /// Arenas of a class that trimming never unmaps.
  min_keep_arena: usize,
  /// Consecutive idle ticks required before a class is trimmed.
  idle_tick_min: u32,
}

impl PoolCfg {
  /// Default policy: release every idle arena and trim after two idle ticks.
  #[inline]
  pub const fn new() -> Self {
    Self {
      min_keep_arena: 0,
      idle_tick_min: 2,
    }
  }

  /// Sets the number of arenas each class keeps mapped while idle.
  #[inline]
  pub const fn with_min_keep_arena(mut self, min: usize) -> Self {
    self.min_keep_arena = min;
    self
  }

  /// Sets the idle ticks a class must spend before trimming.
  #[inline]
  pub const fn with_idle_tick_min(mut self, min: u32) -> Self {
    self.idle_tick_min = min;
    self
  }

  /// Arenas of a class that trimming never unmaps.
  #[inline]
  pub const fn min_keep_arena(&self) -> usize {
    self.min_keep_arena
  }

  /// Consecutive idle ticks required before a class is trimmed.
  #[inline]
  pub const fn idle_tick_min(&self) -> u32 {
    self.idle_tick_min
  }
}

impl Default for PoolCfg {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// One mapped arena.
#[derive(Debug)]
struct ArenaSlot {
  /// Base of the mapping, or null once the arena was released.
  ptr: *mut u8,
  /// Bit `i` set when block `i` is free.
  free_mask: u64,
  /// Consecutive ticks this arena spent completely idle.
  idle_tick: u32,
  /// Whether the resident pages were already dropped in place.
  discarded: bool,
}

/// Address of block `slot_idx` inside the arena mapped at `base`.
///
/// # Safety
///
/// `base` must address a live arena of `class.arena_byte_len()` bytes and
/// `slot_idx` must stay below the block count of that class.
#[inline]
unsafe fn block_ptr(base: *mut u8, slot_idx: usize, block_size: usize) -> *mut u8 {
  // SAFETY: the caller keeps the arena alive and the block index stays inside
  // it, so the offset lands on the first byte of that block.
  unsafe { base.add(slot_idx * block_size) }
}

/// Arena state of one size class.
#[derive(Debug)]
struct ClassBucket {
  /// Arenas in index order; a released arena keeps a null base.
  arena_li: Vec<ArenaSlot>,
  /// Bit `1` when the arena has at least one free block, with the first word
  /// inlined so the common claim never loads a heap word.
  avail: BitDir,
  /// Bit `1` when the arena holds no mapping.
  vacant: BitDir,
  /// Blocks owned by live buffers.
  live_block_cnt: usize,
  /// Smoothed high-water mark of the live block count.
  watermark: EwmaWatermark,
  /// Arenas currently mapped.
  live_arena_cnt: usize,
}

impl ClassBucket {
  /// Creates a class with no arena.
  fn new() -> Self {
    Self {
      arena_li: Vec::new(),
      avail: BitDir::new(),
      vacant: BitDir::new(),
      live_block_cnt: 0,
      watermark: EwmaWatermark::new(),
      live_arena_cnt: 0,
    }
  }

  /// Claims the lowest free block of `class`.
  #[inline]
  fn take_block(&mut self, class: SizeClass) -> (NonNull<u8>, u32, u8) {
    let arena_idx = match self.avail.lowest() {
      Some(arena_idx) => arena_idx,
      None => self.open_arena(class),
    };
    debug_assert!(
      arena_idx < self.arena_li.len(),
      "an avail bit names a missing arena"
    );
    debug_assert!(
      u32::try_from(arena_idx).is_ok(),
      "arena index overflows u32"
    );
    // SAFETY: an available bit is cleared exactly when its arena runs out of
    // free blocks or is released, and `open_arena` returns the entry it just
    // appended or reopened, so the index stays inside `arena_li`.
    let (base, slot_idx, exhausted) = {
      // SAFETY: an available bit names an arena inside the directory, and this
      // `&mut self` borrow excludes every other access to it.
      let arena = unsafe { self.arena_li.get_unchecked_mut(arena_idx) };
      debug_assert!(arena.free_mask != 0, "an available arena has no free block");
      let slot_idx = arena.free_mask.trailing_zeros() as u8;
      arena.free_mask &= !(1u64 << slot_idx);
      arena.idle_tick = 0;
      arena.discarded = false;
      (arena.ptr, slot_idx, arena.free_mask == 0)
    };
    if exhausted {
      self.avail.clear(arena_idx);
    }
    self.live_block_cnt += 1;
    self.watermark.note(self.live_block_cnt);
    // SAFETY: the arena is a live mapping of `class.arena_byte_len()` bytes and
    // `slot_idx` names one block inside it.
    let ptr = unsafe { block_ptr(base, slot_idx as usize, class.block_size()) };
    // SAFETY: an arena block is a real mapping address, so the pointer is never
    // null, and `open_arena` rejects every index that does not fit `u32`.
    let block = unsafe { NonNull::new_unchecked(ptr) };
    (block, arena_idx as u32, slot_idx)
  }

  /// Maps a fresh arena, reusing a released directory entry when possible.
  ///
  /// This is the slow path of [`ClassBucket::take_block`]: it maps memory, so it
  /// stays out of line.
  #[cold]
  #[inline(never)]
  fn open_arena(&mut self, class: SizeClass) -> usize {
    let arena = ArenaSlot {
      ptr: sys::alloc_chunk(class.arena_byte_len()),
      free_mask: class.full_mask(),
      idle_tick: 0,
      discarded: false,
    };
    self.live_arena_cnt += 1;
    if let Some(idx) = self.vacant.lowest() {
      self.arena_li[idx] = arena;
      self.vacant.clear(idx);
      self.avail.set(idx);
      return idx;
    }
    let idx = self.arena_li.len();
    // A block carries its arena index as `u32`, so reject a directory that
    // cannot be addressed that way. Opening an arena maps memory, so this check
    // stays off the hot path.
    assert!(u32::try_from(idx).is_ok(), "arena index overflows u32");
    self.arena_li.push(arena);
    self.avail.set(idx);
    idx
  }

  /// Drops trailing released entries so the directory shrinks with the class.
  fn trim_tail(&mut self) {
    while self
      .arena_li
      .last()
      .is_some_and(|arena| arena.ptr.is_null())
    {
      self.arena_li.pop();
    }
    let arena_cnt = self.arena_li.len();
    self.avail.clear_from(arena_cnt);
    self.vacant.clear_from(arena_cnt);
  }

  /// Unmaps arena `idx` and clears its directory bits.
  ///
  /// Returns `false` when the entry already held no mapping. Every release path
  /// goes through this helper, so the bitmap bookkeeping and the unmapping stay
  /// in one place.
  fn unmap_arena(&mut self, class: SizeClass, idx: usize) -> bool {
    let base = {
      let arena = &mut self.arena_li[idx];
      let base = take(&mut arena.ptr);
      if base.is_null() {
        return false;
      }
      arena.free_mask = 0;
      arena.idle_tick = 0;
      arena.discarded = false;
      base
    };
    self.live_arena_cnt -= 1;
    self.avail.clear(idx);
    self.vacant.set(idx);
    // SAFETY: no block of the arena is live and no owner refers to the mapping;
    // the entry is nulled before the memory goes away.
    unsafe { sys::free_chunk(base, class.arena_byte_len()) };
    true
  }

  /// Unmaps every completely idle arena and returns how many were released.
  fn retire_idle(&mut self, class: SizeClass) -> usize {
    let full_mask = class.full_mask();
    let mut retired_cnt = 0;
    for idx in 0..self.arena_li.len() {
      let arena = &self.arena_li[idx];
      if arena.ptr.is_null() || arena.free_mask != full_mask {
        continue;
      }
      if self.unmap_arena(class, idx) {
        retired_cnt += 1;
      }
    }
    self.trim_tail();
    retired_cnt
  }

  /// Updates the high-water estimate and reclaims idle arenas.
  fn trim(&mut self, class: SizeClass, cfg: PoolCfg, now_ns: u64) -> usize {
    let target_block = self.watermark.observe(self.live_block_cnt, now_ns);
    let keep_arena = target_block
      .div_ceil(class.block_per_arena())
      .max(cfg.min_keep_arena());
    let full_mask = class.full_mask();
    let byte_len = class.arena_byte_len();
    let idle_tick_min = cfg.idle_tick_min();
    let mut reclaimed_cnt = 0;
    for idx in (0..self.arena_li.len()).rev() {
      {
        let arena = &mut self.arena_li[idx];
        if arena.ptr.is_null() {
          continue;
        }
        if arena.free_mask != full_mask {
          arena.idle_tick = 0;
          arena.discarded = false;
          continue;
        }
        arena.idle_tick = arena.idle_tick.saturating_add(1);
        if arena.idle_tick < idle_tick_min {
          continue;
        }
        if self.live_arena_cnt <= keep_arena {
          if !arena.discarded {
            let base = arena.ptr;
            // SAFETY: every block is free, so no live data depends on the range
            // and dropping its resident pages keeps the mapping usable. A
            // rejected hint leaves the flag clear so the next tick retries it.
            arena.discarded = unsafe { sys::discard_chunk(base, byte_len) };
          }
          continue;
        }
      }
      if self.unmap_arena(class, idx) {
        reclaimed_cnt += 1;
      }
    }
    self.trim_tail();
    reclaimed_cnt
  }

  /// Whether an idle pass could release one arena of `class`.
  ///
  /// A pass only touches an arena whose blocks are all free. Such an arena is
  /// either still resident and gets its pages dropped, or it was already
  /// discarded and only a pass above the keep floor can still unmap it. An
  /// arena holding one live block is never touched, so a pool in steady use
  /// reports nothing to reclaim.
  fn has_idle_arena(&self, class: SizeClass, cfg: PoolCfg) -> bool {
    let full_mask = class.full_mask();
    let above_floor = self.live_arena_cnt > cfg.min_keep_arena();
    self.arena_li.iter().any(|arena| {
      !arena.ptr.is_null() && arena.free_mask == full_mask && (!arena.discarded || above_floor)
    })
  }
}

/// Shared state behind every [`BufPool`] handle and [`PooledBuf`].
#[derive(Debug)]
struct PoolInner {
  /// Handles that still point at this pool.
  ///
  /// Kept first so a release reads it from the same cache line as the `Rc`
  /// counters and the leading fields of `bucket_li[0]`.
  handle_cnt: Cell<usize>,
  /// Trimming policy.
  cfg: PoolCfg,
  /// One bucket per [`SizeClass`], indexed by `class as usize`.
  ///
  /// The value is `!Send + !Sync`, so the cell is only reached from the owning
  /// thread, and every exclusive borrow ends inside the call that took it.
  bucket_li: [UnsafeCell<ClassBucket>; CLASS_CNT],
  /// Marks the value as neither `Send` nor `Sync`.
  _not_send: PhantomData<*mut ()>,
}

impl PoolInner {
  /// Raw pointer to the cell holding one class bucket.
  ///
  /// `PoolInner` is `!Send + !Sync`, so only the owning thread ever reaches
  /// it; callers turn the pointer into a reference for one call and drop it
  /// before borrowing the same class again, so a borrow never overlaps or
  /// re-enters.
  #[inline]
  fn bucket_ptr(&self, class: SizeClass) -> *mut ClassBucket {
    self.bucket_li[class as usize].get()
  }

  /// Claims one block of `class`.
  #[inline]
  fn take_block(&self, class: SizeClass) -> (NonNull<u8>, u32, u8) {
    // SAFETY: `PoolInner` is `!Send + !Sync`, so no other borrow exists on this
    // thread or any other. `ClassBucket::take_block` never calls external user
    // code and never drops an opaque user value, and it ends the borrow before
    // returning.
    unsafe { &mut *self.bucket_ptr(class) }.take_block(class)
  }

  /// Returns one block and unmaps its arena when the pool is already gone.
  #[inline]
  fn release_block(&self, class: SizeClass, arena_idx: u32, slot_idx: u8) {
    // Read the handle count first: it shares the hot cache line with the `Rc`
    // counters, and a live handle takes the exit below without ever touching
    // the idle state.
    let handle_gone = self.handle_cnt.get() == 0;
    // SAFETY: `PoolInner` is `!Send + !Sync`, so no other borrow exists. The
    // bucket work below never calls external user code and never drops an
    // opaque user value, so the borrow cannot re-enter, and it ends before this
    // method returns.
    let bucket = unsafe { &mut *self.bucket_ptr(class) };
    let idx = arena_idx as usize;
    let (was_empty, idle) = {
      // A live block keeps its arena listed and mapped, so an absent or
      // released entry cannot happen here; the check keeps a stale index
      // harmless anyway.
      let Some(arena) = bucket.arena_li.get_mut(idx) else {
        return;
      };
      if arena.ptr.is_null() {
        return;
      }
      let free_mask = arena.free_mask;
      let was_empty = free_mask == 0;
      arena.free_mask = free_mask | 1u64 << slot_idx;
      arena.discarded = false;
      let idle = handle_gone && arena.free_mask == class.full_mask();
      (was_empty, idle)
    };
    bucket.live_block_cnt = bucket.live_block_cnt.saturating_sub(1);
    // An arena that already had free blocks keeps its available bit set, so the
    // common return writes no bitmap word at all.
    if was_empty {
      bucket.avail.set(idx);
    }
    if idle {
      release_idle_arena(bucket, class, idx);
    }
  }
}

/// Unmaps an arena whose last block returned after every pool handle vanished.
#[cold]
#[inline(never)]
fn release_idle_arena(bucket: &mut ClassBucket, class: SizeClass, idx: usize) {
  // The last handle is gone and this arena is completely idle, so nothing can
  // ever reach it again: release the mapping instead of caching it.
  if bucket.unmap_arena(class, idx) {
    bucket.trim_tail();
  }
}

impl ReclaimHook for PoolInner {
  #[inline]
  fn on_reclaim(&self, now_ns: u64) {
    let _ = self.trim_idle_rss(now_ns);
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    CLASS_LI.iter().any(|&class| {
      // SAFETY: `PoolInner` is `!Send + !Sync`, so no other borrow exists, and
      // the shared borrow ends before the method returns.
      unsafe { &*self.bucket_ptr(class) }.has_idle_arena(class, self.cfg)
    })
  }
}

impl PoolInner {
  /// Releases idle arenas across every class and returns how many mappings
  /// were unmapped.
  fn trim_idle_rss(&self, now_ns: u64) -> usize {
    let mut reclaimed_cnt = 0;
    for class in CLASS_LI {
      // SAFETY: `PoolInner` is `!Send + !Sync`, so no other borrow exists.
      // `ClassBucket::trim` never calls external user code and never drops an
      // opaque user value, and it ends the borrow before returning.
      let bucket = unsafe { &mut *self.bucket_ptr(class) };
      reclaimed_cnt += bucket.trim(class, self.cfg, now_ns);
    }
    reclaimed_cnt
  }
}

impl Drop for PoolInner {
  fn drop(&mut self) {
    for class in CLASS_LI {
      let bucket = self.bucket_li[class as usize].get_mut();
      for idx in 0..bucket.arena_li.len() {
        // Every remaining mapping is owned by this value: the last handle and
        // the last buffer are gone.
        bucket.unmap_arena(class, idx);
      }
    }
  }
}

/// Handle to one five-class arena pool.
///
/// The pool is a single-core owner: the value is `!Send + !Sync`, and every
/// buffer it hands out carries a reference to the shared state, so a buffer may
/// outlive every handle and still return its block.
#[derive(Debug)]
pub struct BufPool {
  /// Shared state also referenced by every live buffer.
  inner: Rc<PoolInner>,
}

impl BufPool {
  /// Creates a pool with the default policy.
  #[inline]
  pub fn new() -> Self {
    Self::with_cfg(PoolCfg::new())
  }

  /// Creates a pool with an explicit policy.
  pub fn with_cfg(cfg: PoolCfg) -> Self {
    Self {
      inner: Rc::new(PoolInner {
        handle_cnt: Cell::new(1),
        cfg,
        bucket_li: array::from_fn(|_| UnsafeCell::new(ClassBucket::new())),
        _not_send: PhantomData,
      }),
    }
  }

  /// Trimming policy of this pool.
  #[inline]
  pub fn cfg(&self) -> PoolCfg {
    self.inner.cfg
  }

  /// Borrows one block of `class` with a zero visible length.
  #[inline]
  pub fn alloc(&self, class: SizeClass) -> PooledBuf {
    let pool = Rc::clone(&self.inner);
    let (ptr, arena_idx, slot_idx) = pool.take_block(class);
    PooledBuf {
      ptr,
      cap: class.block_size(),
      len: 0,
      pool,
      class,
      arena_idx,
      slot_idx,
    }
  }

  /// Borrows the smallest block that holds `size` bytes.
  ///
  /// Returns `None` for a zero payload or one beyond the biggest block.
  #[inline]
  pub fn alloc_for(&self, size: usize) -> Option<PooledBuf> {
    SizeClass::for_size(size).map(|class| self.alloc(class))
  }

  /// Releases idle arenas and returns how many mappings were unmapped.
  ///
  /// `now_ns` is a monotonic nanosecond reading; the estimate only compares it
  /// with the previous tick's reading, so the origin does not matter.
  pub fn trim_idle_rss(&self, now_ns: u64) -> usize {
    self.inner.trim_idle_rss(now_ns)
  }

  /// Weak reclaim hook bound to the shared pool state.
  ///
  /// The hook stays live for as long as any [`BufPool`] handle or pooled buffer
  /// exists, so a driver can register it without keeping a second
  /// `Rc<BufPool>` allocation alive just for the `Weak`.
  #[inline]
  pub fn reclaim_weak(&self) -> Weak<dyn ReclaimHook> {
    Rc::downgrade(&self.inner) as Weak<dyn ReclaimHook>
  }

  /// Blocks of `class` currently owned by a buffer.
  #[inline]
  pub fn live_block_cnt(&self, class: SizeClass) -> usize {
    // SAFETY: `PoolInner` is `!Send + !Sync`, so no other borrow exists, and
    // this shared borrow of pool-owned state ends before the method returns.
    unsafe { &*self.inner.bucket_ptr(class) }.live_block_cnt
  }

  /// Blocks currently owned by a buffer across every size class.
  ///
  /// Sums the per-class live counts, so a caller that accounts the resident
  /// pool sees one number instead of walking the classes itself.
  pub fn total_live_block_cnt(&self) -> usize {
    CLASS_LI
      .iter()
      .map(|&class| self.live_block_cnt(class))
      .sum()
  }

  /// Arenas of `class` currently mapped.
  #[inline]
  pub fn live_arena_cnt(&self, class: SizeClass) -> usize {
    // SAFETY: `PoolInner` is `!Send + !Sync`, so no other borrow exists, and
    // this shared borrow of pool-owned state ends before the method returns.
    unsafe { &*self.inner.bucket_ptr(class) }.live_arena_cnt
  }

  /// Arenas currently mapped across every class.
  pub fn total_arena_cnt(&self) -> usize {
    CLASS_LI
      .iter()
      .map(|&class| self.live_arena_cnt(class))
      .sum()
  }

  /// Bytes currently mapped across every class.
  pub fn mapped_byte_cnt(&self) -> usize {
    CLASS_LI
      .iter()
      .map(|&class| self.live_arena_cnt(class) * class.arena_byte_len())
      .sum()
  }
}

impl Clone for BufPool {
  fn clone(&self) -> Self {
    let cnt = self.inner.handle_cnt.get();
    self.inner.handle_cnt.set(cnt + 1);
    Self {
      inner: Rc::clone(&self.inner),
    }
  }
}

impl Default for BufPool {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for BufPool {
  fn drop(&mut self) {
    let cnt = self.inner.handle_cnt.get();
    debug_assert!(cnt > 0, "handle count underflows");
    let next = cnt.saturating_sub(1);
    self.inner.handle_cnt.set(next);
    if next != 0 {
      return;
    }
    // The pool itself is gone, so every completely idle arena is released at
    // once; a busy arena unmaps itself when its last buffer returns.
    for class in CLASS_LI {
      // SAFETY: `PoolInner` is `!Send + !Sync`, so no other borrow exists.
      // `ClassBucket::retire_idle` never calls external user code and never
      // drops an opaque user value, and it ends the borrow before returning.
      unsafe { &mut *self.inner.bucket_ptr(class) }.retire_idle(class);
    }
  }
}

impl ReclaimHook for BufPool {
  #[inline]
  fn on_reclaim(&self, now_ns: u64) {
    self.inner.on_reclaim(now_ns);
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    self.inner.has_reclaim()
  }
}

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
  boxed
    .pool
    .release_block(boxed.class, boxed.arena_idx, boxed.slot_idx);
}

/// Writable buffer borrowed from a [`BufPool`].
///
/// The block returns to its pool when the value, a frozen view, or a token is
/// dropped, so a cancelled operation cannot leak it. The value is
/// `!Send + !Sync` because the pool state is single-core.
pub struct PooledBuf {
  /// First byte of the block.
  ptr: NonNull<u8>,
  /// Bytes in the whole block.
  cap: usize,
  /// Visible initialized prefix.
  len: usize,
  /// Pool the block returns to.
  pool: Rc<PoolInner>,
  /// Class of the block.
  class: SizeClass,
  /// Arena the block came from.
  arena_idx: u32,
  /// Slot the block occupies inside its arena.
  slot_idx: u8,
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
    // SAFETY: this value is the only writer of its block, which spans `cap`
    // writable bytes, and a `MaybeUninit<u8>` has the same layout as a byte.
    unsafe { from_raw_parts_mut(self.ptr.as_ptr().cast::<MaybeUninit<u8>>(), self.cap) }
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
      .release_block(self.class, self.arena_idx, self.slot_idx);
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
