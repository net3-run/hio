//! Per-id event queue shared by the mount, console and directory watch drivers.
//!
//! Each driver used to keep its own `Vec<(u64, Event)>` plus a parallel
//! `Vec<(u64, Waker)>`, so latching one event and waking one waiter both cost a
//! full scan. This module keeps one dense [`GenSlab`] slot per id instead: the
//! slot owns its latched events and its single parked waker, so latching,
//! draining and waking all resolve in O(1).
//!
//! Two id namespaces share the table:
//!
//! * A driver that mints the id itself calls [`EventQueue::open`], which names
//!   the slot by its packed [`ReadyKey`]. The id therefore decodes straight back
//!   to the slot key and every lookup is constant time.
//! * A console handle is supplied by the board, so it cannot be chosen by the
//!   queue. Those ids live in a small `(handle, key)` side table, and resolving
//!   one is a linear scan of that table. The table length is the number of
//!   distinct consoles a board exposes, which is tiny; the per-slot queue,
//!   waker and drain operations stay O(1), and the queue never allocates a slot
//!   per event.

use alloc::{collections::VecDeque, vec::Vec};
use core::{mem, task::Waker};

use hio_slab::{GenSlab, ReadyKey};

/// One event queue slot: the externally visible id, its latched events and the
/// single task that waits on it.
struct EventSlot<E> {
  /// Id the slot answers to.
  id: u64,
  /// Latched events in arrival order.
  queue: VecDeque<E>,
  /// Waker parked by the most recent pending poll.
  waker: Option<Waker>,
  /// Set while a collapse bound replaced the queue with its overflow record;
  /// cleared when the caller drains the slot.
  collapsed: bool,
}

/// Dense per-id event and waiter table.
pub(crate) struct EventQueue<E> {
  /// Live slots, keyed by a generation-guarded handle.
  slot_li: GenSlab<EventSlot<E>>,
  /// Board-supplied id to slot key for ids the queue did not mint itself.
  handle_li: Vec<(u64, ReadyKey)>,
}

impl<E> EventQueue<E> {
  /// Creates an empty queue.
  pub(crate) const fn new() -> Self {
    Self {
      slot_li: GenSlab::new(),
      handle_li: Vec::new(),
    }
  }

  /// Opens a slot and returns the id that names it.
  ///
  /// The id is the packed slab key, so the push methods,
  /// [`EventQueue::drain`] and the waker methods resolve it in O(1).
  #[cfg(feature = "watch")]
  pub(crate) fn open(&mut self) -> u64 {
    let key = self.slot_li.insert(EventSlot {
      id: 0,
      queue: VecDeque::new(),
      waker: None,
      collapsed: false,
    });
    let id = key.encode();
    if let Some(slot) = self.slot_li.get_mut(key) {
      slot.id = id;
    }
    id
  }

  /// Releases `id`, returning its latched events and parked waker so the caller
  /// drops them after the state borrow ends.
  #[cfg(feature = "watch")]
  pub(crate) fn close(&mut self, id: u64) -> (Vec<E>, Option<Waker>) {
    let Some(key) = self.key_of(id) else {
      return (Vec::new(), None);
    };
    if let Some(pos) = self.handle_li.iter().position(|(handle, _)| *handle == id) {
      self.handle_li.swap_remove(pos);
    }
    let Some(slot) = self.slot_li.remove(key) else {
      return (Vec::new(), None);
    };
    (slot.queue.into(), slot.waker)
  }

  /// Latches `event` on `id` without a bound and takes the parked waker.
  ///
  /// Returns the waker to raise and the events displaced by the bound, so the
  /// caller drops both after the state borrow ends.
  #[cfg(feature = "watch")]
  #[inline]
  pub(crate) fn push(&mut self, id: u64, event: E) -> (Option<Waker>, Vec<E>)
  where
    E: Clone,
  {
    self.push_with(id, event, None, None)
  }

  /// Latches `event` on `id`, dropping the oldest event once the slot already
  /// holds `max`, and takes the parked waker.
  #[cfg(feature = "tty")]
  #[inline]
  pub(crate) fn push_drop_oldest(
    &mut self,
    id: u64,
    event: E,
    max: usize,
  ) -> (Option<Waker>, Vec<E>)
  where
    E: Clone,
  {
    self.push_with(id, event, Some(max), None)
  }

  /// Latches `event` on `id`, replacing every latched event with `record` once
  /// the slot holds `max`, and takes the parked waker.
  ///
  /// A slot that already collapsed ignores later pushes until it is drained.
  #[cfg(feature = "watch")]
  pub(crate) fn push_collapse(
    &mut self,
    id: u64,
    event: E,
    max: usize,
    record: &E,
  ) -> (Option<Waker>, Vec<E>)
  where
    E: Clone,
  {
    self.push_with(id, event, Some(max), Some(record))
  }

  /// Shared push path: `max` is `None` for an unbounded slot, and `record`
  /// selects the collapse reaction over dropping the oldest event.
  fn push_with(
    &mut self,
    id: u64,
    event: E,
    max: Option<usize>,
    record: Option<&E>,
  ) -> (Option<Waker>, Vec<E>)
  where
    E: Clone,
  {
    let key = self.key_of_or_open(id);
    let mut displaced = Vec::new();
    let Some(slot) = self.slot_li.get_mut(key) else {
      return (None, Vec::new());
    };
    Self::latch(slot, event, max, record, &mut displaced);
    (slot.waker.take(), displaced)
  }

  /// Moves every event latched for `id` into `out_li` and reports how many were
  /// moved.
  pub(crate) fn drain(&mut self, id: u64, out_li: &mut Vec<E>) -> usize {
    let Some(key) = self.key_of(id) else {
      return 0;
    };
    let Some(slot) = self.slot_li.get_mut(key) else {
      return 0;
    };
    let cnt = slot.queue.len();
    out_li.extend(slot.queue.drain(..));
    slot.collapsed = false;
    cnt
  }

  /// Parks `waker` for `id` and returns the waker it replaced.
  ///
  /// The replaced waker leaves the borrow with its caller, because waking or
  /// dropping a waker may re-enter the driver.
  pub(crate) fn set_waker(&mut self, id: u64, waker: &Waker) -> Option<Waker> {
    let key = self.key_of_or_open(id);
    let slot = self.slot_li.get_mut(key)?;
    match slot.waker.as_mut() {
      Some(own) if own.will_wake(waker) => None,
      Some(own) => Some(mem::replace(own, waker.clone())),
      None => {
        slot.waker = Some(waker.clone());
        None
      }
    }
  }

  /// Removes the waker `own` of `id` and hands it back to the caller.
  pub(crate) fn clear_waker(&mut self, id: u64, own: &Waker) -> Option<Waker> {
    let key = self.key_of(id)?;
    let slot = self.slot_li.get_mut(key)?;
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

  /// Takes the waker parked on `id`, leaving the slot armed.
  pub(crate) fn take_waker(&mut self, id: u64) -> Option<Waker> {
    let key = self.key_of(id)?;
    self.slot_li.get_mut(key)?.waker.take()
  }

  /// Whether `id` already collapsed into its overflow record.
  ///
  /// A collapsed slot keeps only that record until it is drained, so the caller
  /// must not grow it again.
  #[cfg(feature = "watch")]
  pub(crate) fn has_overflow(&self, id: u64) -> bool {
    self
      .key_of(id)
      .and_then(|key| self.slot_li.get(key))
      .is_some_and(|slot| slot.collapsed)
  }

  /// Applies one push under the requested bound, moving displaced events into
  /// `out_li`.
  fn latch(
    slot: &mut EventSlot<E>,
    event: E,
    max: Option<usize>,
    record: Option<&E>,
    out_li: &mut Vec<E>,
  ) where
    E: Clone,
  {
    let Some(max) = max else {
      slot.queue.push_back(event);
      return;
    };
    let Some(record) = record else {
      if slot.queue.len() >= max
        && let Some(old) = slot.queue.pop_front()
      {
        out_li.push(old);
      }
      slot.queue.push_back(event);
      return;
    };
    if slot.collapsed {
      // A drained slot clears the flag, so only a caller that skipped the
      // `has_overflow` check reaches this path; hand the event back for a drop
      // outside the borrow.
      out_li.push(event);
      return;
    }
    if slot.queue.len() >= max {
      out_li.extend(slot.queue.drain(..));
      slot.queue.push_back(record.clone());
      slot.collapsed = true;
    } else {
      slot.queue.push_back(event);
    }
  }

  /// Resolves the live slot `id` names, or `None` when it was closed.
  fn key_of(&self, id: u64) -> Option<ReadyKey> {
    let key = ReadyKey::decode(id);
    if self.slot_li.get(key).is_some_and(|slot| slot.id == id) {
      return Some(key);
    }
    self
      .handle_li
      .iter()
      .find_map(|(handle, key)| (*handle == id).then_some(*key))
  }

  /// Resolves `id`, opening a side-table slot for a board handle seen for the
  /// first time.
  fn key_of_or_open(&mut self, id: u64) -> ReadyKey {
    if let Some(key) = self.key_of(id) {
      return key;
    }
    let key = self.slot_li.insert(EventSlot {
      id,
      queue: VecDeque::new(),
      waker: None,
      collapsed: false,
    });
    self.handle_li.push((id, key));
    key
  }
}
