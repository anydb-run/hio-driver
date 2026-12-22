//! Watch-token slot reuse assertions.
//!
//! The token table is private to the crate, so the tests compile only through
//! the `#[path]` include of `src/watch.rs` and keep their private access.
#![expect(
  clippy::disallowed_types,
  reason = "the test counts wakes from a shared waker"
)]

use std::{
  pin::pin,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Context, Wake},
};

use hio_slab::GEN_MAX;
use hio_trait::DriverCfg;

use super::*;

/// Builds a directory vnode report carrying `token` and `flag`.
fn dir_ev(token: u64, flag: u32) -> kevent64_s {
  kevent64_s {
    ident: 0,
    filter: EVFILT_VNODE,
    flags: 0,
    fflags: flag,
    data: 0,
    udata: token,
    ext: [0, 0],
  }
}

/// Key a watch token carries.
fn token_key(token: u64) -> ReadyKey {
  ReadyKey::decode(token & !WATCH_UDATA_BIT)
}

#[test]
fn slot_reuse_rejects_stale_token() {
  let mut state = WatchState::new();
  let first = state.alloc(WatchKind::Dir {
    pending_flag: 0,
    err: None,
    wait: WaitSet::new(),
  });
  assert_ne!(first, u64::MAX);
  assert_eq!(token_key(first), ReadyKey::new(0, 1));

  let mut waker_li = Vec::new();
  state.on_event(&dir_ev(first, NOTE_WRITE), &mut waker_li);
  assert!(matches!(
    state.get_mut(first),
    Some(WatchKind::Dir { pending_flag, .. }) if *pending_flag == NOTE_WRITE
  ));

  assert!(matches!(state.remove(first), Some(WatchKind::Dir { .. })));
  assert!(state.get_mut(first).is_none());
  assert!(state.remove(first).is_none());

  let second = state.alloc(WatchKind::Proc {
    res: None,
    waker: None,
  });
  // The free index is reused with a new generation.
  assert_eq!(token_key(second).idx, token_key(first).idx);
  assert_ne!(second, first);
  assert_eq!(token_key(second), ReadyKey::new(0, 2));

  // A late report of the released generation is ignored.
  state.on_event(&dir_ev(first, NOTE_WRITE), &mut waker_li);
  assert!(matches!(
    state.get_mut(second),
    Some(WatchKind::Proc { res: None, .. })
  ));
  assert!(state.remove(first).is_none());
  assert!(matches!(state.remove(second), Some(WatchKind::Proc { .. })));
}

/// Two waits of one task install indistinguishable wakers, so cancelling the
/// first one must leave the second registration in place.
#[test]
fn cancelled_wait_keeps_the_other_install_of_one_task() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let token = driver.inner().borrow_mut().watch.alloc(WatchKind::Dir {
    pending_flag: 0,
    err: None,
    wait: WaitSet::new(),
  });
  let (id_a, id_b) = {
    let mut inner = driver.inner().borrow_mut();
    let Some(WatchKind::Dir { wait, .. }) = inner.watch.get_mut(token) else {
      panic!("the allocated slot is a directory watch");
    };
    let waker = Waker::noop();
    let (a, stale_a) = wait.park(WaitId::None, waker);
    assert!(stale_a.is_none());
    let (b, stale_b) = wait.park(WaitId::None, waker);
    assert!(stale_b.is_none());
    (a, b)
  };
  assert_ne!(id_a, id_b, "each park receives its own wait identity");
  // The first wait was cancelled; the second registration stays parked.
  drop(DirWaitGuard {
    driver: &driver,
    token,
    wait: id_a,
  });
  let still_parked = {
    let mut inner = driver.inner().borrow_mut();
    match inner.watch.get_mut(token) {
      Some(WatchKind::Dir { wait, .. }) => !wait.is_empty(),
      _ => false,
    }
  };
  assert!(
    still_parked,
    "a cancelled wait must not clear a concurrent wait's waker"
  );
  // Cancelling the live wait removes exactly its own registration.
  drop(DirWaitGuard {
    driver: &driver,
    token,
    wait: id_b,
  });
  let empty = {
    let mut inner = driver.inner().borrow_mut();
    match inner.watch.get_mut(token) {
      Some(WatchKind::Dir { wait, .. }) => wait.is_empty(),
      _ => false,
    }
  };
  assert!(empty);
}

/// An event drains every waker, and a wait whose registration was drained must
/// never overwrite a peer that re-parked in the meantime.
#[test]
fn drained_wait_identity_does_not_alias_a_later_registration() {
  let waker = Waker::noop();
  let mut wait = WaitSet::new();
  let (id_a, _) = wait.park(WaitId::None, waker);
  let (id_b, _) = wait.park(WaitId::None, waker);
  assert!(matches!(id_a, WaitId::One(_)));
  assert!(matches!(id_b, WaitId::Key(_)));

  let mut out_li = Vec::new();
  wait.drain(&mut out_li);
  assert_eq!(out_li.len(), 2);

  // The peer re-parks in the freed inline slot under a fresh identity.
  let (id_c, _) = wait.park(WaitId::None, waker);
  assert!(matches!(id_c, WaitId::One(_)));
  // The drained wait re-polling must not adopt the peer's registration.
  let (id_a2, _) = wait.park(id_a, waker);
  assert_ne!(id_a2, id_c, "a stale identity never aliases a new park");
  assert!(!wait.is_empty(), "the peer stays parked");
  assert!(
    wait.remove(id_a).is_none(),
    "the stale identity owns nothing"
  );
}

/// Builds a directory watch whose state fields are all that the event mapping
/// reads.
fn test_watch(filter: WatchFilter) -> MacDirWatch {
  MacDirWatch {
    dir_fd: Cell::new(None),
    closed: Cell::new(true),
    filter,
    token: 0,
    driver: Weak::new(),
  }
}

/// A rename-only watch maps a directory-level `NOTE_WRITE` to one empty-name
/// rename rescan hint, without duplicating a same-batch `NOTE_RENAME`.
#[test]
fn rename_only_filter_maps_entry_rename() {
  let watch = test_watch(WatchFilter::RENAME);
  let mut out_li = Vec::new();
  assert_eq!(push_flag_event(&watch, NOTE_WRITE, &mut out_li), 1);
  assert!(matches!(
    out_li.as_slice(),
    [DirEvent {
      kind: DirEventKind::RenameTo,
      ..
    }]
  ));

  out_li.clear();
  assert_eq!(
    push_flag_event(&watch, NOTE_WRITE | NOTE_RENAME, &mut out_li),
    1
  );
  assert!(matches!(
    out_li.as_slice(),
    [DirEvent {
      kind: DirEventKind::RenameTo,
      ..
    }]
  ));
}

#[test]
fn slot_wraps_after_last_generation() {
  let mut state = WatchState::with_gen(GEN_MAX);
  let last = state.alloc(WatchKind::Dir {
    pending_flag: 0,
    err: None,
    wait: WaitSet::new(),
  });
  assert_eq!(token_key(last), ReadyKey::new(0, GEN_MAX));
  assert!(state.get_mut(last).is_some());

  assert!(matches!(state.remove(last), Some(WatchKind::Dir { .. })));
  // The generation wraps instead of retiring the slot, so the next handout
  // reuses index zero under generation one.
  assert!(state.get_mut(last).is_none());

  let next = state.alloc(WatchKind::Proc {
    res: None,
    waker: None,
  });
  assert_eq!(token_key(next), ReadyKey::new(0, 1));
  assert_eq!(state.slot_li.slot_cnt(), 1);
  assert!(state.get_mut(next).is_some());
  assert!(matches!(state.remove(next), Some(WatchKind::Proc { .. })));
}

/// Wakes a parked task and counts the calls.
struct CountWake(Arc<AtomicUsize>);

impl Wake for CountWake {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// A re-poll that switches wakers must replace the parked one, so the next
/// event wakes the current waker and not the stale one.
#[test]
fn re_poll_with_another_waker_replaces_the_parked_waker() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver
    .dir_watch_open(PathView::new(b"."), WatchFilter::ALL)
    .expect("open the directory watch");
  let stale_cnt = Arc::new(AtomicUsize::new(0));
  let live_cnt = Arc::new(AtomicUsize::new(0));
  let stale_waker = Waker::from(Arc::new(CountWake(Arc::clone(&stale_cnt))));
  let live_waker = Waker::from(Arc::new(CountWake(Arc::clone(&live_cnt))));
  let mut stale_cx = Context::from_waker(&stale_waker);
  let mut live_cx = Context::from_waker(&live_waker);
  let mut out_li = Vec::new();
  {
    let mut fut = pin!(driver.dir_watch_next(&watch, &mut out_li));
    assert!(fut.as_mut().poll(&mut stale_cx).is_pending());
    assert!(fut.as_mut().poll(&mut live_cx).is_pending());
    let mut waker_li = Vec::new();
    driver
      .inner()
      .borrow_mut()
      .watch
      .on_event(&dir_ev(watch.token, NOTE_WRITE), &mut waker_li);
    for waker in waker_li {
      waker.wake();
    }
    assert_eq!(stale_cnt.load(Ordering::Relaxed), 0);
    assert_eq!(live_cnt.load(Ordering::Relaxed), 1);
    assert!(fut.as_mut().poll(&mut stale_cx).is_ready());
  }
  driver
    .dir_watch_close(watch)
    .expect("close the directory watch");
}
