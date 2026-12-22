//! Mount-snapshot compaction and watch-id reuse assertions.
//!
//! The compaction pass and the id allocator are private to the crate, so the
//! tests compile only through the `#[path]` include of `src/mount.rs` and
//! keep their private access.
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

use hio_buf::page_byte;
use hio_trait::{DriverCfg, VolumeInfo, sort_mount_li};

use super::*;

/// Block size used by the synthetic records.
///
/// The diff only compares the field, so the base page keeps the fixtures on
/// the same granularity as a real 16 KiB-page host instead of pinning 4 KiB.
fn block_byte() -> u64 {
  page_byte() as u64
}

/// Builds a mounted record for one mount point.
fn mount_ev(
  mount_point: impl Into<PathOwned>,
  fs_type: &str,
  block_size: u64,
  total_byte: u64,
  avail_byte: u64,
) -> MountEvent {
  MountEvent {
    kind: MountEventKind::Mounted,
    mount_point: mount_point.into(),
    fs_type: fs_type.to_owned(),
    vol_info: VolumeInfo {
      case_insensitive: false,
      block_size,
      total_byte,
      avail_byte,
    },
  }
}

#[test]
fn compact_keeps_last_stacked_record() {
  let mut entry_li = vec![
    mount_ev("/v", "hfs", 512, 100, 10),
    mount_ev("/w", "apfs", block_byte(), 200, 20),
    mount_ev("/v", "apfs", block_byte(), 300, 30),
  ];
  sort_mount_li(&mut entry_li);
  assert_eq!(entry_li.len(), 2);
  assert_eq!(entry_li[0].mount_point.as_bytes(), b"/v");
  assert_eq!(entry_li[0].fs_type, "apfs");
  assert_eq!(entry_li[0].vol_info.total_byte, 300);
  assert_eq!(entry_li[1].mount_point.as_bytes(), b"/w");
}

#[test]
fn compact_keeps_last_stacked_record_in_long_snapshot() {
  // 48 records exceed the insertion-sort partition of an unstable sort, so a
  // reordered duplicate would surface as a wrong top-most record here.
  let mut entry_li = Vec::new();
  for idx in 0..24u64 {
    entry_li.push(mount_ev(
      format!("/vol{idx:02}").as_str(),
      "hfs",
      512,
      idx,
      0,
    ));
  }
  for idx in 0..24u64 {
    entry_li.push(mount_ev(
      format!("/vol{idx:02}").as_str(),
      "apfs",
      block_byte(),
      1000 + idx,
      0,
    ));
  }
  sort_mount_li(&mut entry_li);
  assert_eq!(entry_li.len(), 24);
  for (idx, entry) in entry_li.iter().enumerate() {
    let idx = idx as u64;
    assert_eq!(
      entry.mount_point.as_bytes(),
      format!("/vol{idx:02}").as_bytes()
    );
    assert_eq!(entry.fs_type, "apfs");
    assert_eq!(entry.vol_info.block_size, block_byte());
    assert_eq!(entry.vol_info.total_byte, 1000 + idx);
  }
}

#[test]
fn compact_preserves_non_utf8_mount_point() {
  let mut entry_li = vec![
    mount_ev(b"/stack\xff".to_vec(), "hfs", 512, 100, 10),
    mount_ev(
      OsStr::from_bytes(b"/other\xfe"),
      "apfs",
      block_byte(),
      200,
      20,
    ),
    mount_ev(b"/stack\xff".to_vec(), "apfs", block_byte(), 300, 30),
  ];
  sort_mount_li(&mut entry_li);
  assert_eq!(entry_li.len(), 2);
  assert_eq!(entry_li[0].mount_point.as_bytes(), b"/other\xfe");
  assert_eq!(entry_li[1].mount_point.as_bytes(), b"/stack\xff");
  assert_eq!(entry_li[1].fs_type, "apfs");
  assert_eq!(entry_li[1].vol_info.total_byte, 300);
}

/// Synthetic `EVFILT_FS` event that raises every live mount slot.
fn fs_ev() -> kevent64_s {
  kevent64_s {
    ident: 0,
    filter: EVFILT_FS,
    flags: 0,
    fflags: VQ_MOUNT,
    data: 0,
    udata: 0,
    ext: [0, 0],
  }
}

/// Raises one mount event and runs the wakers outside the loop borrow.
fn fire_mount_event(driver: &MacDriver) {
  let mut waker_li = Vec::new();
  driver
    .inner()
    .borrow_mut()
    .mount
    .on_event(&fs_ev(), &mut waker_li);
  for waker in waker_li {
    waker.wake();
  }
}

/// Returns the live slot's current `EVFILT_FS` generation.
fn current_event_gen(driver: &MacDriver, watch: &MacMountWatch) -> u64 {
  driver
    .inner()
    .borrow()
    .mount
    .event_gen(watch.slot)
    .expect("mount slot is live")
}

#[test]
fn mount_state_reuses_released_slot() {
  let mut state = MountState::new();
  let first = state.alloc_slot();
  let second = state.alloc_slot();
  assert_ne!(first, second);
  assert!(state.remove(first).is_some());
  assert!(state.remove(first).is_none());
  let third = state.alloc_slot();
  // The released index is reused under a new generation, so the old handle can
  // never resolve to the new watch.
  assert_eq!(third.idx, first.idx);
  assert_ne!(third, first);
  assert!(!state.is_empty());
  assert!(state.remove(second).is_some());
  assert!(state.remove(third).is_some());
  assert!(state.is_empty());
}

/// Wakes a parked task and counts the calls.
struct CountWake(Arc<AtomicUsize>);

impl Wake for CountWake {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// A re-poll that switches wakers must replace the parked one, so the next
/// mount event wakes the current waker and not the stale one.
#[test]
fn re_poll_with_another_waker_replaces_the_parked_waker() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let stale_cnt = Arc::new(AtomicUsize::new(0));
  let live_cnt = Arc::new(AtomicUsize::new(0));
  let stale_waker = Waker::from(Arc::new(CountWake(Arc::clone(&stale_cnt))));
  let live_waker = Waker::from(Arc::new(CountWake(Arc::clone(&live_cnt))));
  let mut stale_cx = Context::from_waker(&stale_waker);
  let mut live_cx = Context::from_waker(&live_waker);
  {
    let observed_gen = current_event_gen(&driver, &watch);
    let mut fut = pin!(wait_change(&driver, &watch, observed_gen));
    assert!(fut.as_mut().poll(&mut stale_cx).is_pending());
    assert!(fut.as_mut().poll(&mut live_cx).is_pending());
    let ev = kevent64_s {
      ident: 0,
      filter: EVFILT_FS,
      flags: 0,
      fflags: VQ_MOUNT,
      data: 0,
      udata: 0,
      ext: [0, 0],
    };
    let mut waker_li = Vec::new();
    driver
      .inner()
      .borrow_mut()
      .mount
      .on_event(&ev, &mut waker_li);
    for waker in waker_li {
      waker.wake();
    }
    assert_eq!(stale_cnt.load(Ordering::Relaxed), 0);
    assert_eq!(live_cnt.load(Ordering::Relaxed), 1);
    assert!(fut.as_mut().poll(&mut stale_cx).is_ready());
  }
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

/// Cancelling the first of two concurrent waits removes only the inline
/// registration, so the surviving second wait receives the sole wake.
#[test]
fn cancelled_first_wait_leaves_the_second_parked() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let first_cnt = Arc::new(AtomicUsize::new(0));
  let second_cnt = Arc::new(AtomicUsize::new(0));
  let first_waker = Waker::from(Arc::new(CountWake(Arc::clone(&first_cnt))));
  let second_waker = Waker::from(Arc::new(CountWake(Arc::clone(&second_cnt))));
  let mut first_cx = Context::from_waker(&first_waker);
  let mut second_cx = Context::from_waker(&second_waker);
  {
    // Boxed so dropping the handle runs the wait guard, while the pinned
    // second wait stays parked on the stack.
    let observed_gen = current_event_gen(&driver, &watch);
    let mut first = Box::pin(wait_change(&driver, &watch, observed_gen));
    assert!(first.as_mut().poll(&mut first_cx).is_pending());
    let mut second = pin!(wait_change(&driver, &watch, observed_gen));
    assert!(second.as_mut().poll(&mut second_cx).is_pending());
    drop(first);
    fire_mount_event(&driver);
    assert_eq!(first_cnt.load(Ordering::Relaxed), 0);
    assert_eq!(second_cnt.load(Ordering::Relaxed), 1);
    assert!(second.as_mut().poll(&mut second_cx).is_ready());
  }
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

/// Cancelling the second of two concurrent waits must only remove its own
/// registration; the first wait keeps the wake it was promised.
#[test]
fn cancelled_second_wait_leaves_the_first_parked() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let first_cnt = Arc::new(AtomicUsize::new(0));
  let second_cnt = Arc::new(AtomicUsize::new(0));
  let first_waker = Waker::from(Arc::new(CountWake(Arc::clone(&first_cnt))));
  let second_waker = Waker::from(Arc::new(CountWake(Arc::clone(&second_cnt))));
  let mut first_cx = Context::from_waker(&first_waker);
  let mut second_cx = Context::from_waker(&second_waker);
  {
    let observed_gen = current_event_gen(&driver, &watch);
    let mut first = pin!(wait_change(&driver, &watch, observed_gen));
    assert!(first.as_mut().poll(&mut first_cx).is_pending());
    {
      let mut second = pin!(wait_change(&driver, &watch, observed_gen));
      assert!(second.as_mut().poll(&mut second_cx).is_pending());
    }
    fire_mount_event(&driver);
    assert_eq!(first_cnt.load(Ordering::Relaxed), 1);
    assert_eq!(second_cnt.load(Ordering::Relaxed), 0);
    assert!(first.as_mut().poll(&mut first_cx).is_ready());
  }
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

/// Two waits of one task share one wake target, so cancelling the first still
/// leaves exactly one registration behind and one wake to the survivor.
#[test]
fn cancelled_first_of_two_waits_sharing_a_waker_keeps_one_wake() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let cnt = Arc::new(AtomicUsize::new(0));
  let waker = Waker::from(Arc::new(CountWake(Arc::clone(&cnt))));
  let mut first_cx = Context::from_waker(&waker);
  let mut second_cx = Context::from_waker(&waker);
  {
    let observed_gen = current_event_gen(&driver, &watch);
    let mut first = Box::pin(wait_change(&driver, &watch, observed_gen));
    assert!(first.as_mut().poll(&mut first_cx).is_pending());
    let mut second = pin!(wait_change(&driver, &watch, observed_gen));
    assert!(second.as_mut().poll(&mut second_cx).is_pending());
    drop(first);
    fire_mount_event(&driver);
    assert_eq!(cnt.load(Ordering::Relaxed), 1);
    assert!(second.as_mut().poll(&mut second_cx).is_ready());
  }
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

/// `will_wake` cannot tell the two waits of one task apart, so cancelling the
/// later one must not clear the earlier registration.
#[test]
fn cancelled_second_of_two_waits_sharing_a_waker_keeps_one_wake() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let cnt = Arc::new(AtomicUsize::new(0));
  let waker = Waker::from(Arc::new(CountWake(Arc::clone(&cnt))));
  let mut first_cx = Context::from_waker(&waker);
  let mut second_cx = Context::from_waker(&waker);
  {
    let observed_gen = current_event_gen(&driver, &watch);
    let mut first = pin!(wait_change(&driver, &watch, observed_gen));
    assert!(first.as_mut().poll(&mut first_cx).is_pending());
    {
      let mut second = pin!(wait_change(&driver, &watch, observed_gen));
      assert!(second.as_mut().poll(&mut second_cx).is_pending());
    }
    fire_mount_event(&driver);
    assert_eq!(cnt.load(Ordering::Relaxed), 1);
    assert!(first.as_mut().poll(&mut first_cx).is_ready());
  }
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

/// A first-round snapshot that resumes after a newer one was committed must be
/// dropped: it predates the mount the newer snapshot already folded in, so
/// diffing it would report a bogus unmount and rewind the baseline.
#[test]
fn out_of_order_first_round_snapshot_is_dropped() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let mut out_li = Vec::new();
  // The scan stamped second sampled the table after `/mnt` was mounted and
  // resumes first.
  let newer = vec![
    mount_ev("/", "apfs", block_byte(), 100, 10),
    mount_ev("/mnt", "apfs", block_byte(), 200, 20),
  ];
  assert!(matches!(
    watch.apply_snapshot(2, newer, &mut out_li),
    SnapshotOutcome::Seeded
  ));
  assert!(out_li.is_empty());
  // The older scan still carries the table from before `/mnt` appeared.
  let older = vec![mount_ev("/", "apfs", block_byte(), 100, 10)];
  assert!(matches!(
    watch.apply_snapshot(1, older, &mut out_li),
    SnapshotOutcome::Stale
  ));
  // No bogus `Unmounted`, and the baseline still holds the newer table.
  assert!(out_li.is_empty());
  assert_eq!(watch.prev_seq.get(), 2);
  assert_eq!(watch.prev_li.borrow().len(), 2);
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

/// The same ordering rule holds once the baseline exists: an older snapshot
/// resuming late must neither diff nor rewind `prev_li`.
#[test]
fn out_of_order_steady_snapshot_is_dropped() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  assert_eq!(watch.claim_seq(), 1);
  let mut out_li = Vec::new();
  let base = vec![mount_ev("/a", "apfs", block_byte(), 100, 10)];
  assert!(matches!(
    watch.apply_snapshot(1, base, &mut out_li),
    SnapshotOutcome::Seeded
  ));
  // A newer scan reports the fresh mount and advances the baseline.
  let newer = vec![
    mount_ev("/a", "apfs", block_byte(), 100, 10),
    mount_ev("/b", "apfs", block_byte(), 200, 20),
  ];
  match watch.apply_snapshot(3, newer, &mut out_li) {
    SnapshotOutcome::Diff(added) => assert_eq!(added, 1),
    _ => panic!("a newer snapshot must diff against the baseline"),
  }
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].mount_point.as_bytes(), b"/b");
  // The older scan resumes with the pre-`/b` table and is dropped.
  let older = vec![mount_ev("/a", "apfs", block_byte(), 100, 10)];
  assert!(matches!(
    watch.apply_snapshot(2, older, &mut out_li),
    SnapshotOutcome::Stale
  ));
  assert_eq!(out_li.len(), 1);
  assert_eq!(watch.prev_seq.get(), 3);
  assert_eq!(watch.prev_li.borrow().len(), 2);
  // A later scan still advances normally, so the watch is not stuck.
  let latest = vec![
    mount_ev("/a", "apfs", block_byte(), 100, 10),
    mount_ev("/b", "apfs", block_byte(), 200, 20),
    mount_ev("/c", "apfs", block_byte(), 300, 30),
  ];
  match watch.apply_snapshot(4, latest, &mut out_li) {
    SnapshotOutcome::Diff(added) => assert_eq!(added, 1),
    _ => panic!("a later snapshot must diff against the baseline"),
  }
  assert_eq!(out_li.len(), 2);
  assert_eq!(out_li[1].mount_point.as_bytes(), b"/c");
  assert_eq!(watch.prev_li.borrow().len(), 3);
  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

/// Regression for #740 path 1: a concurrent `mount_watch_next` started after an
/// `EVFILT_FS` wake and cancelled during `snapshot_mount_async` must not erase
/// the event generation observed by an already-woken waiter.
#[test]
fn cancelled_concurrent_mount_watch_next_keeps_woken_wait_ready() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let mut seed_out_li = Vec::new();
  let seed_seq = watch.claim_seq();
  assert!(matches!(
    watch.apply_snapshot(seed_seq, Vec::new(), &mut seed_out_li),
    SnapshotOutcome::Seeded
  ));

  let a_cnt = Arc::new(AtomicUsize::new(0));
  let b_cnt = Arc::new(AtomicUsize::new(0));
  let a_waker = Waker::from(Arc::new(CountWake(Arc::clone(&a_cnt))));
  let b_waker = Waker::from(Arc::new(CountWake(Arc::clone(&b_cnt))));
  let mut a_cx = Context::from_waker(&a_waker);
  let mut b_cx = Context::from_waker(&b_waker);

  {
    let observed_gen_a = current_event_gen(&driver, &watch);
    let mut wait_a = pin!(wait_change(&driver, &watch, observed_gen_a));
    assert!(wait_a.as_mut().poll(&mut a_cx).is_pending());

    // Kernel delivers EVFILT_FS and wakes task A before it is polled again.
    fire_mount_event(&driver);
    assert_eq!(a_cnt.load(Ordering::Relaxed), 1);
    assert_eq!(current_event_gen(&driver, &watch), observed_gen_a + 1);

    // Concurrent task B enters `mount_watch_next` (sampling the newer
    // generation and parking on `snapshot_mount_async`) and is cancelled.
    let mut out_b_li = Vec::new();
    let mut next_b = Box::pin(driver.mount_watch_next(&watch, &mut out_b_li));
    assert!(next_b.as_mut().poll(&mut b_cx).is_pending());
    drop(next_b);

    // Task A must still observe the generation advance and become ready at once.
    assert!(matches!(
      wait_a.as_mut().poll(&mut a_cx),
      Poll::Ready(Ok(()))
    ));
  }

  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}

/// Regression for #740 path 2: an `EVFILT_FS` event arriving while task A is
/// scanning must not be masked if a concurrent `mount_watch_next` starts and
/// cancels before task A reaches `wait_change`.
#[test]
fn cancelled_concurrent_mount_watch_next_preserves_mid_scan_event_gen() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver.mount_watch_open().expect("open the mount watch");
  let base_li = vec![mount_ev("/a", "apfs", block_byte(), 100, 10)];
  let mut out_a_li = Vec::new();
  let seed_seq = watch.claim_seq();
  assert!(matches!(
    watch.apply_snapshot(seed_seq, base_li.clone(), &mut out_a_li),
    SnapshotOutcome::Seeded
  ));

  let a_cnt = Arc::new(AtomicUsize::new(0));
  let b_cnt = Arc::new(AtomicUsize::new(0));
  let a_waker = Waker::from(Arc::new(CountWake(Arc::clone(&a_cnt))));
  let b_waker = Waker::from(Arc::new(CountWake(Arc::clone(&b_cnt))));
  let mut a_cx = Context::from_waker(&a_waker);
  let mut b_cx = Context::from_waker(&b_waker);

  // Task A samples the event generation before its scan starts.
  let observed_gen_a = current_event_gen(&driver, &watch);
  let scan_seq_a = watch.claim_seq();

  // An `EVFILT_FS` event lands while task A's snapshot worker is in flight.
  fire_mount_event(&driver);
  assert_eq!(current_event_gen(&driver, &watch), observed_gen_a + 1);

  // Concurrent task B starts `mount_watch_next` and cancels while scanning.
  let mut out_b_li = Vec::new();
  let mut next_b = Box::pin(driver.mount_watch_next(&watch, &mut out_b_li));
  assert!(next_b.as_mut().poll(&mut b_cx).is_pending());
  drop(next_b);

  // Task A resumes with the pre-event snapshot (`Diff(0)`) and enters
  // `wait_change` with `observed_gen_a`; it must be immediately ready to rescan.
  assert!(matches!(
    watch.apply_snapshot(scan_seq_a, base_li, &mut out_a_li),
    SnapshotOutcome::Diff(0)
  ));
  {
    let mut wait_a = pin!(wait_change(&driver, &watch, observed_gen_a));
    assert!(matches!(
      wait_a.as_mut().poll(&mut a_cx),
      Poll::Ready(Ok(()))
    ));
  }

  driver
    .mount_watch_close(watch)
    .expect("close the mount watch");
}
