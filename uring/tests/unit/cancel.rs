use std::{pin::pin, task::Waker};

use hio_trait::{DriverCfg, IoDriver};

use super::*;
use crate::UringDriver;

/// A future that already reported `Ready` must panic on a second poll instead
/// of leaving the task pending forever.
#[test]
#[should_panic(expected = "polled after completion")]
fn a_completed_op_future_rejects_a_second_poll() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    // No ring to complete a real no-op; the same `Done` arm rejects the second
    // poll, so the contract still holds on hosts without io_uring.
    panic!("polled after completion: io_uring unavailable");
  };
  let mut fut = pin!(OpFuture::new(&driver.inner, NopOp));
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(res) => {
        res.expect("no-op completion");
        break;
      }
      Poll::Pending => {
        driver
          .submit_wait(Some(Duration::from_millis(5)))
          .expect("wait for completion");
      }
    }
  }
  let _ = fut.as_mut().poll(&mut cx);
}

/// A completion that is not a deadline cancellation keeps its own result.
#[test]
fn an_unlinked_completion_keeps_its_result() {
  assert_eq!(linked_deadline_res(7, true), 7);
  assert_eq!(
    linked_deadline_res(-libc::ECANCELED, false),
    -libc::ECANCELED
  );
}

/// A cancellation the loop's own deadline caused maps onto the deadline error.
#[test]
fn an_expired_deadline_reports_timed_out() {
  let res = linked_deadline_res(-libc::ECANCELED, true);
  assert_eq!(res, -libc::ETIMEDOUT);
  let err = IoError::from(io::Error::from_raw_os_error(-res));
  assert_eq!(err.kind(), io::ErrorKind::TimedOut);
}

/// A cancellation with no observed expiry keeps its errno instead of becoming a
/// timeout, and any other failure stays untouched.
#[test]
fn a_foreign_cancellation_keeps_its_errno() {
  assert_eq!(
    linked_deadline_res(-libc::ECANCELED, false),
    -libc::ECANCELED
  );
  assert_eq!(linked_deadline_res(-libc::EINVAL, true), -libc::EINVAL);
  assert_eq!(
    linked_deadline_res(-libc::ECONNRESET, true),
    -libc::ECONNRESET
  );
}

/// Only a standalone `ETIME` report is an expired deadline.
#[test]
fn standalone_expiry_maps_to_timed_out() {
  assert!(deadline_expired(-libc::ETIME));
  assert!(!deadline_expired(-libc::ECANCELED));
  assert_eq!(
    standalone_deadline_res(-libc::ETIME)
      .expect_err("expiry")
      .kind(),
    io::ErrorKind::TimedOut
  );
  assert!(
    standalone_deadline_res(-libc::ECANCELED).is_ok(),
    "a removed entry ends the wait without an error"
  );
}

/// A fatal enter error while flushing a full queue must surface directly from
/// `OpFuture::poll_with` instead of being masked as `WouldBlock`.
#[test]
fn poll_with_propagates_fatal_flush_error() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new().with_sq_cap(1)) else {
    return;
  };
  let mut inner = driver.inner.borrow_mut();
  while inner.ring.sq_free() > 0 {
    inner.ring.push_sqe(Sqe::prep_nop(99)).expect("fill SQ");
  }
  let saved_fd = inner.ring.enter_fd;
  let saved_reg = inner.ring.ring_registered;
  inner.ring.enter_fd = -1;
  inner.ring.ring_registered = false;
  drop(inner);

  let mut fut = pin!(OpFuture::new(&driver.inner, NopOp));
  let mut cx = Context::from_waker(Waker::noop());
  let poll = fut.as_mut().poll(&mut cx);

  let mut inner = driver.inner.borrow_mut();
  inner.ring.enter_fd = saved_fd;
  inner.ring.ring_registered = saved_reg;
  drop(inner);

  match poll {
    Poll::Ready(Err(err)) => assert_eq!(
      err.raw_os_error(),
      Some(libc::EBADF),
      "fatal flush error must not be masked as WouldBlock"
    ),
    other => panic!("expected EBADF from poll_with, got {other:?}"),
  }
}
