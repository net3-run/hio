//! Reclaim-span tests for the private `PageArena` helper.

use super::discard_span;

/// The reclaim span is a pure function of the requested range and the base
/// page, so the 4 KB and 16 KB hosts are both pinned without mapping memory.
/// The test stays in-tree because `discard_span` is a crate-private helper.
#[test]
fn discard_span_covers_whole_base_page() {
  for &page in &[4 * 1024usize, 16 * 1024] {
    // A whole page, or a run of them, maps one-to-one.
    assert_eq!(discard_span(0, page, page), Some((0, page)));
    assert_eq!(discard_span(0, 3 * page, page), Some((0, 3 * page)));
    // A range below, between, or ending inside a page covers none.
    assert_eq!(discard_span(0, page - 1, page), None);
    assert_eq!(discard_span(1, page - 1, page), None);
    assert_eq!(discard_span(1, page, page), None);
    assert_eq!(discard_span(page - 1, page, page), None);
    // Both sub-page edges are trimmed inward.
    assert_eq!(discard_span(1, 2 * page - 1, page), Some((page, 2 * page)));
    assert_eq!(
      discard_span(page - 1, 2 * page, page),
      Some((page, 2 * page))
    );
  }
}
