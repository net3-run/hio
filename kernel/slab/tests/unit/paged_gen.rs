//! Generation wrap behaviour of the paged generation slab.

use super::*;

/// A floor near the cap follows a slot that wrapped to two instead of stalling.
#[test]
fn floor_advances_past_a_wrapped_slot() {
  let mut slab = PagedGenSlab::new();
  slab.gen_floor = u32::MAX - 2;
  let stale = slab.insert(1u8);
  assert_eq!(stale.r#gen, u32::MAX - 2);
  assert_eq!(slab.remove(stale), Some(1));
  // The slot wrapped all the way back to two while its siblings stayed near the
  // cap.
  slab.page_li[0].as_mut().expect("page zero is live").gen_li[0] = 2;

  assert_eq!(slab.reclaim_idle(0), 1);
  assert_eq!(slab.gen_floor, 2, "the floor follows the wrapped slot");
  assert_eq!(slab.page_cnt(), 0);

  let fresh = slab.insert(2u8);
  assert_eq!(fresh.idx, stale.idx);
  assert_eq!(fresh.r#gen, 2);
  assert_eq!(slab.get(stale), None);
}

/// Partial wrap does not drag the floor back to one.
#[test]
fn floor_does_not_fall_back_to_one() {
  let mut slab = PagedGenSlab::new();
  let stale = slab.insert(1u8);
  assert_eq!(slab.remove(stale), Some(1));
  {
    let page = slab.page_li[0].as_mut().expect("page zero is live");
    page.gen_li[0] = 2;
    page.gen_li[1..].fill(u32::MAX);
  }

  assert_eq!(slab.reclaim_idle(0), 1);
  assert_eq!(slab.gen_floor, 2, "the floor must not fall back to one");

  let fresh = slab.insert(2u8);
  assert_eq!(fresh.idx, stale.idx);
  assert_eq!(fresh.r#gen, 2);
  assert_eq!(slab.get(stale), None);
}

/// A slot crossing `u32::MAX` wraps to one and its page still reclaims.
#[test]
fn generation_wraps_and_page_reclaims() {
  let mut slab = PagedGenSlab::new();
  let key = slab.insert(1u8);
  {
    let page = slab.page_li[0].as_mut().expect("page zero is live");
    page.gen_li[0] = u32::MAX - 2;
  }
  let mut key = SlabKey::new(key.idx, u32::MAX - 2);
  let expect_gen_li = [u32::MAX - 1, u32::MAX, 1, 2];

  // The same slot serves every round; the generation crosses the cap and wraps
  // to one without opening another page.
  for expect_gen in expect_gen_li {
    assert_eq!(slab.remove(key), Some(1));
    key = slab.insert(1u8);
    assert_eq!(key.idx, 0);
    assert_eq!(key.r#gen, expect_gen);
    assert_eq!(slab.page_cnt(), 1, "the slot must stay on its page");
  }

  assert_eq!(slab.remove(key), Some(1));
  // A page whose newest generation is the cap still reclaims, and the floor
  // wraps instead of saturating.
  slab.page_li[0]
    .as_mut()
    .expect("page zero is live")
    .gen_li
    .fill(u32::MAX);
  assert_eq!(
    slab.reclaim_idle(0),
    1,
    "an empty page is always reclaimable"
  );
  assert_eq!(slab.page_cnt(), 0);
  assert_eq!(slab.gen_floor, 1, "the floor wraps instead of saturating");

  // A reopened slot starts past the released page and never revives the key.
  let stale = key;
  let fresh = slab.insert(2u8);
  assert_eq!(fresh.idx, 0);
  assert_eq!(slab.get(stale), None);
  assert_eq!(slab.get(fresh), Some(&2));
}
