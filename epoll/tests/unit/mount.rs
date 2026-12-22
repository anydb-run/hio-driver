//! Mount-slot lifecycle and concurrent wait registration assertions.
//!
//! Several tasks may await one `EpollMountWatch` at once, so every wait keeps
//! its own registration and its cancellation must leave the others parked.
#![expect(
  clippy::disallowed_types,
  reason = "the tests count wakes through a shared atomic"
)]

use std::{
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Context, Wake},
};

use hio_trait::{DriverCfg, Platform};

use super::*;
use crate::epoll::EpollPlatform;

/// Wakes a parked task and counts the calls.
struct CountWake(Arc<AtomicUsize>);

impl Wake for CountWake {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// Waker that counts its wakes in `cnt`.
fn counted_waker(cnt: &Arc<AtomicUsize>) -> Waker {
  Waker::from(Arc::new(CountWake(Arc::clone(cnt))))
}

/// Creates one loop with the default geometry.
fn new_driver() -> (Rc<EpollDriver>, EpollMountWatch) {
  let driver = EpollPlatform::new_driver(&DriverCfg::new())
    .expect("create the loop")
    .0;
  let watch = driver.mount_watch_open().expect("open the mount watch");
  (driver, watch)
}

#[test]
fn slot_reuse_and_broadcast_wake() {
  let mut state = MountState::new();
  let first = state.alloc();
  let second = state.alloc();
  assert_eq!(state.watch_cnt(), 2);

  let mut waker_li = Vec::new();
  state.on_event(&mut waker_li);
  assert!(state.slot_mut(first).is_some_and(|slot| slot.dirty));
  assert!(state.slot_mut(second).is_some_and(|slot| slot.dirty));

  let mut stale_li = Vec::new();
  state.remove(first, &mut stale_li);
  assert!(stale_li.is_empty());
  assert_eq!(state.watch_cnt(), 1);
  // The freed index is handed out again under a new generation.
  let third = state.alloc();
  assert_eq!(third.idx, first.idx);
  assert_ne!(third, first);
  assert_eq!(state.watch_cnt(), 2);

  state.remove(second, &mut stale_li);
  state.remove(third, &mut stale_li);
  // A repeated release must not queue the index again or underflow the count.
  state.remove(third, &mut stale_li);
  assert!(stale_li.is_empty());
  assert_eq!(state.watch_cnt(), 0);
}

#[test]
fn unknown_slot_is_ignored() {
  let mut state = MountState::new();
  assert!(state.slot_mut(ReadyKey::new(0, 1)).is_none());
  // An unknown index is dropped instead of indexing out of bounds.
  let mut stale_li = Vec::new();
  state.remove(ReadyKey::new(7, 1), &mut stale_li);
  assert!(stale_li.is_empty());
  assert_eq!(state.watch_cnt(), 0);
}

/// Releasing a slot hands back every parked waker, not just one of them.
#[test]
fn release_drains_every_parked_wait() {
  let mut state = MountState::new();
  let key = state.alloc();
  let first = Waker::noop().clone();
  let second = Waker::noop().clone();
  {
    let slot = state.slot_mut(key).expect("live slot");
    let (id, stale) = slot.wait.park(WaitId::None, &first);
    assert_ne!(id, WaitId::None);
    drop(stale);
    let (id, stale) = slot.wait.park(WaitId::None, &second);
    assert_ne!(id, WaitId::None);
    drop(stale);
  }
  let mut waker_li = Vec::new();
  state.remove(key, &mut waker_li);
  assert_eq!(waker_li.len(), 2, "every parked wait must be released");
  assert_eq!(state.watch_cnt(), 0);
}

/// Cancelling one of two waits of the same task leaves the other registration.
#[test]
fn cancelling_one_registration_keeps_the_other() {
  let mut state = MountState::new();
  let key = state.alloc();
  let waker = Waker::noop().clone();
  let (first, stale) = state
    .slot_mut(key)
    .expect("live slot")
    .wait
    .park(WaitId::None, &waker);
  drop(stale);
  let (second, stale) = state
    .slot_mut(key)
    .expect("live slot")
    .wait
    .park(WaitId::None, &waker);
  drop(stale);
  // Handles of one task are `will_wake`-indistinguishable, so only the
  // registration id can tell the two waits apart.
  assert_ne!(first, second);

  drop(state.cancel(key, first));
  let mut waker_li = Vec::new();
  state.on_event(&mut waker_li);
  assert_eq!(waker_li.len(), 1, "the surviving wait must still be woken");

  drop(state.cancel(key, second));
  let mut waker_li = Vec::new();
  state.on_event(&mut waker_li);
  assert!(waker_li.is_empty(), "no registration may survive a cancel");
}

/// Which of two concurrent waits is cancelled before the event is delivered.
#[derive(Clone, Copy)]
enum Cancel {
  /// Both waits stay alive and both must be woken.
  None,
  /// The first wait is cancelled; only the second must be woken.
  First,
  /// The second wait is cancelled; only the first must be woken.
  Second,
}

fn assert_survivors_wake(shared: bool, cancel: Cancel) {
  let (driver, watch) = new_driver();
  // Consume a change that landed while the watch opened, so the polls below
  // park instead of returning a real diff.
  let mut sink = Vec::new();
  watch
    .watch
    .poll_and_diff(&mut sink)
    .expect("baseline the table");
  let a_cnt = Arc::new(AtomicUsize::new(0));
  let b_cnt = Arc::new(AtomicUsize::new(0));
  let a_waker = counted_waker(&a_cnt);
  // One task waiting twice shares the wake target but not the registration.
  let b_waker = if shared {
    a_waker.clone()
  } else {
    counted_waker(&b_cnt)
  };
  let mut out_a = Vec::new();
  let mut out_b = Vec::new();
  let mut first = Some(Box::pin(driver.mount_watch_next(&watch, &mut out_a)));
  let mut second = Some(Box::pin(driver.mount_watch_next(&watch, &mut out_b)));
  let mut a_cx = Context::from_waker(&a_waker);
  let mut b_cx = Context::from_waker(&b_waker);
  assert!(
    first
      .as_mut()
      .expect("live wait")
      .as_mut()
      .poll(&mut a_cx)
      .is_pending(),
    "the first wait must park"
  );
  assert!(
    second
      .as_mut()
      .expect("live wait")
      .as_mut()
      .poll(&mut b_cx)
      .is_pending(),
    "the second wait must park"
  );
  match cancel {
    Cancel::None => {}
    Cancel::First => drop(first.take()),
    Cancel::Second => drop(second.take()),
  }
  let mut waker_li = Vec::new();
  driver.inner().borrow_mut().mount.on_event(&mut waker_li);
  let live = match cancel {
    Cancel::None => 2,
    Cancel::First | Cancel::Second => 1,
  };
  assert_eq!(
    waker_li.len(),
    live,
    "the event must wake exactly the live waits"
  );
  for waker in waker_li {
    waker.wake();
  }
  let total = a_cnt.load(Ordering::Relaxed) + b_cnt.load(Ordering::Relaxed);
  assert_eq!(total, live, "each live wait must be woken once");
  drop((first, second));
  driver.mount_watch_close(watch).expect("close the watch");
}

#[test]
fn both_waits_of_one_task_wake_on_one_event() {
  assert_survivors_wake(true, Cancel::None);
}

#[test]
fn both_distinct_waits_wake_on_one_event() {
  assert_survivors_wake(false, Cancel::None);
}

#[test]
fn cancelling_first_wait_of_one_task_keeps_the_second() {
  assert_survivors_wake(true, Cancel::First);
}

#[test]
fn cancelling_second_wait_of_one_task_keeps_the_first() {
  assert_survivors_wake(true, Cancel::Second);
}

#[test]
fn cancelling_first_distinct_wait_keeps_the_second() {
  assert_survivors_wake(false, Cancel::First);
}

#[test]
fn cancelling_second_distinct_wait_keeps_the_first() {
  assert_survivors_wake(false, Cancel::Second);
}
