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

/// A forced `GETEVENTS` enter on an `SQPOLL` ring must actually enter the
/// kernel instead of short-circuiting with `Ok(0)` on an invalid descriptor.
#[test]
fn sqpoll_force_getevents_enters_kernel() {
  let cfg = DriverCfg::new().with_poll_mode(PollMode::SqPoll { idle_us: 10_000 });
  let Ok(mut ring) = RawRing::new(&cfg) else {
    return;
  };
  if !ring.is_sqpoll() {
    return;
  }
  let saved_fd = ring.enter_fd;
  let saved_reg = ring.ring_registered;
  ring.enter_fd = -1;
  ring.ring_registered = false;
  let res = ring.submit_inner(0, Some(Duration::ZERO), true);
  ring.enter_fd = saved_fd;
  ring.ring_registered = saved_reg;
  let err = res.expect_err("force_getevents must enter the kernel on SQPOLL");
  assert_eq!(
    err.raw_os_error(),
    Some(libc::EBADF),
    "unexpected errno from forced SQPOLL enter"
  );
}

/// Explicit `SQPOLL` and `IOPOLL` requests must fail fast with the kernel
/// error instead of falling back to interrupt mode.
#[test]
fn explicit_poll_mode_fails_fast_without_interrupt_fallback() {
  for (poll_mode, flag_bit, errno) in [
    (
      PollMode::SqPoll { idle_us: 1_000 },
      IORING_SETUP_SQPOLL,
      libc::EPERM,
    ),
    (
      PollMode::SqPoll { idle_us: 1_000 },
      IORING_SETUP_SQPOLL,
      libc::EINVAL,
    ),
    (PollMode::IoPoll, IORING_SETUP_IOPOLL, libc::EINVAL),
    (PollMode::IoPoll, IORING_SETUP_IOPOLL, libc::EPERM),
  ] {
    let cfg = DriverCfg::new().with_poll_mode(poll_mode);
    let mut seen_li = Vec::new();
    let err = negotiate_setup(&cfg, |flag, _, _| {
      seen_li.push(flag);
      Err::<(), _>(IoError::from(io::Error::from_raw_os_error(errno)))
    })
    .expect_err("explicit poll mode must not fall back");
    assert_eq!(err.raw_os_error(), Some(errno));
    assert!(!seen_li.is_empty());
    assert!(
      seen_li.iter().all(|flag| flag & flag_bit != 0),
      "poll mode {poll_mode:?} fell back to interrupt flags: {seen_li:?}"
    );
  }
}

/// An explicit setup tier must try exactly that tier and return its error
/// without downgrading to a lower tier or bare setup.
#[test]
fn explicit_setup_tier_fails_fast_without_downgrade() {
  for tier in SetupTier::Auto.fallback_li() {
    let cfg = DriverCfg::new().with_setup_tier(*tier);
    let mut call_cnt = 0usize;
    let err = negotiate_setup(&cfg, |flag, _, _| {
      call_cnt += 1;
      assert_eq!(
        flag & tier_flag(*tier),
        tier_flag(*tier),
        "must try exact tier {tier:?}"
      );
      Err::<(), _>(IoError::from(io::Error::from_raw_os_error(libc::EINVAL)))
    })
    .expect_err("explicit tier must fail fast");
    assert_eq!(err.raw_os_error(), Some(libc::EINVAL));
    assert_eq!(call_cnt, 1, "explicit tier {tier:?} must not fall back");
  }
}

/// `SetupTier::Auto` with `PollMode::Interrupt` preserves version probing
/// across tiers on `EINVAL`.
#[test]
fn auto_interrupt_probes_lower_tiers_on_einval() {
  let cfg = DriverCfg::new();
  let mut call_cnt = 0usize;
  let ((), tier) = negotiate_setup(&cfg, |flag, _, _| {
    call_cnt += 1;
    if flag & IORING_SETUP_COOP_TASKRUN != 0 {
      Ok(())
    } else {
      Err(IoError::from(io::Error::from_raw_os_error(libc::EINVAL)))
    }
  })
  .expect("auto interrupt should probe down to portable");
  assert_eq!(tier, SetupTier::Portable);
  assert_eq!(call_cnt, 4);
}
