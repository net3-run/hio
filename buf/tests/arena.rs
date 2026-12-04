//! Behavior of the page-aligned anonymous arena: alignment, zero fill, bounds,
//! page-granular reclaim and release.

#![expect(
  clippy::disallowed_methods,
  reason = "the test crosses a real thread boundary to prove the mapping is Send + Sync and unmaps on drop"
)]
#[cfg(all(target_os = "linux", not(miri)))]
use std::fs;
use std::thread;

use hio_buf::{ALIGN_4K, BufError, PageArena, io_align, page_byte, page_round_down, page_round_up};

/// Whether this build's kernel can accept a page-reclaim hint; Miri models no
/// hint, so it must report a rejection.
const CAN_DISCARD: bool =
  !cfg!(miri) && cfg!(any(target_os = "linux", target_os = "macos", windows));

/// The exported page helpers agree with the page size of this process.
#[test]
fn page_helper_match_the_process_page() {
  let page = page_byte();
  // Apple silicon maps 16 KiB and some arm64 Linux 64 KiB, so the base page can
  // exceed the direct-I/O floor but never falls below it.
  assert!(page >= ALIGN_4K);
  assert_eq!(io_align(), page.max(ALIGN_4K));
  assert_eq!(page_round_up(0), 0);
  assert_eq!(page_round_down(0), 0);
  assert_eq!(page_round_up(1), page);
  assert_eq!(page_round_down(1), 0);
  assert_eq!(page_round_up(page), page);
  assert_eq!(page_round_down(page), page);
  assert_eq!(page_round_up(page + 1), 2 * page);
  assert_eq!(page_round_down(page + 1), page);
}

/// Whether `/proc/self/maps` still records a mapping that covers `addr`.
#[cfg(all(target_os = "linux", not(miri)))]
fn is_mapped(addr: usize) -> bool {
  let map_li = fs::read_to_string("/proc/self/maps").expect("read /proc/self/maps");
  map_li.lines().any(|line| {
    let Some((span, _)) = line.split_once(' ') else {
      return false;
    };
    let Some((start, end)) = span.split_once('-') else {
      return false;
    };
    let (Ok(start), Ok(end)) = (
      usize::from_str_radix(start, 16),
      usize::from_str_radix(end, 16),
    ) else {
      return false;
    };
    (start..end).contains(&addr)
  })
}

/// A request between whole pages still maps exactly the rounded span, and a
/// whole-page span is accepted for reclaim.
#[test]
fn try_new_rounds_to_whole_pages() {
  let page = page_byte();
  let arena = PageArena::try_new(1).expect("map one base page");
  assert_eq!(arena.len(), page);

  let mut arena = PageArena::try_new(page + 1).expect("map two base pages");
  assert_eq!(arena.len(), 2 * page);
  assert_eq!(arena.len() % page_byte(), 0);
  assert!(arena.discard_range(0, page).is_ok());
}

/// Fresh anonymous pages are aligned, zero-filled and page-rounded.
#[test]
fn aligned_zero_filled() {
  let arena = PageArena::try_new(3 * ALIGN_4K).expect("map whole base pages");
  assert_eq!(arena.len(), page_round_up(3 * ALIGN_4K));
  assert!(!arena.is_empty());
  assert_eq!(arena.as_ptr() as usize % ALIGN_4K, 0);
  assert_eq!(arena.as_slice().len(), arena.len());
  assert!(arena.as_slice().iter().all(|&byte| byte == 0));

  // A payload below one page still maps one whole base page, which is 16 KiB on
  // Apple silicon rather than the 4 KiB direct-I/O floor.
  let tiny = PageArena::new(1);
  assert_eq!(tiny.len(), io_align());
  assert_eq!(tiny.as_ptr() as usize % ALIGN_4K, 0);
  assert!(tiny.as_slice().iter().all(|&byte| byte == 0));
}

/// Writes land in the mapping and read back through the shared view, while a
/// second live arena keeps its own bytes.
#[test]
fn write_then_read() {
  let mut arena = PageArena::new(2 * ALIGN_4K);
  assert_eq!(arena.as_mut_ptr(), arena.as_ptr().cast_mut());
  for (idx, slot) in arena.as_mut_slice().iter_mut().enumerate() {
    *slot = idx as u8;
  }
  assert!(
    arena
      .as_slice()
      .iter()
      .enumerate()
      .all(|(idx, &byte)| byte == idx as u8)
  );

  let mut other = PageArena::new(ALIGN_4K);
  other.as_mut_slice()[0] = 0xFF;
  assert_eq!(arena.as_slice()[0], 0);
  assert_eq!(other.as_slice()[0], 0xFF);
}

/// A zero-byte and an unrepresentable capacity are rejected before any mapping.
#[test]
fn capacity_error() {
  assert_eq!(
    PageArena::try_new(0).unwrap_err(),
    BufError::CapOverflow { cap: 0 }
  );
  assert_eq!(
    PageArena::try_new(usize::MAX).unwrap_err(),
    BufError::CapOverflow { cap: usize::MAX }
  );
}

/// Reclaim rejects a span outside the mapping and never touches an edge that is
/// not a whole kernel page.
#[test]
fn discard_bound() {
  let page = page_byte();
  let len = 2 * page;
  let mut arena = PageArena::try_new(len).expect("map two kernel pages");
  assert_eq!(arena.len(), len);
  arena.as_mut_slice().fill(0xAB);

  assert_eq!(
    arena.discard_range(0, len + 1).unwrap_err(),
    BufError::SliceOutOfBound {
      start: 0,
      end: len + 1,
      limit: len,
    }
  );
  assert_eq!(
    arena.discard_range(len + page, page).unwrap_err(),
    BufError::SliceOutOfBound {
      start: len + page,
      end: len + 2 * page,
      limit: len,
    }
  );
  // An overflowing end is reported saturated instead of wrapping.
  assert_eq!(
    arena.discard_range(usize::MAX, 1).unwrap_err(),
    BufError::SliceOutOfBound {
      start: usize::MAX,
      end: usize::MAX,
      limit: len,
    }
  );

  // Neither a sub-page span, an empty span, nor a span that ends mid-page covers
  // a whole kernel page, so they keep every byte and report a no-op.
  for (off, span) in [(1, page - 1), (len, 0), (0, page - 1)] {
    assert!(!arena.discard_range(off, span).expect("in bounds"));
  }
  assert!(arena.as_slice().iter().all(|&byte| byte == 0xAB));

  // A kernel-page span drops exactly the pages it names; the page below stays.
  assert_eq!(
    arena.discard_range(page, page).expect("in bounds"),
    CAN_DISCARD
  );
  assert!(arena.as_slice()[..page].iter().all(|&byte| byte == 0xAB));
  // Linux zero-fills a dropped anonymous page on the next read.
  if CAN_DISCARD && cfg!(target_os = "linux") {
    assert!(arena.as_slice()[page..].iter().all(|&byte| byte == 0));
  }
}

/// The arena crosses a thread boundary and releases its mapping on drop, even
/// after a reclaim.
#[test]
fn drop_releases_mapping() {
  fn assert_send_sync<T: Send + Sync>() {}
  assert_send_sync::<PageArena>();

  thread::spawn(|| {
    let mut arena = PageArena::new(ALIGN_4K);
    arena.as_mut_slice()[ALIGN_4K - 1] = 7;
    assert_eq!(arena.as_slice()[ALIGN_4K - 1], 7);
  })
  .join()
  .expect("arena thread");

  // Linux lets the kernel report the mapping, so the release is observable.
  #[cfg(all(target_os = "linux", not(miri)))]
  {
    // A large arena keeps the check from racing a later mapping that reuses the
    // freed address range.
    let arena = PageArena::new(64 << 20);
    let addr = arena.as_ptr().addr();
    assert!(is_mapped(addr), "the arena must be mapped while alive");
    drop(arena);
    assert!(!is_mapped(addr), "drop must unmap the arena");
  }

  // A reclaimed arena releases its mapping without a second unmap.
  for page_cnt in 1..=8 {
    let mut arena = PageArena::new(page_cnt * ALIGN_4K);
    arena.as_mut_slice().fill(page_cnt as u8);
    arena
      .discard_range(0, arena.len())
      .expect("drop the whole mapping");
  }
}
