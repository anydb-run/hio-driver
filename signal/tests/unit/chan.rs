use core::future::pending;
use std::rc::Rc;

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

use super::*;

/// A full bounded queue suspends the bridge instead of ending it.
#[test]
fn forward_applies_backpressure() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (tx, mut rx) = mpsc::bounded_async(1);

  let mut seq = 0u64;
  let src = async move || {
    seq += 1;
    if seq <= 2 {
      Some(seq)
    } else {
      pending::<()>().await;
      None
    }
  };
  let handle = {
    let _guard = exec.ctx().enter();
    hio_exec::spawn_local(forward(src, tx))
  };
  // The first send fills the slot, the second suspends.
  exec.ctx().drive_until_idle();
  assert!(
    !handle.is_finished(),
    "a full queue must not end the bridge"
  );

  assert_eq!(exec.block_on(rx.recv()).expect("first"), 1);
  assert_eq!(exec.block_on(rx.recv()).expect("second"), 2);
  assert!(!handle.is_finished());
}
