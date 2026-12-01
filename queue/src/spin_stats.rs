//! Thread-local spin, yield and grace-ladder counters for measurement builds.
//!
//! Enabled only through the `spin-stats` feature. Every counter is a thread
//! local cell, so a measuring build pays a couple of instructions per backoff
//! step and the default build pays nothing at all. `Backoff` reports its own
//! pause and yield counts here, so a caller never has to reconstruct the
//! exponential ladder from step numbers.
//!
//! The counters exist because aggregate `perf stat` cycles cannot tell waiting
//! from working: a harness reads its own thread's [`take`] and multiplies the
//! pause count by the measured pause cost on the host.

use core::cell::Cell;
use std::thread::LocalKey;

/// Counters collected by one thread.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
  /// Spin hints taken, including the spin phase of [`Backoff::snooze`](crate::Backoff::snooze).
  ///
  /// A snooze spends its first steps spinning before it escalates to a yield,
  /// so those hints belong here; the count is spin attempts, not calls.
  pub backoff_spin_calls: u64,
  /// `spin_loop` hints issued by `Backoff::spin` and by the spin phase of
  /// [`Backoff::snooze`](crate::Backoff::snooze), counted exactly.
  pub backoff_pauses: u64,
  /// Calls into `Backoff::snooze`.
  pub backoff_snooze_calls: u64,
  /// OS yields issued once `Backoff::snooze` exhausted its spin budget.
  pub backoff_yields: u64,
  /// Times the consumer found a claimed ticket without a published stamp.
  pub read_inflight_calls: u64,
  /// Re-probe pauses spent on those tickets.
  pub read_inflight_pauses: u64,
  /// Times the inflight budget ran out and the ring reported itself empty.
  pub read_inflight_exhausted: u64,
  /// Times the producer entered the full-ring grace ladder.
  pub push_grace_calls: u64,
  /// Grace iterations spent in that ladder.
  pub push_grace_steps: u64,
  /// Times the consumer's `start_read` probed the cursor.
  pub read_start_calls: u64,
  /// Times the cached view said empty, forcing an `Acquire` load of the
  /// producer-owned cursor word (one cross-core line fetch each).
  pub read_start_empty: u64,
  /// Times that refresh also said empty, so the ring reported itself empty.
  pub read_start_empty_confirmed: u64,
  /// Times the cold post-park probe reloaded the producer word unconditionally.
  pub read_final_probes: u64,
  /// Times that empty refresh found published work after all, so the cached
  /// tail had gone stale.
  pub read_start_refills: u64,
  /// Total items already available at those refills: `depth / refills` is how
  /// much a batch pop could have taken per cross-core probe.
  pub read_start_refill_depth: u64,
  /// Whole-selector polls (`try_select_into` calls).
  pub sel_polls: u64,
  /// Sweeps entered, homogeneous or per-slot.
  pub sel_sweeps: u64,
  /// Individual slot probe attempts across all sweeps.
  pub sel_probes: u64,
  /// Sweeps that won on their very first probed slot.
  pub sel_wins_at_start: u64,
  /// Winning slot indices summed, so `win_idx_sum / sweeps_won` is the mean.
  pub sel_win_idx_sum: u64,
  /// Probes spent retrying the previous winner (`hint`) before the rotation.
  pub sel_hint_probes: u64,
  /// Hint probes that won, i.e. how well the previous winner predicts.
  pub sel_hint_wins: u64,
  /// Sweeps that found no ready slot.
  pub sel_sweep_misses: u64,
  /// Selector arm sweeps (`arm_all`, one per park attempt).
  pub sel_arm_calls: u64,
  /// Async wait registrations (`arm_async`, one mutex plus a waker store each).
  pub sel_arm_async_calls: u64,
  /// Async wait deregistrations (`cancel_async`).
  pub sel_cancel_async_calls: u64,
  /// Closed-slot scans (`settle_closed`, one per failed poll).
  pub sel_settle_calls: u64,
  /// Readiness notifications pushed into the selector (`notify_sc`).
  pub sel_notify_calls: u64,
  /// Wakes taken from the selector's wait handle.
  pub sel_wake_calls: u64,
  /// `select_async` future polls (the poll closure body), so `sel_polls`
  /// divided by this is the probes one poll costs.
  pub sel_async_polls: u64,
  /// Async polls that returned `Pending` after arming.
  pub sel_async_pendings: u64,
  /// Async polls whose arm-time recheck already found readiness, i.e. polls
  /// the selector scheduled for itself with `wake_by_ref`.
  pub sel_async_self_wakes: u64,
  /// `try_select_into` calls issued by the async entry path.
  pub sel_into_async: u64,
  /// `try_select_into` calls issued by `try_select_fast` (blocking entry).
  pub sel_into_fast: u64,
  /// `try_select_into` calls issued by the public `try_select`.
  pub sel_into_try: u64,
}

thread_local! {
  static BACKOFF_SPIN_CALLS: Cell<u64> = const { Cell::new(0) };
  static BACKOFF_PAUSES: Cell<u64> = const { Cell::new(0) };
  static BACKOFF_SNOOZE_CALLS: Cell<u64> = const { Cell::new(0) };
  static BACKOFF_YIELDS: Cell<u64> = const { Cell::new(0) };
  static READ_INFLIGHT_CALLS: Cell<u64> = const { Cell::new(0) };
  static READ_INFLIGHT_PAUSES: Cell<u64> = const { Cell::new(0) };
  static READ_INFLIGHT_EXHAUSTED: Cell<u64> = const { Cell::new(0) };
  static PUSH_GRACE_CALLS: Cell<u64> = const { Cell::new(0) };
  static PUSH_GRACE_STEPS: Cell<u64> = const { Cell::new(0) };
  static READ_START_CALLS: Cell<u64> = const { Cell::new(0) };
  static READ_START_EMPTY: Cell<u64> = const { Cell::new(0) };
  static READ_START_EMPTY_CONFIRMED: Cell<u64> = const { Cell::new(0) };
  static READ_FINAL_PROBES: Cell<u64> = const { Cell::new(0) };
  static READ_START_REFILLS: Cell<u64> = const { Cell::new(0) };
  static READ_START_REFILL_DEPTH: Cell<u64> = const { Cell::new(0) };
  static SEL_POLLS: Cell<u64> = const { Cell::new(0) };
  static SEL_SWEEPS: Cell<u64> = const { Cell::new(0) };
  static SEL_PROBES: Cell<u64> = const { Cell::new(0) };
  static SEL_WINS_AT_START: Cell<u64> = const { Cell::new(0) };
  static SEL_WIN_IDX_SUM: Cell<u64> = const { Cell::new(0) };
  static SEL_HINT_PROBES: Cell<u64> = const { Cell::new(0) };
  static SEL_HINT_WINS: Cell<u64> = const { Cell::new(0) };
  static SEL_SWEEP_MISSES: Cell<u64> = const { Cell::new(0) };
  static SEL_ARM_CALLS: Cell<u64> = const { Cell::new(0) };
  static SEL_ARM_ASYNC_CALLS: Cell<u64> = const { Cell::new(0) };
  static SEL_CANCEL_ASYNC_CALLS: Cell<u64> = const { Cell::new(0) };
  static SEL_SETTLE_CALLS: Cell<u64> = const { Cell::new(0) };
  static SEL_NOTIFY_CALLS: Cell<u64> = const { Cell::new(0) };
  static SEL_WAKE_CALLS: Cell<u64> = const { Cell::new(0) };
  static SEL_ASYNC_POLLS: Cell<u64> = const { Cell::new(0) };
  static SEL_ASYNC_PENDINGS: Cell<u64> = const { Cell::new(0) };
  static SEL_ASYNC_SELF_WAKES: Cell<u64> = const { Cell::new(0) };
  static SEL_INTO_ASYNC: Cell<u64> = const { Cell::new(0) };
  static SEL_INTO_FAST: Cell<u64> = const { Cell::new(0) };
  static SEL_INTO_TRY: Cell<u64> = const { Cell::new(0) };
}

/// Reads and resets the counters of the calling thread.
pub fn take() -> Stats {
  Stats {
    backoff_spin_calls: BACKOFF_SPIN_CALLS.with(|c| c.replace(0)),
    backoff_pauses: BACKOFF_PAUSES.with(|c| c.replace(0)),
    backoff_snooze_calls: BACKOFF_SNOOZE_CALLS.with(|c| c.replace(0)),
    backoff_yields: BACKOFF_YIELDS.with(|c| c.replace(0)),
    read_inflight_calls: READ_INFLIGHT_CALLS.with(|c| c.replace(0)),
    read_inflight_pauses: READ_INFLIGHT_PAUSES.with(|c| c.replace(0)),
    read_inflight_exhausted: READ_INFLIGHT_EXHAUSTED.with(|c| c.replace(0)),
    push_grace_calls: PUSH_GRACE_CALLS.with(|c| c.replace(0)),
    push_grace_steps: PUSH_GRACE_STEPS.with(|c| c.replace(0)),
    read_start_calls: READ_START_CALLS.with(|c| c.replace(0)),
    read_start_empty: READ_START_EMPTY.with(|c| c.replace(0)),
    read_start_empty_confirmed: READ_START_EMPTY_CONFIRMED.with(|c| c.replace(0)),
    read_final_probes: READ_FINAL_PROBES.with(|c| c.replace(0)),
    read_start_refills: READ_START_REFILLS.with(|c| c.replace(0)),
    read_start_refill_depth: READ_START_REFILL_DEPTH.with(|c| c.replace(0)),
    sel_polls: SEL_POLLS.with(|c| c.replace(0)),
    sel_sweeps: SEL_SWEEPS.with(|c| c.replace(0)),
    sel_probes: SEL_PROBES.with(|c| c.replace(0)),
    sel_wins_at_start: SEL_WINS_AT_START.with(|c| c.replace(0)),
    sel_win_idx_sum: SEL_WIN_IDX_SUM.with(|c| c.replace(0)),
    sel_hint_probes: SEL_HINT_PROBES.with(|c| c.replace(0)),
    sel_hint_wins: SEL_HINT_WINS.with(|c| c.replace(0)),
    sel_sweep_misses: SEL_SWEEP_MISSES.with(|c| c.replace(0)),
    sel_arm_calls: SEL_ARM_CALLS.with(|c| c.replace(0)),
    sel_arm_async_calls: SEL_ARM_ASYNC_CALLS.with(|c| c.replace(0)),
    sel_cancel_async_calls: SEL_CANCEL_ASYNC_CALLS.with(|c| c.replace(0)),
    sel_settle_calls: SEL_SETTLE_CALLS.with(|c| c.replace(0)),
    sel_notify_calls: SEL_NOTIFY_CALLS.with(|c| c.replace(0)),
    sel_wake_calls: SEL_WAKE_CALLS.with(|c| c.replace(0)),
    sel_async_polls: SEL_ASYNC_POLLS.with(|c| c.replace(0)),
    sel_async_pendings: SEL_ASYNC_PENDINGS.with(|c| c.replace(0)),
    sel_async_self_wakes: SEL_ASYNC_SELF_WAKES.with(|c| c.replace(0)),
    sel_into_async: SEL_INTO_ASYNC.with(|c| c.replace(0)),
    sel_into_fast: SEL_INTO_FAST.with(|c| c.replace(0)),
    sel_into_try: SEL_INTO_TRY.with(|c| c.replace(0)),
  }
}

#[inline]
fn bump(cell: &'static LocalKey<Cell<u64>>, add: u64) {
  cell.with(|c| c.set(c.get().wrapping_add(add)));
}

/// Records one `Backoff::spin` call and its pause hint count.
#[inline]
pub fn record_spin(pauses: u32) {
  bump(&BACKOFF_SPIN_CALLS, 1);
  bump(&BACKOFF_PAUSES, u64::from(pauses));
}

/// Records one `Backoff::snooze` call.
#[inline]
pub fn record_snooze() {
  bump(&BACKOFF_SNOOZE_CALLS, 1);
}

/// Records one OS yield from `Backoff::snooze`.
#[inline]
pub fn record_yield() {
  bump(&BACKOFF_YIELDS, 1);
}

/// Records one consumer inflight re-probe and the pauses it spent.
#[inline]
pub fn record_read_inflight(pauses: u32, exhausted: bool) {
  bump(&READ_INFLIGHT_CALLS, 1);
  bump(&READ_INFLIGHT_PAUSES, u64::from(pauses));
  if exhausted {
    bump(&READ_INFLIGHT_EXHAUSTED, 1);
  }
}

/// Records one entry into the producer's full-ring grace ladder.
#[inline]
pub fn record_push_grace_call() {
  bump(&PUSH_GRACE_CALLS, 1);
}

/// Records one grace iteration of that ladder.
#[inline]
pub fn record_push_grace_step() {
  bump(&PUSH_GRACE_STEPS, 1);
}

/// Records one `start_read` probe of the cursor.
#[inline]
pub fn record_read_start() {
  bump(&READ_START_CALLS, 1);
}

/// Records one empty cached view, which forces a producer-cursor refresh.
#[inline]
pub fn record_read_start_empty() {
  bump(&READ_START_EMPTY, 1);
}

/// Records one refresh that confirmed the ring was empty.
#[inline]
pub fn record_read_start_empty_confirmed() {
  bump(&READ_START_EMPTY_CONFIRMED, 1);
}

/// Records one unconditional producer-word reload from the post-park probe.
#[inline]
pub fn record_read_final_probe() {
  bump(&READ_FINAL_PROBES, 1);
}

/// Records one stale cached view that a producer-cursor refresh repaired.
#[inline]
pub fn record_read_start_refill(depth: u32) {
  bump(&READ_START_REFILLS, 1);
  bump(&READ_START_REFILL_DEPTH, u64::from(depth));
}

/// Records one whole-selector poll.
#[inline]
pub fn record_sel_poll() {
  bump(&SEL_POLLS, 1);
}

/// Records one sweep entry.
#[inline]
pub fn record_sel_sweep() {
  bump(&SEL_SWEEPS, 1);
}

/// Records slot probe attempts.
#[inline]
pub fn record_sel_probes(cnt: u64) {
  bump(&SEL_PROBES, cnt);
}

/// Records a probe of the previous winner ahead of the rotation.
#[inline]
pub fn record_sel_hint_probe() {
  bump(&SEL_HINT_PROBES, 1);
}

/// Records a hint probe that won.
#[inline]
pub fn record_sel_hint_win() {
  bump(&SEL_HINT_WINS, 1);
}

/// Records a sweep that found no ready slot.
#[inline]
pub fn record_sel_miss() {
  bump(&SEL_SWEEP_MISSES, 1);
}

/// Records a winning sweep and the slot that won it.
#[inline]
pub fn record_sel_win(idx: usize, start_idx: usize) {
  if idx == start_idx {
    bump(&SEL_WINS_AT_START, 1);
  }
  bump(&SEL_WIN_IDX_SUM, idx as u64);
}

/// Records one selector arm sweep.
#[inline]
pub fn record_sel_arm() {
  bump(&SEL_ARM_CALLS, 1);
}

/// Records one async wait registration.
#[inline]
pub fn record_sel_arm_async() {
  bump(&SEL_ARM_ASYNC_CALLS, 1);
}

/// Records one async wait deregistration.
#[inline]
pub fn record_sel_cancel_async() {
  bump(&SEL_CANCEL_ASYNC_CALLS, 1);
}

/// Records one closed-slot scan.
#[inline]
pub fn record_sel_settle() {
  bump(&SEL_SETTLE_CALLS, 1);
}

/// Records one readiness notification pushed into the selector.
#[inline]
pub fn record_sel_notify() {
  bump(&SEL_NOTIFY_CALLS, 1);
}

/// Records one wake taken from the selector's wait handle.
#[inline]
pub fn record_sel_wake() {
  bump(&SEL_WAKE_CALLS, 1);
}

/// Records one `select_async` future poll.
#[inline]
pub fn record_sel_async_poll() {
  bump(&SEL_ASYNC_POLLS, 1);
}

/// Records one async poll that armed and returned `Pending`.
#[inline]
pub fn record_sel_async_pending() {
  bump(&SEL_ASYNC_PENDINGS, 1);
}

/// Records one async poll that armed and immediately woke itself again.
#[inline]
pub fn record_sel_async_self_wake() {
  bump(&SEL_ASYNC_SELF_WAKES, 1);
}

/// Records one `try_select_into` from the async entry path.
#[inline]
pub fn record_sel_into_async() {
  bump(&SEL_INTO_ASYNC, 1);
}

/// Records one `try_select_into` from `try_select_fast`.
#[inline]
pub fn record_sel_into_fast() {
  bump(&SEL_INTO_FAST, 1);
}

/// Records one `try_select_into` from the public `try_select`.
#[inline]
pub fn record_sel_into_try() {
  bump(&SEL_INTO_TRY, 1);
}
