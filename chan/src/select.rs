//! Heterogeneous O(1) bitmap-driven channel `Select` supporting blocking and async modes.

use core::{
  future::{Future, poll_fn},
  marker::PhantomData,
  mem::{self, MaybeUninit},
  num::NonZero,
  ptr::{self, NonNull},
  task::Poll,
  time::Duration,
};
use std::{sync::Arc, time::Instant};

use fastrand::Rng;
#[cfg(feature = "spin-stats")]
use hio_queue::spin_stats::{
  record_sel_arm, record_sel_async_pending, record_sel_async_poll, record_sel_async_self_wake,
  record_sel_hint_probe, record_sel_hint_win, record_sel_into_async, record_sel_into_fast,
  record_sel_into_try, record_sel_miss, record_sel_poll, record_sel_probes, record_sel_settle,
  record_sel_sweep, record_sel_win,
};
use hio_queue::{RawQueue, RawSelectQueue};

use crate::{
  async_rx::{AsyncRx, MAsyncRx},
  block_rx::{MRx, Rx},
  error::{RecvErr, RecvTimeoutErr, TryRecvErr},
  flavor::{FlavorMc, FlavorSelect},
  sel_state::{SelArmed, SelArmedGuard, SelAsyncGuard, SelBlock, SelHandle, SelState},
  shared::{ChanShared, deadline_after},
  stream::race_timer,
  wait::WaitReg,
};
#[cfg(feature = "rt")]
use crate::{rt::wait_wheel, ui_wake::ChanUiGate};

/// Inline claim storage: the widest token is `MpmcSeg`'s `(block, offset)` pair.
const INLINE_TOK_BYTE_CNT: usize = 16;
/// Byte storage preserving per-byte pointer provenance for inline select tokens.
///
/// Public only because [`SelectRx::read_selected_token`] names it; the field
/// stays private so no caller outside this module can build one.
#[doc(hidden)]
#[derive(Clone, Copy)]
#[repr(C, align(8))]
pub struct RawTok([MaybeUninit<u8>; INLINE_TOK_BYTE_CNT]);

impl RawTok {
  /// Uninitialized inline token storage for a probe to fill in place.
  #[inline]
  const fn uninit() -> Self {
    Self([MaybeUninit::uninit(); INLINE_TOK_BYTE_CNT])
  }
}

type DropClaimFn = unsafe fn(NonNull<()>, Option<RawTok>);

/// Pointer to the erased shared kernel plus the flavor's release hook.
type DropClaim = (NonNull<()>, DropClaimFn);

/// Consecutive sweeps the previous winner may win before the rotation is forced.
///
/// Every extra retry saves `total - 1` claim attempts on a fan-in whose one busy
/// channel is refilled by its own producer, and costs at most one delayed sweep
/// for the other ready channels.
pub(crate) const SKEW_MAX: u8 = 2;

/// Dispatch ordering policy when multiple selected channels are ready simultaneously.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectMode {
  /// Round-robin scanning advancing past the last winning slot, retrying the
  /// previous winner first up to [`SKEW_MAX`] times, so a fan-in with one busy
  /// channel does not spend a full sweep on empty slots per item. A ready slot
  /// is still served within `SKEW_MAX + 2` sweeps, so no channel starves.
  #[default]
  Rr,
  /// Pseudo-random starting index preventing producer skew starvation.
  Rand,
  /// Always checks channels in lowest-slot-index priority order.
  Bias,
}

impl SelectMode {
  /// Longest run of previous-winner retries before the rotation is forced.
  ///
  /// The forced rotation serves [`SelectMode::Rr`]'s fairness bound. `Bias`
  /// promises lowest-slot priority and never rotates away from it, so forcing a
  /// rotation there only rescans the empty prefix the hint just skipped: on the
  /// four-channel scene that costs 0.5 extra slot probes per message.
  #[inline]
  const fn skew_cap(self) -> u8 {
    match self {
      Self::Bias => u8::MAX,
      Self::Rr | Self::Rand => SKEW_MAX,
    }
  }
}

/// Ready-slot token yielded by [`Select`] and consumed via `tok.recv(&rx)`.
///
/// The `'a` lifetime is the borrow of the registered receivers, so no receiver
/// can be dropped while the token is alive. This is what makes the
/// unclaimed-token path sound on queues that do not claim eagerly: a live token
/// still names a live queue slot. Dropping the [`Select`] itself stays legal,
/// because a token refers to the receiver's queue, not to the selector.
///
/// If dropped without calling [`SelectToken::recv`] on an eagerly claiming queue (`MPMC`),
/// any claimed slot is released automatically so neither payloads nor queue capacity leak.
///
/// Dropping the receiver while its token is alive does not compile:
///
/// ```compile_fail
/// let (tx, rx) = hio_chan::spsc::bounded_block::<u32>(4);
/// tx.send(1).expect("send");
/// let mut sel = hio_chan::Select::new(hio_chan::SelectMode::Rr);
/// sel.add(&rx);
/// let tok = sel.try_select().expect("ready");
/// drop(sel);
/// drop(rx);
/// drop(tok);
/// ```
#[must_use = "call `tok.recv(&rx)` to consume the selected item"]
pub struct SelectToken<'a> {
  raw: SelectRaw,
  /// Ties the token to every receiver registered in the owning `Select<'a>`.
  _life: PhantomData<&'a ()>,
}

/// Lifetime-erased token payload produced by a receiver and later wrapped in a
/// [`SelectToken<'a>`] by the selector that owns the borrow.
///
/// Public only so the sealed receiver trait can name it; fields stay private.
#[doc(hidden)]
pub struct SelectRaw {
  slot_idx: usize,
  rx_addr: usize,
  raw: RawTok,
  drop_claim: Option<(NonNull<()>, DropClaimFn)>,
}

// SAFETY: `drop_claim` holds a strong `Arc<ChanShared<F>>` reference (`F: Send + Sync`) consumed once.
unsafe impl Send for SelectToken<'_> {}
// SAFETY: `raw` and `drop_claim` are immutable until exclusive `recv` / `Drop` consumes `self`.
unsafe impl Sync for SelectToken<'_> {}

impl<'a> SelectToken<'a> {
  /// Wraps a lifetime-erased receiver token in the selector's borrow lifetime.
  #[inline]
  fn from_raw(raw: SelectRaw) -> Self {
    Self {
      raw,
      _life: PhantomData,
    }
  }

  /// Slot index assigned when the channel was added via [`Select::add`].
  #[inline]
  pub const fn slot_idx(&self) -> usize {
    self.raw.slot_idx
  }

  /// Reads the selected payload from matching receiver `rx`, panicking if mismatched.
  #[inline]
  pub fn recv<R: SelectRx>(mut self, rx: &R) -> R::Item {
    assert_eq!(
      self.raw.rx_addr,
      rx.select_addr(),
      "SelectToken must be consumed by the exact receiver that produced it"
    );
    let raw = self.raw.raw;
    if let Some((ptr, release_fn)) = self.raw.drop_claim.take() {
      // SAFETY: `None` drops only the held `Arc<ChanShared<F>>` before `rx` reads `raw`.
      unsafe { release_fn(ptr, None) };
    }
    // SAFETY: `raw` was produced by `try_sel_on::<F>` for this matching `rx_addr`.
    unsafe { rx.read_selected_token(raw) }
  }
}

impl Drop for SelectToken<'_> {
  #[inline]
  fn drop(&mut self) {
    if let Some((ptr, release_fn)) = self.raw.drop_claim.take() {
      // SAFETY: releases the claimed element and drops the held `Arc<ChanShared<F>>`.
      unsafe { release_fn(ptr, Some(self.raw.raw)) };
    }
  }
}

/// Prevents a foreign receiver with an unusual alignment from entering the
/// tagged-pointer slot representation.
mod sealed {
  use super::{DropClaim, RawTok};

  /// Implemented only by the channel receivers this crate defines.
  pub trait Sealed {
    /// Probes without attaching a borrow lifetime, writing the queue token
    /// straight into `out`; the caller assembles the lifetime-erased token.
    ///
    /// # Safety
    ///
    /// `out` must be valid for writes of one [`RawTok`].
    unsafe fn try_sel_tok(&self, out: *mut RawTok) -> bool;

    /// Release hook for a slot claimed by [`Self::try_sel_tok`].
    ///
    /// Only called when [`SelectRx::CLAIM_ON_SELECT`](super::SelectRx::CLAIM_ON_SELECT)
    /// is `true`.
    fn sel_claim(&self) -> DropClaim;
  }
}

/// Sealed helper trait implemented by all selectable channel receiver types.
pub trait SelectRx: sealed::Sealed {
  /// Item type yielded by this receiver.
  type Item: Send;

  /// Unique address of the underlying shared channel kernel for token validation.
  fn select_addr(&self) -> usize;

  /// Attaches a `SelHandle` readiness hook to this receiver's wait registry.
  ///
  /// Returns the channel end's SC wake-protocol mode, so the selector learns
  /// whether every bound channel pairs with the producer-side `sc_fence`.
  fn bind_sel(&self, sel: SelHandle) -> bool;

  /// Detaches any selector hook belonging to `state_ptr`.
  fn unbind_sel(&self, state_ptr: *const SelState);

  /// Marks the bound selector as about to wait (`armed`), or polling again.
  fn set_sel_armed(&self, armed: bool);

  /// `true` when a winning probe claims a slot that must be released if unread.
  const CLAIM_ON_SELECT: bool;

  /// Non-destructively probes and claims a raw select token if an item is available.
  #[inline]
  fn try_sel<'a>(&'a self, slot_idx: usize) -> Option<SelectToken<'a>> {
    let mut raw = RawTok::uninit();
    // SAFETY: `raw` is a live, writable `RawTok`.
    if !unsafe { sealed::Sealed::try_sel_tok(self, ptr::from_mut(&mut raw)) } {
      return None;
    }
    Some(SelectToken::from_raw(SelectRaw {
      slot_idx,
      rx_addr: self.select_addr(),
      raw,
      drop_claim: Self::CLAIM_ON_SELECT.then(|| sealed::Sealed::sel_claim(self)),
    }))
  }

  /// Returns `true` when items may be buffered or channel is closed cleanly without consuming.
  fn may_be_ready(&self) -> bool;

  /// Returns `true` when all paired senders dropped and queue is empty.
  fn is_sel_closed(&self) -> bool;

  /// Consumes `raw` produced by [`Self::try_sel`] cleanly.
  ///
  /// # Safety
  ///
  /// `raw` must originate from `Self::try_sel` on the identical receiver instance and be called once.
  #[doc(hidden)]
  unsafe fn read_selected_token(&self, raw: RawTok) -> Self::Item;
}

#[inline]
fn pack_token_into<Tok: Copy>(tok: Tok, out: *mut RawTok) {
  // Monomorphization-constant layout guards, so an oversized token is a
  // compile error instead of a runtime panic in a shipped path.
  const {
    assert!(
      mem::size_of::<Tok>() <= INLINE_TOK_BYTE_CNT,
      "RawSelectQueue::Token exceeds 16-byte SelectToken inline buffer"
    );
    assert!(mem::align_of::<Tok>() <= mem::align_of::<RawTok>());
  }
  // SAFETY: caller guarantees `out` is writable; bounds & alignment verified
  // above; copies `Tok` bytes (preserving provenance) into `out`.
  unsafe {
    ptr::copy_nonoverlapping(
      ptr::from_ref(&tok).cast::<u8>(),
      (*out).0.as_mut_ptr().cast::<u8>(),
      mem::size_of::<Tok>(),
    )
  };
}

#[inline]
unsafe fn unpack_token<Tok: Copy>(raw: RawTok) -> Tok {
  // SAFETY: caller ensures `raw` holds an initialized `Tok` packed via `pack_token`.
  unsafe { ptr::read(raw.0.as_ptr().cast::<Tok>()) }
}

unsafe fn release_sel_claim<F: FlavorSelect>(ptr: NonNull<()>, unread: Option<RawTok>)
where
  <F::SelQ as RawSelectQueue>::Token: Copy,
{
  // SAFETY: `ptr` was built by `Arc::into_raw(Arc::clone(shared))` once for this token.
  let shared = unsafe { Arc::from_raw(ptr.as_ptr().cast::<ChanShared<F>>()) };
  if let Some(raw) = unread {
    // SAFETY: `raw` packs `F::SelQ::Token` from `try_select` and was never read via `recv`.
    let tok = unsafe { unpack_token::<<F::SelQ as RawSelectQueue>::Token>(raw) };
    // SAFETY: releases the claimed slot and drops any payload cleanly.
    unsafe { shared.inner.sel_queue().drop_token(tok) };
    shared.on_recv();
  }
}

#[inline]
fn try_sel_tok_shared<F: FlavorSelect>(shared: &ChanShared<F>, out: *mut RawTok) -> bool
where
  <F::SelQ as RawSelectQueue>::Token: Copy,
{
  let Some(tok) = shared.inner.sel_queue().try_select() else {
    return false;
  };
  pack_token_into(tok, out);
  true
}

#[inline]
unsafe fn read_sel_shared<F: FlavorSelect>(shared: &ChanShared<F>, raw: RawTok) -> F::Item
where
  <F::SelQ as RawSelectQueue>::Token: Copy,
{
  // SAFETY: `raw` packs `F::SelQ::Token` from `try_select` cleanly.
  let tok = unsafe { unpack_token::<<F::SelQ as RawSelectQueue>::Token>(raw) };
  // SAFETY: caller owns unique token from `try_select` and consumes once.
  let item = unsafe { shared.inner.sel_queue().read_token(tok) };
  shared.on_recv();
  item
}

macro_rules! impl_select_rx {
  ($ty:ty, $bound:path) => {
    impl<F> sealed::Sealed for $ty
    where
      F: FlavorSelect + $bound,
      <F::SelQ as RawSelectQueue>::Token: Copy,
    {
      #[inline]
      unsafe fn try_sel_tok(&self, out: *mut RawTok) -> bool {
        try_sel_tok_shared(&self.shared, out)
      }

      #[inline]
      fn sel_claim(&self) -> DropClaim {
        let raw_arc = Arc::into_raw(Arc::clone(&self.shared))
          .cast::<()>()
          .cast_mut();
        // SAFETY: `Arc::into_raw` never returns null.
        let nn = unsafe { NonNull::new_unchecked(raw_arc) };
        (nn, release_sel_claim::<F> as DropClaimFn)
      }
    }

    impl<F> SelectRx for $ty
    where
      F: FlavorSelect + $bound,
      <F::SelQ as RawSelectQueue>::Token: Copy,
    {
      type Item = F::Item;

      const CLAIM_ON_SELECT: bool = <F::SelQ as RawSelectQueue>::CLAIM_ON_SELECT;

      #[inline]
      fn select_addr(&self) -> usize {
        Arc::as_ptr(&self.shared).addr()
      }

      #[inline]
      fn bind_sel(&self, sel: SelHandle) -> bool {
        let sc = self.shared.rx_wait.sc();
        self.shared.rx_wait.add_sel(sel);
        sc
      }

      #[inline]
      fn unbind_sel(&self, state_ptr: *const SelState) {
        self.shared.rx_wait.remove_sel(state_ptr);
      }

      #[inline]
      fn set_sel_armed(&self, armed: bool) {
        if armed {
          self.shared.rx_wait.arm_sel();
        } else {
          self.shared.rx_wait.disarm_sel();
        }
      }

      #[inline]
      fn may_be_ready(&self) -> bool {
        !self.shared.inner.queue().is_empty() || self.shared.is_rx_closed()
      }

      #[inline]
      fn is_sel_closed(&self) -> bool {
        self.shared.is_rx_closed() && self.shared.inner.queue().is_empty()
      }

      #[inline]
      unsafe fn read_selected_token(&self, raw: RawTok) -> Self::Item {
        // SAFETY: invariant forwarded from `SelectRx::read_selected_token`.
        unsafe { read_sel_shared(&self.shared, raw) }
      }
    }
  };
}

impl_select_rx!(Rx<F>, FlavorSelect);
impl_select_rx!(AsyncRx<F>, FlavorSelect);
impl_select_rx!(MRx<F>, FlavorMc);
impl_select_rx!(MAsyncRx<F>, FlavorMc);

/// Selector arm that probes one slot and writes its queue token into `out`.
///
/// The token is lifetime-erased; the selector fills in the slot fields and
/// reattaches its own `'a` borrow when it hands out a [`SelectToken`].
type TrySelFn = unsafe fn(NonNull<()>, *mut RawTok) -> bool;

/// Outcome of one homogeneous slot sweep.
struct SweepWin {
  /// Winning slot index, or `usize::MAX` when every probed slot was empty.
  idx: usize,
  /// Updated consecutive-hint-win counter.
  skew: u8,
}

/// Inputs of one homogeneous slot sweep.
#[derive(Clone, Copy)]
struct SweepCfg {
  /// First probed slot of the rotation.
  slot_li: *const SelSlot<'static>,
  /// Number of registered slots.
  total: usize,
  /// Slot the rotation starts at.
  start_idx: usize,
  /// Slot that won the previous sweep, retried before the rotation.
  hint: usize,
  /// Consecutive hint wins so far.
  skew: u8,
  /// Longest hint run allowed before the rotation is forced.
  skew_max: u8,
  /// The caller already handled `hint` (probed it and found it empty, or found
  /// it inactive/closed), so the sweep must not repeat that probe.
  hint_probed: bool,
}

/// Per-receiver operation table shared by every slot of one `R`.
struct SelVtable {
  try_sel: TrySelFn,
  sweep: unsafe fn(SweepCfg, *mut RawTok) -> SweepWin,
  claim: unsafe fn(NonNull<()>) -> DropClaim,
  claim_on_select: bool,
  may_be_ready: unsafe fn(NonNull<()>) -> bool,
  is_closed: unsafe fn(NonNull<()>) -> bool,
  unbind: unsafe fn(NonNull<()>, *const SelState),
  set_armed: unsafe fn(NonNull<()>, bool),
}

/// Returns the promoted static vtable of `R`.
///
/// The value has no interior mutability and no destructor, so the reference is
/// a compile-time constant per monomorphization.
#[inline]
fn vtable_of<R: SelectRx>() -> &'static SelVtable {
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
const SLOT_ACTIVE: usize = 1;
/// Bit of `rx_ptr` that marks a slot whose counterpart closed.
const SLOT_CLOSED: usize = 2;
/// Bit of `rx_ptr` that marks a slot whose channel end uses the SC wake protocol.
const SLOT_SC: usize = 4;
/// Bits of `rx_ptr` reserved for slot flags.
const SLOT_FLAG_MASK: usize = SLOT_ACTIVE | SLOT_CLOSED | SLOT_SC;

/// One registered receiver: a vtable, the queue address and a tagged pointer.
///
/// The two flags live in the low bits of the aligned receiver pointer, so the
/// entry stays 24 bytes and a scan touches one cache line.
struct SelSlot<'a> {
  rx_ptr: NonNull<()>,
  rx_addr: usize,
  vtable: &'static SelVtable,
  _life: PhantomData<&'a ()>,
}

const _: () = assert!(
  mem::size_of::<SelSlot<'static>>() == 3 * mem::size_of::<usize>(),
  "SelSlot must be one pointer, one word and one vtable reference"
);

impl<'a> SelSlot<'a> {
  /// Receiver pointer with the flag bits cleared.
  #[inline]
  fn ptr(&self) -> NonNull<()> {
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
  fn active(&self) -> bool {
    self.rx_ptr.addr().get() & SLOT_ACTIVE != 0
  }

  #[inline]
  fn set_active(&mut self, active: bool) {
    let addr = (self.rx_ptr.addr().get() & !SLOT_ACTIVE) | if active { SLOT_ACTIVE } else { 0 };
    self.rx_ptr = self.with_flags(addr);
  }

  #[inline]
  fn closed(&self) -> bool {
    self.rx_ptr.addr().get() & SLOT_CLOSED != 0
  }

  #[inline]
  fn set_closed(&mut self, closed: bool) {
    let addr = (self.rx_ptr.addr().get() & !SLOT_CLOSED) | if closed { SLOT_CLOSED } else { 0 };
    self.rx_ptr = self.with_flags(addr);
  }

  #[inline]
  fn sc(&self) -> bool {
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
  unsafe fn probe(&self, idx: usize, token: *mut SelectToken<'a>) -> bool {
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
  unsafe fn finish(&self, idx: usize, token: *mut SelectToken<'a>) {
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

/// Lock-free O(1) readiness-bitmap multi-channel selector supporting blocking and async waiting.
pub struct Select<'a> {
  state: Arc<SelState>,
  slot_li: Vec<SelSlot<'a>>,
  /// Slot indices a later `add` may reuse, so registration is O(1).
  free_li: Vec<usize>,
  /// Number of live slots, so no probe scans the whole vector.
  live_cnt: usize,
  mode: SelectMode,
  cursor: usize,
  /// Slot that won the previous sweep, or `usize::MAX` before the first win.
  hint: usize,
  /// Consecutive sweeps `hint` won without probing the rest of the rotation.
  skew: u8,
  rng: fastrand::Rng,
  /// Set between [`SelArmed::arm_all`] calls, while senders mark the bitmap.
  armed: bool,
  /// Operation table shared by every active slot, when they all have one type.
  ///
  /// `Some` lets the polling sweep run as one monomorphized call; `None` takes
  /// the per-slot operation-table path for mixed receiver types.
  homo_vtable: Option<&'static SelVtable>,
}

// SAFETY: only non-owning `&'a R` (`SelectRx`) pointers where channels stay thread-safe (`Send + Sync` internals).
unsafe impl Send for Select<'_> {}

impl Default for Select<'_> {
  #[inline]
  fn default() -> Self {
    Self::new(SelectMode::Rr)
  }
}

impl<'a> Select<'a> {
  /// Creates an empty selector configured with `mode`.
  pub fn new(mode: SelectMode) -> Self {
    Self {
      state: SelState::new(),
      slot_li: Vec::new(),
      free_li: Vec::new(),
      live_cnt: 0,
      mode,
      cursor: 0,
      hint: usize::MAX,
      skew: 0,
      rng: Rng::new(),
      armed: false,
      homo_vtable: None,
    }
  }

  /// Registers `rx` with this selector, returning its assigned `slot_idx`.
  pub fn add<R: SelectRx + 'a>(&mut self, rx: &'a R) -> usize {
    let reuse_pos = self.free_li.pop();
    let slot_idx = reuse_pos.unwrap_or(self.slot_li.len());
    let handle = SelHandle::new(Arc::clone(&self.state), slot_idx);
    let sc = rx.bind_sel(handle);

    // The receiver is an aligned channel handle, so its low bits are free for
    // the slot flags.
    let ptr = NonNull::from(rx).cast::<()>();
    // The sealed `SelectRx` types are channel handles, so their alignment
    // always leaves the flag bits free.
    debug_assert!(
      ptr.addr().get() & SLOT_FLAG_MASK == 0,
      "a selectable receiver must be at least eight-byte aligned"
    );
    let active = SLOT_ACTIVE | if sc { SLOT_SC } else { 0 };
    let entry = SelSlot {
      rx_ptr: ptr.with_addr(NonZero::new(ptr.addr().get() | active).expect("tagged address")),
      rx_addr: rx.select_addr(),
      vtable: vtable_of::<R>(),
      _life: PhantomData,
    };
    if let Some(pos) = reuse_pos {
      self.slot_li[pos] = entry;
    } else {
      self.slot_li.push(entry);
    }
    self.live_cnt += 1;
    self.recompute_homo();

    // Ensure items already buffered or closed before `bind_sel` are reflected in the bitmap.
    self.state.notify(slot_idx);
    slot_idx
  }

  /// Recomputes the shared operation table of the active slots.
  ///
  /// Registration is cold, so an O(slots) scan here keeps the per-item sweep a
  /// single monomorphized call whenever every active slot has one receiver type.
  fn recompute_homo(&mut self) {
    let mut shared: Option<&'static SelVtable> = None;
    for slot in &self.slot_li {
      if !slot.active() {
        continue;
      }
      match shared {
        None => shared = Some(slot.vtable),
        Some(v) if ptr::eq(v, slot.vtable) => {}
        Some(_) => {
          self.homo_vtable = None;
          return;
        }
      }
    }
    self.homo_vtable = shared;
  }

  /// Returns `true` while every live slot's channel end uses the SC wake protocol.
  ///
  /// Selecting the `arm_async` closing edge: all-SC selects pair with each
  /// producer's `sc_fence`; any non-SC channel falls back to the process-wide
  /// flush that its fence-free producer probe requires.
  fn sc_all(&self) -> bool {
    self.slot_li.iter().all(|slot| !slot.active() || slot.sc())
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
    // SAFETY: the receiver stays borrowed for `'a`.
    unsafe { (slot.vtable.unbind)(slot.ptr(), state_ptr) };
    self.state.clear_bit(slot_idx);
    slot.set_active(false);
    slot.set_closed(false);
    if self.hint == slot_idx {
      self.hint = usize::MAX;
      self.skew = 0;
    }
    self.free_li.push(slot_idx);
    self.live_cnt -= 1;
    self.recompute_homo();
    true
  }

  /// Number of currently active (non-removed) registered channels.
  #[inline]
  pub fn active_cnt(&self) -> usize {
    self.live_cnt
  }

  #[inline]
  fn next_seed_idx(&mut self, total: usize) -> usize {
    match self.mode {
      SelectMode::Bias => 0,
      // `cursor` is the slot after the last win, which may equal `total`.
      SelectMode::Rr if self.cursor < total => self.cursor,
      SelectMode::Rr => 0,
      SelectMode::Rand => self.rand_seed_idx(total),
    }
  }

  /// Random rotation seed, kept off the hot path so the polling sweep stays small.
  #[cold]
  #[inline(never)]
  fn rand_seed_idx(&mut self, total: usize) -> usize {
    if total == 0 {
      0
    } else {
      self.rng.usize(..total)
    }
  }

  #[inline]
  fn probe_slot_fast(
    state: &SelState,
    slot_li: &mut [SelSlot<'a>],
    cursor: &mut usize,
    idx: usize,
    _start_idx: usize,
    out: *mut SelectToken<'a>,
  ) -> bool {
    let Some(slot) = slot_li.get(idx) else {
      return false;
    };
    if !slot.active() || slot.closed() {
      state.clear_bit(idx);
      return false;
    }
    #[cfg(feature = "spin-stats")]
    record_sel_probes(1);
    // SAFETY: `out` is writable and the receiver stays borrowed for `'a`.
    if unsafe { slot.probe(idx, out) } {
      #[cfg(feature = "spin-stats")]
      record_sel_win(idx, _start_idx);
      *cursor = idx.wrapping_add(1);
      return true;
    }
    // Clear, then probe again: a sender that notifies between the probe above and
    // this clear re-sets the bit only before it, so the second probe still catches
    // its item and the cleared bit cannot hide a later wake.
    state.clear_bit(idx);
    #[cfg(feature = "spin-stats")]
    record_sel_probes(1);
    // SAFETY: same contract as the probe above.
    if unsafe { slot.probe(idx, out) } {
      #[cfg(feature = "spin-stats")]
      record_sel_win(idx, _start_idx);
      *cursor = idx.wrapping_add(1);
      return true;
    }
    // SAFETY: the receiver stays borrowed for `'a`.
    if unsafe { (slot.vtable.is_closed)(slot.ptr()) } {
      // Reborrow mutably only after the shared probe borrow has ended.
      if let Some(slot) = slot_li.get_mut(idx) {
        slot.set_closed(true);
      }
    }
    false
  }

  /// Bitmap-driven probe over set readiness bits, starting the scan at `start_idx`.
  ///
  /// Cold: only a selector that parked has marked readiness bits, and the
  /// per-item polling sweep never arms.
  #[cold]
  #[inline(never)]
  fn try_select_from(&mut self, start_idx: usize, out: *mut SelectToken<'a>) -> bool {
    if self.live_cnt == 0 {
      return false;
    }
    let state = &self.state;
    let slot_li = &mut self.slot_li;
    let cursor = &mut self.cursor;
    state
      .find_ready_from(start_idx, |idx| {
        Self::probe_slot_fast(state, slot_li, cursor, idx, start_idx, out).then_some(())
      })
      .is_some()
  }

  /// Checks after a park fence whether any registered channel has buffered data or closed.
  fn has_ready_post_barrier(&mut self) -> bool {
    let any = self.state.any_ready();
    if any {
      return true;
    }
    for (idx, slot) in self.slot_li.iter().enumerate() {
      if slot.active() && !slot.closed() {
        // SAFETY: the receiver stays borrowed for `'a`.
        let ready = unsafe { (slot.vtable.may_be_ready)(slot.ptr()) };
        if ready {
          self.state.notify(idx);
          return true;
        }
      }
    }
    false
  }

  /// One claim attempt per open slot from `start_idx`, touching no producer-owned line.
  ///
  /// An empty slot costs a load of its head slot stamp only: probing the
  /// sender count or the queue length would pull a line the producer writes on
  /// every push, which stalls the sweep on multi-cluster chips.
  ///
  /// While one channel is the only one with data, the rotation start is always
  /// the slot just past the winner, so a strict sweep spends `total - 1` claim
  /// attempts on empty slots before it reaches the winner again. The sweep
  /// therefore retries the previous winner first, at most [`SKEW_MAX`] times in
  /// a row; after that the rotation is forced, so no ready slot waits longer
  /// than `SKEW_MAX + 2` sweeps.
  #[inline]
  fn claim_sweep(&mut self, start_idx: usize, out: *mut SelectToken<'a>) -> bool {
    self.claim_sweep_after(start_idx, false, out)
  }

  /// [`Self::claim_sweep`] for a caller that already probed `hint`.
  #[inline]
  fn claim_sweep_after(
    &mut self,
    start_idx: usize,
    hint_probed: bool,
    out: *mut SelectToken<'a>,
  ) -> bool {
    #[cfg(feature = "spin-stats")]
    record_sel_sweep();
    if let Some(vtable) = self.homo_vtable {
      return self.claim_sweep_homo(vtable, start_idx, hint_probed, out);
    }
    let total = self.slot_li.len();
    let hint = self.hint;
    let mut probed_hint = hint_probed;
    if !hint_probed && self.skew < self.mode.skew_cap() && hint < total && hint != start_idx {
      probed_hint = true;
      if self.probe_slot(hint, start_idx, out) {
        self.skew = self.skew.saturating_add(1);
        return true;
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
      if self.probe_slot(idx, start_idx, out) {
        self.skew = 0;
        return true;
      }
    }
    #[cfg(feature = "spin-stats")]
    record_sel_miss();
    false
  }

  /// Runs a whole polling sweep through one monomorphized vtable call.
  ///
  /// A forced rotation probes every other slot; doing that per slot through the
  /// operation table pays an indirect call per empty queue. With one receiver
  /// type the sweep loops inside the monomorphized callee instead, so only the
  /// sweep entry itself is indirect.
  #[inline]
  fn claim_sweep_homo(
    &mut self,
    vtable: &'static SelVtable,
    start_idx: usize,
    hint_probed: bool,
    out: *mut SelectToken<'a>,
  ) -> bool {
    let total = self.slot_li.len();
    // SAFETY: `homo_vtable` is only `Some` while every active slot holds the
    // same `R`, so every active slot pointer is castable to that `R`; receivers
    // stay borrowed for `'a` and `out` is writable.
    let win = unsafe {
      (vtable.sweep)(
        SweepCfg {
          slot_li: self.slot_li.as_ptr().cast::<SelSlot<'static>>(),
          total,
          start_idx,
          hint: self.hint,
          skew: self.skew,
          skew_max: self.mode.skew_cap(),
          hint_probed,
        },
        ptr::addr_of_mut!((*out).raw.raw),
      )
    };
    self.skew = win.skew;
    if win.idx == usize::MAX {
      return false;
    }
    let idx = win.idx;
    // SAFETY: the sweep just wrote the raw token for this slot; the remaining
    // token fields follow the slot and `out` is writable.
    unsafe { self.slot_li[idx].finish(idx, out) };
    self.cursor = idx.wrapping_add(1);
    self.hint = idx;
    true
  }

  /// One claim attempt on slot `idx`, advancing the rotation and the hint on a win.
  #[inline]
  fn probe_slot(&mut self, idx: usize, _start_idx: usize, out: *mut SelectToken<'a>) -> bool {
    let Some(slot) = self.slot_li.get(idx) else {
      return false;
    };
    if !slot.active() || slot.closed() {
      return false;
    }
    #[cfg(feature = "spin-stats")]
    record_sel_probes(1);
    // SAFETY: `out` is writable and the receiver stays borrowed for `'a`.
    if !unsafe { slot.probe(idx, out) } {
      return false;
    }
    #[cfg(feature = "spin-stats")]
    record_sel_win(idx, _start_idx);
    self.cursor = idx.wrapping_add(1);
    self.hint = idx;
    true
  }

  /// Latches every closed slot, `true` while at least one slot stays open.
  #[cold]
  #[inline(never)]
  fn settle_closed(&mut self) -> bool {
    #[cfg(feature = "spin-stats")]
    record_sel_settle();
    let mut any_open = false;
    for slot in &mut self.slot_li {
      if !slot.active() || slot.closed() {
        continue;
      }
      // SAFETY: the receiver stays borrowed for `'a`.
      if unsafe { (slot.vtable.is_closed)(slot.ptr()) } {
        slot.set_closed(true);
      } else {
        any_open = true;
      }
    }
    any_open
  }

  /// Polling probe that writes a winning token into `out` without an
  /// intermediate copy, so the hot sweep returns only a flag.
  #[inline]
  fn try_select_into(&mut self, out: *mut SelectToken<'a>) -> bool {
    #[cfg(feature = "spin-stats")]
    record_sel_poll();
    if self.live_cnt == 0 {
      return false;
    }
    let start_idx = self.next_seed_idx(self.slot_li.len());
    if self.armed && self.try_select_from(start_idx, out) {
      return true;
    }
    if let Some(vtable) = self.homo_vtable {
      // Same probe the sweep would run first, taken here so the common case
      // (the previous winner still has data) never enters the callee, builds
      // `SweepCfg` or copies a `SweepWin` back. One receiver type means the
      // slot pointer is castable to that type for the table's probe.
      // Keep this branch in sync with `slot_sweep`'s hint branch.
      let total = self.slot_li.len();
      let hint = self.hint;
      if self.skew < self.mode.skew_cap() && hint < total && hint != start_idx {
        let slot = &self.slot_li[hint];
        if slot.active() && !slot.closed() {
          #[cfg(feature = "spin-stats")]
          {
            record_sel_hint_probe();
            record_sel_probes(1);
          }
          // SAFETY: `homo_vtable` is only `Some` while every active slot holds
          // the table's receiver type and `out` is writable.
          if unsafe { (vtable.try_sel)(slot.ptr(), ptr::addr_of_mut!((*out).raw.raw)) } {
            #[cfg(feature = "spin-stats")]
            {
              record_sel_hint_win();
              record_sel_win(hint, start_idx);
            }
            self.skew = self.skew.saturating_add(1);
            self.cursor = hint.wrapping_add(1);
            self.hint = hint;
            // SAFETY: the probe reported a win, so the slot owns a live claim.
            unsafe { self.slot_li[hint].finish(hint, out) };
            return true;
          }
        }
        // The previous winner is empty: retire its skew and let the sweep start
        // the rotation without probing it a second time.
        self.skew = 0;
        return self.claim_sweep_after(start_idx, true, out);
      }
    }
    self.claim_sweep(start_idx, out)
  }

  #[inline]
  fn try_select_fast(&mut self) -> Option<SelectToken<'a>> {
    let mut out = MaybeUninit::<SelectToken<'a>>::uninit();
    #[cfg(feature = "spin-stats")]
    record_sel_into_fast();
    if self.try_select_into(out.as_mut_ptr()) {
      // SAFETY: a successful probe initialized every field.
      Some(unsafe { out.assume_init() })
    } else {
      None
    }
  }

  /// Non-blocking probe: readiness bitmap, then one claim attempt per open slot
  /// from the mode's start index.
  ///
  /// Senders mark the bitmap only while this selector is armed, so a polling
  /// selector usually meets buffered items that carry no readiness bit. Only a
  /// full miss settles which slots closed.
  #[inline]
  pub fn try_select(&mut self) -> Result<SelectToken<'a>, TryRecvErr> {
    let mut out = MaybeUninit::<SelectToken<'a>>::uninit();
    #[cfg(feature = "spin-stats")]
    record_sel_into_try();
    if self.try_select_into(out.as_mut_ptr()) {
      // SAFETY: a successful probe initialized every field.
      return Ok(unsafe { out.assume_init() });
    }
    if self.settle_closed() {
      Err(TryRecvErr::Empty)
    } else {
      Err(TryRecvErr::Closed)
    }
  }

  /// Blocks until at least one registered channel has an item or all registered channels close.
  pub fn select(&mut self) -> Result<SelectToken<'a>, RecvErr> {
    match self.select_deadline(None) {
      Ok(tok) => Ok(tok),
      Err(RecvTimeoutErr::Closed | RecvTimeoutErr::Timeout) => Err(RecvErr),
    }
  }

  /// Blocks for at most `dur` waiting for any registered channel to become ready.
  pub fn select_timeout(&mut self, dur: Duration) -> Result<SelectToken<'a>, RecvTimeoutErr> {
    self.select_deadline(Some(deadline_after(Instant::now(), dur)))
  }

  fn select_deadline(
    &mut self,
    deadline: Option<Instant>,
  ) -> Result<SelectToken<'a>, RecvTimeoutErr> {
    self.block_deadline(deadline)
  }

  /// Asynchronously selects the next ready channel with zero per-poll heap allocations.
  pub async fn select_async(&mut self) -> Result<SelectToken<'a>, RecvErr> {
    // An immediately ready selection must not pay the two `Arc` clones and
    // drops that the arm/disarm guard needs, nor build the token twice.
    let mut out = MaybeUninit::<SelectToken<'a>>::uninit();
    #[cfg(feature = "spin-stats")]
    record_sel_into_async();
    if self.try_select_into(out.as_mut_ptr()) {
      // SAFETY: a successful probe initialized every field.
      return Ok(unsafe { out.assume_init() });
    }
    if !self.settle_closed() {
      return Err(RecvErr);
    }
    let state = Arc::clone(&self.state);
    let _disarm = SelAsyncGuard::new(Arc::clone(&state));
    let mut sel = SelArmedGuard::new(self);
    poll_fn(|cx| {
      #[cfg(feature = "spin-stats")]
      {
        record_sel_async_poll();
        record_sel_into_async();
      }
      if sel.get().try_select_into(out.as_mut_ptr()) {
        // SAFETY: a successful probe initialized every field.
        return Poll::Ready(Ok(unsafe { out.assume_init_read() }));
      }
      if !sel.get().settle_closed() {
        return Poll::Ready(Err(RecvErr));
      }
      // Arm and recheck; `arm_async` publishes the wait state, fences, and
      // then probes the bitmap and every slot, so a producer that raced the
      // registration is caught there. A pre-arm spin ladder buys a shorter
      // latency on the rare cross-thread handoff but repeats the same probe
      // on every miss, and a miss is the normal case when the producer runs
      // on this same thread.
      sel.set_armed(true);
      if state.arm_async(cx.waker(), sel.get().sc_all(), || {
        sel.get().has_ready_post_barrier()
      }) {
        #[cfg(feature = "spin-stats")]
        record_sel_async_self_wake();
        cx.waker().wake_by_ref();
      }
      #[cfg(feature = "spin-stats")]
      record_sel_async_pending();
      Poll::Pending
    })
    .await
  }

  /// Asynchronously selects racing against `timer`.
  pub async fn select_with_timer<'t, TF>(
    &mut self,
    timer: TF,
  ) -> Result<SelectToken<'a>, RecvTimeoutErr>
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
  ) -> Result<SelectToken<'a>, RecvTimeoutErr> {
    self.select_with_timer(wait_wheel(dur)).await
  }

  /// Binds a coalesced UI wake adapter firing once per frame when any selected channel wakes (`#[cfg(feature = "rt")]`).
  #[cfg(feature = "rt")]
  pub fn bind_ui_wake<A: hio_trait::UiWakeAdapter + 'static>(&self, adapter: A) -> Arc<ChanUiGate> {
    self.state.bind_ui(adapter)
  }
}

impl<'a> SelBlock<'a> for Select<'a> {
  type Tok = SelectToken<'a>;

  #[inline]
  fn state_arc(&self) -> &Arc<SelState> {
    &self.state
  }

  #[inline]
  fn try_fast_tok(&mut self) -> Option<Self::Tok> {
    self.try_select_fast()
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

impl SelArmed for Select<'_> {
  /// Senders pay nothing for a bound selector until it is armed, so callers
  /// arm right before sleeping and disarm as soon as they poll again.
  fn arm_all(&mut self, armed: bool) {
    #[cfg(feature = "spin-stats")]
    record_sel_arm();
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
        // SAFETY: the receiver stays borrowed for `'a`.
        unsafe { (slot.vtable.set_armed)(slot.ptr(), armed) };
      }
    }
  }
}

impl Drop for Select<'_> {
  fn drop(&mut self) {
    let state_ptr = Arc::as_ptr(&self.state);
    for slot in &self.slot_li {
      if slot.active() {
        // SAFETY: the receiver stays borrowed throughout `Select<'a>`.
        unsafe { (slot.vtable.unbind)(slot.ptr(), state_ptr) };
      }
    }
    self.state.disarm_async();
  }
}

#[cfg(test)]
#[path = "../tests/unit/select.rs"]
mod locality_test;
