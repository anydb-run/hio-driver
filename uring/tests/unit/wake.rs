use std::time::Duration;

use hio_trait::{DriverCfg, IoDriver, RemoteWake};

use super::*;
use crate::uring::{UringDriver, abi::op_code};

/// A single cross-core `wake_from_core` never triggers both `MSG_RING` and
/// `eventfd` completions.
#[test]
fn wake_from_core_never_double_wakes() {
  let Ok((target, wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let Ok((source, _src_wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  if !target.supports_op(op_code::OP_MSG_RING) || !source.supports_op(op_code::OP_MSG_RING) {
    return;
  }
  wake.wake_from_core(CoreId(0)).expect("cross-core wake");
  source.flush_submit().expect("flush source ring");
  target
    .submit_wait(Some(Duration::from_millis(50)))
    .expect("wait on target ring");

  let msg_cnt = target.msg_wake_cnt();
  let ev_cnt = target.event_wake_cnt();
  assert!(
    msg_cnt == 1 && ev_cnt == 0,
    "expected single MSG_RING wake, got msg={msg_cnt} event={ev_cnt}"
  );
  assert!(
    source.inner.borrow().pending_msg_target_li.is_empty(),
    "pending msg targets must clear once consumed"
  );
}

/// If a post-push `submit` fails on the source ring, `wake_from_core` returns
/// the error without falling back to `eventfd` and retains the target handle.
#[test]
fn post_push_error_never_falls_back_to_eventfd() {
  let Ok((target, wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let Ok((source, _src_wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  if !target.supports_op(op_code::OP_MSG_RING) || !source.supports_op(op_code::OP_MSG_RING) {
    return;
  }
  let (saved_fd, saved_reg) = {
    let mut inner = source.inner.borrow_mut();
    let pair = (inner.ring.enter_fd, inner.ring.ring_registered);
    inner.ring.enter_fd = -1;
    inner.ring.ring_registered = false;
    pair
  };

  let err = wake
    .wake_from_core(CoreId(0))
    .expect_err("poisoned source ring must report submit error");
  assert_eq!(err.raw_os_error(), Some(libc::EBADF));
  assert_eq!(
    source.inner.borrow().pending_msg_target_li.len(),
    1,
    "unconsumed target handle must stay retained"
  );

  // Restore the source ring and flush; target must observe only MSG_RING, no eventfd.
  {
    let mut inner = source.inner.borrow_mut();
    inner.ring.enter_fd = saved_fd;
    inner.ring.ring_registered = saved_reg;
  }
  source.flush_submit().expect("flush restored source ring");
  target
    .submit_wait(Some(Duration::from_millis(50)))
    .expect("target wait after restored flush");
  assert_eq!(
    target.event_wake_cnt(),
    0,
    "post-push error must never double-wake via eventfd"
  );
  assert_eq!(
    target.msg_wake_cnt(),
    1,
    "queued MSG_RING must still arrive"
  );
  assert!(
    source.inner.borrow().pending_msg_target_li.is_empty(),
    "retained target must release once submitted"
  );
}

/// Without an inner `WakeGate`, repeated wakes deliver directly to `eventfd`
/// and `close()` latches both wake paths as idempotent no-ops.
#[test]
fn wake_delivers_directly_and_close_latches() {
  let Ok((target, wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  wake.wake().expect("first direct wake");
  wake.wake().expect("second direct wake");
  target
    .submit_wait(Some(Duration::from_millis(50)))
    .expect("wait on target ring");
  assert!(target.event_wake_cnt() >= 1);

  let ev_before = target.event_wake_cnt();
  let msg_before = target.msg_wake_cnt();
  wake.close();
  wake.wake().expect("closed external wake is a no-op");
  wake
    .wake_from_core(CoreId(0))
    .expect("closed cross-core wake is a no-op");
  target
    .submit_wait(Some(Duration::ZERO))
    .expect("non-blocking wait after close");
  assert_eq!(target.event_wake_cnt(), ev_before);
  assert_eq!(target.msg_wake_cnt(), msg_before);
}
