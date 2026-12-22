//! In-crate assertion of the wake handle.
//!
//! `WakeInner` is private, so the thread bounds of the shared wake state are
//! pinned from inside the crate.

use hio_trait::DriverCfg;

use super::*;
use crate::iocp::WinDriver;

fn assert_send_sync<T: Send + Sync>() {}

#[test]
fn wake_handle_send_sync() {
  assert_send_sync::<WakeInner>();
  assert_send_sync::<WinWake>();
}

/// After `wake()` succeeds, the gate must already be `NOTIFIED` so a later
/// `start_wake()` returns `true` immediately without waiting on `PENDING`.
#[test]
fn wake_confirms_notified_state() {
  let (_driver, wake) = WinDriver::new(&DriverCfg::new()).expect("create the Windows driver");
  assert!(!wake.reset_to_idle());
  wake.wake().expect("wake");
  assert_eq!(wake.post_cnt(), 1);
  assert!(
    wake.inner.gate.start_wake(),
    "after wake succeeds, start_wake must return true immediately"
  );
}
