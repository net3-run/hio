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
//! The implementation is entirely safe Rust: slots are `Option<T>` values in a
//! boxed page, and the occupancy map is a plain integer. It therefore carries no
//! provenance question for Miri to answer.

use alloc::{boxed::Box, vec::Vec};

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
  /// Bit `i` is set while slot `i` holds a value.
  occ: u64,
  /// Bit `i` is set once slot `i` exhausted its generation and stays vacant.
  retired: u64,
  /// Generation of every slot, live or awaiting its next handout.
  gen_li: [u32; PAGE_SLOT_CNT],
  /// Live values; a clear occupancy bit leaves the entry `None`.
  val_li: [Option<T>; PAGE_SLOT_CNT],
}

impl<T> Page<T> {
  /// Builds a page whose slots all carry `gen`.
  fn new(r#gen: u32) -> Self {
    Self {
      occ: 0,
      retired: 0,
      gen_li: [r#gen; PAGE_SLOT_CNT],
      val_li: [const { None }; PAGE_SLOT_CNT],
    }
  }

  /// Slots that may still receive a value.
  #[inline]
  fn free_mask(&self) -> u64 {
    !(self.occ | self.retired)
  }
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
      live_cnt: 0,
      page_cnt: 0,
      gen_floor: 1,
    }
  }

  /// Takes one free slot from an available page, or opens a page.
  ///
  /// A page released by [`PagedGenSlab::reclaim_idle`] leaves a hole in the
  /// directory; the hole is re-opened before the directory grows, so a table
  /// whose population shrank and grew again reuses the same page indices.
  #[inline]
  fn alloc_slot(&mut self) -> (usize, usize) {
    if let Some(pair) = self.pop_free_slot() {
      return pair;
    }
    match self.page_li.iter().position(Option::is_none) {
      Some(page_idx) => (page_idx, 0),
      None => self.open_page(),
    }
  }

  /// Pops a page with a free slot and returns it with that slot's index.
  fn pop_free_slot(&mut self) -> Option<(usize, usize)> {
    while let Some(page_idx) = self.avail_li.pop() {
      let Some(Some(page)) = self.page_li.get(page_idx) else {
        continue;
      };
      let free = page.free_mask();
      if free == 0 {
        continue;
      }
      return Some((page_idx, free.trailing_zeros() as usize));
    }
    None
  }

  /// Appends an empty page and returns its index with slot zero.
  #[cold]
  fn open_page(&mut self) -> (usize, usize) {
    let page_idx = self.page_li.len();
    // A key packs the whole index into `u32`, so the last page may not start
    // past the representable slot range. The bound is far beyond any real
    // connection count; rejecting it keeps every key exact.
    assert!(
      page_idx <= u32::MAX as usize / PAGE_SLOT_CNT,
      "page index overflows the slot key"
    );
    self.page_li.push(Some(Box::new(Page::new(self.gen_floor))));
    self.page_cnt += 1;
    (page_idx, 0)
  }

  /// Borrows a page for an insertion, opening a released entry again.
  fn page_for_insert(&mut self, page_idx: usize) -> &mut Page<T> {
    self.page_li[page_idx]
      .get_or_insert_with(|| {
        self.page_cnt += 1;
        Box::new(Page::new(self.gen_floor))
      })
      .as_mut()
  }

  /// Binds `val` to a free slot and returns its generation-guarded key.
  pub fn insert(&mut self, val: T) -> SlabKey {
    let (page_idx, local_idx) = self.alloc_slot();
    // The generation and the remaining free slots are read from the same
    // mutable borrow that stores the value, so a second lookup of the page is
    // never needed on the insertion path.
    let (r#gen, has_free) = {
      let page = self.page_for_insert(page_idx);
      page.occ |= 1u64 << local_idx;
      page.val_li[local_idx] = Some(val);
      (page.gen_li[local_idx], page.free_mask() != 0)
    };
    self.live_cnt += 1;
    if has_free {
      self.avail_li.push(page_idx);
    }
    // `open_page` bounds the page count, so the product stays inside `u32`.
    let index = (page_idx * PAGE_SLOT_CNT + local_idx) as u32;
    SlabKey::new(index, r#gen)
  }

  /// Resolves a key to the value its slot holds, if the generation matches.
  #[inline]
  pub fn get(&self, key: SlabKey) -> Option<&T> {
    let (page_idx, local_idx) = split_index(key.index as usize);
    let page = self.page_li.get(page_idx)?.as_ref()?;
    if page.occ & (1u64 << local_idx) == 0 || page.gen_li[local_idx] != key.r#gen {
      return None;
    }
    page.val_li[local_idx].as_ref()
  }

  /// Resolves a key to the mutable value its slot holds.
  #[inline]
  pub fn get_mut(&mut self, key: SlabKey) -> Option<&mut T> {
    let (page_idx, local_idx) = split_index(key.index as usize);
    let page = self.page_li.get_mut(page_idx)?.as_mut()?;
    if page.occ & (1u64 << local_idx) == 0 || page.gen_li[local_idx] != key.r#gen {
      return None;
    }
    page.val_li[local_idx].as_mut()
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
    let val = page.val_li[local_idx].take()?;
    page.occ &= !(1u64 << local_idx);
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

  /// Releases every completely empty page and trims trailing empty entries.
  ///
  /// A page that still holds a retired slot or reached `u32::MAX` is kept,
  /// because re-opening it would either revive a retired slot or poison the
  /// generation floor for every later page. Returns the number of pages
  /// returned to the allocator.
  pub fn reclaim_idle(&mut self) -> usize {
    let mut freed = 0usize;
    for slot in &mut self.page_li {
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
    // Indices of the dropped pages may still sit in the free list, so it is
    // rebuilt from the surviving pages instead of filtered entry by entry.
    self.avail_li.clear();
    for (page_idx, slot) in self.page_li.iter().enumerate() {
      if slot.as_ref().is_some_and(|page| page.free_mask() != 0) {
        self.avail_li.push(page_idx);
      }
    }
    trim_vec(&mut self.avail_li);
    freed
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
        BitIter(page.occ).filter_map(move |local_idx| {
          let val = page.val_li[local_idx].as_ref()?;
          Some((
            SlabKey::new((base + local_idx) as u32, page.gen_li[local_idx]),
            val,
          ))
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
          .filter_map(move |(local_idx, (val, &r#gen))| {
            if occ & (1u64 << local_idx) == 0 {
              return None;
            }
            Some((
              SlabKey::new((base + local_idx) as u32, r#gen),
              val.as_mut()?,
            ))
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
