#![cfg(all(target_os = "linux", feature = "net"))]
#![cfg(not(miri))]

//! Opt-in `IORING_REGISTER_NAPI` lifecycle.
//!
//! Registration is best effort: a kernel without the command reports that NAPI
//! busy polling is unavailable and the loop keeps its interrupt-driven path,
//! while a kernel that accepts it must report the registration as active and
//! drop it again with the ring.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
pub mod support;

use std::{thread, time::Duration};

use hio_trait::{DriverCfg, IoDriver};
use support::{new_driver, new_driver_with};

/// A requested NAPI registration is attempted at construction and the effective
/// flag follows the kernel answer.
#[test]
fn a_construction_request_reports_the_effective_napi_flag() {
  let cfg = DriverCfg::new().with_napi(true).with_net_busy_poll_us(20);
  let Some(driver) = new_driver_with(&cfg) else {
    return;
  };
  let cfg = driver.cfg();
  assert_eq!(
    cfg.napi,
    driver.cap().napi,
    "the effective configuration and capability must agree"
  );
  assert_eq!(
    cfg.net_busy_poll_us,
    if cfg.napi { 20 } else { 0 },
    "a rejected registration leaves no network poll budget in force"
  );
}

#[test]
fn napi_registration_is_opt_in_and_idempotent() {
  let Some(driver) = new_driver() else {
    return;
  };
  match driver.register_napi(50) {
    Ok(true) => {
      // A second request keeps the existing registration instead of stacking
      // another one, and the drop of the driver unregisters it.
      assert!(driver.register_napi(50).expect("second registration"));
    }
    // A kernel without the command keeps the interrupt path; the caller must
    // be able to tell that busy polling was not enabled.
    Ok(false) => {}
    Err(err)
      if matches!(
        err.raw_os_error(),
        Some(libc::EPERM | libc::EACCES | libc::ENOSYS | libc::EINVAL)
      ) =>
    {
      eprintln!("NAPI registration refused: {err}");
    }
    Err(err) => panic!("unexpected NAPI registration result: {err}"),
  }
  // Dropping the driver leaves the ring without NAPI state; the test passes if
  // the unregister path does not panic.
  thread::sleep(Duration::from_millis(1));
  drop(driver);
}
