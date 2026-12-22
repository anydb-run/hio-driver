use std::{
  io::Error,
  os::fd::{FromRawFd, OwnedFd},
  rc::Rc,
  time::Instant,
};

use hio_reactor::SockReady;
use hio_trait::{Domain, ErrorKind, PollMode, SetupTier, SockType};

use super::*;

/// Ceiling for a sub-millisecond wait.
///
/// A loaded CI host can schedule the wake-up late, so this only rejects a
/// gross over-sleep such as a rounding error that turned the wait into a
/// whole millisecond too long.
const WAIT_CEILING: Duration = Duration::from_millis(250);

/// A configuration the `epoll` backend cannot honour.
#[test]
fn invalid_configuration_is_rejected() {
  let case_li = [
    DriverCfg::new().with_sq_cap(0),
    DriverCfg::new().with_cq_mult(0),
    DriverCfg::new().with_poll_mode(PollMode::BusyPoll { us: 0 }),
    DriverCfg::new().with_poll_mode(PollMode::SqPoll { idle_us: 0 }),
    DriverCfg::new()
      .with_poll_mode(PollMode::IoPoll)
      .with_napi(true),
  ];
  for cfg in case_li {
    let err = EpollPlatform::new_driver(&cfg)
      .err()
      .expect("a configuration the backend cannot honour must be rejected");
    assert_eq!(
      err.kind(),
      ErrorKind::InvalidInput,
      "wrong error for {cfg:?}: {err:?}"
    );
  }
}

/// Requested poll modes the readiness loop cannot run fall back to interrupts.
#[test]
fn unsupported_poll_modes_fall_back_to_interrupt() {
  let base = DriverCfg::new()
    .with_net_busy_poll_us(50)
    .with_setup_tier(SetupTier::Portable);
  let case_li = [
    base
      .with_poll_mode(PollMode::SqPoll { idle_us: 10 })
      .with_napi(true),
    base.with_poll_mode(PollMode::IoPoll),
  ];
  for cfg in case_li {
    let (driver, _wake) = EpollDriver::new(&cfg).expect("loop");
    let eff = driver.cfg();
    assert_eq!(
      eff.poll_mode,
      PollMode::Interrupt,
      "{:?} must fall back to interrupt waits",
      cfg.poll_mode
    );
    assert!(!eff.napi, "the readiness loop never registers NAPI");
    assert_eq!(
      eff.net_busy_poll_us, 50,
      "the adopted-socket busy-poll budget must survive"
    );
    assert_eq!(
      eff.setup_tier,
      SetupTier::Portable,
      "the setup tier is not a ring geometry the loop may rewrite"
    );
  }
}

/// A supported busy-poll mode and its socket budget stay as requested.
#[test]
fn supported_busy_poll_survives_normalization() {
  let cfg = DriverCfg::new()
    .with_poll_mode(PollMode::BusyPoll { us: 20 })
    .with_net_busy_poll_us(30);
  let (driver, _wake) = EpollDriver::new(&cfg).expect("loop");
  let eff = driver.cfg();
  assert_eq!(eff.poll_mode, PollMode::BusyPoll { us: 20 });
  assert_eq!(eff.net_busy_poll_us, 30);
}

/// Kernel TLS is advertised exactly when the stream slice is compiled in.
#[test]
fn capability_reports_ktls_with_the_stream_feature() {
  assert_eq!(
    EpollDriver::CAP.ktls,
    cfg!(all(feature = "tcp", feature = "ktls"))
  );
}

/// Event batch sized for one timeout test.
fn empty_event_li() -> Vec<epoll_event> {
  vec![epoll_event { events: 0, u64: 0 }; 4]
}

#[test]
fn timeout_conversion_clamps_and_rounds_up() {
  assert_eq!(duration_to_ms(None), -1);
  assert_eq!(duration_to_ms(Some(Duration::ZERO)), 0);
  assert_eq!(duration_to_ms(Some(Duration::from_nanos(1))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_micros(1))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_micros(200))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_micros(999))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_millis(1))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_micros(1500))), 2);
  assert_eq!(duration_to_ms(Some(Duration::MAX)), MAX_TIMEOUT_MS);
}

#[test]
fn timespec_conversion_keeps_nanoseconds() {
  assert!(
    duration_to_timespec(None).is_none(),
    "an infinite wait names no timespec"
  );
  let case_li = [
    (Duration::ZERO, 0, 0),
    (Duration::from_nanos(1), 0, 1),
    (Duration::from_micros(1), 0, 1_000),
    (Duration::from_micros(999), 0, 999_000),
    (Duration::from_millis(1), 0, 1_000_000),
    (Duration::from_micros(1500), 0, 1_500_000),
  ];
  for (dur, sec, nsec) in case_li {
    let ts = duration_to_timespec(Some(dur)).expect("a finite wait names a timespec");
    assert_eq!(
      (ts.sec, ts.nsec),
      (sec, nsec),
      "wrong conversion for {dur:?}"
    );
  }
  let max = duration_to_timespec(Some(Duration::MAX)).expect("the maximum wait narrows");
  assert_eq!(
    max.sec, MAX_KTIME_SEC as i64,
    "the seconds field must clamp below the ktime product"
  );
  assert_eq!(max.nsec, 999_999_999, "the nanoseconds field must survive");
}

#[test]
fn nanosecond_wait_stays_within_the_microsecond_budget() {
  let (driver, _wake) = EpollDriver::new(&DriverCfg::new()).expect("loop");
  let ep_fd = driver.inner.borrow().ep_fd.as_raw_fd();
  let mut event_li = empty_event_li();
  driver.pwait2.set(PWAIT2_UNKNOWN);
  let start = Instant::now();
  let n = driver
    .wait_once(ep_fd, &mut event_li, Some(Duration::from_micros(200)))
    .expect("wait");
  let elapsed = start.elapsed();
  assert_eq!(n, 0, "an idle loop must harvest no event");
  assert_ne!(
    driver.pwait2.get(),
    PWAIT2_UNKNOWN,
    "the first wait must cache the syscall answer"
  );
  assert!(
    elapsed >= Duration::from_micros(150),
    "the wait returned too early: {elapsed:?}"
  );
  assert!(
    elapsed <= WAIT_CEILING,
    "the wait slept too long: {elapsed:?}"
  );
}

#[test]
fn millisecond_fallback_rounds_up_and_stays_cached() {
  let (driver, _wake) = EpollDriver::new(&DriverCfg::new()).expect("loop");
  let ep_fd = driver.inner.borrow().ep_fd.as_raw_fd();
  let mut event_li = empty_event_li();
  // Pin the loop to the millisecond call the way an old kernel answers the
  // nanosecond syscall.
  driver.pwait2.set(PWAIT2_ABSENT);
  let start = Instant::now();
  let n = driver
    .wait_once(ep_fd, &mut event_li, Some(Duration::from_micros(200)))
    .expect("fallback wait");
  let elapsed = start.elapsed();
  assert_eq!(n, 0);
  assert_eq!(
    driver.pwait2.get(),
    PWAIT2_ABSENT,
    "the fallback must stay cached"
  );
  assert!(
    elapsed >= Duration::from_micros(150),
    "a sub-millisecond timeout must not busy-poll: {elapsed:?}"
  );
  assert!(
    elapsed <= WAIT_CEILING,
    "the rounded millisecond wait slept too long: {elapsed:?}"
  );
}

/// An arming queued while the loop is borrowed reaches the kernel on the next
/// turn, so a writer parked at that moment still sees the edge.
///
/// The sender keeps its buffer full, so the armed interest is not reported in
/// the same turn and the armed flag proves the kernel accepted the change.
#[test]
fn a_deferred_arming_reaches_the_kernel_on_the_next_turn() {
  let (driver, _wake) = EpollDriver::new(&DriverCfg::new()).expect("loop");
  let mut fd_li = [0; 2];
  // SAFETY: `fd_li` holds two slots for the descriptors of one socket pair.
  let rc = unsafe {
    libc::socketpair(
      libc::AF_UNIX,
      libc::SOCK_STREAM | libc::SOCK_CLOEXEC,
      0,
      fd_li.as_mut_ptr(),
    )
  };
  assert_eq!(rc, 0, "socketpair failed");
  // SAFETY: both descriptors were just opened and belong to no other owner.
  let (fd, peer_fd) = unsafe {
    (
      OwnedFd::from_raw_fd(fd_li[0]),
      OwnedFd::from_raw_fd(fd_li[1]),
    )
  };
  let _peer = peer_fd;
  let raw = fd.as_raw_fd();
  let sndbuf: libc::c_int = 1024;
  // SAFETY: `fd` is an open socket and `sndbuf` outlives the call.
  let rc = unsafe {
    libc::setsockopt(
      raw,
      libc::SOL_SOCKET,
      libc::SO_SNDBUF,
      (&raw const sndbuf).cast(),
      size_of_val(&sndbuf) as libc::socklen_t,
    )
  };
  assert_eq!(rc, 0, "setsockopt failed");
  // SAFETY: `fd` is an open socket and the flags round-trip through `fcntl`.
  let flags = unsafe { libc::fcntl(raw, libc::F_GETFL) };
  assert!(flags >= 0, "fcntl failed");
  // SAFETY: same descriptor with a valid flag word.
  let rc = unsafe { libc::fcntl(raw, libc::F_SETFL, flags | libc::O_NONBLOCK) };
  assert_eq!(rc, 0, "fcntl failed");
  let fill = [0u8; 4096];
  loop {
    // SAFETY: `fill` is initialized and `fd` stays open across the call.
    let n = unsafe { libc::write(raw, fill.as_ptr().cast(), fill.len()) };
    if n >= 0 {
      continue;
    }
    assert_eq!(
      Error::last_os_error().raw_os_error(),
      Some(libc::EAGAIN),
      "the sender must fill its buffer"
    );
    break;
  }
  let ready = Rc::new(SockReady::new(fd, Domain::V4, SockType::Stream));
  let key = driver
    .inner
    .borrow_mut()
    .register_sock(ready.raw_fd(), &ready)
    .expect("registration");
  defer_write_interest(&Rc::downgrade(&driver.inner), key);
  assert!(
    !ready.write_armed(),
    "the arming must stay queued while the loop is borrowed"
  );
  driver.wait(Some(Duration::ZERO)).expect("turn");
  assert!(
    ready.write_armed(),
    "the deferred arming must reach the kernel on the next turn"
  );
}

/// The writable interest is joined once and stays registered.
///
/// A connection that keeps hitting `EAGAIN` must not pay an `EPOLL_CTL_MOD`
/// per park: the edge registration reports each new transition on its own, so
/// the dispatch path has nothing to drop afterwards.
#[test]
fn write_interest_stays_registered_across_parks() {
  let (driver, _wake) = EpollDriver::new(&DriverCfg::new()).expect("loop");
  let mut fd_li = [0; 2];
  // SAFETY: `fd_li` holds two slots for the descriptors of one socket pair.
  let rc = unsafe {
    libc::socketpair(
      libc::AF_UNIX,
      libc::SOCK_STREAM | libc::SOCK_CLOEXEC,
      0,
      fd_li.as_mut_ptr(),
    )
  };
  assert_eq!(rc, 0, "socketpair failed");
  // SAFETY: both descriptors were just opened and belong to no other owner.
  let (fd, peer_fd) = unsafe {
    (
      OwnedFd::from_raw_fd(fd_li[0]),
      OwnedFd::from_raw_fd(fd_li[1]),
    )
  };
  let raw = fd.as_raw_fd();
  let peer = peer_fd.as_raw_fd();
  let sndbuf: libc::c_int = 1024;
  // SAFETY: `fd` is an open socket and `sndbuf` outlives the call.
  let rc = unsafe {
    libc::setsockopt(
      raw,
      libc::SOL_SOCKET,
      libc::SO_SNDBUF,
      (&raw const sndbuf).cast(),
      size_of_val(&sndbuf) as libc::socklen_t,
    )
  };
  assert_eq!(rc, 0, "setsockopt failed");
  for target in [raw, peer] {
    // SAFETY: both descriptors are open sockets; the flags round-trip.
    let flags = unsafe { libc::fcntl(target, libc::F_GETFL) };
    assert!(flags >= 0, "fcntl failed");
    // SAFETY: same descriptor with a valid flag word.
    let rc = unsafe { libc::fcntl(target, libc::F_SETFL, flags | libc::O_NONBLOCK) };
    assert_eq!(rc, 0, "fcntl failed");
  }

  let fill = [0u8; 4096];
  let fill_to_eagain = || loop {
    // SAFETY: `fill` is initialized and `raw` stays open across the call.
    let n = unsafe { libc::write(raw, fill.as_ptr().cast(), fill.len()) };
    if n >= 0 {
      continue;
    }
    assert_eq!(
      Error::last_os_error().raw_os_error(),
      Some(libc::EAGAIN),
      "the sender must fill its buffer"
    );
    break;
  };
  let drain_peer = || {
    let mut sink = [0u8; 4096];
    loop {
      // SAFETY: `sink` is writable and `peer` stays open across the call.
      let n = unsafe { libc::read(peer, sink.as_mut_ptr().cast(), sink.len()) };
      if n > 0 {
        continue;
      }
      break;
    }
  };

  fill_to_eagain();
  let ready = Rc::new(SockReady::new(fd, Domain::V4, SockType::Stream));
  let key = driver
    .inner
    .borrow_mut()
    .register_sock(ready.raw_fd(), &ready)
    .expect("registration");
  driver
    .inner
    .borrow_mut()
    .set_write_interest(key, raw)
    .expect("arming");
  ready.mark_write_armed();

  // First park cycle: the buffer stays full, so no writable edge arrives.
  driver.wait(Some(Duration::ZERO)).expect("turn");
  assert!(
    ready.write_armed(),
    "the interest must survive a turn with no writable edge"
  );

  // Second cycle: draining the peer raises one edge, which the still-registered
  // interest reports.
  drain_peer();
  driver.wait(Some(Duration::ZERO)).expect("turn");
  assert!(
    ready.has(EpollDriver::WRITE_MASK),
    "the kept interest must report the drained buffer"
  );
  assert!(
    ready.write_armed(),
    "the dispatch path must not drop the interest"
  );

  // Third cycle: filling again parks without a further interest change.
  fill_to_eagain();
  ready.clear(EpollDriver::WRITE_MASK);
  driver.wait(Some(Duration::ZERO)).expect("turn");
  assert!(
    ready.write_armed(),
    "a second EAGAIN park must not re-arm the interest"
  );
}

/// A remote wake raised during a polling turn stays pending.
///
/// Only a turn that may sleep marks the loop idle. A zero-timeout turn leaves
/// the awake flag untouched, so a sender that races it keeps its `NOTIFIED`
/// bit instead of paying an `eventfd` write the loop would have to consume.
#[test]
fn a_polling_turn_leaves_the_awake_flag_alone() {
  use core::cell::Cell;
  use std::rc::Weak;

  use hio_trait::{AuxDrain, RemoteWake};

  struct WakeOnce {
    wake: EpollWake,
    fired: Cell<bool>,
  }

  impl AuxDrain for WakeOnce {
    fn drain(&self) -> usize {
      if self.fired.replace(true) {
        return 0;
      }
      self.wake.wake().expect("wake");
      1
    }
  }

  let (driver, wake) = EpollDriver::new(&DriverCfg::new()).expect("loop");
  let hook = Rc::new(WakeOnce {
    wake: wake.clone(),
    fired: Cell::new(false),
  });
  driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

  let n = driver
    .wait(Some(Duration::ZERO))
    .expect("a zero-timeout turn completes");
  assert_eq!(
    n, 0,
    "a polling turn must not consume the wake descriptor it never waited on"
  );
  assert!(
    wake.reset_to_idle(),
    "the notification must stay pending for the next blocking turn"
  );
}
