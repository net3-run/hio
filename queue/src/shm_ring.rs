//! Cross-process shared-memory lock-free SPSC and MPSC rings.
//!
//! Every pointer stored inside shared memory is expressed as a byte offset
//! relative to the mapped region base, so distinct virtual addresses produced by
//! independent `mmap` or `MapViewOfFile` calls in separate processes work cleanly.
//! Synchronization relies strictly on hardware `Acquire`/`Release` orderings;
//! process-private asymmetric barriers (`SYS_membarrier` or
//! `FlushProcessWriteBuffers`) are forbidden here.
//!
//! # Crash isolation boundary
//!
//! [`ShmSpscRing`] isolates producer and consumer state cleanly for untrusted
//! multi-process workers (one ring per worker PID). [`ShmMpscRing`] assumes
//! mutually trusting producers: if a producer process crashes after reserving
//! `tail` via CAS and before committing `slot.turn` with `Release`, the consumer
//! cannot advance past that incomplete slot and later messages stall at that
//! head-of-line position.

use core::{
  cell::{Cell, UnsafeCell},
  hint::spin_loop,
  marker::PhantomData,
  mem::{MaybeUninit, align_of, size_of},
  ptr::{self, NonNull},
  sync::atomic::{AtomicU64, Ordering},
};

use hio_trait::{ShmRegion, assert_align, assert_size};

use crate::{
  align_up, cast_aligned_const, cast_aligned_mut, elem_size_align, error::ShmError, layout_hash,
};

/// Shared magic tagging `ShmRingHdr` (`"HIOSHMRG"` little-endian).
const RING_MAGIC: u64 = 0x4752_4D48_534F_4951;
/// Header wire format version.
const RING_VERSION: u32 = 1;
/// Ring flavor tag for `ShmSpscRing`.
const KIND_SPSC: u32 = 1;
/// Ring flavor tag for `ShmMpscRing`.
const KIND_MPSC: u32 = 2;
/// Required shared region base alignment (one Apple Silicon cache line).
const CACHE_LINE_ALIGN: usize = 128;

/// Cache-line isolated shared ring header located at offset 0.
#[repr(C, align(128))]
struct ShmRingHdr {
  /// Fixed magic constant identifying an initialized shared ring.
  pub magic: u64,
  /// Format version (`RING_VERSION`).
  pub version: u32,
  /// Queue kind tag (`KIND_SPSC` or `KIND_MPSC`).
  pub kind: u32,
  /// 64-bit fingerprint covering element layout and queue geometry.
  pub layout_hash: u64,
  /// Logical capacity requested by caller (`>= 1`).
  pub cap: u32,
  /// Power-of-two internal slot count (`>= 2`).
  pub buf_cap: u32,
  /// Index bitmask `buf_cap - 1`.
  pub mask: u32,
  /// Byte size of `T`.
  pub elem_size: u32,
  /// Byte alignment of `T`.
  pub elem_align: u32,
  /// Relative byte offset from header base to slot zero.
  pub data_off: u64,
}

assert_align!(ShmRingHdr, 128);
assert_size!(ShmRingHdr, 128);

/// Producer cache line at offset 128.
#[repr(C, align(128))]
struct ShmProducerLine {
  /// Monotonic write sequence committed with `Ordering::Release`.
  pub tail: AtomicU64,
  /// Producer-private cached copy of `head` (unused by consumers).
  pub cached_head: u64,
}

assert_align!(ShmProducerLine, 128);
assert_size!(ShmProducerLine, 128);

/// Consumer cache line at offset 256.
#[repr(C, align(128))]
struct ShmConsumerLine {
  /// Monotonic read sequence committed with `Ordering::Release`.
  pub head: AtomicU64,
  /// Consumer-private cached copy of `tail` (unused by producers).
  pub cached_tail: u64,
}

assert_align!(ShmConsumerLine, 128);
assert_size!(ShmConsumerLine, 128);

/// Shared header view both ring flavors read their cursors and geometry from.
#[derive(Clone, Copy)]
struct ShmRingCtx {
  base: NonNull<u8>,
  data_off: usize,
  cap: u64,
  mask: u64,
}

impl ShmRingCtx {
  #[inline]
  fn prod_tail(&self) -> &AtomicU64 {
    // SAFETY: offset 128 holds the initialized `ShmProducerLine`.
    unsafe {
      &(*cast_aligned_const::<ShmProducerLine>(self.base.as_ptr().add(128).cast_const())).tail
    }
  }

  #[inline]
  fn cons_head(&self) -> &AtomicU64 {
    // SAFETY: offset 256 holds the initialized `ShmConsumerLine`.
    unsafe {
      &(*cast_aligned_const::<ShmConsumerLine>(self.base.as_ptr().add(256).cast_const())).head
    }
  }

  /// Configured queue capacity.
  #[inline]
  const fn cap(&self) -> u32 {
    self.cap as u32
  }

  /// Approximate number of elements currently queued.
  #[inline]
  fn len(&self) -> u32 {
    let head = self.cons_head().load(Ordering::Acquire);
    let tail = self.prod_tail().load(Ordering::Acquire);
    // `wrapping_sub` is the cursor's own arithmetic (it wraps at `u64::MAX`);
    // the `.min(cap)` then clamps a stale snapshot instead of hiding a wrap.
    tail.wrapping_sub(head).min(self.cap) as u32
  }

  /// Whether the queue appears empty.
  #[inline]
  fn is_empty(&self) -> bool {
    self.len() == 0
  }
}

/// Bounded lock-free single-producer single-consumer ring over shared memory.
pub struct ShmSpscRing<'a, T: Copy> {
  ctx: ShmRingCtx,
  cached_head: Cell<u64>,
  cached_tail: Cell<u64>,
  _marker: PhantomData<(&'a (), T)>,
}

/// Slot inside [`ShmMpscRing`].
#[repr(C)]
struct ShmMpscSlot<T: Copy> {
  turn: AtomicU64,
  val: UnsafeCell<MaybeUninit<T>>,
}

/// Bounded multi-producer single-consumer ring over shared memory.
///
/// Not tolerant of mid-commit producer crashes; see module documentation.
pub struct ShmMpscRing<'a, T: Copy> {
  ctx: ShmRingCtx,
  buf_cap: u64,
  shift: u32,
  _marker: PhantomData<(&'a (), T)>,
}

/// Computes the stable fingerprint of `(kind, elem_size, elem_align, cap, buf_cap)`.
fn compute_layout_hash(kind: u32, elem_size: u32, elem_align: u32, cap: u32, buf_cap: u32) -> u64 {
  layout_hash(&[kind, elem_size, elem_align, cap, buf_cap, RING_VERSION])
}

/// Resolved ring geometry: `(buf_cap, mask, data_off, req_align, total_byte_len)`.
type RingGeometry = (u32, u32, usize, usize, usize);

/// Validated ring header facts: `(cap, buf_cap, mask, data_off)`.
type RingHeader = (u32, u32, u32, usize);

/// Computes `(buf_cap, mask, data_off, req_align, total_byte_len)` for a slot type `S`.
fn ring_geometry<T, S>(cap: u32) -> Result<RingGeometry, ShmError> {
  if cap == 0 {
    return Err(ShmError::InvalidCap);
  }
  let _ = elem_size_align::<T>()?;
  let buf_cap = cap
    .max(2)
    .checked_next_power_of_two()
    .ok_or(ShmError::InvalidCap)?;
  let mask = buf_cap - 1;
  let hdr_end =
    size_of::<ShmRingHdr>() + size_of::<ShmProducerLine>() + size_of::<ShmConsumerLine>();
  let slot_align = align_of::<S>().max(CACHE_LINE_ALIGN);
  let req_align = CACHE_LINE_ALIGN.max(slot_align);
  let data_off = align_up(hdr_end, slot_align).ok_or(ShmError::InvalidCap)?;
  let slot_byte_len = usize::try_from(buf_cap)
    .ok()
    .and_then(|cnt| cnt.checked_mul(size_of::<S>()))
    .ok_or(ShmError::InvalidCap)?;
  let total = data_off
    .checked_add(slot_byte_len)
    .ok_or(ShmError::InvalidCap)?;
  Ok((buf_cap, mask, data_off, req_align, total))
}

/// Validates base pointer alignment (`req_align`) and region byte length against `required`.
#[inline]
fn check_region_bound(
  base: NonNull<u8>,
  byte_len: usize,
  req_align: usize,
  required: usize,
) -> Result<(), ShmError> {
  if !base.addr().get().is_multiple_of(req_align) {
    return Err(ShmError::Unaligned);
  }
  if byte_len < required {
    return Err(ShmError::BufferTooSmall);
  }
  Ok(())
}

/// Resolves the base pointer of a mapped [`ShmRegion`], rejecting an empty one.
#[inline]
fn region_base<R: ShmRegion>(region: &R) -> Result<NonNull<u8>, ShmError> {
  NonNull::new(region.as_mut_ptr()).ok_or(ShmError::BufferTooSmall)
}

struct RingInitMeta {
  kind: u32,
  elem_size: u32,
  elem_align: u32,
  cap: u32,
  buf_cap: u32,
  mask: u32,
  data_off: usize,
}

/// Writes and validates an initialized ring header + zeroed producer/consumer cursors.
///
/// # Safety
///
/// `base..base + total_byte_len` must be writable and uniquely controlled for setup.
unsafe fn write_ring_hdr(base: NonNull<u8>, meta: &RingInitMeta) {
  let hdr_ptr = cast_aligned_mut::<ShmRingHdr>(base.as_ptr());
  let hdr = ShmRingHdr {
    magic: RING_MAGIC,
    version: RING_VERSION,
    kind: meta.kind,
    layout_hash: compute_layout_hash(
      meta.kind,
      meta.elem_size,
      meta.elem_align,
      meta.cap,
      meta.buf_cap,
    ),
    cap: meta.cap,
    buf_cap: meta.buf_cap,
    mask: meta.mask,
    elem_size: meta.elem_size,
    elem_align: meta.elem_align,
    data_off: meta.data_off as u64,
  };
  // SAFETY: `base` is 128-byte aligned and fits `ShmRingHdr` within `total_byte_len`.
  unsafe { ptr::write(hdr_ptr, hdr) };

  // SAFETY: offset 128 holds `ShmProducerLine` within the caller-verified region.
  let prod_ptr = cast_aligned_mut::<ShmProducerLine>(unsafe { base.as_ptr().add(128) });
  // SAFETY: writing initial zero cursors to freshly initialized region.
  unsafe {
    ptr::write(
      prod_ptr,
      ShmProducerLine {
        tail: AtomicU64::new(0),
        cached_head: 0,
      },
    );
  }

  // SAFETY: offset 256 holds `ShmConsumerLine` within the caller-verified region.
  let cons_ptr = cast_aligned_mut::<ShmConsumerLine>(unsafe { base.as_ptr().add(256) });
  // SAFETY: writing initial zero cursors to freshly initialized region.
  unsafe {
    ptr::write(
      cons_ptr,
      ShmConsumerLine {
        head: AtomicU64::new(0),
        cached_tail: 0,
      },
    );
  }
}

/// Validates an already-initialized shared ring header and checks total capacity.
///
/// # Safety
///
/// `base..base + byte_len` must be a valid readable shared memory mapping.
unsafe fn validate_ring_hdr<T: Copy, S>(
  base: NonNull<u8>,
  byte_len: usize,
  expected_kind: u32,
) -> Result<RingHeader, ShmError> {
  check_region_bound(base, byte_len, CACHE_LINE_ALIGN, 384)?;
  // SAFETY: `byte_len >= 384` and `base` is 128-byte aligned.
  let hdr = unsafe { &*cast_aligned_const::<ShmRingHdr>(base.as_ptr().cast_const()) };
  if hdr.magic != RING_MAGIC {
    return Err(ShmError::BadMagic);
  }
  if hdr.version != RING_VERSION {
    return Err(ShmError::VersionMismatch);
  }
  if hdr.kind != expected_kind {
    return Err(ShmError::KindMismatch);
  }
  let (exp_buf_cap, exp_mask, exp_data_off, req_align, exp_total) = ring_geometry::<T, S>(hdr.cap)?;
  if !base.addr().get().is_multiple_of(req_align) {
    return Err(ShmError::Unaligned);
  }
  let (elem_size, elem_align) = elem_size_align::<T>()?;
  let exp_hash = compute_layout_hash(expected_kind, elem_size, elem_align, hdr.cap, exp_buf_cap);
  if hdr.layout_hash != exp_hash
    || hdr.buf_cap != exp_buf_cap
    || hdr.mask != exp_mask
    || hdr.elem_size != elem_size
    || hdr.elem_align != elem_align
    || hdr.data_off != exp_data_off as u64
  {
    return Err(ShmError::LayoutMismatch);
  }
  if byte_len < exp_total {
    return Err(ShmError::BufferTooSmall);
  }
  Ok((hdr.cap, exp_buf_cap, exp_mask, exp_data_off))
}

impl<'a, T: Copy> ShmSpscRing<'a, T> {
  /// Returns exact byte count required to host an SPSC ring of capacity `cap`.
  pub fn required_byte_len(cap: u32) -> Result<usize, ShmError> {
    let (_, _, _, _, total) = ring_geometry::<T, UnsafeCell<MaybeUninit<T>>>(cap)?;
    Ok(total)
  }

  /// Initializes a fresh SPSC ring inside an aligned shared memory slice.
  pub fn init_in_slice(buf: &'a mut [MaybeUninit<u8>], cap: u32) -> Result<Self, ShmError> {
    let Some(base) = NonNull::new(buf.as_mut_ptr().cast::<u8>()) else {
      return Err(ShmError::BufferTooSmall);
    };
    // SAFETY: `buf` is a unique mutable slice over its entire length.
    unsafe { Self::init_raw(base, buf.len(), cap) }
  }

  /// Initializes a fresh SPSC ring over a raw mapped shared-memory region.
  ///
  /// # Safety
  ///
  /// `base..base + byte_len` must be exclusively writable during initialization
  /// and remain mapped for lifetime `'a`.
  pub unsafe fn init_raw(base: NonNull<u8>, byte_len: usize, cap: u32) -> Result<Self, ShmError> {
    let (buf_cap, mask, data_off, req_align, total) =
      ring_geometry::<T, UnsafeCell<MaybeUninit<T>>>(cap)?;
    check_region_bound(base, byte_len, req_align, total)?;
    let (elem_size, elem_align) = elem_size_align::<T>()?;
    let meta = RingInitMeta {
      kind: KIND_SPSC,
      elem_size,
      elem_align,
      cap,
      buf_cap,
      mask,
      data_off,
    };
    // SAFETY: region bounds and alignment verified above.
    unsafe { write_ring_hdr(base, &meta) };
    Ok(Self {
      ctx: ShmRingCtx {
        base,
        data_off,
        cap: u64::from(cap),
        mask: u64::from(mask),
      },
      cached_head: Cell::new(0),
      cached_tail: Cell::new(0),
      _marker: PhantomData,
    })
  }

  /// Attaches to an already-initialized SPSC ring in shared memory.
  ///
  /// # Safety
  ///
  /// `base..base + byte_len` must remain a live shared mapping for lifetime `'a`.
  pub unsafe fn attach_raw(base: NonNull<u8>, byte_len: usize) -> Result<Self, ShmError> {
    // SAFETY: caller guarantees mapped memory stays valid for `'a`.
    let (cap, _buf_cap, mask, data_off) =
      unsafe { validate_ring_hdr::<T, UnsafeCell<MaybeUninit<T>>>(base, byte_len, KIND_SPSC) }?;
    let ring = Self {
      ctx: ShmRingCtx {
        base,
        data_off,
        cap: u64::from(cap),
        mask: u64::from(mask),
      },
      cached_head: Cell::new(0),
      cached_tail: Cell::new(0),
      _marker: PhantomData,
    };
    // Synchronize with prior consumer progress: initializing both caches to
    // the observed consumer cursor preserves `cached_head <= head <= tail` and
    // forces the first consumer probe to Acquire-load `prod_tail` rather than
    // reading uninitialized slots from an out-of-date zero cache.
    let head = ring.ctx.cons_head().load(Ordering::Acquire);
    ring.cached_head.set(head);
    ring.cached_tail.set(head);
    Ok(ring)
  }

  /// Attaches to an initialized [`ShmRegion`].
  ///
  /// # Safety
  ///
  /// Caller ensures the shared region contains a validly initialized SPSC ring
  /// or concurrent producer/consumer obeying single-producer/single-consumer rules.
  pub unsafe fn attach_shm<R: ShmRegion>(region: &'a R) -> Result<Self, ShmError> {
    let base = region_base(region)?;
    // SAFETY: `region` exposes a valid mapping of `region.len()` bytes for `'a`.
    unsafe { Self::attach_raw(base, region.len()) }
  }

  #[inline]
  fn slot_ptr(&self, seq: u64) -> *mut T {
    let idx = (seq & self.ctx.mask) as usize;
    // SAFETY: `data_off + idx * size_of::<T>()` lies inside the validated region.
    unsafe {
      cast_aligned_mut::<MaybeUninit<T>>(self.ctx.base.as_ptr().add(self.ctx.data_off))
        .add(idx)
        .cast::<T>()
    }
  }

  /// Configured queue capacity.
  #[inline]
  pub const fn cap(&self) -> u32 {
    self.ctx.cap()
  }

  /// Approximate number of elements currently queued.
  #[inline]
  pub fn len(&self) -> u32 {
    self.ctx.len()
  }

  /// Whether the queue appears empty.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.ctx.is_empty()
  }

  /// Whether the queue appears full.
  #[inline]
  pub fn is_full(&self) -> bool {
    self.len() as u64 >= self.ctx.cap
  }

  /// Attempts to enqueue one element without blocking. Returns `Err(val)` if full.
  #[inline]
  pub fn try_push(&self, val: T) -> Result<(), T> {
    let tail = self.ctx.prod_tail().load(Ordering::Relaxed);
    if tail.wrapping_sub(self.cached_head.get()) >= self.ctx.cap {
      let head = self.ctx.cons_head().load(Ordering::Acquire);
      self.cached_head.set(head);
      if tail.wrapping_sub(head) >= self.ctx.cap {
        return Err(val);
      }
    }
    // SAFETY: `tail - head < cap <= buf_cap`, so the producer holds exclusive write access to this slot.
    unsafe { ptr::write(self.slot_ptr(tail), val) };
    self
      .ctx
      .prod_tail()
      .store(tail.wrapping_add(1), Ordering::Release);
    Ok(())
  }

  /// Pushes as many items as fit from `item_li` and returns the count pushed.
  pub fn push_batch(&self, item_li: &[T]) -> usize {
    let tail = self.ctx.prod_tail().load(Ordering::Relaxed);
    let mut head = self.cached_head.get();
    if tail.wrapping_sub(head) >= self.ctx.cap {
      head = self.ctx.cons_head().load(Ordering::Acquire);
      self.cached_head.set(head);
    }
    let avail = (self.ctx.cap.saturating_sub(tail.wrapping_sub(head))) as usize;
    let take_cnt = avail.min(item_li.len());
    if take_cnt == 0 {
      return 0;
    }
    for (offset, item) in item_li.iter().take(take_cnt).enumerate() {
      // SAFETY: `offset < avail` ensures every slot up to `tail + take_cnt` is free for writing.
      unsafe { ptr::write(self.slot_ptr(tail.wrapping_add(offset as u64)), *item) };
    }
    self
      .ctx
      .prod_tail()
      .store(tail.wrapping_add(take_cnt as u64), Ordering::Release);
    take_cnt
  }

  /// Returns how many committed slots from `head` are readable, refreshing
  /// `cached_tail` on empty or out-of-range cached views.
  #[inline]
  fn pop_avail(&self, head: u64) -> usize {
    let mut avail = self.cached_tail.get().wrapping_sub(head);
    if avail == 0 || avail > self.ctx.cap {
      let tail = self.ctx.prod_tail().load(Ordering::Acquire);
      self.cached_tail.set(tail);
      avail = tail.wrapping_sub(head);
      if avail == 0 || avail > self.ctx.cap {
        return 0;
      }
    }
    avail as usize
  }

  /// Attempts to dequeue one element without blocking.
  #[inline]
  pub fn try_pop(&self) -> Option<T> {
    let head = self.ctx.cons_head().load(Ordering::Relaxed);
    if self.pop_avail(head) == 0 {
      return None;
    }
    // SAFETY: producer published `tail > head` with `Release`, and consumer owns slot `head` exclusively.
    let val = unsafe { ptr::read(self.slot_ptr(head)) };
    self
      .ctx
      .cons_head()
      .store(head.wrapping_add(1), Ordering::Release);
    Some(val)
  }

  /// Pops up to `out_li.len()` items and returns how many were written.
  pub fn pop_batch(&self, out_li: &mut [MaybeUninit<T>]) -> usize {
    let head = self.ctx.cons_head().load(Ordering::Relaxed);
    let take_cnt = self.pop_avail(head).min(out_li.len());
    if take_cnt == 0 {
      return 0;
    }
    for (offset, dst) in out_li.iter_mut().take(take_cnt).enumerate() {
      // SAFETY: producer published `take_cnt <= tail - head` committed slots with `Release`.
      let val = unsafe { ptr::read(self.slot_ptr(head.wrapping_add(offset as u64))) };
      dst.write(val);
    }
    self
      .ctx
      .cons_head()
      .store(head.wrapping_add(take_cnt as u64), Ordering::Release);
    take_cnt
  }
}

impl<'a, T: Copy> ShmMpscRing<'a, T> {
  /// Returns exact byte count required for an MPSC ring of capacity `cap`.
  pub fn required_byte_len(cap: u32) -> Result<usize, ShmError> {
    let (_, _, _, _, total) = ring_geometry::<T, ShmMpscSlot<T>>(cap)?;
    Ok(total)
  }

  /// Initializes a fresh MPSC ring inside an aligned shared memory slice.
  pub fn init_in_slice(buf: &'a mut [MaybeUninit<u8>], cap: u32) -> Result<Self, ShmError> {
    let Some(base) = NonNull::new(buf.as_mut_ptr().cast::<u8>()) else {
      return Err(ShmError::BufferTooSmall);
    };
    // SAFETY: `buf` is uniquely borrowed across initialization.
    unsafe { Self::init_raw(base, buf.len(), cap) }
  }

  /// Initializes a fresh MPSC ring over a raw mapped shared-memory region.
  ///
  /// # Safety
  ///
  /// `base..base + byte_len` must be exclusively writable during initialization
  /// and remain mapped for lifetime `'a`.
  pub unsafe fn init_raw(base: NonNull<u8>, byte_len: usize, cap: u32) -> Result<Self, ShmError> {
    let (buf_cap, mask, data_off, req_align, total) = ring_geometry::<T, ShmMpscSlot<T>>(cap)?;
    check_region_bound(base, byte_len, req_align, total)?;
    let (elem_size, elem_align) = elem_size_align::<T>()?;
    let meta = RingInitMeta {
      kind: KIND_MPSC,
      elem_size,
      elem_align,
      cap,
      buf_cap,
      mask,
      data_off,
    };
    // SAFETY: region bounds verified above.
    unsafe { write_ring_hdr(base, &meta) };
    let shift = buf_cap.trailing_zeros();
    let ring = Self {
      ctx: ShmRingCtx {
        base,
        data_off,
        cap: u64::from(cap),
        mask: u64::from(mask),
      },
      buf_cap: u64::from(buf_cap),
      shift,
      _marker: PhantomData,
    };
    for seq in 0..u64::from(buf_cap) {
      let slot = ring.slot(seq);
      // SAFETY: initializing turn counters across `0..buf_cap` during exclusive init.
      unsafe { ptr::write(ptr::addr_of_mut!((*slot).turn), AtomicU64::new(seq)) };
    }
    Ok(ring)
  }

  /// Attaches to an already-initialized MPSC ring in shared memory.
  ///
  /// # Safety
  ///
  /// `base..base + byte_len` must stay mapped for `'a` and producers must be
  /// mutually trusted against mid-push crashes.
  pub unsafe fn attach_raw(base: NonNull<u8>, byte_len: usize) -> Result<Self, ShmError> {
    // SAFETY: caller guarantees mapped memory stays valid for `'a`.
    let (cap, buf_cap, mask, data_off) =
      unsafe { validate_ring_hdr::<T, ShmMpscSlot<T>>(base, byte_len, KIND_MPSC) }?;
    Ok(Self {
      ctx: ShmRingCtx {
        base,
        data_off,
        cap: u64::from(cap),
        mask: u64::from(mask),
      },
      buf_cap: u64::from(buf_cap),
      shift: buf_cap.trailing_zeros(),
      _marker: PhantomData,
    })
  }

  /// Attaches to an initialized [`ShmRegion`].
  ///
  /// # Safety
  ///
  /// Caller ensures the shared region contains a validly initialized MPSC ring
  /// and producers are mutually trusted against mid-push crashes.
  pub unsafe fn attach_shm<R: ShmRegion>(region: &'a R) -> Result<Self, ShmError> {
    let base = region_base(region)?;
    // SAFETY: `region` exposes a valid mapping of `region.len()` bytes for `'a`.
    unsafe { Self::attach_raw(base, region.len()) }
  }

  #[inline]
  fn slot(&self, seq: u64) -> *mut ShmMpscSlot<T> {
    // Bit-stride permutation across `0..buf_cap` avoids cache-line ping-pong across writers.
    let masked = seq & self.ctx.mask;
    let idx = if self.shift >= 4 {
      (((masked & 7) << (self.shift - 3)) | (masked >> 3)) as usize
    } else {
      masked as usize
    };
    // SAFETY: `idx < buf_cap` lies inside the validated data region.
    unsafe {
      cast_aligned_mut::<ShmMpscSlot<T>>(self.ctx.base.as_ptr().add(self.ctx.data_off)).add(idx)
    }
  }

  /// Configured queue capacity.
  #[inline]
  pub const fn cap(&self) -> u32 {
    self.ctx.cap()
  }

  /// Approximate queued count.
  #[inline]
  pub fn len(&self) -> u32 {
    self.ctx.len()
  }

  /// Whether no committed element is waiting to be popped.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.ctx.is_empty()
  }

  /// Attempts to enqueue `val` across concurrent writers. Returns `Err(val)` when full.
  pub fn try_push(&self, val: T) -> Result<(), T> {
    let mut tail = self.ctx.prod_tail().load(Ordering::Relaxed);
    // Contended retries step with a `spin_loop` pause: no OS yield is
    // meaningful across processes, and a peer that already moved gets a
    // window to finish before the next probe.
    loop {
      let head = self.ctx.cons_head().load(Ordering::Acquire);
      // A stale `tail` can lag behind `head` after a concurrent producer
      // advanced it; `wrapping_sub` then reports a full distance instead of a
      // saturated `0` that would let this producer overwrite a live slot.
      if tail.wrapping_sub(head) >= self.ctx.cap {
        let latest = self.ctx.prod_tail().load(Ordering::Relaxed);
        if latest != tail {
          tail = latest;
          spin_loop();
          continue;
        }
        return Err(val);
      }
      let slot = self.slot(tail);
      // SAFETY: `slot` points to a live `ShmMpscSlot<T>` inside the validated ring.
      let turn = unsafe { &(*slot).turn }.load(Ordering::Acquire);
      if turn < tail {
        let latest = self.ctx.prod_tail().load(Ordering::Relaxed);
        if latest != tail {
          tail = latest;
          spin_loop();
          continue;
        }
        return Err(val);
      }
      if turn > tail {
        // A peer claimed `tail` between the two loads: pause before re-reading.
        spin_loop();
        tail = self.ctx.prod_tail().load(Ordering::Relaxed);
        continue;
      }
      match self.ctx.prod_tail().compare_exchange_weak(
        tail,
        tail.wrapping_add(1),
        Ordering::AcqRel,
        Ordering::Relaxed,
      ) {
        Ok(_) => {
          // SAFETY: this producer won `tail`, and `turn == tail` proved the prior consumer finished.
          unsafe { (*(*slot).val.get()).write(val) };
          // SAFETY: `slot` remains valid for `'a`.
          unsafe { &(*slot).turn }.store(tail.wrapping_add(1), Ordering::Release);
          return Ok(());
        }
        Err(observed) => {
          tail = observed;
          spin_loop();
        }
      }
    }
  }

  /// Attempts to dequeue the next element from the single consumer side.
  pub fn try_pop(&self) -> Option<T> {
    let head = self.ctx.cons_head().load(Ordering::Relaxed);
    let slot = self.slot(head);
    // SAFETY: `slot` points to a live `ShmMpscSlot<T>` inside the validated ring.
    let turn = unsafe { &(*slot).turn }.load(Ordering::Acquire);
    if turn != head.wrapping_add(1) {
      return None;
    }
    // SAFETY: winning producer committed the slot via `Release` store of `head + 1`.
    let val = unsafe { (*(*slot).val.get()).assume_init() };
    // Publish slot availability before advancing `cons_head` so producers never observe
    // updated `head` alongside a stale `turn < tail`.
    // SAFETY: release slot back to producers at sequence `head + buf_cap`.
    unsafe { &(*slot).turn }.store(head.wrapping_add(self.buf_cap), Ordering::Release);
    self
      .ctx
      .cons_head()
      .store(head.wrapping_add(1), Ordering::Release);
    Some(val)
  }
}
