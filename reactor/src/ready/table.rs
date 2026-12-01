//! Generation-checked slot table mapping kernel user values to sockets.

use std::{
  rc::{Rc, Weak},
  task::Waker,
};

use hio_slab::{GEN_MAX, READY_PER_SEG, ReadyKey};

use super::sock::SockReady;

/// One generation-guarded slot of the per-socket readiness table.
pub(super) struct SockSlot {
  /// Generation of the live key, or zero while the slot is free.
  key_gen: u32,
  /// Generation the next handout at this index returns.
  next_gen: u32,
  /// Socket that owns the slot while it is live.
  ready: Weak<SockReady>,
}

impl SockSlot {
  /// A free slot whose next handout carries `next_gen`.
  const fn new(next_gen: u32) -> Self {
    Self {
      key_gen: 0,
      next_gen,
      ready: Weak::new(),
    }
  }
}

/// One segment of the readiness table, matching [`READY_PER_SEG`].
#[derive(Clone, Copy)]
struct ReadySeg {
  /// Slots of the segment currently live.
  live: u16,
  /// Whether the segment counts toward [`SockReadyTable::live_seg_cnt`].
  open: bool,
}

/// Generation-checked map from a kernel user value to one socket's readiness.
///
/// The hot paths never consult this table: each socket owns its [`SockReady`]
/// directly. Only event dispatch, adoption and release touch the slots, and
/// each slot keeps a weak handle so a socket dropped without a release cannot
/// keep its state alive.
pub struct SockReadyTable {
  /// Slots of every open segment, in index order.
  pub(super) slot_li: Vec<SockSlot>,
  /// Open accounting of every segment.
  seg_li: Vec<ReadySeg>,
  /// Indices of the slots a registration may claim.
  pub(super) free_li: Vec<u32>,
  /// Slots currently bound to a live socket.
  live_cnt: usize,
  /// Segments currently open, including fully free ones not yet reclaimed.
  live_seg_cnt: usize,
  /// Open segments that hold no live slot, which the idle pass may close.
  idle_seg_cnt: usize,
  /// Generation every newly opened segment starts from.
  ///
  /// A closed trailing segment takes its slots and free indices away; a later
  /// segment opened at the same array position must hand out keys above every
  /// generation the removed slots ever carried, so a stale kernel event cannot
  /// resolve to a recycled slot.
  gen_floor: u32,
}

impl SockReadyTable {
  /// Empty table that opens its first segment on demand.
  #[inline]
  pub fn new() -> Self {
    Self {
      slot_li: Vec::new(),
      seg_li: Vec::new(),
      free_li: Vec::new(),
      live_cnt: 0,
      live_seg_cnt: 0,
      idle_seg_cnt: 0,
      gen_floor: 1,
    }
  }

  /// Hands out one slot and binds it to `ready`.
  pub fn register(&mut self, ready: Weak<SockReady>) -> ReadyKey {
    let idx = match self.free_li.pop() {
      Some(idx) => idx,
      None => self.open_seg(),
    };
    let seg_idx = idx as usize / READY_PER_SEG;
    let seg = &mut self.seg_li[seg_idx];
    if !seg.open {
      seg.open = true;
      self.live_seg_cnt += 1;
    } else if seg.live == 0 {
      // A fully free segment kept open by the last idle pass receives its
      // first live slot again, so it stops being reclaimable.
      self.idle_seg_cnt -= 1;
    }
    seg.live += 1;
    let slot = &mut self.slot_li[idx as usize];
    let key = ReadyKey::new(idx, slot.next_gen);
    slot.key_gen = key.r#gen;
    // A slot handed out at the last generation is retired on release instead
    // of wrapping back to a key a stale kernel event could still carry.
    if slot.next_gen < GEN_MAX {
      slot.next_gen += 1;
    }
    slot.ready = ready;
    self.live_cnt += 1;
    key
  }

  /// Opens one segment and returns its first slot index.
  fn open_seg(&mut self) -> u32 {
    let base = self.slot_li.len() as u32;
    debug_assert_eq!(
      (base as usize) / READY_PER_SEG,
      self.seg_li.len(),
      "slots must grow in whole segments"
    );
    self
      .slot_li
      .extend((0..READY_PER_SEG).map(|_| SockSlot::new(self.gen_floor)));
    self.seg_li.push(ReadySeg {
      live: 0,
      open: false,
    });
    // `base` is handed back as the new slot, so it must never enter the claim
    // list: pushing the whole range would leave `base` on top, and the next
    // registration would pop it and overwrite this very slot. Push the rest in
    // reverse so the lowest remaining index leaves the list first.
    self
      .free_li
      .extend(((base + 1)..base + READY_PER_SEG as u32).rev());
    base
  }

  /// Releases the live slot named by `key`.
  pub fn unregister(&mut self, key: ReadyKey) -> bool {
    let Some(slot) = self.slot_li.get_mut(key.idx as usize) else {
      return false;
    };
    if slot.key_gen == 0 || slot.key_gen != key.r#gen {
      return false;
    }
    slot.key_gen = 0;
    slot.ready = Weak::new();
    self.live_cnt -= 1;
    let seg = &mut self.seg_li[key.idx as usize / READY_PER_SEG];
    seg.live -= 1;
    if seg.open && seg.live == 0 {
      self.idle_seg_cnt += 1;
    }
    if key.r#gen < GEN_MAX {
      self.free_li.push(key.idx);
    }
    true
  }

  /// Upgrades the live slot named by `key`.
  #[inline]
  pub fn lookup(&self, key: ReadyKey) -> Option<Rc<SockReady>> {
    if key.r#gen == 0 {
      return None;
    }
    let slot = self.slot_li.get(key.idx as usize)?;
    if slot.key_gen != key.r#gen {
      return None;
    }
    slot.ready.upgrade()
  }

  /// Marks every live socket closed and moves the wakers of parked waiters into
  /// `out`.
  ///
  /// The owning loop calls this while it is being destroyed: nothing can arm or
  /// deliver kernel readiness after that, so a residual handle must report
  /// `EBADF` on its next poll instead of parking forever on a dead owner.
  pub fn close_all(&mut self, out: &mut Vec<Waker>) {
    for slot in &self.slot_li {
      if slot.key_gen == 0 {
        continue;
      }
      if let Some(ready) = slot.ready.upgrade() {
        ready.mark_closed(out);
      }
    }
  }

  /// Drops fully free segments and reports how many closed.
  ///
  /// A segment whose slots used every generation can never hand out a fresh key
  /// again, so it is retired: once its last live slot is released the segment
  /// closes and a trailing one leaves the table. Its slot indices are not
  /// returned to `free_li`, because a key at `GEN_MAX` must never be handed out
  /// a second time while a stale kernel event could still carry it. Reaching
  /// that point takes `GEN_MAX` reuses of one index, and only that index is
  /// lost, so the table's usable capacity is bounded by one slot per
  /// `GEN_MAX` registrations at the same position.
  pub fn reclaim_idle(&mut self) -> usize {
    let mut keep_seg = 0;
    let mut closed_cnt = 0;
    for (seg_idx, seg) in self.seg_li.iter_mut().enumerate() {
      if seg.open && seg.live == 0 {
        let slot_base = seg_idx * READY_PER_SEG;
        let mut seg_gen = 0;
        for slot in &self.slot_li[slot_base..slot_base + READY_PER_SEG] {
          seg_gen = seg_gen.max(slot.next_gen);
        }
        // A segment whose generations are exhausted cannot seed a fresh floor,
        // so the floor keeps the highest floor a still-usable segment reported.
        if seg_gen < GEN_MAX {
          self.gen_floor = self.gen_floor.max(seg_gen);
        }
        seg.open = false;
        self.live_seg_cnt -= 1;
        self.idle_seg_cnt -= 1;
        closed_cnt += 1;
      }
      if seg.open {
        keep_seg = seg_idx + 1;
      }
    }
    // A closed trailing segment leaves the slot array, and its free indices
    // leave the claim list with it.
    if keep_seg < self.seg_li.len() {
      self.seg_li.truncate(keep_seg);
      self.slot_li.truncate(keep_seg * READY_PER_SEG);
      let slot_cap = (keep_seg * READY_PER_SEG) as u32;
      self.free_li.retain(|&idx| idx < slot_cap);
    }
    closed_cnt
  }

  /// Slots currently bound to a live socket.
  #[inline]
  pub fn live_cnt(&self) -> usize {
    self.live_cnt
  }

  /// Segments currently open.
  #[inline]
  pub fn live_seg_cnt(&self) -> usize {
    self.live_seg_cnt
  }

  /// Whether an open segment holds no live slot.
  #[inline]
  pub fn has_idle_seg(&self) -> bool {
    self.idle_seg_cnt > 0
  }
}

impl Default for SockReadyTable {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}
