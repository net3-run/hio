//! Generation-tagged dense slot table shared by the readiness backends.
//!
//! A backend that keeps one entry per socket or descriptor needs three things:
//! an index small enough for a kernel user value, a generation that rejects a
//! stale event after the index was recycled, and an O(1) resolution from the
//! key back to the entry. [`GenSlab`] holds the entries densely, threads released
//! indices through the vacant entries themselves, and retires a slot whose
//! generation is exhausted instead of wrapping to a key a stale kernel event
//! could still carry.

use alloc::vec::Vec;
use core::mem::ManuallyDrop;

use crate::ready_key::{GEN_MAX, ReadyKey};

/// High bit of the state word, set while the entry is vacant or retired.
///
/// A valid generation never reaches this bit: [`GEN_MAX`] is one below it, so
/// an occupied entry carries bit 31 clear (`state == gen`), enabling a single
/// `(state ^ key.r#gen) | (state & VACANT_BIT) == 0` guard on hot lookups.
const VACANT_BIT: u32 = 1 << 31;

/// Link of the last vacant entry, and an empty free-list head.
///
/// A real index only reaches `u32::MAX` once the table holds 2^32 entries, so
/// the sentinel stays outside the practical slot range.
const FREE_NONE: u32 = u32::MAX;

/// One slot payload: a live value or the link to the next vacant slot.
///
/// The union shares the value storage with the free-list link, so a live entry
/// costs exactly one generation word beside its value. The live marker lives in
/// [`GenEntry::state`], never in the union, so no runtime tag is stored twice.
union SlotVal<T> {
  /// Value of a live entry.
  payload: ManuallyDrop<T>,
  /// Index of the next vacant slot, or [`FREE_NONE`].
  next_free: u32,
}

/// One dense slot: its value while live and the generation guarding its index.
struct GenEntry<T> {
  /// Live generation when [`VACANT_BIT`] is clear, or the next generation with
  /// [`VACANT_BIT`] set while vacant or retired.
  state: u32,
  /// Live value, or the free-list link while vacant.
  val: SlotVal<T>,
}

impl<T> GenEntry<T> {
  /// Generation of this entry, live or awaiting its next handout.
  #[inline]
  fn r#gen(&self) -> u32 {
    self.state & !VACANT_BIT
  }

  /// Whether this entry holds a live value.
  #[inline]
  fn is_occupied(&self) -> bool {
    self.state & VACANT_BIT == 0
  }

  /// Whether this slot is live and matches `key`'s generation.
  ///
  /// A live entry stores `state == key.r#gen` with `VACANT_BIT` clear, so a
  /// key carrying `VACANT_BIT` cannot alias a vacant slot and this check stays
  /// two independent compares.
  #[inline]
  fn matches_key(&self, key: ReadyKey) -> bool {
    key.r#gen & VACANT_BIT == 0 && self.state == key.r#gen
  }
}

/// Dense slot table that hands out generation-guarded [`ReadyKey`] handles.
///
/// The table appends slots in index order, so an index stays proportional to the
/// high-water entry count and the entries stay cache dense. A freed index returns
/// to the front of the free list with an advanced generation, which keeps lookup
/// O(1) and makes every older key miss. A slot handed out at [`GEN_MAX`] retires
/// on release rather than wrapping to a key a stale event could still name.
pub struct GenSlab<T> {
  /// Dense entries in index order.
  entry_li: Vec<GenEntry<T>>,
  /// Most recently released index, or [`FREE_NONE`].
  free_head: u32,
  /// Generation every newly appended entry starts from.
  r#gen: u32,
  /// Entries currently bound to a value.
  live_cnt: usize,
}

impl<T> GenSlab<T> {
  /// Creates an empty table whose first handout carries generation one.
  #[inline]
  pub const fn new() -> Self {
    Self::with_gen(1)
  }

  /// Creates an empty table whose newly appended entries carry `gen`.
  ///
  /// Zero is reserved for "no key", so a floor below one is raised to one. A
  /// floor above [`GEN_MAX`] is clamped, because the state word reserves its top
  /// bit for the vacant marker (`VACANT_BIT`, set when free and clear when live).
  #[inline]
  pub const fn with_gen(r#gen: u32) -> Self {
    Self {
      entry_li: Vec::new(),
      free_head: FREE_NONE,
      r#gen: if r#gen == 0 {
        1
      } else if r#gen > GEN_MAX {
        GEN_MAX
      } else {
        r#gen
      },
      live_cnt: 0,
    }
  }

  /// Creates an empty table that can hold `capacity` entries without growing.
  #[inline]
  pub fn with_capacity(capacity: usize) -> Self {
    Self {
      entry_li: Vec::with_capacity(capacity),
      free_head: FREE_NONE,
      r#gen: 1,
      live_cnt: 0,
    }
  }

  /// Binds `val` to a free slot and returns its generation-guarded key.
  ///
  /// # Panics
  /// Panics when the table already holds `u32::MAX + 1` (2^32) slots, because
  /// the index of the next slot no longer fits the `u32` key.
  #[inline]
  pub fn insert(&mut self, val: T) -> ReadyKey {
    let head = self.free_head;
    let (idx, r#gen) = if head == FREE_NONE {
      let idx = u32::try_from(self.entry_li.len()).expect("slot index overflows u32");
      let r#gen = self.r#gen;
      self.entry_li.push(GenEntry {
        state: r#gen,
        val: SlotVal {
          payload: ManuallyDrop::new(val),
        },
      });
      (idx, r#gen)
    } else {
      // SAFETY: `free_head` is only ever populated from indices pushed into `entry_li`.
      let entry = unsafe { self.entry_li.get_unchecked_mut(head as usize) };
      debug_assert!(!entry.is_occupied(), "a free slot holds no value");
      let r#gen = entry.r#gen();
      // SAFETY: a vacant entry holds the free-list link, never a live value.
      let next = unsafe { entry.val.next_free };
      self.free_head = next;
      entry.state = r#gen;
      entry.val = SlotVal {
        payload: ManuallyDrop::new(val),
      };
      (head, r#gen)
    };
    self.live_cnt += 1;
    ReadyKey::new(idx, r#gen)
  }

  /// Resolves `key` to the live entry it names.
  ///
  /// Returns `None` for a key of another generation, a key whose slot was
  /// retired, and an index outside the table.
  #[inline]
  pub fn get(&self, key: ReadyKey) -> Option<&T> {
    let entry = self.entry_li.get(key.idx as usize)?;
    if !entry.matches_key(key) {
      return None;
    }
    // SAFETY: the guard proved `entry` holds a live value.
    Some(unsafe { &entry.val.payload })
  }

  /// Resolves `key` to the mutable live entry it names.
  #[inline]
  pub fn get_mut(&mut self, key: ReadyKey) -> Option<&mut T> {
    let entry = self.entry_li.get_mut(key.idx as usize)?;
    if !entry.matches_key(key) {
      return None;
    }
    // SAFETY: the guard proved `entry` holds a live value, and
    // `&mut self` excludes every other borrow.
    Some(unsafe { &mut entry.val.payload })
  }

  /// Releases the entry named by `key` and returns its value.
  ///
  /// A stale, retired or foreign key yields `None` and changes nothing. A slot
  /// released at [`GEN_MAX`] retires, so its index is never handed out again.
  #[inline]
  pub fn remove(&mut self, key: ReadyKey) -> Option<T> {
    let head = self.free_head;
    let entry = self.entry_li.get_mut(key.idx as usize)?;
    if !entry.matches_key(key) {
      return None;
    }
    self.live_cnt -= 1;
    // SAFETY: the state guard proved `entry` holds a live value, and the
    // entry is vacated below, so the value is taken exactly once.
    let val = unsafe { ManuallyDrop::take(&mut entry.val.payload) };
    if key.r#gen < GEN_MAX {
      entry.state = (key.r#gen + 1) | VACANT_BIT;
      entry.val.next_free = head;
      self.free_head = key.idx;
    } else {
      // Exhausted: keep the index out of the free list so it never aliases a
      // stale key again.
      entry.state = key.r#gen | VACANT_BIT;
      entry.val.next_free = FREE_NONE;
    }
    Some(val)
  }

  /// Whether `key` names a live entry.
  #[inline]
  pub fn contains(&self, key: ReadyKey) -> bool {
    self.get(key).is_some()
  }

  /// Iterates the live entries together with the keys that name them.
  ///
  /// The order is the dense slot order, so a driver can walk its registrations
  /// without materializing a key list.
  #[inline]
  pub fn iter(&self) -> impl Iterator<Item = (ReadyKey, &T)> {
    self
      .entry_li
      .iter()
      .enumerate()
      .filter(|(_, entry)| entry.is_occupied())
      .map(|(idx, entry)| {
        (
          // `insert` panics past `u32::MAX` slots, so `idx` always fits
          // `u32`.
          ReadyKey::new(idx as u32, entry.r#gen()),
          // SAFETY: the occupied bit marks a live value.
          unsafe { &*entry.val.payload },
        )
      })
  }

  /// Mutable sibling of [`Self::iter`].
  #[inline]
  pub fn iter_mut(&mut self) -> impl Iterator<Item = (ReadyKey, &mut T)> {
    self
      .entry_li
      .iter_mut()
      .enumerate()
      .filter(|(_, entry)| entry.is_occupied())
      .map(|(idx, entry)| {
        let r#gen = entry.r#gen();
        (
          // `insert` panics past `u32::MAX` slots, so `idx` always fits
          // `u32`.
          ReadyKey::new(idx as u32, r#gen),
          // SAFETY: the occupied bit marks a live value, and `iter_mut`
          // borrows the whole table exclusively.
          unsafe { &mut *entry.val.payload },
        )
      })
  }

  /// Packs `key` into a word a driver can store in a kernel user value.
  ///
  /// Returns `None` on a target whose `usize` cannot hold the full 64-bit key,
  /// so the conversion never truncates the generation silently.
  #[inline]
  pub const fn to_usize(key: ReadyKey) -> Option<usize> {
    let raw = key.encode();
    if usize::BITS >= u64::BITS || raw <= usize::MAX as u64 {
      Some(raw as usize)
    } else {
      None
    }
  }

  /// Unpacks a key written by [`Self::to_usize`].
  #[inline]
  pub const fn from_usize(raw: usize) -> ReadyKey {
    ReadyKey::decode(raw as u64)
  }

  /// Entries currently bound to a value.
  #[inline]
  pub fn len(&self) -> usize {
    self.live_cnt
  }

  /// Whether the table holds no live entry.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.live_cnt == 0
  }

  /// Number of slots allocated so far, live, free or retired.
  #[inline]
  pub fn slot_cnt(&self) -> usize {
    self.entry_li.len()
  }

  /// Releases every entry, invalidating every key.
  ///
  /// The generation floor rises above every generation handed out before the
  /// call, so a slot appended after the reset can never resolve a stale key. A
  /// table that already reached [`GEN_MAX`] cannot raise the floor any further,
  /// so it keeps its slot array and advances each generation in place instead;
  /// an exhausted slot then retires rather than wrapping.
  pub fn reset(&mut self) {
    let max_gen = self.entry_li.iter().map(GenEntry::r#gen).max();
    if max_gen.is_none_or(|max_gen| max_gen < GEN_MAX) {
      self.drop_live();
      self.entry_li.clear();
      self.entry_li.shrink_to_fit();
      self.free_head = FREE_NONE;
      self.live_cnt = 0;
      // Raise the floor only after the values are gone, so a caught destructor
      // panic leaves the generation consistent with the surviving entries.
      self.r#gen = max_gen.map_or(self.r#gen, |max_gen| self.r#gen.max(max_gen + 1));
      return;
    }
    self.live_cnt = 0;
    // Reset the head before the walk, so a caught destructor panic leaves the
    // free list holding only entries this pass actually relinked.
    self.free_head = FREE_NONE;
    for (idx, entry) in self.entry_li.iter_mut().enumerate() {
      let r#gen = entry.r#gen();
      if entry.is_occupied() {
        // Set vacant before running the destructor, so a panicking drop
        // can never release the same value twice.
        entry.state = r#gen | VACANT_BIT;
        // SAFETY: the entry was live before setting `VACANT_BIT`.
        unsafe { ManuallyDrop::drop(&mut entry.val.payload) };
      }
      if r#gen < GEN_MAX {
        entry.state = (r#gen + 1) | VACANT_BIT;
        entry.val.next_free = self.free_head;
        self.free_head = idx as u32;
      } else {
        // Exhausted: retire the index instead of handing it out again.
        entry.state = r#gen | VACANT_BIT;
        entry.val.next_free = FREE_NONE;
      }
    }
  }

  /// Drops every live value, leaving each entry vacant at its generation.
  fn drop_live(&mut self) {
    for entry in &mut self.entry_li {
      if entry.is_occupied() {
        // Set vacant first, so a panicking destructor cannot make the
        // value observable for a second drop.
        entry.state |= VACANT_BIT;
        // SAFETY: the entry was live before setting `VACANT_BIT`.
        unsafe { ManuallyDrop::drop(&mut entry.val.payload) };
      }
    }
  }
}

impl<T> Drop for GenSlab<T> {
  fn drop(&mut self) {
    // `SlotVal::val` is a `ManuallyDrop`, so the vector alone would leak every
    // live value.
    self.drop_live();
  }
}

impl<T> Default for GenSlab<T> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
