//! Monomorphic round-robin selector for homogeneous receivers.
//!
//! [`Select`](crate::Select) keeps a per-slot operation table so one selector
//! can mix receiver types. Every probe then pays an indirect call into
//! `SelVtable::try_sel`, which hides the queue load and blocks inlining of the
//! queue access. The common fan-in case uses N receivers of the *same* type, so
//! this selector stores `Vec<TySlot<'a, R>>` and calls `R`'s monomorphic
//! `SelectRx` methods directly; LLVM inlines the whole probe into the sweep.
//!
//! Wake-up, arming and fairness follow [`Select`](crate::Select) with
//! [`SelectMode::Rr`](crate::SelectMode::Rr) exactly: the same [`SelState`]
//! bitmap, [`SelHandle`] registration, [`SelArmedGuard`] / [`SelAsyncGuard`]
//! protocol, cursor rotation, previous-winner retry and closed-slot latching.

use core::{
  future::{Future, poll_fn},
  marker::PhantomData,
  task::Poll,
  time::Duration,
};
use std::{sync::Arc, time::Instant};

#[cfg(feature = "rt")]
use crate::rt::wait_wheel;
use crate::{
  error::{RecvErr, RecvTimeoutErr, TryRecvErr},
  sel_state::{SelArmed, SelArmedGuard, SelAsyncGuard, SelBlock, SelHandle, SelState},
  select::{SKEW_MAX, SelectRx, SelectToken},
  shared::deadline_after,
  stream::race_timer,
};

/// Bit of `TySlot::flag` marking a live slot.
const SLOT_ACTIVE: u8 = 1;
/// Bit of `TySlot::flag` marking a slot whose counterpart closed.
const SLOT_CLOSED: u8 = 2;
/// Bit of `TySlot::flag` marking a channel end on the SC wake protocol.
const SLOT_SC: u8 = 4;

/// One registered receiver: a borrowed handle plus three flag bits.
///
/// The entry is one pointer wider than the bare `&R`, so four slots share a
/// cache line and a sweep touches one line per two 64-bit receivers.
struct TySlot<'a, R> {
  rx: &'a R,
  flag: u8,
}

impl<R> TySlot<'_, R> {
  #[inline]
  const fn active(&self) -> bool {
    self.flag & SLOT_ACTIVE != 0
  }

  #[inline]
  const fn closed(&self) -> bool {
    self.flag & SLOT_CLOSED != 0
  }

  #[inline]
  const fn sc(&self) -> bool {
    self.flag & SLOT_SC != 0
  }

  #[inline]
  fn set_active(&mut self, active: bool) {
    self.set_flag(SLOT_ACTIVE, active);
  }

  #[inline]
  fn set_closed(&mut self, closed: bool) {
    self.set_flag(SLOT_CLOSED, closed);
  }

  #[inline]
  fn set_flag(&mut self, bit: u8, on: bool) {
    self.flag = (self.flag & !bit) | if on { bit } else { 0 };
  }
}

/// Ready-slot token yielded by [`TypedSelect`] and consumed via `tok.recv(&rx)`.
///
/// `R` is the receiver type of every slot, so the type system already pins the
/// token to that receiver family. `recv` still checks the exact instance
/// address, catching a token handed to a sibling slot of the same type.
#[must_use = "call `tok.recv(&rx)` to consume the selected item"]
pub struct TypedToken<'a, R: SelectRx> {
  inner: SelectToken<'a>,
  _life: PhantomData<&'a R>,
}

impl<'a, R: SelectRx> TypedToken<'a, R> {
  #[inline]
  fn new(inner: SelectToken<'a>) -> Self {
    Self {
      inner,
      _life: PhantomData,
    }
  }

  /// Slot index assigned when the channel was added via [`TypedSelect::add`].
  #[inline]
  pub fn slot_idx(&self) -> usize {
    self.inner.slot_idx()
  }

  /// Reads the selected payload from the receiver that produced this token.
  ///
  /// # Panics
  ///
  /// Panics if `rx` is not the exact receiver instance bound to this token's slot.
  #[inline]
  pub fn recv(self, rx: &R) -> R::Item {
    self.inner.recv(rx)
  }
}

/// Fair round-robin selector over N receivers of one concrete type.
///
/// Semantics match [`Select`](crate::Select) with
/// [`SelectMode::Rr`](crate::SelectMode::Rr), but probing is fully
/// monomorphized: no `&dyn`, no per-slot function pointer, no lifetime-erased
/// operation table.
pub struct TypedSelect<'a, R: SelectRx> {
  state: Arc<SelState>,
  slot_li: Vec<TySlot<'a, R>>,
  /// Slot indices a later `add` may reuse, so registration is O(1).
  free_li: Vec<usize>,
  /// Number of live slots, so no probe scans the whole vector.
  live_cnt: usize,
  /// Slot after the last win; the next round-robin seed.
  cursor: usize,
  /// Slot that won the previous sweep, or `usize::MAX` before the first win.
  hint: usize,
  /// Consecutive sweeps `hint` won without probing the rest of the rotation.
  skew: u8,
  /// Set between [`SelArmed::arm_all`] calls, while senders mark the bitmap.
  armed: bool,
}

impl<R: SelectRx> Default for TypedSelect<'_, R> {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

impl<'a, R: SelectRx + 'a> TypedSelect<'a, R> {
  /// Creates an empty selector.
  pub fn new() -> Self {
    Self {
      state: SelState::new(),
      slot_li: Vec::new(),
      free_li: Vec::new(),
      live_cnt: 0,
      cursor: 0,
      hint: usize::MAX,
      skew: 0,
      armed: false,
    }
  }

  /// Registers `rx` with this selector, returning its assigned `slot_idx`.
  pub fn add(&mut self, rx: &'a R) -> usize {
    let reuse_pos = self.free_li.pop();
    let slot_idx = reuse_pos.unwrap_or(self.slot_li.len());
    let handle = SelHandle::new(Arc::clone(&self.state), slot_idx);
    let sc = rx.bind_sel(handle);
    let flag = SLOT_ACTIVE | if sc { SLOT_SC } else { 0 };
    let slot = TySlot { rx, flag };
    if let Some(pos) = reuse_pos {
      self.slot_li[pos] = slot;
    } else {
      self.slot_li.push(slot);
    }
    self.live_cnt += 1;
    // Items buffered or closure reached before `bind_sel` must be visible to a
    // selector that was already armed.
    self.state.notify(slot_idx);
    slot_idx
  }

  /// Detaches and removes the channel at `slot_idx`; returns `false` if already inactive.
  pub fn remove(&mut self, slot_idx: usize) -> bool {
    let Some(slot) = self.slot_li.get_mut(slot_idx) else {
      return false;
    };
    if !slot.active() {
      return false;
    }
    let state_ptr = Arc::as_ptr(&self.state);
    slot.rx.unbind_sel(state_ptr);
    self.state.clear_bit(slot_idx);
    slot.set_active(false);
    slot.set_closed(false);
    if self.hint == slot_idx {
      self.hint = usize::MAX;
      self.skew = 0;
    }
    self.free_li.push(slot_idx);
    self.live_cnt -= 1;
    true
  }

  /// Number of currently active (non-removed) registered channels.
  #[inline]
  pub fn active_cnt(&self) -> usize {
    self.live_cnt
  }

  /// Returns `true` while every live slot's channel end uses the SC wake protocol.
  fn sc_all(&self) -> bool {
    self.slot_li.iter().all(|slot| !slot.active() || slot.sc())
  }

  #[inline]
  fn next_seed_idx(&self, total: usize) -> usize {
    // `cursor` is the slot after the last win, which may equal `total`.
    if total == 0 || self.cursor >= total {
      0
    } else {
      self.cursor
    }
  }

  /// Probes `idx` under the readiness bitmap, which must be in bounds.
  ///
  /// A miss clears the readiness bit, then probes once more: a sender that
  /// notifies between the probe and the clear re-sets the bit only before it,
  /// so the second probe still catches its item and the clear cannot hide a
  /// later wake. Only the armed path pays this; the polling sweep leaves the
  /// bitmap alone, because senders mark it only while this selector is armed.
  #[inline]
  fn probe_armed(
    state: &SelState,
    slot_li: &mut [TySlot<'a, R>],
    cursor: &mut usize,
    idx: usize,
  ) -> Option<SelectToken<'a>> {
    // SAFETY: callers validate `idx < slot_li.len()`.
    let slot = unsafe { slot_li.get_unchecked_mut(idx) };
    if !slot.active() || slot.closed() {
      state.clear_bit(idx);
      return None;
    }
    let rx = slot.rx;
    if let Some(tok) = rx.try_sel(idx) {
      *cursor = idx.wrapping_add(1);
      return Some(tok);
    }
    state.clear_bit(idx);
    if let Some(tok) = rx.try_sel(idx) {
      *cursor = idx.wrapping_add(1);
      return Some(tok);
    }
    if rx.is_sel_closed() {
      slot.set_closed(true);
    }
    None
  }

  /// One claim attempt on the polling path, remembering the winning slot.
  ///
  /// It touches no shared bitmap word: the sweep runs for every item, so an
  /// atomic clear per miss would cost more than the probe it annotates.
  #[inline]
  fn probe_slot(&mut self, idx: usize) -> Option<SelectToken<'a>> {
    debug_assert!(idx < self.slot_li.len());
    // SAFETY: `idx` was checked against `slot_li.len()` by the caller.
    let slot = unsafe { self.slot_li.get_unchecked_mut(idx) };
    if !slot.active() || slot.closed() {
      return None;
    }
    let tok = slot.rx.try_sel(idx)?;
    self.cursor = idx.wrapping_add(1);
    self.hint = idx;
    Some(tok)
  }

  /// Bitmap-driven probe over set readiness bits, starting the scan at `start_idx`.
  #[inline]
  fn try_select_from(&mut self, start_idx: usize) -> Option<SelectToken<'a>> {
    if self.live_cnt == 0 {
      return None;
    }
    let state = &self.state;
    let slot_li = &mut self.slot_li;
    let cursor = &mut self.cursor;
    state.find_ready_from(start_idx, |idx| {
      // A stale overflow bit may name a slot past the vector; drop it.
      if idx >= slot_li.len() {
        state.clear_bit(idx);
        return None;
      }
      Self::probe_armed(state, slot_li, cursor, idx)
    })
  }

  /// Checks after a park fence whether any registered channel has buffered data or closed.
  fn has_ready_post_barrier(&mut self) -> bool {
    if self.state.any_ready() {
      return true;
    }
    for (idx, slot) in self.slot_li.iter().enumerate() {
      if slot.active() && !slot.closed() && slot.rx.may_be_ready() {
        self.state.notify(idx);
        return true;
      }
    }
    false
  }

  /// One claim attempt per open slot from `start_idx`, touching no producer-owned line.
  ///
  /// Senders mark the bitmap only while this selector is armed, so a polling
  /// (unarmed) selector falls through to a linear sweep from the slot after the
  /// last winner. While one channel is the only one with data, a strict sweep
  /// would spend `total - 1` claim attempts on empty slots before reaching the
  /// winner again, so the sweep retries the previous winner first at most
  /// [`SKEW_MAX`] times in a row; no ready slot then waits longer than
  /// `SKEW_MAX + 2` sweeps.
  #[inline]
  fn claim_sweep(&mut self, start_idx: usize) -> Option<SelectToken<'a>> {
    let total = self.slot_li.len();
    let hint = self.hint;
    let mut probed_hint = false;
    if self.skew < SKEW_MAX && hint < total && hint != start_idx {
      probed_hint = true;
      if let Some(tok) = self.probe_slot(hint) {
        self.skew += 1;
        return Some(tok);
      }
      self.skew = 0;
    }
    for off in 0..total {
      // `start_idx + off` stays below `2 * total`, so a compare wraps it.
      let idx = start_idx + off;
      let idx = if idx >= total { idx - total } else { idx };
      if probed_hint && idx == hint {
        continue;
      }
      if let Some(tok) = self.probe_slot(idx) {
        self.skew = 0;
        return Some(tok);
      }
    }
    None
  }

  /// Latches every closed slot, `true` while at least one slot stays open.
  #[cold]
  #[inline(never)]
  fn settle_closed(&mut self) -> bool {
    let mut any_open = false;
    for slot in &mut self.slot_li {
      if !slot.active() || slot.closed() {
        continue;
      }
      if slot.rx.is_sel_closed() {
        slot.set_closed(true);
      } else {
        any_open = true;
      }
    }
    any_open
  }

  #[inline]
  fn try_select_fast(&mut self) -> Option<SelectToken<'a>> {
    let total = self.slot_li.len();
    if self.live_cnt == 0 {
      return None;
    }
    let start_idx = self.next_seed_idx(total);
    if self.armed
      && let Some(tok) = self.try_select_from(start_idx)
    {
      return Some(tok);
    }
    self.claim_sweep(start_idx)
  }

  /// Non-blocking probe: armed readiness bitmap, then one claim attempt per open
  /// slot from the rotation cursor.
  #[inline]
  pub fn try_select(&mut self) -> Result<TypedToken<'a, R>, TryRecvErr> {
    if self.live_cnt == 0 {
      return Err(TryRecvErr::Closed);
    }
    if let Some(tok) = self.try_select_fast() {
      return Ok(TypedToken::new(tok));
    }
    if self.settle_closed() {
      Err(TryRecvErr::Empty)
    } else {
      Err(TryRecvErr::Closed)
    }
  }

  /// Blocks until at least one registered channel has an item or all close.
  pub fn select(&mut self) -> Result<TypedToken<'a, R>, RecvErr> {
    match self.select_deadline(None) {
      Ok(tok) => Ok(tok),
      Err(RecvTimeoutErr::Closed | RecvTimeoutErr::Timeout) => Err(RecvErr),
    }
  }

  /// Blocks for at most `dur` waiting for any registered channel to become ready.
  pub fn select_timeout(&mut self, dur: Duration) -> Result<TypedToken<'a, R>, RecvTimeoutErr> {
    self.select_deadline(Some(deadline_after(Instant::now(), dur)))
  }

  fn select_deadline(
    &mut self,
    deadline: Option<Instant>,
  ) -> Result<TypedToken<'a, R>, RecvTimeoutErr> {
    self.block_deadline(deadline)
  }

  /// Asynchronously selects the next ready channel with zero per-poll heap allocations.
  pub async fn select_async(&mut self) -> Result<TypedToken<'a, R>, RecvErr> {
    // An immediately ready selection must not pay the two `Arc` clones and
    // drops that the arm/disarm guard needs.
    match self.try_select() {
      Ok(tok) => return Ok(tok),
      Err(TryRecvErr::Closed) => return Err(RecvErr),
      Err(TryRecvErr::Empty) => {}
    }
    let state = Arc::clone(&self.state);
    let _disarm = SelAsyncGuard::new(Arc::clone(&state));
    let mut sel = SelArmedGuard::new(self);
    poll_fn(|cx| match sel.get().try_select() {
      Ok(tok) => Poll::Ready(Ok(tok)),
      Err(TryRecvErr::Closed) => Poll::Ready(Err(RecvErr)),
      Err(TryRecvErr::Empty) => {
        sel.set_armed(true);
        if state.arm_async(cx.waker(), sel.get().sc_all(), || {
          sel.get().has_ready_post_barrier()
        }) {
          cx.waker().wake_by_ref();
        }
        Poll::Pending
      }
    })
    .await
  }

  /// Asynchronously selects racing against `timer`.
  pub async fn select_with_timer<'t, TF>(
    &mut self,
    timer: TF,
  ) -> Result<TypedToken<'a, R>, RecvTimeoutErr>
  where
    TF: Future<Output = ()> + 't,
  {
    let state = Arc::clone(&self.state);
    race_timer(
      self.select_async(),
      timer,
      |res| res.map_err(|RecvErr| RecvTimeoutErr::Closed),
      |_| {
        // The raced future drops with this call, and its guard disarms every
        // channel; disarm here too so the timeout path never leaves them armed.
        state.disarm_async();
        Err(RecvTimeoutErr::Timeout)
      },
    )
    .await
  }

  /// Asynchronously selects racing against `hio_exec`'s 4KB timing wheel (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  pub async fn select_timeout_async(
    &mut self,
    dur: Duration,
  ) -> Result<TypedToken<'a, R>, RecvTimeoutErr> {
    self.select_with_timer(wait_wheel(dur)).await
  }
}

impl<'a, R: SelectRx + 'a> SelBlock<'a> for TypedSelect<'a, R> {
  type Tok = TypedToken<'a, R>;

  #[inline]
  fn state_arc(&self) -> &Arc<SelState> {
    &self.state
  }

  #[inline]
  fn try_fast_tok(&mut self) -> Option<Self::Tok> {
    self.try_select_fast().map(TypedToken::new)
  }

  #[inline]
  fn try_once_tok(&mut self) -> Result<Self::Tok, TryRecvErr> {
    self.try_select()
  }

  #[inline]
  fn recheck_ready(&mut self) -> bool {
    self.has_ready_post_barrier()
  }
}

impl<'a, R: SelectRx + 'a> SelArmed for TypedSelect<'a, R> {
  /// Senders pay nothing for a bound selector until it is armed, so callers
  /// arm right before sleeping and disarm as soon as they poll again.
  fn arm_all(&mut self, armed: bool) {
    // A wake clears the per-registry armed bit so later senders in the same
    // burst stay on the fast path. Re-arming must therefore restore every
    // registry even when the local flag already reads armed; only a redundant
    // disarm can be skipped.
    if !armed && !self.armed {
      return;
    }
    self.armed = armed;
    // Published first: every registry derives its armed flag from it.
    self.state.set_armed(armed);
    for slot in &self.slot_li {
      // A closed slot never receives again, so only disarming reaches it.
      if slot.active() && (!armed || !slot.closed()) {
        slot.rx.set_sel_armed(armed);
      }
    }
  }
}

impl<R: SelectRx> Drop for TypedSelect<'_, R> {
  fn drop(&mut self) {
    let state_ptr = Arc::as_ptr(&self.state);
    for slot in &self.slot_li {
      if slot.active() {
        slot.rx.unbind_sel(state_ptr);
      }
    }
    self.state.disarm_async();
  }
}
