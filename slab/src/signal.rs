//! Shared per-driver signal watch slot table and per-kind arm refcounts.
//!
//! Backends (`hio_mac`, `hio_mock`, and future drivers) share this table so
//! generation guarding, local arm counting, pending signal latching, error
//! prioritization and waker replacement live in one tested place.

use alloc::vec::Vec;
use core::{mem::replace, task::Waker};

use hio_trait::{SignalKind, SignalSet};

/// Link of the last vacant entry, and an empty free-list head.
const FREE_NONE: usize = usize::MAX;

/// Outcome reported by [`SignalTable::poll_next`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalPoll<E> {
  /// One latched signal kind was popped for the polling watch.
  Ready(SignalKind),
  /// A latched backend fault was popped after pending kinds drained.
  Err(E),
  /// Neither signal nor fault is ready yet; the caller waker was registered.
  Pending,
  /// The slot has already been released or recycled under a newer generation.
  Closed,
}

/// Bookkeeping for one registered signal watch handle.
struct SignalSlot<E> {
  /// Monotonic generation guarding against recycled slot indexes.
  gen_tag: u64,
  /// Signal kinds subscribed when this handle was opened.
  set: SignalSet,
  /// Delivered kinds latched until awaited.
  pending: SignalSet,
  /// Optional backend error delivered after latched signals drain.
  err: Option<E>,
  /// Waker installed by the most recent pending poll.
  waker: Option<Waker>,
}

/// One table entry: a live handle or the link to the next vacant slot.
enum SignalEntry<E> {
  /// Handle registered by a live watch.
  Occupied(SignalSlot<E>),
  /// Index of the next vacant slot, or [`FREE_NONE`].
  Vacant(usize),
}

/// Per-driver signal slot slab and per-kind local arm reference counts.
pub struct SignalTable<E> {
  /// Local watch counts per [`SignalKind::index`].
  armed_cnt_li: [usize; SignalKind::COUNT],
  /// Entries in index order, each live or linked into the free list.
  slot_li: Vec<SignalEntry<E>>,
  /// Most recently released index, or [`FREE_NONE`].
  free_head: usize,
  /// Monotonic generation counter assigned to each newly opened handle.
  next_gen: u64,
}

impl<E> SignalTable<E> {
  /// Creates an empty signal watch table.
  pub const fn new() -> Self {
    Self {
      armed_cnt_li: [0; SignalKind::COUNT],
      slot_li: Vec::new(),
      free_head: FREE_NONE,
      next_gen: 0,
    }
  }

  /// Union of all signal kinds currently watched by at least one live handle.
  pub fn armed_set(&self) -> SignalSet {
    let raw = self
      .armed_cnt_li
      .iter()
      .enumerate()
      .fold(
        0u16,
        |acc, (idx, &cnt)| {
          if cnt == 0 { acc } else { acc | (1u16 << idx) }
        },
      );
    SignalSet::from_raw(raw)
  }

  /// Subset of `set` whose local arm count on this table is currently zero.
  pub fn unarmed_subset(&self, set: SignalSet) -> SignalSet {
    set
      .iter()
      .filter(|kind| self.armed_cnt_li[kind.index()] == 0)
      .fold(SignalSet::EMPTY, |acc, kind| acc.with(kind))
  }

  /// Allocates a slot for `set` and increments local arm counts; returns `(slot_idx, gen_tag)`.
  pub fn open(&mut self, set: SignalSet) -> (usize, u64) {
    self.next_gen = self.next_gen.wrapping_add(1).max(1);
    let gen_tag = self.next_gen;
    let slot = SignalSlot {
      gen_tag,
      set,
      pending: SignalSet::EMPTY,
      err: None,
      waker: None,
    };
    let head = self.free_head;
    let slot_idx = if head == FREE_NONE {
      self.slot_li.push(SignalEntry::Occupied(slot));
      self.slot_li.len() - 1
    } else {
      // The vacant entry carries the link to the next hole, so the handle can
      // replace it in place without a separate free stack.
      let next = match replace(&mut self.slot_li[head], SignalEntry::Occupied(slot)) {
        SignalEntry::Vacant(next) => next,
        SignalEntry::Occupied(_) => unreachable!("a free slot is live"),
      };
      self.free_head = next;
      head
    };
    for kind in set {
      self.armed_cnt_li[kind.index()] += 1;
    }
    (slot_idx, gen_tag)
  }

  /// Borrows the live slot identified by `(slot_idx, gen_tag)`.
  fn slot_mut(&mut self, slot_idx: usize, gen_tag: u64) -> Option<&mut SignalSlot<E>> {
    match self.slot_li.get_mut(slot_idx)? {
      SignalEntry::Occupied(slot) if slot.gen_tag == gen_tag => Some(slot),
      _ => None,
    }
  }

  /// Releases `(slot_idx, gen_tag)` and returns `(zero_ref_kinds, stale_waker)`.
  ///
  /// Returning `stale_waker` lets callers drop it outside driver borrows so
  /// user destructors may safely re-enter the driver.
  pub fn release(&mut self, slot_idx: usize, gen_tag: u64) -> (SignalSet, Option<Waker>) {
    let head = self.free_head;
    let Some(entry) = self.slot_li.get_mut(slot_idx) else {
      return (SignalSet::EMPTY, None);
    };
    // The generation filter proves the entry holds this generation's live
    // slot, so the replace below cannot leave a live handle in the free list.
    if !matches!(entry, SignalEntry::Occupied(slot) if slot.gen_tag == gen_tag) {
      return (SignalSet::EMPTY, None);
    }
    self.free_head = slot_idx;
    let SignalEntry::Occupied(slot) = replace(entry, SignalEntry::Vacant(head)) else {
      unreachable!("the entry was just checked as live");
    };
    let mut zero_li = SignalSet::EMPTY;
    for kind in slot.set {
      let cnt = &mut self.armed_cnt_li[kind.index()];
      *cnt = cnt.saturating_sub(1);
      if *cnt == 0 {
        zero_li |= kind.as_set();
      }
    }
    (zero_li, slot.waker)
  }

  /// Releases every live handle, pushes their wakers to `out_waker_li` and returns all armed kinds.
  pub fn close_all(&mut self, out_waker_li: &mut Vec<Waker>) -> SignalSet {
    let mut armed = SignalSet::EMPTY;
    for entry in self.slot_li.drain(..) {
      if let SignalEntry::Occupied(slot) = entry {
        armed |= slot.set;
        out_waker_li.extend(slot.waker);
      }
    }
    self.free_head = FREE_NONE;
    self.armed_cnt_li = [0; SignalKind::COUNT];
    armed
  }

  /// Latches `kind` on every live watch covering it and appends their wakers to `out_waker_li`.
  pub fn deliver_signal(&mut self, kind: SignalKind, out_waker_li: &mut Vec<Waker>) {
    self.deliver_with(kind, out_waker_li, |slot| {
      slot.pending = slot.pending.with(kind);
    });
  }

  /// Latches backend error `err` on the live watches covering `kind`.
  ///
  /// When `overwrite` is `false`, an earlier unconsumed fault is kept intact.
  /// The value moves at most once, so the first watch that accepts a fault
  /// receives it, and a rejected value is dropped without disturbing the
  /// remaining watches.
  pub fn deliver_err(
    &mut self,
    kind: SignalKind,
    err: E,
    overwrite: bool,
    out_waker_li: &mut Vec<Waker>,
  ) where
    E: Clone,
  {
    self.deliver_with(kind, out_waker_li, |slot| {
      // Every accepting slot gets the fault, so one watch consuming its copy
      // never hides the fault from a peer watch of the same kind.
      if overwrite || slot.err.is_none() {
        slot.err = Some(err.clone());
      }
    });
  }

  /// Visits every live slot subscribed to `kind`, applies `arm`, and collects displaced wakers.
  fn deliver_with(
    &mut self,
    kind: SignalKind,
    out_waker_li: &mut Vec<Waker>,
    mut arm: impl FnMut(&mut SignalSlot<E>),
  ) {
    for entry in &mut self.slot_li {
      let SignalEntry::Occupied(slot) = entry else {
        continue;
      };
      if !slot.set.contains(kind) {
        continue;
      }
      arm(slot);
      if let Some(waker) = slot.waker.take() {
        out_waker_li.push(waker);
      }
    }
  }

  /// Polls `(slot_idx, gen_tag)`, registering `waker` when neither signal nor error is queued.
  ///
  /// Returns `(outcome, stale_waker)` so the caller drops any stale waker after
  /// releasing its driver borrow.
  pub fn poll_next(
    &mut self,
    slot_idx: usize,
    gen_tag: u64,
    waker: &Waker,
  ) -> (SignalPoll<E>, Option<Waker>) {
    let Some(slot) = self.slot_mut(slot_idx, gen_tag) else {
      return (SignalPoll::Closed, None);
    };
    if let Some(kind) = slot.pending.pop_first() {
      return (SignalPoll::Ready(kind), slot.waker.take());
    }
    if let Some(err) = slot.err.take() {
      return (SignalPoll::Err(err), slot.waker.take());
    }
    if slot.waker.as_ref().is_some_and(|own| own.will_wake(waker)) {
      return (SignalPoll::Pending, None);
    }
    (SignalPoll::Pending, slot.waker.replace(waker.clone()))
  }

  /// Clears a cancelled waiter's waker iff it still matches `own`.
  pub fn clear_waker(&mut self, slot_idx: usize, gen_tag: u64, own: &Waker) -> Option<Waker> {
    let slot = self.slot_mut(slot_idx, gen_tag)?;
    if slot
      .waker
      .as_ref()
      .is_some_and(|existing| existing.will_wake(own))
    {
      slot.waker.take()
    } else {
      None
    }
  }
}

impl<E> Default for SignalTable<E> {
  fn default() -> Self {
    Self::new()
  }
}
