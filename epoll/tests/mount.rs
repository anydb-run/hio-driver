#![cfg(all(target_os = "linux", feature = "watch"))]
#![cfg(not(miri))]

//! `epoll`-only registration bookkeeping of [`MountWatchDriver`].
//!
//! The shared snapshot, lifecycle and live-event contract runs against both
//! Linux loops in `hio_linux`, so this suite only covers what the readiness
//! loop tracks itself: the number of open mount watches, and the refusal of a
//! handle that belongs to another loop.

use std::{
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use hio_epoll::{EpollDriver, EpollPlatform};
use hio_test_support::block_on_once;
use hio_trait::{DriverCfg, ErrorKind, MountWatchDriver, Platform};

/// Creates one driver with the default geometry.
fn new_driver() -> Rc<EpollDriver> {
  EpollPlatform::new_driver(&DriverCfg::new())
    .expect("create the epoll driver")
    .0
}

#[test]
fn mount_watch_open_close_and_drop_removes_the_registration() {
  let driver = new_driver();
  assert_eq!(driver.mount_watch_cnt(), 0, "a fresh loop owns no watch");

  let first = driver
    .mount_watch_open()
    .expect("open the first mount watch");
  let second = driver
    .mount_watch_open()
    .expect("open the second mount watch");
  assert_eq!(driver.mount_watch_cnt(), 2);

  driver
    .mount_watch_close(first)
    .expect("close the first mount watch");
  assert_eq!(driver.mount_watch_cnt(), 1);

  // Dropping a watch must release its registration exactly like a close.
  drop(second);
  assert_eq!(driver.mount_watch_cnt(), 0);

  // A fresh watch proves the loop registers an interest again.
  let third = driver.mount_watch_open().expect("reopen the mount watch");
  assert_eq!(driver.mount_watch_cnt(), 1);
  driver
    .mount_watch_close(third)
    .expect("close the reopened watch");
  assert_eq!(driver.mount_watch_cnt(), 0);
}

#[test]
fn cancelled_wait_keeps_watch_registered() {
  let driver = new_driver();
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let mut out_li = Vec::new();
  let deadline = Instant::now() + Duration::from_secs(10);
  loop {
    let polled = {
      // Dropping the future must clear its waker without touching the kernel
      // registration that the handle owns.
      let mut fut = pin!(driver.mount_watch_next(&watch, &mut out_li));
      fut.as_mut().poll(&mut Context::from_waker(Waker::noop()))
    };
    match polled {
      Poll::Pending => break,
      // A concurrent host mount change can satisfy the wait before it parks;
      // consume the event and park again on the now-settled table.
      Poll::Ready(Ok(_)) => assert!(
        Instant::now() < deadline,
        "the mount table never settled for the cancelled-wait case"
      ),
      Poll::Ready(Err(err)) => panic!("the mount wait failed: {err}"),
    }
  }
  assert_eq!(driver.mount_watch_cnt(), 1);

  let other = driver
    .mount_watch_open()
    .expect("open a watch after a cancelled wait");
  assert_eq!(driver.mount_watch_cnt(), 2);
  driver
    .mount_watch_close(other)
    .expect("close the second watch");
  driver
    .mount_watch_close(watch)
    .expect("close the cancelled watch");
  assert_eq!(driver.mount_watch_cnt(), 0);
}

#[test]
fn foreign_driver_is_rejected() {
  let owner = new_driver();
  let other = new_driver();
  let watch = owner.mount_watch_open().expect("open the mount watch");
  let mut out_li = Vec::new();
  let err = block_on_once(other.mount_watch_next(&watch, &mut out_li))
    .expect_err("a foreign driver awaited another loop's mount watch");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = other
    .mount_watch_close(watch)
    .expect_err("a foreign driver closed another loop's mount watch");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  assert_eq!(
    owner.mount_watch_cnt(),
    0,
    "the rejected handle was released"
  );
}
