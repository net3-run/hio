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
fn the_key_packs_and_unpacks_both_halves() {
  let key = SlabKey::new(7, 9);
  assert_eq!(key.index(), 7);
  assert_eq!(key.r#gen(), 9);
  assert_eq!(SlabKey::from_u64(key.to_u64()), key);
}

#[test]
fn reclaim_idle_releases_empty_pages_and_shrinks_the_directory() {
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
fn iterators_visit_exactly_the_live_values() {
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
