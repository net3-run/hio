//! Compact bounded MPSC ring whose tickets skip unused positions inside a lap.
//!
//! Both ends cache the peer cursor in one packed word: the producer keeps
//! `(head_cached | tail)` and the consumer `(tail_cached | head)`. A pop reads the
//! producer's stamp and writes only the consumer word, so it never dirties a slot
//! the producer owns, and an empty cached view costs no remote read.
//!
//! Hot stamps and cursors use `Release`/`Acquire`; the wake Dekker edge is closed
//! asymmetrically by the caller: a producer runs `light_barrier()` before it
//! probes the wait state, and a waiter publishes its registration, runs
//! `heavy_barrier()` and only then rechecks the ring.

use alloc::{boxed::Box, vec::Vec};
use core::{
  cell::UnsafeCell,
  hint::spin_loop,
  mem::{ManuallyDrop, MaybeUninit},
  ptr,
  sync::atomic::{AtomicU32, AtomicU64, Ordering},
};

#[cfg(feature = "spin-stats")]
use crate::spin_stats::{
  record_push_grace_call, record_push_grace_step, record_read_final_probe, record_read_inflight,
  record_read_start, record_read_start_empty, record_read_start_empty_confirmed,
  record_read_start_refill,
};
use crate::{
  backoff::Backoff,
  lap::occupancy_of,
  pad::CachePad,
  raw::{RawQueue, RawSelectQueue},
};

/// Pauses a re-probe of a slot whose ticket a peer has claimed but not published.
///
/// A full ring also waits here before its caller escalates to the heavier
/// backoff ladder, so the value bounds how long a producer keeps re-reading the
/// consumer word. It stays in the pause-only range: a genuine full ring with a
/// parked consumer still escalates within a few hundred nanoseconds.
const INFLIGHT_SPIN_BUDGET: u32 = 64;

/// Full-ring grace budget for same-thread channels: one probe re-check, since
/// the peer only progresses while this task yields.
const SAME_CORE_FULL_SPIN: u32 = 1;

struct MpscSlot<T> {
  /// Ticket of the item in this slot plus one, or `u64::MAX` while the slot holds
  /// no published item; written by the producer only.
  ///
  /// A ticket is a `u32`, so its published stamp is at most `u32::MAX + 1` and can
  /// never equal [`u64::MAX`]. Seeding every slot with that sentinel keeps a
  /// claimed-but-uncommitted ticket from ever matching its expected stamp,
  /// whichever slot the ticket maps to.
  stamp: AtomicU64,
  val: UnsafeCell<MaybeUninit<T>>,
}

/// Ticket arithmetic of a ring with exact capacity `cap` and `one_lap`-wide laps.
#[derive(Debug, Clone, Copy)]
struct Lap {
  cap: u32,
  one_lap: u32,
}

impl Lap {
  #[inline]
  fn new(cap: usize) -> Self {
    assert!(cap > 0, "capacity must be non-zero");
    assert!(cap < (1 << 31), "capacity too large for packed u32 tickets");
    let cap = cap as u32;
    // One lap is the smallest power of two strictly greater than `cap`, so every
    // lap has `cap` live positions followed by unused ones.
    Self {
      cap,
      one_lap: (cap + 1).next_power_of_two(),
    }
  }

  /// Slot index of `ticket`, always below `cap`.
  #[inline]
  fn index(&self, ticket: u32) -> usize {
    (ticket & (self.one_lap - 1)) as usize
  }

  /// The ticket following `ticket`, skipping the unused tail of a lap.
  #[inline]
  fn next(&self, ticket: u32) -> u32 {
    let index = ticket & (self.one_lap - 1);
    if index + 1 < self.cap {
      ticket.wrapping_add(1)
    } else {
      let lap = ticket & !(self.one_lap - 1);
      lap.wrapping_add(self.one_lap)
    }
  }
}

/// Bounded lock-free MPSC ring in index order with exact capacity.
///
/// Tickets skip the unused tail of the slot array, so the producer never reads
/// the consumer's cursor on the fast path and the consumer never writes a slot;
/// only a full-ring refresh re-reads the consumer word. Consecutive tickets map
/// to adjacent slots, so for a small payload one cache-line transfer carries a
/// group of them.
pub struct MpscRing<T> {
  slot_li: Box<[MpscSlot<T>]>,
  /// Exact capacity and the ticket arithmetic of the slot array.
  lap: Lap,
  /// High bits: cached consumer head. Low bits: next push ticket.
  prod: CachePad<AtomicU64>,
  /// High bits: cached producer tail. Low bits: next pop ticket.
  cons: CachePad<AtomicU64>,
  /// Full-ring grace spin budget, collapsed when wakes stay on one thread.
  full_spin: AtomicU32,
}

// SAFETY: disjoint slots and the acquire/release stamp handoff move `T: Send` cleanly.
unsafe impl<T: Send> Send for MpscRing<T> {}
// SAFETY: producers coordinate on `prod`; the single consumer owns `cons`.
unsafe impl<T: Send> Sync for MpscRing<T> {}

impl<T> MpscRing<T> {
  /// Creates a bounded MPSC ring with exact logical capacity `cap.max(1)`.
  ///
  /// # Panics
  ///
  /// Panics if `cap >= 2^31`: the packed cursor words carry tickets in `u32`
  /// halves, so a larger capacity cannot be addressed.
  pub fn new(cap: usize) -> Self {
    let lap = Lap::new(cap.max(1));
    let mut slot_li = Vec::with_capacity(lap.cap as usize);
    for _ in 0..lap.cap {
      slot_li.push(MpscSlot {
        // Unpublished sentinel: no valid stamp can collide with it.
        stamp: AtomicU64::new(u64::MAX),
        val: UnsafeCell::new(MaybeUninit::uninit()),
      });
    }
    Self {
      slot_li: slot_li.into_boxed_slice(),
      lap,
      prod: CachePad::new(AtomicU64::new(0)),
      cons: CachePad::new(AtomicU64::new(0)),
      full_spin: AtomicU32::new(INFLIGHT_SPIN_BUDGET),
    }
  }

  /// Physical slot of `ticket`.
  ///
  /// Consecutive tickets land on adjacent slots and share a cache line: the
  /// neighboring producers contend on that line, but each transfer then carries
  /// several tickets instead of one, which measured faster than rotating
  /// adjacent tickets onto separate lines.
  #[inline]
  fn slot_pos(&self, ticket: u32) -> usize {
    self.lap.index(ticket)
  }

  /// Publishes the value of claimed ticket `tail` for the consumer's stamp probe.
  ///
  /// The stamp store is `Release`: it orders the payload write before the stamp.
  /// The producer's following `light_barrier()` plus the waiter's
  /// `heavy_barrier()` close the wake edge, so the hot store needs no locked
  /// `SeqCst` store or `mfence`.
  ///
  /// # Safety
  ///
  /// `tail` was claimed through `prod`, granting exclusive ownership of its slot.
  #[inline]
  unsafe fn commit(&self, tail: u32, src: *const T) {
    let slot = &self.slot_li[self.slot_pos(tail)];
    // SAFETY: exclusive ownership of the slot until the stamp is published.
    unsafe { ptr::copy_nonoverlapping(src, (*slot.val.get()).as_mut_ptr(), 1) };
    slot
      .stamp
      .store(tail.wrapping_add(1) as u64, Ordering::Release);
  }

  /// Contention and full-ring path, entered once the cached view missed.
  ///
  /// # Safety
  ///
  /// Same contract as [`Self::push`].
  #[cold]
  #[inline(never)]
  unsafe fn push_slow(&self, src: *const T) -> bool {
    let mut backoff = Backoff::new();
    // `Acquire`: the packed head may come from a peer producer's claim, which
    // in turn followed its own `SeqCst` head refresh. That chain is what
    // orders this claim after the consumer's payload read of the slot's
    // previous lap; without it the payload write could race that read.
    let mut prod = self.prod.load(Ordering::Acquire);
    let mut full_spin = 0u32;
    let spin_budget = self.full_spin.load(Ordering::Relaxed);
    loop {
      let tail = prod as u32;
      let mut head_cached = (prod >> 32) as u32;
      if head_cached.wrapping_add(self.lap.one_lap) == tail {
        // The cached head says full: refresh it from the consumer word.
        // `SeqCst`, for the same freshness reason as [`Self::push`]'s refresh.
        let head = self.cons.load(Ordering::SeqCst) as u32;
        if head == head_cached {
          // A consumer may have claimed its head and be about to publish it, so
          // pause once more instead of reporting a full ring prematurely; the
          // spin is bounded so a genuinely full ring still refuses.
          if full_spin < spin_budget {
            #[cfg(feature = "spin-stats")]
            if full_spin == 0 {
              record_push_grace_call();
            }
            full_spin += 1;
            #[cfg(feature = "spin-stats")]
            record_push_grace_step();
            backoff.spin();
            // A peer producer may have advanced the shared word meanwhile.
            prod = self.prod.load(Ordering::Acquire);
            continue;
          }
          return false;
        }
        head_cached = head;
      }
      // A fresh empty ticket claim restarts the full-ring grace period.
      full_spin = 0;
      let new_tail = self.lap.next(tail);
      let new_prod = ((head_cached as u64) << 32) | (new_tail as u64);
      // `Release` success: the claim only publishes the ticket handout for the
      // consumer's `Acquire` probe of `prod`; payload visibility rides the
      // `Release` stamp store, and slots are disjoint, so no Acquire half is
      // needed on the claim itself.
      match self
        .prod
        .compare_exchange(prod, new_prod, Ordering::Release, Ordering::Acquire)
      {
        Ok(_) => {
          // SAFETY: the CAS granted ticket `tail`.
          unsafe { self.commit(tail, src) };
          return true;
        }
        Err(cur) => {
          prod = cur;
          backoff.snooze();
        }
      }
    }
  }

  /// Enqueues `*src`, retrying under contention unless `single_probe` limits it to one try.
  ///
  /// `single_probe` also refuses a genuinely full ring at once instead of
  /// entering the blocking-side grace ladder of [`Self::push_slow`], so an
  /// async sender or a try-send keeps its own wait budget.
  ///
  /// The retry stays inline: a lost `compare_exchange` race costs one
  /// pause rather than a cold call, a cursor reload and an OS yield. Only a
  /// genuinely full ring (or a failed head refresh) reaches [`Self::push_slow`].
  ///
  /// # Safety
  ///
  /// `src` must point to an initialized `T` that moves into the ring on `true`.
  #[inline]
  unsafe fn push(&self, src: *const T, single_probe: bool) -> bool {
    let mut backoff: Option<Backoff> = None;
    // `Acquire`: see `push_slow`; the packed head may be a peer's cached
    // refresh, so only an acquire read propagates the consumer's payload read
    // (and its `SeqCst` head publish) before this claim's payload write.
    let mut prod = self.prod.load(Ordering::Acquire);
    loop {
      let tail = prod as u32;
      let mut head_cached = (prod >> 32) as u32;
      if head_cached.wrapping_add(self.lap.one_lap) == tail {
        // The cached head says full: refresh it from the consumer word.
        // `SeqCst` reads the latest free-space publish in the single total
        // order the consumer's `SeqCst` advance stores define; an `Acquire`
        // read alone may return any past value, and a refresh that lands on
        // any value other than the cached head validates the claim of `tail`
        // only when that value proves the slot is already free.
        let head = self.cons.load(Ordering::SeqCst) as u32;
        if head == head_cached {
          // Genuinely full. A single probe reports it at once: its caller
          // (a try-send or async send) owns a shorter budget of its own and
          // must not burn the core with the blocking-side grace ladder.
          if single_probe {
            return false;
          }
          // SAFETY: same contract as this function.
          return unsafe { self.push_slow(src) };
        }
        head_cached = head;
      }
      let new_tail = self.lap.next(tail);
      let new_prod = ((head_cached as u64) << 32) | (new_tail as u64);
      // `Release` success: the claim only publishes the ticket handout for the
      // consumer's `Acquire` probe of `prod`; payload visibility rides the
      // `Release` stamp store, and slots are disjoint, so no Acquire half is
      // needed on the claim itself.
      match self
        .prod
        .compare_exchange(prod, new_prod, Ordering::Release, Ordering::Acquire)
      {
        Ok(_) => {
          // SAFETY: the CAS granted ticket `tail`.
          unsafe { self.commit(tail, src) };
          return true;
        }
        Err(cur) => {
          if single_probe {
            return false;
          }
          prod = cur;
          backoff.get_or_insert_with(Backoff::new).spin();
        }
      }
    }
  }

  /// Reaches the consumer cursor, refreshing the cached producer tail when empty.
  ///
  /// The producer tail is read with `Acquire` when the cached copy may answer
  /// "empty": that load pairs with the producer's `Release` claim, and the
  /// caller's `heavy_barrier` covers a claim that raced its registration.
  #[inline]
  fn start_read(&self) -> Option<(u32, u32)> {
    #[cfg(feature = "spin-stats")]
    record_read_start();
    let cons = self.cons.load(Ordering::Relaxed);
    let head = cons as u32;
    let mut tail_cached = (cons >> 32) as u32;
    if tail_cached == head {
      #[cfg(feature = "spin-stats")]
      record_read_start_empty();
      // `Acquire` on the empty refresh: this is also the post-park recheck
      // path, which runs after the caller's `heavy_barrier`.
      let tail = self.prod.load(Ordering::Acquire) as u32;
      if tail == head {
        #[cfg(feature = "spin-stats")]
        record_read_start_empty_confirmed();
        return None;
      }
      #[cfg(feature = "spin-stats")]
      record_read_start_refill(tail.wrapping_sub(head));
      tail_cached = tail;
    }
    Some((head, tail_cached))
  }

  /// Reads ticket `head` once its producer already published it.
  ///
  /// A claimed ticket whose stamp is still in flight is re-probed a bounded
  /// number of times, so the consumer does not report an empty ring while a
  /// producer is mid-publish; the caller's wake edge covers a preempted producer.
  ///
  /// # Safety
  ///
  /// The single consumer owns ticket `head`.
  #[inline]
  unsafe fn read_slot(&self, head: u32, tail_cached: u32) -> Option<(T, u64)> {
    let slot = &self.slot_li[self.slot_pos(head)];
    let expected = head.wrapping_add(1) as u64;
    // Same grace budget as [`Self::push_slow`]: a same-thread channel collapses
    // it to one re-check, because the peer only progresses while this task
    // yields, so extra pauses on the only thread just delay it.
    let spin_budget = self.full_spin.load(Ordering::Relaxed);
    let mut spin_cnt = 0u32;
    // `Acquire`: pairs with the producer's `Release` stamp publish.
    while slot.stamp.load(Ordering::Acquire) != expected {
      if spin_cnt == spin_budget {
        // The producer claimed the ticket but has not published the value yet.
        #[cfg(feature = "spin-stats")]
        record_read_inflight(spin_cnt, true);
        return None;
      }
      spin_cnt += 1;
      spin_loop();
    }
    #[cfg(feature = "spin-stats")]
    if spin_cnt > 0 {
      record_read_inflight(spin_cnt, false);
    }
    // SAFETY: the stamp proves the payload is initialized, and this single
    // consumer reads it exactly once.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    let new_head = self.lap.next(head);
    Some((val, ((tail_cached as u64) << 32) | (new_head as u64)))
  }

  /// Publishes the consumer's new cursor.
  #[inline]
  fn advance(&self, packed: u64) {
    // `Release`: the payload read this publish makes room for reaches a
    // refreshing producer through the `Acquire` cursor load in `push`, which is
    // the only order that has to hold.
    //
    // A refresh that returns an older head is conservative, not unsafe: the
    // free space only grows in time, so a lagging value makes the producer see
    // the ring as fuller than it is, refuse the claim, and re-read. A `SeqCst`
    // publish bought fresher refreshes at the price of a locked store on every
    // pop on x86-64, which measured slower than the extra refreshes it avoids.
    self.cons.store(packed, Ordering::Release);
  }

  /// Pops up to `max_cnt` contiguous ready elements with one cursor store.
  pub fn pop_batch(&self, out_li: &mut Vec<T>, max_cnt: usize) -> usize {
    if max_cnt == 0 {
      return 0;
    }
    let cons = self.cons.load(Ordering::Relaxed);
    let head = cons as u32;
    let mut tail_cached = (cons >> 32) as u32;
    // Count the contiguous ready run first, so `out_li` can reserve every slot
    // before any payload moves out of the ring: a reallocation panic between
    // extraction and the cursor store would leave `cons` stale and double-drop.
    let mut probe = head;
    let mut ready_cnt = 0usize;
    while ready_cnt < max_cnt {
      if tail_cached == probe {
        let tail = self.prod.load(Ordering::Acquire) as u32;
        if tail == probe {
          break;
        }
        tail_cached = tail;
      }
      let slot = &self.slot_li[self.slot_pos(probe)];
      // `Acquire`: pairs with the producer's `Release` stamp publish.
      if slot.stamp.load(Ordering::Acquire) != probe.wrapping_add(1) as u64 {
        break;
      }
      probe = self.lap.next(probe);
      ready_cnt += 1;
    }
    if ready_cnt == 0 {
      return 0;
    }
    out_li.reserve(ready_cnt);
    let mut ticket = head;
    for _ in 0..ready_cnt {
      let slot = &self.slot_li[self.slot_pos(ticket)];
      // SAFETY: the probe above observed this ticket's stamp, the producer never
      // revokes a publish, and this single consumer reads each payload once.
      let val = unsafe { (*slot.val.get()).assume_init_read() };
      out_li.push(val);
      ticket = self.lap.next(ticket);
    }
    self.advance(((tail_cached as u64) << 32) | (ticket as u64));
    ready_cnt
  }

  /// Exact number of queued elements from both cursors.
  #[inline]
  fn occupancy(&self, head: u32, tail: u32) -> usize {
    occupancy_of(
      u64::from(head),
      u64::from(tail),
      u64::from(self.lap.cap),
      u64::from(self.lap.one_lap) - 1,
    )
  }
}

impl<T> RawQueue for MpscRing<T> {
  type Item = T;
  const IS_BOUNDED: bool = true;

  #[inline]
  fn set_same_core(&self, same: bool) {
    self.full_spin.store(
      if same {
        SAME_CORE_FULL_SPIN
      } else {
        INFLIGHT_SPIN_BUDGET
      },
      Ordering::Relaxed,
    );
  }

  #[inline]
  unsafe fn try_push_ptr(&self, src: *const T) -> bool {
    // SAFETY: caller owns a readable `*src`.
    unsafe { self.push(src, false) }
  }

  #[inline]
  fn try_push_one(&self, item: T) -> Result<(), T> {
    let slot = ManuallyDrop::new(item);
    // SAFETY: `*slot` moves into the ring only when `push` returns `true`.
    if unsafe { self.push(&raw const *slot, true) } {
      Ok(())
    } else {
      Err(ManuallyDrop::into_inner(slot))
    }
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    let (head, tail_cached) = self.start_read()?;
    // SAFETY: the single consumer owns ticket `head`.
    let (val, packed) = unsafe { self.read_slot(head, tail_cached) }?;
    self.advance(packed);
    Some(val)
  }

  #[inline]
  fn try_pop_cached(&self) -> Option<T> {
    // A cached-empty view returns without reading the producer-owned line.
    let cons = self.cons.load(Ordering::Relaxed);
    let head = cons as u32;
    let tail_cached = (cons >> 32) as u32;
    if tail_cached == head {
      return None;
    }
    // SAFETY: the single consumer owns ticket `head`.
    let (val, packed) = unsafe { self.read_slot(head, tail_cached) }?;
    self.advance(packed);
    Some(val)
  }

  /// Cold post-park probe: reloads the producer word with `Acquire` even when
  /// the cached view still looks empty; the caller already ran `heavy_barrier`
  /// after its registration, so a racing claim is observed.
  #[inline]
  fn try_pop_final(&self) -> Option<T> {
    #[cfg(feature = "spin-stats")]
    record_read_final_probe();
    let cons = self.cons.load(Ordering::Relaxed);
    let head = cons as u32;
    let tail = self.prod.load(Ordering::Acquire) as u32;
    if tail == head {
      return None;
    }
    // SAFETY: the single consumer owns ticket `head`.
    let (val, packed) = unsafe { self.read_slot(head, tail) }?;
    self.advance(packed);
    Some(val)
  }

  #[inline]
  fn len(&self) -> usize {
    // `Acquire`: a selector's post-park emptiness fallback reads these counters
    // after `heavy_barrier`, pairing with the producer's `Release` claim.
    let head = self.cons.load(Ordering::Acquire) as u32;
    let tail = self.prod.load(Ordering::Acquire) as u32;
    self.occupancy(head, tail)
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    Some(self.lap.cap as usize)
  }

  /// Cold emptiness probe a parked consumer runs after registering and
  /// `heavy_barrier`; the `Acquire` loads then observe any racing claim.
  #[inline]
  fn is_empty(&self) -> bool {
    let head = self.cons.load(Ordering::Acquire) as u32;
    let tail = self.prod.load(Ordering::Acquire) as u32;
    tail == head
  }

  /// Cold fullness probe a parked sender runs after registering and
  /// `heavy_barrier`; the `Acquire` loads then observe any racing free-space
  /// publish.
  #[inline]
  fn is_full(&self) -> bool {
    let head = self.cons.load(Ordering::Acquire) as u32;
    let tail = self.prod.load(Ordering::Acquire) as u32;
    self.occupancy(head, tail) >= self.lap.cap as usize
  }
}

impl<T> RawSelectQueue for MpscRing<T> {
  type Token = u64;

  /// Claims the head without consuming it, which a selector confirms before reading.
  ///
  /// The token carries the refreshed producer tail so `read_token` need not
  /// reload `cons` and lose the cache update.
  #[inline]
  fn try_select(&self) -> Option<Self::Token> {
    let (head, tail_cached) = self.start_read()?;
    let slot = &self.slot_li[self.slot_pos(head)];
    // `Acquire`: the readiness probe paired with the producer's release publish.
    if slot.stamp.load(Ordering::Acquire) != head.wrapping_add(1) as u64 {
      // The producer claimed the ticket but has not published it yet.
      return None;
    }
    Some(((tail_cached as u64) << 32) | (head as u64))
  }

  #[inline]
  unsafe fn read_token(&self, token: Self::Token) -> T {
    let head = token as u32;
    let tail_cached = (token >> 32) as u32;
    let slot = &self.slot_li[self.slot_pos(head)];
    // SAFETY: `try_select` validated this ticket's stamp and the caller
    // consumes the token exactly once, so the payload is initialized.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    let new_head = self.lap.next(head);
    self.advance(((tail_cached as u64) << 32) | (new_head as u64));
    val
  }
}

impl<T> Drop for MpscRing<T> {
  fn drop(&mut self) {
    let tail = *self.prod.get_mut() as u32;
    let mut head = *self.cons.get_mut() as u32;
    while head != tail {
      let slot = &mut self.slot_li[self.slot_pos(head)];
      if *slot.stamp.get_mut() == head.wrapping_add(1) as u64 {
        // SAFETY: exclusive `&mut self` drop of unconsumed committed items.
        unsafe { (*slot.val.get_mut()).assume_init_drop() };
      }
      head = self.lap.next(head);
    }
  }
}
