//! Loop-side mount watch table.

use std::{sync::atomic::Ordering as AtomicOrdering, task::Waker};

use hio_slab::{GenSlab, ReadyKey};
use hio_trait::IoResult;
use windows_sys::Win32::Foundation::HANDLE;

use super::cm::MountNotify;

/// One open mount watch waiting on the loop.
pub(super) struct MountSlot {
  /// A notification arrived since the last poll.
  dirty: bool,
  /// Notification generation this watch observed last.
  seen_gen: u64,
  /// A notification was lost or several arrived behind one poll.
  missed: bool,
  /// Task waiting for the next notification.
  waker: Option<Waker>,
}

/// Mount watch handles and the shared volume notification of one loop.
pub(crate) struct MountState {
  /// Dense generation-tagged slot of every open watch.
  slab: GenSlab<MountSlot>,
  /// Live registration, present while at least one watch is open.
  notify: Option<MountNotify>,
  /// Notifications this loop harvested.
  generation: u64,
  /// Accepted posts this loop already accounted for.
  post_seen: u64,
  /// Refused posts this loop already accounted for.
  lost_seen: u64,
}

impl MountState {
  /// Creates a table without a registration.
  pub(crate) fn new() -> Self {
    Self {
      slab: GenSlab::new(),
      notify: None,
      generation: 0,
      post_seen: 0,
      lost_seen: 0,
    }
  }

  /// Opens the volume notification when this is the first watch.
  pub(super) fn ensure_notify(&mut self, iocp: HANDLE) -> IoResult<()> {
    if self.notify.is_none() {
      self.notify = Some(MountNotify::open(iocp)?);
      self.post_seen = 0;
      self.lost_seen = 0;
    }
    Ok(())
  }

  /// Takes the volume notification once the last watch disappeared.
  ///
  /// The registration is handed back instead of being dropped here, so the
  /// caller can drop it after releasing `RefMut<DriverInner>` and
  /// `CM_Unregister_Notification` never runs while the loop cell is borrowed.
  fn release_if_idle(&mut self) -> Option<MountNotify> {
    if self.slab.is_empty() {
      self.notify.take()
    } else {
      None
    }
  }

  /// Reserves one identifier in [`MountSlot`] state.
  ///
  /// The slot starts dirty so the first poll of the watch takes the full
  /// snapshot without waiting for a notification.
  pub(super) fn alloc_id(&mut self) -> usize {
    let key = self.slab.insert(MountSlot {
      dirty: true,
      seen_gen: self.generation,
      missed: false,
      waker: None,
    });
    key.encode() as usize
  }

  /// Removes the slot of `id` and returns it.
  #[inline]
  fn remove(&mut self, id: usize) -> Option<MountSlot> {
    self.slab.remove(ReadyKey::decode(id as u64))
  }

  /// Detaches the slot of `id` and releases the registration when it was last.
  ///
  /// Both values are handed back instead of being dropped here: the caller
  /// drops them after releasing the loop cell, so neither the slot waker nor
  /// `CM_Unregister_Notification` runs while the driver is borrowed.
  pub(super) fn close(&mut self, id: usize) -> (Option<Waker>, Option<MountNotify>) {
    let waker = self.remove(id).and_then(|mut slot| slot.waker.take());
    (waker, self.release_if_idle())
  }

  /// Open watch handles this loop owns.
  #[cfg(any(test, feature = "test-support"))]
  #[inline]
  pub(super) fn watch_cnt(&self) -> usize {
    self.slab.len()
  }

  /// Whether this loop holds a live volume notification registration.
  #[cfg(any(test, feature = "test-support"))]
  #[inline]
  pub(super) fn is_active(&self) -> bool {
    self.notify.is_some()
  }

  /// Marks `id` as awaiting another snapshot after a failed scan.
  pub(super) fn mark_dirty(&mut self, id: usize) {
    if let Some(slot) = self.slab.get_mut(ReadyKey::decode(id as u64)) {
      slot.dirty = true;
    }
  }

  /// Records one harvested notification and raises every waiter.
  pub(crate) fn on_notify(&mut self, out_waker_li: &mut Vec<Waker>) {
    self.generation = self.generation.wrapping_add(1);
    let (posted, lost) = self.notify.as_ref().map_or((0u64, 0u64), |notify| {
      (
        notify.ctx.post_cnt.load(AtomicOrdering::Acquire),
        notify.ctx.lost_cnt.load(AtomicOrdering::Acquire),
      )
    });
    // Every accepted post becomes one record, so more accepted posts than the
    // one being harvested means further records are already queued behind it:
    // the watch has fallen behind this burst. A refused post is a dropped
    // record, which is an overflow by itself.
    let backlog = posted.wrapping_sub(self.post_seen);
    let missed = lost != self.lost_seen || backlog > 1;
    self.post_seen = posted;
    self.lost_seen = lost;
    for slot in self.slab.iter_mut().map(|(_, slot)| slot) {
      slot.dirty = true;
      if missed {
        slot.missed = true;
      }
      if let Some(waker) = slot.waker.take() {
        out_waker_li.push(waker);
      }
    }
  }

  /// Consumes one pending notification of `id`, reporting whether it overflowed.
  ///
  /// `None` means the watch has nothing to diff, which is also what a vanished
  /// slot reports.
  pub(super) fn take_notify(&mut self, id: usize) -> Option<bool> {
    let slot = self.slab.get_mut(ReadyKey::decode(id as u64))?;
    if !slot.dirty {
      return None;
    }
    slot.dirty = false;
    let delta = self.generation.wrapping_sub(slot.seen_gen);
    slot.seen_gen = self.generation;
    let missed = slot.missed || delta > 1;
    slot.missed = false;
    Some(missed)
  }

  /// Installs the waker of `id`, returning the replaced one.
  ///
  /// `None` means the slot vanished before the poll, which the caller reports
  /// as a closed handle.
  pub(super) fn set_waker(&mut self, id: usize, waker: Waker) -> Option<Option<Waker>> {
    let slot = self.slab.get_mut(ReadyKey::decode(id as u64))?;
    Some(slot.waker.replace(waker))
  }

  /// Clears the waker of `id` if it is still `mine`.
  pub(super) fn clear_waker_if(&mut self, id: usize, mine: &Waker) -> Option<Waker> {
    let slot = self.slab.get_mut(ReadyKey::decode(id as u64))?;
    if slot.waker.as_ref().is_some_and(|cur| cur.will_wake(mine)) {
      slot.waker.take()
    } else {
      None
    }
  }
}
