//! Registered-slot storage and homogeneous sweep.

use core::{
  marker::PhantomData,
  mem,
  num::NonZero,
  ptr::{self, NonNull},
};

#[cfg(feature = "spin-stats")]
use hio_queue::spin_stats::{
  record_sel_hint_probe, record_sel_hint_win, record_sel_miss, record_sel_probes, record_sel_win,
};

use super::token::{DropClaim, RawTok, SelectRx, SelectToken, sealed};
use crate::sel_state::SelState;

/// Selector arm that probes one slot and writes its queue token into `out`.
///
/// The token is lifetime-erased; the selector fills in the slot fields and
/// reattaches its own `'a` borrow when it hands out a [`SelectToken`].
type TrySelFn = unsafe fn(NonNull<()>, *mut RawTok) -> bool;

/// Outcome of one homogeneous slot sweep.
pub(super) struct SweepWin {
  /// Winning slot index, or `usize::MAX` when every probed slot was empty.
  pub(super) idx: usize,
  /// Updated consecutive-hint-win counter.
  pub(super) skew: u8,
}

/// Inputs of one homogeneous slot sweep.
#[derive(Clone, Copy)]
pub(super) struct SweepCfg {
  /// First probed slot of the rotation.
  pub(super) slot_li: *const SelSlot<'static>,
  /// Number of registered slots.
  pub(super) total: usize,
  /// Slot the rotation starts at.
  pub(super) start_idx: usize,
  /// Slot that won the previous sweep, retried before the rotation.
  pub(super) hint: usize,
  /// Consecutive hint wins so far.
  pub(super) skew: u8,
  /// Longest hint run allowed before the rotation is forced.
  pub(super) skew_max: u8,
  /// The caller already handled `hint` (probed it and found it empty, or found
  /// it inactive/closed), so the sweep must not repeat that probe.
  pub(super) hint_probed: bool,
}

/// Per-receiver operation table shared by every slot of one `R`.
pub(super) struct SelVtable {
  pub(super) try_sel: TrySelFn,
  pub(super) sweep: unsafe fn(SweepCfg, *mut RawTok) -> SweepWin,
  pub(super) claim: unsafe fn(NonNull<()>) -> DropClaim,
  pub(super) claim_on_select: bool,
  pub(super) may_be_ready: unsafe fn(NonNull<()>) -> bool,
  pub(super) is_closed: unsafe fn(NonNull<()>) -> bool,
  pub(super) unbind: unsafe fn(NonNull<()>, *const SelState),
  pub(super) set_armed: unsafe fn(NonNull<()>, bool),
}

/// Returns the promoted static vtable of `R`.
///
/// The value has no interior mutability and no destructor, so the reference is
/// a compile-time constant per monomorphization.
#[inline]
pub(super) fn vtable_of<R: SelectRx>() -> &'static SelVtable {
  &SelVtable {
    try_sel: slot_try_sel::<R>,
    sweep: slot_sweep::<R>,
    claim: slot_claim::<R>,
    claim_on_select: <R as SelectRx>::CLAIM_ON_SELECT,
    may_be_ready: slot_may_be_ready::<R>,
    is_closed: slot_is_closed::<R>,
    unbind: slot_unbind::<R>,
    set_armed: slot_set_armed::<R>,
  }
}

/// Bit of `rx_ptr` that marks a live slot.
pub(super) const SLOT_ACTIVE: usize = 1;
/// Bit of `rx_ptr` that marks a slot whose counterpart closed.
pub(super) const SLOT_CLOSED: usize = 2;
/// Bit of `rx_ptr` that marks a slot whose channel end uses the SC wake protocol.
pub(super) const SLOT_SC: usize = 4;
/// Bits of `rx_ptr` reserved for slot flags.
pub(super) const SLOT_FLAG_MASK: usize = SLOT_ACTIVE | SLOT_CLOSED | SLOT_SC;

/// One registered receiver: a vtable, the queue address and a tagged pointer.
///
/// The two flags live in the low bits of the aligned receiver pointer, so the
/// entry stays 24 bytes and a scan touches one cache line.
pub(super) struct SelSlot<'a> {
  pub(super) rx_ptr: NonNull<()>,
  pub(super) rx_addr: usize,
  pub(super) vtable: &'static SelVtable,
  pub(super) _life: PhantomData<&'a ()>,
}

const _: () = assert!(
  mem::size_of::<SelSlot<'static>>() == 3 * mem::size_of::<usize>(),
  "SelSlot must be one pointer, one word and one vtable reference"
);

impl<'a> SelSlot<'a> {
  /// Receiver pointer with the flag bits cleared.
  #[inline]
  pub(super) fn ptr(&self) -> NonNull<()> {
    self.with_flags(self.rx_ptr.addr().get() & !SLOT_FLAG_MASK)
  }

  /// Retypes the tagged address while keeping the receiver provenance.
  #[inline]
  fn with_flags(&self, addr: usize) -> NonNull<()> {
    self
      .rx_ptr
      .with_addr(NonZero::new(addr).expect("a tagged pointer address stays non-zero"))
  }

  #[inline]
  pub(super) fn active(&self) -> bool {
    self.rx_ptr.addr().get() & SLOT_ACTIVE != 0
  }

  #[inline]
  pub(super) fn set_active(&mut self, active: bool) {
    let addr = (self.rx_ptr.addr().get() & !SLOT_ACTIVE) | if active { SLOT_ACTIVE } else { 0 };
    self.rx_ptr = self.with_flags(addr);
  }

  #[inline]
  pub(super) fn closed(&self) -> bool {
    self.rx_ptr.addr().get() & SLOT_CLOSED != 0
  }

  #[inline]
  pub(super) fn set_closed(&mut self, closed: bool) {
    let addr = (self.rx_ptr.addr().get() & !SLOT_CLOSED) | if closed { SLOT_CLOSED } else { 0 };
    self.rx_ptr = self.with_flags(addr);
  }

  #[inline]
  pub(super) fn sc(&self) -> bool {
    self.rx_ptr.addr().get() & SLOT_SC != 0
  }

  /// Probes this slot, writing the queue token straight into `token.raw.raw`.
  ///
  /// On a win the remaining token fields are filled in, so the caller owns a
  /// fully initialized token without an intermediate `SelectRaw` copy.
  ///
  /// # Safety
  ///
  /// `token` must be valid for writes and the receiver must stay borrowed.
  #[inline]
  pub(super) unsafe fn probe(&self, idx: usize, token: *mut SelectToken<'a>) -> bool {
    // SAFETY: `token` is valid for the field write; the vtable contract holds.
    let raw = unsafe { ptr::addr_of_mut!((*token).raw.raw) };
    // SAFETY: the receiver stays borrowed for `'a`.
    if !unsafe { (self.vtable.try_sel)(self.ptr(), raw) } {
      return false;
    }
    // SAFETY: the probe above reported a win, so an eager claim is live and
    // owned by the token; `token` is valid for writes of the remaining fields.
    unsafe { self.finish(idx, token) };
    true
  }

  /// Fills the token fields that name this slot, after its raw token was written.
  ///
  /// # Safety
  ///
  /// `token` must already hold a winning raw token written by a probe on this
  /// slot, and must be valid for writes of the remaining fields.
  #[inline]
  pub(super) unsafe fn finish(&self, idx: usize, token: *mut SelectToken<'a>) {
    // SAFETY: caller guarantees the remaining token fields are writable, and a
    // winning probe owns the eager claim this slot's vtable reports.
    unsafe {
      let raw = &mut *ptr::addr_of_mut!((*token).raw);
      raw.slot_idx = idx;
      raw.rx_addr = self.rx_addr;
      raw.drop_claim = self
        .vtable
        .claim_on_select
        .then(|| (self.vtable.claim)(self.ptr()));
    }
  }
}

unsafe fn slot_try_sel<R: SelectRx>(ptr: NonNull<()>, out: *mut RawTok) -> bool {
  // SAFETY: `Select<'a>` lifetime guarantees `R` remains borrowed for `'a`.
  let rx = unsafe { &*ptr.as_ptr().cast::<R>() };
  // SAFETY: `out` is writable per the vtable contract.
  unsafe { sealed::Sealed::try_sel_tok(rx, out) }
}

unsafe fn slot_claim<R: SelectRx>(ptr: NonNull<()>) -> DropClaim {
  // SAFETY: `Select<'a>` lifetime guarantees `R` remains borrowed for `'a`.
  let rx = unsafe { &*ptr.as_ptr().cast::<R>() };
  sealed::Sealed::sel_claim(rx)
}

/// One whole polling sweep over a homogeneous slot list, inlined per receiver.
///
/// The selector calls this once per poll instead of crossing an indirect call
/// for every empty slot in the forced rotation, while keeping the same
/// previous-winner retry and fairness bounds as the heterogeneous path.
///
/// # Safety
///
/// Every *active* slot in `slot_li[..total]` must hold an `R` that stays borrowed
/// for the call, `out` must be writable, and each slot index must be `< total`.
unsafe fn slot_sweep<R: SelectRx>(args: SweepCfg, out: *mut RawTok) -> SweepWin {
  let SweepCfg {
    slot_li,
    total,
    start_idx,
    hint,
    skew,
    skew_max,
    hint_probed,
  } = args;
  let mut probed_hint = hint_probed;
  if !hint_probed && skew < skew_max && hint < total && hint != start_idx {
    // Keep this branch in sync with the inline hint probe in
    // `try_select_into`: the two differ only in how the slot is probed
    // (generic receiver here, operation table there).
    probed_hint = true;
    // SAFETY: `hint < total`; the caller guarantees active slots hold `R`.
    let slot = unsafe { &*slot_li.add(hint) };
    if slot.active() && !slot.closed() {
      // SAFETY: active slots hold an `R` borrowed for the call.
      let rx = unsafe { &*slot.ptr().as_ptr().cast::<R>() };
      #[cfg(feature = "spin-stats")]
      {
        record_sel_hint_probe();
        record_sel_probes(1);
      }
      // SAFETY: `out` is writable per the caller contract.
      if unsafe { sealed::Sealed::try_sel_tok(rx, out) } {
        #[cfg(feature = "spin-stats")]
        {
          record_sel_hint_win();
          record_sel_win(hint, start_idx);
        }
        return SweepWin {
          idx: hint,
          skew: skew.saturating_add(1),
        };
      }
    }
  }
  let skew = if probed_hint { 0 } else { skew };
  for off in 0..total {
    // `start_idx + off` stays below `2 * total`, so a compare wraps it.
    let idx = start_idx + off;
    let idx = if idx >= total { idx - total } else { idx };
    if probed_hint && idx == hint {
      continue;
    }
    // SAFETY: `idx < total`.
    let slot = unsafe { &*slot_li.add(idx) };
    if !slot.active() || slot.closed() {
      continue;
    }
    // SAFETY: active slots hold an `R` borrowed for the call.
    let rx = unsafe { &*slot.ptr().as_ptr().cast::<R>() };
    #[cfg(feature = "spin-stats")]
    record_sel_probes(1);
    // SAFETY: `out` is writable per the caller contract.
    if unsafe { sealed::Sealed::try_sel_tok(rx, out) } {
      #[cfg(feature = "spin-stats")]
      record_sel_win(idx, start_idx);
      return SweepWin { idx, skew: 0 };
    }
  }
  #[cfg(feature = "spin-stats")]
  record_sel_miss();
  SweepWin {
    idx: usize::MAX,
    skew,
  }
}

unsafe fn slot_may_be_ready<R: SelectRx>(ptr: NonNull<()>) -> bool {
  // SAFETY: `Select<'a>` lifetime guarantees `R` remains borrowed for `'a`.
  let rx = unsafe { &*ptr.as_ptr().cast::<R>() };
  rx.may_be_ready()
}

unsafe fn slot_is_closed<R: SelectRx>(ptr: NonNull<()>) -> bool {
  // SAFETY: `Select<'a>` lifetime guarantees `R` remains borrowed for `'a`.
  let rx = unsafe { &*ptr.as_ptr().cast::<R>() };
  rx.is_sel_closed()
}

unsafe fn slot_unbind<R: SelectRx>(ptr: NonNull<()>, state_ptr: *const SelState) {
  // SAFETY: `Select<'a>` lifetime guarantees `R` remains borrowed for `'a`.
  let rx = unsafe { &*ptr.as_ptr().cast::<R>() };
  rx.unbind_sel(state_ptr);
}

unsafe fn slot_set_armed<R: SelectRx>(ptr: NonNull<()>, armed: bool) {
  // SAFETY: `Select<'a>` lifetime guarantees `R` remains borrowed for `'a`.
  let rx = unsafe { &*ptr.as_ptr().cast::<R>() };
  rx.set_sel_armed(armed);
}
