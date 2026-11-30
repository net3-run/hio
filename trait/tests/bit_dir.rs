//! Two-level bitmap directory: inline word, overflow words and bulk clears.

use hio_trait::BitDir;

#[test]
fn lowest_tracks_inline_and_overflow_words() {
  let mut bits = BitDir::new();
  assert!(bits.is_empty());
  assert_eq!(bits.lowest(), None);
  bits.set(63);
  assert_eq!(bits.lowest(), Some(63));
  bits.set(0);
  assert_eq!(bits.lowest(), Some(0));
  bits.set(64);
  bits.set(130);
  assert_eq!(bits.lowest(), Some(0));
  bits.clear(0);
  assert_eq!(bits.lowest(), Some(63));
  bits.clear(63);
  assert_eq!(bits.lowest(), Some(64));
  bits.clear(64);
  assert_eq!(bits.lowest(), Some(130));
  assert!(bits.contains(130));
  assert_eq!(bits.count(), 1);
}

#[test]
fn far_bits_beyond_the_summary_word_still_resolve() {
  let mut bits = BitDir::new();
  bits.set(4096);
  bits.set(5000);
  assert_eq!(bits.lowest(), Some(4096));
  bits.clear(4096);
  assert_eq!(bits.lowest(), Some(5000));
  bits.clear_all();
  assert!(bits.is_empty());
}

#[test]
fn clear_from_drops_the_tail_and_trims_overflow() {
  let mut bits = BitDir::new();
  for idx in [1usize, 63, 64, 100, 4096] {
    bits.set(idx);
  }
  bits.clear_from(64);
  assert_eq!(bits.lowest(), Some(1));
  assert!(bits.contains(63));
  assert!(!bits.contains(64));
  assert!(!bits.contains(100));
  assert!(!bits.contains(4096));
  assert_eq!(bits.word_cnt(), 1);
  bits.clear_from(0);
  assert!(bits.is_empty());
  assert_eq!(bits.word_cnt(), 1);
}

#[test]
fn clear_from_below_the_inline_word_drops_every_overflow_bit() {
  let mut bits = BitDir::new();
  bits.set(1);
  bits.set(70);
  bits.set(4000);
  bits.clear_from(10);
  assert_eq!(bits.lowest(), Some(1));
  assert!(!bits.contains(70));
  assert!(!bits.contains(4000));
  assert_eq!(bits.word_cnt(), 1);
  bits.clear_from(1);
  assert!(bits.is_empty());
}
