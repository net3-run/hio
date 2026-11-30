//! Zero-heap inline two-slot queues with logical capacity 1 (`OneSpsc`, `OneMpsc`, `OneMpmc`).

use core::{
  cell::UnsafeCell,
  mem::{ManuallyDrop, MaybeUninit},
  ptr,
  sync::atomic::{AtomicU8, AtomicU64, Ordering},
};

use crate::{
  backoff::Backoff,
  pad::CachePad,
  raw::{RawQueue, RawSelectQueue},
};

const ONE_EMPTY: u8 = 0;
const ONE_FULL: u8 = 1;

/// Zero-heap inline capacity-1 SPSC queue with CAS-free single-slot state handoff.
///
/// The state byte and the payload share one cache line for small `T`: a cap-1
/// ping-pong touches a single line per side instead of two, halving the ownership
/// transfers between producer and consumer. Large payloads spill past 64B, where
/// the extra line is the payload itself and the state still sits with its head.
#[repr(C)]
pub struct OneSpsc<T> {
  state: AtomicU8,
  slot: UnsafeCell<MaybeUninit<T>>,
}

// SAFETY: the single producer writes `slot` only while `state == ONE_EMPTY` and
// the single consumer reads it only while `state == ONE_FULL`; `T: Send` moves
// the value exactly once.
unsafe impl<T: Send> Send for OneSpsc<T> {}
// SAFETY: `Sync` holds under the single-producer / single-consumer contract:
// the `Release`/`Acquire` transitions of `state` hand exclusive payload access
// between the two roles, so they never touch `slot` concurrently.
unsafe impl<T: Send> Sync for OneSpsc<T> {}

impl<T> OneSpsc<T> {
  /// Constructs an empty inline capacity-1 SPSC queue with zero heap allocation.
  #[inline]
  pub const fn new() -> Self {
    Self {
      state: AtomicU8::new(ONE_EMPTY),
      slot: UnsafeCell::new(MaybeUninit::uninit()),
    }
  }
}

impl<T> Default for OneSpsc<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<T> RawQueue for OneSpsc<T> {
  type Item = T;
  const IS_BOUNDED: bool = true;

  #[inline]
  unsafe fn try_push_ptr(&self, src: *const T) -> bool {
    // `Acquire`: the fullness probe pairs with the consumer's `Release` free-space store.
    if self.state.load(Ordering::Acquire) != ONE_EMPTY {
      return false;
    }
    // SAFETY: `state == ONE_EMPTY` grants the single producer exclusive access to `slot`.
    unsafe { ptr::copy_nonoverlapping(src, (*self.slot.get()).as_mut_ptr(), 1) };
    // `Release`: the item-visibility publish pairs with the consumer's `Acquire` probe.
    self.state.store(ONE_FULL, Ordering::Release);
    true
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    // `Acquire`: the emptiness probe pairs with the producer's `Release` publish store.
    if self.state.load(Ordering::Acquire) != ONE_FULL {
      return None;
    }
    // SAFETY: producer published `slot` before storing `ONE_FULL`.
    let val = unsafe { (*self.slot.get()).assume_init_read() };
    // `Release`: the free-space publish pairs with the producer's `Acquire` probe.
    self.state.store(ONE_EMPTY, Ordering::Release);
    Some(val)
  }

  #[inline]
  fn len(&self) -> usize {
    // `Acquire`: a selector's post-park emptiness fallback pairs with the publish.
    usize::from(self.state.load(Ordering::Acquire) != ONE_EMPTY)
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    Some(1)
  }
}

impl<T> RawSelectQueue for OneSpsc<T> {
  type Token = u8;

  #[inline]
  fn try_select(&self) -> Option<Self::Token> {
    // `Acquire`: the readiness probe pairs with the producer's `Release` publish store.
    (self.state.load(Ordering::Acquire) == ONE_FULL).then_some(0)
  }

  #[inline]
  unsafe fn read_token(&self, _token: Self::Token) -> T {
    // SAFETY: `try_select` observed `ONE_FULL` and the single consumer claims `slot` once.
    let val = unsafe { (*self.slot.get()).assume_init_read() };
    // `Release`: the free-space publish pairs with the producer's `Acquire` probe.
    self.state.store(ONE_EMPTY, Ordering::Release);
    val
  }
}

impl<T> Drop for OneSpsc<T> {
  fn drop(&mut self) {
    if *self.state.get_mut() != ONE_EMPTY {
      // SAFETY: exclusive `&mut self` drop of single pending item.
      unsafe { (*self.slot.get_mut()).assume_init_drop() };
    }
  }
}

struct OneSlot<T> {
  turn: AtomicU64,
  val: UnsafeCell<MaybeUninit<T>>,
}

impl<T> OneSlot<T> {
  const fn new(turn: u64) -> Self {
    Self {
      turn: AtomicU64::new(turn),
      val: UnsafeCell::new(MaybeUninit::uninit()),
    }
  }
}

/// Zero-heap inline capacity-1 MPSC queue.
pub struct OneMpsc<T> {
  slot_li: [OneSlot<T>; 2],
  tail: CachePad<AtomicU64>,
  head: CachePad<AtomicU64>,
}

// SAFETY: the per-slot turn stamps enforce single-writer ownership across
// threads; `T: Send` moves each value exactly once.
unsafe impl<T: Send> Send for OneMpsc<T> {}
// SAFETY: `Sync` is sound because producers claim `tail` with a CAS (one owner
// per ticket), the single consumer claims `head`, and every `OneSlot::turn`
// `Release`/`Acquire` handoff grants exclusive payload access until the next
// publish. `T: Send` transfers the value cleanly.
unsafe impl<T: Send> Sync for OneMpsc<T> {}

impl<T> OneMpsc<T> {
  /// Constructs an empty inline capacity-1 MPSC queue.
  #[inline]
  pub const fn new() -> Self {
    Self {
      slot_li: [OneSlot::new(0), OneSlot::new(1)],
      tail: CachePad::new(AtomicU64::new(0)),
      head: CachePad::new(AtomicU64::new(0)),
    }
  }
}

impl<T> Default for OneMpsc<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<T> RawQueue for OneMpsc<T> {
  type Item = T;
  const IS_BOUNDED: bool = true;

  #[inline]
  unsafe fn try_push_ptr(&self, src: *const T) -> bool {
    let mut backoff = Backoff::new();
    let mut tail = self.tail.load(Ordering::Acquire);
    loop {
      // `Acquire`: the fullness probe pairs with the consumer's `Release` head store.
      let head = self.head.load(Ordering::Acquire);
      if tail != head {
        return false;
      }
      let slot = &self.slot_li[(tail & 1) as usize];
      if slot.turn.load(Ordering::Acquire) != tail {
        backoff.spin();
        tail = self.tail.load(Ordering::Acquire);
        continue;
      }
      // `AcqRel`: the ticket claim is the emptiness observable of a selector.
      match self.tail.compare_exchange_weak(
        tail,
        tail.wrapping_add(1),
        Ordering::AcqRel,
        Ordering::Acquire,
      ) {
        Ok(pos) => {
          let claimed = &self.slot_li[(pos & 1) as usize];
          // SAFETY: `claimed` turn equals `pos`; writer owns it exclusively until `pos + 1`.
          unsafe { ptr::copy_nonoverlapping(src, (*claimed.val.get()).as_mut_ptr(), 1) };
          // `Release`: the item-visibility publish pairs with the consumer's `Acquire` probe.
          claimed.turn.store(pos.wrapping_add(1), Ordering::Release);
          return true;
        }
        Err(cur) => {
          tail = cur;
          backoff.spin();
        }
      }
    }
  }

  #[inline]
  fn try_push_one(&self, item: T) -> Result<(), T> {
    let src = ManuallyDrop::new(item);
    let tail = self.tail.load(Ordering::Acquire);
    // `Acquire`: the fullness probe pairs with the consumer's `Release` head store.
    if tail == self.head.load(Ordering::Acquire) {
      let slot = &self.slot_li[(tail & 1) as usize];
      if slot.turn.load(Ordering::Acquire) == tail
        && self
          .tail
          .compare_exchange(
            tail,
            tail.wrapping_add(1),
            Ordering::AcqRel,
            Ordering::Acquire,
          )
          .is_ok()
      {
        // SAFETY: the CAS granted ticket `tail` and this producer moves its
        // payload into the still-unpublished slot exactly once.
        unsafe {
          ptr::copy_nonoverlapping(&raw const *src, (*slot.val.get()).as_mut_ptr(), 1);
        }
        // `Release`: the item-visibility publish pairs with the consumer's probe.
        slot.turn.store(tail.wrapping_add(1), Ordering::Release);
        return Ok(());
      }
    }
    Err(ManuallyDrop::into_inner(src))
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    let head = self.head.load(Ordering::Relaxed);
    let slot = &self.slot_li[(head & 1) as usize];
    let expected = head.wrapping_add(1);
    // `Acquire`: the emptiness probe pairs with the producer's `Release` publish store.
    if slot.turn.load(Ordering::Acquire) != expected {
      return None;
    }
    // SAFETY: producer committed `slot.val` with `Release`.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    slot.turn.store(head.wrapping_add(2), Ordering::Release);
    // `Release`: the free-space publish pairs with the producer's `Acquire` probe.
    self.head.store(expected, Ordering::Release);
    Some(val)
  }

  #[inline]
  fn len(&self) -> usize {
    // `Acquire`: a selector's post-park emptiness fallback reads these counters,
    // and the producer's claim is an `AcqRel` RMW, so the pair cannot miss a wake.
    let head = self.head.load(Ordering::Acquire);
    let tail = self.tail.load(Ordering::Acquire);
    usize::from(tail != head)
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    Some(1)
  }
}

impl<T> RawSelectQueue for OneMpsc<T> {
  type Token = u64;

  #[inline]
  fn try_select(&self) -> Option<Self::Token> {
    let head = self.head.load(Ordering::Relaxed);
    let slot = &self.slot_li[(head & 1) as usize];
    // `Acquire`: the readiness probe pairs with the producer's `Release` publish store.
    (slot.turn.load(Ordering::Acquire) == head.wrapping_add(1)).then_some(head)
  }

  #[inline]
  unsafe fn read_token(&self, token: Self::Token) -> T {
    let slot = &self.slot_li[(token & 1) as usize];
    // SAFETY: `token` came from `try_select` while committed on `self` and runs once.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    slot.turn.store(token.wrapping_add(2), Ordering::Release);
    // `Release`: the free-space publish pairs with the producer's `Acquire` probe.
    self.head.store(token.wrapping_add(1), Ordering::Release);
    val
  }
}

impl<T> Drop for OneMpsc<T> {
  fn drop(&mut self) {
    let head = *self.head.get_mut();
    let tail = *self.tail.get_mut();
    if tail != head {
      let slot = &mut self.slot_li[(head & 1) as usize];
      if *slot.turn.get_mut() == head.wrapping_add(1) {
        // SAFETY: exclusive `&mut self` drop of unconsumed element.
        unsafe { (*slot.val.get_mut()).assume_init_drop() };
      }
    }
  }
}

/// Zero-heap inline capacity-1 MPMC queue.
pub struct OneMpmc<T> {
  slot_li: [OneSlot<T>; 2],
  tail: CachePad<AtomicU64>,
  head: CachePad<AtomicU64>,
}

// SAFETY: dual Vyukov slots coordinate multiple producers and consumers safely when `T: Send`.
unsafe impl<T: Send> Send for OneMpmc<T> {}
// SAFETY: all mutations synchronize through `tail`, `head`, and `slot.turn`.
unsafe impl<T: Send> Sync for OneMpmc<T> {}

impl<T> OneMpmc<T> {
  /// Constructs an empty inline capacity-1 MPMC queue.
  #[inline]
  pub const fn new() -> Self {
    Self {
      slot_li: [OneSlot::new(0), OneSlot::new(1)],
      tail: CachePad::new(AtomicU64::new(0)),
      head: CachePad::new(AtomicU64::new(0)),
    }
  }

  #[inline]
  fn try_claim_head(&self) -> Option<u64> {
    let mut backoff = Backoff::new();
    let mut head = self.head.load(Ordering::Relaxed);
    loop {
      let slot = &self.slot_li[(head & 1) as usize];
      // `Acquire`: the emptiness probe pairs with the producer's `Release` publish store.
      let turn = slot.turn.load(Ordering::Acquire);
      let expected = head.wrapping_add(1);
      let diff = (turn as i64).wrapping_sub(expected as i64);
      if diff == 0 {
        // `AcqRel`: the free-space head claim pairs with a blocked producer's probe.
        match self
          .head
          .compare_exchange_weak(head, expected, Ordering::AcqRel, Ordering::Relaxed)
        {
          Ok(pos) => return Some(pos),
          Err(cur) => {
            head = cur;
            backoff.spin();
          }
        }
      } else if diff < 0 {
        return None;
      } else {
        head = self.head.load(Ordering::Relaxed);
        backoff.spin();
      }
    }
  }
}

impl<T> Default for OneMpmc<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<T> RawQueue for OneMpmc<T> {
  type Item = T;
  const IS_BOUNDED: bool = true;

  #[inline]
  unsafe fn try_push_ptr(&self, src: *const T) -> bool {
    let mut backoff = Backoff::new();
    let mut tail = self.tail.load(Ordering::Relaxed);
    loop {
      let slot = &self.slot_li[(tail & 1) as usize];
      // A slot still owned by the previous consumer is spun on, not a wake edge.
      let turn = slot.turn.load(Ordering::Acquire);
      let diff = (turn as i64).wrapping_sub(tail as i64);
      if diff == 0 {
        // `Acquire`: the fullness probe pairs with the consumer's `Release` head publish.
        let head = self.head.load(Ordering::Acquire);
        if tail != head {
          return false;
        }
        // `AcqRel`: the ticket claim is the emptiness observable of a selector.
        match self.tail.compare_exchange_weak(
          tail,
          tail.wrapping_add(1),
          Ordering::AcqRel,
          Ordering::Relaxed,
        ) {
          Ok(pos) => {
            let claimed = &self.slot_li[(pos & 1) as usize];
            // SAFETY: exclusive ownership of `claimed` before publishing `pos + 1`.
            unsafe { ptr::copy_nonoverlapping(src, (*claimed.val.get()).as_mut_ptr(), 1) };
            // `Release`: the item-visibility publish pairs with the consumer's `Acquire` probe.
            claimed.turn.store(pos.wrapping_add(1), Ordering::Release);
            return true;
          }
          Err(cur) => {
            tail = cur;
            backoff.spin();
          }
        }
      } else if diff < 0 {
        let head = self.head.load(Ordering::Acquire);
        if tail != head {
          return false;
        }
        tail = self.tail.load(Ordering::Relaxed);
        backoff.spin();
      } else {
        tail = self.tail.load(Ordering::Relaxed);
        backoff.spin();
      }
    }
  }

  #[inline]
  fn try_pop(&self) -> Option<T> {
    let pos = self.try_claim_head()?;
    let slot = &self.slot_li[(pos & 1) as usize];
    // SAFETY: winning `head` CAS grants exclusive read rights before recycling turn to `pos + 2`.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    slot.turn.store(pos.wrapping_add(2), Ordering::Release);
    Some(val)
  }

  #[inline]
  fn len(&self) -> usize {
    // `Acquire`: a selector's post-park emptiness fallback reads these counters,
    // and the producer's claim is an `AcqRel` RMW, so the pair cannot miss a wake.
    let head = self.head.load(Ordering::Acquire);
    let tail = self.tail.load(Ordering::Acquire);
    usize::from(tail != head)
  }

  #[inline]
  fn try_push_one(&self, item: T) -> Result<(), T> {
    let src = ManuallyDrop::new(item);
    let tail = self.tail.load(Ordering::Relaxed);
    let slot = &self.slot_li[(tail & 1) as usize];
    // `Acquire`: the free-slot stamp pairs with the consumer's `Release` recycle.
    let free = slot.turn.load(Ordering::Acquire) == tail;
    // `Acquire`: the fullness probe pairs with the consumer's `Release` head publish.
    if free && tail == self.head.load(Ordering::Acquire) {
      // `AcqRel`: the ticket claim is the emptiness observable of a selector.
      if self
        .tail
        .compare_exchange(
          tail,
          tail.wrapping_add(1),
          Ordering::AcqRel,
          Ordering::Relaxed,
        )
        .is_ok()
      {
        // SAFETY: the CAS granted ticket `tail` and this producer moves its
        // payload into the still-unpublished slot exactly once.
        unsafe {
          ptr::copy_nonoverlapping(&raw const *src, (*slot.val.get()).as_mut_ptr(), 1);
        }
        // `Release`: the item-visibility publish pairs with the consumer's probe.
        slot.turn.store(tail.wrapping_add(1), Ordering::Release);
        return Ok(());
      }
    }
    Err(ManuallyDrop::into_inner(src))
  }

  #[inline]
  fn cap(&self) -> Option<usize> {
    Some(1)
  }
}

impl<T> RawSelectQueue for OneMpmc<T> {
  type Token = u64;
  const CLAIM_ON_SELECT: bool = true;

  #[inline]
  fn try_select(&self) -> Option<Self::Token> {
    self.try_claim_head()
  }

  #[inline]
  unsafe fn read_token(&self, token: Self::Token) -> T {
    let slot = &self.slot_li[(token & 1) as usize];
    // SAFETY: caller owns claimed `token` and consumes once.
    let val = unsafe { (*slot.val.get()).assume_init_read() };
    slot.turn.store(token.wrapping_add(2), Ordering::Release);
    val
  }
}

impl<T> Drop for OneMpmc<T> {
  fn drop(&mut self) {
    let head = *self.head.get_mut();
    let tail = *self.tail.get_mut();
    if tail != head {
      let slot = &mut self.slot_li[(head & 1) as usize];
      if *slot.turn.get_mut() == head.wrapping_add(1) {
        // SAFETY: exclusive `&mut self` drop of live committed element.
        unsafe { (*slot.val.get_mut()).assume_init_drop() };
      }
    }
  }
}
