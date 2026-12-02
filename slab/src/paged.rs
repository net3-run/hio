//! Reclaimable 4KB micro page holding 64 in-flight slots.
//!
//! A page is allocated with its own 4KB alignment, so every slot address stays
//! fixed for the whole life of the page: a kernel overlay such as an
//! `OVERLAPPED` or an `iovec` keeps pointing at valid memory across growth,
//! reclamation and reuse of the surrounding directory.
//!
//! A two-level `u64` bitmap finds the lowest page with a free slot and the
//! lowest free slot inside it with two `trailing_zeros` instructions. A fully
//! free page (`free_mask == u64::MAX`) provably holds no in-flight kernel
//! reference, because an `Orphan` slot keeps its bit clear until the
//! completion arrives. Such a page is released by [`PagedSlab::reclaim_idle`],
//! and the next page opened at that directory entry starts every slot at
//! `gen_floor`, which is above every generation the released page ever handed
//! out. A late completion therefore cannot hit a recycled slot.
//!
//! Directory entries and bitmaps are only touched through raw pointers, so no
//! intermediate `&Page` is formed and Tree Borrows keeps sibling slot borrows
//! independent.

use alloc::{
  alloc::{Layout, alloc, dealloc, handle_alloc_error},
  vec::Vec,
};
use core::{
  marker::PhantomData,
  mem::{offset_of, size_of},
  ptr::{self, NonNull},
  task::Waker,
};

use hio_trait::{BitDir, EwmaWatermark, assert_align, assert_size};

use crate::slot::{InFlightSlot, SlotKey};

/// Number of in-flight slots in one 4KB page.
pub const SLOT_PER_PAGE: usize = 64;

/// Largest page count whose highest slot index still fits the `u32` key.
///
/// `MAX_PAGE_CNT * SLOT_PER_PAGE` is exactly `u32::MAX + 1`, so page
/// `MAX_PAGE_CNT` would start past the last representable index.
const MAX_PAGE_CNT: usize = ((u32::MAX as u64 + 1) / SLOT_PER_PAGE as u64) as usize;

/// One 4KB page of in-flight slots.
///
/// The page starts with its slot array, so the page address is also the address
/// of slot zero and the whole allocation is exactly 4KB.
#[repr(C, align(4096))]
pub struct Page {
  slot_li: [InFlightSlot; SLOT_PER_PAGE],
}

assert_size!(Page, 4096);
assert_align!(Page, 4096);
const _: () = assert!(offset_of!(Page, slot_li) == 0);

/// Allocates one page and initializes every slot with `init_gen`.
///
/// Slots are written through a raw pointer one by one, so no 4KB temporary is
/// ever built on the stack.
fn alloc_page(init_gen: u32) -> *mut Page {
  let layout = Layout::new::<Page>();
  // SAFETY: a `Page` is 4KB, so `layout` has a non-zero size, which is the only
  // precondition of `alloc`.
  let raw_ptr = unsafe { alloc(layout) };
  let Some(page_nn) = NonNull::new(raw_ptr) else {
    handle_alloc_error(layout);
  };
  // `NonNull::cast` retypes the aligned allocation without the alignment-raising
  // pointer cast that the allocator's `*mut u8` would otherwise need.
  let page_ptr = page_nn.cast::<Page>().as_ptr();
  let slot_base = page_ptr.cast::<InFlightSlot>();
  for slot_idx in 0..SLOT_PER_PAGE {
    // SAFETY: the fresh allocation owns `SLOT_PER_PAGE` slot-sized places and
    // `slot_idx` stays in range, so this writes one still uninitialized slot.
    unsafe { slot_base.add(slot_idx).write(InFlightSlot::new(init_gen)) };
  }
  page_ptr
}

/// Drops every slot of a page and releases the 4KB allocation.
///
/// # Safety
///
/// `page_ptr` must come from [`alloc_page`] and must not be used afterwards.
unsafe fn dealloc_page(page_ptr: *mut Page) {
  let slot_base = page_ptr.cast::<InFlightSlot>();
  for slot_idx in 0..SLOT_PER_PAGE {
    // SAFETY: every slot of a page from `alloc_page` is live, and each one is
    // dropped exactly once by the caller.
    unsafe { slot_base.add(slot_idx).drop_in_place() };
  }
  // SAFETY: `page_ptr` was allocated with the layout of `Page` and is released
  // here once.
  unsafe { dealloc(page_ptr.cast::<u8>(), Layout::new::<Page>()) };
}

/// Returns the address of slot `local_idx` inside `page_ptr`.
///
/// # Safety
///
/// `page_ptr` must address a live page and `local_idx` must stay below
/// [`SLOT_PER_PAGE`].
#[inline]
unsafe fn slot_ptr(page_ptr: *mut Page, local_idx: usize) -> *mut InFlightSlot {
  debug_assert!(local_idx < SLOT_PER_PAGE);
  // SAFETY: the page owns `SLOT_PER_PAGE` slots and `local_idx` is in range, so
  // the offset stays inside the allocation. Only a slot pointer is formed here,
  // never a `&Page`, so sibling slots keep independent borrow stacks.
  unsafe { page_ptr.cast::<InFlightSlot>().add(local_idx) }
}

/// One directory entry: the page address and the free-slot bitmap.
///
/// Bit `i` of `free_mask` is `1` when slot `i` is free. An occupied, orphaned,
/// retired or not yet opened slot keeps its bit clear, so a full mask is the
/// reclaim proof.
struct PageDir {
  page_ptr: *mut Page,
  free_mask: u64,
}

/// Page-granular slot table that returns idle 4KB pages to the allocator.
///
/// The table is `!Send + !Sync`: pages hold `!Send` orphan payloads, so the
/// owner must stay on the core that created it.
pub struct PagedSlab {
  page_dir_li: Vec<PageDir>,
  /// Bit `1` when the page has at least one free slot.
  avail: BitDir,
  /// Bit `1` when the directory entry holds no page.
  vacant: BitDir,
  /// Generation every newly opened page starts from.
  gen_floor: u32,
  live_slot_cnt: usize,
  live_page_cnt: usize,
  /// Pages whose free mask is full, which an idle pass may release.
  idle_page_cnt: usize,
  min_keep_page: usize,
  /// Smoothed high-water mark of the live slot count.
  watermark: EwmaWatermark,
  _not_send: PhantomData<*mut ()>,
}

impl PagedSlab {
  /// Creates an empty table that always keeps one page open.
  #[inline]
  pub fn new() -> Self {
    Self::with_min_keep_page(1)
  }

  /// Creates an empty table that keeps at least `min_keep_page` pages open.
  pub fn with_min_keep_page(min_keep_page: usize) -> Self {
    Self {
      page_dir_li: Vec::new(),
      avail: BitDir::new(),
      vacant: BitDir::new(),
      gen_floor: 1,
      live_slot_cnt: 0,
      live_page_cnt: 0,
      idle_page_cnt: 0,
      min_keep_page,
      watermark: EwmaWatermark::new(),
      _not_send: PhantomData,
    }
  }

  /// Takes the lowest free slot of a live page, or opens one.
  #[inline]
  fn open_slot_page(&mut self) -> usize {
    match self.avail.lowest() {
      Some(page_idx) => page_idx,
      None => self.open_page(),
    }
  }

  /// Opens a page in a vacant directory entry, or appends a new one.
  ///
  /// The 4KB allocation and its 64 slot initializations are far off the hot
  /// path, so the function is kept out of line instead of bloating `alloc`.
  #[cold]
  #[inline(never)]
  fn open_page(&mut self) -> usize {
    if let Some(page_idx) = self.vacant.lowest() {
      let page_ptr = alloc_page(self.gen_floor);
      let dir = &mut self.page_dir_li[page_idx];
      dir.page_ptr = page_ptr;
      dir.free_mask = u64::MAX;
      self.vacant.clear(page_idx);
      self.avail.set(page_idx);
      self.live_page_cnt += 1;
      // A fresh page starts with every slot free; the caller claims one right
      // after this returns, which clears the count again.
      self.idle_page_cnt += 1;
      return page_idx;
    }
    let page_idx = self.page_dir_li.len();
    // The cap lives here, off the hot allocation path: every index of this page
    // then fits the `u32` slot key without a per-allocation check.
    assert!(page_idx < MAX_PAGE_CNT, "slot index overflow");
    let page_ptr = alloc_page(self.gen_floor);
    self.page_dir_li.push(PageDir {
      page_ptr,
      free_mask: u64::MAX,
    });
    self.avail.set(page_idx);
    self.live_page_cnt += 1;
    // See the reuse branch above: the claim that follows clears this again.
    self.idle_page_cnt += 1;
    page_idx
  }

  /// Allocates one slot and returns its generation-guarded key.
  ///
  /// # Panics
  /// Panics when the slot index would exceed `u32::MAX`, because a key index
  /// must fit the kernel user value.
  #[inline]
  pub fn alloc(&mut self, kind: u8, aux: u16) -> SlotKey {
    self.alloc_with_ptr(kind, aux).0
  }

  /// Allocates one slot and returns its key together with its address.
  ///
  /// The address is the one the allocation already computed, so a submission
  /// that immediately hands it to the kernel never resolves the key a second
  /// time through the directory and generation check of [`Self::get_ptr_checked`].
  ///
  /// # Panics
  /// Panics when the slot index would exceed `u32::MAX`, because a key index
  /// must fit the kernel user value.
  #[inline]
  pub fn alloc_with_ptr(&mut self, kind: u8, aux: u16) -> (SlotKey, NonNull<InFlightSlot>) {
    let page_idx = self.open_slot_page();
    // SAFETY: every bit of `avail` and `vacant` names a pushed directory
    // entry, so the page index just picked stays inside `page_dir_li` and
    // the bounds check is dead weight on the hot claim path.
    let dir = unsafe { self.page_dir_li.get_unchecked_mut(page_idx) };
    debug_assert!(dir.free_mask != 0, "available page has no free slot");
    let local_idx = dir.free_mask.trailing_zeros() as usize;
    let bit = 1u64 << local_idx;
    let new_mask = dir.free_mask & !bit;
    // A page that was completely free stops being an idle-pass candidate as
    // soon as this claim clears one bit. `open_page` counted a freshly opened
    // page, so the same decrement covers it.
    self.idle_page_cnt -= usize::from(dir.free_mask == u64::MAX);
    // The `avail` clear is issued before the free-mask store: nothing else
    // touches `word0` between the `lowest` pick and this clear, so the
    // compiler keeps the loaded word in a register instead of re-reading it
    // around a potentially aliasing store.
    if new_mask == 0 {
      self.avail.clear(page_idx);
    }
    dir.free_mask = new_mask;
    let page_ptr = dir.page_ptr;
    // SAFETY: `page_ptr` is a live page of this table and `local_idx` is the
    // free slot just claimed, so no other borrow of that slot exists. Only the
    // slot pointer is formed, never a `&Page`, so sibling slots keep
    // independent borrow stacks.
    let slot_nn = unsafe { NonNull::new_unchecked(slot_ptr(page_ptr, local_idx)) };
    // SAFETY: `slot_nn` addresses the live slot just claimed and nothing else
    // borrows it.
    let slot = unsafe { &mut *slot_nn.as_ptr() };
    slot.arm(kind, aux);
    let r#gen = slot.r#gen();
    self.live_slot_cnt += 1;
    self.watermark.note(self.live_slot_cnt);
    // `open_page` capped the directory at `MAX_PAGE_CNT`, so the product and
    // the slot offset stay below `u32::MAX + 1` and the cast never truncates.
    let idx = (page_idx * SLOT_PER_PAGE + local_idx) as u32;
    (SlotKey::new(idx, r#gen), slot_nn)
  }

  /// Releases the slot named by `key` and advances its generation.
  ///
  /// Returns `false` when the key does not name a live slot of the current
  /// generation. A slot whose generation is exhausted retires instead of
  /// returning to its page, so its bit stays clear and the page is never
  /// reclaimed.
  ///
  /// The slot may sit in any occupied state: a `Completed` slot returns to its
  /// page, an `Orphan` slot releases its payload first, and an operation the
  /// kernel never accepted may be freed while still `Submitted`. The caller
  /// must ensure the kernel no longer references the slot context before the
  /// free.
  ///
  /// The walk mirrors [`Self::get_ptr_checked`] inline instead of calling it,
  /// so the slot address comes from one bounds check and the returned bit is
  /// merged through [`Self::return_slot`].
  #[inline]
  pub fn free(&mut self, key: SlotKey) -> bool {
    let idx = key.idx as usize;
    let page_idx = idx / SLOT_PER_PAGE;
    let local_idx = idx % SLOT_PER_PAGE;
    // A reclaimed entry holds no page and an occupied slot keeps its bit
    // clear, so both rejects prove nothing else touched the entry. The entry
    // borrow ends at the copy, so the return below can take the table again.
    let Some(page_ptr) = self.page_dir_li.get(page_idx).map(|dir| dir.page_ptr) else {
      return false;
    };
    if page_ptr.is_null() {
      return false;
    }
    // SAFETY: the entry holds a live page and `local_idx` stays below the slot
    // count, so the computed address is a live slot. Only the slot pointer is
    // formed, never a `&Page`, so sibling slots keep independent borrow stacks.
    let mut slot_nn = unsafe { NonNull::new_unchecked(slot_ptr(page_ptr, local_idx)) };
    // SAFETY: `slot_nn` addresses a live slot; reading `gen` (4B) and `state_raw`
    // (1B) separately matches the store widths and avoids x86 STLF stalls.
    let slot_gen = unsafe { InFlightSlot::gen_raw(slot_nn) };
    // SAFETY: `slot_nn` addresses a live slot.
    let state_raw = unsafe { InFlightSlot::state_raw_ptr(slot_nn) };
    if slot_gen != key.r#gen || !InFlightSlot::raw_is_occupied(state_raw) {
      return false;
    }
    // SAFETY: the checks above proved the slot is occupied by `key` and `&mut
    // self` excludes every other borrow, so this borrow is exclusive.
    let reusable = unsafe { slot_nn.as_mut() }.reset_free();
    self.live_slot_cnt -= 1;
    if reusable {
      self.return_slot(page_idx, local_idx);
    }
    true
  }

  /// Returns the bit of a released slot to its page and refreshes the page
  /// bookkeeping.
  ///
  /// A page keeps its `avail` bit and idle-page membership while another slot
  /// stays free, so only a page leaving the full state needs those updates.
  #[inline]
  fn return_slot(&mut self, page_idx: usize, local_idx: usize) {
    // SAFETY: the caller reached the slot through this live directory entry, so
    // the index stays inside `page_dir_li`.
    let dir = unsafe { self.page_dir_li.get_unchecked_mut(page_idx) };
    let free_mask = dir.free_mask;
    let new_mask = free_mask | (1u64 << local_idx);
    dir.free_mask = new_mask;
    // The `avail` bit already holds while the page had another free slot, so
    // only a page leaving the full state needs the write.
    if free_mask == 0 {
      self.avail.set(page_idx);
    }
    // The returned bit was clear, so reaching the full mask is a transition
    // into a page the idle pass may release.
    self.idle_page_cnt += usize::from(new_mask == u64::MAX);
  }

  /// Harvests the completion result and frees the slot in one lookup when `Completed`.
  ///
  /// Returns `None` without freeing when the key does not match a completed
  /// live slot.
  #[inline]
  pub fn take_result_and_free(&mut self, key: SlotKey) -> Option<(i32, u32)> {
    let idx = key.idx as usize;
    let page_idx = idx / SLOT_PER_PAGE;
    let local_idx = idx % SLOT_PER_PAGE;
    // A reclaimed entry holds no page; the entry borrow ends at this copy.
    let page_ptr = self.page_dir_li.get(page_idx).map(|dir| dir.page_ptr)?;
    if page_ptr.is_null() {
      return None;
    }
    // SAFETY: `page_ptr` is a live page and `local_idx < SLOT_PER_PAGE`.
    let mut slot_nn = unsafe { NonNull::new_unchecked(slot_ptr(page_ptr, local_idx)) };
    // SAFETY: `slot_nn` addresses a live slot.
    let slot_gen = unsafe { InFlightSlot::gen_raw(slot_nn) };
    // SAFETY: `slot_nn` addresses a live slot.
    let state_raw = unsafe { InFlightSlot::state_raw_ptr(slot_nn) };
    if slot_gen != key.r#gen || !InFlightSlot::raw_is_completed(state_raw) {
      return None;
    }
    // SAFETY: `slot_gen` and `state_raw` proved the slot belongs to `key` and
    // is completed, and `&mut self` grants exclusive access.
    let slot = unsafe { slot_nn.as_mut() };
    let out = slot.take_result();
    let reusable = slot.reset_free();
    self.live_slot_cnt -= 1;
    if reusable {
      self.return_slot(page_idx, local_idx);
    }
    out
  }

  /// Resolves `idx` to the slot pointer of a live page entry.
  ///
  /// Returns `None` for an index outside the directory or an entry without a
  /// page; callers validate generation and occupied state from `gen_raw` and `state_raw_ptr`.
  #[inline]
  fn slot_nn_by_idx(&self, idx: usize) -> Option<NonNull<InFlightSlot>> {
    let page_idx = idx / SLOT_PER_PAGE;
    let local_idx = idx % SLOT_PER_PAGE;
    let dir = self.page_dir_li.get(page_idx)?;
    if dir.page_ptr.is_null() {
      return None;
    }
    // SAFETY: the entry holds a live page and `local_idx` stays below the slot
    // count, so the computed address is a live slot.
    Some(unsafe { NonNull::new_unchecked(slot_ptr(dir.page_ptr, local_idx)) })
  }

  /// Resolves `key` to a raw slot pointer without forming a reference.
  ///
  /// This is the address a driver hands to the kernel: it stays valid until the
  /// slot is freed, even while other pages are reclaimed.
  #[inline]
  pub fn get_ptr_checked(&self, key: SlotKey) -> Option<NonNull<InFlightSlot>> {
    let slot_nn = self.slot_nn_by_idx(key.idx as usize)?;
    // SAFETY: `slot_nn` addresses a live slot.
    let slot_gen = unsafe { InFlightSlot::gen_raw(slot_nn) };
    // SAFETY: `slot_nn` addresses a live slot.
    let state_raw = unsafe { InFlightSlot::state_raw_ptr(slot_nn) };
    if slot_gen != key.r#gen || !InFlightSlot::raw_is_occupied(state_raw) {
      return None;
    }
    Some(slot_nn)
  }

  /// Resolves `idx` to its key and slot pointer, proving the slot still sits at
  /// `expected_addr`.
  ///
  /// A completion reports the overlay address the kernel wrote, so the owner
  /// checks that the slot named by `idx` still owns that address before trusting
  /// the pointer. The slot pointer keeps the allocation provenance of the
  /// directory entry, so the comparison never turns an integer back into a
  /// pointer. A retired slot is rejected like a freed one.
  #[inline]
  pub fn lookup_idx_addr(
    &self,
    idx: u32,
    expected_addr: usize,
  ) -> Option<(SlotKey, NonNull<InFlightSlot>)> {
    let slot_nn = self.slot_nn_by_idx(idx as usize)?;
    if slot_nn.as_ptr().addr() != expected_addr {
      return None;
    }
    // SAFETY: `slot_nn_by_idx` proved the slot belongs to a live page.
    let state_raw = unsafe { InFlightSlot::state_raw_ptr(slot_nn) };
    if !InFlightSlot::raw_is_occupied(state_raw) {
      return None;
    }
    // SAFETY: `slot_nn` addresses a live slot.
    let slot_gen = unsafe { InFlightSlot::gen_raw(slot_nn) };
    Some((SlotKey::new(idx, slot_gen), slot_nn))
  }

  /// Shared view of the slot named by `key`.
  #[inline]
  pub fn get_checked(&self, key: SlotKey) -> Option<&InFlightSlot> {
    let slot_nn = self.get_ptr_checked(key)?;
    // SAFETY: the slot is occupied by `key` and stays at that address while the
    // returned borrow of `self` lives; no `&mut` to it can exist meanwhile.
    Some(unsafe { slot_nn.as_ref() })
  }

  /// Exclusive view of the slot named by `key`.
  #[inline]
  pub fn get_checked_mut(&mut self, key: SlotKey) -> Option<&mut InFlightSlot> {
    let slot_nn = self.get_ptr_checked(key)?;
    // SAFETY: `get_ptr_checked` proved the slot is occupied, and `&mut self`
    // excludes every other borrow of the table. Only this one slot is borrowed,
    // never the enclosing page.
    Some(unsafe { &mut *slot_nn.as_ptr() })
  }

  /// Releases fully free pages above the recent live water mark.
  ///
  /// `now_ns` is a monotonic nanosecond clock. The live count is smoothed with
  /// an integer EWMA, and pages beyond the smoothed need plus a quarter of it
  /// are returned to the allocator. A page is only released when every slot is
  /// free, so an in-flight page is never touched.
  pub fn reclaim_idle(&mut self, now_ns: u64) -> usize {
    let target_slot = self.watermark.observe(self.live_slot_cnt, now_ns);
    let keep_page = target_slot.div_ceil(SLOT_PER_PAGE).max(self.min_keep_page);
    let mut reclaimed_cnt = 0;
    for page_idx in (0..self.page_dir_li.len()).rev() {
      if self.live_page_cnt <= keep_page {
        break;
      }
      let page_ptr = {
        let dir = &self.page_dir_li[page_idx];
        // An orphan or retired slot keeps its bit clear, so a full mask is the
        // only safe reclaim proof.
        if dir.page_ptr.is_null() || dir.free_mask != u64::MAX {
          continue;
        }
        dir.page_ptr
      };
      let mut page_max_gen = 0_u32;
      for local_idx in 0..SLOT_PER_PAGE {
        // SAFETY: `page_ptr` is a live page and `local_idx` stays in range.
        let slot_nn = unsafe { NonNull::new_unchecked(slot_ptr(page_ptr, local_idx)) };
        // SAFETY: `slot_nn` addresses a live slot of this page.
        page_max_gen = page_max_gen.max(unsafe { InFlightSlot::gen_raw(slot_nn) });
      }
      // A page holding a retired slot keeps its bit clear, so it never reaches
      // this fully-free branch; the generation cap above bounds every slot, so
      // any fully free page can seed a fresh floor.
      self.gen_floor = self.gen_floor.max(page_max_gen);
      // SAFETY: the page is fully free, so no slot is borrowed and no kernel
      // reference remains; the entry is nulled right below.
      unsafe { dealloc_page(page_ptr) };
      {
        let dir = &mut self.page_dir_li[page_idx];
        dir.page_ptr = ptr::null_mut();
        dir.free_mask = 0;
      }
      self.avail.clear(page_idx);
      self.vacant.set(page_idx);
      self.live_page_cnt -= 1;
      // Only a fully free page reaches this branch, so it is exactly one the
      // idle counter holds.
      debug_assert!(
        self.idle_page_cnt > 0,
        "free page missing from the idle count"
      );
      self.idle_page_cnt -= 1;
      reclaimed_cnt += 1;
    }

    // Drop trailing vacant entries so the directory shrinks with the table.
    while self
      .page_dir_li
      .last()
      .is_some_and(|dir| dir.page_ptr.is_null())
    {
      self.page_dir_li.pop();
    }
    let page_cnt = self.page_dir_li.len();
    self.avail.clear_from(page_cnt);
    self.vacant.clear_from(page_cnt);
    reclaimed_cnt
  }

  /// Number of slots currently owned by an operation.
  #[inline]
  pub fn live_slot_cnt(&self) -> usize {
    self.live_slot_cnt
  }

  /// Moves every parked waiter of the live slots into `out_li`.
  ///
  /// The table keeps its pages; only the owner-side wakers leave. A backend that
  /// abandons the pages at teardown uses this to release the tasks they named
  /// while the memory stays valid for the kernel.
  pub fn take_waker_li(&mut self, out_li: &mut Vec<Waker>) {
    for dir in &mut self.page_dir_li {
      if dir.page_ptr.is_null() {
        continue;
      }
      // A set bit marks a free slot, and a free slot holds no waker.
      let mut occupied = !dir.free_mask;
      while occupied != 0 {
        let local_idx = occupied.trailing_zeros() as usize;
        occupied &= occupied - 1;
        // SAFETY: the page is live and `local_idx` stays in range, so this
        // addresses one slot of it. A cleared mask bit means an operation owns
        // the slot, so the owner side is the only writer of its waker field.
        let slot = unsafe { &mut *slot_ptr(dir.page_ptr, local_idx) };
        out_li.extend(slot.take_waker());
      }
    }
  }

  /// Highest index a live slot currently occupies, or `None` when none is live.
  ///
  /// Pages fill lowest-first, so the answer lives in the highest page that still
  /// holds an occupied slot; the walk stops at the first such page instead of
  /// scanning the whole directory. A caller that keeps a per-index side table
  /// uses this to trim above the live range: while a lower index is free the
  /// allocator never returns one above the live maximum plus one.
  pub fn live_max_idx(&self) -> Option<u32> {
    for (page_idx, dir) in self.page_dir_li.iter().enumerate().rev() {
      if dir.page_ptr.is_null() {
        continue;
      }
      // A clear bit means the slot is occupied, retired or orphaned, so any set
      // bit in this word marks the highest index this page still owns.
      let occupied = !dir.free_mask;
      if occupied != 0 {
        let local_idx = (u64::BITS - 1 - occupied.leading_zeros()) as usize;
        return Some((page_idx * SLOT_PER_PAGE + local_idx) as u32);
      }
    }
    None
  }

  /// Number of pages currently allocated.
  #[inline]
  pub fn live_page_cnt(&self) -> usize {
    self.live_page_cnt
  }

  /// Pages the table always keeps open, even when every slot is free.
  #[inline]
  pub fn min_keep_page(&self) -> usize {
    self.min_keep_page
  }

  /// Whether an idle pass could release at least one page.
  ///
  /// The live slots need at least `ceil(live_slot_cnt / SLOT_PER_PAGE)` pages,
  /// and the configured floor needs [`Self::min_keep_page`], so the keep target
  /// of [`Self::reclaim_idle`] is never below `floor`. A page below that floor
  /// is kept, and a page holding any live, orphaned or retired slot is not
  /// fully free, so only the two counters together decide whether the pass has
  /// work. An idle table whose pages are all kept reports `false`, which lets
  /// the owning loop sleep without a periodic reclaim deadline.
  #[inline]
  pub fn has_reclaimable(&self) -> bool {
    if self.idle_page_cnt == 0 {
      return false;
    }
    let floor = self
      .live_slot_cnt
      .div_ceil(SLOT_PER_PAGE)
      .max(self.min_keep_page);
    self.live_page_cnt > floor
  }

  /// Address of the live page at `page_idx`.
  ///
  /// Returns `None` for an index outside the directory and for a reclaimed
  /// entry, whose page address is gone.
  #[inline]
  pub fn page_addr(&self, page_idx: usize) -> Option<usize> {
    self
      .page_dir_li
      .get(page_idx)
      .filter(|dir| !dir.page_ptr.is_null())
      .map(|dir| dir.page_ptr.addr())
  }

  /// Bytes held by the live pages.
  #[inline]
  pub fn alloc_byte_cnt(&self) -> usize {
    self.live_page_cnt * size_of::<Page>()
  }

  /// Generation every newly opened page starts from.
  #[inline]
  pub fn gen_floor(&self) -> u32 {
    self.gen_floor
  }
}

impl Default for PagedSlab {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl Drop for PagedSlab {
  fn drop(&mut self) {
    for dir in &mut self.page_dir_li {
      if dir.page_ptr.is_null() {
        continue;
      }
      // SAFETY: the entry owns a live page that no other owner can reach, and it
      // is nulled so the page is released once even if the loop is re-entered.
      unsafe { dealloc_page(dir.page_ptr) };
      dir.page_ptr = ptr::null_mut();
    }
  }
}
