//! Deterministic simulation of the bare-metal completion rings.
//!
//! A simulator hook provides a virtual clock, two lock-protected completion
//! rings and a condition variable that stands in for the inter-core interrupt.
//! Device work runs on a real producer thread, so the `wfi`/IPI pair is exercised
//! with the same happens-before edges a board would use.
//!
//! Only the host test target links `std`; the crate itself stays `no_std`.

#![expect(
  clippy::disallowed_methods,
  reason = "the simulator models inter-core interrupts with real threads and a condition variable"
)]
#![expect(
  clippy::disallowed_types,
  reason = "host simulator test harness protects shared ring/hook state with Mutex"
)]
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use core::{
  future::Future,
  pin::{Pin, pin},
  task::{Context, Poll, Waker},
};
use core::time::Duration;
#[cfg(feature = "fs")]
use core::mem::{align_of, size_of};
#[cfg(feature = "fs")]
use std::{
  ptr::{copy_nonoverlapping, with_exposed_provenance, with_exposed_provenance_mut},
  slice,
};
use std::{
  rc::Rc,
  sync::{Arc, Condvar, Mutex, MutexGuard},
  thread,
  time::Instant,
};

#[cfg(feature = "watch")]
use hio_bare::op;
use hio_bare::{BareDoneItem, BareDriver, BareNullHook, BarePlatHook, BarePlatform, BareWake};
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
use hio_bare::BareSubmitItem;
use hio_trait::{Clock, CoreId, DriverCfg, IoDriver, Platform, ReactorKind, RemoteWake, Topology};
#[cfg(feature = "watch")]
use hio_trait::{DirEventKind, PathOwned, ProcExitStatus, RawPollKind, WatchDriver, WatchFilter};
#[cfg(feature = "net")]
use hio_trait::{Domain, NetDriver, SockCfg, SockType};
#[cfg(any(feature = "fs", feature = "watch"))]
use hio_trait::{ErrorKind, PathView};
#[cfg(feature = "fs")]
use hio_trait::{FileStat, FsDriver, OpenOpt};

/// File handle the simulated block device returns from an open.
#[cfg(feature = "fs")]
const SIM_FD: i32 = 7;

/// Payload the simulated block device writes into a read buffer.
#[cfg(feature = "fs")]
const SIM_PAYLOAD: &[u8] = b"bare dma read";

/// Key reserved for fire-and-forget control descriptors.
#[cfg(feature = "net")]
const CTRL_KEY: u64 = 0;

/// State protected by the simulator mutex.
struct SimState {
  now_ns: u64,
  wake_gen: u64,
  wake_pending: bool,
  blk_done_li: Vec<BareDoneItem>,
  net_done_li: Vec<BareDoneItem>,
  sleep_cnt: u32,
}

/// Board stand-in used by every simulation test.
struct SimHook {
  state: Mutex<SimState>,
  cv: Condvar,
}

impl SimHook {
  fn new() -> Self {
    Self {
      state: Mutex::new(SimState {
        now_ns: 0,
        wake_gen: 0,
        wake_pending: false,
        blk_done_li: Vec::new(),
        net_done_li: Vec::new(),
        sleep_cnt: 0,
      }),
      cv: Condvar::new(),
    }
  }

  fn lock(&self) -> MutexGuard<'_, SimState> {
    self
      .state
      .lock()
      .unwrap_or_else(|poison| poison.into_inner())
  }

  fn now(&self) -> u64 {
    self.lock().now_ns
  }

  fn sleep_cnt(&self) -> u32 {
    self.lock().sleep_cnt
  }

  /// Posts a block completion and raises the interrupt.
  #[cfg(feature = "fs")]
  fn push_blk(&self, item: BareDoneItem) {
    self.lock().blk_done_li.push(item);
    self.cv.notify_all();
  }

  /// Posts a network completion and raises the interrupt.
  #[cfg(any(feature = "net", feature = "watch"))]
  fn push_net(&self, item: BareDoneItem) {
    self.lock().net_done_li.push(item);
    self.cv.notify_all();
  }
}

/// Moves up to `out_li.len()` completions out of one ring.
fn take_done_li(src: &mut Vec<BareDoneItem>, out_li: &mut [BareDoneItem]) -> usize {
  let n = src.len().min(out_li.len());
  for (dst, item) in out_li.iter_mut().zip(src.drain(..n)) {
    *dst = item;
  }
  n
}

impl BarePlatHook for SimHook {
  fn now_ns(&self) -> u64 {
    self.now()
  }

  fn long_sleep_wfi(&self, _core: CoreId, until_ns: Option<u64>) {
    let mut state = self.lock();
    // The same mutex guards completion posting and the wake generation, so the
    // emptiness test and the generation snapshot cannot miss an interrupt that
    // lands just before the park. A wake that already arrived is honoured
    // before the core is allowed to sleep.
    if !state.blk_done_li.is_empty() || !state.net_done_li.is_empty() {
      return;
    }
    if state.wake_pending {
      state.wake_pending = false;
      return;
    }
    state.sleep_cnt += 1;
    match until_ns {
      Some(until) => {
        let dur = until.saturating_sub(state.now_ns);
        let (mut guard, timeout) = self
          .cv
          .wait_timeout(state, Duration::from_nanos(dur))
          .unwrap_or_else(|poison| poison.into_inner());
        // Only a real timer expiry advances the virtual clock; a notification
        // from a completion or an interrupt leaves time where it was so the loop
        // observes the event instead of racing past it.
        if timeout.timed_out() {
          guard.now_ns = guard.now_ns.saturating_add(dur);
        }
        // The interrupt, if any, was delivered to this wait: it must not stay
        // pending for a later sleep.
        guard.wake_pending = false;
      }
      None => {
        let mut guard = self
          .cv
          .wait(state)
          .unwrap_or_else(|poison| poison.into_inner());
        guard.wake_pending = false;
      }
    }
  }

  fn ipi_wake(&self, _core: CoreId) {
    let mut state = self.lock();
    state.wake_gen = state.wake_gen.wrapping_add(1);
    state.wake_pending = true;
    drop(state);
    self.cv.notify_all();
  }

  fn reap_blk_done_li(&self, out_li: &mut [BareDoneItem]) -> usize {
    let mut state = self.lock();
    let n = take_done_li(&mut state.blk_done_li, out_li);
    if n > 0 {
      // The completion that the wake announced was already observed, so the
      // interrupt is no longer pending.
      state.wake_pending = false;
    }
    n
  }

  fn reap_net_done_li(&self, out_li: &mut [BareDoneItem]) -> usize {
    let mut state = self.lock();
    let n = take_done_li(&mut state.net_done_li, out_li);
    if n > 0 {
      state.wake_pending = false;
    }
    n
  }
}

/// Creates a driver over `hook` on logical CPU zero.
fn driver_new(hook: &Arc<SimHook>) -> (Rc<BareDriver>, BareWake) {
  driver_new_cfg(hook, &DriverCfg::new())
}

/// Creates a driver with an explicit configuration.
fn driver_new_cfg(hook: &Arc<SimHook>, cfg: &DriverCfg) -> (Rc<BareDriver>, BareWake) {
  let shared = Arc::clone(hook) as Arc<dyn BarePlatHook>;
  BareDriver::with_shared_hook(cfg, shared, CoreId(0)).expect("driver")
}

/// Polls `fut`, running one bounded loop turn between attempts.
#[cfg(any(feature = "fs", feature = "net", feature = "watch"))]
fn poll_until<F: Future>(driver: &BareDriver, mut fut: Pin<&mut F>) -> F::Output {
  let mut cx = Context::from_waker(Waker::noop());
  let mut spin = 0u32;
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    let _ = driver.submit_wait(Some(Duration::from_millis(1)));
    spin += 1;
    assert!(spin < 1_000, "operation did not complete");
  }
}

/// Runs one simulated block-device completion on a producer thread.
#[cfg(feature = "fs")]
fn dispatch_blk(
  driver: &BareDriver,
  sim: &Arc<SimHook>,
  wake: &BareWake,
  res: i32,
  payload: Option<Vec<u8>>,
) -> u64 {
  let _ = driver.flush_submit();
  let mut item_li = [BareSubmitItem::EMPTY; 4];
  let n = driver.drain_blk_submit_li(&mut item_li);
  assert_eq!(n, 1, "one block descriptor expected");
  let item = item_li[0];
  let sim = Arc::clone(sim);
  let wake = wake.clone();
  thread::spawn(move || {
    if let Some(payload) = payload {
      assert!(payload.len() <= item.len as usize, "payload exceeds buffer");
      let ptr = with_exposed_provenance_mut::<u8>(item.addr as usize);
      // SAFETY: the driver offered `item.len` writable bytes at `item.addr`,
      // and the loop thread does not touch them until this completion is
      // posted under the hook mutex.
      unsafe { copy_nonoverlapping(payload.as_ptr(), ptr, payload.len()) };
    }
    sim.push_blk(BareDoneItem {
      slot_key: item.slot_key,
      res,
      flag: 0,
    });
    let _ = wake.wake();
  })
  .join()
  .expect("device thread");
  item.slot_key
}

/// Runs one simulated network completion on a producer thread.
#[cfg(any(feature = "net", feature = "watch"))]
fn dispatch_net(
  driver: &BareDriver,
  sim: &Arc<SimHook>,
  wake: &BareWake,
  res: i32,
  flag: u32,
) -> u64 {
  let _ = driver.flush_submit();
  let mut item_li = [BareSubmitItem::EMPTY; 4];
  let n = driver.drain_net_submit_li(&mut item_li);
  assert_eq!(n, 1, "one network descriptor expected");
  let item = item_li[0];
  let sim = Arc::clone(sim);
  let wake = wake.clone();
  thread::spawn(move || {
    sim.push_net(BareDoneItem {
      slot_key: item.slot_key,
      res,
      flag,
    });
    let _ = wake.wake();
  })
  .join()
  .expect("device thread");
  item.slot_key
}

/// Flushes and drains the single block descriptor an operation staged.
#[cfg(feature = "fs")]
fn drain_blk_item(driver: &BareDriver) -> BareSubmitItem {
  let _ = driver.flush_submit();
  let mut item_li = [BareSubmitItem::EMPTY; 4];
  assert_eq!(
    driver.drain_blk_submit_li(&mut item_li),
    1,
    "one block descriptor expected"
  );
  item_li[0]
}

/// Writes `value` into the descriptor result buffer, then completes it.
#[cfg(feature = "fs")]
fn dispatch_blk_out<T: Copy + Send + 'static>(
  driver: &BareDriver,
  sim: &Arc<SimHook>,
  wake: &BareWake,
  value: T,
) -> u64 {
  let item = drain_blk_item(driver);
  assert!(
    item.out_len as usize >= size_of::<T>(),
    "result buffer is too small"
  );
  assert_eq!(
    item.out_addr as usize % align_of::<T>(),
    0,
    "result buffer is not aligned for the record"
  );
  let sim = Arc::clone(sim);
  let wake = wake.clone();
  thread::spawn(move || {
    let ptr = with_exposed_provenance_mut::<T>(item.out_addr as usize);
    // SAFETY: the driver offered `item.out_len` writable bytes at
    // `item.out_addr`, the address is aligned for `T`, and the loop thread does
    // not read them until this completion is posted under the hook mutex.
    unsafe { ptr.write(value) };
    sim.push_blk(BareDoneItem {
      slot_key: item.slot_key,
      res: 0,
      flag: 0,
    });
    let _ = wake.wake();
  })
  .join()
  .expect("device thread");
  item.slot_key
}

/// Reads the descriptor input buffer and then completes the write.
#[cfg(feature = "fs")]
fn dispatch_blk_capture(
  driver: &BareDriver,
  sim: &Arc<SimHook>,
  wake: &BareWake,
) -> (u64, Vec<u8>) {
  let item = drain_blk_item(driver);
  let sim = Arc::clone(sim);
  let wake = wake.clone();
  let data = thread::spawn(move || {
    let src = with_exposed_provenance::<u8>(item.addr as usize);
    // SAFETY: the driver offered `item.len` readable bytes at `item.addr`, and
    // the caller buffer stays alive until this completion is posted.
    let data = unsafe { slice::from_raw_parts(src, item.len as usize) }.to_vec();
    sim.push_blk(BareDoneItem {
      slot_key: item.slot_key,
      res: item.len as i32,
      flag: 0,
    });
    let _ = wake.wake();
    data
  })
  .join()
  .expect("device thread");
  (item.slot_key, data)
}

#[test]
fn cap_reports_bare_reactor() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let cap = driver.cap();
  assert_eq!(cap.reactor, ReactorKind::Bare);
  #[cfg(feature = "fs")]
  assert!(cap.direct_io);
  #[cfg(feature = "watch")]
  assert!(cap.watch);
}

#[test]
fn platform_probe_single_core() {
  let topo = BarePlatform::<BareNullHook>::probe_topo().expect("topo");
  assert_eq!(topo.allowed_cpu_li().len(), 1);
}

#[test]
fn ipi_wake_breaks_sleep() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let producer = {
    let wake = wake.clone();
    thread::spawn(move || {
      thread::sleep(Duration::from_millis(10));
      let _ = wake.wake();
    })
  };
  let start = Instant::now();
  let reaped = driver.submit_wait(None).expect("submit wait");
  let elapsed = start.elapsed();
  producer.join().expect("producer");
  assert_eq!(reaped, 0);
  assert!(
    elapsed < Duration::from_secs(1),
    "wake did not interrupt sleep"
  );
}

#[test]
fn timeout_advance_clock() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let before = Clock::now_ns(driver.as_ref());
  let timeout_ns = 25_000_000;
  let reaped = driver
    .submit_wait(Some(Duration::from_nanos(timeout_ns)))
    .expect("submit wait");
  let after = Clock::now_ns(driver.as_ref());
  assert_eq!(reaped, 0);
  assert!(
    after >= before + timeout_ns,
    "clock did not reach the deadline"
  );
  assert!(
    sim.sleep_cnt() >= 1,
    "the loop never entered the long sleep"
  );
}

#[cfg(feature = "fs")]
#[test]
fn block_completion_wakes_read() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let mut open_fut =
    pin!(driver.file_open(PathView::new(b"/data"), OpenOpt::new().with_read(true)));
  assert!(open_fut.as_mut().poll(&mut cx).is_pending());
  dispatch_blk(&driver, &sim, &wake, SIM_FD, None);
  let file = poll_until(driver.as_ref(), open_fut.as_mut()).expect("open");
  assert_eq!(driver.live_slot_cnt(), 0);

  let mut read_fut = pin!(driver.file_read_at(&file, vec![0u8; 32], 0));
  assert!(read_fut.as_mut().poll(&mut cx).is_pending());
  dispatch_blk(
    &driver,
    &sim,
    &wake,
    SIM_PAYLOAD.len() as i32,
    Some(SIM_PAYLOAD.to_vec()),
  );
  let (res, buf) = poll_until(driver.as_ref(), read_fut.as_mut());
  let n = res.expect("read");
  assert_eq!(n, SIM_PAYLOAD.len());
  assert_eq!(&buf[..n], SIM_PAYLOAD);
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "fs")]
#[test]
fn cancel_release_slot() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  // A descriptor still in the driver queue is removed and released at once.
  let mut queued =
    Box::pin(driver.file_open(PathView::new(b"/queued"), OpenOpt::new().with_read(true)));
  assert!(queued.as_mut().poll(&mut cx).is_pending());
  assert_eq!(driver.live_slot_cnt(), 1);
  drop(queued);
  assert_eq!(driver.live_slot_cnt(), 0);
  assert_eq!(driver.stage_cnt() + driver.submit_cnt(), 0);

  // A descriptor already drained by the board keeps its slot as an orphan.
  let mut fut = Box::pin(driver.file_open(PathView::new(b"/gone"), OpenOpt::new().with_read(true)));
  assert!(fut.as_mut().poll(&mut cx).is_pending());
  let _ = driver.flush_submit();
  let mut item_li = [BareSubmitItem::EMPTY; 4];
  assert_eq!(driver.drain_blk_submit_li(&mut item_li), 1);
  let key = item_li[0].slot_key;
  drop(fut);
  assert_eq!(driver.live_slot_cnt(), 1);

  sim.push_blk(BareDoneItem {
    slot_key: key,
    res: 0,
    flag: 0,
  });
  let reaped = driver
    .submit_wait(Some(Duration::ZERO))
    .expect("orphan completion");
  assert_eq!(reaped, 1);
  assert_eq!(driver.orphan_cnt(), 1);
  assert_eq!(driver.stale_cnt(), 0);
  assert_eq!(driver.live_slot_cnt(), 0);

  // A completion for the recycled key is stale.
  sim.push_blk(BareDoneItem {
    slot_key: key,
    res: 0,
    flag: 0,
  });
  let reaped = driver
    .submit_wait(Some(Duration::ZERO))
    .expect("stale completion");
  assert_eq!(reaped, 0);
  assert_eq!(driver.stale_cnt(), 1);
}

#[cfg(feature = "fs")]
#[test]
fn cancel_keep_read_buf() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let mut open_fut =
    pin!(driver.file_open(PathView::new(b"/data"), OpenOpt::new().with_read(true)));
  assert!(open_fut.as_mut().poll(&mut cx).is_pending());
  dispatch_blk(&driver, &sim, &wake, SIM_FD, None);
  let file = poll_until(driver.as_ref(), open_fut.as_mut()).expect("open");

  let mut read_fut = Box::pin(driver.file_read_at(&file, vec![0u8; 32], 0));
  assert!(read_fut.as_mut().poll(&mut cx).is_pending());
  let _ = driver.flush_submit();
  let mut item_li = [BareSubmitItem::EMPTY; 4];
  assert_eq!(driver.drain_blk_submit_li(&mut item_li), 1);
  let key = item_li[0].slot_key;
  drop(read_fut);
  assert_eq!(driver.live_slot_cnt(), 1);

  sim.push_blk(BareDoneItem {
    slot_key: key,
    res: 1,
    flag: 0,
  });
  let reaped = driver
    .submit_wait(Some(Duration::ZERO))
    .expect("orphan read completion");
  assert_eq!(reaped, 1);
  assert_eq!(driver.orphan_cnt(), 1);
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "net")]
#[test]
fn net_completion_wakes_close() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let unbound = driver
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("socket open");
  let sock = driver.sock_adopt(unbound).expect("socket adopt");

  // Drain the fire-and-forget open descriptor first.
  let _ = driver.flush_submit();
  let mut ctrl_li = [BareSubmitItem::EMPTY; 4];
  assert_eq!(driver.drain_net_submit_li(&mut ctrl_li), 1);
  assert_eq!(ctrl_li[0].slot_key, CTRL_KEY);

  let mut close_fut = pin!(driver.sock_close(sock));
  assert!(close_fut.as_mut().poll(&mut cx).is_pending());
  dispatch_net(&driver, &sim, &wake, 0, 0);
  poll_until(driver.as_ref(), close_fut.as_mut()).expect("socket close");
  assert_eq!(driver.live_slot_cnt(), 0);
}

/// A queue that still holds only control descriptors owns no writable slot, so
/// teardown must not count it as a leak.
#[cfg(feature = "net")]
#[test]
fn ctrl_only_queue_is_not_a_leak() {
  let before = hio_bare::slot_leak_cnt();
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let sock = driver
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("stage the control descriptor");
  // The open descriptor owns no slot and is still staged when the driver goes
  // away. The unbound handle itself is a plain copy with no destructor.
  let _ = sock;
  drop(driver);
  assert_eq!(
    hio_bare::slot_leak_cnt(),
    before,
    "a control-only queue must not be reported as a leaked slot table"
  );
}

#[cfg(feature = "watch")]
#[test]
fn watch_event_wakes_task() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());
  let watch = driver
    .dir_watch_open(PathView::new(b"/proc"), WatchFilter::ALL)
    .expect("watch open");
  let mut event_li = Vec::new();
  let n = {
    let mut fut = pin!(driver.dir_watch_next(&watch, &mut event_li));
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    driver.inject_dir_event(
      &watch,
      DirEventKind::Create,
      PathOwned::new(b"file".to_vec()),
    );
    poll_until(driver.as_ref(), fut.as_mut()).expect("watch next")
  };
  assert_eq!(n, 1);
  assert_eq!(event_li.len(), 1);
  assert_eq!(event_li[0].kind, DirEventKind::Create);
  assert_eq!(event_li[0].name.as_bytes(), b"file");
  driver.dir_watch_close(watch).expect("watch close");
}

#[cfg(feature = "watch")]
#[test]
fn raw_poll_completion_decodes_flag() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());
  let mut fut = pin!(driver.raw_fd_wait(9, RawPollKind::Read));
  assert!(fut.as_mut().poll(&mut cx).is_pending());
  dispatch_net(&driver, &sim, &wake, 0, op::READY_READ);
  let ready = poll_until(driver.as_ref(), fut.as_mut()).expect("raw ready");
  assert!(ready.readable);
  assert!(!ready.writable);
  assert!(!ready.hup);
  assert!(!ready.err);
}

#[test]
fn wake_from_core_breaks_sleep() {
  // Only another core interrupts a parked owner; a same-core caller would be
  // running the loop and therefore never asleep.
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let producer = {
    let wake = wake.clone();
    thread::spawn(move || {
      thread::sleep(Duration::from_millis(10));
      wake.wake_from_core(CoreId(1)).expect("wake from core");
    })
  };
  let reaped = driver.submit_wait(None).expect("submit wait");
  producer.join().expect("producer");
  assert_eq!(reaped, 0);
}

#[cfg(feature = "fs")]
#[test]
fn file_stat_reads_aligned_result() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let mut open_fut =
    pin!(driver.file_open(PathView::new(b"/stat"), OpenOpt::new().with_read(true)));
  assert!(open_fut.as_mut().poll(&mut cx).is_pending());
  dispatch_blk(&driver, &sim, &wake, SIM_FD, None);
  let file = poll_until(driver.as_ref(), open_fut.as_mut()).expect("open");

  let want = FileStat {
    size: 4096,
    is_file: true,
    is_dir: false,
    mtime_ns: 11,
    birthtime_ns: Some(7),
    atime_ns: 3,
    ctime_ns: 5,
    ino: 99,
    mode: 0o644,
    nlink: 2,
  };
  let mut stat_fut = pin!(driver.file_stat(&file));
  assert!(stat_fut.as_mut().poll(&mut cx).is_pending());
  dispatch_blk_out(&driver, &sim, &wake, want);
  let got = poll_until(driver.as_ref(), stat_fut.as_mut()).expect("file stat");
  assert_eq!(got, want);
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "fs")]
#[test]
fn fs_stat_reads_path_and_aligned_result() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let path = b"/meta";
  let mut stat_fut = pin!(driver.fs_stat(PathView::new(path)));
  assert!(stat_fut.as_mut().poll(&mut cx).is_pending());
  let item = drain_blk_item(&driver);
  assert_eq!(item.len, path.len() as u32);
  let src = with_exposed_provenance::<u8>(item.addr as usize);
  // SAFETY: the descriptor points at the owned path copy, which the slot keeps
  // alive until the completion below.
  let got_path = unsafe { slice::from_raw_parts(src, item.len as usize) }.to_vec();
  assert_eq!(got_path, path);

  let want = FileStat {
    size: 12,
    is_file: true,
    ..FileStat::default()
  };
  let out = with_exposed_provenance_mut::<FileStat>(item.out_addr as usize);
  // SAFETY: the driver offered `out_len` writable bytes at `item.out_addr`, the
  // buffer is aligned for `FileStat`, and the loop thread reads only after the
  // completion is posted under the hook mutex.
  unsafe { out.write(want) };
  sim.push_blk(BareDoneItem {
    slot_key: item.slot_key,
    res: 0,
    flag: 0,
  });
  let got = poll_until(driver.as_ref(), stat_fut.as_mut()).expect("fs stat");
  assert_eq!(got, want);
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "fs")]
#[test]
fn file_write_at_offers_initialized_bytes() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let mut open_fut = pin!(driver.file_open(PathView::new(b"/w"), OpenOpt::new().with_write(true)));
  assert!(open_fut.as_mut().poll(&mut cx).is_pending());
  dispatch_blk(&driver, &sim, &wake, SIM_FD, None);
  let file = poll_until(driver.as_ref(), open_fut.as_mut()).expect("open");

  let payload = b"bare dma write".to_vec();
  let mut write_fut = pin!(driver.file_write_at(&file, payload.clone(), 0));
  assert!(write_fut.as_mut().poll(&mut cx).is_pending());
  let (_, seen) = dispatch_blk_capture(&driver, &sim, &wake);
  assert_eq!(seen, payload);
  let (res, buf) = poll_until(driver.as_ref(), write_fut.as_mut());
  assert_eq!(res.expect("write"), payload.len());
  assert_eq!(buf, payload);
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "fs")]
#[test]
fn cancel_read_device_writes_after_drop() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let mut open_fut = pin!(driver.file_open(PathView::new(b"/r"), OpenOpt::new().with_read(true)));
  assert!(open_fut.as_mut().poll(&mut cx).is_pending());
  dispatch_blk(&driver, &sim, &wake, SIM_FD, None);
  let file = poll_until(driver.as_ref(), open_fut.as_mut()).expect("open");

  let mut read_fut = Box::pin(driver.file_read_at(&file, vec![0u8; 32], 0));
  assert!(read_fut.as_mut().poll(&mut cx).is_pending());
  let item = drain_blk_item(&driver);
  drop(read_fut);
  // The future is gone, but the orphan slot still owns the buffer the device
  // was offered.
  assert_eq!(driver.live_slot_cnt(), 1);
  let payload = b"late dma";
  let dst = with_exposed_provenance_mut::<u8>(item.addr as usize);
  // SAFETY: the orphan slot keeps the offered capacity alive until this
  // completion is posted, which is exactly the cancellation contract.
  unsafe { copy_nonoverlapping(payload.as_ptr(), dst, payload.len()) };
  sim.push_blk(BareDoneItem {
    slot_key: item.slot_key,
    res: payload.len() as i32,
    flag: 0,
  });
  let reaped = driver
    .submit_wait(Some(Duration::ZERO))
    .expect("orphan read completion");
  assert_eq!(reaped, 1);
  assert_eq!(driver.orphan_cnt(), 1);
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "fs")]
#[test]
fn cancel_open_reads_path_after_drop() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let path_buf = b"/orphan-path".to_vec();
  let mut open_fut =
    Box::pin(driver.file_open(PathView::new(&path_buf), OpenOpt::new().with_read(true)));
  assert!(open_fut.as_mut().poll(&mut cx).is_pending());
  let item = drain_blk_item(&driver);
  drop(open_fut);
  // The caller buffer cannot be the owner any more: the device reads the copy
  // the orphan slot kept.
  drop(path_buf);
  let src = with_exposed_provenance::<u8>(item.addr as usize);
  // SAFETY: the orphan slot keeps the copied path alive until this completion.
  let got = unsafe { slice::from_raw_parts(src, item.len as usize) }.to_vec();
  assert_eq!(got, b"/orphan-path");
  sim.push_blk(BareDoneItem {
    slot_key: item.slot_key,
    res: SIM_FD,
    flag: 0,
  });
  let reaped = driver
    .submit_wait(Some(Duration::ZERO))
    .expect("orphan open completion");
  assert_eq!(reaped, 1);
  assert_eq!(driver.orphan_cnt(), 1);
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "fs")]
#[test]
fn slot_table_reports_exhaustion() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new_cfg(&sim, &DriverCfg::new().with_sq_cap(1));
  let mut cx = Context::from_waker(Waker::noop());

  let mut first =
    Box::pin(driver.file_open(PathView::new(b"/one"), OpenOpt::new().with_read(true)));
  assert!(first.as_mut().poll(&mut cx).is_pending());
  let mut second =
    Box::pin(driver.file_open(PathView::new(b"/two"), OpenOpt::new().with_read(true)));
  match second.as_mut().poll(&mut cx) {
    Poll::Ready(Err(err)) => assert_eq!(err.kind(), ErrorKind::OutOfMemory),
    _ => panic!("second open should exhaust the slot table"),
  }
  drop(first);
  drop(second);
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "watch")]
#[test]
fn proc_wait_exit_decodes_status() {
  let sim = Arc::new(SimHook::new());
  let (driver, wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let mut exited = pin!(driver.proc_wait_exit(11));
  assert!(exited.as_mut().poll(&mut cx).is_pending());
  dispatch_net(&driver, &sim, &wake, 11, 0);
  let status = poll_until(driver.as_ref(), exited.as_mut()).expect("proc exit");
  assert_eq!(status, ProcExitStatus::Exited(11));

  let mut signaled = pin!(driver.proc_wait_exit(12));
  assert!(signaled.as_mut().poll(&mut cx).is_pending());
  dispatch_net(&driver, &sim, &wake, 9, op::EXIT_SIGNALED);
  let status = poll_until(driver.as_ref(), signaled.as_mut()).expect("proc signal");
  assert_eq!(status, ProcExitStatus::Signaled(9));
}

#[cfg(feature = "watch")]
#[test]
fn proc_wait_exit_rejects_zero_pid() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  let mut fut = pin!(driver.proc_wait_exit(0));
  match fut.as_mut().poll(&mut cx) {
    Poll::Ready(Err(err)) => assert_eq!(err.kind(), ErrorKind::InvalidInput),
    _ => panic!("zero pid must fail with InvalidInput"),
  }
  assert_eq!(driver.live_slot_cnt(), 0);
  assert_eq!(driver.stage_cnt(), 0);
  assert_eq!(driver.submit_cnt(), 0);
}

#[cfg(feature = "fs")]
#[test]
fn idle_reclaim_reports_and_releases_slot_pages() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  // Three pages of live slots: two beyond the single page kept while idle.
  let mut fut_li = Vec::new();
  for _ in 0..3 * 64 {
    let mut fut =
      Box::pin(driver.file_open(PathView::new(b"/page"), OpenOpt::new().with_read(true)));
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    fut_li.push(fut);
  }
  drop(fut_li);
  assert_eq!(driver.live_slot_cnt(), 0);
  assert!(driver.has_dirty_reclaim(), "idle pages are reported");

  // Each 1 Hz tick folds a lower live count into the watermark until every
  // extra page is released.
  for _ in 0..4 {
    sim.lock().now_ns += 1_000_000_000;
    driver.reclaim_idle();
    if !driver.has_dirty_reclaim() {
      break;
    }
  }
  assert!(
    !driver.has_dirty_reclaim(),
    "the idle tick released every extra page"
  );
  assert_eq!(driver.live_slot_cnt(), 0);
}

#[cfg(feature = "fs")]
#[test]
fn idle_reclaim_frees_an_oversized_waker_scratch() {
  let sim = Arc::new(SimHook::new());
  let (driver, _wake) = driver_new(&sim);
  let mut cx = Context::from_waker(Waker::noop());

  // One turn that wakes more tasks than the retained scratch capacity, while
  // the live count keeps every page and every result buffer in use.
  let burst = 80usize;
  let mut fut_li = Vec::new();
  for _ in 0..burst {
    let mut fut =
      Box::pin(driver.file_open(PathView::new(b"/burst"), OpenOpt::new().with_read(true)));
    assert!(fut.as_mut().poll(&mut cx).is_pending());
    fut_li.push(fut);
  }
  while driver.flush_submit().expect("flush") > 0 {}
  let mut key_li = Vec::with_capacity(burst);
  loop {
    let mut item_li = [BareSubmitItem::EMPTY; 32];
    let n = driver.drain_blk_submit_li(&mut item_li);
    if n == 0 {
      break;
    }
    key_li.extend(item_li[..n].iter().map(|item| item.slot_key));
  }
  assert_eq!(key_li.len(), burst);
  for &slot_key in &key_li {
    sim.push_blk(BareDoneItem {
      slot_key,
      res: 0,
      flag: 0,
    });
  }
  assert_eq!(
    driver
      .submit_wait(Some(Duration::ZERO))
      .expect("reap burst"),
    burst
  );
  assert!(
    driver.has_dirty_reclaim(),
    "the oversized waker scratch is reported"
  );

  driver.reclaim_idle();
  assert!(
    !driver.has_dirty_reclaim(),
    "the idle tick freed the waker scratch"
  );
}
