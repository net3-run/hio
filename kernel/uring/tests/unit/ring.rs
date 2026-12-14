use super::*;

/// An idle ring with nothing to submit and no wait reports no accepted entry
/// through a real kernel ring.
#[test]
fn idle_submit_reports_nothing_accepted() {
  let Ok(mut ring) = RawRing::new(&DriverCfg::new()) else {
    return;
  };
  assert_eq!(
    ring.submit_and_wait(0, None).expect("idle submit"),
    0,
    "an idle ring must accept no entry"
  );
}

/// A tier never mixes the two mutually exclusive taskrun modes.
#[test]
fn tier_never_mixes_taskrun_mode() {
  for tier in SetupTier::Auto.fallback_li() {
    let flag = tier_flag(*tier);
    assert!(
      flag & IORING_SETUP_COOP_TASKRUN == 0 || flag & IORING_SETUP_DEFER_TASKRUN == 0,
      "tier {tier:?} mixes cooperative and deferred taskrun"
    );
  }
}

/// The kernel field is milliseconds while the configuration carries
/// microseconds; a zero budget is rejected by `DriverCfg::validate`, so the
/// conversion only rounds up.
#[test]
fn sq_poll_idle_budget_rounds_up_to_ms() {
  assert_eq!(sq_idle_ms(1), 1);
  assert_eq!(sq_idle_ms(1_000), 1);
  assert_eq!(sq_idle_ms(1_001), 2);
  assert_eq!(sq_idle_ms(2_500), 3);
}

/// The completion multiple is the smallest whole cover of the negotiated
/// completion depth, including the one-entry ring where a plain division would
/// round down to zero.
#[test]
fn cq_mult_covers_completions_without_rounding_to_zero() {
  use crate::cancel::cancel_flush_threshold;

  for sq_cap in [1, 2, 8] {
    let Ok(ring) = RawRing::new(&DriverCfg::new().with_sq_cap(sq_cap)) else {
      return;
    };
    assert_eq!(
      ring.sq_cap(),
      sq_cap,
      "the kernel keeps the requested depth"
    );
    let mult = ring.cq_mult();
    let sq = u64::from(ring.sq_cap());
    let cq = u64::from(ring.cq_cap());
    assert!(
      u64::from(mult) * sq >= cq,
      "the cover holds the completions"
    );
    assert!(
      u64::from(mult - 1) * sq < cq,
      "one multiple less does not cover the completions"
    );
  }
  assert_eq!(cancel_flush_threshold(1), 1);
  assert_eq!(cancel_flush_threshold(2), 1);
  assert_eq!(cancel_flush_threshold(3), 2);
  assert_eq!(cancel_flush_threshold(8), 4);
}
