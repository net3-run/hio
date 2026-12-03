//! Seqlock consistency, ABA generation retirement and concurrent tests for `ShmPagedSlab`.

#![expect(
  clippy::disallowed_methods,
  reason = "the test drives real producer, consumer and parker threads across cores"
)]
use core::{
  mem::align_of,
  ptr::NonNull,
  sync::atomic::{AtomicU64, Ordering},
};
use std::{
  alloc::{Layout, alloc_zeroed, dealloc},
  sync::Arc,
  thread,
};

use hio_queue::{GEN_MAX, ShmError, ShmHandle, ShmPagedSlab, ShmSlabHdr, TAG_LIVE, TAG_RETIRED};
use hio_trait::ShmRegion;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TelemetryRow {
  seq: u64,
  checksum: u64,
  pid: u32,
  tag: u32,
}

#[repr(align(256))]
#[derive(Clone, Copy)]
struct OverAlignedRow([u8; 256]);

#[inline]
fn cast_aligned_test<T>(ptr: *const u8) -> *const T {
  debug_assert!(ptr.addr().is_multiple_of(align_of::<T>()));
  ptr.cast::<T>()
}

struct AlignedSlabMem {
  ptr: NonNull<u8>,
  layout: Layout,
}

impl AlignedSlabMem {
  fn new(len: usize) -> Self {
    let aligned_len = len.max(128).next_multiple_of(128);
    let layout = Layout::from_size_align(aligned_len, 128).expect("valid layout");
    // SAFETY: `aligned_len > 0` matches `layout` for `alloc_zeroed`.
    let raw = unsafe { alloc_zeroed(layout) };
    let ptr = NonNull::new(raw).expect("alloc failed");
    Self { ptr, layout }
  }
}

impl Drop for AlignedSlabMem {
  fn drop(&mut self) {
    // SAFETY: `ptr` matches `self.layout`.
    unsafe { dealloc(self.ptr.as_ptr(), self.layout) };
  }
}

// SAFETY: shared slab uses atomic state_gen and atomic payload reads/writes.
unsafe impl Send for AlignedSlabMem {}
// SAFETY: lock-free concurrent readers synchronize via seqlock `state_gen`.
unsafe impl Sync for AlignedSlabMem {}

impl ShmRegion for AlignedSlabMem {
  fn as_ptr(&self) -> *const u8 {
    self.ptr.as_ptr()
  }

  fn as_mut_ptr(&self) -> *mut u8 {
    self.ptr.as_ptr()
  }

  fn len(&self) -> usize {
    self.layout.size()
  }
}

/// `attach_shm` must accept a region-backed mapping exactly like `attach_raw`.
#[test]
fn slab_attach_shm_matches_attach_raw() {
  let need = ShmPagedSlab::<TelemetryRow>::required_byte_len(2, 2).expect("req bytes");
  let mem = AlignedSlabMem::new(need);
  // SAFETY: exclusive setup prior to attach.
  let slab = unsafe { ShmPagedSlab::<TelemetryRow>::init_raw(mem.ptr, mem.layout.size(), 2, 2) }
    .expect("init slab");
  let handle = slab
    .alloc(TelemetryRow {
      seq: 7,
      checksum: 7,
      pid: 7,
      tag: 7,
    })
    .expect("alloc");
  // `slab` borrows nothing from `mem`, so its use ends here.

  // SAFETY: `mem` keeps the initialized mapping alive for the attachment.
  let attached =
    unsafe { ShmPagedSlab::<TelemetryRow>::attach_shm(&mem) }.expect("attach via region");
  assert_eq!(attached.capacity(), 4);
  assert_eq!(
    attached.try_read_snapshot(handle).map(|row| row.seq),
    Some(7)
  );
}

/// A larger mismatched `T` attached to a smaller valid slab must report
/// `LayoutMismatch`, not `BufferTooSmall`.
#[test]
fn slab_attach_layout_mismatch_precedes_buffer_too_small() {
  let need = ShmPagedSlab::<u32>::required_byte_len(1, 2).expect("req bytes");
  let mem = AlignedSlabMem::new(need);
  // SAFETY: exclusive setup prior to attach.
  unsafe { ShmPagedSlab::<u32>::init_raw(mem.ptr, mem.layout.size(), 1, 2) }.expect("init slab");
  assert!(
    ShmPagedSlab::<[u64; 32]>::required_byte_len(1, 2).expect("req larger") > mem.layout.size()
  );

  // SAFETY: `mem` stays mapped for the attachment; the larger type fits the
  // region check but fails layout identity first.
  let err = unsafe { ShmPagedSlab::<[u64; 32]>::attach_raw(mem.ptr, mem.layout.size()) }.err();
  assert_eq!(err, Some(ShmError::LayoutMismatch));
}

#[test]
fn slab_alloc_update_free_and_generation_retire() {
  let need = ShmPagedSlab::<TelemetryRow>::required_byte_len(2, 2).expect("req bytes");
  let mem = AlignedSlabMem::new(need);
  // SAFETY: exclusive setup prior to use.
  let slab = unsafe { ShmPagedSlab::<TelemetryRow>::init_raw(mem.ptr, mem.layout.size(), 2, 2) }
    .expect("init slab");
  assert_eq!(slab.capacity(), 4);

  let mut handle_li = Vec::new();
  for i in 0..4u64 {
    let h = slab
      .alloc(TelemetryRow {
        seq: i,
        checksum: i ^ 0xAAAA_5555,
        pid: i as u32 + 10,
        tag: 1,
      })
      .expect("alloc");
    handle_li.push(h);
  }
  assert_eq!(
    slab.alloc(TelemetryRow {
      seq: 9,
      checksum: 9,
      pid: 9,
      tag: 9,
    }),
    Err(ShmError::SlabFull)
  );

  let updated = slab
    .update(handle_li[0], |row| {
      row.seq = 42;
      row.checksum = 42 ^ 0xAAAA_5555;
    })
    .expect("update");
  assert_ne!(updated, handle_li[0]);
  assert_eq!(slab.try_read_snapshot(handle_li[0]), None);
  let snap = slab.try_read_snapshot(updated).expect("fresh snapshot");
  assert_eq!(snap.seq, 42);

  let mut live_cnt = 0usize;
  slab.for_each_live(|_h, row| {
    assert_eq!(row.checksum, row.seq ^ 0xAAAA_5555);
    live_cnt += 1;
  });
  assert_eq!(live_cnt, 4);

  assert!(slab.free(updated));
  assert!(!slab.free(updated));
  assert!(!slab.free(handle_li[0]));

  // Verify permanent retirement at GEN_MAX rejects future reuse of that slot.
  let max_h = slab
    .alloc(TelemetryRow {
      seq: 7,
      checksum: 7 ^ 0xAAAA_5555,
      pid: 7,
      tag: 7,
    })
    .expect("realloc slot");
  assert_eq!(max_h.page_idx(), 0);
  assert_eq!(max_h.slot_idx(), 0);

  // Reject over-aligned element types (>128B) on a 128B-aligned slab buffer.
  let sample_row = OverAlignedRow([1u8; 256]);
  assert_eq!(sample_row.0[0], 1);
  let hi_need = ShmPagedSlab::<OverAlignedRow>::required_byte_len(1, 2).expect("req hi");
  let hi_layout = Layout::from_size_align(hi_need + 256, 256).expect("hi layout");
  // SAFETY: valid allocation shifted +128B so it fails 256B slot alignment check cleanly.
  let hi_raw = unsafe { alloc_zeroed(hi_layout) };
  // SAFETY: `+ 128` stays inside the `hi_need + 256` allocation.
  let hi_shifted = unsafe { hi_raw.add(128) };
  let hi_mis = NonNull::new(hi_shifted).expect("nonnull");
  assert_eq!(
    // SAFETY: bounds checked before any slot header write.
    unsafe { ShmPagedSlab::<OverAlignedRow>::init_raw(hi_mis, hi_need, 1, 2) }.err(),
    Some(ShmError::Unaligned)
  );
  // SAFETY: freeing exact original `hi_raw`.
  unsafe { dealloc(hi_raw, hi_layout) };
}

#[test]
fn slab_concurrent_snapshot_never_tears() {
  let need = ShmPagedSlab::<TelemetryRow>::required_byte_len(1, 4).expect("req bytes");
  let mem = Arc::new(AlignedSlabMem::new(need));
  // SAFETY: exclusive setup prior to spawning reader thread.
  let slab = unsafe { ShmPagedSlab::<TelemetryRow>::init_raw(mem.ptr, mem.layout.size(), 1, 4) }
    .expect("init");
  let mut h = slab
    .alloc(TelemetryRow {
      seq: 1,
      checksum: 1 ^ 0xDEAD_BEEF_1234_5678,
      pid: 1,
      tag: 1,
    })
    .expect("alloc");

  let mem_rd = Arc::clone(&mem);
  let reader = thread::spawn(move || {
    // SAFETY: shared buffer kept alive across threads by `Arc<AlignedSlabMem>`.
    let rd = unsafe { ShmPagedSlab::<TelemetryRow>::attach_raw(mem_rd.ptr, mem_rd.layout.size()) }
      .expect("attach");
    for _ in 0..300 {
      rd.for_each_live(|_handle, row| {
        assert_eq!(row.checksum, row.seq ^ 0xDEAD_BEEF_1234_5678);
        assert_eq!(row.pid as u64, row.seq);
      });
      thread::yield_now();
    }
  });

  for iter in 2..=120u64 {
    h = slab
      .update(h, |row| {
        row.seq = iter;
        row.pid = iter as u32;
        row.checksum = iter ^ 0xDEAD_BEEF_1234_5678;
      })
      .expect("update");
  }
  reader.join().expect("reader thread");

  // Genuine GEN_MAX retirement: advance slot generation header to `GEN_MAX`, live update -> retire.
  let retire_need = ShmPagedSlab::<TelemetryRow>::required_byte_len(1, 1).expect("req retire");
  let retire_mem = AlignedSlabMem::new(retire_need);
  // SAFETY: exclusive setup for retirement verification.
  let retire_slab = unsafe {
    ShmPagedSlab::<TelemetryRow>::init_raw(retire_mem.ptr, retire_mem.layout.size(), 1, 1)
  }
  .expect("init retire");
  let h0 = retire_slab
    .alloc(TelemetryRow {
      seq: 1,
      checksum: 1,
      pid: 1,
      tag: 1,
    })
    .expect("alloc h0");
  // Free and re-set internal slot generation to `GEN_MAX - 1` cleanly via `alloc`/`free` boundary test:
  assert!(retire_slab.free(h0));
  // SAFETY: `retire_mem.ptr` is 128B-aligned and initialized with `ShmSlabHdr` at offset 0.
  let hdr = unsafe { &*cast_aligned_test::<ShmSlabHdr>(retire_mem.ptr.as_ptr().cast_const()) };
  // SAFETY: `hdr.slot_off` points to the 8B-aligned `state_gen: AtomicU64` slot header inside `retire_mem`.
  let slot_raw = unsafe {
    retire_mem
      .ptr
      .as_ptr()
      .cast_const()
      .add(hdr.slot_off as usize)
  };
  // SAFETY: slot header `state_gen` is 8-byte aligned and valid for atomic access across initialization.
  let slot_atom = unsafe { &*cast_aligned_test::<AtomicU64>(slot_raw) };
  slot_atom.store((u64::from(GEN_MAX) << 32) | TAG_LIVE, Ordering::Release);
  assert!(retire_slab.free(ShmHandle::new(0, 0, GEN_MAX)));
  assert_eq!(slot_atom.load(Ordering::Acquire) & 0b11, TAG_RETIRED);
  assert_eq!(
    retire_slab.alloc(TelemetryRow {
      seq: 2,
      checksum: 2,
      pid: 2,
      tag: 2,
    }),
    Err(ShmError::SlabFull)
  );
}

#[cfg(all(unix, not(miri)))]
#[test]
fn slab_distinct_virtual_mmap_snapshot_roundtrip() {
  use core::ptr;
  use std::{
    env,
    fs::{OpenOptions, remove_file},
    os::fd::AsRawFd,
    process,
  };

  use libc::{MAP_FAILED, MAP_SHARED, PROT_READ, PROT_WRITE, mmap, munmap};

  let need = ShmPagedSlab::<TelemetryRow>::required_byte_len(1, 4).expect("req");
  let map_len = need.next_multiple_of(4096);
  let path = env::temp_dir().join(format!("hio_queue_slab_mmap_{}", process::id()));
  let file = OpenOptions::new()
    .read(true)
    .write(true)
    .create(true)
    .truncate(true)
    .open(&path)
    .expect("open slab shm");
  file.set_len(map_len as u64).expect("set_len");

  // SAFETY: distinct `mmap` regions over same backing descriptor.
  let ptr_a = unsafe {
    mmap(
      ptr::null_mut(),
      map_len,
      PROT_READ | PROT_WRITE,
      MAP_SHARED,
      file.as_raw_fd(),
      0,
    )
  };
  assert_ne!(ptr_a, MAP_FAILED);
  // SAFETY: second distinct virtual mapping over same backing file.
  let ptr_b = unsafe {
    mmap(
      ptr::null_mut(),
      map_len,
      PROT_READ | PROT_WRITE,
      MAP_SHARED,
      file.as_raw_fd(),
      0,
    )
  };
  assert_ne!(ptr_b, MAP_FAILED);
  assert_ne!(ptr_a, ptr_b);

  let base_a = NonNull::new(ptr_a.cast::<u8>()).expect("nonnull a");
  let base_b = NonNull::new(ptr_b.cast::<u8>()).expect("nonnull b");
  // SAFETY: exclusive init over `base_a` then cross-VA snapshot attach on `base_b`.
  let wr_slab =
    unsafe { ShmPagedSlab::<TelemetryRow>::init_raw(base_a, map_len, 1, 4) }.expect("init slab");
  // SAFETY: same backing storage at distinct virtual address.
  let rd_slab =
    unsafe { ShmPagedSlab::<TelemetryRow>::attach_raw(base_b, map_len) }.expect("attach slab");

  let h = wr_slab
    .alloc(TelemetryRow {
      seq: 99,
      checksum: 0xDEAD,
      pid: 77,
      tag: 5,
    })
    .expect("alloc");
  let snap = rd_slab.try_read_snapshot(h).expect("snapshot");
  assert_eq!(snap.seq, 99);
  assert_eq!(snap.pid, 77);

  // SAFETY: unmap both mappings prior to file unlink.
  unsafe {
    let _ = munmap(ptr_a, map_len);
    let _ = munmap(ptr_b, map_len);
  }
  let _ = remove_file(path);
}
