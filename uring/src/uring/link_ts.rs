//! Deadline timespec table behind the linked-timeout entries.
//!
//! A linked `IORING_OP_LINK_TIMEOUT` entry names its timespec by address, so the
//! driver owns every timespec until the kernel reports the entry back; a future
//! that is dropped or cancelled then never frees memory the kernel still polls.
//! Each slot is named by a tag above [`UDATA_LINK_BASE`], which lets the
//! completion pass resolve one back to its slot in constant time.
//!
//! An expiry is reported on the deadline entry (`-ETIME`) while the request it
//! cancelled completes separately (`-ECANCELED`), so the table records the
//! expiry as a pending tag. That tag keeps its slot reserved until the request
//! consumes the record: handing the tag to a new deadline earlier would let the
//! stale record relabel an unrelated cancellation as a timeout.
//!
//! A tag names a slot index, which a later allocation reuses, so every slot also
//! carries a generation. A request future that outlives its slot keeps the
//! generation it was handed and every call it makes names the full [`LinkTag`];
//! once the slot belongs to a newer allocation, its stale tag, expiry lookup and
//! abandonment all become no-ops instead of disturbing the new owner.
//!
//! A request future that is dropped before its completion leaves no consumer for
//! that report, so it hands the tag back through [`LinkTs::abandon`]: a record
//! that already landed is consumed there, and the completion of a deadline still
//! in the kernel releases the slot instead of recording an expiry.

use core::time::Duration;

use crate::{uring::abi, wake::UDATA_LINK_BASE};

/// One reservation of a deadline slot.
///
/// `tag` names the slot index and travels back in the kernel completion, while
/// `r#gen` identifies the allocation that owns the slot. A future holds the pair
/// for the whole life of its request, so a slot that returned to the free list
/// and was handed out again cannot be mistaken for the one the future still
/// believes it owns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LinkTag {
  /// Slot tag above [`UDATA_LINK_BASE`] reported back in the completion.
  pub(crate) tag: u64,
  /// Generation of the allocation that owns the slot.
  pub(crate) r#gen: u64,
}

/// Deadline slots handed to linked timeout entries, plus their bookkeeping.
pub(crate) struct LinkTs {
  /// Preallocated timespecs the kernel may hold an address of.
  slot_li: Vec<abi::KernelTimespec>,
  /// Whether one slot is handed to the kernel or reserved by a pending record.
  used_li: Vec<bool>,
  /// Generation of the allocation owning each slot, indexed by tag offset.
  ///
  /// Zero while no allocation used the slot yet; every hand-out steps it so a
  /// released tag never matches the generation its previous owner holds.
  gen_li: Vec<u64>,
  /// Unused slots of the preallocated table.
  free_li: Vec<u32>,
  /// Deadlines above the preallocated table, boxed so the address the kernel
  /// holds stays stable while the table itself grows.
  extra_li: Vec<Option<Box<abi::KernelTimespec>>>,
  /// Unused overflow slots.
  extra_free_li: Vec<u32>,
  /// Reservations whose expiry awaits the request they cancelled.
  fired_li: Vec<LinkTag>,
  /// Reservations whose request future is gone while the kernel still owes the
  /// deadline entry.
  ///
  /// The completion of such a tag releases the slot directly, because no request
  /// is left to read an expiry record.
  abandoned_li: Vec<LinkTag>,
}

impl LinkTs {
  /// Sizes the preallocated table to the submission depth.
  pub(crate) fn new(cap: usize) -> Self {
    Self {
      slot_li: vec![abi::KernelTimespec::default(); cap],
      used_li: vec![false; cap],
      gen_li: vec![0; cap],
      free_li: (0..cap as u32).rev().collect(),
      extra_li: Vec::new(),
      extra_free_li: Vec::new(),
      fired_li: Vec::new(),
      abandoned_li: Vec::new(),
    }
  }

  /// Reserves one deadline and reports its tag and timespec address.
  ///
  /// A slot only leaves the table through [`Self::take_fired`] while an expiry
  /// record names its tag, so a handed-out tag never carries an old record.
  pub(crate) fn alloc(&mut self, dur: Duration) -> (LinkTag, u64) {
    let ts = abi::KernelTimespec {
      // A relative deadline may exceed the signed kernel field; clamp instead
      // of wrapping into a negative (and therefore invalid) value.
      tv_sec: dur.as_secs().min(i64::MAX as u64) as i64,
      tv_nsec: i64::from(dur.subsec_nanos()),
    };
    if let Some(idx) = self.free_li.pop() {
      self.slot_li[idx as usize] = ts;
      self.used_li[idx as usize] = true;
      let gen_no = self.bump_gen(idx as usize);
      let tag = UDATA_LINK_BASE + u64::from(idx);
      let addr = (&raw const self.slot_li[idx as usize]).addr() as u64;
      return (LinkTag { tag, r#gen: gen_no }, addr);
    }
    let fixed_cap = self.slot_li.len();
    let idx = match self.extra_free_li.pop() {
      Some(idx) => {
        self.extra_li[idx as usize] = Some(Box::new(ts));
        idx
      }
      None => {
        self.extra_li.push(Some(Box::new(ts)));
        (self.extra_li.len() - 1) as u32
      }
    };
    // The overflow table grows past the preallocated slots, so the generation
    // table grows with it.
    let off = fixed_cap + idx as usize;
    if self.gen_li.len() <= off {
      self.gen_li.resize(off + 1, 0);
    }
    let gen_no = self.bump_gen(off);
    let addr = self.extra_li[idx as usize]
      .as_deref()
      .map_or(0, |slot| (&raw const *slot).addr() as u64);
    let tag = UDATA_LINK_BASE + (fixed_cap + idx as usize) as u64;
    (LinkTag { tag, r#gen: gen_no }, addr)
  }

  /// Releases a deadline that never reached the kernel.
  ///
  /// The caller has just taken the tag from [`Self::alloc`] and the ring
  /// rejected the entry, so no other allocation can have reused the slot in
  /// between and this release needs no generation check. Every call that can
  /// race with a new owner goes through [`Self::abandon`] or
  /// [`Self::take_fired`] and carries the generation instead.
  pub(crate) fn release_unarmed(&mut self, tag: u64) {
    let Some((idx, overflow)) = self.locate(tag) else {
      return;
    };
    self.release_at(idx, overflow);
  }

  /// Marks the deadline of `tag` as unowned by any request.
  ///
  /// The requesting future was dropped, so nothing will ever call
  /// [`Self::take_fired`] for this tag. A record the kernel already reported is
  /// consumed here; otherwise the tag is remembered and [`Self::complete`]
  /// releases the slot when the entry lands, instead of recording an expiry no
  /// request would read. A reservation that already lost its slot to a newer
  /// allocation (its generation no longer matches) needs nothing: the slot is
  /// not this future's to mark or release.
  pub(crate) fn abandon(&mut self, tag: u64, gen_no: u64) {
    if self.live_gen(tag) != Some(gen_no) {
      return;
    }
    let key = LinkTag { tag, r#gen: gen_no };
    if let Some(pos) = self.fired_li.iter().position(|cur| *cur == key) {
      // The kernel reported the expiry before the future was dropped, and that
      // record is what still reserves the slot.
      self.fired_li.swap_remove(pos);
      self.release(key);
      return;
    }
    if !self.abandoned_li.contains(&key) {
      self.abandoned_li.push(key);
    }
  }

  /// Handles the completion of the deadline entry named by `tag`.
  ///
  /// The completion carries only the tag, so the generation is read from the
  /// slot: an armed deadline keeps its slot reserved until this report, which
  /// means the slot still belongs to the allocation that armed the entry.
  ///
  /// An expired entry keeps its reservation pending so the request can report a
  /// timeout; every other result releases the slot at once, because the request
  /// was not cancelled by this deadline. A reservation whose request is already
  /// gone is released instead of recorded, so an abandoned deadline cannot hold
  /// its slot or grow the record list.
  pub(crate) fn complete(&mut self, tag: u64, expired: bool) {
    let Some(gen_no) = self.live_gen(tag) else {
      return;
    };
    let key = LinkTag { tag, r#gen: gen_no };
    if let Some(pos) = self.abandoned_li.iter().position(|cur| *cur == key) {
      self.abandoned_li.swap_remove(pos);
      self.release(key);
      return;
    }
    if expired {
      self.fired_li.push(key);
      return;
    }
    self.release(key);
  }

  /// Consumes the expiry record of the reservation named by `tag` and `gen_no`,
  /// reporting whether it fired.
  #[must_use]
  pub(crate) fn take_fired(&mut self, tag: u64, gen_no: u64) -> bool {
    let key = LinkTag { tag, r#gen: gen_no };
    let Some(pos) = self.fired_li.iter().position(|cur| *cur == key) else {
      return false;
    };
    self.fired_li.swap_remove(pos);
    // The slot stayed reserved while the record was pending, so this is what
    // makes the tag reusable again.
    self.release(key);
    true
  }

  /// Steps the generation of the slot at tag offset `off` and returns it.
  fn bump_gen(&mut self, off: usize) -> u64 {
    let gen_no = &mut self.gen_li[off];
    *gen_no += 1;
    *gen_no
  }

  /// Generation of the allocation that currently owns the slot named by `tag`.
  ///
  /// Returns `None` when `tag` names a free slot or no slot at all, which makes
  /// a stale reservation a no-op.
  fn live_gen(&self, tag: u64) -> Option<u64> {
    let (idx, overflow) = self.locate(tag)?;
    let live = if overflow {
      self.extra_li.get(idx as usize).is_some_and(Option::is_some)
    } else {
      self.used_li.get(idx as usize).copied().unwrap_or(false)
    };
    if !live {
      return None;
    }
    let off = if overflow {
      self.slot_li.len() + idx as usize
    } else {
      idx as usize
    };
    self.gen_li.get(off).copied()
  }

  /// Resolves `tag` to its slot index and reports whether it lives in the
  /// overflow table.
  fn locate(&self, tag: u64) -> Option<(u32, bool)> {
    let off = tag.checked_sub(UDATA_LINK_BASE)?;
    let idx = u32::try_from(off).ok()?;
    let fixed_cap = self.slot_li.len() as u32;
    match idx.checked_sub(fixed_cap) {
      Some(overflow_idx) => Some((overflow_idx, true)),
      None => Some((idx, false)),
    }
  }

  /// Returns the slot named by `key` to its free list.
  ///
  /// A key whose generation no longer owns the slot refers to an index a newer
  /// allocation has since taken, so it releases nothing.
  fn release(&mut self, key: LinkTag) {
    if self.live_gen(key.tag) != Some(key.r#gen) {
      return;
    }
    if let Some((idx, overflow)) = self.locate(key.tag) {
      self.release_at(idx, overflow);
    }
  }

  /// Frees the slot at `(idx, overflow)` unconditionally.
  fn release_at(&mut self, idx: u32, overflow: bool) {
    if overflow {
      if let Some(slot) = self.extra_li.get_mut(idx as usize)
        && slot.take().is_some()
      {
        self.extra_free_li.push(idx);
      }
      return;
    }
    if let Some(used) = self.used_li.get_mut(idx as usize)
      && *used
    {
      *used = false;
      self.free_li.push(idx);
    }
  }
}

#[cfg(test)]
#[path = "../../tests/unit/link_ts.rs"]
mod test;
