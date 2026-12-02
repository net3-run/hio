use super::*;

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
/// microseconds, and a zero budget still asks for one millisecond.
#[test]
fn sq_poll_idle_budget_rounds_up_to_ms() {
  assert_eq!(sq_idle_ms(0), 1);
  assert_eq!(sq_idle_ms(1), 1);
  assert_eq!(sq_idle_ms(1_000), 1);
  assert_eq!(sq_idle_ms(1_001), 2);
  assert_eq!(sq_idle_ms(2_500), 3);
}
