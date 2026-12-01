//! Behavior of the reclaimable 4KB page table under Tree Borrows.
//!
//! Every payload is `!Send` on purpose: a page holds payloads from dropped
//! futures, so reclaim and drop must release them on the owning thread and Miri
//! checks that none is leaked.

use core::{cell::Cell, mem::size_of, ptr::copy_nonoverlapping};
use std::rc::Rc;

use hio_slab::{CompleteAction, InFlightSlot, Page, PagedSlab, SLOT_PER_PAGE, SlotKey, SlotState};
use hio_trait::{assert_align, assert_size};

assert_size!(Page, 4096);
assert_align!(Page, 4096);

/// Burst size: the full flood natively, a Miri-sized sample under the model.
#[cfg(miri)]
const BURST_CNT: usize = 512;
#[cfg(not(miri))]
const BURST_CNT: usize = 100_000;

/// An `OVERLAPPED`-shaped overlay a driver would hand to the kernel.
const OVERLAY: [u8; 32] = *b"0123456789abcdefghijklmnopqrstuv";

/// A 40 B frame handle, above the inline orphan cap and not cross-core safe.
#[repr(C)]
struct Frame {
  data: [u8; 32],
  log: Rc<Cell<usize>>,
}

const _: () = assert!(size_of::<Frame>() == 40);

impl Frame {
  fn new(log: &Rc<Cell<usize>>) -> Self {
    Self {
      data: [9; 32],
      log: Rc::clone(log),
    }
  }
}

impl Drop for Frame {
  fn drop(&mut self) {
    let seen = self.log.get();
    self.log.set(seen + 1);
    // Read the payload so the drop is observably bound to this value.
    assert_eq!(self.data[0], 9);
  }
}

#[test]
fn burst_orphan_shield_then_shrink() {
  let log = Rc::new(Cell::new(0_usize));
  let mut slab = PagedSlab::new();
  let mut key_li = Vec::with_capacity(BURST_CNT);
  for _ in 0..BURST_CNT {
    key_li.push(slab.alloc(1, 7));
  }
  assert_eq!(slab.live_slot_cnt(), BURST_CNT);
  let page_cnt = BURST_CNT.div_ceil(SLOT_PER_PAGE);
  assert_eq!(slab.live_page_cnt(), page_cnt);
  assert_eq!(slab.alloc_byte_cnt(), page_cnt * 4096);

  // Orphan slot zero of every other page and free everything else.
  let mut orphan_cnt = 0;
  for (idx, &key) in key_li.iter().enumerate() {
    if idx % (2 * SLOT_PER_PAGE) == 0 {
      let slot = slab.get_checked_mut(key).expect("slot is live");
      assert!(!slot.abandon(Frame::new(&log)), "submitted slot orphans");
      orphan_cnt += 1;
    } else {
      assert!(slab.free(key));
    }
  }
  assert_eq!(slab.live_slot_cnt(), orphan_cnt);
  assert_eq!(log.get(), 0);

  // A page holding an orphan is never fully free, so reclaim leaves it alone.
  let mut now_ns = 1_000_000_000_u64;
  for _ in 0..64 {
    slab.reclaim_idle(now_ns);
    now_ns += 1_000_000_000;
  }
  assert_eq!(slab.live_page_cnt(), orphan_cnt);
  for (idx, &key) in key_li.iter().enumerate() {
    if idx % (2 * SLOT_PER_PAGE) == 0 {
      let slot = slab.get_checked(key).expect("orphan slot is live");
      assert!(slot.has_orphan_ctx());
      assert_eq!(slot.take_result(), None);
    }
  }

  // Complete and release every orphan, then reclaim again.
  for (idx, &key) in key_li.iter().enumerate() {
    if idx % (2 * SLOT_PER_PAGE) == 0 {
      let slot = slab.get_checked_mut(key).expect("orphan slot is live");
      assert!(matches!(
        slot.complete(0, 3, false),
        CompleteAction::ReleaseSlot
      ));
      assert_eq!(slot.take_result(), Some((0, 3)));
      assert!(slab.free(key));
    }
  }
  assert_eq!(log.get(), orphan_cnt);
  assert_eq!(slab.live_slot_cnt(), 0);
  assert_eq!(Rc::strong_count(&log), 1);

  let mut now_ns = 2_000_000_000_u64;
  for _ in 0..64 {
    slab.reclaim_idle(now_ns);
    now_ns += 1_000_000_000;
  }
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), slab.live_page_cnt() * 4096);
  assert!(slab.alloc_byte_cnt() < page_cnt * 4096);
}

#[test]
fn address_stable_sibling_touch() {
  let mut slab = PagedSlab::new();
  let k0 = slab.alloc(2, 1);
  let slot_nn = slab.get_ptr_checked(k0).expect("slot is live");
  let addr = slot_nn.as_ptr();
  let ctx_ptr = InFlightSlot::raw_ctx_ptr(slot_nn);

  // Grow past the first page; the slot address must not move.
  let mut key_li = Vec::new();
  for _ in 0..300 {
    key_li.push(slab.alloc(3, 0));
  }
  assert!(slab.live_page_cnt() >= 5);
  assert_eq!(
    slab.get_ptr_checked(k0).expect("slot is live").as_ptr(),
    addr
  );

  // Complete the siblings of `k0` through one short exclusive borrow each.
  for key in key_li.iter().take(SLOT_PER_PAGE - 1) {
    let slot = slab.get_checked_mut(*key).expect("slot is live");
    assert!(matches!(slot.complete(9, 9, false), CompleteAction::None));
    assert_eq!(slot.take_result(), Some((9, 9)));
  }

  // Keep the first page busy and free every later slot. The smoothed water
  // mark then holds two pages, so the pages past the second one are reclaimed.
  for &key in key_li.iter().skip(SLOT_PER_PAGE) {
    assert!(slab.free(key));
  }
  let mut now_ns = 1_000_000_000_u64;
  for _ in 0..64 {
    slab.reclaim_idle(now_ns);
    now_ns += 1_000_000_000;
  }
  assert_eq!(slab.live_page_cnt(), 2);

  // SAFETY: `ctx_ptr` addresses the 32 B context of the still occupied `k0`
  // slot, which keeps its address for the whole test.
  unsafe { copy_nonoverlapping(OVERLAY.as_ptr(), ctx_ptr.cast::<u8>(), OVERLAY.len()) };

  let slot = slab.get_checked_mut(k0).expect("slot is live");
  assert!(matches!(
    slot.complete(0x11, 0x22, false),
    CompleteAction::None
  ));
  assert_eq!(slot.take_result(), Some((0x11, 0x22)));

  // The overlay survived every sibling borrow and the completion.
  let mut got = [0_u8; 32];
  // SAFETY: the same live context is read back for comparison.
  unsafe { copy_nonoverlapping(ctx_ptr.cast::<u8>(), got.as_mut_ptr(), got.len()) };
  assert_eq!(got, OVERLAY);
  assert_eq!(
    slab.get_ptr_checked(k0).expect("slot is live").as_ptr(),
    addr
  );
  assert!(slab.free(k0));
}

#[test]
fn cross_gen_aba_reject() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  assert_eq!(slab.gen_floor(), 1);
  let k1 = slab.alloc(1, 0);
  assert!(slab.free(k1));

  // The freed page is the only page, so reclamation releases it.
  assert_eq!(slab.reclaim_idle(1_000_000_000), 1);
  assert_eq!(slab.live_page_cnt(), 0);
  assert!(slab.gen_floor() > k1.r#gen);

  // The reopened page reuses the index with a fresh generation.
  let k2 = slab.alloc(1, 0);
  assert_eq!(k2.idx, k1.idx);
  assert!(k2.r#gen > k1.r#gen);
  assert_eq!(k2.r#gen, slab.gen_floor());

  // Every stale entry point rejects the old key.
  assert!(slab.get_checked(k1).is_none());
  assert!(slab.get_checked_mut(k1).is_none());
  assert!(slab.get_ptr_checked(k1).is_none());
  assert!(!slab.free(k1));
  assert_eq!(slab.live_slot_cnt(), 1);
  assert!(slab.get_checked(k2).is_some());
  assert!(slab.free(k2));
}

#[test]
fn retired_slot_rejects_second_free_and_get() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let key = slab.alloc(6, 0);
  let mut slot_nn = slab.get_ptr_checked(key).expect("slot is live");
  let slot_ptr = slot_nn.as_ptr();

  // Put the occupied slot at the exhausted generation, then arm it.
  // SAFETY: `slot_ptr` addresses the occupied slot of `key`; the table is not
  // borrowed while the raw write replaces the slot with a fresh armed one.
  unsafe { slot_ptr.write(InFlightSlot::new(u32::MAX)) };
  // SAFETY: the slot is live and reached only through this pointer.
  unsafe { slot_nn.as_mut().arm(6, 0) };
  let key = SlotKey::new(key.idx, u32::MAX);

  // The first free retires the slot: the occupied bit stays clear.
  assert!(slab.free(key));
  assert_eq!(slab.live_slot_cnt(), 0);
  // SAFETY: the retired bit keeps the page pinned, so `slot_nn` stays live.
  assert_eq!(unsafe { InFlightSlot::gen_raw(slot_nn) }, u32::MAX);
  // SAFETY: the same live slot is read back.
  assert_eq!(unsafe { slot_nn.as_ref().state() }, SlotState::Free);

  // A retired slot rejects every later lookup and free, with no count underflow.
  assert!(slab.get_checked(key).is_none());
  assert!(slab.get_ptr_checked(key).is_none());
  assert!(slab.get_checked_mut(key).is_none());
  assert!(!slab.free(key));
  assert_eq!(slab.live_slot_cnt(), 0);

  // The retired bit is never set again, so the page is never reclaimed.
  for round in 0..64_u64 {
    slab.reclaim_idle((round + 1) * 1_000_000_000);
  }
  assert_eq!(slab.live_page_cnt(), 1);
}

#[test]
fn min_keep_page_keeps_an_idle_page_clean() {
  let mut slab = PagedSlab::new();
  assert_eq!(slab.min_keep_page(), 1);
  let key = slab.alloc(1, 0);
  // A live slot is active work, not idle garbage.
  assert!(!slab.has_reclaimable());

  assert!(slab.free(key));
  // The single page is exactly what the floor keeps, so the idle pass has
  // nothing to release and the loop must not arm a reclaim deadline for it.
  assert!(!slab.has_reclaimable());
  assert_eq!(slab.reclaim_idle(1_000_000_000), 0);
  assert_eq!(slab.live_page_cnt(), 1);
  assert!(!slab.has_reclaimable());
}

#[test]
fn has_reclaimable_tracks_idle_pages_above_floor() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let key = slab.alloc(1, 0);
  assert!(slab.free(key));

  // One fully free page sits above a zero floor, so one pass releases it and
  // the table then reports clean.
  assert!(slab.has_reclaimable());
  assert_eq!(slab.reclaim_idle(1_000_000_000), 1);
  assert_eq!(slab.live_page_cnt(), 0);
  assert!(!slab.has_reclaimable());
}

#[test]
fn retired_page_stays_out_of_the_reclaim_count() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let key = slab.alloc(6, 0);
  let mut slot_nn = slab.get_ptr_checked(key).expect("slot is live");
  let slot_ptr = slot_nn.as_ptr();
  // SAFETY: `slot_ptr` addresses the occupied slot of `key`; the table is not
  // borrowed while the raw write replaces the slot with a fresh armed one.
  unsafe { slot_ptr.write(InFlightSlot::new(u32::MAX)) };
  // SAFETY: the slot is live and reached only through this pointer.
  unsafe { slot_nn.as_mut().arm(6, 0) };
  let key = SlotKey::new(key.idx, u32::MAX);

  // The retired slot keeps its bit clear, so the page never counts as idle
  // garbage and the loop does not arm a deadline no pass could satisfy.
  assert!(slab.free(key));
  assert_eq!(slab.live_slot_cnt(), 0);
  assert!(!slab.has_reclaimable());
}

#[test]
fn lookup_idx_addr_match_and_reject() {
  let mut slab = PagedSlab::new();
  let key = slab.alloc(7, 3);
  let addr = slab
    .get_ptr_checked(key)
    .expect("slot is live")
    .as_ptr()
    .addr();

  // A matching address resolves to the same key and the live slot keeps its
  // generation.
  let (found, slot_nn) = slab
    .lookup_idx_addr(key.idx, addr)
    .expect("live slot address");
  assert_eq!(found, key);
  assert_eq!(slot_nn.as_ptr().addr(), addr);
  // SAFETY: `slot_nn` addresses the live slot the table just returned.
  assert_eq!(unsafe { slot_nn.as_ref().r#gen() }, found.r#gen);

  // An address inside the slot but not at its start is rejected.
  assert!(slab.lookup_idx_addr(key.idx, addr + 1).is_none());

  // A sibling slot address belongs to another index of the same page.
  let sib = slab.alloc(7, 3);
  let sib_addr = slab
    .get_ptr_checked(sib)
    .expect("slot is live")
    .as_ptr()
    .addr();
  assert_ne!(sib_addr, addr);
  assert!(slab.lookup_idx_addr(key.idx, sib_addr).is_none());
  assert!(slab.lookup_idx_addr(sib.idx, addr).is_none());

  // Indexes outside the directory never resolve.
  assert!(slab.lookup_idx_addr(u32::MAX, addr).is_none());
  assert!(slab.lookup_idx_addr(SLOT_PER_PAGE as u32, addr).is_none());

  // A freed slot keeps its address but stops resolving.
  assert!(slab.free(sib));
  assert!(slab.lookup_idx_addr(sib.idx, sib_addr).is_none());

  // A retired slot keeps both address and generation, yet rejects the lookup.
  let ret = slab.alloc(8, 0);
  let mut ret_nn = slab.get_ptr_checked(ret).expect("slot is live");
  let ret_addr = ret_nn.as_ptr().addr();
  // SAFETY: `ret_nn` addresses the occupied slot of `ret`, and the table is not
  // borrowed while the raw write replaces the slot with a fresh armed one.
  unsafe { ret_nn.as_ptr().write(InFlightSlot::new(u32::MAX)) };
  // SAFETY: the slot is live and reached only through this pointer.
  unsafe { ret_nn.as_mut().arm(8, 0) };
  assert!(slab.free(SlotKey::new(ret.idx, u32::MAX)));
  assert!(slab.lookup_idx_addr(ret.idx, ret_addr).is_none());
}

#[test]
fn page_addr_live_reclaimed_and_pop() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let mut key_li = Vec::new();
  for _ in 0..2 * SLOT_PER_PAGE {
    key_li.push(slab.alloc(5, 0));
  }
  let anchor = slab.alloc(5, 0);
  assert_eq!(anchor.idx as usize, 2 * SLOT_PER_PAGE);
  assert_eq!(slab.live_page_cnt(), 3);

  // Slot zero sits at the page start, so its address is the page address.
  let page0_addr = slab.page_addr(0).expect("page zero is live");
  assert_eq!(
    page0_addr,
    slab
      .get_ptr_checked(key_li[0])
      .expect("slot is live")
      .as_ptr()
      .addr()
  );
  let page2_addr = slab.page_addr(2).expect("page two is live");
  assert_eq!(
    page2_addr,
    slab
      .get_ptr_checked(anchor)
      .expect("slot is live")
      .as_ptr()
      .addr()
  );
  let gone_key = key_li[SLOT_PER_PAGE];
  let gone_addr = slab
    .get_ptr_checked(gone_key)
    .expect("slot is live")
    .as_ptr()
    .addr();

  // Keep one slot of page zero and the anchor of page two, so only the middle
  // page is fully free and reclaimable.
  for &key in &key_li[1..] {
    assert!(slab.free(key));
  }
  for round in 0..8_u64 {
    slab.reclaim_idle((round + 1) * 1_000_000_000);
  }
  assert_eq!(slab.live_page_cnt(), 2);
  assert_eq!(slab.page_addr(0), Some(page0_addr));
  assert_eq!(slab.page_addr(2), Some(page2_addr));
  // The reclaimed middle entry is a hole, and its old address names nobody.
  assert!(slab.page_addr(1).is_none());
  assert!(slab.lookup_idx_addr(gone_key.idx, gone_addr).is_none());
  assert!(slab.page_addr(3).is_none());

  // Freeing the rest lets the directory shrink to nothing.
  assert!(slab.free(key_li[0]));
  assert!(slab.free(anchor));
  for round in 0..32_u64 {
    slab.reclaim_idle((round + 1) * 1_000_000_000);
  }
  assert_eq!(slab.live_page_cnt(), 0);
  assert_eq!(slab.page_addr(0), None);
  assert!(slab.lookup_idx_addr(anchor.idx, page2_addr).is_none());
}

#[test]
fn drop_slab_release_orphan() {
  let log = Rc::new(Cell::new(0_usize));
  let mut key_li = Vec::new();
  {
    let mut slab = PagedSlab::new();
    for _ in 0..200 {
      key_li.push(slab.alloc(4, 0));
    }
    for &key in &key_li {
      let slot = slab.get_checked_mut(key).expect("slot is live");
      assert!(!slot.abandon(Frame::new(&log)));
    }
    assert_eq!(slab.live_slot_cnt(), key_li.len());
    assert_eq!(log.get(), 0);
  }
  // Dropping the table drops every page, and every page drops its payloads.
  assert_eq!(log.get(), key_li.len());
  assert_eq!(Rc::strong_count(&log), 1);
}

#[test]
fn partial_free_page_reopens_without_growth() {
  let mut slab = PagedSlab::new();
  let mut key_li = Vec::new();
  for _ in 0..SLOT_PER_PAGE {
    key_li.push(slab.alloc(9, 0));
  }
  assert_eq!(slab.live_page_cnt(), 1);

  // The first free leaves a full page, so `avail` must be restored; the second
  // free happens while another hole already exists.
  assert!(slab.free(key_li[0]));
  assert!(slab.free(key_li[1]));

  // Both holes reopen on the same page instead of opening a new one.
  let first_reuse = slab.alloc(9, 0);
  let second_reuse = slab.alloc(9, 0);
  assert_eq!(
    (first_reuse.idx, second_reuse.idx),
    (key_li[0].idx, key_li[1].idx)
  );
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
}

#[test]
fn vacant_page_reuse_and_limit() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let mut key_li = Vec::new();
  for _ in 0..SLOT_PER_PAGE {
    key_li.push(slab.alloc(5, 0));
  }
  let anchor = slab.alloc(5, 0);
  assert_eq!(anchor.idx as usize, SLOT_PER_PAGE);
  assert_eq!(slab.live_page_cnt(), 2);

  // Free the whole first page and leave the second one live.
  for &key in &key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 1);
  assert_eq!(slab.reclaim_idle(1_000_000_000), 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert!(slab.get_checked(anchor).is_some());

  // The batch fills page one and then reopens the reclaimed entry.
  let mut new_li = Vec::new();
  for _ in 0..SLOT_PER_PAGE {
    new_li.push(slab.alloc(5, 0));
  }
  assert!(
    new_li
      .iter()
      .all(|key| (key.idx as usize) < 2 * SLOT_PER_PAGE),
    "directory must not grow past the two live entries"
  );
  assert_eq!(new_li[0].idx as usize, SLOT_PER_PAGE + 1);
  assert_eq!(new_li[SLOT_PER_PAGE - 1].idx as usize, 0);
  assert_eq!(slab.live_page_cnt(), 2);
  assert_eq!(slab.alloc_byte_cnt(), 2 * 4096);

  // Keys outside the directory and keys of a stale generation are rejected.
  let beyond = SlotKey::new((3 * SLOT_PER_PAGE) as u32, 0);
  assert!(slab.get_ptr_checked(beyond).is_none());
  assert!(!slab.free(beyond));
  let huge = SlotKey::new(u32::MAX, 0);
  assert!(slab.get_ptr_checked(huge).is_none());
  assert!(!slab.free(huge));
  let last = new_li[SLOT_PER_PAGE - 1];
  let stale = SlotKey::new(last.idx, last.r#gen - 1);
  assert!(slab.get_ptr_checked(stale).is_none());
  assert!(!slab.free(stale));
  assert_eq!(slab.live_slot_cnt(), SLOT_PER_PAGE + 1);

  // A freed slot is rejected everywhere while its page stays live.
  assert!(slab.free(last));
  assert!(slab.get_ptr_checked(last).is_none());
  assert!(slab.get_checked(last).is_none());
  assert!(slab.get_checked_mut(last).is_none());
  assert!(!slab.free(last));
  assert_eq!(slab.live_slot_cnt(), SLOT_PER_PAGE);
}
