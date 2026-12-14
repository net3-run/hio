#![cfg(target_os = "linux")]
#![cfg(not(miri))]

//! Setup tiers and polling fallbacks of the completion backend.
//!
//! The pure chain is checked first, then a real ring is built at each explicit
//! tier. A kernel that refuses a tier must report the lower tier it settled on,
//! and a refused `SQPOLL` or `IOPOLL` request must leave the loop on the
//! interrupt path instead of failing construction.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
use std::rc::Rc;

use hio_trait::{
  DriverCfg, ErrorKind, IoDriver, PollMode, SetupTier,
  SetupTier::{Portable, SingleIssuer, Taskrun, TaskrunNoSqarray},
};
use hio_uring::UringDriver;

/// Creates one completion-loop driver, or `None` when the host cannot run it.
fn new_driver(cfg: &DriverCfg) -> Option<Rc<UringDriver>> {
  match UringDriver::new(cfg) {
    Ok((driver, _wake)) => Some(driver),
    Err(err)
      if matches!(
        err.kind(),
        ErrorKind::Unsupported | ErrorKind::PermissionDenied
      ) || matches!(
        err.raw_os_error(),
        Some(libc::ENOSYS | libc::EPERM | libc::EACCES | libc::ENOMEM)
      ) =>
    {
      eprintln!("skipping io_uring: {err}");
      None
    }
    Err(err) => panic!("io_uring driver creation failed: {err}"),
  }
}

#[test]
fn the_fallback_chain_is_ordered_and_unique() {
  let chain = SetupTier::Auto.fallback_li();
  assert_eq!(chain.len(), 4, "one entry per concrete tier");
  assert_eq!(chain[0], SingleIssuer, "the chain starts at the best tier");
  assert_eq!(chain[3], Portable, "the chain ends at the baseline");
  for pair in chain.windows(2) {
    assert_ne!(pair[0], pair[1], "a tier must not repeat");
  }
  assert!(
    !chain.contains(&SetupTier::Auto),
    "the automatic request is not a concrete tier"
  );

  // An explicit tier pins a ceiling and keeps the same tail.
  for (idx, tier) in chain.iter().enumerate() {
    let sub = tier.fallback_li();
    assert_eq!(sub, &chain[idx..], "tier {tier:?} starts its own sub-chain");
  }
}

#[test]
fn an_explicit_tier_never_reports_a_higher_one() {
  let Some(_) = new_driver(&DriverCfg::new()) else {
    return;
  };
  for tier in [SingleIssuer, Taskrun, TaskrunNoSqarray, Portable] {
    let cfg = DriverCfg::new().with_setup_tier(tier);
    let Some(driver) = new_driver(&cfg) else {
      return;
    };
    let actual = driver.cfg();
    assert!(
      tier.fallback_li().contains(&actual.setup_tier),
      "tier {tier:?} settled on {:?}, which is not in its chain",
      actual.setup_tier
    );
    assert!(actual.sq_cap > 0, "the ring kept a zero depth");
    assert!(actual.cq_mult >= 1, "the completion depth shrank to zero");
    assert_eq!(
      actual.sq_cap,
      actual.sq_cap.next_power_of_two(),
      "the kernel depth stays a power of two"
    );
  }
}

#[test]
fn a_requested_kernel_poll_mode_falls_back_to_interrupt() {
  let Some(_) = new_driver(&DriverCfg::new()) else {
    return;
  };

  let sq = DriverCfg::new().with_poll_mode(PollMode::SqPoll { idle_us: 1_000 });
  if let Some(driver) = new_driver(&sq) {
    let cfg = driver.cfg();
    assert!(
      matches!(cfg.poll_mode, PollMode::SqPoll { .. } | PollMode::Interrupt),
      "SQPOLL must succeed or fall back, not become {:?}",
      cfg.poll_mode
    );
    assert_eq!(
      driver.cap().sqpoll,
      cfg.poll_mode.is_sq_poll(),
      "the capability bit follows the accepted setup flag"
    );
  }

  // User-space busy polling needs no setup flag; it survives a rejected NAPI.
  let busy = DriverCfg::new().with_poll_mode(PollMode::BusyPoll { us: 20 });
  if let Some(driver) = new_driver(&busy) {
    let cfg = driver.cfg();
    assert_eq!(cfg.poll_mode, PollMode::BusyPoll { us: 20 });
    assert_eq!(cfg.napi, driver.cap().napi);
    assert_eq!(
      cfg.net_busy_poll_us,
      if cfg.napi { 20 } else { 0 },
      "the reported budget follows the accepted NAPI registration"
    );
  }

  #[cfg(feature = "fs")]
  {
    let io = DriverCfg::new().with_poll_mode(PollMode::IoPoll);
    if let Some(driver) = new_driver(&io) {
      let cfg = driver.cfg();
      assert!(
        matches!(cfg.poll_mode, PollMode::IoPoll | PollMode::Interrupt),
        "IOPOLL must succeed or fall back, not become {:?}",
        cfg.poll_mode
      );
      assert_eq!(
        driver.cap().iopoll,
        matches!(cfg.poll_mode, PollMode::IoPoll),
        "the capability bit follows the accepted setup flag"
      );
    }
  }
}

/// A zero geometry is rejected before any kernel probe or ring setup.
#[test]
fn an_invalid_geometry_is_rejected_before_setup() {
  for cfg in [
    DriverCfg::new().with_sq_cap(0),
    DriverCfg::new().with_cq_mult(0),
  ] {
    match UringDriver::new(&cfg) {
      Ok(_) => panic!("an invalid driver configuration was accepted"),
      Err(err) => assert_eq!(err.kind(), ErrorKind::InvalidInput),
    }
  }
}
