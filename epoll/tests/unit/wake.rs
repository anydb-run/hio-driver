use super::*;

/// After `wake()` succeeds, the gate must already be `NOTIFIED` so a later
/// `start_wake()` returns `true` immediately without waiting on `PENDING`.
#[test]
fn wake_confirms_notified_state() {
  let wake = EpollWake::new().expect("epoll wake");
  assert!(!wake.reset_to_idle());
  wake.wake().expect("wake");
  assert!(
    wake.inner.gate.start_wake(),
    "after wake succeeds, start_wake must return true immediately"
  );
  // Drain and confirm a subsequent wake also returns cleanly without error.
  wake.drain();
  assert!(wake.reset_to_idle());
  assert!(!wake.reset_to_idle());
  wake.wake().expect("second wake");
  assert!(
    wake.inner.gate.start_wake(),
    "after second wake succeeds, start_wake must return true immediately"
  );
}
