//! Submission-queue and staged-registration assertions of the event loop.
//!
//! The tests stage changes and inspect the loop state directly, so they compile
//! only through the `#[path]` include of `src/kqueue.rs` and keep their private
//! access. The socket fixtures are shared with the `net` unit tests, which
//! exercise the same staged-registration marking from the socket layer.

#[cfg(feature = "net")]
use std::{
  fs::File,
  os::fd::OwnedFd,
  rc::Rc,
  task::{Context, Poll, Waker},
};
use std::{
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  thread,
  time::Instant,
};

#[cfg(feature = "net")]
use hio_reactor::{READ_MASK, ReactorHost, SockReady};
use hio_trait::RemoteWake;
#[cfg(feature = "net")]
use hio_trait::{Domain, SockType};
use libc::{EV_ADD, EV_CLEAR, EVFILT_READ};

use super::*;

/// Changes that force the chunked flush in the batch tests.
const LARGE_CHANGE_CNT: usize = 140;

/// Time the helper thread waits before it wakes the parked loop.
const ARM_DELAY: Duration = Duration::from_millis(20);

/// Bound the waiting loop gives its helper.
const WAIT_BOUND: Duration = Duration::from_secs(2);

/// Failure message shared by the waits of the staged-change test.
const STAGED_WAIT: &str = "a staged change must not swallow the wait";

/// Builds a change that only registers an `EVFILT_USER` event.
fn user_change(ident: u64, flag: u16) -> kevent64_s {
  kevent64_s {
    ident,
    filter: EVFILT_USER,
    flags: flag,
    fflags: 0,
    data: 0,
    udata: 0,
    ext: [0, 0],
  }
}

#[test]
fn submit_wait_still_harvests_wake() {
  let (driver, wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  driver
    .inner
    .borrow_mut()
    .stage_change(user_change(1, EV_ADD | EV_CLEAR));
  // The helper keeps ringing the loop until a wake was harvested: a wake that
  // lands before the loop resets to idle only turns the next turn into a
  // non-blocking scan that sees no kernel event.
  let armed = Arc::new(AtomicBool::new(false));
  let helper_armed = Arc::clone(&armed);
  // Both sides share one deadline, so the whole test is bounded by
  // `WAIT_BOUND` even when the first turn returns early without an event.
  let deadline = Instant::now() + WAIT_BOUND;
  let helper = thread::spawn(move || {
    while !helper_armed.load(Ordering::Relaxed) && Instant::now() < deadline {
      thread::sleep(ARM_DELAY);
      wake.wake().expect("wake the parked loop");
    }
  });
  // The first turn flushes the change whether it blocks or not.
  driver.submit_wait(Some(WAIT_BOUND)).expect(STAGED_WAIT);
  assert_eq!(
    driver.pending_change_cnt(),
    0,
    "the change must leave the staged list"
  );
  // A turn that only reaped the racing notification counted no event, so keep
  // waiting until one wake event is actually harvested.
  while driver.wake_event_cnt() < 1 && Instant::now() < deadline {
    let left = deadline.saturating_duration_since(Instant::now());
    driver.submit_wait(Some(left)).expect(STAGED_WAIT);
  }
  armed.store(true, Ordering::Relaxed);
  helper.join().expect("waking helper");
  assert!(
    driver.wake_event_cnt() >= 1,
    "the wake must still be harvested"
  );
}

#[test]
fn flush_submit_rejection_still_submits_following_chunks() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let mut change_li = Vec::with_capacity(LARGE_CHANGE_CNT);
  // The first change names a dead descriptor, so its chunk is rejected even
  // though the rest of it is valid.
  change_li.push(kevent64_s {
    ident: u64::MAX,
    filter: EVFILT_READ,
    flags: EV_ADD | EV_CLEAR,
    fflags: 0,
    data: 0,
    udata: 0,
    ext: [0, 0],
  });
  change_li.extend((1..LARGE_CHANGE_CNT).map(|idx| user_change(idx as u64 + 1, EV_ADD | EV_CLEAR)));
  driver.inner.borrow_mut().change_li = change_li;
  assert!(
    driver.flush_submit().is_err(),
    "a dead descriptor must fail the flush"
  );
  assert_eq!(
    driver.pending_change_cnt(),
    0,
    "a rejection no longer aborts the walk, so the later chunk is submitted too"
  );
}

/// Every rejection of a consumed chunk must reach its waiter, not just the first.
///
/// The kernel answers a rejected change with an error receipt but still consumes
/// the whole chunk, so the loop may neither abort the receipt walk nor treat the
/// remaining rejections as applied. Both sockets below stage an `EVFILT_READ`
/// change for an invalid descriptor, making both changes of the chunk fail.
#[test]
#[cfg(feature = "net")]
fn flush_submit_dispatches_every_rejection_of_a_chunk() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let first = sock_ready();
  let second = sock_ready();
  let mut inner = driver.inner.borrow_mut();
  let first_key = inner.reactor.ready.register(Rc::downgrade(&first));
  let second_key = inner.reactor.ready.register(Rc::downgrade(&second));
  inner.change_li = vec![
    reg_change(u64::MAX, EVFILT_READ, first_key),
    reg_change(u64::MAX, EVFILT_READ, second_key),
  ];
  inner.pending_reg_li = vec![
    pending_reg(&first, first_key, 1),
    pending_reg(&second, second_key, 2),
  ];
  drop(inner);
  assert!(
    driver.flush_submit().is_err(),
    "a rejected chunk must fail the flush"
  );
  let mut cx = Context::from_waker(Waker::noop());
  for (ready, side) in [(&first, "first"), (&second, "second")] {
    assert!(
      matches!(ready.poll_read(&mut cx, READ_MASK), Poll::Ready(Err(_))),
      "the read side of the {side} rejected socket must fail instead of parking"
    );
    assert!(
      matches!(
        ready.poll_write(&mut cx, MacDriver::WRITE_MASK),
        Poll::Ready(Err(_))
      ),
      "the write side of the {side} rejected socket must fail instead of parking"
    );
  }
}

#[test]
fn submit_wait_large_change_batch() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  driver.inner.borrow_mut().change_li = (1..=LARGE_CHANGE_CNT)
    .map(|ident| user_change(ident as u64, EV_ADD | EV_CLEAR))
    .collect();
  driver
    .submit_wait(Some(Duration::ZERO))
    .expect("a large batch must be flushed before the scan");
  assert_eq!(
    driver.pending_change_cnt(),
    0,
    "the whole batch must reach the kernel"
  );
}

/// Readiness state of one socket a pending registration marks.
#[cfg(feature = "net")]
pub(crate) fn sock_ready() -> Rc<SockReady> {
  Rc::new(SockReady::detached(Domain::V4, SockType::Stream))
}

/// One staged change `key` addresses.
#[cfg(feature = "net")]
fn reg_change(ident: u64, filter: i16, key: ReadyKey) -> kevent64_s {
  kevent64_s {
    ident,
    filter,
    flags: EV_ADD | EV_CLEAR,
    fflags: 0,
    data: 0,
    udata: key.encode(),
    ext: [0, 0],
  }
}

/// One pending registration whose last staged change sits at `end_idx`.
#[cfg(feature = "net")]
pub(crate) fn pending_reg(ready: &Rc<SockReady>, key: ReadyKey, end_idx: usize) -> PendingReg {
  PendingReg {
    key,
    ready: Rc::clone(ready),
    end_idx,
  }
}

#[test]
#[cfg(feature = "net")]
fn split_prefix_keeps_its_socket_pending_and_renumbers_the_suffix() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let first = sock_ready();
  let second = sock_ready();
  let first_key = ReadyKey::new(0, 1);
  let second_key = ReadyKey::new(1, 1);
  {
    let mut inner = driver.inner.borrow_mut();
    inner.change_li = vec![
      reg_change(1, EVFILT_READ, first_key),
      reg_change(2, EVFILT_READ, second_key),
    ];
    inner.pending_reg_li = vec![
      pending_reg(&first, first_key, 1),
      pending_reg(&second, second_key, 2),
    ];
  }
  // Only the first staged change reached the kernel.
  driver.inner.borrow_mut().mark_pending_prefix(1);
  {
    let inner = driver.inner.borrow();
    assert!(
      first.registered(),
      "a consumed single change registers its socket"
    );
    assert!(!second.registered(), "the second socket is still staged");
    assert_eq!(inner.pending_reg_li.len(), 1);
    assert_eq!(
      inner.pending_reg_li[0].end_idx, 1,
      "the untouched suffix is renumbered against the new front"
    );
  }
  driver.inner.borrow_mut().mark_pending_prefix(1);
  assert!(
    second.registered(),
    "the second socket marks once its change is consumed"
  );
  assert!(
    driver.inner.borrow().pending_reg_li.is_empty(),
    "no registration stays pending"
  );
}

#[test]
#[cfg(feature = "net")]
fn compact_drops_changes_of_released_sockets() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let live = sock_ready();
  let released = sock_ready();
  let tail = sock_ready();
  let mut inner = driver.inner.borrow_mut();
  let live_key = inner.reactor.ready.register(Rc::downgrade(&live));
  let released_key = inner.reactor.ready.register(Rc::downgrade(&released));
  let tail_key = inner.reactor.ready.register(Rc::downgrade(&tail));
  // The first socket adopted and then staged a write interest, so its entry
  // moved behind the tails and holds the last change.
  inner.change_li = vec![
    reg_change(1, EVFILT_READ, live_key),
    reg_change(2, EVFILT_READ, released_key),
    reg_change(3, EVFILT_READ, tail_key),
    reg_change(1, EVFILT_WRITE, live_key),
  ];
  inner.pending_reg_li = vec![
    pending_reg(&released, released_key, 2),
    pending_reg(&tail, tail_key, 3),
    pending_reg(&live, live_key, 4),
  ];
  for key in [live_key, released_key, tail_key] {
    inner.note_staged(key);
  }
  assert!(inner.reactor.ready.unregister(released_key));
  inner.note_release(released_key);
  inner.compact_dead_change();
  assert_eq!(
    inner.change_li.len(),
    3,
    "the released socket's staged change leaves the list"
  );
  assert_eq!(inner.pending_reg_li.len(), 2);
  assert_eq!(
    inner.pending_reg_li[0].end_idx, 2,
    "the tail registration moves up behind the removed change"
  );
  assert_eq!(inner.pending_reg_li[1].end_idx, 3);
  drop(inner);
  driver.inner.borrow_mut().mark_pending_prefix(2);
  assert!(
    tail.registered(),
    "the re-derived index marks the tail socket"
  );
  assert!(!live.registered(), "the write interest is still staged");
  driver.inner.borrow_mut().mark_pending_prefix(1);
  assert!(live.registered(), "the write interest completes its socket");
}

/// A submitted batch marks its sockets through the recorded handles, even
/// when none of their keys is in the readiness table.
///
/// The keys below were never registered, so a decode-then-`lookup` marking
/// path would find no slot and leave every socket unregistered. The recorded
/// `Rc<SockReady>` reaches each socket in O(1) per consumed change, so the cost
/// stays independent of the staged change count.
#[test]
#[cfg(feature = "net")]
fn mark_registered_marks_without_ready_table_lookup() {
  const REG_CNT: usize = 1024;
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let mut ready_li = Vec::with_capacity(REG_CNT);
  let mut pending_li = Vec::with_capacity(REG_CNT);
  for idx in 0..REG_CNT {
    let ready = sock_ready();
    let key = ReadyKey::new(idx as u32, 1);
    let inner = driver.inner.borrow();
    assert!(
      inner.reactor.ready.lookup(key).is_none(),
      "the fixture key must not resolve through the readiness table"
    );
    drop(inner);
    pending_li.push(pending_reg(&ready, key, idx + 1));
    ready_li.push(ready);
  }
  driver.inner.borrow_mut().pending_reg_li = pending_li;
  driver.inner.borrow_mut().mark_pending_prefix(REG_CNT);
  assert!(
    driver.inner.borrow().pending_reg_li.is_empty(),
    "the whole batch is consumed"
  );
  assert!(
    ready_li.iter().all(|ready| ready.registered()),
    "every socket must be marked from its recorded handle, not from a lookup"
  );
}

/// Opens one descriptor for a queued release.
#[cfg(feature = "net")]
fn null_fd() -> OwnedFd {
  File::open("/dev/null")
    .expect("open the null device")
    .into()
}

/// A turn drains only the group of its own loop.
///
/// Another loop keeps a much longer queue here; draining this loop must not
/// walk, purge or close any of those entries, and the other group must still
/// be there for its own turn.
#[test]
#[cfg(feature = "net")]
fn drain_deferred_release_only_takes_its_own_group() {
  const OTHER_CNT: usize = 128;
  let (busy, _busy_wake) = MacDriver::new(&DriverCfg::new()).expect("create the busy driver");
  let (idle, _idle_wake) = MacDriver::new(&DriverCfg::new()).expect("create the idle driver");
  let busy_owner = Rc::downgrade(&busy.inner);
  let idle_owner = Rc::downgrade(&idle.inner);
  for idx in 0..OTHER_CNT {
    defer_release(&busy_owner, ReadyKey::new(idx as u32, 1), null_fd());
  }
  defer_release(&idle_owner, ReadyKey::new(0, 1), null_fd());
  // A staged change of the busy loop must survive the other loop's drain.
  busy.inner.borrow_mut().change_li = vec![reg_change(9, EVFILT_READ, ReadyKey::new(0, 1))];
  assert!(!DEFER.with(|queue| queue.is_empty()));

  idle.drain_deferred();
  assert!(
    !DEFER.with(|queue| queue.is_empty()),
    "only the own release is consumed and the other loop's stay queued"
  );
  assert_eq!(
    busy.inner.borrow().change_li.len(),
    1,
    "the other loop's staged change must not be purged"
  );

  busy.drain_deferred();
  assert!(
    DEFER.with(|queue| queue.is_empty()),
    "the busy group drains later"
  );
}

/// A write interest queued before the socket was parked must be dropped by the
/// next drain instead of re-arming `EVFILT_WRITE` on the main `kqueue`.
#[test]
#[cfg(feature = "net")]
fn parked_socket_drops_queued_write_interest() {
  use hio_trait::{NetDriver, SockCfg};

  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let unbound = driver
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("open a socket");
  let sock = driver.sock_adopt(unbound).expect("adopt the socket");
  let fd = sock.raw_fd();
  let key = sock.0.ready().key();
  defer_write_interest(&Rc::downgrade(&driver.inner), key);
  let sock = match driver.suspend_sock(sock) {
    Ok(sock) => sock,
    Err(_) => panic!("park the socket"),
  };
  // The queued interest predates the park, so it must find no owner.
  driver.drain_deferred();
  {
    let inner = driver.inner().borrow();
    assert!(
      !inner.sock_key_by_fd.contains_key(&fd),
      "a parked socket owns no descriptor entry"
    );
    assert!(
      inner.pending_reg_li.is_empty(),
      "a parked socket owns no pending registration"
    );
  }
  assert_eq!(
    driver.pending_change_cnt(),
    0,
    "a parked socket stages no change"
  );
  assert!(
    !sock.0.ready().write_armed(),
    "a parked socket holds no write interest"
  );

  // Resuming stages the read filter, and only the kernel acceptance marks the
  // socket registered again.
  let sock = driver.resume_sock(sock).expect("resume the socket");
  assert!(
    !sock.0.ready().registered(),
    "resume waits for the kernel to accept the change"
  );
  {
    let inner = driver.inner().borrow();
    assert_eq!(inner.sock_key_by_fd.get(&fd), Some(&key));
    assert_eq!(inner.pending_reg_li.len(), 1);
  }
  assert_eq!(
    driver.pending_change_cnt(),
    1,
    "the resume stages one EVFILT_READ"
  );
  driver
    .submit_wait(Some(Duration::ZERO))
    .expect("a zero wait flushes the staged change");
  assert!(
    sock.0.ready().registered(),
    "the accepted change marks the socket registered"
  );
  assert_eq!(driver.pending_change_cnt(), 0);
  drop(sock);
}
