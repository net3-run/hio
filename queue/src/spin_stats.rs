//! Thread-local spin, yield and grace-ladder counters for measurement builds.
//!
//! Enabled only through the `spin-stats` feature. Every counter lives in one
//! thread-local [`Stats`] cell, so a measuring build pays a couple of
//! instructions per backoff step and the default build pays nothing at all.
//! `Backoff` reports its own pause and yield counts here, so a caller never has
//! to reconstruct the exponential ladder from step numbers.
//!
//! The counters exist because aggregate `perf stat` cycles cannot tell waiting
//! from working: a harness reads its own thread's [`take`] and multiplies the
//! pause count by the measured pause cost on the host.

use core::cell::Cell;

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
  /// Times the cold post-park probe reloaded the producer word unconditionally.
  pub read_final_probes: u64,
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
  static STATS: Cell<Stats> = Cell::new(Stats::default());
}

/// Adds to one or more counters of the calling thread in a single TLS access.
macro_rules! bump {
  ($($field:ident += $add:expr);+ $(;)?) => {
    STATS.with(|cell| {
      let mut stats = cell.get();
      $(stats.$field = stats.$field.wrapping_add($add);)+
      cell.set(stats);
    });
  };
}

/// Reads and resets the counters of the calling thread.
pub fn take() -> Stats {
  STATS.with(|cell| cell.replace(Stats::default()))
}

/// Records one `Backoff::spin` call and its pause hint count.
#[inline]
pub fn record_spin(pauses: u32) {
  bump!(backoff_spin_calls += 1; backoff_pauses += u64::from(pauses));
}

/// Records one `Backoff::snooze` call.
#[inline]
pub fn record_snooze() {
  bump!(backoff_snooze_calls += 1);
}

/// Records one OS yield from `Backoff::snooze`.
#[inline]
pub fn record_yield() {
  bump!(backoff_yields += 1);
}

/// Records one consumer inflight re-probe and the pauses it spent.
#[inline]
pub fn record_read_inflight(pauses: u32, exhausted: bool) {
  bump!(
    read_inflight_calls += 1;
    read_inflight_pauses += u64::from(pauses);
  );
  if exhausted {
    bump!(read_inflight_exhausted += 1);
  }
}

/// Records one unconditional producer-word reload from the post-park probe.
#[inline]
pub fn record_read_final_probe() {
  bump!(read_final_probes += 1);
}

/// Records one whole-selector poll.
#[inline]
pub fn record_sel_poll() {
  bump!(sel_polls += 1);
}

/// Records one sweep entry.
#[inline]
pub fn record_sel_sweep() {
  bump!(sel_sweeps += 1);
}

/// Records slot probe attempts.
#[inline]
pub fn record_sel_probes(cnt: u64) {
  bump!(sel_probes += cnt);
}

/// Records a probe of the previous winner ahead of the rotation.
#[inline]
pub fn record_sel_hint_probe() {
  bump!(sel_hint_probes += 1);
}

/// Records a hint probe that won.
#[inline]
pub fn record_sel_hint_win() {
  bump!(sel_hint_wins += 1);
}

/// Records a sweep that found no ready slot.
#[inline]
pub fn record_sel_miss() {
  bump!(sel_sweep_misses += 1);
}

/// Records a winning sweep and the slot that won it.
#[inline]
pub fn record_sel_win(idx: usize, start_idx: usize) {
  if idx == start_idx {
    bump!(sel_wins_at_start += 1);
  }
  bump!(sel_win_idx_sum += idx as u64);
}

/// Records one selector arm sweep.
#[inline]
pub fn record_sel_arm() {
  bump!(sel_arm_calls += 1);
}

/// Records one async wait registration.
#[inline]
pub fn record_sel_arm_async() {
  bump!(sel_arm_async_calls += 1);
}

/// Records one async wait deregistration.
#[inline]
pub fn record_sel_cancel_async() {
  bump!(sel_cancel_async_calls += 1);
}

/// Records one closed-slot scan.
#[inline]
pub fn record_sel_settle() {
  bump!(sel_settle_calls += 1);
}

/// Records one readiness notification pushed into the selector.
#[inline]
pub fn record_sel_notify() {
  bump!(sel_notify_calls += 1);
}

/// Records one wake taken from the selector's wait handle.
#[inline]
pub fn record_sel_wake() {
  bump!(sel_wake_calls += 1);
}

/// Records one `select_async` future poll.
#[inline]
pub fn record_sel_async_poll() {
  bump!(sel_async_polls += 1);
}

/// Records one async poll that armed and returned `Pending`.
#[inline]
pub fn record_sel_async_pending() {
  bump!(sel_async_pendings += 1);
}

/// Records one async poll that armed and immediately woke itself again.
#[inline]
pub fn record_sel_async_self_wake() {
  bump!(sel_async_self_wakes += 1);
}

/// Records one `try_select_into` from the async entry path.
#[inline]
pub fn record_sel_into_async() {
  bump!(sel_into_async += 1);
}

/// Records one `try_select_into` from `try_select_fast`.
#[inline]
pub fn record_sel_into_fast() {
  bump!(sel_into_fast += 1);
}

/// Records one `try_select_into` from the public `try_select`.
#[inline]
pub fn record_sel_into_try() {
  bump!(sel_into_try += 1);
}
