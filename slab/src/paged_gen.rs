//! Generation-guarded paged slot table for parked connections.
//!
//! An idle-connection registry keeps one value per parked socket and recycles
//! slots as connections come and go. This table splits that storage into
//! 64-slot pages so a page whose every slot was released can return to the
//! allocator, while a stable page index keeps an outstanding [`SlabKey`]
//! cheap to resolve. Every release advances the generation of its slot, so a
//! key handed out before the release can never reach the value of the next
//! occupant.
//!
//! Each page packs slots as `[MaybeUninit<T>; PAGE_SLOT_CNT]` guarded by a
//! 64-bit occupancy mask (`occ`) and a `Page::drop` guard that cleans up
//! remaining live slots on teardown, verified under Miri.

use alloc::{boxed::Box, vec::Vec};
use core::{
  convert::Infallible,
  mem::{MaybeUninit, needs_drop},
};

/// Number of slots in one page.
pub const PAGE_SLOT_CNT: usize = 64;

/// Generation-guarded slot handle.
///
/// The index names the slot and the generation proves the handle still owns the
/// value that slot held when the key was produced. A release advances the
/// generation, so an older key resolves to `None` even after the slot is reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SlabKey {
  /// Slot index across the whole table.
  index: u32,
  /// Generation the slot carried when the key was produced.
  r#gen: u32,
}

impl SlabKey {
  /// Builds a key from its index and generation.
  #[inline]
  pub const fn new(index: u32, r#gen: u32) -> Self {
    Self { index, r#gen }
  }

  /// Slot index across the whole table.
  #[inline]
  pub const fn index(self) -> u32 {
    self.index
  }

  /// Generation the slot carried when the key was produced.
  #[inline]
  pub const fn r#gen(self) -> u32 {
    self.r#gen
  }

  /// Packs the key into one word, with the generation in the high half.
  #[inline]
  pub const fn to_u64(self) -> u64 {
    ((self.r#gen as u64) << u32::BITS) | self.index as u64
  }

  /// Unpacks a word written by [`SlabKey::to_u64`].
  #[inline]
  pub const fn from_u64(raw: u64) -> Self {
    Self {
      index: raw as u32,
      r#gen: (raw >> u32::BITS) as u32,
    }
  }
}

/// One page of generation-guarded slots.
struct Page<T> {
  /// Bit `i` is set while slot `i` holds an initialized value.
  occ: u64,
  /// Bit `i` is set once slot `i` exhausted its generation and stays vacant.
  retired: u64,
  /// Generation of every slot, live or awaiting its next handout.
  gen_li: [u32; PAGE_SLOT_CNT],
  /// Slot storage; slot `i` is initialized iff bit `i` of [`Self::occ`] is set.
  val_li: [MaybeUninit<T>; PAGE_SLOT_CNT],
}

impl<T> Page<T> {
  /// Builds a page whose slots all carry `gen`.
  fn new(r#gen: u32) -> Self {
    Self {
      occ: 0,
      retired: 0,
      gen_li: [r#gen; PAGE_SLOT_CNT],
      val_li: [const { MaybeUninit::uninit() }; PAGE_SLOT_CNT],
    }
  }

  /// Slots that may still receive a value.
  #[inline]
  fn free_mask(&self) -> u64 {
    !(self.occ | self.retired)
  }
}

impl<T> Drop for Page<T> {
  fn drop(&mut self) {
    if needs_drop::<T>() {
      let mut occ = self.occ;
      self.occ = 0;
      while occ != 0 {
        let local_idx = occ.trailing_zeros() as usize;
        occ &= occ - 1;
        // SAFETY: `local_idx` was set in `self.occ`, meaning `val_li[local_idx]`
        // holds an initialized value not yet removed or dropped, and clearing
        // `self.occ` upfront prevents double-drops if a destructor unwinds.
        unsafe { self.val_li[local_idx].assume_init_drop() };
      }
    }
  }
}

/// Location of the next candidate slot before insertion mutates the table.
enum SlotSource {
  /// Existing live page popped from `avail_li`.
  Avail,
  /// Previously released hole popped from `hole_li`.
  Hole,
  /// Append a new page at the end of `page_li`.
  NewPage,
}

/// Reclaimable page table that hands out generation-guarded [`SlabKey`]s.
///
/// Pages are allocated on demand and released by [`PagedGenSlab::reclaim_idle`]
/// once every slot of a page is free, so a table that once held a burst of
/// connections shrinks back to the steady-state page count.
pub struct PagedGenSlab<T> {
  /// Pages in index order; a released page leaves `None` behind.
  page_li: Vec<Option<Box<Page<T>>>>,
  /// Page indices with at least one free slot; may repeat only transiently.
  avail_li: Vec<usize>,
  /// Released interior page indices in `page_li` ready for O(1) reuse.
  hole_li: Vec<usize>,
  /// Values currently bound to a slot.
  live_cnt: usize,
  /// Live pages currently allocated in `page_li`.
  page_cnt: usize,
  /// Generation every newly opened page starts from.
  gen_floor: u32,
}

impl<T> PagedGenSlab<T> {
  /// Creates an empty table.
  #[inline]
  pub const fn new() -> Self {
    Self {
      page_li: Vec::new(),
      avail_li: Vec::new(),
      hole_li: Vec::new(),
      live_cnt: 0,
      page_cnt: 0,
      gen_floor: 1,
    }
  }

  /// Resolves the next free `(source, page_idx, local_idx, r#gen)` without allocating
  /// a new page or modifying `occ`, so a fallible constructor can roll back at zero cost.
  #[inline]
  fn peek_slot(&mut self) -> (SlotSource, usize, usize, u32) {
    while let Some(&page_idx) = self.avail_li.last() {
      let Some(Some(page)) = self.page_li.get(page_idx) else {
        self.avail_li.pop();
        continue;
      };
      let free = page.free_mask();
      if free == 0 {
        self.avail_li.pop();
        continue;
      }
      let local_idx = free.trailing_zeros() as usize;
      return (
        SlotSource::Avail,
        page_idx,
        local_idx,
        page.gen_li[local_idx],
      );
    }
    while let Some(&page_idx) = self.hole_li.last() {
      if self.page_li.get(page_idx).is_some_and(Option::is_none) {
        return (SlotSource::Hole, page_idx, 0, self.gen_floor);
      }
      self.hole_li.pop();
    }
    let page_idx = self.page_li.len();
    // A key packs the whole index into `u32`, so the last page may not start
    // past the representable slot range. The bound is far beyond any real
    // connection count; rejecting it keeps every key exact.
    assert!(
      page_idx <= u32::MAX as usize / PAGE_SLOT_CNT,
      "page index overflows the slot key"
    );
    (SlotSource::NewPage, page_idx, 0, self.gen_floor)
  }

  /// Inserts a value constructed from its pre-assigned [`SlabKey`].
  ///
  /// If `f` returns `Err`, no page is opened, no occupancy bit changes, and the
  /// slot generation is left intact.
  pub fn try_insert_with<E>(
    &mut self,
    f: impl FnOnce(SlabKey) -> Result<T, E>,
  ) -> Result<SlabKey, E> {
    let (source, page_idx, local_idx, r#gen) = self.peek_slot();
    // `peek_slot` bounds `page_idx`, so the flat index fits in `u32`.
    let key = SlabKey::new((page_idx * PAGE_SLOT_CNT + local_idx) as u32, r#gen);
    let val = f(key)?;
    match source {
      SlotSource::Avail => {
        let _ = self.avail_li.pop();
      }
      SlotSource::Hole => {
        let _ = self.hole_li.pop();
      }
      SlotSource::NewPage => {
        self.page_li.push(Some(Box::new(Page::new(self.gen_floor))));
        self.page_cnt += 1;
      }
    }
    let has_free = {
      let page = self.page_li[page_idx]
        .get_or_insert_with(|| {
          self.page_cnt += 1;
          Box::new(Page::new(self.gen_floor))
        })
        .as_mut();
      page.val_li[local_idx].write(val);
      page.occ |= 1u64 << local_idx;
      page.free_mask() != 0
    };
    self.live_cnt += 1;
    if has_free {
      self.avail_li.push(page_idx);
    }
    Ok(key)
  }

  /// Binds `val` to a free slot and returns its generation-guarded key.
  #[inline]
  pub fn insert(&mut self, val: T) -> SlabKey {
    self
      .try_insert_with::<Infallible>(|_| Ok(val))
      .unwrap_or_else(|e| match e {})
  }

  /// Resolves a key to the value its slot holds, if the generation matches.
  #[inline]
  pub fn get(&self, key: SlabKey) -> Option<&T> {
    let (page_idx, local_idx) = split_index(key.index as usize);
    let page = self.page_li.get(page_idx)?.as_ref()?;
    if page.occ & (1u64 << local_idx) == 0 || page.gen_li[local_idx] != key.r#gen {
      return None;
    }
    // SAFETY: `page.occ` has bit `local_idx` set, so `val_li[local_idx]` is initialized.
    Some(unsafe { page.val_li[local_idx].assume_init_ref() })
  }

  /// Resolves a key to the mutable value its slot holds.
  #[inline]
  pub fn get_mut(&mut self, key: SlabKey) -> Option<&mut T> {
    let (page_idx, local_idx) = split_index(key.index as usize);
    let page = self.page_li.get_mut(page_idx)?.as_mut()?;
    if page.occ & (1u64 << local_idx) == 0 || page.gen_li[local_idx] != key.r#gen {
      return None;
    }
    // SAFETY: `page.occ` has bit `local_idx` set and `&mut self` grants unique access.
    Some(unsafe { page.val_li[local_idx].assume_init_mut() })
  }

  /// Releases the slot named by `key` and returns its value.
  ///
  /// A stale, retired or foreign key yields `None` and changes nothing. A
  /// successful release advances the slot generation, so a later handout of the
  /// same slot never reuses a generation that an old key still carries.
  pub fn remove(&mut self, key: SlabKey) -> Option<T> {
    let (page_idx, local_idx) = split_index(key.index as usize);
    let page = self.page_li.get_mut(page_idx)?.as_mut()?;
    if page.occ & (1u64 << local_idx) == 0 || page.gen_li[local_idx] != key.r#gen {
      return None;
    }
    let was_full = page.free_mask() == 0;
    // Clear occupancy first so a caller panic never causes `Page::drop` to double-drop.
    page.occ &= !(1u64 << local_idx);
    // SAFETY: bit `local_idx` was set and just cleared, leaving exclusive ownership here.
    let val = unsafe { page.val_li[local_idx].assume_init_read() };
    if page.gen_li[local_idx] == u32::MAX {
      // The generation cannot advance without aliasing an old key, so the slot
      // retires instead of being handed out again.
      page.retired |= 1u64 << local_idx;
    } else {
      page.gen_li[local_idx] += 1;
    }
    self.live_cnt -= 1;
    if was_full && page.free_mask() != 0 {
      // The page was absent from the free list while full; it rejoins it now
      // unless this removal retired the last slot.
      self.avail_li.push(page_idx);
    }
    Some(val)
  }

  /// Releases every completely empty page, invoking `on_free_page(page_idx)` for
  /// each freed page, and trims trailing empty directory entries.
  pub fn reclaim_idle_with(&mut self, mut on_free_page: impl FnMut(usize)) -> usize {
    let mut freed = 0usize;
    for (page_idx, slot) in self.page_li.iter_mut().enumerate() {
      let Some(page) = slot.as_ref() else {
        continue;
      };
      if page.occ != 0 || page.retired != 0 {
        continue;
      }
      // A re-opened page starts from the generation floor; raising it past every
      // generation the released page handed out keeps old keys unreachable.
      let max_gen = page.gen_li.iter().copied().max().unwrap_or(self.gen_floor);
      if max_gen == u32::MAX {
        continue;
      }
      self.gen_floor = self.gen_floor.max(max_gen);
      *slot = None;
      on_free_page(page_idx);
      freed += 1;
    }
    if freed == 0 {
      return 0;
    }
    self.page_cnt -= freed;
    while self.page_li.last().is_some_and(Option::is_none) {
      self.page_li.pop();
    }
    trim_vec(&mut self.page_li);
    // Rebuild both free-slot and interior-hole indices in one linear pass over
    // the trimmed directory so stale entries cannot linger.
    self.avail_li.clear();
    self.hole_li.clear();
    for (page_idx, slot) in self.page_li.iter().enumerate() {
      match slot.as_ref() {
        Some(page) if page.free_mask() != 0 => self.avail_li.push(page_idx),
        Some(_) => {}
        None => self.hole_li.push(page_idx),
      }
    }
    trim_vec(&mut self.avail_li);
    trim_vec(&mut self.hole_li);
    freed
  }

  /// Releases every completely empty page and trims trailing empty entries.
  ///
  /// A page that still holds a retired slot or reached `u32::MAX` is kept,
  /// because re-opening it would either revive a retired slot or poison the
  /// generation floor for every later page. Returns the number of pages
  /// returned to the allocator.
  #[inline]
  pub fn reclaim_idle(&mut self) -> usize {
    self.reclaim_idle_with(|_| {})
  }

  /// Number of values currently bound to a slot.
  #[inline]
  pub fn len(&self) -> usize {
    self.live_cnt
  }

  /// Whether every slot is free.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.live_cnt == 0
  }

  /// Number of slots the current page directory addresses.
  #[inline]
  pub fn capacity(&self) -> usize {
    self.page_li.len() * PAGE_SLOT_CNT
  }

  /// Number of pages currently held by the table.
  #[inline]
  pub fn page_cnt(&self) -> usize {
    self.page_cnt
  }

  /// Iterates the live values together with the keys that name them.
  pub fn iter(&self) -> impl Iterator<Item = (SlabKey, &T)> {
    self
      .page_li
      .iter()
      .enumerate()
      .filter_map(move |(page_idx, slot)| {
        let page = slot.as_deref()?;
        (page.occ != 0).then_some((page_idx, page))
      })
      .flat_map(|(page_idx, page)| {
        let base = page_idx * PAGE_SLOT_CNT;
        BitIter(page.occ).map(move |local_idx| {
          // SAFETY: `local_idx` was yielded by `BitIter(page.occ)`, so `val_li[local_idx]` is initialized.
          let val = unsafe { page.val_li[local_idx].assume_init_ref() };
          (
            SlabKey::new((base + local_idx) as u32, page.gen_li[local_idx]),
            val,
          )
        })
      })
  }

  /// Mutable sibling of [`PagedGenSlab::iter`].
  pub fn iter_mut(&mut self) -> impl Iterator<Item = (SlabKey, &mut T)> {
    self
      .page_li
      .iter_mut()
      .enumerate()
      .filter_map(|(page_idx, slot)| {
        let page = slot.as_deref_mut()?;
        (page.occ != 0).then_some((page_idx, page))
      })
      .flat_map(|(page_idx, page)| {
        let occ = page.occ;
        let base = page_idx * PAGE_SLOT_CNT;
        page
          .val_li
          .iter_mut()
          .zip(page.gen_li.iter())
          .enumerate()
          .filter_map(move |(local_idx, (slot, &r#gen))| {
            if occ & (1u64 << local_idx) == 0 {
              return None;
            }
            // SAFETY: bit `local_idx` is set in `occ`, and each slot is yielded at most once.
            let val = unsafe { slot.assume_init_mut() };
            Some((SlabKey::new((base + local_idx) as u32, r#gen), val))
          })
      })
  }
}

impl<T> Default for PagedGenSlab<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// Iterator over set bit positions in a 64-bit page mask.
struct BitIter(u64);

impl Iterator for BitIter {
  type Item = usize;

  #[inline]
  fn next(&mut self) -> Option<Self::Item> {
    if self.0 == 0 {
      return None;
    }
    let idx = self.0.trailing_zeros() as usize;
    self.0 &= self.0 - 1;
    Some(idx)
  }
}

/// Shrinks an oversized directory or free list after idle pages are released.
#[inline]
fn trim_vec<U>(vec: &mut Vec<U>) {
  if (vec.is_empty() && vec.capacity() > 0)
    || (vec.capacity() > PAGE_SLOT_CNT && vec.len().saturating_mul(4) <= vec.capacity())
  {
    vec.shrink_to_fit();
  }
}

/// Splits a flat slot index into its page and page-local indices.
///
/// A key always carries an index produced by `insert`, so the local part stays
/// below [`PAGE_SLOT_CNT`].
#[inline]
const fn split_index(index: usize) -> (usize, usize) {
  (index / PAGE_SLOT_CNT, index % PAGE_SLOT_CNT)
}
