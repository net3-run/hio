//! Header and cursor corruption cases for the shared ring attach path.
//!
//! The header lives in memory another process wrote, so every field is
//! untrusted. Each case rewrites one field of an initialized region and then
//! re-attaches, pinning the rejection variant to the field it guards.

use core::{
  ptr::NonNull,
  sync::atomic::{AtomicU64, Ordering},
};
use std::alloc::{Layout, alloc_zeroed, dealloc};

use crate::{
  error::ShmError,
  shm_ring::{
    CONS_LINE_OFF, PROD_LINE_OFF, RING_MAGIC, RING_VERSION, ShmMpscRing, ShmRingHdr, ShmSpscRing,
  },
};

/// 128-byte aligned zero-initialized region, matching the ring's base contract.
struct Mem {
  ptr: NonNull<u8>,
  layout: Layout,
}

impl Mem {
  fn new(len: usize) -> Self {
    let len = len.max(128).next_multiple_of(128);
    let layout = Layout::from_size_align(len, 128).expect("valid 128B layout");
    // SAFETY: `len > 0` matches `layout` for `alloc_zeroed`.
    let ptr = NonNull::new(unsafe { alloc_zeroed(layout) }).expect("allocation failed");
    Self { ptr, layout }
  }

  fn len(&self) -> usize {
    self.layout.size()
  }

  fn hdr(&mut self) -> &mut ShmRingHdr {
    // The base is 128-byte aligned, as `Mem::new` requests and the ring asserts.
    // SAFETY: the base is 128-byte aligned and covers the fixed header block.
    unsafe { &mut *crate::cast_aligned_mut::<ShmRingHdr>(self.ptr.as_ptr()) }
  }

  /// `off` is either `PROD_LINE_OFF` or `CONS_LINE_OFF`, both 128-byte aligned.
  fn cursor(&self, off: usize) -> &AtomicU64 {
    // SAFETY: `off` stays inside the region and the cursor lines are aligned.
    unsafe { &*crate::cast_aligned_const::<AtomicU64>(self.ptr.as_ptr().add(off)) }
  }
}

impl Drop for Mem {
  fn drop(&mut self) {
    // SAFETY: the pointer and layout come from `Mem::new`.
    unsafe { dealloc(self.ptr.as_ptr(), self.layout) };
  }
}

/// Initializes an SPSC ring of `u64` in a fresh region and returns both.
fn spsc(cap: u32) -> (Mem, usize) {
  let need = ShmSpscRing::<u64>::required_byte_len(cap).expect("required bytes");
  let mem = Mem::new(need);
  // SAFETY: `mem` uniquely owns the region during setup.
  unsafe { ShmSpscRing::<u64>::init_raw(mem.ptr, mem.len(), cap) }.expect("init");
  (mem, need)
}

#[test]
fn magic_version_and_kind_are_rejected() {
  let (mut mem, _) = spsc(4);

  mem.hdr().magic = !mem.hdr().magic;
  // SAFETY: the region stays mapped; only the header bytes changed.
  let err = unsafe { ShmSpscRing::<u64>::attach_raw(mem.ptr, mem.len()) }.err();
  assert_eq!(err, Some(ShmError::BadMagic), "flipped magic");

  mem.hdr().magic = RING_MAGIC;
  mem.hdr().version = RING_VERSION + 1;
  // SAFETY: the region stays mapped; only the header bytes changed.
  let err = unsafe { ShmSpscRing::<u64>::attach_raw(mem.ptr, mem.len()) }.err();
  assert_eq!(err, Some(ShmError::VersionMismatch), "bumped version");

  mem.hdr().version = RING_VERSION;
  // An SPSC region must not be attachable as MPSC, and vice versa.
  // SAFETY: the region stays mapped; the flavor tag alone changed.
  let err = unsafe { ShmMpscRing::<u64>::attach_raw(mem.ptr, mem.len()) }.err();
  assert_eq!(err, Some(ShmError::KindMismatch), "spsc attached as mpsc");
}

#[test]
fn geometry_fields_are_revalidated() {
  let (mut mem, need) = spsc(4);

  mem.hdr().cap = 0;
  // SAFETY: the region stays mapped; only the header bytes changed.
  let err = unsafe { ShmSpscRing::<u64>::attach_raw(mem.ptr, mem.len()) }.err();
  assert_eq!(err, Some(ShmError::InvalidCap), "zero capacity");

  let (mut mem, need2) = spsc(4);
  let _ = need;
  // A widened capacity changes the derived geometry, so the stored fingerprint
  // and slot span no longer match.
  mem.hdr().cap = 5;
  // SAFETY: the region stays mapped; only the header bytes changed.
  let err = unsafe { ShmSpscRing::<u64>::attach_raw(mem.ptr, mem.len()) }.err();
  assert_eq!(err, Some(ShmError::LayoutMismatch), "rewritten capacity");

  // One byte short of the geometry the header claims.
  let (mem, need3) = spsc(4);
  // SAFETY: the region stays mapped; the caller simply reports a shorter length.
  let err = unsafe { ShmSpscRing::<u64>::attach_raw(mem.ptr, need3 - 1) }.err();
  assert_eq!(err, Some(ShmError::BufferTooSmall), "truncated region");
  let _ = need2;
}

#[test]
fn misaligned_base_is_rejected_before_the_header_is_read() {
  let (mem, need) = spsc(4);
  // Grow the region so a deliberately misaligned base still fits the geometry.
  let wide = Mem::new(need + 128);
  // SAFETY: `wide` owns at least `need` bytes past the shifted base.
  let shifted = unsafe { wide.ptr.as_ptr().add(8) };
  // SAFETY: `shifted` points inside `wide` and is only used for the check.
  let base = unsafe { NonNull::new_unchecked(shifted) };
  // SAFETY: the region is mapped; the base is simply not 128-byte aligned.
  let err = unsafe { ShmSpscRing::<u64>::attach_raw(base, need) }.err();
  assert_eq!(err, Some(ShmError::Unaligned), "misaligned base");
  drop(mem);
}

#[test]
fn forged_cursors_stay_within_capacity() {
  let cap = 8u32;
  let (mem, _) = spsc(cap);
  let forged = [0u64, 1, u64::MAX - 1, u64::MAX, u64::from(cap) * 3];
  for &head in &forged {
    for &tail in &forged {
      mem.cursor(CONS_LINE_OFF).store(head, Ordering::Release);
      mem.cursor(PROD_LINE_OFF).store(tail, Ordering::Release);
      // SAFETY: the region is mapped and single-threaded here; the cursors are
      // the only forged inputs and every operation must stay bounded.
      let ring = unsafe { ShmSpscRing::<u64>::attach_raw(mem.ptr, mem.len()) }
        .expect("attach tolerates forged cursors");
      assert!(
        ring.len() <= ring.cap(),
        "len clamped for head={head} tail={tail}"
      );
      let _ = ring.is_empty();
      assert_eq!(ring.is_full(), ring.len() >= ring.cap());
      let _ = ring.try_pop();
      let _ = ring.try_push(7);
      let _ = ring.push_batch(&[8, 9]);
      let _ = ring.pop_batch(&mut Vec::new());
    }
  }

  // The MPSC variant refuses a slot whose turn counter is ahead of the tail.
  let need = ShmMpscRing::<u64>::required_byte_len(cap).expect("required bytes");
  let mem = Mem::new(need);
  // SAFETY: `mem` uniquely owns the region during setup.
  unsafe { ShmMpscRing::<u64>::init_raw(mem.ptr, mem.len(), cap) }.expect("init mpsc");
  mem.cursor(CONS_LINE_OFF).store(0, Ordering::Release);
  mem.cursor(PROD_LINE_OFF).store(u64::MAX, Ordering::Release);
  // SAFETY: the region is mapped; the forged tail only exercises the refusal path.
  let ring = unsafe { ShmMpscRing::<u64>::attach_raw(mem.ptr, mem.len()) }
    .expect("attach tolerates a forged tail");
  assert!(ring.len() <= ring.cap());
  assert!(matches!(ring.try_push(1), Err(1)));
}
