#![cfg(target_os = "linux")]
#![cfg(not(miri))]

//! Setup tiers and polling modes of the completion backend.
//!
//! The pure chain is checked first, then a real ring is built at each explicit
//! tier and poll mode. An explicit tier or kernel poll mode never silently
//! downgrades when the host accepts it.

pub mod support;

use hio_trait::{
  DriverCfg, ErrorKind, IoDriver, PollMode, SetupTier,
  SetupTier::{Portable, SingleIssuer, Taskrun, TaskrunNoSqarray},
};
use hio_uring::UringDriver;
use support::{new_driver, new_driver_with};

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
fn an_explicit_tier_keeps_the_requested_tier() {
  let Some(_) = new_driver() else {
    return;
  };
  for tier in [SingleIssuer, Taskrun, TaskrunNoSqarray, Portable] {
    let cfg = DriverCfg::new().with_setup_tier(tier);
    let Some(driver) = new_driver_with(&cfg) else {
      return;
    };
    let actual = driver.cfg();
    assert_eq!(
      actual.setup_tier, tier,
      "explicit tier {tier:?} must not silently downgrade to {:?}",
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
fn a_requested_kernel_poll_mode_does_not_downgrade() {
  let Some(_) = new_driver() else {
    return;
  };

  let sq = DriverCfg::new().with_poll_mode(PollMode::SqPoll { idle_us: 1_000 });
  if let Some(driver) = new_driver_with(&sq) {
    let cfg = driver.cfg();
    assert!(
      cfg.poll_mode.is_sq_poll(),
      "SQPOLL must succeed or return an error, not become {:?}",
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
  if let Some(driver) = new_driver_with(&busy) {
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
    if let Some(driver) = new_driver_with(&io) {
      let cfg = driver.cfg();
      assert_eq!(
        cfg.poll_mode,
        PollMode::IoPoll,
        "IOPOLL must succeed or return an error, not become {:?}",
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
