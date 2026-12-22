use std::{
  cell::Cell,
  ffi::c_void,
  fs::File,
  os::fd::{AsRawFd, FromRawFd, IntoRawFd, OwnedFd},
  pin::Pin,
  ptr,
  rc::Weak,
  task::{Context, Poll, Waker},
};

use hio_slab::{GenSlab, Slab};
use hio_trait::{Domain, DriverCfg, SockType};
use libc::EINVAL;

use super::*;
use crate::{
  UringDriver,
  multishot::apply_multishot_completion,
  uring::{
    DriverInner, MultiApply,
    abi::{Cqe, IORING_CQE_F_MORE},
    inner::FdEntry,
  },
  waiter::MultiWaker,
};

/// Inline caller of a waker list.
fn inline_token(li: &MultiWaker) -> Option<u64> {
  li.first.as_ref().map(|(token, _)| *token)
}

/// Parked callers of a waker list.
fn parked_cnt(li: &MultiWaker) -> usize {
  usize::from(li.first.is_some()) + li.rest_li.len()
}

/// Descriptor the entry owns without ever reaching the kernel.
fn probe_fd() -> OwnedFd {
  File::open("/dev/null")
    .expect("the tests need /dev/null")
    .into()
}

/// Descriptor handed to a fake completion, which takes ownership of it.
fn landed_fd() -> i32 {
  File::open("/dev/null")
    .expect("the tests need /dev/null")
    .into_raw_fd()
}

/// Armed entry over one stand-in descriptor.
fn armed_entry() -> MultiAccept {
  MultiAccept {
    state: MultiShotState {
      fd: Some(SharedFd::from_test_fd(probe_fd())),
      fixed_idx: None,
      waker: MultiWaker::new(),
      armed: true,
      retired: false,
      cancelling: false,
      closing: false,
      terminal: None,
    },
    id: None,
    ready_li: VecDeque::new(),
  }
}

/// A continuing completion queues its connection and keeps the entry armed.
#[test]
fn connection_keeps_the_entry_armed() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<AcceptPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut cancel_li,
      multi_off: None,
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: landed_fd(),
      flag: IORING_CQE_F_MORE
    },
  ));
  let entry = slab.get(key).unwrap();
  assert!(entry.state.armed, "a continuing entry stays armed");
  assert_eq!(entry.ready_li.len(), 1, "the connection was queued");
  assert!(cancel_li.is_empty(), "a healthy entry is never cancelled");
}

/// A kernel without multishot retires the entry and wakes every caller.
#[test]
fn rejected_multishot_wakes_every_parked_caller() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  {
    let entry = slab.get_mut(key).unwrap();
    entry.state.waker.park(0, &Waker::noop().clone());
    entry.state.waker.park(1, &Waker::noop().clone());
  }
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<AcceptPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut Vec::new(),
      cancel_li: &mut Vec::new(),
      multi_off: None,
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: -EINVAL,
      flag: 0
    },
  ));
  let entry = slab.get(key).unwrap();
  assert!(entry.state.retired, "a rejected form retires the entry");
  assert!(!entry.state.armed);
  assert_eq!(waker_li.len(), 2, "every parked caller must observe it");
  assert!(!entry.wants_arm(), "a retired entry never re-arms");
}

/// A full queue pauses the entry so accepted descriptors stay bounded.
#[test]
fn a_full_queue_pauses_the_entry() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  for _ in 0..MULTI_READY_MAX {
    assert!(apply_multishot_completion::<AcceptPump>(
      &mut slab,
      &mut Slab::new(),
      MultiApply {
        need_arm_li: &mut need_arm_li,
        cancel_li: &mut cancel_li,
        multi_off: None,
        waker_li: &mut waker_li,
      },
      Cqe {
        user_data: tag,
        res: landed_fd(),
        flag: IORING_CQE_F_MORE
      },
    ));
  }
  let entry = slab.get(key).unwrap();
  assert_eq!(entry.ready_li.len(), MULTI_READY_MAX);
  assert!(
    entry.state.armed,
    "the entry stays armed until its cancel ends"
  );
  assert!(entry.state.cancelling, "the entry asks for its cancel");
  assert_eq!(cancel_li, vec![tag]);
  assert!(!entry.wants_arm(), "a paused entry stays unarmed");
}

/// Completion identifiers stay inside the accept range and stay distinct.
#[test]
fn accept_identifier_never_folds_together() {
  let mut slab = GenSlab::new();
  let first = slab.insert(armed_entry());
  let second = slab.insert(armed_entry());
  let first_tag = accept_udata(first).expect("accept identifier");
  let second_tag = accept_udata(second).expect("accept identifier");
  assert_eq!(accept_key(first_tag), first);
  assert_eq!(accept_key(second_tag), second);
  assert_ne!(first_tag, second_tag, "two counters must not share an id");
  assert!((UDATA_ACCEPT_BASE..=UDATA_ACCEPT_MAX).contains(&second_tag));
}

/// A terminal success clears the pause a racing cancel left behind.
#[test]
fn a_terminal_success_clears_the_cancel_pause() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  {
    let entry = slab.get_mut(key).unwrap();
    entry.state.armed = false;
    entry.state.cancelling = true;
    entry.state.waker.park(0, &Waker::noop().clone());
  }
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<AcceptPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut Vec::new(),
      multi_off: None,
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: landed_fd(),
      flag: 0
    },
  ));
  let entry = slab.get(key).unwrap();
  assert_eq!(entry.ready_li.len(), 1, "the connection was queued");
  assert!(
    !entry.state.cancelling,
    "a terminal success ends the pause it raced"
  );
  assert!(!entry.state.armed);
  assert!(entry.wants_arm(), "the entry can arm again");
  assert_eq!(
    waker_li.len(),
    1,
    "the parked caller observes the connection"
  );
}

/// Two waiters that share one waker each keep their own slot on drop.
#[test]
fn dropping_one_waiter_keeps_the_other_waker() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    // A sandbox without `io_uring` cannot build the entry under test.
    return;
  };
  let mut sock = driver.adopt_owned(probe_fd(), Domain::V4, SockType::Stream);
  let fd = sock
    .detach_fd_shared()
    .expect("the adopted socket owns a slot");
  let cache = Cell::new(0);
  let mut first = MultiAcceptWait::new(&driver.inner, fd.clone(), None, (), &cache);
  let mut second = MultiAcceptWait::new(&driver.inner, fd.clone(), None, (), &cache);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  assert!(Pin::new(&mut first).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut second).poll(&mut cx).is_pending());
  {
    let inner = driver.inner.borrow();
    let entry = inner
      .accept_slab
      .iter()
      .find_map(|(_, entry)| {
        entry
          .state
          .fd
          .as_ref()
          .is_some_and(|cur| cur.eq_slot(fd.slot()))
          .then_some(entry)
      })
      .expect("both waiters joined one entry");
    assert_eq!(
      parked_cnt(&entry.state.waker),
      2,
      "each waiter keeps its own waker"
    );
    assert_eq!(first.parked, Some(0));
    assert_eq!(second.parked, Some(1));
    assert_eq!(inline_token(&entry.state.waker), Some(0));
  }
  drop(first);
  {
    let inner = driver.inner.borrow();
    let entry = inner
      .accept_slab
      .iter()
      .find_map(|(_, entry)| {
        entry
          .state
          .fd
          .as_ref()
          .is_some_and(|cur| cur.eq_slot(fd.slot()))
          .then_some(entry)
      })
      .expect("the entry survives one waiter");
    assert_eq!(
      parked_cnt(&entry.state.waker),
      1,
      "only the dropped waiter leaves"
    );
    assert_eq!(
      inline_token(&entry.state.waker),
      Some(1),
      "the survivor is kept"
    );
  }
  drop(second);
}

/// Our own backpressure cancel ends the entry without retiring it.
#[test]
fn a_backpressure_cancel_keeps_the_entry_usable() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  {
    let entry = slab.get_mut(key).unwrap();
    entry.state.armed = false;
    entry.state.cancelling = true;
  }
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<AcceptPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut Vec::new(),
      multi_off: None,
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: -libc::ECANCELED,
      flag: 0
    },
  ));
  let entry = slab.get(key).unwrap();
  assert!(
    !entry.state.retired,
    "the listener is still multishot capable"
  );
  assert!(!entry.state.cancelling);
  assert!(entry.wants_arm(), "a drained entry re-arms");
}

/// A completion whose entry vanished with a close must not leak its socket.
#[test]
fn an_orphaned_completion_closes_its_descriptor() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let mut pipe_fd = [-1_i32; 2];
  // SAFETY: `pipe_fd` is a valid two-element output buffer for `pipe2`.
  let pipe_rc = unsafe { libc::pipe2(pipe_fd.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) };
  assert_eq!(pipe_rc, 0, "pipe2 must open a test pipe");
  // SAFETY: `pipe2` returned two fresh file descriptors we own exclusively.
  let read_fd = unsafe { OwnedFd::from_raw_fd(pipe_fd[0]) };
  let raw = pipe_fd[1];
  let mut waker_li = Vec::new();
  assert!(!apply_multishot_completion::<AcceptPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut Vec::new(),
      cancel_li: &mut Vec::new(),
      multi_off: None,
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: accept_udata(key).expect("accept identifier") ^ 1,
      res: raw,
      flag: 0,
    },
  ));
  let mut byte = 0_u8;
  // Reading from the private read end returns EOF (`0`) once `raw` is closed,
  // which avoids racing parallel test threads on numeric FD reuse.
  // SAFETY: `read_fd` is open and `byte` is a 1-byte writable stack slot.
  let read_res = unsafe {
    libc::read(
      read_fd.as_raw_fd(),
      ptr::from_mut(&mut byte).cast::<c_void>(),
      1,
    )
  };
  assert_eq!(
    read_res, 0,
    "a landed descriptor without an owner must close"
  );
}

/// A `dup`ed descriptor shares the socket identity a handover relies on.
#[test]
fn duplicate_descriptor_matches_the_socket_identity() {
  let mut sv = [0; 2];
  assert_eq!(
    // SAFETY: `sv` holds two slots and the call initializes them on success.
    unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, sv.as_mut_ptr()) },
    0
  );
  // SAFETY: the successful call above handed this test both descriptors.
  let (a, b) = unsafe { (OwnedFd::from_raw_fd(sv[0]), OwnedFd::from_raw_fd(sv[1])) };
  let mut sv2 = [0; 2];
  assert_eq!(
    // SAFETY: same contract as the first pair.
    unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, sv2.as_mut_ptr()) },
    0
  );
  // SAFETY: the successful call above handed this test both descriptors.
  let (c, _d) = unsafe { (OwnedFd::from_raw_fd(sv2[0]), OwnedFd::from_raw_fd(sv2[1])) };
  // SAFETY: `a` is live for this call.
  let a2 = unsafe { libc::dup(a.as_raw_fd()) };
  assert!(a2 >= 0, "dup must succeed");
  // SAFETY: `dup` returned a fresh descriptor this test owns.
  let a2 = unsafe { OwnedFd::from_raw_fd(a2) };
  let id = socket_id(a.as_raw_fd()).expect("fstat reports the socket");
  assert_eq!(
    id,
    socket_id(a2.as_raw_fd()).expect("dup shares the identity")
  );
  assert_ne!(
    id,
    socket_id(c.as_raw_fd()).expect("a distinct socket has its own identity")
  );
  // The socketpair peer is a different socket, so it must not match either.
  assert_ne!(id, socket_id(b.as_raw_fd()).expect("peer socket identity"));
}

/// A generation at the cap wraps to one, keeping every identifier encodable.
#[test]
fn generation_cap_wraps_inside_the_identifier() {
  let mut slab: GenSlab<MultiAccept> = GenSlab::with_gen_max(1, ACCEPT_GEN_MAX);
  let mut key = slab.insert(armed_entry());
  for _ in 0..ACCEPT_GEN_MAX {
    drop(slab.remove(key).expect("live entry"));
    key = slab.insert(armed_entry());
  }
  assert_eq!(key.r#gen, 1, "the cap wraps back to the first generation");
  let tag = accept_udata(key).expect("a wrapped key still fits the identifier");
  assert_eq!(accept_key(tag), key, "the identifier round-trips");
}

/// A real error inside a cancel window retires instead of clearing the pause.
#[test]
fn a_foreign_error_inside_the_cancel_window_retires() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = accept_udata(key).expect("accept identifier");
  {
    let entry = slab.get_mut(key).unwrap();
    entry.state.armed = false;
    entry.state.cancelling = true;
  }
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<AcceptPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut Vec::new(),
      multi_off: None,
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: -libc::EBADF,
      flag: 0
    },
  ));
  assert!(
    slab.get(key).is_none(),
    "a foreign error releases a retired entry with no caller"
  );
}

/// A retired entry with no caller leaves the slab at once.
#[test]
fn a_retired_entry_leaves_the_slab_without_a_caller() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<AcceptPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut Vec::new(),
      cancel_li: &mut Vec::new(),
      multi_off: None,
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: accept_udata(key).expect("accept identifier"),
      res: -EINVAL,
      flag: 0
    },
  ));
  assert!(
    slab.get(key).is_none(),
    "a retired entry that reaches no caller releases its slot"
  );
}

/// A rejected accept form is remembered on the loop, so later callers skip the
/// probe submission and go straight to the single-shot accept.
#[test]
fn a_rejected_form_skips_the_next_probe_submission() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    // A sandbox without `io_uring` cannot build the loop under test.
    return;
  };
  let mut inner = driver.inner.borrow_mut();
  {
    let DriverInner {
      accept_slab,
      fd_slab,
      accept_need_arm_li,
      cancel_li,
      accept_multi_off,
      ..
    } = &mut *inner;
    let key = accept_slab.insert(armed_entry());
    let tag = accept_udata(key).expect("accept identifier");
    let mut waker_li = Vec::new();
    assert!(apply_multishot_completion::<AcceptPump>(
      accept_slab,
      fd_slab,
      MultiApply {
        need_arm_li: accept_need_arm_li,
        cancel_li,
        multi_off: Some(accept_multi_off),
        waker_li: &mut waker_li,
      },
      Cqe {
        user_data: tag,
        res: -EINVAL,
        flag: 0
      },
    ));
  }
  assert!(
    inner.accept_multi_off,
    "the completion retires the form for the loop"
  );
  assert!(
    AcceptPump::form_off(&inner),
    "every later accept skips the form"
  );
  let arm_before = inner.accept_need_arm_li.len();
  drop(inner);

  let cache = Cell::new(0);
  let mut wait = MultiAcceptWait::new(
    &driver.inner,
    SharedFd::from_test_fd(probe_fd()),
    None,
    (),
    &cache,
  );
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  assert!(matches!(
    Pin::new(&mut wait).poll(&mut cx),
    Poll::Ready(MultiAcceptOutcome::Unsupported)
  ));
  drop(wait);
  let inner = driver.inner.borrow();
  assert_eq!(
    inner.accept_need_arm_li.len(),
    arm_before,
    "the retired form queues no new probe submission"
  );
  assert!(
    inner.accept_slab.iter().next().is_none(),
    "the retired form opens no new entry"
  );
}

/// Descriptor of one fresh Unix stream socket.
fn socket_fd() -> OwnedFd {
  // SAFETY: a socket call with a valid domain and type returns a fresh fd.
  let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
  assert!(fd >= 0, "socket must open");
  // SAFETY: the successful call above handed this test the descriptor.
  unsafe { OwnedFd::from_raw_fd(fd) }
}

/// A second descriptor of the same socket, as a handover creates.
fn dup_fd(fd: &OwnedFd) -> OwnedFd {
  // SAFETY: `fd` is live for this call and `dup` returns a fresh descriptor.
  let dup = unsafe { libc::dup(fd.as_raw_fd()) };
  assert!(dup >= 0, "dup must succeed");
  // SAFETY: `dup` returned a descriptor this test owns.
  unsafe { OwnedFd::from_raw_fd(dup) }
}

/// Handle naming `slot` without owning a reference.
fn test_fd(slot: u32) -> SharedFd {
  SharedFd::new_retained(Weak::new(), slot, -1)
}

/// Installs one driver-owned accept entry bound to `sock`'s slot.
fn driver_accept_entry(
  driver: &UringDriver,
  sock: OwnedFd,
  id: (u64, u64),
  armed: bool,
) -> (u32, ReadyKey) {
  let mut inner = driver.inner.borrow_mut();
  let slot = inner.fd_slab.insert(FdEntry::for_test(sock, 2, 0));
  let mut entry = armed_entry();
  entry.state.armed = armed;
  entry.state.fd = Some(test_fd(slot));
  entry.id = Some(id);
  let key = inner.accept_slab.insert(entry);
  inner.set_fd_multi(slot, accept_udata(key).expect("accept identifier"));
  (slot, key)
}

/// A handover retires the old consumer; its woken caller must observe
/// `Unsupported` and only prune the entry after it leaves.
#[test]
fn a_handover_wakes_the_old_caller_with_unsupported() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let sock = socket_fd();
  let dup = dup_fd(&sock);
  let id = socket_id(sock.as_raw_fd()).expect("fstat reports the socket");
  let (slot, key) = driver_accept_entry(&driver, sock, id, false);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut wait = MultiAcceptWait::new(&driver.inner, test_fd(slot), None, (), &cache);
  assert!(
    Pin::new(&mut wait).poll(&mut cx).is_pending(),
    "the caller parks on the old entry"
  );
  let woken = {
    let mut inner = driver.inner.borrow_mut();
    open_multi_accept(&mut inner, SharedFd::from_test_fd(dup), None)
      .expect_err("a dup listener replaces the old consumer")
  };
  assert_eq!(woken.len(), 1, "the parked caller is woken");
  {
    let inner = driver.inner.borrow();
    assert!(
      inner.accept_slab.get(key).is_some(),
      "a woken caller keeps its entry alive until it polls"
    );
  }
  assert!(matches!(
    Pin::new(&mut wait).poll(&mut cx),
    Poll::Ready(MultiAcceptOutcome::Unsupported)
  ));
  drop(wait);
  let inner = driver.inner.borrow();
  assert!(
    inner.accept_slab.is_empty(),
    "the last caller prunes the retired entry"
  );
  assert_eq!(
    inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0),
    "the pruned entry clears the slot tag"
  );
}

/// An armed handover retires through the cancel's completion, and the caller
/// that polls afterwards still observes `Unsupported`.
#[test]
fn an_armed_handover_reports_unsupported_after_cancel() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let sock = socket_fd();
  let dup = dup_fd(&sock);
  let id = socket_id(sock.as_raw_fd()).expect("fstat reports the socket");
  let (slot, key) = driver_accept_entry(&driver, sock, id, true);
  let tag = accept_udata(key).expect("accept identifier");
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut wait = MultiAcceptWait::new(&driver.inner, test_fd(slot), None, (), &cache);
  assert!(Pin::new(&mut wait).poll(&mut cx).is_pending());
  {
    let mut inner = driver.inner.borrow_mut();
    let woken = open_multi_accept(&mut inner, SharedFd::from_test_fd(dup), None)
      .expect_err("a dup listener replaces the old consumer");
    assert_eq!(woken.len(), 1, "the parked caller is woken");
    assert_eq!(
      inner.cancel_li,
      vec![tag],
      "the armed entry asks for a cancel"
    );
  }
  {
    let mut inner = driver.inner.borrow_mut();
    let DriverInner {
      accept_slab,
      fd_slab,
      ..
    } = &mut *inner;
    let mut waker_li = Vec::new();
    assert!(apply_multishot_completion::<AcceptPump>(
      accept_slab,
      fd_slab,
      MultiApply {
        need_arm_li: &mut Vec::new(),
        cancel_li: &mut Vec::new(),
        multi_off: None,
        waker_li: &mut waker_li,
      },
      Cqe {
        user_data: tag,
        res: -libc::ECANCELED,
        flag: 0,
      },
    ));
    assert!(
      accept_slab.get(key).is_some(),
      "the cancel completion keeps the entry for its parked caller"
    );
  }
  assert!(matches!(
    Pin::new(&mut wait).poll(&mut cx),
    Poll::Ready(MultiAcceptOutcome::Unsupported)
  ));
  drop(wait);
  let inner = driver.inner.borrow();
  assert!(inner.accept_slab.is_empty());
  assert_eq!(
    inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0)
  );
}
