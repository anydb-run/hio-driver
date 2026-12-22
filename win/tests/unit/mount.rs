//! In-crate assertions of the Windows mount watch.
//!
//! The snapshot normalizer, the loop-side watch table and the
//! configuration-manager filter are private, so these tests run from inside the
//! crate; the public `MountWatchDriver` path is covered by `tests/mount.rs`.

use core::mem::size_of;
use std::{
  cell::{Cell, RefCell},
  io,
  rc::Weak,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Wake, Waker},
};

use hio_slab::wait::WaitId;
use hio_trait::{
  MountEvent, MountEventKind, PathOwned, VolumeInfo, assert_align, assert_size, diff_mount_li,
  sort_mount_li,
};
use windows_sys::Win32::Foundation::{
  ERROR_ACCESS_DENIED, ERROR_BAD_NETPATH, ERROR_NO_MEDIA_IN_DRIVE, ERROR_NOT_CONNECTED,
  ERROR_NOT_READY,
};

use super::{
  MountState, WinMountWatch,
  cm::{
    CM_NOTIFY_FILTER_BYTE, CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, CmNotifyFilter, MountNotifyCtx,
  },
  snapshot::volume_absent,
};

/// Builds one snapshot entry with the attributes the diff compares.
fn mount_event(kind: MountEventKind, mount_point: &str, fs_type: &str) -> MountEvent {
  MountEvent {
    kind,
    mount_point: PathOwned::from(mount_point),
    fs_type: String::from(fs_type),
    vol_info: VolumeInfo {
      block_size: 4096,
      ..VolumeInfo::default()
    },
  }
}

#[test]
fn normalize_drops_repeated_drive() {
  let mut event_li = vec![
    mount_event(MountEventKind::Mounted, "D:\\", "FAT32"),
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
  ];
  sort_mount_li(&mut event_li);
  assert_eq!(
    event_li.len(),
    2,
    "a drive reported twice collapses into one entry: {event_li:?}"
  );
  assert!(
    event_li.is_sorted_by(|a, b| a.mount_point.as_bytes() < b.mount_point.as_bytes()),
    "the snapshot stays strictly increasing: {event_li:?}"
  );
  let mut out_li = Vec::new();
  diff_mount_li(&event_li, &event_li, &mut out_li);
  assert!(
    out_li.is_empty(),
    "identical snapshots report nothing: {out_li:?}"
  );
}

#[test]
fn volume_absent_only_covers_missing_media() {
  for code in [
    ERROR_NOT_READY,
    ERROR_NO_MEDIA_IN_DRIVE,
    ERROR_BAD_NETPATH,
    ERROR_NOT_CONNECTED,
  ] {
    assert!(
      volume_absent(&io::Error::from_raw_os_error(code as i32)),
      "code {code} marks the drive as absent"
    );
  }
  assert!(
    !volume_absent(&io::Error::from_raw_os_error(ERROR_ACCESS_DENIED as i32)),
    "a denied volume query fails the snapshot"
  );
  assert!(
    !volume_absent(&io::Error::other("no os code")),
    "an error without an OS code fails the snapshot"
  );
}

#[test]
fn generation_gap_reports_overflow() {
  let mut state = MountState::new();
  let id = state.alloc_id();
  state.on_notify(&mut Vec::new());
  assert_eq!(
    state.take_notify(id),
    Some((false, 1)),
    "one pending notification is a plain wake"
  );
  state.commit_notify(id, 1);
  state.on_notify(&mut Vec::new());
  state.on_notify(&mut Vec::new());
  assert_eq!(
    state.take_notify(id),
    Some((true, 3)),
    "two notifications behind one poll are an overflow"
  );
  state.commit_notify(id, 3);
  assert_eq!(
    state.take_notify(id),
    None,
    "a drained watch reports nothing until the next notification"
  );
}

#[test]
fn commit_notify_is_monotonic() {
  let mut state = MountState::new();
  let id = state.alloc_id();
  state.on_notify(&mut Vec::new());
  assert_eq!(state.take_notify(id), Some((false, 1)));
  state.commit_notify(id, 1);

  state.on_notify(&mut Vec::new());
  assert_eq!(state.take_notify(id), Some((false, 2)));
  state.commit_notify(id, 2);

  // An older or equal generation must never rewind `seen_gen`.
  state.commit_notify(id, 1);
  state.commit_notify(id, 2);
  state.on_notify(&mut Vec::new());
  assert_eq!(
    state.take_notify(id),
    Some((false, 3)),
    "ignoring stale commit_notify keeps the next single notification non-overflowing"
  );

  // Committing on a vanished slot is a no-op.
  assert!(state.close(id, &mut Vec::new()).is_none());
  state.commit_notify(id, 4);
}

#[test]
fn cm_notify_filter_matches_the_windows_abi() {
  assert_size!(CmNotifyFilter, CM_NOTIFY_FILTER_BYTE);
  #[cfg(target_pointer_width = "64")]
  assert_align!(CmNotifyFilter, 8);
  #[cfg(target_pointer_width = "32")]
  assert_align!(CmNotifyFilter, 4);
  let filter = CmNotifyFilter::volume_interface();
  assert_eq!(
    usize::try_from(filter.cb_size).expect("the filter size fits a u32"),
    size_of::<CmNotifyFilter>()
  );
  assert_eq!(filter.filter_type, CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE);
}

#[test]
fn mount_notify_context_is_send_sync() {
  fn assert_send_sync<T: Send + Sync>() {}
  assert_send_sync::<MountNotifyCtx>();
}

/// Wakes a parked task and counts the calls.
struct CountWake(Arc<AtomicUsize>);

impl Wake for CountWake {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// Builds one counting waker.
fn count_waker(cnt: &Arc<AtomicUsize>) -> Waker {
  Waker::from(Arc::new(CountWake(Arc::clone(cnt))))
}

/// Parks one wait on `id` and returns the token that names it.
fn park(state: &mut MountState, id: usize, wait: WaitId, waker: &Waker) -> WaitId {
  let (wait, stale) = state
    .park_waker(id, wait, waker)
    .expect("the slot stays open");
  assert!(stale.is_none(), "a fresh registration replaces nothing");
  wait
}

/// Drains every waker of `state` and runs it.
fn fire(state: &mut MountState) -> usize {
  let mut waker_li = Vec::new();
  state.on_notify(&mut waker_li);
  let cnt = waker_li.len();
  for waker in waker_li {
    waker.wake();
  }
  cnt
}

/// Two concurrent waits on one slot both survive a notification.
#[test]
fn concurrent_waits_both_wake_on_notify() {
  let mut state = MountState::new();
  let id = state.alloc_id();
  let (first_cnt, second_cnt) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
  let first = park(&mut state, id, WaitId::None, &count_waker(&first_cnt));
  let second = park(&mut state, id, WaitId::None, &count_waker(&second_cnt));
  assert_ne!(first, second, "every wait owns its own registration");

  assert_eq!(fire(&mut state), 2, "a notification wakes every wait");
  assert_eq!(first_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(second_cnt.load(Ordering::Relaxed), 1);

  // A drained slot keeps no stale registration behind.
  assert!(state.cancel_waker(id, first).is_none());
  assert!(state.cancel_waker(id, second).is_none());
  assert_eq!(fire(&mut state), 0, "nothing is left to wake");
}

/// Cancelling the first of two waits leaves the second registered.
#[test]
fn cancel_first_keeps_the_second_registered() {
  let mut state = MountState::new();
  let id = state.alloc_id();
  let (first_cnt, second_cnt) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
  let first = park(&mut state, id, WaitId::None, &count_waker(&first_cnt));
  park(&mut state, id, WaitId::None, &count_waker(&second_cnt));
  assert!(
    state.cancel_waker(id, first).is_some(),
    "the first wait removes its own waker"
  );

  assert_eq!(fire(&mut state), 1, "the surviving wait still wakes");
  assert_eq!(first_cnt.load(Ordering::Relaxed), 0);
  assert_eq!(second_cnt.load(Ordering::Relaxed), 1);
}

/// Cancelling the second of two waits must only remove its own registration.
#[test]
fn cancel_second_keeps_the_first_registered() {
  let mut state = MountState::new();
  let id = state.alloc_id();
  let (first_cnt, second_cnt) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
  park(&mut state, id, WaitId::None, &count_waker(&first_cnt));
  let second = park(&mut state, id, WaitId::None, &count_waker(&second_cnt));
  assert!(
    state.cancel_waker(id, second).is_some(),
    "the second wait removes its own waker"
  );

  assert_eq!(fire(&mut state), 1, "the first wait still wakes");
  assert_eq!(first_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(second_cnt.load(Ordering::Relaxed), 0);
}

/// Two waits of one task share a wake target, yet each stays its own
/// registration, so cancelling one still leaves exactly one wake.
#[test]
fn shared_waker_cancels_only_one_registration() {
  for cancel_first in [true, false] {
    let mut state = MountState::new();
    let id = state.alloc_id();
    let cnt = Arc::new(AtomicUsize::new(0));
    let waker = count_waker(&cnt);
    let first = park(&mut state, id, WaitId::None, &waker);
    let second = park(&mut state, id, WaitId::None, &waker);
    assert_ne!(first, second, "the same waker parks twice");

    let cancelled = if cancel_first { first } else { second };
    assert!(state.cancel_waker(id, cancelled).is_some());
    assert_eq!(fire(&mut state), 1, "one registration survives");
    assert_eq!(
      cnt.load(Ordering::Relaxed),
      1,
      "the shared target is woken once"
    );
  }
}

/// A re-poll with another waker refreshes its own registration and hands the
/// replaced waker back for a drop outside the driver borrow.
#[test]
fn re_poll_replaces_only_its_own_waker() {
  let mut state = MountState::new();
  let id = state.alloc_id();
  let (stale_cnt, live_cnt) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
  let token = park(&mut state, id, WaitId::None, &count_waker(&stale_cnt));
  let (token, stale) = state
    .park_waker(id, token, &count_waker(&live_cnt))
    .expect("the slot stays open");
  assert!(stale.is_some(), "the re-poll displaces the stale waker");
  drop(stale);

  assert_eq!(fire(&mut state), 1, "only the live waker is parked");
  assert_eq!(stale_cnt.load(Ordering::Relaxed), 0);
  assert_eq!(live_cnt.load(Ordering::Relaxed), 1);
  assert!(state.cancel_waker(id, token).is_none());
}

/// Closing a slot drains every concurrent wait and releases the registration.
#[test]
fn close_drains_every_concurrent_wait() {
  let mut state = MountState::new();
  let id = state.alloc_id();
  let (first_cnt, second_cnt) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
  park(&mut state, id, WaitId::None, &count_waker(&first_cnt));
  park(&mut state, id, WaitId::None, &count_waker(&second_cnt));

  let mut stale_li = Vec::new();
  assert!(
    state.close(id, &mut stale_li).is_none(),
    "no notification was registered"
  );
  assert_eq!(stale_li.len(), 2, "both waits leave the closed slot");
  for waker in stale_li {
    waker.wake();
  }
  assert_eq!(first_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(second_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(state.watch_cnt(), 0);
  assert!(
    state.park_waker(id, WaitId::None, Waker::noop()).is_none(),
    "a closed slot accepts no new wait"
  );
}

/// Restoring a consumed notification preserves overflow state, upgrades a
/// mid-offload or double-cancelled notification to overflow, and wakes every
/// parked waiter.
#[test]
fn restore_pending_preserves_missed_and_wakes_waiter_li() {
  let mut state = MountState::new();
  let id = state.alloc_id();

  // Consuming the initial dirty slot reports generation 0 without overflow.
  assert_eq!(state.take_notify(id), Some((false, 0)));
  let (first_cnt, second_cnt) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
  park(&mut state, id, WaitId::None, &count_waker(&first_cnt));
  park(&mut state, id, WaitId::None, &count_waker(&second_cnt));
  let mut waker_li = Vec::new();
  state.restore_pending(id, false, &mut waker_li);
  assert_eq!(waker_li.len(), 2, "every concurrent waiter is drained");
  for waker in waker_li.drain(..) {
    waker.wake();
  }
  assert_eq!(first_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(second_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(state.take_notify(id), Some((false, 0)));

  // Restoring an already-missed notification keeps `missed = true` and wakes
  // any waiter parked behind it.
  state.on_notify(&mut Vec::new());
  state.on_notify(&mut Vec::new());
  assert_eq!(state.take_notify(id), Some((true, 2)));
  let missed_cnt = Arc::new(AtomicUsize::new(0));
  park(&mut state, id, WaitId::None, &count_waker(&missed_cnt));
  state.restore_pending(id, true, &mut waker_li);
  for waker in waker_li.drain(..) {
    waker.wake();
  }
  assert_eq!(missed_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(state.take_notify(id), Some((true, 2)));
  state.commit_notify(id, 2);

  // When a new notification lands while an offload snapshot is running,
  // cancelling that snapshot must promote the combined gap to `missed = true`.
  state.on_notify(&mut Vec::new());
  let (missed, taken_gen) = state.take_notify(id).expect("consume one notification");
  assert!(!missed && taken_gen == 3);
  state.on_notify(&mut Vec::new());
  let mid_cnt = Arc::new(AtomicUsize::new(0));
  park(&mut state, id, WaitId::None, &count_waker(&mid_cnt));
  state.restore_pending(id, missed, &mut waker_li);
  for waker in waker_li.drain(..) {
    waker.wake();
  }
  assert_eq!(mid_cnt.load(Ordering::Relaxed), 1);
  assert_eq!(
    state.take_notify(id),
    Some((true, 4)),
    "a mid-offload notify collapsed with a cancelled snapshot sets missed"
  );
  state.commit_notify(id, 4);

  // Double-cancel across two notifications without any committed snapshot:
  // notify #1 taken -> cancel -> notify #1 retaken -> notify #2 arrives -> cancel
  // -> next take_notify must report `missed == true`.
  state.on_notify(&mut Vec::new());
  let (missed_1, gen_1) = state.take_notify(id).expect("take notify #1");
  assert!(!missed_1 && gen_1 == 5);
  state.restore_pending(id, missed_1, &mut waker_li);
  assert!(waker_li.is_empty());

  let (missed_retaken, gen_retaken) = state.take_notify(id).expect("retake notify #1");
  assert!(!missed_retaken && gen_retaken == 5);
  state.on_notify(&mut Vec::new());
  state.restore_pending(id, missed_retaken, &mut waker_li);
  assert!(waker_li.is_empty());
  assert_eq!(
    state.take_notify(id),
    Some((true, 6)),
    "double-cancelled offloads across two notifications must report overflow"
  );

  // Restoring a vanished slot is a no-op.
  assert!(state.close(id, &mut waker_li).is_none());
  state.restore_pending(id, true, &mut waker_li);
  assert!(waker_li.is_empty());
}

/// Builds a closed in-memory `WinMountWatch` for pure `apply_snapshot` ordering tests.
fn synthetic_watch() -> WinMountWatch {
  WinMountWatch {
    id: 0,
    closed: Cell::new(true),
    driver: Weak::new(),
    next_seq: Cell::new(0),
    prev_seq: Cell::new(0),
    prev_li: RefCell::new(Vec::new()),
  }
}

/// A first-round snapshot that resumes after a newer one already committed must
/// be dropped without diffing or rewinding `prev_li`.
#[test]
fn out_of_order_first_round_snapshot_is_dropped() {
  let watch = synthetic_watch();
  let mut out_li = Vec::new();
  let newer = vec![
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
    mount_event(MountEventKind::Mounted, "D:\\", "FAT32"),
  ];
  assert_eq!(watch.apply_snapshot(2, newer, false, &mut out_li), Some(2));
  assert_eq!(out_li.len(), 2);

  let older = vec![mount_event(MountEventKind::Mounted, "C:\\", "NTFS")];
  assert_eq!(watch.apply_snapshot(1, older, false, &mut out_li), None);
  assert_eq!(out_li.len(), 2, "stale snapshot emits no bogus unmount");
  assert_eq!(watch.prev_seq.get(), 2);
  assert_eq!(watch.prev_li.borrow().len(), 2);
}

/// Concurrent steady-state snapshots finishing out of submission order must
/// reject `seq <= prev_seq` without emitting events or rewinding `prev_li`.
#[test]
fn out_of_order_steady_snapshot_is_dropped() {
  let watch = synthetic_watch();
  assert_eq!(watch.claim_seq(), 1);
  assert_eq!(watch.claim_seq(), 2);
  assert_eq!(watch.claim_seq(), 3);

  let mut out_li = Vec::new();
  let base = vec![mount_event(MountEventKind::Mounted, "C:\\", "NTFS")];
  assert_eq!(watch.apply_snapshot(1, base, false, &mut out_li), Some(1));

  let newer = vec![
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
    mount_event(MountEventKind::Mounted, "D:\\", "FAT32"),
  ];
  assert_eq!(watch.apply_snapshot(3, newer, false, &mut out_li), Some(1));
  assert_eq!(out_li.len(), 2);
  assert_eq!(out_li[1].mount_point.as_bytes(), b"D:\\");

  // Both strictly older and equal sequence numbers are rejected, even with `missed = true`.
  let older = vec![mount_event(MountEventKind::Mounted, "C:\\", "NTFS")];
  assert_eq!(
    watch.apply_snapshot(2, older.clone(), true, &mut out_li),
    None
  );
  assert_eq!(watch.apply_snapshot(3, older, true, &mut out_li), None);
  assert_eq!(out_li.len(), 2);
  assert_eq!(watch.prev_seq.get(), 3);
  assert_eq!(watch.prev_li.borrow().len(), 2);

  let latest = vec![
    mount_event(MountEventKind::Mounted, "C:\\", "NTFS"),
    mount_event(MountEventKind::Mounted, "D:\\", "FAT32"),
    mount_event(MountEventKind::Mounted, "E:\\", "exFAT"),
  ];
  assert_eq!(watch.apply_snapshot(4, latest, false, &mut out_li), Some(1));
  assert_eq!(out_li.len(), 3);
  assert_eq!(out_li[2].mount_point.as_bytes(), b"E:\\");
  assert_eq!(watch.prev_seq.get(), 4);
  assert_eq!(watch.prev_li.borrow().len(), 3);
}
