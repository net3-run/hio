//! Compact bounded MPMC ring whose tickets skip unused tail positions.

use alloc::{boxed::Box, vec::Vec};
use core::{
  cell::UnsafeCell,
  hint::spin_loop,
  mem::{ManuallyDrop, MaybeUninit},
  ptr,
  sync::atomic::{AtomicU32, AtomicU64, Ordering},
};

use crate::{
  backoff::Backoff,
  lap::LapSkip,
  pad::CachePad,
  raw::{RawQueue, RawSelectQueue},
};

/// Pauses a re-probe of a slot whose ticket a peer has claimed but not published.
const INFLIGHT_SPIN_BUDGET: u32 = 8;

/// Grace budget for same-thread channels: one probe re-check, since the peer
/// only progresses while this task yields.
const SAME_CORE_FULL_SPIN: u32 = 1;

struct MpmcSlot<T> {
  turn: AtomicU64,
  val: UnsafeCell<MaybeUninit<T>>,
}

/// Bounded lock-free MPMC ring in index order with exact capacity.
///
/// Tickets skip the unused tail of the slot array (`LapSkip`), so a producer's
/// fast path never reads the consumer's counter; only the full-ring slow path
/// refreshes it. Consecutive tickets map to adjacent slots, so a group of small
/// slots shares one cache line. Producers and consumers of neighboring tickets
/// then contend on that line, but each transfer carries several tickets instead
/// of one: the fan-out channel scenes measured faster with this layout, while the
/// single-thread round trip stayed unchanged.
pub struct MpmcRing<T> {
  slot_li: Box<[MpmcSlot<T>]>,
  /// Exact capacity and the ticket arithmetic of the slot array.
  lap: LapSkip,
  tail: CachePad<AtomicU64>,
  head: CachePad<AtomicU64>,
  /// Grace spin budget, collapsed when wakes stay on one thread.
  full_spin: AtomicU32,
}

// SAFETY: synchronized via per-slot turn stamps; `T: Send` transfers safely.
unsafe impl<T: Send> Send for MpmcRing<T> {}
// SAFETY: multiple producers and multiple consumers synchronize atomically on `head`, `tail`, and `slot.turn`.
unsafe impl<T: Send> Sync for MpmcRing<T> {}

impl<T> MpmcRing<T> {
  /// Creates a bounded MPMC ring with exact logical capacity `cap.max(1)`.
  pub fn new(cap: usize) -> Self {
    let lap = LapSkip::new(cap);
    let span = lap.lap_span() as usize;
    let mut slot_li = Vec::with_capacity(span);
    // The free-slot stamp of a ticket is that ticket, and ticket `i` maps onto
    // slot `i`, so the array is seeded in the same pass.
    for ticket in 0..span as u64 {
      slot_li.push(MpmcSlot {
        turn: AtomicU64::new(ticket),
        val: UnsafeCell::new(MaybeUninit::uninit()),
      });
    }
    Self {
      slot_li: slot_li.into_boxed_slice(),
      lap,
      tail: CachePad::new(AtomicU64::new(0)),
      head: CachePad::new(AtomicU64::new(0)),
      full_spin: AtomicU32::new(INFLIGHT_SPIN_BUDGET),
    }
  }

  /// Physical slot index of `ticket`.
  #[inline]
  fn slot_pos(&self, ticket: u64) -> usize {
    self.lap.idx(ticket)
  }

  #[inline]
  fn slot(&self, ticket: u64) -> &MpmcSlot<T> {
    // SAFETY: `lap.idx` stays inside the power-of-two slot array.
    unsafe { self.slot_li.get_unchecked(self.slot_pos(ticket)) }
  }

  /// Copies `*src` into claimed ticket `pos` and publishes it by advancing the stamp.
  ///
  /// The stamp store is `Release`: it orders the payload before the stamp. The
  /// producer's following `light_barrier()` plus the waiter's `heavy_barrier()`
  /// close the wake edge, so the hot store needs no locked `SeqCst` store.
  ///
  /// # Safety
  ///
  /// `pos` was just claimed through its counter CAS, granting exclusive stamp ownership.
  #[inline]
  unsafe fn commit(&self, pos: u64, src: *const T) {
    let slot = self.slot(pos);
    // SAFETY: exclusive turn ownership of `slot` until storing `pos + 1`.
    unsafe { ptr::copy_nonoverlapping(src, (*slot.val.get()).as_mut_ptr(), 1) };
    slot.turn.store(pos.wrapping_add(1), Ordering::Release);
  }

  /// Contention path of [`Self::push`], entered once the first probe missed.
  ///
  /// # Safety
  ///
  /// Same contract as [`Self::push`].
  #[cold]
  #[inline(never)]
  unsafe fn push_slow(&self, src: *const T, single_probe: bool) -> bool {
    let mut backoff = Backoff::new();
    let mut tail = self.tail.load(Ordering::Relaxed);
    let mut inflight_spin = 0u32;
    let spin_budget = self.full_spin.load(Ordering::Relaxed);
    loop {
      // `Acquire`: pairs with a consumer's `Release` free-space stamp store.
      let turn = self.slot(tail).turn.load(Ordering::Acquire);
      let diff = (turn as i64).wrapping_sub(tail as i64);
      if diff == 0 {
        // `AcqRel`: the ticket claim publishes the slot for a selector's probe.
        match self.tail.compare_exchange_weak(
          tail,
          self.lap.next(tail),
          Ordering::AcqRel,
          Ordering::Relaxed,
        ) {
          Ok(_) => {
            // SAFETY: `tail` was just claimed through the ticket CAS.
            unsafe { self.commit(tail, src) };
            return true;
          }
          Err(cur) => {
            if single_probe {
              return false;
            }
            // A fresh claim target retires the previous ticket's grace period.
            inflight_spin = 0;
            tail = cur;
            backoff.spin();
          }
        }
      } else if diff < 0 {
        // The stamp lags `tail` while the consumer of the previous lap still
        // owns the slot. If that consumer already claimed its head ticket it is
        // mid-release: pause for it instead of reporting a full ring, bounded so
        // a genuinely full ring still refuses. Because `turn < tail`, `head`
        // cannot have passed `tail` (`head <= tail <= head + lap_span`), so an
        // exact lap span between `head` and `tail` means genuinely full.
        let head = self.head.load(Ordering::Acquire);
        if head.wrapping_add(self.lap.lap_span()) != tail && inflight_spin < spin_budget {
          inflight_spin += 1;
          spin_loop();
          continue;
        }
        return false;
      } else {
        inflight_spin = 0;
        tail = self.tail.load(Ordering::Relaxed);
        backoff.spin();
      }
    }
  }

  /// Enqueues `*src`, retrying under contention unless `single_probe` limits it to one CAS.
  ///
  /// # Safety
  ///
  /// `src` must point to an initialized `T` that moves into the ring on `true`.
  #[inline]
  unsafe fn push(&self, src: *const T, single_probe: bool) -> bool {
    let tail = self.tail.load(Ordering::Relaxed);
    if self.slot(tail).turn.load(Ordering::Acquire) == tail
      && self
        .tail
        .compare_exchange(
          tail,
          self.lap.next(tail),
          Ordering::AcqRel,
          Ordering::Relaxed,
        )
        .is_ok()
    {
      // SAFETY: `tail` was just claimed through the ticket CAS.
      unsafe { self.commit(tail, src) };
      return true;
    }
    // SAFETY: same contract; the caller owns a readable, initialized `*src`.
    unsafe { self.push_slow(src, single_probe) }
  }

  /// Contention path of [`Self::try_claim_head`], entered once the first probe missed.
  #[cold]
  #[inline(never)]
  fn claim_slow(&self, mut head: u64, spin_budget: u32) -> Option<u64> {
    let mut backoff = Backoff::new();
    let mut inflight_spin = 0u32;
    loop {
      // `Acquire`: pairs with a producer's `Release` item stamp store.
      let turn = self.slot(head).turn.load(Ordering::Acquire);
      let expected = head.wrapping_add(1);
      let diff = (turn as i64).wrapping_sub(expected as i64);
      if diff == 0 {
        // `AcqRel`: the ticket claim is the item-visibility observable of a selector.
        match self.head.compare_exchange_weak(
          head,
          self.lap.next(head),
          Ordering::AcqRel,
          Ordering::Relaxed,
        ) {
          Ok(_) => return Some(head),
          Err(cur) => {
            // A fresh claim target retires the previous ticket's grace period.
            inflight_spin = 0;
            head = cur;
            backoff.spin();
          }
        }
      } else if diff < 0 {
        // The slot is not published yet: empty when the producer cursor has not
        // passed this ticket, otherwise a producer holds the claimed ticket and
        // is mid-publish. Wait for it briefly; a preempted producer is still
        // covered by its `Release` item stamp and the caller's wake edge.
        let tail = self.tail.load(Ordering::Acquire);
        if tail == head || inflight_spin == spin_budget {
          return None;
        }
        inflight_spin += 1;
        backoff.spin();
      } else {
        inflight_spin = 0;
        head = self.head.load(Ordering::Relaxed);
        backoff.spin();
      }
    }
  }

  /// Claims the next published ticket for the calling consumer, `None` while the ring is empty.
  #[inline]
  fn try_claim_head(&self, spin_budget: u32) -> Option<u64> {
    let head = self.head.load(Ordering::Relaxed);
    let expected = head.wrapping_add(1);
    if self.slot(head).turn.load(Ordering::Acquire) == expected
      && self
        .head
        .compare_exchange(
          head,
          self.lap.next(head),
          Ordering::AcqRel,
          Ordering::Relaxed,
        )
        .is_ok()
    {
      return Some(head);
    }
    self.claim_slow(head, spin_budget)
  }

  /// Reads claimed ticket `pos` and publishes its slot as free.
  #[inline]
  fn read_pos(&self, pos: u64) -> T {
    let slot = self.slot(pos);
    // SAFETY: exclusive reader ownership of `slot` after winning `head` CAS.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    // `Release`: publishes the free slot before the consumer's `on_recv` wake
    // probe; the producer-side `light_barrier` closes the Dekker edge.
    slot
      .turn
      .store(pos.wrapping_add(self.lap.lap_span()), Ordering::Release);
    val
  }
}

impl<T> RawQueue for MpmcRing<T> {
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
    // SAFETY: caller guarantees initialized readable `*src`.
    unsafe { self.push(src, false) }
  }

  #[inline]
  fn try_push_one(&self, item: T) -> Result<(), T> {
    let slot = ManuallyDrop::new(item);
    // SAFETY: `*slot` transfers only on `true`.
    if unsafe { self.push(&raw const *slot, true) } {
      Ok(())
    } else {
      Err(ManuallyDrop::into_inner(slot))
    }
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    // Empty-handed callers retry on their own, so a non-blocking pop never waits
    // for a producer that is mid-publish; the post-park probe below keeps that
    // grace window because it runs only once after a park.
    self.try_claim_head(0).map(|pos| self.read_pos(pos))
  }

  /// Cold post-park probe: reloads the producer cursor with `Acquire` before
  /// the claim, so a ticket published while this consumer armed is seen after
  /// the caller's `heavy_barrier` even when the cached slot stamp still lags.
  #[inline]
  fn try_pop_final(&self) -> Option<T> {
    let head = self.head.load(Ordering::Relaxed);
    let tail = self.tail.load(Ordering::Acquire);
    if tail == head {
      return None;
    }
    self
      .try_claim_head(self.full_spin.load(Ordering::Relaxed))
      .map(|pos| self.read_pos(pos))
  }

  #[inline]
  fn len(&self) -> usize {
    // `Acquire`: a selector's post-park emptiness fallback reads these counters
    // after `heavy_barrier`, pairing with both `AcqRel` ticket claims.
    let head = self.head.load(Ordering::Acquire);
    let tail = self.tail.load(Ordering::Acquire);
    self.lap.len(head, tail)
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    Some(self.lap.cap() as usize)
  }

  /// Cold emptiness probe a parked consumer runs after registering and
  /// `heavy_barrier`; the `Acquire` loads then observe any racing claim.
  #[inline]
  fn is_empty(&self) -> bool {
    self.head.load(Ordering::Acquire) == self.tail.load(Ordering::Acquire)
  }

  /// Cold fullness probe a parked producer runs after registering and
  /// `heavy_barrier`; the `Acquire` loads then observe any racing release.
  #[inline]
  fn is_full(&self) -> bool {
    let head = self.head.load(Ordering::Acquire);
    let tail = self.tail.load(Ordering::Acquire);
    self.lap.len(head, tail) >= self.lap.cap() as usize
  }
}

impl<T> RawSelectQueue for MpmcRing<T> {
  type Token = u64;
  const CLAIM_ON_SELECT: bool = true;

  #[inline]
  fn try_select(&self) -> Option<Self::Token> {
    self.try_claim_head(self.full_spin.load(Ordering::Relaxed))
  }

  #[inline]
  unsafe fn read_token(&self, token: Self::Token) -> T {
    let slot = self.slot(token);
    // SAFETY: caller guarantees `token` was won via `try_select` and consumed once.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    // `Release`: the read above precedes this free-space publish, which the
    // reader's following wake probe observes after its `light_barrier`.
    slot
      .turn
      .store(token.wrapping_add(self.lap.lap_span()), Ordering::Release);
    val
  }
}

impl<T> Drop for MpmcRing<T> {
  fn drop(&mut self) {
    let tail = *self.tail.get_mut();
    let mut ticket = *self.head.get_mut();
    while ticket != tail {
      // SAFETY: `lap.idx` keeps `ticket`'s slot inside the array.
      let slot = unsafe { self.slot_li.get_unchecked_mut(self.slot_pos(ticket)) };
      if *slot.turn.get_mut() == ticket.wrapping_add(1) {
        // SAFETY: exclusive `&mut self` drop of unconsumed committed items.
        unsafe { (*slot.val.get_mut()).assume_init_drop() };
      }
      ticket = self.lap.next(ticket);
    }
  }
}
