//! Bounded MPSC ring whose tickets skip unused tail positions inside a power-of-two lap.
//!
//! Each slot carries its own monotonic `turn` stamp (`LapSkip`), matching the
//! MPMC ring's ticket protocol while keeping the consumer half lock-free: only
//! one consumer reads `head` and pops contiguous committed slots without a CAS,
//! and fast-path `try_pop` never reads the producer-owned `tail` line.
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
use crate::spin_stats::{record_read_final_probe, record_read_inflight};
use crate::{
  backoff::Backoff,
  lap::LapSkip,
  pad::CachePad,
  raw::{RawQueue, RawSelectQueue},
};

/// Grace pauses while waiting for a racing peer to finish an in-flight publish
/// or slot release during post-park or full-ring slow probes.
const INFLIGHT_SPIN_BUDGET: u32 = 8;

/// Full-ring grace budget for same-thread channels: one probe re-check, since
/// the peer only progresses while this task yields.
const SAME_CORE_FULL_SPIN: u32 = 1;

struct MpscSlot<T> {
  /// Ticket turn stamp: `ticket` when free to write, `ticket + 1` when committed
  /// to read, and `ticket + lap_span` once released back to producers.
  turn: AtomicU64,
  val: UnsafeCell<MaybeUninit<T>>,
}

/// Bounded lock-free MPSC ring with exact capacity and cache-line-isolated ends.
///
/// Multiple producers coordinate on `tail` via `LapSkip` tickets, while the
/// single consumer advances `head` and slot turns without a consumer-side CAS.
pub struct MpscRing<T> {
  slot_li: Box<[MpscSlot<T>]>,
  lap: LapSkip,
  tail: CachePad<AtomicU64>,
  head: CachePad<AtomicU64>,
  /// Grace spin budget, collapsed when wakes stay on one thread.
  full_spin: AtomicU32,
}

// SAFETY: disjoint slots and the acquire/release stamp handoff move `T: Send` cleanly.
unsafe impl<T: Send> Send for MpscRing<T> {}
// SAFETY: producers coordinate via `tail` CAS and slot turns; single consumer owns `head`.
unsafe impl<T: Send> Sync for MpscRing<T> {}

impl<T> MpscRing<T> {
  /// Creates a bounded MPSC ring with exact logical capacity `cap.max(1)`.
  pub fn new(cap: usize) -> Self {
    let lap = LapSkip::new(cap);
    let span = lap.lap_span() as usize;
    let mut slot_li = Vec::with_capacity(span);
    for ticket in 0..span as u64 {
      slot_li.push(MpscSlot {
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
  fn slot(&self, ticket: u64) -> &MpscSlot<T> {
    // SAFETY: `LapSkip::idx` stays inside the power-of-two slot array.
    unsafe { self.slot_li.get_unchecked(self.slot_pos(ticket)) }
  }

  /// Writes `*src` into claimed ticket `pos` and publishes `pos + 1`.
  ///
  /// # Safety
  ///
  /// `pos` must have been claimed via `self.tail` CAS, granting exclusive write access.
  #[inline]
  unsafe fn commit(&self, pos: u64, src: *const T) {
    let slot = self.slot(pos);
    // SAFETY: exclusive slot ownership until `slot.turn` advances to `pos + 1`.
    unsafe { ptr::copy_nonoverlapping(src, (*slot.val.get()).as_mut_ptr(), 1) };
    // `Release`: publishes the payload before waking or releasing to the consumer.
    slot.turn.store(pos.wrapping_add(1), Ordering::Release);
  }

  /// Reads initialized ticket `head` and advances `head` before recycling its slot turn.
  ///
  /// # Safety
  ///
  /// Caller must be the sole consumer and must have observed `slot(head).turn == head + 1`.
  #[inline]
  unsafe fn consume_slot(&self, head: u64) -> T {
    let slot = self.slot(head);
    // SAFETY: `turn == head + 1` with `Acquire` guarantees `*slot.val` is initialized.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    // `Release`: advance `head` before exposing the free turn so `tail` never
    // overtakes `head + lap_span`, keeping `len() <= cap()` and avoiding false
    // full-ring grace spins in `push_slow`.
    self.head.store(self.lap.next(head), Ordering::Release);
    slot
      .turn
      .store(head.wrapping_add(self.lap.lap_span()), Ordering::Release);
    val
  }

  /// Contention and full-ring path of [`Self::push`], kept off the fast inline path.
  ///
  /// # Safety
  ///
  /// Same contract as [`Self::push`].
  #[cold]
  #[inline(never)]
  unsafe fn push_slow(&self, src: *const T) -> bool {
    let mut backoff = Backoff::new();
    let mut tail = self.tail.load(Ordering::Relaxed);
    let mut inflight_spin = 0u32;
    let spin_budget = self.full_spin.load(Ordering::Relaxed);
    loop {
      // `Acquire`: pairs with the consumer's `Release` free-slot turn store.
      let turn = self.slot(tail).turn.load(Ordering::Acquire);
      let diff = (turn as i64).wrapping_sub(tail as i64);
      if diff == 0 {
        // `AcqRel`: ticket claim orders full-ring visibility for `len` / `is_empty`.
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
            inflight_spin = 0;
            tail = cur;
            backoff.spin();
          }
        }
      } else if diff < 0 {
        // Only pause if the consumer just moved past `tail - lap_span` in the
        // narrow window after our `turn` load above; an untouched `head` means full.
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

  /// Enqueues `*src`, retrying under producer contention unless `single_probe` forbids it.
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
    if single_probe {
      return false;
    }
    // SAFETY: same contract as `push`.
    unsafe { self.push_slow(src) }
  }

  /// Cold post-park wait for a producer that already claimed `head` but has not
  /// yet published its slot stamp.
  #[cold]
  #[inline(never)]
  fn pop_final_slow(&self, head: u64) -> Option<T> {
    let tail = self.tail.load(Ordering::Acquire);
    if tail == head {
      return None;
    }
    let slot = self.slot(head);
    let expected = head.wrapping_add(1);
    let spin_budget = self.full_spin.load(Ordering::Relaxed);
    for _pause in 1..=spin_budget {
      spin_loop();
      if slot.turn.load(Ordering::Acquire) == expected {
        #[cfg(feature = "spin-stats")]
        record_read_inflight(_pause, false);
        // SAFETY: `turn == expected` with `Acquire` proved initialization.
        return Some(unsafe { self.consume_slot(head) });
      }
    }
    #[cfg(feature = "spin-stats")]
    record_read_inflight(spin_budget, true);
    None
  }

  /// Pops up to `max_cnt` contiguous ready elements with one consumer cursor store.
  pub fn pop_batch(&self, out_li: &mut Vec<T>, max_cnt: usize) -> usize {
    if max_cnt == 0 {
      return 0;
    }
    let head = self.head.load(Ordering::Relaxed);
    let mut probe = head;
    let mut ready_cnt = 0usize;
    while ready_cnt < max_cnt {
      // `Acquire`: pairs with the producer's `Release` item stamp publish.
      if self.slot(probe).turn.load(Ordering::Acquire) != probe.wrapping_add(1) {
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
      let slot = self.slot(ticket);
      // SAFETY: the stamp check above proved initialization, and only this
      // consumer drains committed slots.
      let val = unsafe { (*slot.val.get()).assume_init_read() };
      out_li.push(val);
      ticket = self.lap.next(ticket);
    }
    // `Release`: advance `head` before exposing free turns so `tail` never
    // overtakes `head + lap_span` and `len()` stays bounded by `cap()`.
    self.head.store(ticket, Ordering::Release);
    let span = self.lap.lap_span();
    let mut release_ticket = head;
    for _ in 0..ready_cnt {
      self
        .slot(release_ticket)
        .turn
        .store(release_ticket.wrapping_add(span), Ordering::Release);
      release_ticket = self.lap.next(release_ticket);
    }
    ready_cnt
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
    // SAFETY: `*slot` transfers only when `push` returns `true`.
    if unsafe { self.push(&raw const *slot, true) } {
      Ok(())
    } else {
      Err(ManuallyDrop::into_inner(slot))
    }
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    let head = self.head.load(Ordering::Relaxed);
    if self.slot(head).turn.load(Ordering::Acquire) == head.wrapping_add(1) {
      // SAFETY: single consumer owns `head`, and `turn == head + 1` proved initialization.
      return Some(unsafe { self.consume_slot(head) });
    }
    None
  }

  #[inline]
  fn try_pop_final(&self) -> Option<T> {
    #[cfg(feature = "spin-stats")]
    record_read_final_probe();
    let head = self.head.load(Ordering::Relaxed);
    if self.slot(head).turn.load(Ordering::Acquire) == head.wrapping_add(1) {
      // SAFETY: single consumer owns `head`, and `turn == head + 1` proved initialization.
      return Some(unsafe { self.consume_slot(head) });
    }
    self.pop_final_slow(head)
  }

  #[inline]
  fn len(&self) -> usize {
    // `Acquire`: a selector's post-park emptiness fallback reads these counters
    // after `heavy_barrier`, pairing with the producer's `AcqRel` claim.
    let head = self.head.load(Ordering::Acquire);
    let tail = self.tail.load(Ordering::Acquire);
    self.lap.len(head, tail)
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    Some(self.lap.cap() as usize)
  }

  /// Cold emptiness probe a parked consumer runs after registering and `heavy_barrier`.
  #[inline]
  fn is_empty(&self) -> bool {
    self.head.load(Ordering::Acquire) == self.tail.load(Ordering::Acquire)
  }

  /// Cold fullness probe a parked producer runs after registering and `heavy_barrier`.
  #[inline]
  fn is_full(&self) -> bool {
    self.len() >= self.lap.cap() as usize
  }
}

impl<T> RawSelectQueue for MpscRing<T> {
  type Token = u64;

  #[inline]
  fn try_select(&self) -> Option<Self::Token> {
    let head = self.head.load(Ordering::Relaxed);
    if self.slot(head).turn.load(Ordering::Acquire) == head.wrapping_add(1) {
      Some(head)
    } else {
      None
    }
  }

  #[inline]
  unsafe fn read_token(&self, token: Self::Token) -> T {
    // SAFETY: `try_select` validated `token == head` and single consumer reads once.
    unsafe { self.consume_slot(token) }
  }
}

impl<T> Drop for MpscRing<T> {
  fn drop(&mut self) {
    let tail = *self.tail.get_mut();
    let mut head = *self.head.get_mut();
    while head != tail {
      let slot = &mut self.slot_li[self.slot_pos(head)];
      if *slot.turn.get_mut() == head.wrapping_add(1) {
        // SAFETY: exclusive `&mut self` drop of unconsumed committed items.
        unsafe { (*slot.val.get_mut()).assume_init_drop() };
      }
      head = self.lap.next(head);
    }
  }
}
