//! Shut-down signal state against a handle released late.
//!
//! `WinDriver::drop` shuts the loop's signal state down while the inner cell
//! is still alive, so a handle dropped afterwards reaches `SignalState::release`
//! with every counter already at zero. The release must be inert instead of
//! underflowing, and the process-wide registry must stay at zero.

use std::{
  future::Future,
  pin::pin,
  task::{Context, Waker},
};

use hio_trait::DriverCfg;

use super::*;

/// Opens an interrupt handle on a fresh loop.
fn open_interrupt(driver: &WinDriver) -> WinSignal {
  driver
    .signal_open(SignalKind::Interrupt.as_set())
    .expect("the loop opens an interrupt handle")
}

#[test]
fn late_handle_release_after_shutdown_is_inert() {
  let (driver, _wake) = WinDriver::new(&DriverCfg::new()).expect("create the driver");
  let sig = open_interrupt(&driver);

  // Park a waker in the slot exactly like a pending `signal_next`. The future
  // leaves its scope before the handle, so its guard runs in the shutdown
  // window and must find the slot already closed.
  let waker_li = {
    let mut next = pin!(driver.signal_next(&sig));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(
      next.as_mut().poll(&mut cx).is_pending(),
      "an idle watch parks the wait"
    );
    let waker_li = driver.inner().borrow_mut().signal.shutdown();
    assert!(!waker_li.is_empty(), "the parked waker leaves the slot");
    waker_li
  };
  drop(waker_li);
  // The driver is still alive, which is the window the old release underflowed.
  drop(sig);

  {
    let inner = driver.inner().borrow();
    assert_eq!(inner.signal.armed_cnt, 0, "no handle stays armed");
    assert!(
      inner.signal.kind_cnt.iter().all(|&cnt| cnt == 0),
      "every per-kind count returns to zero"
    );
    assert!(!inner.signal.is_active(), "the loop stops draining signals");
  }
  assert_eq!(
    simulate_ctrl_event(CTRL_C_EVENT),
    None,
    "the global count returned to zero instead of wrapping"
  );
  assert_eq!(
    simulate_ctrl_event(CTRL_C_EVENT),
    None,
    "a repeated event still finds no subscriber"
  );

  // A later loop must still be able to subscribe, proving the shared count has
  // not been corrupted by the late release.
  let (driver2, _wake2) = WinDriver::new(&DriverCfg::new()).expect("create the second driver");
  let sig2 = open_interrupt(&driver2);
  assert_eq!(
    simulate_ctrl_event(CTRL_C_EVENT),
    Some(SignalKind::Interrupt),
    "the global count rises again"
  );
  driver2
    .signal_close(sig2)
    .expect("the second handle closes cleanly");
  assert_eq!(
    simulate_ctrl_event(CTRL_C_EVENT),
    None,
    "closing the second handle clears the global count"
  );
  drop(driver2);
}
