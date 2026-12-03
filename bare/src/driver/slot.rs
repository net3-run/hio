//! Paged slot table and the per-slot device result buffer.

use alloc::{boxed::Box, vec::Vec};
#[cfg(feature = "fs")]
use core::cell::UnsafeCell;
#[cfg(feature = "fs")]
use core::mem::MaybeUninit;
#[cfg(feature = "fs")]
use core::ptr::NonNull;
use core::{
  any::Any,
  task::{Poll, Waker},
};

use hio_slab::{CompleteAction, InFlightSlot, PagedSlab, SlotKey, SlotState};
use hio_trait::IoResult;

use super::item::BARE_CTRL_KEY;
#[cfg(feature = "fs")]
use super::item::BARE_OUT_BYTE;
use crate::error::BareError;

/// Result buffer a device writes through the descriptor.
///
/// The buffer lives in its own leaked heap allocation with an explicit
/// alignment and an [`UnsafeCell`] inside, so the table keeps only a raw pointer
/// to it and the device owns the bytes. No `&[MaybeUninit<u8>]` over the
/// device's write target is ever created.
#[cfg(feature = "fs")]
#[repr(align(16))]
pub(super) struct BareOutBuf(UnsafeCell<[MaybeUninit<u8>; BARE_OUT_BYTE]>);

#[cfg(feature = "fs")]
impl BareOutBuf {
  fn new() -> Self {
    Self(UnsafeCell::new([MaybeUninit::uninit(); BARE_OUT_BYTE]))
  }

  /// Raw pointer to the result cell the device writes.
  ///
  /// # Safety
  ///
  /// `out` must address a live buffer.
  ///
  /// [`UnsafeCell::get`] yields a pointer over the interior-mutable cell, so no
  /// intermediate shared or exclusive reference over the device-owned bytes is
  /// created while a descriptor is in flight.
  #[inline]
  pub(super) unsafe fn head(out: *mut Self) -> *mut [MaybeUninit<u8>; BARE_OUT_BYTE] {
    // SAFETY: the caller guarantees `out` addresses a live buffer, and only the
    // address of the interior-mutable cell is formed.
    unsafe { (*out).0.get() }
  }
}

/// Outcome of matching one completion against the slot table.
pub(super) enum BareMatch {
  /// The completion armed the slot and optionally retired a waker.
  Done(Option<Waker>),
  /// The slot already held a completion.
  Duplicate,
  /// No live slot owns the key.
  Stale,
  /// The completion freed an orphan left by a cancelled future.
  Orphaned,
}

/// Device slot table built on [`PagedSlab`].
///
/// `PagedSlab` owns the 64-byte in-flight slots, their generations and the
/// reclaimable 4KB pages; this table only tracks the requested capacity and the
/// result buffer every slot index hands to the device.
pub(super) struct BareSlotTable {
  slab: PagedSlab,
  /// Result buffer of every slot index ever handed out.
  #[cfg(feature = "fs")]
  out_li: Vec<Option<NonNull<BareOutBuf>>>,
  cap: usize,
}

impl BareSlotTable {
  pub(super) fn with_cap(cap: usize) -> Self {
    Self {
      slab: PagedSlab::new(),
      #[cfg(feature = "fs")]
      out_li: Vec::new(),
      cap,
    }
  }

  /// Returns the result buffer of `idx`, allocating it on first use.
  ///
  /// The buffer is leaked on purpose: its address reaches the device and must
  /// stay fixed while the slot is in flight. [`Drop for BareSlotTable`] rebuilds
  /// every leaked `Box` exactly once.
  #[cfg(feature = "fs")]
  pub(super) fn ensure_out(&mut self, idx: u32) -> NonNull<BareOutBuf> {
    let idx = idx as usize;
    if self.out_li.len() <= idx {
      self.out_li.resize(idx + 1, None);
    }
    match self.out_li[idx] {
      Some(out) => out,
      None => {
        let out = NonNull::from(Box::leak(Box::new(BareOutBuf::new())));
        self.out_li[idx] = Some(out);
        out
      }
    }
  }

  pub(super) fn alloc(&mut self) -> IoResult<u64> {
    if self.slab.live_slot_cnt() >= self.cap {
      return Err(BareError::SlotExhausted.into());
    }
    let key = self.slab.alloc(0, 0);
    Ok(key.encode())
  }

  fn get_mut(&mut self, key: u64) -> Option<&mut InFlightSlot> {
    self.slab.get_checked_mut(SlotKey::decode(key))
  }

  pub(super) fn out_addr(&self, key: u64) -> u64 {
    #[cfg(feature = "fs")]
    {
      let slot_key = SlotKey::decode(key);
      if self.slab.get_checked(slot_key).is_none() {
        BARE_CTRL_KEY
      } else {
        self
          .out_li
          .get(slot_key.idx as usize)
          .and_then(|out| *out)
          .map_or(BARE_CTRL_KEY, |out| out.as_ptr() as u64)
      }
    }
    #[cfg(not(feature = "fs"))]
    {
      // The network and watch slices stage descriptors without a result
      // record, so the descriptor carries no output buffer.
      let _ = key;
      BARE_CTRL_KEY
    }
  }

  /// Raw pointer to the result cell of the live slot behind `key`.
  #[cfg(feature = "fs")]
  pub(super) fn out_head(&self, key: u64) -> Option<*mut [MaybeUninit<u8>; BARE_OUT_BYTE]> {
    let slot_key = SlotKey::decode(key);
    self.slab.get_checked(slot_key)?;
    let out = self
      .out_li
      .get(slot_key.idx as usize)
      .and_then(|out| *out)?;
    // SAFETY: `out` came from `ensure_out`, is leaked until the table drops, and
    // the key resolved to a live slot.
    Some(unsafe { BareOutBuf::head(out.as_ptr()) })
  }

  /// Matches one completion against a live slot.
  pub(super) fn complete(&mut self, key: u64, res: i32, flag: u32) -> BareMatch {
    let slot_key = SlotKey::decode(key);
    let Some(slot) = self.slab.get_checked_mut(slot_key) else {
      return BareMatch::Stale;
    };
    if slot.state() == SlotState::Completed {
      return BareMatch::Duplicate;
    }
    let action = slot.complete(res, flag, false);
    match action {
      CompleteAction::Wake(waker) => BareMatch::Done(Some(waker)),
      CompleteAction::ReleaseSlot => {
        self.slab.free(slot_key);
        BareMatch::Orphaned
      }
      CompleteAction::None => BareMatch::Done(None),
    }
  }

  /// Cancels one operation, keeping its buffer when the board already took the
  /// descriptor.
  ///
  /// A descriptor still in a driver queue is removed and released at once. One
  /// already drained by the board may still be in flight, so the slot becomes an
  /// orphan that keeps the payload alive and frees the slot when the completion
  /// arrives. Every payload that is not handed to the slot is moved into
  /// `drop_li` for the caller to drop after the borrow ends.
  pub(super) fn cancel(
    &mut self,
    key: u64,
    payload: Option<Box<dyn Any>>,
    in_queue: bool,
    drop_li: &mut Vec<Box<dyn Any>>,
  ) {
    let slot_key = SlotKey::decode(key);
    let Some(state) = self.slab.get_checked(slot_key).map(InFlightSlot::state) else {
      drop_li.extend(payload);
      return;
    };
    if in_queue
      || matches!(
        state,
        SlotState::Completed | SlotState::Orphan | SlotState::OrphanNotif
      )
    {
      drop_li.extend(payload);
      self.slab.free(slot_key);
      return;
    }
    let released = match self.slab.get_checked_mut(slot_key) {
      Some(slot) => match payload {
        Some(payload) => slot.abandon(payload),
        None => slot.abandon_keep_ctx(),
      },
      None => {
        drop_li.extend(payload);
        return;
      }
    };
    if released {
      self.slab.free(slot_key);
    }
  }

  pub(super) fn poll(&mut self, key: u64, waker: &Waker) -> Option<Poll<(i32, u32)>> {
    let slot = self.get_mut(key)?;
    match slot.state() {
      SlotState::Completed => slot.take_result().map(Poll::Ready),
      SlotState::Free | SlotState::Orphan | SlotState::OrphanNotif => None,
      _ => {
        slot.register_waker(waker);
        Some(Poll::Pending)
      }
    }
  }

  /// Frees one slot, releasing any payload it still keeps alive.
  pub(super) fn release(&mut self, key: u64) {
    self.slab.free(SlotKey::decode(key));
  }

  pub(super) fn live_cnt(&self) -> usize {
    self.slab.live_slot_cnt()
  }

  /// Releases fully free pages above the current live water mark and trims the
  /// result-buffer table back to the highest live slot.
  ///
  /// Slot indices are handed out lowest-first, so no later allocation can name an
  /// index above the current live maximum plus one: the trailing buffers are safe
  /// to free, and the table stops growing with the historical peak instead of the
  /// index the busiest period reached.
  pub(super) fn reclaim_idle(&mut self, now_ns: u64) {
    self.slab.reclaim_idle(now_ns);
    #[cfg(feature = "fs")]
    {
      let keep = self.slab.live_max_idx().map_or(0, |idx| idx as usize + 1);
      while self.out_li.len() > keep {
        if let Some(out) = self.out_li.pop().flatten() {
          // SAFETY: the buffer came from one `Box::leak` in `ensure_out` and its
          // slot index is above every live slot, so no device write can reach it.
          unsafe { drop(Box::from_raw(out.as_ptr())) };
        }
      }
    }
  }
}

/// Rebuilds the leaked result buffers of the filesystem slice exactly once.
#[cfg(feature = "fs")]
impl Drop for BareSlotTable {
  fn drop(&mut self) {
    for out in self.out_li.drain(..).flatten() {
      // SAFETY: every pointer came from one `Box::leak` in `ensure_out` and is
      // rebuilt here exactly once; the slot table never frees it elsewhere.
      unsafe { drop(Box::from_raw(out.as_ptr())) };
    }
  }
}
