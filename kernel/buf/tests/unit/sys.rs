//! Page-size and alignment tests for the private `sys` helpers.

use super::{io_align_with, round_down_with, round_up_with};
use crate::ALIGN_4K;

/// The page-parameterized rounding behind `page_round_up`/`page_round_down`
/// must agree for the 4 KB base page and the 16 KB Apple silicon page.
#[test]
fn page_rounding_covers_4k_and_16k_page() {
  for &page in &[4 * 1024usize, 16 * 1024] {
    assert_eq!(round_up_with(0, page), 0);
    assert_eq!(round_up_with(1, page), page);
    assert_eq!(round_up_with(page - 1, page), page);
    assert_eq!(round_up_with(page, page), page);
    assert_eq!(round_up_with(page + 1, page), 2 * page);
    assert_eq!(round_up_with(3 * page - 1, page), 3 * page);

    assert_eq!(round_down_with(0, page), 0);
    assert_eq!(round_down_with(1, page), 0);
    assert_eq!(round_down_with(page - 1, page), 0);
    assert_eq!(round_down_with(page, page), page);
    assert_eq!(round_down_with(page + 1, page), page);
    assert_eq!(round_down_with(3 * page - 1, page), 2 * page);
  }
}

/// `io_align` never drops below the 4 KB direct-I/O floor.
#[test]
fn io_alignment_covers_4k_and_16k_page() {
  assert_eq!(io_align_with(4 * 1024), 4 * 1024);
  assert_eq!(io_align_with(16 * 1024), 16 * 1024);
  assert_eq!(io_align_with(1024), ALIGN_4K);
}

/// Rounding an unrepresentable length saturates instead of wrapping.
#[test]
fn page_round_up_saturates() {
  assert_eq!(round_up_with(usize::MAX, 4 * 1024), usize::MAX);
  assert_eq!(round_up_with(usize::MAX, 16 * 1024), usize::MAX);
}

/// The injected page drives `page_byte`, `io_align` and both rounders.
#[test]
fn injected_page_covers_4k_16k_and_64k() {
  for &page in &[4 * 1024usize, 16 * 1024, 64 * 1024] {
    let _guard = super::page_byte_inject(page);
    assert_eq!(crate::page_byte(), page);
    assert_eq!(crate::io_align(), page);
    assert_eq!(crate::page_round_up(0), 0);
    assert_eq!(crate::page_round_up(1), page);
    assert_eq!(crate::page_round_up(page - 1), page);
    assert_eq!(crate::page_round_up(page), page);
    assert_eq!(crate::page_round_up(page + 1), 2 * page);
    assert_eq!(crate::page_round_down(page - 1), 0);
    assert_eq!(crate::page_round_down(page), page);
    assert_eq!(crate::page_round_down(page + 1), page);
    assert_eq!(crate::page_round_down(3 * page - 1), 2 * page);
  }
}
