//! Behavior of the reclaimable 4KB page table under Tree Borrows.
//!
//! Every payload is `!Send` on purpose: a page holds payloads from dropped
//! futures, so reclaim and drop must release them on the owning thread and Miri
//! checks that none is leaked.

use core::{
  cell::Cell,
  mem::{forget, size_of},
  ptr::copy_nonoverlapping,
  task::{RawWaker, RawWakerVTable, Waker},
};
use std::rc::Rc;

use hio_slab::{
  CompleteAction, IN_FLIGHT_GEN_MAX, InFlightSlot, Page, PagedSlab, SLOT_PER_PAGE, SlotKey,
  SlotState,
};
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
  assert_eq!(slab.live_page_cnt() * 4096, page_cnt * 4096);

  // Orphan slot zero of every other page and free everything else.
  let mut orphan_cnt = 0;
  for (idx, &key) in key_li.iter().enumerate() {
    if idx % (2 * SLOT_PER_PAGE) == 0 {
      let slot = slab.get_checked_mut(key).expect("slot is live");
      assert!(!slot.abandon(Frame::new(&log)).0, "submitted slot orphans");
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
  assert!(slab.live_page_cnt() * 4096 < page_cnt * 4096);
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
fn generation_wraps_and_slot_stays_reusable() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let key = slab.alloc(6, 0);
  let mut slot_nn = slab.get_ptr_checked(key).expect("slot is live");
  let slot_ptr = slot_nn.as_ptr();

  // Put the occupied slot at the last generation, then arm it.
  // SAFETY: `slot_ptr` addresses the occupied slot of `key`; the table is not
  // borrowed while the raw write replaces the slot with a fresh armed one.
  unsafe { slot_ptr.write(InFlightSlot::new(IN_FLIGHT_GEN_MAX)) };
  // SAFETY: the slot is live and reached only through this pointer.
  unsafe { slot_nn.as_mut().arm(6, 0) };
  let key = SlotKey::new(key.idx, IN_FLIGHT_GEN_MAX);

  // A release at the cap wraps the generation to one instead of retiring.
  assert!(slab.free(key));
  assert_eq!(slab.live_slot_cnt(), 0);
  // SAFETY: the page is still live, so `slot_nn` stays valid.
  assert_eq!(unsafe { InFlightSlot::gen_raw(slot_nn) }, 1);
  // SAFETY: the same live slot is read back.
  assert_eq!(unsafe { slot_nn.as_ref().state() }, SlotState::Free);

  // The wrapped slot is reusable under a fresh generation.
  let fresh = slab.alloc(6, 0);
  assert_eq!(fresh.idx, key.idx);
  assert_eq!(fresh.r#gen, 1);
  assert!(slab.get_checked(fresh).is_some());
  // The old key misses every entry point with no count underflow.
  assert!(slab.get_checked(key).is_none());
  assert!(slab.get_ptr_checked(key).is_none());
  assert!(slab.get_checked_mut(key).is_none());
  assert!(!slab.free(key));
  assert_eq!(slab.live_slot_cnt(), 1);
}

#[test]
fn min_keep_page_keeps_an_idle_page_clean() {
  let mut slab = PagedSlab::new();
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
fn steady_watermark_hides_headroom_pages() {
  // A full first page plus one slot on the second page: freeing that one slot
  // leaves the second page fully empty, and the EWMA peak keeps it as burst
  // headroom instead of reclaimable garbage.
  let slot_cnt = SLOT_PER_PAGE + 1;
  for min_keep_page in [0, 1] {
    let mut slab = PagedSlab::with_min_keep_page(min_keep_page);
    let mut keys = Vec::with_capacity(slot_cnt);
    for _ in 0..slot_cnt {
      keys.push(slab.alloc(1, 0));
    }
    assert!(slab.free(keys.pop().expect("every key was allocated")));
    assert_eq!(slab.live_page_cnt(), 2);
    // The headroom page sits inside the steady-state budget: the idle pass has
    // nothing to release and the readiness check must not arm a timer.
    assert_eq!(slab.reclaim_idle(1_000_000_000), 0);
    assert_eq!(slab.live_page_cnt(), 2);
    assert!(!slab.has_reclaimable());

    for key in keys {
      assert!(slab.free(key));
    }
    // Draining the live slots drops the budget, so the now-empty pages become
    // reclaimable again.
    assert!(slab.has_reclaimable());
    let mut now_ns = 1_000_000_000;
    for _ in 0..16 {
      if slab.live_page_cnt() == min_keep_page {
        break;
      }
      now_ns += 1_000_000_000;
      slab.reclaim_idle(now_ns);
    }
    assert_eq!(slab.live_page_cnt(), min_keep_page);
    assert!(!slab.has_reclaimable());
  }
}

#[test]
fn generation_cycles_across_the_cap_without_page_growth() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let key = slab.alloc(6, 0);
  let mut slot_nn = slab.get_ptr_checked(key).expect("slot is live");
  // SAFETY: `slot_nn` addresses the occupied slot of `key`; the table is not
  // borrowed while the raw write replaces the slot with a fresh armed one.
  unsafe {
    slot_nn
      .as_ptr()
      .write(InFlightSlot::new(IN_FLIGHT_GEN_MAX - 2))
  };
  // SAFETY: the slot is live and reached only through this pointer.
  unsafe { slot_nn.as_mut().arm(6, 0) };
  let mut key = SlotKey::new(key.idx, IN_FLIGHT_GEN_MAX - 2);

  // Each round crosses the cap; the slot stays on the same page.
  let expect_gen_li = [IN_FLIGHT_GEN_MAX - 1, IN_FLIGHT_GEN_MAX, 1, 2];
  for expect_gen in expect_gen_li {
    assert!(slab.free(key));
    key = slab.alloc(6, 0);
    assert_eq!(key.idx, 0);
    assert_eq!(key.r#gen, expect_gen);
    assert_eq!(slab.live_page_cnt(), 1);
  }

  // A page whose newest generation reaches the cap still reclaims, and the
  // floor wraps instead of saturating.
  let slot_nn = slab.get_ptr_checked(key).expect("slot is live");
  assert!(slab.free(key));
  // SAFETY: the slot is free but its page is live, and the table is not
  // borrowed while the raw write replaces the generation.
  unsafe { slot_nn.as_ptr().write(InFlightSlot::new(IN_FLIGHT_GEN_MAX)) };
  assert_eq!(slab.live_slot_cnt(), 0);
  assert!(slab.has_reclaimable());
  assert_eq!(slab.reclaim_idle(1_000_000_000), 1);
  assert_eq!(slab.live_page_cnt(), 0);
  assert_eq!(slab.gen_floor(), 1, "the floor wraps instead of saturating");
  assert!(slab.get_checked(key).is_none());
}

/// Overwrites the generation of every slot of a fully free page.
fn overwrite_page_gen(slab: &PagedSlab, page_idx: usize, gen_at: impl Fn(usize) -> u32) {
  let base = slab.page_ptr(page_idx).expect("page is live").as_ptr();
  for local_idx in 0..SLOT_PER_PAGE {
    // SAFETY: the page is live and `local_idx` stays in range, so this replaces
    // one free slot with a fresh one; no other borrow of the page exists.
    unsafe {
      base
        .add(local_idx)
        .write(InFlightSlot::new(gen_at(local_idx)))
    };
  }
}

/// Runs idle passes until the single free page of the slab is released.
fn reclaim_one_page(slab: &mut PagedSlab, mut now_ns: u64) {
  let mut freed = 0;
  for _ in 0..64 {
    freed += slab.reclaim_idle(now_ns);
    now_ns += 1_000_000_000;
  }
  assert_eq!(freed, 1, "the fully free page must be released");
}

#[test]
fn reclaim_floor_advances_across_the_cap() {
  // Forward half-ring distance, used to move the floor in two steps.
  const HALF: u32 = IN_FLIGHT_GEN_MAX / 2;
  let mut slab = PagedSlab::with_min_keep_page(0);
  let mut now_ns = 1_000_000_000_u64;

  // Step one: release a page whose slots sit half a ring ahead, moving the
  // floor to `1 + HALF` without crossing the cap.
  for _ in 0..SLOT_PER_PAGE {
    let key = slab.alloc(1, 0);
    assert!(slab.free(key));
  }
  overwrite_page_gen(&slab, 0, |_| 1 + HALF);
  reclaim_one_page(&mut slab, now_ns);
  now_ns += 64_000_000_000;
  assert_eq!(slab.gen_floor(), 1 + HALF);
  assert_eq!(slab.live_page_cnt(), 0);

  // Step two: release the reopened page with every slot near the cap, moving
  // the floor to `cap - 2`.
  for _ in 0..SLOT_PER_PAGE {
    let key = slab.alloc(1, 0);
    assert!(slab.free(key));
  }
  overwrite_page_gen(&slab, 0, |_| IN_FLIGHT_GEN_MAX - 2);
  reclaim_one_page(&mut slab, now_ns);
  now_ns += 64_000_000_000;
  assert_eq!(slab.gen_floor(), IN_FLIGHT_GEN_MAX - 2);

  // Step three: one slot wrapped to two while the rest stayed at `cap - 2`. A
  // linear `max` would stay at `cap - 2`; the ring fold must advance to two.
  let old = slab.alloc(1, 0);
  assert_eq!(old.r#gen, IN_FLIGHT_GEN_MAX - 2);
  for _ in 1..SLOT_PER_PAGE {
    let key = slab.alloc(1, 0);
    assert!(slab.free(key));
  }
  assert!(slab.free(old));
  overwrite_page_gen(&slab, 0, |local_idx| {
    if local_idx == 0 {
      2
    } else {
      IN_FLIGHT_GEN_MAX - 2
    }
  });
  assert!(slab.has_reclaimable());
  reclaim_one_page(&mut slab, now_ns);
  assert_eq!(slab.gen_floor(), 2, "the floor follows the wrapped slot");

  // The reopened page hands out generation two, so the old key stays dead.
  let fresh = slab.alloc(1, 0);
  assert_eq!(fresh.idx, old.idx);
  assert_eq!(fresh.r#gen, 2);
  assert!(slab.get_checked(old).is_none());
  assert!(!slab.free(old));
}

#[test]
fn reclaim_floor_does_not_wrap_back_to_one() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let now_ns = 1_000_000_000_u64;

  // Slot zero was used once, so it will hand out two next; every other slot
  // sits at the cap. A linear `max` would wrap the floor back to one and
  // reissue the generation slot zero just used.
  let old = slab.alloc(1, 0);
  assert_eq!(old.r#gen, 1);
  for _ in 1..SLOT_PER_PAGE {
    let key = slab.alloc(1, 0);
    assert!(slab.free(key));
  }
  assert!(slab.free(old));
  overwrite_page_gen(
    &slab,
    0,
    |local_idx| {
      if local_idx == 0 { 2 } else { IN_FLIGHT_GEN_MAX }
    },
  );
  reclaim_one_page(&mut slab, now_ns);
  assert_eq!(slab.gen_floor(), 2, "the floor must not fall back to one");

  let fresh = slab.alloc(1, 0);
  assert_eq!(fresh.idx, old.idx);
  assert_eq!(fresh.r#gen, 2);
  assert!(slab.get_checked(old).is_none());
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
}

#[test]
fn page_ptr_live_reclaimed_and_pop() {
  let mut slab = PagedSlab::with_min_keep_page(0);
  let mut key_li = Vec::new();
  for _ in 0..2 * SLOT_PER_PAGE {
    key_li.push(slab.alloc(5, 0));
  }
  let anchor = slab.alloc(5, 0);
  assert_eq!(anchor.idx as usize, 2 * SLOT_PER_PAGE);
  assert_eq!(slab.live_page_cnt(), 3);

  // Slot zero sits at the page start, so its address is the page address.
  let page0_addr = slab.page_ptr(0).expect("page zero is live").as_ptr().addr();
  assert_eq!(
    page0_addr,
    slab
      .get_ptr_checked(key_li[0])
      .expect("slot is live")
      .as_ptr()
      .addr()
  );
  let page2_addr = slab.page_ptr(2).expect("page two is live").as_ptr().addr();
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
  assert_eq!(
    slab.page_ptr(0).map(|p| p.as_ptr().addr()),
    Some(page0_addr)
  );
  assert_eq!(
    slab.page_ptr(2).map(|p| p.as_ptr().addr()),
    Some(page2_addr)
  );
  // The reclaimed middle entry is a hole, and its old address names nobody.
  assert!(slab.page_ptr(1).is_none());
  assert!(slab.lookup_idx_addr(gone_key.idx, gone_addr).is_none());
  assert!(!slab.free(gone_key));
  assert!(slab.page_ptr(3).is_none());

  // Freeing the rest lets the directory shrink to nothing.
  assert!(slab.free(key_li[0]));
  assert!(slab.free(anchor));
  for round in 0..32_u64 {
    slab.reclaim_idle((round + 1) * 1_000_000_000);
  }
  assert_eq!(slab.live_page_cnt(), 0);
  assert!(slab.page_ptr(0).is_none());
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
      assert!(!slot.abandon(Frame::new(&log)).0);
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
  assert_eq!(slab.live_page_cnt() * 4096, 4096);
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
  assert_eq!(slab.live_page_cnt() * 4096, 2 * 4096);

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

#[test]
fn hot_page_cache_survives_reclaim_and_reuse() {
  let mut slab = PagedSlab::new();
  // Fill page zero so the next claim opens and caches page one.
  let mut key_li = Vec::new();
  for _ in 0..SLOT_PER_PAGE {
    key_li.push(slab.alloc(7, 0));
  }
  let hot_key = slab.alloc(7, 0);
  assert_eq!(hot_key.idx as usize, SLOT_PER_PAGE);
  assert_eq!(slab.live_page_cnt(), 2);

  // Release the cached page's only slot, then every slot of page zero.
  assert!(slab.free(hot_key));
  for &key in &key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  // Reclaiming from the top releases the cached page, so the next claim has to
  // reopen a page instead of trusting a stale cached address.
  assert_eq!(slab.reclaim_idle(1_000_000_000), 1);
  assert_eq!(slab.live_page_cnt(), 1);

  let fresh = slab.alloc(7, 0);
  assert_eq!(fresh.idx as usize, 0);
  assert!(slab.get_checked(fresh).is_some());
  assert!(slab.free(fresh));
  assert_eq!(slab.live_slot_cnt(), 0);
}

#[test]
fn lowest_page_wins_after_lower_free() {
  let mut slab = PagedSlab::new();
  let mut page0 = Vec::new();
  for _ in 0..SLOT_PER_PAGE {
    page0.push(slab.alloc(0, 0));
  }
  let page1 = slab.alloc(0, 0);
  assert_eq!(page1.idx as usize, SLOT_PER_PAGE);
  // Page zero now has a free slot and is lower than the page that served the
  // last claim, so the next claim must return to page zero.
  assert!(slab.free(page0[0]));
  let next = slab.alloc(0, 0);
  assert_eq!(next.idx as usize, 0, "lowest available page must win");
}

#[test]
fn take_result_and_free_harvests_once() {
  let mut slab = PagedSlab::new();
  let key = slab.alloc(4, 7);
  let slot = slab.get_checked_mut(key).expect("slot is live");
  assert!(matches!(slot.complete(0, 3, false), CompleteAction::None));

  // The harvest reads the completed result and releases the slot in one step.
  assert_eq!(slab.take_result_and_free(key), Some((0, 3)));
  assert_eq!(slab.live_slot_cnt(), 0);

  // The released slot no longer matches the key, so a second harvest rejects.
  assert_eq!(slab.take_result_and_free(key), None);
  assert_eq!(slab.live_slot_cnt(), 0);

  // A live slot that has not completed is not harvested and keeps its slot.
  let pending = slab.alloc(4, 7);
  assert_eq!(slab.take_result_and_free(pending), None);
  assert_eq!(slab.live_slot_cnt(), 1);
}

#[test]
fn take_waker_li_drains_parked_wakers() {
  let log = Rc::new(Cell::new(0_usize));
  let mut slab = PagedSlab::new();
  let k0 = slab.alloc(2, 0);
  let k1 = slab.alloc(2, 0);
  let noop = Waker::noop();
  slab
    .get_checked_mut(k0)
    .expect("slot is live")
    .register_waker(noop);
  slab
    .get_checked_mut(k1)
    .expect("slot is live")
    .arm_waker(noop);

  let mut waker_li = Vec::new();
  slab.take_waker_li(&mut waker_li);
  assert_eq!(waker_li.len(), 2);
  // Draining the wakers keeps both slots occupied for their kernel operations.
  assert_eq!(slab.live_slot_cnt(), 2);

  // A `Waiting` slot drops its (now empty) waker through the slow free path.
  assert!(slab.free(k0));
  assert_eq!(slab.live_slot_cnt(), 1);

  // An `Orphan` slot releases its payload through the same slow free path.
  let slot = slab.get_checked_mut(k1).expect("slot is live");
  assert!(!slot.abandon(Frame::new(&log)).0);
  assert_eq!(log.get(), 0);
  assert!(slab.free(k1));
  assert_eq!(log.get(), 1);
  assert_eq!(slab.live_slot_cnt(), 0);
}

/// Waker payload whose live handles are the `Rc` strong count.
struct Probe;

static PROBE_VTABLE: RawWakerVTable =
  RawWakerVTable::new(probe_clone, probe_wake, probe_wake_by_ref, probe_drop);

/// Clones the probe handle.
///
/// # Safety
///
/// `data` must own one strong count of a live `Probe`.
unsafe fn probe_clone(data: *const ()) -> RawWaker {
  // SAFETY: `data` owns a strong count, and this call adds another one.
  unsafe { Rc::increment_strong_count(data.cast::<Probe>()) };
  RawWaker::new(data, &PROBE_VTABLE)
}

/// Releases the probe handle after a consuming wake.
///
/// # Safety
///
/// `data` must own one strong count of a live `Probe`.
unsafe fn probe_wake(data: *const ()) {
  // SAFETY: the caller transfers the data pointer's strong count.
  drop(unsafe { Rc::from_raw(data.cast::<Probe>()) });
}

/// Releases nothing: a shared wake keeps the handle.
///
/// # Safety
///
/// `data` must own one strong count of a live `Probe`.
unsafe fn probe_wake_by_ref(_data: *const ()) {}

/// Releases the probe handle.
///
/// # Safety
///
/// `data` must own one strong count of a live `Probe`.
unsafe fn probe_drop(data: *const ()) {
  // SAFETY: the caller transfers the data pointer's strong count.
  drop(unsafe { Rc::from_raw(data.cast::<Probe>()) });
}

/// Builds a waker that owns one extra strong count of `probe`.
fn probe_waker(probe: &Rc<Probe>) -> Waker {
  // The waker takes over this clone instead of the caller's handle.
  let owned = Rc::clone(probe);
  let raw = RawWaker::new(Rc::as_ptr(&owned).cast(), &PROBE_VTABLE);
  forget(owned);
  // SAFETY: `raw` owns one strong count of a live `Probe` and its vtable
  // matches that data, so every callback is sound.
  unsafe { Waker::from_raw(raw) }
}

#[test]
fn free_take_waker_returns_the_parked_waker() {
  let probe = Rc::new(Probe);
  let waker = probe_waker(&probe);
  let mut slab = PagedSlab::new();
  let key = slab.alloc(3, 0);
  slab
    .get_checked_mut(key)
    .expect("slot is live")
    .register_waker(&waker);
  assert_eq!(
    Rc::strong_count(&probe),
    3,
    "caller, probe and slot handles"
  );

  let (released, displaced) = slab.free_take_waker(key);
  assert!(released);
  let displaced = displaced.expect("a waiting slot parks a waker");
  assert!(displaced.will_wake(&waker), "the original waker comes back");
  assert_eq!(
    Rc::strong_count(&probe),
    3,
    "the release must hand the waker over instead of dropping it"
  );
  assert_eq!(slab.live_slot_cnt(), 0);

  // A completed slot parks no waker, so the variant reports none.
  let key = slab.alloc(3, 0);
  {
    let slot = slab.get_checked_mut(key).expect("slot is live");
    slot.arm_waker(&waker);
    let _ = slot.complete(0, 0, false);
  }
  let (released, displaced) = slab.free_take_waker(key);
  assert!(released);
  assert!(displaced.is_none(), "a completed slot parks no waker");

  drop(waker);
  drop(displaced);
}
