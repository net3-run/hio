//! Generation and page-reclaim behaviour of [`PagedGenSlab`].

use hio_slab::{PAGE_SLOT_CNT, PagedGenSlab, SlabKey};

#[test]
fn insert_get_and_remove_round_trip() {
  let mut slab = PagedGenSlab::new();
  let first = slab.insert(10u32);
  let second = slab.insert(20u32);
  assert_eq!(slab.len(), 2);
  assert_eq!(slab.get(first), Some(&10));
  assert_eq!(slab.get(second), Some(&20));

  *slab.get_mut(first).expect("first value") = 11;
  assert_eq!(slab.get(first), Some(&11));

  assert_eq!(slab.remove(first), Some(11));
  assert_eq!(slab.len(), 1);
  assert_eq!(slab.get(first), None);
  assert_eq!(slab.remove(first), None);
}

#[test]
fn a_stale_key_never_reaches_the_reused_slot() {
  let mut slab = PagedGenSlab::new();
  let old = slab.insert(1u8);
  assert_eq!(slab.remove(old), Some(1));

  // The same slot is handed out again because the table prefers the lowest free
  // index; the generation guard keeps the old key out.
  let new = slab.insert(2u8);
  assert_eq!(new.index(), old.index());
  assert_ne!(new.r#gen(), old.r#gen());
  assert_eq!(slab.get(old), None);
  assert_eq!(slab.get(new), Some(&2));
  assert_eq!(slab.remove(old), None);
  assert_eq!(slab.remove(new), Some(2));
}

#[test]
fn the_key_packs_and_unpacks_both_side() {
  let key = SlabKey::new(7, 9);
  assert_eq!(key.index(), 7);
  assert_eq!(key.r#gen(), 9);
  assert_eq!(SlabKey::from_u64(key.to_u64()), key);
}

#[test]
fn reclaim_idle_releases_an_empty_page() {
  let mut slab = PagedGenSlab::new();
  let mut key_li = Vec::new();
  for idx in 0..(PAGE_SLOT_CNT * 3) {
    key_li.push(slab.insert(idx));
  }
  let stale = key_li[0];
  let page_cnt = slab.page_cnt();
  assert_eq!(page_cnt, 3);
  assert_eq!(slab.capacity(), PAGE_SLOT_CNT * 3);

  for key in key_li.drain(..) {
    assert!(slab.remove(key).is_some());
  }
  assert!(slab.is_empty());
  assert_eq!(slab.reclaim_idle(), page_cnt);
  assert_eq!(slab.page_cnt(), 0);
  assert_eq!(slab.capacity(), 0);

  // A reopened slot starts past every generation the released pages handed out,
  // so an old key stays unreachable.
  let fresh = slab.insert(3usize);
  assert_eq!(
    slab.get(stale),
    None,
    "the released page cannot revive a key"
  );
  assert_eq!(slab.get(fresh), Some(&3));
}

#[test]
fn iter_visits_exactly_a_live_value() {
  let mut slab = PagedGenSlab::new();
  let keep = slab.insert(100u32);
  let drop_key = slab.insert(200u32);
  let _ = slab.remove(drop_key);

  let live: Vec<_> = slab.iter().map(|(_, val)| *val).collect();
  assert_eq!(live, vec![100]);

  for (key, val) in slab.iter_mut() {
    assert_eq!(key, keep);
    *val += 1;
  }
  assert_eq!(slab.get(keep), Some(&101));
}

#[test]
fn sparse_iter_and_page_cnt_track_holes_across_pages() {
  let mut slab = PagedGenSlab::new();
  let mut key_li = Vec::new();
  for idx in 0..(PAGE_SLOT_CNT * 3 + 5) {
    key_li.push(slab.insert(idx));
  }
  assert_eq!(slab.page_cnt(), 4);

  // Empty page #1 completely while keeping pages #0, #2 and #3 occupied.
  for key in key_li.drain(PAGE_SLOT_CNT..(PAGE_SLOT_CNT * 2)) {
    assert!(slab.remove(key).is_some());
  }
  assert_eq!(slab.reclaim_idle(), 1);
  assert_eq!(slab.page_cnt(), 3);
  assert_eq!(slab.capacity(), PAGE_SLOT_CNT * 4);

  let mut sum = 0usize;
  for (_, val) in slab.iter_mut() {
    *val += 1;
    sum += *val;
  }
  let live_cnt = slab.iter().count();
  assert_eq!(live_cnt, slab.len());
  assert!(sum > 0);

  // Draining everything shrinks both the live pages and the directory.
  for key in key_li {
    assert!(slab.remove(key).is_some());
  }
  assert_eq!(slab.reclaim_idle(), 3);
  assert_eq!(slab.page_cnt(), 0);
  assert_eq!(slab.capacity(), 0);
}
