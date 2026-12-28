#![cfg(target_os = "linux")]
#![cfg(not(miri))]

//! Inline `IORING_OP_LINK_TIMEOUT` deadline test.
//!
//! A poll guarded by a linked deadline is cancelled by the kernel when the
//! deadline expires first; the future reports [`ErrorKind::TimedOut`] instead
//! of leaking the `-ECANCELED` the kernel used to cancel the request.

#[path = "support/drive.rs"]
mod drive;

use std::{
  future::Future,
  os::fd::RawFd,
  pin::pin,
  task::{Context, Waker},
  time::Duration,
};

use drive::block_on;
use hio_trait::{DriverCfg, ErrorKind};
use hio_uring::{UringDriver, op_code};
use libc::{O_CLOEXEC, O_NONBLOCK, close, pipe2, write};

/// Wall-clock bound of one asynchronous operation.
const OP_TIMEOUT: Duration = Duration::from_secs(5);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(2);

/// Deadline short enough to keep the test quick.
const DEADLINE: Duration = Duration::from_millis(20);

/// Opens one non-blocking pipe and returns both ends.
fn pipe() -> (RawFd, RawFd) {
  let mut fd_li: [RawFd; 2] = [0; 2];
  // SAFETY: `fd_li` addresses two writable integers and `pipe2` fills exactly
  // those two entries with fresh descriptors.
  let res = unsafe { pipe2(fd_li.as_mut_ptr(), O_CLOEXEC | O_NONBLOCK) };
  assert_eq!(res, 0, "pipe creation failed");
  (fd_li[0], fd_li[1])
}

#[test]
fn an_expired_deadline_reports_timed_out() {
  let (driver, _wake) = UringDriver::new(&DriverCfg::new()).expect("io_uring driver");
  assert!(
    driver.supports_op(op_code::OP_LINK_TIMEOUT),
    "kernel must support IORING_OP_LINK_TIMEOUT"
  );
  let (read_fd, write_fd) = pipe();

  let err = block_on(&driver, driver.poll_in_timeout(read_fd, DEADLINE))
    .expect_err("an idle pipe must time out");
  assert_eq!(
    err.kind(),
    ErrorKind::TimedOut,
    "expired link timeout must report TimedOut, got {err}"
  );

  // A readiness that arrives inside the deadline still resolves successfully.
  let byte = 0u8;
  // SAFETY: `write_fd` is the live write end of the pair and one byte is
  // readable from `write_fd`.
  let written = unsafe { write(write_fd, (&raw const byte).cast(), 1) };
  assert_eq!(written, 1, "pipe write failed");
  block_on(
    &driver,
    driver.poll_in_timeout(read_fd, Duration::from_secs(2)),
  )
  .expect("a readable descriptor resolves inside the deadline");
  assert!(
    driver.link_timeout_submit_cnt() >= 2,
    "both poll_in_timeout calls must submit IORING_OP_LINK_TIMEOUT SQEs"
  );
  assert!(
    driver.link_timeout_complete_cnt() >= 2,
    "both poll_in_timeout calls must reap IORING_OP_LINK_TIMEOUT CQEs"
  );

  // SAFETY: both descriptors were created by this test and are released once.
  unsafe {
    close(read_fd);
    close(write_fd);
  }
}

/// A standalone deadline re-armed through `timeout_update` keeps its tag and
/// expires at the new duration, after which the slot is released again.
///
/// The update allocates a second timespec entry that no request future owns, so
/// this also covers the driver abandoning that reservation: the entry has to be
/// released by its own completion instead of leaving a reserved slot behind.
#[test]
fn standalone_deadline_update_rearms_and_fires() {
  let (driver, _wake) = UringDriver::new(&DriverCfg::new()).expect("io_uring driver");
  assert!(
    driver.supports_op(op_code::OP_TIMEOUT),
    "kernel must support IORING_OP_TIMEOUT"
  );
  let mut cx = Context::from_waker(Waker::noop());
  // Arm a deadline far beyond the test bound, then move it inside it.
  let mut wait = pin!(driver.timeout_standalone(Duration::from_secs(60)));
  assert!(wait.as_mut().poll(&mut cx).is_pending(), "the wait arms");
  let tag = wait.tag().expect("an armed wait reports its tag");

  driver
    .timeout_update(tag, DEADLINE)
    .expect("the kernel accepts the update form");

  let err = block_on(&driver, wait.as_mut()).expect_err("an updated deadline must expire");
  assert_eq!(
    err.kind(),
    ErrorKind::TimedOut,
    "updated standalone deadline must report TimedOut, got {err}"
  );

  // A tag taken from a resolved wait names nothing, so removal is a no-op and
  // the released slot stays available for the next deadline.
  driver
    .timeout_remove(tag)
    .expect("removing a resolved deadline is a normal end");
  let err = block_on(&driver, driver.timeout_standalone(DEADLINE))
    .expect_err("an idle deadline must expire");
  assert_eq!(
    err.kind(),
    ErrorKind::TimedOut,
    "standalone deadline must report TimedOut, got {err}"
  );
}

/// A removal aimed at an armed wait ends that wait early instead of leaving the
/// kernel timer running to its full deadline.
///
/// The kernel matches the removal against the target entry's `user_data` carried
/// in `sqe->addr`; an entry aimed at the wrong field returns `-ENOENT` and the
/// wait keeps running, which this test's wall-clock bound turns into a failure.
#[test]
fn armed_standalone_deadline_removal_ends_the_wait_early() {
  let (driver, _wake) = UringDriver::new(&DriverCfg::new()).expect("io_uring driver");
  assert!(
    driver.supports_op(op_code::OP_TIMEOUT),
    "kernel must support IORING_OP_TIMEOUT"
  );
  let mut cx = Context::from_waker(Waker::noop());
  // Arm far beyond the operation bound, then remove it before it can fire.
  let mut wait = pin!(driver.timeout_standalone(Duration::from_secs(60)));
  assert!(wait.as_mut().poll(&mut cx).is_pending(), "the wait arms");
  let tag = wait.tag().expect("an armed wait reports its tag");

  driver
    .timeout_remove(tag)
    .expect("the kernel accepts the removal");

  // `-ECANCELED` maps to a normal end: the wait must resolve well inside the
  // `block_on` operation bound, not run to its sixty-second deadline.
  block_on(&driver, wait.as_mut()).expect("removed standalone wait resolves cleanly");

  // The removed slot must be reusable for a fresh deadline.
  let err = block_on(&driver, driver.timeout_standalone(DEADLINE))
    .expect_err("an idle deadline must expire");
  assert_eq!(
    err.kind(),
    ErrorKind::TimedOut,
    "standalone deadline must report TimedOut, got {err}"
  );
}
