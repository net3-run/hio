//! Generation-guarded dense slot table: reuse, retirement and reset boundaries.

use core::cell::Cell;
use std::rc::Rc;

use hio_slab::{GEN_MAX, GenSlab, ReadyKey};

/// Value that reports its release to a shared counter.
struct Counted(Rc<Cell<usize>>);

impl Drop for Counted {
  fn drop(&mut self) {
    self.0.set(self.0.get() + 1);
  }
}

#[test]
fn insert_resolves_and_remove_releases() {
  let mut slab = GenSlab::new();
  let first = slab.insert(10u32);
  let second = slab.insert(20u32);
  assert_eq!(slab.len(), 2);
  assert!(!slab.is_empty());
  assert_eq!(slab.get(first), Some(&10));
  assert_eq!(slab.get(second), Some(&20));
  assert!(slab.contains(second));
  *slab.get_mut(first).expect("a live key must resolve") = 11;
  assert_eq!(slab.get(first), Some(&11));
  assert_eq!(slab.remove(second), Some(20));
  assert_eq!(slab.len(), 1);
  assert!(
    slab.get(second).is_none(),
    "a released key must not resolve"
  );
  assert_eq!(slab.remove(second), None, "a release happens once");
}

#[test]
fn reuse_advances_the_generation_and_rejects_the_stale_key() {
  let mut slab = GenSlab::new();
  let first = slab.insert(1u8);
  assert_eq!(first.idx, 0, "the first handout is the first slot");
  assert_eq!(first.r#gen, 1, "the first key carries generation one");
  assert_eq!(slab.remove(first), Some(1));
  let next = slab.insert(2u8);
  assert_eq!(next.idx, first.idx, "the freed index is reused first");
  assert_ne!(next.r#gen, first.r#gen, "reuse must advance the generation");
  assert!(slab.get(first).is_none(), "the stale key must miss");
  assert_eq!(slab.get(next), Some(&2));
  assert_eq!(slab.remove(first), None, "a stale release changes nothing");
  assert_eq!(slab.len(), 1);
}

#[test]
fn foreign_and_zero_keys_resolve_nothing() {
  let mut slab = GenSlab::new();
  let key = slab.insert(7u32);
  let outside = ReadyKey::new(key.idx + 9, key.r#gen);
  let zero_gen = ReadyKey::new(key.idx, 0);
  assert!(slab.get(outside).is_none());
  assert!(slab.get(zero_gen).is_none());
  assert!(slab.get_mut(zero_gen).is_none());
  assert_eq!(slab.remove(outside), None);
  assert_eq!(slab.remove(zero_gen), None);
  assert_eq!(slab.len(), 1, "rejected keys never release a live entry");
}

#[test]
fn exhausted_slot_retires_instead_of_wrapping() {
  let mut slab = GenSlab::with_gen(GEN_MAX);
  let key = slab.insert(1u8);
  assert_eq!(key.r#gen, GEN_MAX, "the floor is the configured generation");
  assert_eq!(slab.remove(key), Some(1));
  let next = slab.insert(2u8);
  assert_ne!(
    next.idx, key.idx,
    "an exhausted generation retires its slot instead of reusing it"
  );
  assert_eq!(next.idx, key.idx + 1);
  assert!(slab.get(key).is_none());
}

#[test]
fn reset_at_the_generation_ceiling_never_reuses_an_index() {
  let mut slab = GenSlab::with_gen(GEN_MAX);
  let key = slab.insert(1u8);
  slab.reset();
  assert!(slab.is_empty());
  assert_eq!(
    slab.slot_cnt(),
    1,
    "a table at the generation ceiling keeps its slots in place"
  );
  let fresh = slab.insert(2u8);
  assert_ne!(fresh.idx, key.idx, "an exhausted slot is not restarted");
  assert!(slab.get(key).is_none());
  assert_eq!(slab.get(fresh), Some(&2));
}

#[test]
fn reset_invalidates_every_earlier_key() {
  let mut slab = GenSlab::new();
  let first = slab.insert(1u8);
  let second = slab.insert(2u8);
  slab.reset();
  assert!(slab.is_empty());
  assert_eq!(slab.slot_cnt(), 0, "the slot array is released");
  assert!(slab.get(first).is_none() && slab.get(second).is_none());
  let fresh = slab.insert(3u8);
  assert_eq!(fresh.idx, 0, "indices restart after a reset");
  assert_ne!(
    fresh.r#gen, first.r#gen,
    "the floor rises above every old key"
  );
  assert!(slab.get(first).is_none());
  assert_eq!(slab.get(fresh), Some(&3));
}

#[test]
fn overflowing_generations_are_rejected() {
  let mut slab = GenSlab::new();
  let key = slab.insert(1u8);
  for bad in [
    ReadyKey::new(key.idx, GEN_MAX + 1),
    ReadyKey::new(key.idx, u32::MAX),
  ] {
    assert!(slab.get(bad).is_none());
    assert!(slab.get_mut(bad).is_none());
    assert_eq!(slab.remove(bad), None);
  }
  assert_eq!(
    slab.len(),
    1,
    "a rejected generation never releases the live entry"
  );
}

#[test]
fn with_gen_clamps_into_the_usable_range() {
  let mut zero = GenSlab::with_gen(0);
  assert_eq!(zero.insert(1u8).r#gen, 1, "zero is reserved for no key");
  let mut high = GenSlab::with_gen(u32::MAX);
  assert_eq!(
    high.insert(1u8).r#gen,
    GEN_MAX,
    "the live marker must not overlap the generation"
  );
}

#[test]
fn ceiling_reset_advances_below_ceiling_slots_and_retires_the_rest() {
  let mut slab = GenSlab::with_gen(GEN_MAX - 2);
  let first = slab.insert(1u8);
  slab.insert(2u8);
  // Promote both holes up to the ceiling before the reset.
  assert_eq!(slab.remove(first), Some(1));
  let promoted = slab.insert(3u8);
  assert_eq!((promoted.idx, promoted.r#gen), (first.idx, GEN_MAX - 1));
  assert_eq!(slab.remove(promoted), Some(3));
  assert_eq!(slab.insert(4u8).r#gen, GEN_MAX);

  // The ceiling branch keeps the slots: the exhausted index retires, while the
  // slot below the ceiling advances and returns to the free list.
  slab.reset();
  assert!(slab.is_empty());
  assert_eq!(slab.slot_cnt(), 2);
  let reused = slab.insert(5u8);
  assert_eq!((reused.idx, reused.r#gen), (1, GEN_MAX - 1));
}

#[test]
fn free_list_reuses_the_most_recent_hole_first() {
  let mut slab = GenSlab::new();
  let key_li: Vec<_> = (0..3u8).map(|val| slab.insert(val)).collect();
  for &key in &key_li {
    assert!(slab.remove(key).is_some());
  }
  assert_eq!(slab.slot_cnt(), 3);
  let reused: Vec<u32> = (0..3u8).map(|val| slab.insert(val).idx).collect();
  assert_eq!(
    reused,
    vec![key_li[2].idx, key_li[1].idx, key_li[0].idx],
    "the intrusively linked free list reuses holes in LIFO order"
  );
  assert_eq!(slab.slot_cnt(), 3, "every hole is recycled in place");
}

#[test]
fn reset_and_drop_release_every_live_value_once() {
  let log = Rc::new(Cell::new(0));
  let mut slab = GenSlab::new();
  slab.insert(Counted(Rc::clone(&log)));
  slab.insert(Counted(Rc::clone(&log)));
  assert_eq!(log.get(), 0);

  // The slot array is released, so every live `ManuallyDrop` must run its
  // destructor before the entries go away.
  slab.reset();
  assert_eq!(log.get(), 2);
  assert_eq!(slab.slot_cnt(), 0);

  // The ceiling branch keeps the slots in place and drops their values too.
  let mut ceiling = GenSlab::with_gen(GEN_MAX);
  ceiling.insert(Counted(Rc::clone(&log)));
  ceiling.reset();
  assert_eq!(log.get(), 3);
  assert_eq!(ceiling.slot_cnt(), 1);

  // A plain drop releases the values still live in the table.
  slab.insert(Counted(Rc::clone(&log)));
  drop(slab);
  assert_eq!(log.get(), 4);
  assert_eq!(Rc::strong_count(&log), 1);
}

#[test]
fn iter_yields_every_live_entry_with_its_key() {
  let mut slab = GenSlab::new();
  let first = slab.insert(10u8);
  let second = slab.insert(20u8);
  let third = slab.insert(30u8);
  slab.remove(second);
  let seen: Vec<(u32, u8)> = slab.iter().map(|(key, val)| (key.idx, *val)).collect();
  assert_eq!(seen, vec![(first.idx, 10), (third.idx, 30)]);
  for (key, val) in slab.iter_mut() {
    if key.idx == first.idx {
      *val = 11;
    }
  }
  assert_eq!(slab.get(first), Some(&11));
  assert_eq!(slab.get(third), Some(&30));
}

#[test]
fn key_packs_and_unpacks_through_usize() {
  let key = ReadyKey::new(0x1234_5678, 0x9ABC_DEF0);
  let raw = GenSlab::<u8>::to_usize(key);
  if usize::BITS >= u64::BITS {
    assert_eq!(
      GenSlab::<u8>::from_usize(raw.expect("a 64-bit word holds the key")),
      key
    );
  } else {
    assert!(
      raw.is_none(),
      "a narrow word must not truncate the generation"
    );
  }
}
