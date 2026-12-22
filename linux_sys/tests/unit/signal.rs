//! Unit tests of the Linux signal engine.

use std::{
  os::fd::{AsRawFd, OwnedFd, RawFd},
  sync::atomic::AtomicUsize,
  thread,
};

use super::*;
use crate::eventfd::new_event_fd;

/// Serializes the tests of this module.
///
/// The wake table and the registration state are process globals, so a test
/// that asserts "every slot is free" must not overlap another test that opens
/// a watch. `parking_lot` is already a dependency of this feature.
static TEST_LOCK: Mutex<()> = Mutex::new(());

/// Builds one loop state backed by a fresh event descriptor.
fn loop_state() -> (Rc<RefCell<LinuxSignalState>>, OwnedFd) {
  let fd = new_event_fd().expect("eventfd");
  let state = LinuxSignalState::new(fd.as_raw_fd());
  (state, fd)
}

/// Reads one eventfd counter without blocking; `None` means the counter is
/// still zero and the descriptor was not raised.
fn read_counter(fd: RawFd) -> Option<u64> {
  let mut value = 0u64;
  // SAFETY: `fd` is a live non-blocking event descriptor and `value` is its
  // exact 8-byte read size.
  let n = unsafe { libc::read(fd, (&raw mut value).cast(), WAKE_BYTE_CNT) };
  (n as usize == WAKE_BYTE_CNT).then_some(value)
}

/// Waits until `fd` becomes readable, reporting whether it did in time.
fn wait_readable(fd: RawFd, timeout_ms: c_int) -> bool {
  let mut poll_fd = libc::pollfd {
    fd,
    events: libc::POLLIN,
    revents: 0,
  };
  // SAFETY: `poll_fd` is one fully initialised entry and the count matches.
  let n = unsafe { libc::poll(&raw mut poll_fd, 1, timeout_ms) };
  n > 0 && poll_fd.revents & libc::POLLIN != 0
}

/// Asserts the core invariant for every slot that is still live.
///
/// A published descriptor must always sit below the high-water mark, because
/// the handler only scans `WAKE_FD_SLOT[..high]`.
fn assert_live_below_high() {
  let high = WAKE_FD_HIGH.load(Ordering::SeqCst);
  for (idx, slot) in WAKE_FD_SLOT.iter().enumerate() {
    let fd = slot.load(Ordering::SeqCst);
    if fd >= 0 {
      assert!(
        idx < high,
        "live slot {idx} (fd {fd}) sits at or above the high-water mark {high}"
      );
    } else {
      assert_eq!(fd, WAKE_FD_FREE, "a released slot is free");
    }
  }
}

/// Asserts that the table is fully released.
fn assert_table_empty() {
  assert_live_below_high();
  assert_eq!(
    WAKE_FD_HIGH.load(Ordering::SeqCst),
    0,
    "a fully released table drops the mark to zero"
  );
}

#[test]
fn open_after_shutdown_is_rejected_without_leaking() {
  let _serial = TEST_LOCK.lock();
  let (state, _fd) = loop_state();
  let mut waker_li = Vec::new();
  state.borrow_mut().shutdown(&mut waker_li);
  let err = LinuxSignal::open(&state, SignalSet::INTERRUPT)
    .err()
    .expect("a shut loop must refuse a new handle");
  assert!(
    err.is_closed(),
    "a shut loop reports the shared closed-handle value"
  );
  // The refused open must leave neither a handler registration nor a wake
  // slot behind, or `release` would skip them for the rest of the process.
  assert_table_empty();
  assert!(reg_lock().ref_cnt.iter().all(|&cnt| cnt == 0));
}

#[test]
fn a_signal_only_wakes_the_loop_that_watches_it() {
  let _serial = TEST_LOCK.lock();
  let (state_a, fd_a) = loop_state();
  let (state_b, fd_b) = loop_state();
  let _handle_a = LinuxSignal::open(&state_a, SignalKind::User1.as_set()).expect("open A");
  let _handle_b = LinuxSignal::open(&state_b, SignalKind::User2.as_set()).expect("open B");
  // SAFETY: `raise` targets only this process and has no pointer arguments.
  assert_eq!(unsafe { libc::raise(libc::SIGUSR1) }, 0);
  assert!(
    read_counter(fd_a.as_raw_fd()).is_some(),
    "loop A must be raised"
  );
  assert!(
    read_counter(fd_b.as_raw_fd()).is_none(),
    "loop B does not watch SIGUSR1 and must stay quiet"
  );
  let mut waker_li = Vec::new();
  state_a.borrow_mut().shutdown(&mut waker_li);
  state_b.borrow_mut().shutdown(&mut waker_li);
  assert_table_empty();
}

#[test]
fn attach_and_detach_track_the_tail_of_the_mark() {
  let _serial = TEST_LOCK.lock();
  let fd_a = new_event_fd().expect("eventfd");
  let fd_b = new_event_fd().expect("eventfd");
  let raw_a = fd_a.as_raw_fd();
  let raw_b = fd_b.as_raw_fd();
  let mark = || WAKE_FD_HIGH.load(Ordering::SeqCst);

  let a = attach_wake_fd(raw_a, 1).expect("first slot");
  assert_eq!(a, 0);
  assert_eq!(mark(), 1);
  let b = attach_wake_fd(raw_b, 1).expect("second slot");
  assert_eq!(b, 1);
  assert_eq!(mark(), 2);

  // Releasing the head keeps the tail alive, so the mark must stay above it.
  detach_wake_fd(a);
  assert_eq!(mark(), 2);
  assert_eq!(WAKE_FD_SLOT[b].load(Ordering::SeqCst), raw_b);

  // The freed head is reused immediately; the mark still covers the tail.
  let reuse = attach_wake_fd(raw_a, 1).expect("reused head slot");
  assert_eq!(reuse, a);
  assert_eq!(mark(), 2);
  assert_live_below_high();

  // Releasing the tail now shrinks the mark to the remaining live slot.
  detach_wake_fd(b);
  assert_eq!(mark(), 1);
  assert_eq!(WAKE_FD_SLOT[reuse].load(Ordering::SeqCst), raw_a);
  assert_live_below_high();

  detach_wake_fd(reuse);
  assert_table_empty();
}

#[test]
fn concurrent_churn_keeps_the_mark_above_every_live_slot() {
  let _serial = TEST_LOCK.lock();
  const THREAD_CNT: usize = 8;
  const ROUND_CNT: usize = 4_000;
  thread::scope(|scope| {
    for _ in 0..THREAD_CNT {
      scope.spawn(|| {
        let fd_a = new_event_fd().expect("eventfd");
        let fd_b = new_event_fd().expect("eventfd");
        let raw_a = fd_a.as_raw_fd();
        let raw_b = fd_b.as_raw_fd();
        for _ in 0..ROUND_CNT {
          // Two live slots per thread so tail reuse and multi-slot shrink
          // boundaries interleave across threads.
          let a = attach_wake_fd(raw_a, 1).expect("slot A");
          assert!(a < WAKE_FD_HIGH.load(Ordering::SeqCst));
          let b = attach_wake_fd(raw_b, 1).expect("slot B");
          assert!(b < WAKE_FD_HIGH.load(Ordering::SeqCst));
          assert_eq!(WAKE_FD_SLOT[b].load(Ordering::SeqCst), raw_b);
          // Alternate the release order so both the "head first" path (a stale
          // shrink used to drop the mark below a reused tail slot) and the
          // "tail first" path (immediate reuse of the just-freed tail) run.
          let (first, second) = if (a + b) & 1 == 0 { (a, b) } else { (b, a) };
          detach_wake_fd(first);
          assert!(
            second < WAKE_FD_HIGH.load(Ordering::SeqCst),
            "releasing one slot must not shrink past a live slot"
          );
          let second_fd = if second == a { raw_a } else { raw_b };
          assert_eq!(WAKE_FD_SLOT[second].load(Ordering::SeqCst), second_fd);
          detach_wake_fd(second);
        }
      });
    }
  });
  assert_table_empty();
}

#[test]
fn concurrent_open_close_never_loses_a_wakeup() {
  let _serial = TEST_LOCK.lock();
  const THREAD_CNT: usize = 4;
  const ROUND_CNT: usize = 200;
  /// Hard cap on the raiser, so a panicking worker cannot hang the test.
  const RAISE_CAP: usize = 2_000_000;
  // The anchor keeps the handler installed for the whole test: a moment where
  // every churning loop is closed would otherwise restore `SIG_DFL` and turn a
  // raise into a fatal signal.
  let (anchor, _anchor_fd) = loop_state();
  let _anchor_handle = LinuxSignal::open(&anchor, SignalKind::User1.as_set()).expect("anchor");
  let done = AtomicUsize::new(0);
  let total = THREAD_CNT * ROUND_CNT;
  thread::scope(|scope| {
    for _ in 0..THREAD_CNT {
      scope.spawn(|| {
        let (worker, worker_fd) = loop_state();
        let raw = worker_fd.as_raw_fd();
        for _ in 0..ROUND_CNT {
          // Clear any wake left from the previous round, so the wait below can
          // only be satisfied by a delivery of this round.
          while read_counter(raw).is_some() {}
          // Open and close a full watch on every round: the loop holds a slot
          // while other threads attach and detach their own.
          let handle = LinuxSignal::open(&worker, SignalKind::User1.as_set()).expect("open");
          assert!(
            wait_readable(raw, 5_000),
            "an open watch lost its signal wakeup"
          );
          drop(handle);
          done.fetch_add(1, Ordering::SeqCst);
        }
      });
    }
    // Keep raising while any worker still waits for a wakeup. `raise` runs the
    // handler synchronously on this thread, so the write into every live slot
    // happens before the call returns.
    for _ in 0..RAISE_CAP {
      if done.load(Ordering::SeqCst) == total {
        break;
      }
      // SAFETY: `raise` targets only this process and has no pointer arguments.
      assert_eq!(unsafe { libc::raise(libc::SIGUSR1) }, 0);
    }
  });
  assert_eq!(done.load(Ordering::SeqCst), total, "every round woke up");
  let mut waker_li = Vec::new();
  anchor.borrow_mut().shutdown(&mut waker_li);
  assert_table_empty();
}
