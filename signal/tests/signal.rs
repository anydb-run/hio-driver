//! Signal stream, one-shot wait, shutdown latch and arming coverage.
//!
//! Every case runs on the deterministic mock backend and drives a real
//! executor, so arming, delivery, cancellation and shutdown are exercised the
//! way a production loop uses them.

#![expect(
  clippy::disallowed_methods,
  reason = "the test crosses a real thread boundary to exercise the cross-core wake and process path"
)]
use std::{
  cell::{Cell, RefCell},
  future::Future,
  io,
  pin::Pin,
  rc::Rc,
  sync::Barrier,
  task::{Context, Poll, Waker},
  thread,
  time::{Duration, Instant},
};

use hio_exec::{Executor, yield_now};
use hio_mock::MockDriver;
use hio_signal::{
  Control, ControlEvent, ReloadFlag, ShutdownFlag, Signal, SignalError, ctrl_c, reload, shutdown,
  shutdown_all, wait, wait_any, watch_control_with, watch_reload_with, watch_with,
};
use hio_trait::{DriverCfg, IoError, SignalKind, SignalSet};

/// Executor type produced by the mock backend's own clock.
type MockExec = Executor<MockDriver, Rc<MockDriver>>;

/// Builds a calm mock driver and an executor over it.
fn setup() -> (Rc<MockDriver>, MockExec) {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  (driver, exec)
}

/// Spawns a task that yields once and then delivers `kind`.
fn inject_after_yield(exec: &MockExec, driver: &Rc<MockDriver>, kind: SignalKind) {
  let driver = Rc::clone(driver);
  exec
    .spawn(async move {
      yield_now().await;
      driver.inject_signal(kind);
    })
    .detach();
}

#[test]
fn persistent_stream_queues_between_awaits() {
  let (driver, exec) = setup();
  let set = SignalSet::INTERRUPT.with(SignalKind::Terminate);
  let (first, second, armed) = exec.block_on(async {
    let mut sig = Signal::open_supported(Rc::clone(&driver), set).expect("armed watch");
    assert_eq!(sig.set(), set);
    // Both deliveries arrive while no await is outstanding.
    driver.inject_signal(SignalKind::Interrupt);
    driver.inject_signal(SignalKind::Terminate);
    let first = sig.recv().await.expect("first delivery");
    let second = sig.recv().await.expect("second delivery");
    sig.close().expect("close the watch");
    (first, second, driver.signal_armed_set())
  });
  assert_eq!(
    [first, second],
    [SignalKind::Interrupt, SignalKind::Terminate]
  );
  assert_eq!(armed, SignalSet::EMPTY, "closing releases every kind");
}

#[test]
fn open_rejects_empty_and_unsupported_sets() {
  let (driver, _exec) = setup();

  // Both constructors reject an empty selection before touching the backend.
  assert!(matches!(
    Signal::open(Rc::clone(&driver), SignalSet::EMPTY),
    Err(SignalError::EmptySet)
  ));
  assert!(matches!(
    Signal::open_supported(Rc::clone(&driver), SignalSet::EMPTY),
    Err(SignalError::EmptySet)
  ));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);

  driver.set_signal_cap(SignalSet::INTERRUPT);
  let partial = SignalSet::INTERRUPT.with(SignalKind::Terminate);

  // `open` is strict: one unsupported kind rejects the whole set.
  assert!(matches!(
    Signal::open(Rc::clone(&driver), partial),
    Err(SignalError::Unsupported)
  ));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);

  // `open_supported` keeps only the kinds the backend delivers.
  let sig = Signal::open_supported(Rc::clone(&driver), partial).expect("filtered watch");
  assert_eq!(sig.set(), SignalSet::INTERRUPT);
  assert_eq!(driver.signal_armed_set(), SignalSet::INTERRUPT);
  sig.close().expect("close the filtered watch");
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);

  // An empty intersection is still rejected.
  assert!(matches!(
    Signal::open_supported(Rc::clone(&driver), SignalSet::from_kind(SignalKind::User1)),
    Err(SignalError::Unsupported)
  ));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn one_shot_ctrl_c_returns_interrupt() {
  let (driver, exec) = setup();
  let kind = exec.block_on(async {
    inject_after_yield(&exec, &driver, SignalKind::Interrupt);
    ctrl_c(driver.as_ref())
      .await
      .expect("the interrupt arrives")
  });
  assert_eq!(kind, SignalKind::Interrupt);
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn one_shot_wait_returns_the_delivered_kind() {
  let (driver, exec) = setup();
  let kind = exec.block_on(async {
    inject_after_yield(&exec, &driver, SignalKind::User1);
    wait(driver.as_ref(), SignalKind::User1)
      .await
      .expect("the signal arrives")
  });
  assert_eq!(kind, SignalKind::User1);
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn one_shot_wait_any_accepts_several_kinds() {
  let (driver, exec) = setup();
  let kind = exec.block_on(async {
    inject_after_yield(&exec, &driver, SignalKind::Terminate);
    wait_any(driver.as_ref(), SignalSet::TERM)
      .await
      .expect("one of the shutdown kinds arrives")
  });
  assert_eq!(kind, SignalKind::Terminate);
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn one_shot_shutdown_uses_the_supported_subset() {
  let (driver, exec) = setup();
  driver.set_signal_cap(SignalSet::from_kind(SignalKind::Terminate));
  let kind = exec.block_on(async {
    inject_after_yield(&exec, &driver, SignalKind::Terminate);
    shutdown(driver.as_ref())
      .await
      .expect("the supported shutdown kind arrives")
  });
  assert_eq!(kind, SignalKind::Terminate);
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn one_shot_shutdown_all_maps_every_stopping_kind() {
  let (driver, exec) = setup();
  let kind = exec.block_on(async {
    inject_after_yield(&exec, &driver, SignalKind::Quit);
    shutdown_all(driver.as_ref())
      .await
      .expect("a stopping kind arrives")
  });
  assert_eq!(kind, SignalKind::Quit);
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn reload_stream_keeps_hangup_armed() {
  let (driver, exec) = setup();
  let (kind, armed) = exec.block_on(async {
    let mut sig = Signal::reload(Rc::clone(&driver)).expect("reload watch");
    assert_eq!(sig.set(), SignalSet::RELOAD);
    // The delivery lands while no await is outstanding and is still queued.
    driver.inject_signal(SignalKind::Hangup);
    let kind = sig.recv().await.expect("the hangup arrives");
    sig.close().expect("close the watch");
    (kind, driver.signal_armed_set())
  });
  assert_eq!(kind, SignalKind::Hangup);
  assert_eq!(armed, SignalSet::EMPTY, "closing releases the reload kind");
}

#[test]
fn one_shot_reload_waits_for_hangup() {
  let (driver, exec) = setup();
  exec.block_on(async {
    inject_after_yield(&exec, &driver, SignalKind::Hangup);
    reload(driver.as_ref()).await.expect("the hangup arrives");
  });
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn reload_is_unsupported_without_a_hangup_kind() {
  let (driver, _exec) = setup();
  driver.set_signal_cap(SignalSet::SHUTDOWN);
  match Signal::reload(Rc::clone(&driver)) {
    Ok(_) => panic!("the backend has no reload signal"),
    Err(err) => assert!(matches!(err, SignalError::Unsupported)),
  }
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn control_maps_unix_capability_to_event() {
  let (driver, exec) = setup();
  driver.set_signal_cap(
    SignalSet::ALL
      .without(SignalKind::Close)
      .without(SignalKind::Logoff),
  );

  let (set, event_li) = exec.block_on(async {
    let mut ctrl = Control::open(Rc::clone(&driver)).expect("unix control flow opens");
    let set = ctrl.set();
    driver.inject_signal(SignalKind::Hangup);
    let reload_event = ctrl.recv().await.expect("a reload arrives");
    driver.inject_signal(SignalKind::Terminate);
    let stop_event = ctrl.recv().await.expect("a shutdown arrives");
    ctrl.close().expect("close the control flow");
    (set, [reload_event, stop_event])
  });

  assert_eq!(
    set,
    SignalSet::SHUTDOWN
      .union(SignalSet::RELOAD)
      .without(SignalKind::Close)
      .without(SignalKind::Logoff),
    "the control flow arms only the kinds the backend delivers"
  );
  assert_eq!(event_li[0], ControlEvent::Reload);
  assert_eq!(event_li[1], ControlEvent::Shutdown(SignalKind::Terminate));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn control_on_windows_capability_never_maps_close_to_reload() {
  let (driver, exec) = setup();
  driver.set_signal_cap(SignalSet::SHUTDOWN);

  let (set, event) = exec.block_on(async {
    let mut ctrl = Control::open(Rc::clone(&driver)).expect("windows control flow opens");
    let set = ctrl.set();
    driver.inject_signal(SignalKind::Close);
    let event = ctrl.recv().await.expect("the close event arrives");
    ctrl.close().expect("close the control flow");
    (set, event)
  });

  assert_eq!(
    set,
    SignalSet::SHUTDOWN,
    "a backend without hangup arms only the shutdown kinds"
  );
  assert_eq!(event, ControlEvent::Shutdown(SignalKind::Close));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn control_with_set_uses_a_custom_reload_kind() {
  let (driver, exec) = setup();
  let (set, event_li) = exec.block_on(async {
    let mut ctrl = Control::with_set(
      Rc::clone(&driver),
      SignalSet::from_kind(SignalKind::Terminate),
      SignalSet::from_kind(SignalKind::User1),
    )
    .expect("custom control flow opens");
    let set = ctrl.set();
    driver.inject_signal(SignalKind::User1);
    let reload_event = ctrl.recv().await.expect("the custom reload arrives");
    driver.inject_signal(SignalKind::Terminate);
    let stop_event = ctrl.recv().await.expect("the shutdown arrives");
    ctrl.close().expect("close the control flow");
    (set, [reload_event, stop_event])
  });

  assert_eq!(
    set,
    SignalSet::from_kind(SignalKind::Terminate).union(SignalSet::from_kind(SignalKind::User1))
  );
  assert_eq!(event_li[0], ControlEvent::Reload);
  assert_eq!(event_li[1], ControlEvent::Shutdown(SignalKind::Terminate));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn control_rejects_an_empty_union_and_prefers_reload_on_overlap() {
  let (driver, exec) = setup();
  assert!(matches!(
    Control::with_set(Rc::clone(&driver), SignalSet::EMPTY, SignalSet::EMPTY),
    Err(SignalError::EmptySet)
  ));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);

  // A kind selected by both sets resolves to a reload, never a shutdown.
  let event = exec.block_on(async {
    let mut ctrl = Control::with_set(
      Rc::clone(&driver),
      SignalSet::from_kind(SignalKind::User1),
      SignalSet::from_kind(SignalKind::User1),
    )
    .expect("overlapping sets open");
    driver.inject_signal(SignalKind::User1);
    let event = ctrl.recv().await.expect("the overlapping kind arrives");
    ctrl.close().expect("close the control flow");
    event
  });
  assert_eq!(event, ControlEvent::Reload);
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn reload_flag_advances_epoch_per_cursor() {
  let flag = ReloadFlag::new();
  let mut first = flag.epoch();
  let mut second = first;
  assert_eq!(first, 0);
  assert!(!flag.changed(&mut first));
  assert!(!flag.changed(&mut second));

  assert_eq!(flag.trigger(), 1);
  assert!(flag.changed(&mut first));
  assert_eq!(first, 1);
  assert!(
    flag.changed(&mut second),
    "each cursor observes the same reload independently"
  );
  assert_eq!(second, 1);
  assert!(!flag.changed(&mut first));

  // Reloads that land between two polls accumulate in the epoch instead of
  // being dropped.
  flag.trigger();
  assert_eq!(flag.trigger(), 3);
  assert!(flag.changed(&mut first));
  assert_eq!(first, 3);
  assert!(!flag.changed(&mut first));
}

#[test]
fn reload_flag_watch_advances_epoch_on_delivery() {
  let (driver, exec) = setup();
  let flag = ReloadFlag::new();
  let watch = exec.block_on(async { flag.watch(Rc::clone(&driver)).expect("reload watch") });
  assert_eq!(driver.signal_armed_set(), SignalSet::RELOAD);

  driver.inject_signal(SignalKind::Hangup);
  exec.ctx().drive_until_idle();
  assert_eq!(flag.epoch(), 1);

  let mut seen = 0;
  assert!(flag.changed(&mut seen));
  watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn watch_reload_with_counts_every_reload() {
  let (driver, exec) = setup();
  let hit_cnt = Rc::new(Cell::new(0));
  let counter = Rc::clone(&hit_cnt);
  let watch = exec.block_on(async {
    watch_reload_with(Rc::clone(&driver), move || {
      counter.set(counter.get() + 1);
    })
    .expect("reload watch")
  });
  assert_eq!(driver.signal_armed_set(), SignalSet::RELOAD);

  driver.inject_signal(SignalKind::Hangup);
  exec.ctx().drive_until_idle();
  driver.inject_signal(SignalKind::Hangup);
  exec.ctx().drive_until_idle();
  assert_eq!(hit_cnt.get(), 2);

  watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn watch_control_with_forwards_every_event() {
  let (driver, exec) = setup();
  let event_li = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&event_li);
  let watch = exec.block_on(async {
    watch_control_with(Rc::clone(&driver), move |event| {
      sink.borrow_mut().push(event);
    })
    .expect("control watch")
  });
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::SHUTDOWN.union(SignalSet::RELOAD)
  );

  driver.inject_signal(SignalKind::Hangup);
  exec.ctx().drive_until_idle();
  driver.inject_signal(SignalKind::Terminate);
  exec.ctx().drive_until_idle();
  assert_eq!(
    event_li.borrow().as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate)
    ]
  );

  watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn control_with_set_filters_reload_by_backend_support() {
  let (driver, exec) = setup();
  // Only a shutdown kind is delivered, so the reload side filters down to the
  // empty set and an interrupt can never be mistaken for a reload.
  driver.set_signal_cap(SignalSet::INTERRUPT);

  let (set, event) = exec.block_on(async {
    let mut ctrl = Control::with_set(
      Rc::clone(&driver),
      SignalSet::INTERRUPT.with(SignalKind::Terminate),
      SignalSet::RELOAD.with(SignalKind::User1),
    )
    .expect("the partially supported control flow opens");
    let set = ctrl.set();
    driver.inject_signal(SignalKind::Interrupt);
    let event = ctrl.recv().await.expect("the interrupt arrives");
    ctrl.close().expect("close the control flow");
    (set, event)
  });

  assert_eq!(set, SignalSet::INTERRUPT);
  assert_eq!(event, ControlEvent::Shutdown(SignalKind::Interrupt));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn watch_control_with_maps_close_on_windows_capability() {
  let (driver, exec) = setup();
  driver.set_signal_cap(SignalSet::SHUTDOWN);
  let event_li = Rc::new(RefCell::new(Vec::new()));
  let sink = Rc::clone(&event_li);
  let watch = exec.block_on(async {
    watch_control_with(Rc::clone(&driver), move |event| {
      sink.borrow_mut().push(event);
    })
    .expect("control watch")
  });
  assert_eq!(driver.signal_armed_set(), SignalSet::SHUTDOWN);

  driver.inject_signal(SignalKind::Close);
  exec.ctx().drive_until_idle();
  assert_eq!(
    event_li.borrow().as_slice(),
    [ControlEvent::Shutdown(SignalKind::Close)]
  );

  watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn reload_flag_watch_set_follows_a_custom_kind() {
  let (driver, exec) = setup();
  let flag = ReloadFlag::new();
  let custom = SignalSet::from_kind(SignalKind::User2);
  let watch = exec.block_on(async {
    flag
      .watch_set(Rc::clone(&driver), custom)
      .expect("custom reload watch")
  });
  assert_eq!(driver.signal_armed_set(), custom);

  driver.inject_signal(SignalKind::User2);
  exec.ctx().drive_until_idle();
  assert_eq!(flag.epoch(), 1);

  // The default reload kind is not armed by a custom watch.
  driver.inject_signal(SignalKind::Hangup);
  exec.ctx().drive_until_idle();
  assert_eq!(flag.epoch(), 1);

  watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn dropping_control_releases_its_kinds() {
  let (driver, exec) = setup();
  let ctrl = exec.block_on(async { Control::open(Rc::clone(&driver)).expect("control flow") });
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::SHUTDOWN.union(SignalSet::RELOAD)
  );
  drop(ctrl);
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn one_shot_reload_is_unsupported_without_a_hangup_kind() {
  let (driver, exec) = setup();
  driver.set_signal_cap(SignalSet::SHUTDOWN);
  let err = exec.block_on(async { reload(driver.as_ref()).await.expect_err("no reload kind") });
  assert!(matches!(err, SignalError::Unsupported));
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn reload_watch_without_runtime_returns_no_runtime_and_disarms() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let flag = ReloadFlag::new();

  match flag.watch(Rc::clone(&driver)) {
    Ok(_) => panic!("a missing runtime must be rejected"),
    Err(err) => assert!(matches!(err, SignalError::NoRuntime)),
  }
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);

  match watch_reload_with(Rc::clone(&driver), || {}) {
    Ok(_) => panic!("a missing runtime must be rejected"),
    Err(err) => assert!(matches!(err, SignalError::NoRuntime)),
  }
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);

  match watch_control_with(Rc::clone(&driver), |_| {}) {
    Ok(_) => panic!("a missing runtime must be rejected"),
    Err(err) => assert!(matches!(err, SignalError::NoRuntime)),
  }
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "the failed control arming leaves no watch behind"
  );
}

#[test]
fn shutdown_flag_records_kind_across_threads() {
  let (driver, exec) = setup();
  let flag = ShutdownFlag::new();
  let probe = flag.clone();
  let poller = thread::spawn(move || {
    let start = Instant::now();
    while !probe.hit() {
      if start.elapsed() > Duration::from_secs(10) {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    probe.kind()
  });

  let watch = exec.block_on(async {
    flag
      .watch_shutdown(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });
  driver.inject_signal(SignalKind::Terminate);
  // The watch task is already armed, so driving it consumes the delivery.
  exec.ctx().drive_until_idle();
  assert_eq!(
    flag.kind(),
    Some(SignalKind::Terminate),
    "the latch records the delivered kind"
  );

  let seen = poller.join().expect("the poller finishes");
  assert_eq!(seen, Some(SignalKind::Terminate));
  drop(watch);
}

#[test]
fn manual_set_and_reset_control_the_latch() {
  let flag = ShutdownFlag::new();
  assert!(!flag.hit());
  assert_eq!(flag.kind(), None);
  flag.set();
  assert!(flag.hit());
  assert_eq!(flag.kind(), None, "a manual set records no kind");
  flag.set_kind(SignalKind::Hangup);
  assert_eq!(
    flag.kind(),
    None,
    "the first cause wins, so a later kind cannot replace a manual set"
  );
  flag.reset();
  assert!(!flag.hit());
  assert_eq!(flag.kind(), None);
  flag.set_kind(SignalKind::Hangup);
  assert_eq!(flag.kind(), Some(SignalKind::Hangup));
  // A second delivery, and a manual request after it, leave the recorded kind.
  flag.set_kind(SignalKind::Terminate);
  flag.set();
  assert_eq!(
    flag.kind(),
    Some(SignalKind::Hangup),
    "the kind that started the shutdown survives every later cause"
  );
  flag.reset();
  assert!(!flag.hit());
}

#[test]
fn concurrent_set_kind_keeps_one_cause() {
  const WRITER_N: usize = 4;
  const KIND_LI: [SignalKind; WRITER_N] = [
    SignalKind::Interrupt,
    SignalKind::Terminate,
    SignalKind::Hangup,
    SignalKind::Quit,
  ];

  let flag = ShutdownFlag::new();
  let go = Barrier::new(WRITER_N);
  thread::scope(|scope| {
    for &kind in &KIND_LI {
      let flag = flag.clone();
      let go = &go;
      scope.spawn(move || {
        // The writers race on one latch, so exactly the kind that wins the first
        // compare-exchange is recorded.
        let _ = go.wait();
        flag.set_kind(kind);
      });
    }
  });

  assert!(flag.hit());
  let recorded = flag.kind().expect("a signal always records its kind");
  assert!(
    KIND_LI.contains(&recorded),
    "the latch records one of the delivered kinds"
  );
  // Every later cause is ignored, so the recorded kind never changes again.
  flag.set_kind(SignalKind::User1);
  flag.set();
  assert_eq!(flag.kind(), Some(recorded));
}

#[test]
fn watch_without_runtime_returns_no_runtime_and_disarms() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let flag = ShutdownFlag::new();

  match flag.watch_shutdown(Rc::clone(&driver)) {
    Ok(_) => panic!("a missing runtime must be rejected"),
    Err(err) => assert!(matches!(err, SignalError::NoRuntime)),
  }
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "the failed arming leaves no watch behind"
  );
  assert!(!flag.hit());

  match watch_with(Rc::clone(&driver), SignalSet::INTERRUPT, |_| {}) {
    Ok(_) => panic!("a missing runtime must be rejected"),
    Err(err) => assert!(matches!(err, SignalError::NoRuntime)),
  }
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn cancel_releases_the_armed_kind() {
  let (driver, exec) = setup();
  let flag = ShutdownFlag::new();
  let watch = exec.block_on(async { flag.watch_shutdown(Rc::clone(&driver)).expect("armed") });
  assert_eq!(driver.signal_armed_set(), SignalSet::TERM);

  watch.cancel();
  assert!(!watch.is_finished());
  exec.ctx().drive_until_idle();
  assert!(watch.is_finished());
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn abort_releases_the_armed_kind() {
  let (driver, exec) = setup();
  let flag = ShutdownFlag::new();
  let watch = exec.block_on(async { flag.watch_shutdown(Rc::clone(&driver)).expect("armed") });
  assert_eq!(driver.signal_armed_set(), SignalSet::TERM);

  watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn shutdown_watches_only_the_supported_subset() {
  let (driver, exec) = setup();
  driver.set_signal_cap(SignalSet::INTERRUPT);
  let flag = ShutdownFlag::new();
  let watch = exec.block_on(async { flag.watch_shutdown(Rc::clone(&driver)).expect("subset") });
  assert_eq!(driver.signal_armed_set(), SignalSet::INTERRUPT);

  // A kind outside the supported subset never reaches the watch.
  driver.inject_signal(SignalKind::Terminate);
  exec.ctx().drive_until_idle();
  assert!(!flag.hit());

  driver.inject_signal(SignalKind::Interrupt);
  exec.ctx().drive_until_idle();
  assert_eq!(flag.kind(), Some(SignalKind::Interrupt));
  drop(watch);
}

#[test]
fn empty_backend_rejects_every_shutdown_watch() {
  let (driver, _exec) = setup();
  driver.set_signal_cap(SignalSet::EMPTY);
  let flag = ShutdownFlag::new();
  match flag.watch_shutdown(Rc::clone(&driver)) {
    Ok(_) => panic!("no supported shutdown kind"),
    Err(err) => assert!(matches!(err, SignalError::Unsupported)),
  }
  match Signal::shutdown(Rc::clone(&driver)) {
    Ok(_) => panic!("no supported shutdown kind"),
    Err(err) => assert!(matches!(err, SignalError::Unsupported)),
  }
  assert_eq!(driver.signal_armed_set(), SignalSet::EMPTY);
}

#[test]
fn error_maps_onto_io_error() {
  let err = IoError::from(io::Error::from(SignalError::EmptySet));
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  let err = IoError::from(io::Error::from(SignalError::Unsupported));
  assert_eq!(err.kind(), io::ErrorKind::Unsupported);
  let err = IoError::from(io::Error::from(SignalError::NoRuntime));
  assert_eq!(err.kind(), io::ErrorKind::Other);
  // A backend error keeps its payload and kind.
  let err = IoError::from(io::Error::from(SignalError::Io(io::Error::from(
    io::ErrorKind::BrokenPipe,
  ))));
  assert_eq!(err.kind(), io::ErrorKind::BrokenPipe);
}

#[test]
fn shutdown_wait_resolves_immediately_when_already_set() {
  let (_driver, exec) = setup();
  let flag = ShutdownFlag::new();
  flag.set();
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  let mut wait_fut = flag.wait();
  assert_eq!(Pin::new(&mut wait_fut).poll(&mut cx), Poll::Ready(()));
  drop(wait_fut);
  exec.block_on(async {
    flag.wait().await;
  });
}

#[test]
fn shutdown_wait_wakes_across_threads_without_polling() {
  let (_driver, exec) = setup();
  let flag = ShutdownFlag::new();
  let remote = flag.clone();
  let ready = Rc::new(Cell::new(false));
  let start = Instant::now();

  let waiter_ready = Rc::clone(&ready);
  let flag_wait = flag.clone();
  let fut = async move {
    waiter_ready.set(true);
    flag_wait.wait().await;
  };

  let barrier = Barrier::new(2);
  thread::scope(|scope| {
    scope.spawn(|| {
      barrier.wait();
      thread::sleep(Duration::from_millis(15));
      remote.set_kind(SignalKind::Terminate);
    });
    barrier.wait();
    exec.block_on(fut);
  });

  assert!(ready.get());
  assert!(flag.hit());
  assert_eq!(flag.kind(), Some(SignalKind::Terminate));
  assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn shutdown_wait_wakes_multiple_concurrent_waiters() {
  let (_driver, exec) = setup();
  let flag = ShutdownFlag::new();
  let done = Rc::new(Cell::new(0usize));

  let mut tasks = Vec::new();
  for _ in 0..4 {
    let f = flag.clone();
    let d = Rc::clone(&done);
    tasks.push(exec.spawn(async move {
      f.wait().await;
      d.set(d.get() + 1);
    }));
  }

  let trigger = flag.clone();
  let done_check = Rc::clone(&done);
  let t = exec.spawn(async move {
    yield_now().await;
    yield_now().await;
    assert_eq!(
      done_check.get(),
      0,
      "waiters must stay parked until ShutdownFlag::set"
    );
    trigger.set();
  });

  exec.block_on(async {
    t.await.expect("trigger task");
    for task in tasks {
      task.await.expect("waiter task");
    }
  });
  assert_eq!(done.get(), 4);
}

#[test]
fn shutdown_wait_cancel_and_reset_keep_semantics() {
  let (_driver, exec) = setup();
  let flag = ShutdownFlag::new();

  let mut cancelled = flag.wait();
  let mut survivor = flag.wait();
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);

  assert!(Pin::new(&mut cancelled).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut survivor).poll(&mut cx).is_pending());
  drop(cancelled);

  flag.set();
  // Even after reset(), an already-woken waiter finishes instead of hanging.
  flag.reset();
  assert_eq!(Pin::new(&mut survivor).poll(&mut cx), Poll::Ready(()));

  // New wait after reset blocks until next set(), without spurious ready state.
  let mut wait_again = flag.wait();
  assert!(Pin::new(&mut wait_again).poll(&mut cx).is_pending());
  drop(wait_again);

  let fired = Rc::new(Cell::new(false));
  let fired_in = Rc::clone(&fired);
  let flag_set = flag.clone();
  let trigger = exec.spawn(async move {
    yield_now().await;
    assert!(!flag_set.hit());
    fired_in.set(true);
    flag_set.set();
  });
  exec.block_on(async {
    flag.wait().await;
    assert!(
      fired.get(),
      "wait must not resolve before post-reset set() fires"
    );
    trigger.await.expect("post-reset trigger task");
  });
  assert!(flag.hit());
}
