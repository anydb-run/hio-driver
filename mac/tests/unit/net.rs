//! Pending-registration marking assertions of the socket layer.
//!
//! The staged-registration helper is private to the event loop, so the tests
//! compile only through the `#[path]` include of `src/net.rs` and keep their
//! private access.

use std::{
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_reactor::{RD_EOF, RD_ERR, ReactorHost, SockReady, WR_READY};
use hio_slab::ReadyKey;
use hio_trait::{Domain, DriverCfg, SockType};
use libc::{EVFILT_READ, EVFILT_WRITE};

use super::ready_event;
use crate::kqueue::{MacDriver, PendingReg};

/// Readiness state a pending registration marks.
fn sock_ready() -> Rc<SockReady> {
  Rc::new(SockReady::detached(Domain::V4, SockType::Stream))
}

/// One pending registration whose last staged change sits at `end_idx`.
fn pending_reg(ready: &Rc<SockReady>, end_idx: usize) -> PendingReg {
  PendingReg {
    key: ReadyKey::new(0, 1),
    ready: Rc::clone(ready),
    end_idx,
  }
}

/// Registration is complete once the single staged change reaches the kernel.
#[test]
fn mark_registered_needs_the_staged_change() {
  let ready = sock_ready();
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  driver.inner().borrow_mut().pending_reg_li = vec![pending_reg(&ready, 1)];
  driver.inner().borrow_mut().mark_pending_prefix(0);
  assert!(
    !ready.registered(),
    "an empty submitted prefix consumes nothing"
  );
  driver.inner().borrow_mut().mark_pending_prefix(1);
  assert!(
    ready.registered(),
    "the consumed change marks the socket registered"
  );
  assert!(
    driver.inner().borrow().pending_reg_li.is_empty(),
    "a consumed change leaves the pending list"
  );
}

/// A consumed prefix leaves the sockets of the unconsumed suffix pending.
#[test]
fn mark_registered_keeps_the_unconsumed_suffix() {
  let first = sock_ready();
  let second = sock_ready();
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  driver.inner().borrow_mut().pending_reg_li =
    vec![pending_reg(&first, 1), pending_reg(&second, 2)];
  driver.inner().borrow_mut().mark_pending_prefix(1);
  assert!(first.registered(), "the consumed change marks its socket");
  assert!(
    !second.registered(),
    "a change past the submitted prefix stays unregistered"
  );
  {
    let inner = driver.inner().borrow();
    assert_eq!(inner.pending_reg_li.len(), 1);
    assert_eq!(
      inner.pending_reg_li[0].end_idx, 1,
      "the remaining change is renumbered against the new front"
    );
  }
  driver.inner().borrow_mut().mark_pending_prefix(1);
  assert!(
    second.registered(),
    "the remaining change marks its socket once consumed"
  );
  assert!(driver.inner().borrow().pending_reg_li.is_empty());
}

/// A peer read half-close latches `RD_EOF` but must not satisfy the write mask,
/// so a writer parked on backpressure stays parked instead of taking a doomed
/// `send()`.
#[test]
fn peer_half_close_does_not_wake_a_parked_writer() {
  let ready = sock_ready();
  // A fresh socket assumes writability, so drop it before parking: only a
  // kernel report may set it again.
  ready.clear(WR_READY);
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  assert!(
    ready
      .poll_write(&mut cx, MacDriver::WRITE_MASK)
      .is_pending()
  );
  let mut out_li = Vec::new();
  ready.on_event(
    ready_event(EVFILT_READ, true, false, Some(0)),
    MacDriver::WRITE_MASK,
    &mut out_li,
  );
  assert!(
    ready.has(RD_EOF),
    "the read side keeps the end-of-stream bit"
  );
  assert!(
    out_li.is_empty(),
    "a peer half-close must not wake a parked writer"
  );
  assert!(matches!(
    ready.poll_write(&mut cx, MacDriver::WRITE_MASK),
    Poll::Pending
  ));
}

/// A write-side `EAGAIN` clears only the write bits, so the cached read
/// end-of-stream survives and the next read returns `0` without parking on an
/// edge the kernel will never repeat.
#[test]
fn write_eagain_keeps_the_cached_read_eof() {
  let ready = sock_ready();
  ready.on_event(
    ready_event(EVFILT_READ, true, false, Some(0)),
    MacDriver::WRITE_MASK,
    &mut Vec::new(),
  );
  assert!(ready.has(RD_EOF));
  ready.clear(MacDriver::CLEAR_WRITE);
  assert!(
    ready.has(RD_EOF),
    "a write-side EAGAIN must not clear the read end-of-stream bit"
  );
}

/// `EVFILT_WRITE` reports its own end of stream, so a writer still wakes on the
/// write-side bits even though `RD_EOF` left the write mask.
#[test]
fn write_side_eof_wakes_a_parked_writer() {
  let ready = sock_ready();
  // A fresh socket assumes writability, so drop it before parking: only a
  // kernel report may set it again.
  ready.clear(WR_READY);
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  assert!(
    ready
      .poll_write(&mut cx, MacDriver::WRITE_MASK)
      .is_pending()
  );
  let mut out_li = Vec::new();
  ready.on_event(
    ready_event(EVFILT_WRITE, true, true, None),
    MacDriver::WRITE_MASK,
    &mut out_li,
  );
  assert_eq!(
    out_li.len(),
    1,
    "a write-side end of stream wakes the writer"
  );
  assert!(ready.has(WR_READY | RD_ERR));
}

/// A handle adopted by another loop must be rejected by both park operations,
/// so neither loop touches the kernel registration or slot table of the other.
#[test]
fn foreign_park_operations_are_rejected() {
  use std::io;

  use hio_trait::{NetDriver, SockCfg};

  let (owner, _owner_wake) = MacDriver::new(&DriverCfg::new()).expect("create the owner driver");
  let (other, _other_wake) = MacDriver::new(&DriverCfg::new()).expect("create the other driver");
  let unbound = owner
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("open a socket");
  let sock = owner.sock_adopt(unbound).expect("adopt the socket");
  let (sock, err) = match other.suspend_sock(sock) {
    Ok(_) => panic!("a foreign suspend must be rejected"),
    Err(rejected) => rejected,
  };
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  let sock = owner
    .resume_sock(sock)
    .expect("the owning loop still resumes the handle");
  // `resume_sock` consumes the handle, so the foreign rejection is checked
  // last; the rejected handle is released through its owning loop on drop.
  let err = match other.resume_sock(sock) {
    Ok(_) => panic!("a foreign resume must be rejected"),
    Err(err) => err,
  };
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
}
