//! Read-side cache invariants of the readiness driver.

use std::task::{Context, Waker};

use hio_reactor::{RD_ASSUMED, RD_EOF, RD_ERR, RD_READY, SockReady, WR_READY};
use hio_trait::{Domain, SockType};

use super::*;
use crate::EpollPlatform;

/// A peer half-close must not look like writability to a parked writer.
#[test]
fn peer_half_close_keeps_a_writer_parked() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  // A fresh socket assumes writability, so drop it before the event: only a
  // kernel report may set it again.
  ready.clear(WR_READY);
  let mut cx = Context::from_waker(Waker::noop());
  assert!(
    ready
      .poll_write(&mut cx, EpollDriver::WRITE_MASK)
      .is_pending()
  );
  let mut waker_li = Vec::new();
  ready.on_event(
    ReadyEvent {
      readable: false,
      writable: false,
      eof: true,
      err: false,
      hint: None,
    },
    EpollDriver::WRITE_MASK,
    &mut waker_li,
  );
  assert!(ready.has(RD_EOF), "the half-close was not cached");
  assert!(
    !ready.has(EpollDriver::WRITE_MASK),
    "a half-close satisfied a write"
  );
  assert!(waker_li.is_empty(), "a half-close woke a writer");
  assert!(
    ready
      .poll_write(&mut cx, EpollDriver::WRITE_MASK)
      .is_pending(),
    "the writer was unparked by a half-close"
  );
}

/// A completed stream read drops every speculative read bit.
#[cfg(any(feature = "tcp", feature = "uds"))]
#[test]
fn completed_read_clears_the_speculative_bits() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  let mut waker_li = Vec::new();
  assert!(ready.has(RD_ASSUMED), "adoption assumes one readable read");
  note_stream_read(&ready, 3, 4);
  assert!(
    !ready.has(READ_SPEC),
    "the answered read must leave no speculative bit behind"
  );
  assert!(
    ready.has(WR_READY),
    "a read must not disturb the write side"
  );
  // A zero-byte result is the half-close, which must keep answering without
  // parking again.
  ready.on_event(
    ReadyEvent {
      readable: false,
      writable: false,
      eof: true,
      err: false,
      hint: None,
    },
    EpollDriver::WRITE_MASK,
    &mut waker_li,
  );
  ready.clear(READ_SPEC);
  ready.on_event(
    ReadyEvent {
      readable: true,
      writable: false,
      eof: true,
      err: false,
      hint: None,
    },
    EpollDriver::WRITE_MASK,
    &mut waker_li,
  );
  note_stream_read(&ready, 0, 16);
  assert!(ready.has(RD_READY), "end of stream must stay cached");
  assert!(ready.has(RD_EOF), "the half-close must stay cached");
}

/// A readable clear happens only when the read proved the socket drained.
#[cfg(any(feature = "tcp", feature = "uds"))]
#[test]
fn full_window_keeps_the_bit_of_a_maybe_readable_socket() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  let mut waker_li = Vec::new();
  ready.on_event(
    ReadyEvent {
      readable: true,
      writable: false,
      eof: false,
      err: false,
      hint: None,
    },
    EpollDriver::WRITE_MASK,
    &mut waker_li,
  );
  note_stream_read(&ready, 64, 64);
  assert!(
    ready.has(RD_READY),
    "a full window may leave bytes queued, so the bit stays"
  );
  note_stream_read(&ready, 63, 64);
  assert!(
    !ready.has(READ_SPEC),
    "a short window proved the socket drained"
  );
}

/// A retry drops its own cached bits and a stale error, never the half-close.
#[test]
fn clear_mask_keeps_half_close_and_drops_stale_error() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  let mut waker_li = Vec::new();
  ready.on_event(
    ReadyEvent {
      readable: true,
      writable: true,
      eof: true,
      err: true,
      hint: None,
    },
    EpollDriver::WRITE_MASK,
    &mut waker_li,
  );
  ready.clear(EpollDriver::CLEAR_READ);
  assert!(ready.has(WR_READY), "the write bit must stay");
  assert!(ready.has(RD_EOF), "the half-close must stay");
  assert!(
    !ready.has(RD_READY | RD_ASSUMED | RD_ERR),
    "a read retry must drop the read bits and the stale error"
  );
  ready.on_event(
    ReadyEvent {
      readable: true,
      writable: true,
      eof: true,
      err: true,
      hint: None,
    },
    EpollDriver::WRITE_MASK,
    &mut waker_li,
  );
  ready.clear(EpollDriver::CLEAR_WRITE);
  assert!(ready.has(RD_EOF), "the half-close must stay");
  assert!(
    !ready.has(WR_READY | RD_ERR),
    "a write retry must drop the write bit and the stale error"
  );
}

/// A handle adopted by another loop must be rejected by both park operations,
/// so neither loop registers or removes an interest on the other's `epoll`.
#[test]
fn foreign_park_operations_are_rejected() {
  use std::io;

  use hio_trait::{DriverCfg, NetDriver, Platform, SockCfg};

  let (owner, _owner_wake) =
    EpollPlatform::new_driver(&DriverCfg::new()).expect("create the owner driver");
  let (other, _other_wake) =
    EpollPlatform::new_driver(&DriverCfg::new()).expect("create the other driver");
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
