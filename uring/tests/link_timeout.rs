#![cfg(target_os = "linux")]
#![cfg(not(miri))]

//! Inline `IORING_OP_LINK_TIMEOUT` deadline test.
//!
//! A poll guarded by a linked deadline is cancelled by the kernel when the
//! deadline expires first; the future reports [`ErrorKind::TimedOut`] instead
//! of leaking the `-ECANCELED` the kernel used to cancel the request.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
#[path = "support/drive.rs"]
mod drive;
pub mod support;

use std::{
  future::Future,
  os::fd::RawFd,
  pin::pin,
  task::{Context, Waker},
  time::Duration,
};

use drive::block_on;
use hio_trait::ErrorKind;
use hio_uring::UringDriver;
use support::new_driver;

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
  let res = unsafe { libc::pipe2(fd_li.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) };
  assert_eq!(res, 0, "pipe creation failed");
  (fd_li[0], fd_li[1])
}

#[test]
fn an_expired_deadline_reports_timed_out() {
  let Some(driver) = new_driver() else {
    return;
  };
  let (read_fd, write_fd) = pipe();

  let res = block_on(&driver, driver.poll_in_timeout(read_fd, DEADLINE));
  match res {
    Ok(()) => panic!("an idle pipe must not become readable"),
    Err(err) if err.kind() == ErrorKind::TimedOut => {}
    // A kernel without `IORING_OP_LINK_TIMEOUT` rejects the linked pair; the
    // absence is not a failure of this backend.
    Err(err)
      if matches!(
        err.raw_os_error(),
        Some(libc::EINVAL | libc::EOPNOTSUPP | libc::ENOSYS)
      ) =>
    {
      eprintln!("linked deadline unavailable: {err}");
    }
    Err(err) => panic!("unexpected deadline result: {err}"),
  }

  // A readiness that arrives inside the deadline still resolves successfully.
  let byte = 0u8;
  // SAFETY: `write_fd` is the live write end of the pair and one byte is
  // readable from `write_fd`.
  let written = unsafe { libc::write(write_fd, (&raw const byte).cast(), 1) };
  assert_eq!(written, 1, "pipe write failed");
  block_on(
    &driver,
    driver.poll_in_timeout(read_fd, Duration::from_secs(2)),
  )
  .expect("a readable descriptor resolves inside the deadline");

  // SAFETY: both descriptors were created by this test and are released once.
  unsafe {
    libc::close(read_fd);
    libc::close(write_fd);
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
  let Some(driver) = new_driver() else {
    return;
  };
  let mut cx = Context::from_waker(Waker::noop());
  // Arm a deadline far beyond the test bound, then move it inside it.
  let mut wait = pin!(driver.timeout_standalone(Duration::from_secs(60)));
  assert!(wait.as_mut().poll(&mut cx).is_pending(), "the wait arms");
  let tag = wait.tag().expect("an armed wait reports its tag");

  driver
    .timeout_update(tag, DEADLINE)
    .expect("the kernel accepts the update form");

  match block_on(&driver, wait.as_mut()) {
    Ok(()) => panic!("an updated deadline must still expire"),
    Err(err) if err.kind() == ErrorKind::TimedOut => {}
    // A kernel without the update form keeps the old deadline, which is out of
    // this test's bound; that absence is not a backend failure.
    Err(err)
      if matches!(
        err.raw_os_error(),
        Some(libc::EINVAL | libc::ENOSYS | libc::EOPNOTSUPP)
      ) =>
    {
      eprintln!("standalone deadline update unavailable: {err}");
    }
    Err(err) => panic!("unexpected updated deadline result: {err}"),
  }

  // A tag taken from a resolved wait names nothing, so removal is a no-op and
  // the released slot stays available for the next deadline.
  driver
    .timeout_remove(tag)
    .expect("removing a resolved deadline is a normal end");
  let res = block_on(&driver, driver.timeout_standalone(DEADLINE));
  match res {
    Err(err) if err.kind() == ErrorKind::TimedOut => {}
    Err(err) if matches!(err.raw_os_error(), Some(libc::ENOSYS | libc::EOPNOTSUPP)) => {
      eprintln!("standalone deadline unavailable: {err}");
    }
    Err(err) => panic!("unexpected standalone deadline result: {err}"),
    Ok(()) => panic!("an idle deadline must expire"),
  }
}

/// A removal aimed at an armed wait ends that wait early instead of leaving the
/// kernel timer running to its full deadline.
///
/// The kernel matches the removal against the target entry's `user_data` carried
/// in `sqe->addr`; an entry aimed at the wrong field returns `-ENOENT` and the
/// wait keeps running, which this test's wall-clock bound turns into a failure.
#[test]
fn armed_standalone_deadline_removal_ends_the_wait_early() {
  let Some(driver) = new_driver() else {
    return;
  };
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
  match block_on(&driver, wait.as_mut()) {
    Ok(()) => {}
    Err(err) if matches!(err.raw_os_error(), Some(libc::ENOSYS | libc::EOPNOTSUPP)) => {
      eprintln!("standalone deadline unavailable: {err}");
    }
    Err(err) => panic!("unexpected removal result: {err}"),
  }

  // The removed slot must be reusable for a fresh deadline.
  let res = block_on(&driver, driver.timeout_standalone(DEADLINE));
  match res {
    Err(err) if err.kind() == ErrorKind::TimedOut => {}
    Err(err) if matches!(err.raw_os_error(), Some(libc::ENOSYS | libc::EOPNOTSUPP)) => {
      eprintln!("standalone deadline unavailable: {err}");
    }
    Err(err) => panic!("unexpected standalone deadline result: {err}"),
    Ok(()) => panic!("an idle deadline must expire"),
  }
}
