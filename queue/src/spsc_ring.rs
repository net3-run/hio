//! Compact bounded SPSC ring whose tickets skip unused tail positions, and a lazy-allocated variant.
//!
//! Each end publishes one packed 64-bit word: the producer keeps
//! `(head_cached << 32) | tail` and the consumer `(tail_cached << 32) | head`.
//! A hot publish is a single `Release` store (the release edge for the payload
//! writes) and a hot probe is an `Acquire` load. The wake Dekker edge is closed
//! asymmetrically instead of per message: a producer runs `light_barrier()`
//! before it probes the wait state, while a waiter publishes its registration,
//! runs `heavy_barrier()` and only then rechecks this queue. On Linux/Windows
//! with the expedited membarrier registered, a steady-state message therefore
//! carries no hardware StoreLoad fence; elsewhere `light_barrier` degrades to
//! `fence(SeqCst)` and the hot probe keeps that hardware fence.

use alloc::{boxed::Box, vec::Vec};
use core::{
  cell::UnsafeCell,
  mem::MaybeUninit,
  ptr::{self, NonNull},
  sync::atomic::{AtomicPtr, AtomicU64, Ordering},
};

use crate::{
  lap::{LapSkip, occupancy_of},
  pad::CachePad,
  raw::{RawQueue, RawSelectQueue},
};

struct SpscSlot<T> {
  val: UnsafeCell<MaybeUninit<T>>,
}

/// High half of a packed cursor word.
#[inline]
const fn hi(word: u64) -> u32 {
  (word >> 32) as u32
}

/// Low half of a packed cursor word.
#[inline]
const fn lo(word: u64) -> u32 {
  word as u32
}

/// Packs a cached peer ticket above this end's own ticket.
#[inline]
const fn pack(peer: u32, own: u32) -> u64 {
  ((peer as u64) << 32) | own as u64
}

/// Bounded wait-free SPSC ring in index order with exact capacity.
///
/// Slots hold no atomics at all: the single producer owns the producer word and
/// caches the consumer head in its high half, the single consumer owns the
/// consumer word and caches the producer tail in its high half. A cached cursor
/// that trails its peer can only delay a full or empty answer, never lose an
/// item, so the hot path touches one counter line per side and the payload
/// lines alone. A full-ring push refreshes its cached consumer head from the
/// consumer word; on the push path only that slow branch reads the consumer
/// counter. Tickets skip the unused tail of the slot array (`LapSkip`).
///
/// # Concurrency contract
///
/// `SpscRing` is [`Sync`] only under strictly single-producer/single-consumer
/// use: at most one thread may run producer methods (`push_batch`,
/// `try_push_ptr`, `try_push_one`) and at most one thread may run consumer
/// methods (`pop_batch`, `try_pop`, `try_pop_cached`, `try_pop_final`,
/// `try_select`, `read_token`, `drop_token`).
pub struct SpscRing<T> {
  slot_li: Box<[SpscSlot<T>]>,
  /// Exact capacity and the ticket arithmetic of the slot array.
  lap: LapSkip,
  /// High: cached consumer head. Low: next producer tail.
  prod: CachePad<AtomicU64>,
  /// High: cached producer tail. Low: next consumer head.
  cons: CachePad<AtomicU64>,
}

// SAFETY: only one producer touches `prod` and unconsumed slots while only one
// consumer touches `cons` and ready slots; `T: Send` transfers cleanly.
unsafe impl<T: Send> Send for SpscRing<T> {}
// SAFETY: `Sync` holds only under the single-producer/single-consumer contract
// documented on the type; `T: Send` then transfers ownership cleanly.
unsafe impl<T: Send> Sync for SpscRing<T> {}

impl<T> SpscRing<T> {
  /// Allocates a bounded SPSC ring with exact logical capacity `cap.max(1)`.
  ///
  /// # Panics
  ///
  /// Panics if `cap >= 2^31`: the packed cursor words carry tickets in `u32`
  /// halves, so a larger capacity cannot be addressed.
  pub fn new(cap: usize) -> Self {
    assert!(cap < (1 << 31), "capacity too large for packed u32 tickets");
    let lap = LapSkip::new(cap);
    let mut slot_li = Vec::with_capacity(lap.lap_span() as usize);
    for _ in 0..lap.lap_span() {
      slot_li.push(SpscSlot {
        val: UnsafeCell::new(MaybeUninit::uninit()),
      });
    }
    Self {
      slot_li: slot_li.into_boxed_slice(),
      lap,
      prod: CachePad::new(AtomicU64::new(0)),
      cons: CachePad::new(AtomicU64::new(0)),
    }
  }

  #[inline]
  fn slot(&self, ticket: u32) -> &SpscSlot<T> {
    // SAFETY: `LapSkip::idx` stays inside `slot_li.len()`.
    unsafe { self.slot_li.get_unchecked(self.lap.idx(ticket as u64)) }
  }

  /// The ticket following `ticket` in the low 32 bits.
  #[inline]
  fn next(&self, ticket: u32) -> u32 {
    self.lap.next(ticket as u64) as u32
  }

  /// Items queued between two cursors of the same lap numbering.
  ///
  /// Live positions are `0..cap` inside each lap, so a wrapped difference
  /// counts a whole lap's worth of items from `cap`, not from the slot span.
  #[inline]
  fn occupancy(&self, head: u32, tail: u32) -> usize {
    occupancy_of(
      u64::from(head),
      u64::from(tail),
      self.lap.cap(),
      self.lap.lap_span() - 1,
    )
  }

  /// Pushes as many items from `src_li` as free slots allow, publishing once.
  pub fn push_batch(&self, src_li: &mut Vec<T>) -> usize {
    let want = src_li.len();
    if want == 0 {
      return 0;
    }
    let prod = self.prod.load(Ordering::Relaxed);
    let tail = lo(prod);
    let cap = self.lap.cap() as usize;
    // Only the consumer frees slots, so a free run counted here can only grow
    // before the writes below land; refresh the cached head only on a shortfall.
    let mut head = hi(prod);
    let mut free = cap.saturating_sub(self.occupancy(head, tail));
    if free < want {
      // `Acquire`: pairs with the consumer's `Release` free-space publish.
      head = lo(self.cons.load(Ordering::Acquire));
      free = cap.saturating_sub(self.occupancy(head, tail));
    }
    let to_push = free.min(want);
    if to_push == 0 {
      return 0;
    }
    let mut ticket = tail;
    for item in src_li.drain(..to_push) {
      // SAFETY: the free-run check above reserved `ticket` for this single producer.
      unsafe { (*self.slot(ticket).val.get()).as_mut_ptr().write(item) };
      ticket = self.next(ticket);
    }
    // `Release`: publishes both the payload writes and the new tail ticket; the
    // caller's `light_barrier` closes the wake edge before its wait-state probe.
    self.prod.store(pack(head, ticket), Ordering::Release);
    to_push
  }

  /// Pops up to `max_cnt` items into `out_li` with one head store.
  #[inline]
  pub fn pop_batch(&self, out_li: &mut Vec<T>, max_cnt: usize) -> usize {
    self.pop_batch_mapped(out_li, max_cnt, |val| val)
  }

  /// Pops up to `max_cnt` items into `out_li` with one head store, mapping each
  /// item inline as it leaves the ring.
  ///
  /// `map` runs after a value has left its slot and before the head store; it
  /// must not panic (the crate-wide no-panic contract), otherwise the head
  /// cursor stays stale and the ring would re-read the mapped slot.
  pub fn pop_batch_mapped<U>(
    &self,
    out_li: &mut Vec<U>,
    max_cnt: usize,
    mut map: impl FnMut(T) -> U,
  ) -> usize {
    if max_cnt == 0 {
      return 0;
    }
    let cons = self.cons.load(Ordering::Relaxed);
    let head = lo(cons);
    let mut tail_cached = hi(cons);
    if tail_cached == head {
      // The cached view says empty: refresh it once from the producer.
      let tail = lo(self.prod.load(Ordering::Acquire));
      if tail == head {
        return 0;
      }
      tail_cached = tail;
    }
    let avail = self.occupancy(head, tail_cached);
    let pop_cnt = avail.min(max_cnt);
    // Reserve every popped slot before the first payload leaves the ring: a
    // reallocation panic mid-batch would otherwise leave `head` stale and
    // double-drop the items already moved into `out_li`.
    out_li.reserve(pop_cnt);
    let mut ticket = head;
    for _ in 0..pop_cnt {
      // SAFETY: the producer published this ticket before its cursor store,
      // and this single consumer reads it exactly once.
      let val = unsafe { (*self.slot(ticket).val.get()).assume_init_read() };
      out_li.push(map(val));
      ticket = self.next(ticket);
    }
    // `Release`: publishes the reads above as free space to the producer.
    self
      .cons
      .store(pack(tail_cached, ticket), Ordering::Release);
    pop_cnt
  }
}

impl<T> RawQueue for SpscRing<T> {
  type Item = T;
  const IS_BOUNDED: bool = true;

  #[inline]
  unsafe fn try_push_ptr(&self, src: *const T) -> bool {
    let prod = self.prod.load(Ordering::Relaxed);
    let tail = lo(prod);
    let mut head = hi(prod);
    if self.occupancy(head, tail) >= self.lap.cap() as usize {
      // The cached head may trail the consumer: refresh it once before refusing.
      // `Acquire` pairs with the consumer's `Release` free-space publish; the
      // sender-side wake edge is closed by the caller's `light_barrier`.
      head = lo(self.cons.load(Ordering::Acquire));
      if self.occupancy(head, tail) >= self.lap.cap() as usize {
        return false;
      }
    }
    // SAFETY: the capacity check above reserved `tail` for this single producer;
    // `src` is readable per caller contract.
    unsafe {
      ptr::copy_nonoverlapping(src, (*self.slot(tail).val.get()).as_mut_ptr(), 1);
    }
    let next = self.next(tail);
    // `Release`: publishes the payload write above; the caller's
    // `light_barrier` closes the wake edge before its wait-state probe.
    self.prod.store(pack(head, next), Ordering::Release);
    true
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    let cons = self.cons.load(Ordering::Relaxed);
    let head = lo(cons);
    let mut tail_cached = hi(cons);
    if tail_cached == head {
      // The cached view says empty: refresh it once from the producer.
      let tail = lo(self.prod.load(Ordering::Acquire));
      if tail == head {
        return None;
      }
      tail_cached = tail;
    }
    // SAFETY: the producer published this ticket before its cursor store, and
    // this single consumer reads it exactly once.
    let val = unsafe { (*self.slot(head).val.get()).assume_init_read() };
    let next = self.next(head);
    // `Release`: publishes the read above as free space to the producer.
    self.cons.store(pack(tail_cached, next), Ordering::Release);
    Some(val)
  }

  #[inline]
  fn try_pop_cached(&self) -> Option<T> {
    // A cached-empty view returns without reading the producer-owned line.
    let cons = self.cons.load(Ordering::Relaxed);
    let head = lo(cons);
    let tail_cached = hi(cons);
    if tail_cached == head {
      return None;
    }
    // SAFETY: the producer published this ticket before its cursor store, and
    // this single consumer reads it exactly once.
    let val = unsafe { (*self.slot(head).val.get()).assume_init_read() };
    let next = self.next(head);
    self.cons.store(pack(tail_cached, next), Ordering::Release);
    Some(val)
  }

  /// Cold post-park probe: always reloads the producer word with `Acquire`.
  ///
  /// The caller has already published its registration and run
  /// `heavy_barrier()`, so a publish that raced the registration is visible.
  #[inline]
  fn try_pop_final(&self) -> Option<T> {
    let cons = self.cons.load(Ordering::Relaxed);
    let head = lo(cons);
    let tail = lo(self.prod.load(Ordering::Acquire));
    if tail == head {
      return None;
    }
    // SAFETY: the producer published this ticket before its cursor store, and
    // this single consumer reads it exactly once.
    let val = unsafe { (*self.slot(head).val.get()).assume_init_read() };
    let next = self.next(head);
    self.cons.store(pack(tail, next), Ordering::Release);
    Some(val)
  }

  #[inline]
  fn len(&self) -> usize {
    let head = lo(self.cons.load(Ordering::Acquire));
    let tail = lo(self.prod.load(Ordering::Acquire));
    self.occupancy(head, tail)
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    Some(self.lap.cap() as usize)
  }

  /// Cold emptiness probe a parked receiver runs after its wait registration
  /// and `heavy_barrier`; the `Acquire` loads then observe any racing publish.
  #[inline]
  fn is_empty(&self) -> bool {
    lo(self.cons.load(Ordering::Acquire)) == lo(self.prod.load(Ordering::Acquire))
  }

  /// Cold fullness probe a parked sender runs after its wait registration and
  /// `heavy_barrier`; the `Acquire` loads then observe any racing free-space
  /// publish.
  #[inline]
  fn is_full(&self) -> bool {
    let head = lo(self.cons.load(Ordering::Acquire));
    let tail = lo(self.prod.load(Ordering::Acquire));
    self.occupancy(head, tail) >= self.lap.cap() as usize
  }
}

impl<T> RawSelectQueue for SpscRing<T> {
  /// Packed `(tail_cached << 32) | head` claim.
  type Token = u64;

  /// Claims the head without consuming it, which a selector confirms before reading.
  #[inline]
  fn try_select(&self) -> Option<Self::Token> {
    let cons = self.cons.load(Ordering::Relaxed);
    let head = lo(cons);
    let mut tail_cached = hi(cons);
    if tail_cached == head {
      // The cached view says empty: refresh it once from the producer.
      let tail = lo(self.prod.load(Ordering::Acquire));
      if tail == head {
        return None;
      }
      tail_cached = tail;
    }
    Some(pack(tail_cached, head))
  }

  #[inline]
  unsafe fn read_token(&self, token: Self::Token) -> T {
    let head = lo(token);
    let tail_cached = hi(token);
    // SAFETY: caller guarantees `token` was won via `try_select` and consumed once.
    let val = unsafe { (*self.slot(head).val.get()).assume_init_read() };
    let next = self.next(head);
    // `Release`: publishes the read above as free space to the producer.
    self.cons.store(pack(tail_cached, next), Ordering::Release);
    val
  }
}

impl<T> Drop for SpscRing<T> {
  fn drop(&mut self) {
    let tail = lo(*self.prod.get_mut());
    let mut ticket = lo(*self.cons.get_mut());
    // Every ticket in `[head, tail)` was published, so all of them hold live items.
    while ticket != tail {
      // SAFETY: `ticket` walks live tickets below `tail`, so its index stays in bounds.
      let slot = unsafe { self.slot_li.get_unchecked_mut(self.lap.idx(ticket as u64)) };
      // SAFETY: exclusive `&mut self` drop of unconsumed committed items.
      unsafe { (*slot.val.get_mut()).assume_init_drop() };
      ticket = self.next(ticket);
    }
  }
}

/// Lazy-allocated SPSC ring occupying zero slot heap memory until first write.
pub struct LazySpscRing<T> {
  cap: usize,
  ring: AtomicPtr<SpscRing<T>>,
}

// SAFETY: underlying `SpscRing<T>` is `Send` and owns its buffer exclusively when `T: Send`.
unsafe impl<T: Send> Send for LazySpscRing<T> {}
// SAFETY: atomic pointer initializes once before sharing across producer and consumer.
unsafe impl<T: Send> Sync for LazySpscRing<T> {}

impl<T> LazySpscRing<T> {
  /// Constructs an unallocated lazy ring with logical capacity `cap.max(1)`.
  #[inline]
  pub const fn new(cap: usize) -> Self {
    Self {
      cap: if cap == 0 { 1 } else { cap },
      ring: AtomicPtr::new(ptr::null_mut()),
    }
  }

  /// True once the backing [`SpscRing`] has been lazily allocated.
  #[inline]
  pub fn is_allocated(&self) -> bool {
    !self.ring.load(Ordering::Acquire).is_null()
  }

  #[inline]
  fn get_or_init(&self) -> &SpscRing<T> {
    let raw = self.ring.load(Ordering::Acquire);
    if let Some(nn) = NonNull::new(raw) {
      // SAFETY: `ring` stays valid until `LazySpscRing::drop`.
      return unsafe { nn.as_ref() };
    }
    let fresh = Box::into_raw(Box::new(SpscRing::new(self.cap)));
    // `SeqCst` on success is the one edge kept in this file: allocation runs at
    // most once per ring, so the stronger order is free, and the first push
    // must publish this pointer before any slot stamp an `is_empty` probe can
    // read. Everything after it uses `Release`/`Acquire`.
    match self
      .ring
      .compare_exchange(ptr::null_mut(), fresh, Ordering::SeqCst, Ordering::Acquire)
    {
      Ok(_) => {
        // SAFETY: `fresh` was just published and lives until `LazySpscRing::drop`.
        unsafe { &*fresh }
      }
      Err(winner) => {
        // SAFETY: `fresh` lost initialization race and has zero external readers.
        drop(unsafe { Box::from_raw(fresh) });
        // SAFETY: `winner` lives until `LazySpscRing::drop`.
        unsafe { &*winner }
      }
    }
  }

  /// Pushes a batch from `src_li`, initializing the ring on first non-empty write.
  #[inline]
  pub fn push_batch(&self, src_li: &mut Vec<T>) -> usize {
    if src_li.is_empty() {
      return 0;
    }
    self.get_or_init().push_batch(src_li)
  }

  /// Pops up to `max_cnt` elements without allocating when untouched.
  #[inline]
  pub fn pop_batch(&self, out_li: &mut Vec<T>, max_cnt: usize) -> usize {
    let Some(nn) = NonNull::new(self.ring.load(Ordering::Acquire)) else {
      return 0;
    };
    // SAFETY: `nn` stays live until `LazySpscRing::drop`.
    unsafe { nn.as_ref() }.pop_batch(out_li, max_cnt)
  }

  /// Pops up to `max_cnt` elements into `out_li`, mapping each inline; the ring
  /// stays unallocated when untouched.
  #[inline]
  pub fn pop_batch_mapped<U>(
    &self,
    out_li: &mut Vec<U>,
    max_cnt: usize,
    map: impl FnMut(T) -> U,
  ) -> usize {
    let Some(nn) = NonNull::new(self.ring.load(Ordering::Acquire)) else {
      return 0;
    };
    // SAFETY: `nn` stays live until `LazySpscRing::drop`.
    unsafe { nn.as_ref() }.pop_batch_mapped(out_li, max_cnt, map)
  }
}

impl<T> RawQueue for LazySpscRing<T> {
  type Item = T;
  const IS_BOUNDED: bool = true;

  #[inline]
  unsafe fn try_push_ptr(&self, src: *const T) -> bool {
    let ring = self.get_or_init();
    // SAFETY: caller invariant forwards to initialized ring.
    unsafe { ring.try_push_ptr(src) }
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    let nn = NonNull::new(self.ring.load(Ordering::Acquire))?;
    // SAFETY: `nn` stays live until `LazySpscRing::drop`.
    unsafe { nn.as_ref() }.try_pop()
  }

  #[inline]
  fn try_pop_cached(&self) -> Option<T> {
    let nn = NonNull::new(self.ring.load(Ordering::Acquire))?;
    // SAFETY: `nn` stays live until `LazySpscRing::drop`.
    unsafe { nn.as_ref() }.try_pop_cached()
  }

  #[inline]
  fn try_pop_final(&self) -> Option<T> {
    let nn = NonNull::new(self.ring.load(Ordering::Acquire))?;
    // SAFETY: `nn` stays live until `LazySpscRing::drop`.
    unsafe { nn.as_ref() }.try_pop_final()
  }

  #[inline]
  fn len(&self) -> usize {
    let Some(nn) = NonNull::new(self.ring.load(Ordering::Acquire)) else {
      return 0;
    };
    // SAFETY: `nn` stays live until `LazySpscRing::drop`.
    unsafe { nn.as_ref() }.len()
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    Some(self.cap)
  }

  #[inline]
  fn is_empty(&self) -> bool {
    let Some(nn) = NonNull::new(self.ring.load(Ordering::Acquire)) else {
      return true;
    };
    // SAFETY: `nn` stays live until `LazySpscRing::drop`.
    unsafe { nn.as_ref() }.is_empty()
  }

  #[inline]
  fn is_full(&self) -> bool {
    let Some(nn) = NonNull::new(self.ring.load(Ordering::Acquire)) else {
      return false;
    };
    // SAFETY: `nn` stays live until `LazySpscRing::drop`.
    unsafe { nn.as_ref() }.is_full()
  }
}

impl<T> Drop for LazySpscRing<T> {
  fn drop(&mut self) {
    let raw = *self.ring.get_mut();
    if !raw.is_null() {
      // SAFETY: `raw` came from `Box::into_raw` and is dropped exclusively once.
      drop(unsafe { Box::from_raw(raw) });
    }
  }
}
