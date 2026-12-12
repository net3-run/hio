//! Generation-floor behaviour of [`GenSlab::reset`].

use super::*;

/// `reset` follows a partially wrapped entry forward instead of jumping back.
#[test]
fn reset_folds_a_partial_wrap_forward() {
  let mut slab = GenSlab::with_gen(1);
  slab.insert(0u32);
  slab.insert(0u32);
  // Entry zero wrapped to two, while entry one sits at the cap. A linear `max`
  // would wrap the floor back to one and reissue the generation entry zero
  // just used.
  slab.entry_li[0].state = 2 | VACANT_BIT;
  slab.entry_li[1].state = GEN_MAX | VACANT_BIT;

  slab.reset();
  let key = slab.insert(1u32);
  assert_eq!(key.idx, 0);
  assert_eq!(key.r#gen, 3, "the floor steps past the wrapped entry");
}

/// A release at a custom cap wraps the generation back to one.
#[test]
fn a_custom_generation_cap_wraps_early() {
  let mut slab = GenSlab::with_gen_max(3, 3);
  let key = slab.insert(0u32);
  assert_eq!(key.r#gen, 3);
  assert_eq!(slab.remove(key), Some(0));
  assert_eq!(
    slab.insert(0u32).r#gen,
    1,
    "the generation wraps at the cap"
  );
}
