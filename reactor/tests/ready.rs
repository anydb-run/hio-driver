//! Readiness edge cases: rejected interest changes, recycled segment keys and
//! concurrent waiters on one readiness side.
#![cfg(all(unix, feature = "net"))]
#![expect(
  clippy::disallowed_types,
  reason = "a counting test waker must be shared through an Arc, which is the only way to build a stable Waker identity"
)]

use std::{
  rc::Rc,
  sync::Arc,
  task::{Context, Poll, Waker},
};

use hio_reactor::{READ_MASK, ReadyEvent, SockReady, SockReadyTable, WR_READY};
use hio_test_support::CountWake;
use hio_trait::{Domain, SockType};

#[test]
fn rejected_interest_reaches_reader_and_writer() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  let mut cx = Context::from_waker(Waker::noop());
  ready.clear(!0);
  // Park both sides so the guard proves the failure wakes each waiter.
  assert!(ready.poll_read(&mut cx, READ_MASK).is_pending());
  assert!(ready.poll_write(&mut cx, WR_READY).is_pending());
  let mut waker_li = Vec::new();
  ready.note_interest_error(libc::EPERM, &mut waker_li);
  assert_eq!(
    waker_li.len(),
    2,
    "a rejected change must release both parked wakers"
  );
  drop(waker_li);
  match ready.poll_read(&mut cx, READ_MASK) {
    Poll::Ready(Err(err)) => assert_eq!(
      err.raw_os_error(),
      Some(libc::EPERM),
      "the reader must observe the rejected change"
    ),
    _ => panic!("the reader must fail instead of parking"),
  }
  match ready.poll_write(&mut cx, WR_READY) {
    Poll::Ready(Err(err)) => assert_eq!(
      err.raw_os_error(),
      Some(libc::EPERM),
      "the writer must observe the rejected change"
    ),
    _ => panic!("the writer must fail instead of parking"),
  }
  assert!(
    ready.poll_read(&mut cx, READ_MASK).is_pending(),
    "the failure is reported once per side"
  );
  assert!(ready.poll_write(&mut cx, WR_READY).is_pending());
}

/// Two tasks parked on the readable side must both wake from one event.
///
/// A single waker slot would silently overwrite the first waiter, whose wake is
/// lost forever: this is the concurrent-accept shape on one listener.
#[test]
fn concurrent_readers_both_wake_on_one_event() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  ready.clear(!0);
  let first = Arc::new(CountWake::new());
  let second = Arc::new(CountWake::new());
  let (w1, w2) = (
    Waker::from(Arc::clone(&first)),
    Waker::from(Arc::clone(&second)),
  );
  let (mut cx1, mut cx2) = (Context::from_waker(&w1), Context::from_waker(&w2));
  assert!(ready.poll_read(&mut cx1, READ_MASK).is_pending());
  assert!(ready.poll_read(&mut cx2, READ_MASK).is_pending());
  let mut waker_li = Vec::new();
  ready.on_event(
    ReadyEvent {
      readable: true,
      writable: false,
      eof: false,
      err: false,
      hint: Some(8),
    },
    0,
    &mut waker_li,
  );
  assert_eq!(waker_li.len(), 2, "both parked readers must be released");
  for waker in waker_li {
    waker.wake();
  }
  assert_eq!(first.cnt(), 1);
  assert_eq!(second.cnt(), 1);
  // The re-polled reader observes the cached bit instead of parking again.
  assert!(ready.poll_read(&mut cx1, READ_MASK).is_ready());
}

/// A handle whose loop is gone reports the closed-handle error instead of
/// parking forever.
#[test]
fn closed_handle_fails_the_wait() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  ready.clear(!0);
  let mut cx = Context::from_waker(Waker::noop());
  assert!(ready.poll_read(&mut cx, READ_MASK).is_pending());
  let mut waker_li = Vec::new();
  ready.mark_closed(&mut waker_li);
  assert_eq!(waker_li.len(), 1, "closing releases the parked reader");
  match ready.poll_read(&mut cx, READ_MASK) {
    Poll::Ready(Err(_)) => {}
    _ => panic!("a closed handle must fail instead of parking"),
  }
}

#[test]
fn recycled_segment_starts_above_the_old_generation() {
  let mut table = SockReadyTable::new();
  let ready = Rc::new(SockReady::detached(Domain::V4, SockType::Stream));
  let first = table.register(Rc::downgrade(&ready));
  assert_eq!(first.r#gen, 1, "a fresh table starts at generation one");
  assert!(table.unregister(first));
  assert_eq!(table.reclaim_idle(), 1, "the idle segment is closed");
  let second = table.register(Rc::downgrade(&ready));
  assert_eq!(
    second.idx, first.idx,
    "the segment restarts at the same index"
  );
  assert!(
    second.r#gen > first.r#gen,
    "a recycled segment must hand out keys above every generation it carried"
  );
  assert!(
    table.lookup(first).is_none(),
    "a stale kernel event must not resolve to the recycled slot"
  );
}
