//! Host simulation of the bare-metal domain hooks.
//!
//! Every hook is a plain static that records its calls with atomics, so the
//! tests exercise the real driver paths without a board, a kernel or a reactor.
//! A process-wide mutex serializes the tests because the hooks are shared.

#![cfg(all(
  feature = "fs",
  feature = "watch",
  feature = "shm",
  feature = "proc",
  feature = "tty",
  feature = "signal"
))]
#![expect(
  clippy::disallowed_methods,
  reason = "the host simulation runs a device hook on a real thread"
)]
#![expect(
  clippy::disallowed_types,
  reason = "host simulator test harness protects shared ring/hook state with Mutex"
)]
use core::{
  future::Future,
  mem::ManuallyDrop,
  pin::{Pin, pin},
};
use std::{
  alloc::{Layout, alloc_zeroed, dealloc},
  cell::UnsafeCell,
  ptr::NonNull,
  rc::Rc,
  sync::{
    Arc, Mutex, MutexGuard,
    atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32, AtomicU64, AtomicUsize, Ordering},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
  time::{Duration, Instant},
};

use hio_bare::{
  BARE_SHM_ALIGN, BARE_SHM_ALIGN_MAX, BARE_TTY_EVENT_MAX, BareBlkVolumeHook, BareConsoleHook,
  BareDoneItem, BareDriver, BarePlatHook, BareProcHook, BareShmHook, BareShmPage, BareSignalHook,
  BareSubmitItem, BareTtyEvent, BareTtyEventKind, op,
};
use hio_trait::{
  BulkDirEntry, CoreId, DirEventKind, DriverCfg, ErrorKind, FsBulkDirDriver, IoDriver, IoError,
  IoResult, MountEvent, MountEventKind, MountWatchDriver, PathOwned, PathView, ProcExitStatus,
  ProcSignal, ProcSpawnDriver, RemoteWake, ShmDriver, ShmRegion, SignalDriver, SignalKind,
  SignalSet, SpawnOpt, SpawnedProc, StdioMode, TtyDriver, TtyInfo, VolumeInfo, WatchDriver,
  WatchFilter,
};

/// Serializes every test because the hooks are process-wide statics.
static TEST_LOCK: Mutex<()> = Mutex::new(());

fn test_lock() -> MutexGuard<'static, ()> {
  TEST_LOCK
    .lock()
    .unwrap_or_else(|poison| poison.into_inner())
}

/// Network completions posted by the simulated board.
static NET_DONE: Mutex<Vec<BareDoneItem>> = Mutex::new(Vec::new());

/// Boards the driver without owning any hardware.
struct TestPlat;

impl BarePlatHook for TestPlat {
  fn now_ns(&self) -> u64 {
    0
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {}

  fn ipi_wake(&self, _core: CoreId) {}

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0
  }

  fn reap_net_done_li(&self, out_li: &mut [BareDoneItem]) -> usize {
    let mut queue = NET_DONE.lock().unwrap_or_else(|poison| poison.into_inner());
    let n = queue.len().min(out_li.len());
    for (dst, item) in out_li.iter_mut().zip(queue.drain(..n)) {
      *dst = item;
    }
    n
  }
}

fn driver_new() -> Rc<BareDriver> {
  BareDriver::new(&DriverCfg::new(), TestPlat)
    .expect("driver")
    .0
}

fn poll_fut<F: Future>(fut: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
  let mut cx = Context::from_waker(waker);
  fut.poll(&mut cx)
}

/// Polls a future that is deliberately never dropped.
///
/// The close tests keep a wait's registration alive while they consume the
/// handle it waits on, so the future is held in a [`ManuallyDrop`] and polled in
/// place; it never moves and its destructor never touches the closed handle.
fn poll_parked<F: Future>(fut: &mut ManuallyDrop<F>, waker: &Waker) -> Poll<F::Output> {
  // SAFETY: `fut` stays at this address and is never moved out of its
  // `ManuallyDrop`, so the pinned reference remains valid for the poll.
  let mut pinned = unsafe { Pin::new_unchecked(&mut **fut) };
  poll_fut(pinned.as_mut(), waker)
}

fn ready_fut<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  match poll_fut(fut.as_mut(), Waker::noop()) {
    Poll::Ready(out) => out,
    Poll::Pending => panic!("future did not complete"),
  }
}

/// Waker that counts how many times the driver raised it.
struct WakeCnt(AtomicUsize);

impl Wake for WakeCnt {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::SeqCst);
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.0.fetch_add(1, Ordering::SeqCst);
  }
}

fn counting_waker() -> (Arc<WakeCnt>, Waker) {
  let cnt = Arc::new(WakeCnt(AtomicUsize::new(0)));
  let waker = Waker::from(Arc::clone(&cnt));
  (cnt, waker)
}

// ---------------------------------------------------------------------------
// Bulk directory and volume hook
// ---------------------------------------------------------------------------

struct TestBlkVol;

static BLK_VOL: TestBlkVol = TestBlkVol;

impl BareBlkVolumeHook for TestBlkVol {
  fn read_dir_bulk(&self, path: &[u8], out_li: &mut Vec<BulkDirEntry>) -> IoResult<()> {
    assert_eq!(path, b"/root".as_slice());
    out_li.push(BulkDirEntry {
      name: PathOwned::new(b"alpha.txt".to_vec()),
      size: 12,
      mtime_ns: 3,
      birthtime_ns: Some(2),
      ino: 7,
      mode: 0o100644,
      is_file: true,
      is_dir: false,
      is_symlink: false,
    });
    out_li.push(BulkDirEntry {
      name: PathOwned::new(b"sub".to_vec()),
      size: 0,
      mtime_ns: 4,
      birthtime_ns: None,
      ino: 8,
      mode: 0o040755,
      is_file: false,
      is_dir: true,
      is_symlink: false,
    });
    Ok(())
  }

  fn volume_info(&self, path: &[u8]) -> IoResult<VolumeInfo> {
    assert_eq!(path, b"/root".as_slice());
    Ok(VolumeInfo {
      case_insensitive: true,
      block_size: 4096,
      total_byte: 1 << 30,
      avail_byte: 1 << 29,
    })
  }

  fn mount_list(&self, out_li: &mut Vec<MountEvent>) -> IoResult<()> {
    out_li.push(mount_event(MountEventKind::Mounted, b"/", "barefs"));
    out_li.push(mount_event(MountEventKind::Mounted, b"/boot", "fat32"));
    Ok(())
  }
}

fn mount_event(kind: MountEventKind, point: &[u8], fs_type: &str) -> MountEvent {
  MountEvent {
    kind,
    mount_point: PathOwned::new(point.to_vec()),
    fs_type: fs_type.into(),
    vol_info: VolumeInfo {
      case_insensitive: false,
      block_size: 4096,
      total_byte: 1 << 20,
      avail_byte: 1 << 19,
    },
  }
}

#[test]
fn fs_bulk_reads_directory_and_volume() {
  let _guard = test_lock();
  let driver = driver_new();
  driver.set_blk_volume_hook(&BLK_VOL);

  let entry_li =
    ready_fut(driver.fs_read_dir_bulk(PathView::new(b"/root"))).expect("bulk directory");
  assert_eq!(entry_li.len(), 2);
  assert_eq!(entry_li[0].name.as_bytes(), b"alpha.txt");
  assert!(entry_li[0].is_file);
  assert_eq!(entry_li[1].name.as_bytes(), b"sub");
  assert!(entry_li[1].is_dir);

  let vol = ready_fut(driver.fs_volume_info(PathView::new(b"/root"))).expect("volume info");
  assert!(vol.case_insensitive);
  assert_eq!(vol.block_size, 4096);
  assert_eq!(vol.total_byte, 1 << 30);
}

#[test]
fn fs_bulk_without_hook_is_unsupported() {
  let _guard = test_lock();
  let driver = driver_new();
  let err = ready_fut(driver.fs_read_dir_bulk(PathView::new(b"/root"))).expect_err("no hook");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
  let err = ready_fut(driver.fs_volume_info(PathView::new(b"/"))).expect_err("no hook");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
  assert!(!driver.cap().shm);
}

// ---------------------------------------------------------------------------
// Mount watch
// ---------------------------------------------------------------------------

#[test]
fn mount_watch_snapshot_hotplug_and_close() {
  let _guard = test_lock();
  let driver = driver_new();
  driver.set_blk_volume_hook(&BLK_VOL);

  let watch = driver.mount_watch_open().expect("watch open");
  let snap = ready_fut(driver.mount_list()).expect("snapshot");
  assert_eq!(snap.len(), 2);
  assert_eq!(snap[1].mount_point.as_bytes(), b"/boot");
  assert_eq!(snap[1].fs_type, "fat32");

  let mut out_li = Vec::new();
  {
    let mut fut = pin!(driver.mount_watch_next(&watch, &mut out_li));
    assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
    driver.inject_mount_event(mount_event(MountEventKind::Mounted, b"/usb", "exfat"));
    match poll_fut(fut.as_mut(), Waker::noop()) {
      Poll::Ready(Ok(n)) => assert_eq!(n, 1),
      _ => panic!("hotplug event did not arrive"),
    }
  }
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, MountEventKind::Mounted);
  assert_eq!(out_li[0].mount_point.as_bytes(), b"/usb");

  let snap = ready_fut(driver.mount_list()).expect("snapshot after mount");
  assert_eq!(snap.len(), 3);

  out_li.clear();
  {
    let mut fut = pin!(driver.mount_watch_next(&watch, &mut out_li));
    assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
    driver.inject_mount_event(mount_event(MountEventKind::Unmounted, b"/usb", "exfat"));
    match poll_fut(fut.as_mut(), Waker::noop()) {
      Poll::Ready(Ok(n)) => assert_eq!(n, 1),
      _ => panic!("unmount event did not arrive"),
    }
  }
  let snap = ready_fut(driver.mount_list()).expect("snapshot after unmount");
  assert_eq!(snap.len(), 2);
  assert!(
    snap
      .iter()
      .all(|cur| cur.mount_point.as_bytes() != b"/usb".as_slice())
  );

  driver.mount_watch_close(watch).expect("watch close");
}

#[test]
fn mount_watch_overflow_collapses_to_one_record() {
  let _guard = test_lock();
  let driver = driver_new();
  driver.set_blk_volume_hook(&BLK_VOL);
  let watch = driver.mount_watch_open().expect("watch open");

  let mut out_li = Vec::new();
  {
    let mut fut = pin!(driver.mount_watch_next(&watch, &mut out_li));
    assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
    // One more than the per-watch bound collapses the queue.
    for idx in 0..9u32 {
      let point = format!("/vol{idx}");
      driver.inject_mount_event(mount_event(
        MountEventKind::Mounted,
        point.as_bytes(),
        "exfat",
      ));
    }
    // Events that arrive before the watch drains the overflow record must be
    // coalesced into it instead of growing the queue again.
    for idx in 9..11u32 {
      let point = format!("/vol{idx}");
      driver.inject_mount_event(mount_event(
        MountEventKind::Mounted,
        point.as_bytes(),
        "exfat",
      ));
    }
    match poll_fut(fut.as_mut(), Waker::noop()) {
      Poll::Ready(Ok(n)) => assert_eq!(n, 1),
      _ => panic!("overflow event did not arrive"),
    }
  }
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, MountEventKind::Overflow);

  // The snapshot still tracks every coalesced event and stays the authoritative
  // view after the overflow record is drained.
  let snap = ready_fut(driver.mount_list()).expect("snapshot after overflow");
  assert!(
    snap
      .iter()
      .any(|cur| cur.mount_point.as_bytes() == b"/vol9".as_slice())
  );
  assert!(
    snap
      .iter()
      .any(|cur| cur.mount_point.as_bytes() == b"/vol10".as_slice())
  );
  driver.mount_watch_close(watch).expect("watch close");
}

#[test]
fn mount_watch_drop_releases_slot() {
  let _guard = test_lock();
  let driver = driver_new();
  driver.set_blk_volume_hook(&BLK_VOL);
  {
    let _watch = driver.mount_watch_open().expect("watch open");
    assert_eq!(driver.mount_watch_cnt(), 1);
  }
  assert_eq!(driver.mount_watch_cnt(), 0);
}

#[test]
fn mount_watch_foreign_close_releases_owner_slot() {
  let _guard = test_lock();
  let driver_a = driver_new();
  driver_a.set_blk_volume_hook(&BLK_VOL);
  let watch = driver_a.mount_watch_open().expect("watch open");
  assert_eq!(driver_a.mount_watch_cnt(), 1);

  let driver_b = driver_new();
  driver_b.set_blk_volume_hook(&BLK_VOL);
  let err = driver_b
    .mount_watch_close(watch)
    .expect_err("foreign close");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  // The rejected handle still owns the slot of its creating driver, so its
  // destructor must release it there.
  assert_eq!(driver_a.mount_watch_cnt(), 0);
}

#[test]
fn mount_watch_rejects_foreign_handle() {
  let _guard = test_lock();
  let driver_a = driver_new();
  driver_a.set_blk_volume_hook(&BLK_VOL);
  let watch = driver_a.mount_watch_open().expect("watch open");

  let driver_b = driver_new();
  driver_b.set_blk_volume_hook(&BLK_VOL);
  let mut out_li = Vec::new();
  let err = ready_fut(driver_b.mount_watch_next(&watch, &mut out_li)).expect_err("foreign");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = driver_b
    .mount_watch_close(watch)
    .expect_err("foreign close");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

#[test]
fn mount_watch_cancelled_peer_keeps_the_survivor_woken() {
  let _guard = test_lock();
  // Independent wakers and one shared waker, cancelling either the first
  // (inline) or the second (slab) registration.
  for shared in [false, true] {
    for cancel_first in [false, true] {
      let driver = driver_new();
      driver.set_blk_volume_hook(&BLK_VOL);
      let watch = driver.mount_watch_open().expect("watch open");
      let (cnt_a, waker_a) = counting_waker();
      let (cnt_b, waker_b) = counting_waker();
      let waker_b = if shared { waker_a.clone() } else { waker_b };
      let mut out_a = Vec::new();
      let mut out_b = Vec::new();
      let mut fut_a = Box::pin(driver.mount_watch_next(&watch, &mut out_a));
      let mut fut_b = Box::pin(driver.mount_watch_next(&watch, &mut out_b));
      assert!(poll_fut(fut_a.as_mut(), &waker_a).is_pending());
      assert!(poll_fut(fut_b.as_mut(), &waker_b).is_pending());

      let mut survivor;
      let survivor_waker;
      let survivor_cnt;
      if cancel_first {
        drop(fut_a);
        survivor = fut_b;
        survivor_waker = &waker_b;
        survivor_cnt = if shared { &cnt_a } else { &cnt_b };
      } else {
        drop(fut_b);
        survivor = fut_a;
        survivor_waker = &waker_a;
        survivor_cnt = &cnt_a;
      }
      driver.inject_mount_event(mount_event(MountEventKind::Mounted, b"/m", "exfat"));
      assert_eq!(
        survivor_cnt.0.load(Ordering::SeqCst),
        1,
        "only the surviving mount wait is woken"
      );
      match poll_fut(survivor.as_mut(), survivor_waker) {
        Poll::Ready(Ok(n)) => assert_eq!(n, 1),
        _ => panic!("the surviving mount wait must consume the event"),
      }
      drop(survivor);
      let out_li = if cancel_first { &out_b } else { &out_a };
      assert_eq!(out_li.len(), 1);
      assert_eq!(out_li[0].mount_point.as_bytes(), b"/m");
      driver.mount_watch_close(watch).expect("watch close");
    }
  }
}

#[test]
fn mount_watch_close_wakes_every_parked_wait() {
  let _guard = test_lock();
  let driver = driver_new();
  driver.set_blk_volume_hook(&BLK_VOL);
  let watch = driver.mount_watch_open().expect("watch open");
  let (cnt_a, waker_a) = counting_waker();
  let (cnt_b, waker_b) = counting_waker();
  let mut out_a = Vec::new();
  let mut out_b = Vec::new();
  // The waits are never dropped, so their registrations stay parked while the
  // handle closes; closing must wake every one of them.
  let mut fut_a = ManuallyDrop::new(driver.mount_watch_next(&watch, &mut out_a));
  assert!(poll_parked(&mut fut_a, &waker_a).is_pending());
  let mut fut_b = ManuallyDrop::new(driver.mount_watch_next(&watch, &mut out_b));
  assert!(poll_parked(&mut fut_b, &waker_b).is_pending());

  driver.mount_watch_close(watch).expect("watch close");
  assert_eq!(cnt_a.0.load(Ordering::SeqCst), 1, "the first wait is woken");
  assert_eq!(
    cnt_b.0.load(Ordering::SeqCst),
    1,
    "the second wait is woken"
  );
}

#[test]
fn dir_watch_rejects_foreign_handle() {
  let _guard = test_lock();
  let driver_a = driver_new();
  let watch = driver_a
    .dir_watch_open(PathView::new(b"/proc"), WatchFilter::ALL)
    .expect("watch open");

  let driver_b = driver_new();
  let mut out_li = Vec::new();
  let err = ready_fut(driver_b.dir_watch_next(&watch, &mut out_li)).expect_err("foreign");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = driver_b.dir_watch_close(watch).expect_err("foreign close");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

#[test]
fn dir_watch_ignores_foreign_injection() {
  let _guard = test_lock();
  let driver_a = driver_new();
  let watch = driver_a
    .dir_watch_open(PathView::new(b"/proc"), WatchFilter::ALL)
    .expect("watch open");

  let driver_b = driver_new();
  let own = driver_b
    .dir_watch_open(PathView::new(b"/proc"), WatchFilter::ALL)
    .expect("watch open");
  // The two drivers mint the same packed key for their first slot, so the
  // foreign guard is what keeps the event out of B's queue.
  assert_eq!(watch.id(), own.id());
  driver_b.inject_dir_event(
    &watch,
    DirEventKind::Create,
    PathOwned::new(b"file".to_vec()),
  );
  let mut out_li = Vec::new();
  {
    let mut fut = pin!(driver_b.dir_watch_next(&own, &mut out_li));
    assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
  }
  assert!(out_li.is_empty());
}

#[test]
fn dir_watch_cancelled_peer_keeps_the_survivor_woken() {
  let _guard = test_lock();
  // Independent wakers and one shared waker, cancelling either the first
  // (inline) or the second (slab) registration.
  for shared in [false, true] {
    for cancel_first in [false, true] {
      let driver = driver_new();
      let watch = driver
        .dir_watch_open(PathView::new(b"/proc"), WatchFilter::ALL)
        .expect("watch open");
      let (cnt_a, waker_a) = counting_waker();
      let (cnt_b, waker_b) = counting_waker();
      let waker_b = if shared { waker_a.clone() } else { waker_b };
      let mut out_a = Vec::new();
      let mut out_b = Vec::new();
      let mut fut_a = Box::pin(driver.dir_watch_next(&watch, &mut out_a));
      let mut fut_b = Box::pin(driver.dir_watch_next(&watch, &mut out_b));
      assert!(poll_fut(fut_a.as_mut(), &waker_a).is_pending());
      assert!(poll_fut(fut_b.as_mut(), &waker_b).is_pending());

      let mut survivor;
      let survivor_waker;
      let survivor_cnt;
      if cancel_first {
        drop(fut_a);
        survivor = fut_b;
        survivor_waker = &waker_b;
        survivor_cnt = if shared { &cnt_a } else { &cnt_b };
      } else {
        drop(fut_b);
        survivor = fut_a;
        survivor_waker = &waker_a;
        survivor_cnt = &cnt_a;
      }
      driver.inject_dir_event(
        &watch,
        DirEventKind::Create,
        PathOwned::new(b"file".to_vec()),
      );
      assert_eq!(
        survivor_cnt.0.load(Ordering::SeqCst),
        1,
        "only the surviving directory wait is woken"
      );
      match poll_fut(survivor.as_mut(), survivor_waker) {
        Poll::Ready(Ok(n)) => assert_eq!(n, 1),
        _ => panic!("the surviving directory wait must consume the event"),
      }
      drop(survivor);
      let out_li = if cancel_first { &out_b } else { &out_a };
      assert_eq!(out_li.len(), 1);
      assert_eq!(out_li[0].kind, DirEventKind::Create);
      drop(watch);
    }
  }
}

#[test]
fn dir_watch_close_wakes_every_parked_wait() {
  let _guard = test_lock();
  let driver = driver_new();
  let watch = driver
    .dir_watch_open(PathView::new(b"/proc"), WatchFilter::ALL)
    .expect("watch open");
  let (cnt_a, waker_a) = counting_waker();
  let (cnt_b, waker_b) = counting_waker();
  let mut out_a = Vec::new();
  let mut out_b = Vec::new();
  // The waits are never dropped, so their registrations stay parked while the
  // handle closes; closing must wake every one of them.
  let mut fut_a = ManuallyDrop::new(driver.dir_watch_next(&watch, &mut out_a));
  assert!(poll_parked(&mut fut_a, &waker_a).is_pending());
  let mut fut_b = ManuallyDrop::new(driver.dir_watch_next(&watch, &mut out_b));
  assert!(poll_parked(&mut fut_b, &waker_b).is_pending());

  driver.dir_watch_close(watch).expect("watch close");
  assert_eq!(cnt_a.0.load(Ordering::SeqCst), 1, "the first wait is woken");
  assert_eq!(
    cnt_b.0.load(Ordering::SeqCst),
    1,
    "the second wait is woken"
  );
}

#[test]
fn mount_watch_without_hook_is_unsupported() {
  let _guard = test_lock();
  let driver = driver_new();
  let err = driver.mount_watch_open().expect_err("no hook");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
  let err = ready_fut(driver.mount_list()).expect_err("no hook");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
}

// ---------------------------------------------------------------------------
// Shared memory
// ---------------------------------------------------------------------------

static SHM_ALLOC_CNT: AtomicUsize = AtomicUsize::new(0);
static SHM_FREE_CNT: AtomicUsize = AtomicUsize::new(0);
static SHM_LIVE_BYTE: AtomicUsize = AtomicUsize::new(0);
static SHM_PHYS_SEQ: AtomicU64 = AtomicU64::new(0x1000);

/// Largest request the simulation grants before reporting exhaustion.
const SHM_MAX_BYTE: usize = 1 << 20;

struct TestShm;

static SHM_HOOK: TestShm = TestShm;

impl BareShmHook for TestShm {
  fn shm_alloc(&self, len: usize, align: usize) -> IoResult<BareShmPage> {
    if len > SHM_MAX_BYTE {
      return Err(IoError::from(ErrorKind::OutOfMemory));
    }
    let layout =
      Layout::from_size_align(len, align).map_err(|_| IoError::from(ErrorKind::InvalidInput))?;
    // SAFETY: `layout` has the non-zero size the caller checked.
    let raw = unsafe { alloc_zeroed(layout) };
    let Some(addr) = NonNull::new(raw) else {
      return Err(IoError::from(ErrorKind::OutOfMemory));
    };
    SHM_ALLOC_CNT.fetch_add(1, Ordering::SeqCst);
    SHM_LIVE_BYTE.fetch_add(len, Ordering::SeqCst);
    let phys = SHM_PHYS_SEQ.fetch_add(1, Ordering::SeqCst);
    Ok(BareShmPage {
      addr,
      phys,
      len,
      align,
    })
  }

  fn shm_adopt(&self, raw: u64, len: usize, align: usize) -> IoResult<BareShmPage> {
    if raw == 0 {
      return Err(IoError::from(ErrorKind::InvalidInput));
    }
    self.shm_alloc(len, align)
  }

  fn shm_free(&self, page: BareShmPage) {
    let Ok(layout) = Layout::from_size_align(page.len, page.align) else {
      return;
    };
    // SAFETY: `page` was allocated by `shm_alloc` with this exact layout and
    // ownership moved into the driver, so it is released exactly once here.
    unsafe { dealloc(page.addr.as_ptr(), layout) };
    SHM_FREE_CNT.fetch_add(1, Ordering::SeqCst);
    SHM_LIVE_BYTE.fetch_sub(page.len, Ordering::SeqCst);
  }
}

#[repr(align(16))]
struct AlignedBuf(UnsafeCell<[u8; 64]>);

// SAFETY: the test never writes through the buffer concurrently; it only
// exposes its address to prove a misaligned reservation is refused.
unsafe impl Sync for AlignedBuf {}

static BAD_BUF: AlignedBuf = AlignedBuf(UnsafeCell::new([0; 64]));

struct BadShm;

static BAD_SHM: BadShm = BadShm;

impl BareShmHook for BadShm {
  fn shm_alloc(&self, _len: usize, _align: usize) -> IoResult<BareShmPage> {
    let addr = NonNull::new(BAD_BUF.0.get().cast::<u8>()).expect("static pointer");
    Ok(BareShmPage {
      addr,
      phys: 1,
      len: 64,
      align: 16,
    })
  }

  fn shm_free(&self, _page: BareShmPage) {}
}

fn shm_reset() {
  SHM_ALLOC_CNT.store(0, Ordering::SeqCst);
  SHM_FREE_CNT.store(0, Ordering::SeqCst);
  SHM_LIVE_BYTE.store(0, Ordering::SeqCst);
}

#[test]
fn shm_region_is_aligned_and_reclaimed_on_drop() {
  let _guard = test_lock();
  shm_reset();
  let driver = driver_new();
  driver.set_shm_hook(&SHM_HOOK);

  let region = driver.shm_create(100).expect("shm create");
  assert_eq!(region.len(), 100);
  assert_eq!(region.align(), BARE_SHM_ALIGN);
  assert_eq!(region.as_ptr().addr() % BARE_SHM_ALIGN, 0);
  assert_ne!(driver.shm_raw_handle(&region), 0);
  assert_eq!(SHM_ALLOC_CNT.load(Ordering::SeqCst), 1);
  assert_eq!(SHM_LIVE_BYTE.load(Ordering::SeqCst), 100);

  drop(region);
  assert_eq!(SHM_FREE_CNT.load(Ordering::SeqCst), 1);
  assert_eq!(SHM_LIVE_BYTE.load(Ordering::SeqCst), 0);
}

#[test]
fn shm_large_alignment_is_honoured() {
  let _guard = test_lock();
  shm_reset();
  let driver = driver_new();
  driver.set_shm_hook(&SHM_HOOK);

  let region = driver
    .shm_create_aligned(8192, BARE_SHM_ALIGN_MAX)
    .expect("aligned shm");
  assert_eq!(region.len(), 8192);
  assert_eq!(region.align(), BARE_SHM_ALIGN_MAX);
  assert_eq!(region.as_ptr().addr() % BARE_SHM_ALIGN_MAX, 0);
  drop(region);
  assert_eq!(SHM_LIVE_BYTE.load(Ordering::SeqCst), 0);
}

#[test]
fn shm_reports_oom_and_invalid_input() {
  let _guard = test_lock();
  shm_reset();
  let driver = driver_new();
  driver.set_shm_hook(&SHM_HOOK);

  let err = driver.shm_create(SHM_MAX_BYTE + 1).expect_err("oom");
  assert_eq!(err.kind(), ErrorKind::OutOfMemory);
  let err = driver.shm_create(0).expect_err("zero length");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = driver
    .shm_create_aligned(64, 128)
    .expect_err("alignment too small");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  assert_eq!(SHM_ALLOC_CNT.load(Ordering::SeqCst), 0);
}

#[test]
fn shm_refuses_misaligned_reservation() {
  let _guard = test_lock();
  let driver = driver_new();
  driver.set_shm_hook(&BAD_SHM);
  let err = driver.shm_create(64).expect_err("misaligned");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

/// Page sized for a naturally aligned reservation of the default alignment.
#[repr(align(4096))]
struct PageBuf([u8; 4096]);

static ZERO_PHYS_BUF: PageBuf = PageBuf([0; 4096]);
static ZERO_PHYS_FREE_CNT: AtomicUsize = AtomicUsize::new(0);

struct ZeroPhysShm;

static ZERO_PHYS_SHM: ZeroPhysShm = ZeroPhysShm;

impl BareShmHook for ZeroPhysShm {
  fn shm_alloc(&self, _len: usize, _align: usize) -> IoResult<BareShmPage> {
    let addr =
      NonNull::new(ZERO_PHYS_BUF.0.as_ptr().cast_mut()).expect("static buffer is not null");
    Ok(BareShmPage {
      addr,
      phys: 0,
      len: ZERO_PHYS_BUF.0.len(),
      align: BARE_SHM_ALIGN,
    })
  }

  fn shm_free(&self, _page: BareShmPage) {
    ZERO_PHYS_FREE_CNT.fetch_add(1, Ordering::SeqCst);
  }
}

#[test]
fn shm_refuses_zero_phys_and_releases_page() {
  let _guard = test_lock();
  ZERO_PHYS_FREE_CNT.store(0, Ordering::SeqCst);
  let driver = driver_new();
  driver.set_shm_hook(&ZERO_PHYS_SHM);
  let err = driver.shm_create(64).expect_err("zero phys");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  assert_eq!(ZERO_PHYS_FREE_CNT.load(Ordering::SeqCst), 1);
}

#[test]
fn shm_adopts_raw_handle_and_without_hook_is_unsupported() {
  let _guard = test_lock();
  shm_reset();
  let driver = driver_new();
  driver.set_shm_hook(&SHM_HOOK);

  let region = driver.shm_create(256).expect("shm create");
  let raw = driver.shm_raw_handle(&region);
  // SAFETY: `raw` names the live region owned by this driver and the test
  // transfers a fresh mapping of it, so no unrelated handle is closed.
  let adopted = unsafe { driver.shm_from_raw(raw, 128) }.expect("shm adopt");
  assert_eq!(adopted.len(), 128);
  assert_eq!(adopted.align(), BARE_SHM_ALIGN);
  drop(adopted);
  drop(region);
  assert_eq!(SHM_LIVE_BYTE.load(Ordering::SeqCst), 0);

  let bare = driver_new();
  let err = bare.shm_create(64).expect_err("no hook");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
}

// ---------------------------------------------------------------------------
// Process control
// ---------------------------------------------------------------------------

static PROC_PID_SEQ: AtomicU32 = AtomicU32::new(100);
static PROC_LAST_SIGNAL: AtomicU8 = AtomicU8::new(u8::MAX);

struct TestProc;

static PROC_HOOK: TestProc = TestProc;

fn proc_signal_code(sig: ProcSignal) -> u8 {
  match sig {
    ProcSignal::Interrupt => 1,
    ProcSignal::Terminate => 2,
    ProcSignal::Kill => 3,
    ProcSignal::Suspend => 4,
    ProcSignal::Resume => 5,
  }
}

impl BareProcHook for TestProc {
  fn spawn(
    &self,
    program: &[u8],
    opt: &SpawnOpt<'_>,
    _inherit_li: &[u64],
  ) -> IoResult<SpawnedProc<u64>> {
    if program.is_empty() {
      return Err(IoError::from(ErrorKind::InvalidInput));
    }
    let pid = PROC_PID_SEQ.fetch_add(1, Ordering::SeqCst);
    let pipe = u64::from(pid) + 1000;
    Ok(SpawnedProc {
      pid,
      stdin: matches!(opt.stdin, StdioMode::Pipe).then_some(pipe),
      stdout: matches!(opt.stdout, StdioMode::Pipe).then_some(pipe + 1),
      stderr: matches!(opt.stderr, StdioMode::Pipe).then_some(pipe + 2),
    })
  }

  fn signal(&self, pid: u32, sig: ProcSignal) -> IoResult<()> {
    if pid == 0 {
      return Err(IoError::from(ErrorKind::InvalidInput));
    }
    PROC_LAST_SIGNAL.store(proc_signal_code(sig), Ordering::SeqCst);
    Ok(())
  }
}

fn proc_reset() {
  PROC_PID_SEQ.store(100, Ordering::SeqCst);
  PROC_LAST_SIGNAL.store(u8::MAX, Ordering::SeqCst);
  NET_DONE
    .lock()
    .unwrap_or_else(|poison| poison.into_inner())
    .clear();
}

/// Posts the single pending proc-wait completion the board owes the driver.
fn dispatch_proc_wait(driver: &BareDriver, status: ProcExitStatus) {
  let _ = driver.flush_submit();
  let mut item_li = [BareSubmitItem::EMPTY; 4];
  assert_eq!(
    driver.drain_net_submit_li(&mut item_li),
    1,
    "one network descriptor expected"
  );
  let (res, flag) = match status {
    ProcExitStatus::Exited(code) => (code, 0),
    ProcExitStatus::Signaled(code) => (code, op::EXIT_SIGNALED),
  };
  NET_DONE
    .lock()
    .unwrap_or_else(|poison| poison.into_inner())
    .push(BareDoneItem {
      slot_key: item_li[0].slot_key,
      res,
      flag,
    });
  let _ = driver.submit_wait(Some(Duration::from_millis(1)));
}

#[test]
fn proc_spawn_signal_and_exit_status() {
  let _guard = test_lock();
  proc_reset();
  let driver = driver_new();
  driver.set_proc_hook(&PROC_HOOK);

  let opt = SpawnOpt::new()
    .with_stdin(StdioMode::Pipe)
    .with_stdout(StdioMode::Null);
  let child = driver
    .proc_spawn(PathView::new(b"/bin/task"), &opt, &[])
    .expect("spawn");
  assert_eq!(child.pid, 100);
  assert_eq!(child.stdin, Some(1100));
  assert_eq!(child.stdout, None);

  driver
    .proc_kill(child.pid, ProcSignal::Terminate)
    .expect("signal");
  assert_eq!(PROC_LAST_SIGNAL.load(Ordering::SeqCst), 2);

  // The exit status has one source: the board posts a `PROC_WAIT` completion
  // on the network ring when the child stops.
  let mut wait = pin!(driver.proc_wait_exit(child.pid));
  assert!(poll_fut(wait.as_mut(), Waker::noop()).is_pending());
  dispatch_proc_wait(&driver, ProcExitStatus::Exited(7));
  match poll_fut(wait.as_mut(), Waker::noop()) {
    Poll::Ready(Ok(status)) => assert_eq!(status, ProcExitStatus::Exited(7)),
    _ => panic!("proc exit did not complete on the network ring"),
  }
}

#[test]
fn proc_rejects_empty_program_and_missing_hook() {
  let _guard = test_lock();
  proc_reset();
  let driver = driver_new();
  driver.set_proc_hook(&PROC_HOOK);
  let err = driver
    .proc_spawn(PathView::new(b""), &SpawnOpt::new(), &[])
    .expect_err("empty program");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = driver.proc_kill(0, ProcSignal::Kill).expect_err("zero pid");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  let bare = driver_new();
  let err = bare
    .proc_spawn(PathView::new(b"/bin/task"), &SpawnOpt::new(), &[])
    .expect_err("no hook");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
}

// ---------------------------------------------------------------------------
// Console
// ---------------------------------------------------------------------------

static CONSOLE_RAW: AtomicBool = AtomicBool::new(false);
static CONSOLE_SET_CNT: AtomicUsize = AtomicUsize::new(0);

struct TestConsole;

static CONSOLE_HOOK: TestConsole = TestConsole;

impl BareConsoleHook for TestConsole {
  fn info(&self, handle: u64) -> IoResult<TtyInfo> {
    if handle == 0 {
      return Err(IoError::from(ErrorKind::InvalidInput));
    }
    Ok(TtyInfo {
      is_tty: true,
      col: 80,
      row: 24,
    })
  }

  fn set_raw(&self, handle: u64, raw: bool) -> IoResult<bool> {
    if handle == 0 {
      return Err(IoError::from(ErrorKind::InvalidInput));
    }
    CONSOLE_SET_CNT.fetch_add(1, Ordering::SeqCst);
    Ok(CONSOLE_RAW.swap(raw, Ordering::SeqCst))
  }
}

fn console_reset() {
  CONSOLE_RAW.store(false, Ordering::SeqCst);
  CONSOLE_SET_CNT.store(0, Ordering::SeqCst);
}

#[test]
fn tty_guard_restores_previous_mode() {
  let _guard = test_lock();
  console_reset();
  let driver = driver_new();
  driver.set_console_hook(&CONSOLE_HOOK);

  let info = driver.tty_info(1).expect("tty info");
  assert!(info.is_tty);
  assert_eq!(info.col, 80);
  assert_eq!(info.row, 24);
  let err = driver.tty_info(0).expect_err("invalid console");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  let outer = driver.tty_set_raw(1).expect("raw mode");
  assert!(CONSOLE_RAW.load(Ordering::SeqCst));
  let inner = driver.tty_set_raw(1).expect("nested raw mode");
  assert!(CONSOLE_RAW.load(Ordering::SeqCst));
  drop(inner);
  assert!(CONSOLE_RAW.load(Ordering::SeqCst));
  drop(outer);
  assert!(!CONSOLE_RAW.load(Ordering::SeqCst));
  assert_eq!(CONSOLE_SET_CNT.load(Ordering::SeqCst), 4);

  let bare = driver_new();
  let err = bare.tty_info(1).expect_err("no hook");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
}

#[test]
fn tty_event_wakes_waiter() {
  let _guard = test_lock();
  let driver = driver_new();
  driver.set_console_hook(&CONSOLE_HOOK);

  let (cnt, waker) = counting_waker();
  let mut out_li = Vec::new();
  {
    let mut fut = pin!(driver.tty_next_event(1, &mut out_li));
    assert!(poll_fut(fut.as_mut(), &waker).is_pending());
    driver.inject_tty_event(BareTtyEvent {
      handle: 1,
      kind: BareTtyEventKind::Resize,
      col: 120,
      row: 40,
      key: 0,
    });
    assert_eq!(cnt.0.load(Ordering::SeqCst), 1);
    match poll_fut(fut.as_mut(), &waker) {
      Poll::Ready(Ok(n)) => assert_eq!(n, 1),
      _ => panic!("resize event did not arrive"),
    }
  }
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, BareTtyEventKind::Resize);
  assert_eq!(out_li[0].col, 120);
  assert_eq!(out_li[0].row, 40);
}

#[test]
fn tty_event_queue_is_bounded() {
  let _guard = test_lock();
  let driver = driver_new();
  driver.set_console_hook(&CONSOLE_HOOK);

  let burst = BARE_TTY_EVENT_MAX as u32 + 6;
  for key in 0..burst {
    driver.inject_tty_event(BareTtyEvent {
      handle: 1,
      kind: BareTtyEventKind::Input,
      col: 80,
      row: 24,
      key,
    });
  }
  let mut out_li = Vec::new();
  let n = ready_fut(driver.tty_next_event(1, &mut out_li)).expect("console burst");
  assert_eq!(n, BARE_TTY_EVENT_MAX);
  assert_eq!(out_li.len(), BARE_TTY_EVENT_MAX);
  // The oldest key was dropped and the newest one is still queued.
  assert_eq!(out_li[0].key, burst - BARE_TTY_EVENT_MAX as u32);
  assert_eq!(out_li[BARE_TTY_EVENT_MAX - 1].key, burst - 1);

  // A drained queue parks the next wait again instead of yielding stale events.
  let mut more = Vec::new();
  {
    let mut fut = pin!(driver.tty_next_event(1, &mut more));
    assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
  }
}

#[test]
fn tty_cancelled_peer_keeps_the_survivor_woken() {
  let _guard = test_lock();
  // Independent wakers and one shared waker, cancelling either the first
  // (inline) or the second (slab) registration.
  for shared in [false, true] {
    for cancel_first in [false, true] {
      let driver = driver_new();
      driver.set_console_hook(&CONSOLE_HOOK);
      let (cnt_a, waker_a) = counting_waker();
      let (cnt_b, waker_b) = counting_waker();
      let waker_b = if shared { waker_a.clone() } else { waker_b };
      let mut out_a = Vec::new();
      let mut out_b = Vec::new();
      let mut fut_a = Box::pin(driver.tty_next_event(1, &mut out_a));
      let mut fut_b = Box::pin(driver.tty_next_event(1, &mut out_b));
      assert!(poll_fut(fut_a.as_mut(), &waker_a).is_pending());
      assert!(poll_fut(fut_b.as_mut(), &waker_b).is_pending());

      let mut survivor;
      let survivor_waker;
      let survivor_cnt;
      if cancel_first {
        drop(fut_a);
        survivor = fut_b;
        survivor_waker = &waker_b;
        survivor_cnt = if shared { &cnt_a } else { &cnt_b };
      } else {
        drop(fut_b);
        survivor = fut_a;
        survivor_waker = &waker_a;
        survivor_cnt = &cnt_a;
      }
      driver.inject_tty_event(BareTtyEvent {
        handle: 1,
        kind: BareTtyEventKind::Input,
        col: 80,
        row: 24,
        key: 7,
      });
      assert_eq!(
        survivor_cnt.0.load(Ordering::SeqCst),
        1,
        "only the surviving console wait is woken"
      );
      match poll_fut(survivor.as_mut(), survivor_waker) {
        Poll::Ready(Ok(n)) => assert_eq!(n, 1),
        _ => panic!("the surviving console wait must consume the event"),
      }
      drop(survivor);
      let out_li = if cancel_first { &out_b } else { &out_a };
      assert_eq!(out_li.len(), 1);
      assert_eq!(out_li[0].key, 7);
    }
  }
}

// ---------------------------------------------------------------------------
// Signals
// ---------------------------------------------------------------------------

static SIGNAL_PENDING: AtomicU16 = AtomicU16::new(0);
static SIGNAL_SUPPORTED: AtomicU16 = AtomicU16::new(SignalSet::ALL.raw());

struct TestSignal;

static SIGNAL_HOOK: TestSignal = TestSignal;

impl BareSignalHook for TestSignal {
  fn supported(&self) -> SignalSet {
    SignalSet::from_raw(SIGNAL_SUPPORTED.load(Ordering::SeqCst))
  }

  fn take_pending(&self) -> SignalSet {
    SignalSet::from_raw(SIGNAL_PENDING.swap(0, Ordering::SeqCst))
  }
}

fn signal_reset() {
  SIGNAL_PENDING.store(0, Ordering::SeqCst);
  SIGNAL_SUPPORTED.store(SignalSet::ALL.raw(), Ordering::SeqCst);
}

#[test]
fn signal_irq_bitmap_and_inject_wake() {
  let _guard = test_lock();
  signal_reset();
  let driver = driver_new();
  driver.set_signal_hook(&SIGNAL_HOOK);
  assert_eq!(driver.cap().signal, SignalSet::ALL);

  let set = SignalSet::INTERRUPT.with(SignalKind::Terminate);
  let sig = driver.signal_open(set).expect("signal open");
  assert_eq!(sig.set(), set);

  // The board raises the interrupt bit; the driver drains it on the next poll.
  SIGNAL_PENDING.store(SignalKind::Interrupt.bit(), Ordering::SeqCst);
  let kind = ready_fut(driver.signal_next(&sig)).expect("irq signal");
  assert_eq!(kind, SignalKind::Interrupt);

  let (cnt, waker) = counting_waker();
  {
    let mut fut = pin!(driver.signal_next(&sig));
    assert!(poll_fut(fut.as_mut(), &waker).is_pending());
    driver.inject_signal(SignalKind::Terminate);
    assert_eq!(cnt.0.load(Ordering::SeqCst), 1);
    match poll_fut(fut.as_mut(), &waker) {
      Poll::Ready(Ok(kind)) => assert_eq!(kind, SignalKind::Terminate),
      _ => panic!("injected signal did not arrive"),
    }
  }

  driver.signal_close(sig).expect("signal close");
}

#[test]
fn signal_coalesces_repeated_kind() {
  let _guard = test_lock();
  signal_reset();
  let driver = driver_new();
  driver.set_signal_hook(&SIGNAL_HOOK);
  let sig = driver
    .signal_open(SignalSet::from_kind(SignalKind::Interrupt))
    .expect("signal open");

  driver.inject_signal(SignalKind::Interrupt);
  driver.inject_signal(SignalKind::Interrupt);
  let kind = ready_fut(driver.signal_next(&sig)).expect("first delivery");
  assert_eq!(kind, SignalKind::Interrupt);

  {
    let mut fut = pin!(driver.signal_next(&sig));
    assert!(poll_fut(fut.as_mut(), Waker::noop()).is_pending());
  }
  driver.signal_close(sig).expect("signal close");
}

#[test]
fn signal_drop_releases_slot() {
  let _guard = test_lock();
  signal_reset();
  let driver = driver_new();
  driver.set_signal_hook(&SIGNAL_HOOK);
  {
    let sig = driver
      .signal_open(SignalSet::from_kind(SignalKind::Interrupt))
      .expect("signal open");
    assert_eq!(driver.signal_watch_cnt(), 1);
    drop(sig);
  }
  assert_eq!(driver.signal_watch_cnt(), 0);
}

#[test]
fn signal_foreign_close_releases_owner_slot() {
  let _guard = test_lock();
  signal_reset();
  let driver_a = driver_new();
  driver_a.set_signal_hook(&SIGNAL_HOOK);
  let sig = driver_a
    .signal_open(SignalSet::from_kind(SignalKind::Interrupt))
    .expect("signal open");
  assert_eq!(driver_a.signal_watch_cnt(), 1);

  let driver_b = driver_new();
  driver_b.set_signal_hook(&SIGNAL_HOOK);
  let err = driver_b.signal_close(sig).expect_err("foreign close");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  // The rejected handle still owns the slot of its creating driver, so its
  // destructor must release it there.
  assert_eq!(driver_a.signal_watch_cnt(), 0);
}

#[test]
fn signal_next_wakes_from_board_interrupt() {
  let _guard = test_lock();
  signal_reset();
  let driver = driver_new();
  driver.set_signal_hook(&SIGNAL_HOOK);
  let sig = driver
    .signal_open(SignalSet::from_kind(SignalKind::Interrupt))
    .expect("signal open");

  let (cnt, waker) = counting_waker();
  {
    let mut fut = pin!(driver.signal_next(&sig));
    assert!(poll_fut(fut.as_mut(), &waker).is_pending());

    // The board side runs on another thread: it sets the interrupt bit in its
    // atomic word and raises the driver wake, exactly like an ISR followed by
    // `BareWake::wake`.
    let wake = driver.local_wake();
    let board = thread::spawn(move || {
      thread::sleep(Duration::from_millis(10));
      SIGNAL_PENDING.store(SignalKind::Interrupt.bit(), Ordering::SeqCst);
      wake.wake().expect("board wake");
    });

    // Park like `Executor::block_on` does: a turn that reports no progress does
    // not mean the task was not woken, so a bounded wait is retried until the
    // driver reports the delivery.
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
      match driver.submit_wait(Some(Duration::from_millis(50))) {
        Ok(done_cnt) if done_cnt > 0 => break,
        Ok(_) => {}
        Err(err) => panic!("submit_wait failed: {err}"),
      }
      assert!(Instant::now() < deadline, "signal task re-parked forever");
    }
    board.join().expect("board thread");

    // Draining the bitmap took the registered waker and raised it, so the task
    // is runnable again instead of staying parked.
    assert_eq!(cnt.0.load(Ordering::SeqCst), 1);
    match poll_fut(fut.as_mut(), &waker) {
      Poll::Ready(Ok(kind)) => assert_eq!(kind, SignalKind::Interrupt),
      _ => panic!("board interrupt did not reach the parked watch"),
    }
  }
  driver.signal_close(sig).expect("signal close");
}

#[test]
fn signal_rejects_empty_unsupported_and_foreign() {
  let _guard = test_lock();
  signal_reset();
  let driver = driver_new();
  driver.set_signal_hook(&SIGNAL_HOOK);

  let err = driver
    .signal_open(SignalSet::EMPTY)
    .expect_err("empty selection");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  SIGNAL_SUPPORTED.store(
    SignalSet::from_kind(SignalKind::Interrupt).raw(),
    Ordering::SeqCst,
  );
  let err = driver
    .signal_open(SignalSet::from_kind(SignalKind::Terminate))
    .expect_err("unsupported kind");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
  SIGNAL_SUPPORTED.store(SignalSet::ALL.raw(), Ordering::SeqCst);

  let sig = driver
    .signal_open(SignalSet::from_kind(SignalKind::Interrupt))
    .expect("signal open");
  let other = driver_new();
  other.set_signal_hook(&SIGNAL_HOOK);
  let err = ready_fut(other.signal_next(&sig)).expect_err("foreign watch");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = other.signal_close(sig).expect_err("foreign close");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  // The rejected handle is dropped here and still owes its slot to the driver
  // that opened it.
  assert_eq!(driver.signal_watch_cnt(), 0);

  let bare = driver_new();
  assert!(bare.cap().signal.is_empty());
  let err = bare
    .signal_open(SignalSet::from_kind(SignalKind::Interrupt))
    .expect_err("no hook");
  assert_eq!(err.kind(), ErrorKind::Unsupported);
}

// ---------------------------------------------------------------------------
// Capability reporting
// ---------------------------------------------------------------------------

#[test]
fn cap_reflects_mounted_hook() {
  let _guard = test_lock();
  signal_reset();
  let driver = driver_new();
  let cap = driver.cap();
  assert!(!cap.mount_watch);
  assert!(!cap.shm);
  assert!(!cap.proc_spawn);
  assert!(!cap.tty);
  assert!(cap.signal.is_empty());

  driver.set_blk_volume_hook(&BLK_VOL);
  driver.set_shm_hook(&SHM_HOOK);
  driver.set_proc_hook(&PROC_HOOK);
  driver.set_console_hook(&CONSOLE_HOOK);
  driver.set_signal_hook(&SIGNAL_HOOK);
  let cap = driver.cap();
  assert!(cap.mount_watch);
  assert!(cap.shm);
  assert!(cap.proc_spawn);
  assert!(cap.tty);
  assert_eq!(cap.signal, SignalSet::ALL);
}
