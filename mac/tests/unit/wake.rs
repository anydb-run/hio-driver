use hio_trait::DriverCfg;

use super::*;
use crate::kqueue::MacDriver;

/// After `wake()` succeeds, the gate must already be `NOTIFIED` so a later
/// `start_wake()` returns `true` immediately without waiting on `PENDING`.
#[test]
fn wake_confirms_notified_state() {
  let (_driver, wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  assert!(!wake.reset_to_idle());
  wake.wake().expect("wake");
  assert!(
    wake.inner.gate.start_wake(),
    "after wake succeeds, start_wake must return true immediately"
  );
}
