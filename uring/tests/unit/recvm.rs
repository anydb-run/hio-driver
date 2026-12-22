use std::{
  cell::Cell,
  fs::File,
  os::fd::OwnedFd,
  pin::Pin,
  rc::Weak,
  task::{Context, Poll, Waker},
};

use hio_slab::{GenSlab, IN_FLIGHT_GEN_MAX, Slab};
use hio_trait::DriverCfg;

use super::*;
// The datagram module exists only with `udp`, while this test module is
// mounted only with `tcp`, so the pair equals `tcp + udp`.
#[cfg(feature = "udp")]
use crate::udp::recvmsg::{recvmsg_key_of, recvmsg_udata};
use crate::{
  UringDriver,
  accept::{accept_key_of, accept_udata},
  bufring::PbufRing,
  multishot::{MultiApply, apply_multishot_completion, decode_cqe},
  uring::{
    abi::{Cqe, IORING_CQE_BUFFER_SHIFT, IORING_CQE_F_BUFFER, IORING_CQE_F_MORE},
    inner::FdEntry,
  },
};

/// A key at the in-flight generation cap stays inside the receive range.
#[test]
fn a_key_at_the_generation_cap_stays_in_the_receive_range() {
  let key = ReadyKey::new(u32::MAX, IN_FLIGHT_GEN_MAX);
  let tag = recv_udata(key);
  assert!(tag <= UDATA_RECV_MAX);
  assert_eq!(recv_key_of(tag), Some(key));
}

/// Descriptor the entry owns without ever reaching the kernel.
fn probe_fd() -> OwnedFd {
  File::open("/dev/null")
    .expect("the tests need /dev/null")
    .into()
}

/// Handle naming `slot` without owning a reference.
///
/// The descriptor table holds the only reference, and a handle with no driver
/// releases nothing when it drops, so the poll joins the entry by slot alone.
fn test_fd(slot: u32) -> SharedFd {
  SharedFd::new_retained(Weak::new(), slot, -1)
}

/// Armed entry over one stand-in descriptor and an inert ring.
fn armed_entry() -> MultiRecv {
  let mut state = MultiShotState::new(SharedFd::from_test_fd(probe_fd()), None);
  state.armed = true;
  MultiRecv {
    state,
    pbuf: PbufRing::inert(),
    ready_li: VecDeque::new(),
    eof: false,
    detaching: false,
  }
}

/// Unarmed entry over one stand-in descriptor and an inert ring.
fn unarmed_entry() -> MultiRecv {
  let mut entry = armed_entry();
  entry.state.armed = false;
  entry
}

/// Runs the close path with a decoder of another pump before the owner's.
///
/// The first call must reject the tag without clearing it, so the second still
/// finds the entry and retires it. A tag cleared too early strands the entry
/// armed with its descriptor reference.
fn drop_with_other_pump_first(
  tag_of: impl Fn(ReadyKey) -> u64,
  other: impl Fn(u64) -> Option<ReadyKey>,
  owner: impl Fn(u64) -> Option<ReadyKey>,
) {
  let mut slab = GenSlab::new();
  let key = slab.insert(unarmed_entry());
  let tag = tag_of(key);
  let mut fd_slab = Slab::new();
  let slot = fd_slab.insert(FdEntry::for_test(probe_fd(), 1, tag));
  let mut cancel_li = Vec::new();
  drop_entry(&mut slab, &mut fd_slab, &mut cancel_li, slot, other, |_| 0);
  assert_eq!(
    fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(tag),
    "a decoder of another pump keeps the tag for its owner"
  );
  assert_eq!(slab.len(), 1, "the foreign close retires nothing");
  drop_entry(&mut slab, &mut fd_slab, &mut cancel_li, slot, owner, |_| 0);
  assert_eq!(
    fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0),
    "the owning close clears the tag"
  );
  assert!(slab.is_empty(), "the owning close retires the entry");
}

/// A listener's close runs before a connection's and must not drop its tag.
#[test]
fn a_receive_tag_survives_the_accept_close() {
  drop_with_other_pump_first(recv_udata, accept_key_of, recv_key_of);
}

/// The reverse order keeps an accept tag until the accept close runs.
#[test]
fn an_accept_tag_survives_the_receive_close() {
  drop_with_other_pump_first(
    |key| accept_udata(key).expect("a fresh key fits the accept range"),
    recv_key_of,
    accept_key_of,
  );
}

/// A datagram entry's tag survives the accept close of a sibling listener.
#[cfg(feature = "udp")]
#[test]
fn a_recvmsg_tag_survives_the_accept_close() {
  drop_with_other_pump_first(recvmsg_udata, accept_key_of, recvmsg_key_of);
}

/// A datagram close leaves an accept tag for the listener's own close.
#[cfg(feature = "udp")]
#[test]
fn an_accept_tag_survives_the_recvmsg_close() {
  drop_with_other_pump_first(
    |key| accept_udata(key).expect("a fresh key fits the accept range"),
    recvmsg_key_of,
    accept_key_of,
  );
}

/// A plain completion selects no block and ends the entry.
#[test]
fn a_plain_completion_selects_no_block() {
  let cqe = decode_cqe(0);
  assert!(!cqe.more);
  assert_eq!(cqe.bid, None);
}

/// A continuing completion keeps the entry armed.
#[test]
fn a_continuing_completion_reports_more() {
  assert!(decode_cqe(IORING_CQE_F_MORE).more);
}

/// The buffer bit owns the upper half of the flags.
#[test]
fn a_selected_block_reports_its_identifier() {
  let flag = IORING_CQE_F_BUFFER | (7 << IORING_CQE_BUFFER_SHIFT);
  let cqe = decode_cqe(flag);
  assert_eq!(cqe.bid, Some(7));
  assert!(!cqe.more);
}

/// A multishot receive that selected a block reports both bits at once.
#[test]
fn a_multishot_block_reports_both() {
  let flag = IORING_CQE_F_MORE | IORING_CQE_F_BUFFER | (0x1234 << IORING_CQE_BUFFER_SHIFT);
  let cqe = decode_cqe(flag);
  assert!(cqe.more);
  assert_eq!(cqe.bid, Some(0x1234));
}

/// A full queue keeps the entry armed until the kernel confirms the cancel.
#[test]
fn a_full_queue_stays_armed_until_the_cancel_completes() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = recv_udata(key);
  slab
    .get_mut(key)
    .unwrap()
    .ready_li
    .extend((0..MULTI_READY_MAX).map(|_| RecvItem::Unsupported));
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  let data_flag = IORING_CQE_F_MORE | IORING_CQE_F_BUFFER;
  assert!(apply_multishot_completion::<RecvPump>(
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
      res: 4,
      flag: data_flag
    },
  ));
  assert_eq!(cancel_li, vec![tag], "a full queue asks the kernel to stop");
  let entry = slab.get(key).unwrap();
  assert!(
    entry.state.armed,
    "the kernel still owns the entry and its blocks"
  );
  assert!(entry.state.cancelling);
  // Completions already selected before the cancel arrived must neither arm
  // a second cancel nor clear the bookkeeping early.
  assert!(apply_multishot_completion::<RecvPump>(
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
      res: 4,
      flag: data_flag
    },
  ));
  assert_eq!(cancel_li, vec![tag], "one cancel covers the entry");
  assert!(slab.get(key).unwrap().armed());
  // The cancel's own completion is the only one allowed to disarm it.
  assert!(apply_multishot_completion::<RecvPump>(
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
      res: -libc::ECANCELED,
      flag: 0
    },
  ));
  assert_eq!(slab.len(), 1, "a paused entry stays for its callers");
  let entry = slab.get(key).unwrap();
  assert!(!entry.state.armed, "the last completion disarms it");
  assert!(!entry.state.cancelling);
}

/// A closing entry stays listed while the kernel still owes completions.
#[test]
fn a_closing_entry_leaves_only_after_its_last_completion() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = recv_udata(key);
  {
    let entry = slab.get_mut(key).unwrap();
    entry.state.closing = true;
    entry.state.fd = None;
  }
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<RecvPump>(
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
      res: 4,
      flag: IORING_CQE_F_MORE | IORING_CQE_F_BUFFER
    },
  ));
  assert_eq!(slab.len(), 1, "an armed close waits in the list");
  assert!(
    slab.get(key).unwrap().armed(),
    "a continuing completion leaves it armed"
  );
  assert!(apply_multishot_completion::<RecvPump>(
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
      res: 0,
      flag: 0
    },
  ));
  assert!(slab.is_empty(), "the last completion retires it");
}

/// A peer reset ends one socket without retiring the multishot form.
#[test]
fn a_connection_reset_leaves_the_multishot_form_alone() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = recv_udata(key);
  slab
    .get_mut(key)
    .unwrap()
    .state
    .waker
    .park(0, &Waker::noop().clone());
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<RecvPump>(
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
      res: -libc::ECONNRESET,
      flag: 0
    },
  ));
  assert_eq!(waker_li.len(), 1, "the parked caller observes the failure");
  let entry = slab.get(key).unwrap();
  assert!(
    entry.ready_li.is_empty(),
    "the error stays in the state instead of pinning the entry"
  );
  assert!(
    matches!(entry.idle_item(), Some(RecvItem::Err(_))),
    "the woken caller takes the error through the idle outcome"
  );
  assert!(
    !matches!(entry.idle_item(), Some(RecvItem::Unsupported)),
    "a per-socket error never reports the form as unsupported"
  );
  assert!(
    !entry.state.retired,
    "the form stays available for other sockets"
  );
  assert_eq!(entry.state.terminal, Some(libc::ECONNRESET));
  assert!(!entry.state.armed, "the kernel ended this socket's entry");
}

/// The identifier range stays above every other completion tag.
#[test]
fn receive_identifier_stays_inside_the_range() {
  let slab = {
    let mut slab = GenSlab::new();
    let _ = slab.insert(armed_entry());
    slab
  };
  let key = slab.iter().next().map(|(key, _)| key).unwrap();
  let tag = recv_udata(key);
  assert!((UDATA_RECV_BASE..=UDATA_RECV_MAX).contains(&tag));
  assert_eq!(recv_key(tag), key);
}

/// Data without a selected block retires the entry and cancels its request
/// before the caller falls back to the single-shot receive.
#[test]
fn a_completion_without_a_block_retires_and_cancels() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = recv_udata(key);
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<RecvPump>(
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
      res: 8,
      flag: IORING_CQE_F_MORE,
    },
  ));
  let entry = slab.get(key).expect("the retired entry awaits its cancel");
  assert!(entry.state.retired);
  assert!(entry.state.armed);
  assert!(entry.state.cancelling);
  assert_eq!(cancel_li, vec![tag]);
  assert!(
    entry.ready_li.is_empty(),
    "the fallback stays in the state instead of pinning the entry"
  );
  assert!(matches!(entry.idle_item(), Some(RecvItem::Unsupported)));

  assert!(apply_multishot_completion::<RecvPump>(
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
      res: -libc::ECANCELED,
      flag: 0,
    },
  ));
  assert!(
    slab.get(key).is_none(),
    "the cancelled entry is pruned once the cancel completes"
  );
}

/// A drained ring retires the entry for every parked caller instead of pausing
/// it for one of them to consume, so no caller can re-arm it over a fallback.
#[test]
fn an_empty_ring_retires_for_every_parked_caller() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = recv_udata(key);
  let waker = Waker::noop().clone();
  {
    let entry = slab.get_mut(key).unwrap();
    entry.parked_waker().park(0, &waker);
    entry.parked_waker().park(1, &waker);
  }
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<RecvPump>(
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
      res: -libc::ENOBUFS,
      flag: 0,
    },
  ));
  assert_eq!(waker_li.len(), 2, "every parked caller wakes");
  let entry = slab
    .get(key)
    .expect("the retired entry stays for its callers");
  assert!(entry.state.retired);
  assert!(
    entry.ready_li.is_empty(),
    "the retirement stays in the state instead of pinning the entry"
  );
  assert!(!entry.arm_wanted());
  assert!(matches!(
    entry.idle(),
    Some(MultiRecvOutcome::Item(RecvItem::Unsupported))
  ));
}

/// Both callers parked on a drained ring read the same terminal retirement,
/// neither re-arms the entry and the last one prunes it.
#[test]
fn both_callers_of_a_drained_ring_fall_back_without_rearming() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (pbuf, slot, key) = driver_recv_entry(&driver);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut left = MultiRecvWait::new(&driver.inner, test_fd(slot), None, Rc::clone(&pbuf), &cache);
  let mut right = MultiRecvWait::new(&driver.inner, test_fd(slot), None, pbuf, &cache);
  assert!(Pin::new(&mut left).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut right).poll(&mut cx).is_pending());
  assert_eq!(
    deliver(
      &driver,
      Cqe {
        user_data: recv_udata(key),
        res: -libc::ENOBUFS,
        flag: 0,
      },
    )
    .len(),
    2,
    "the drained ring wakes both parked callers"
  );
  // The loop drops the arm queued for the retired entry instead of re-arming
  // it over the single-shot fallback.
  driver
    .inner
    .borrow_mut()
    .pump_multi_recv()
    .expect("pump_multi_recv");
  assert!(
    driver.inner.borrow().recv_need_arm_li.is_empty(),
    "a retired entry is never re-armed"
  );
  for is_left in [true, false] {
    let poll = if is_left {
      Pin::new(&mut left).poll(&mut cx)
    } else {
      Pin::new(&mut right).poll(&mut cx)
    };
    assert!(matches!(
      poll,
      Poll::Ready(MultiRecvOutcome::Item(RecvItem::Unsupported))
    ));
  }
  drop((left, right));
  let mut inner = driver.inner.borrow_mut();
  assert!(
    inner.recv_slab.is_empty(),
    "the last caller prunes the entry"
  );
  assert_eq!(
    inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0),
    "the pruned entry clears its descriptor tag"
  );
  assert!(inner.take_detachable_fd(slot).is_some());
}

/// A rejected form keeps the parked caller registered; its next poll drains
/// and prunes the retired entry, and later reads then skip the probe at once.
#[test]
fn a_rejected_form_drains_its_stranded_entry() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  // The entry and the waiter share one ring, so the handle resolve matches
  // the entry by both slot and pool identity.
  let pbuf = PbufRing::inert();
  let slot = {
    let mut inner = driver.inner.borrow_mut();
    let mut entry = armed_entry();
    entry.pbuf = Rc::clone(&pbuf);
    let key = inner.recv_slab.insert(entry);
    let tag = recv_udata(key);
    // Bind the descriptor slot to the entry, as the open path does, so the
    // repoll after the rejection resolves the stranded entry by slot.
    let slot = inner.fd_slab.insert(FdEntry::for_test(probe_fd(), 2, tag));
    inner.recv_slab.get_mut(key).unwrap().state.fd = Some(test_fd(slot));
    slot
  };
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut wait = MultiRecvWait::new(&driver.inner, test_fd(slot), None, Rc::clone(&pbuf), &cache);
  // The caller parks on the armed entry before the rejection lands. The
  // rejection wakes it but keeps its token, because the outcome stays in the
  // entry state for this caller to collect.
  assert!(Pin::new(&mut wait).poll(&mut cx).is_pending());
  let arm_before = {
    let mut inner = driver.inner.borrow_mut();
    let DriverInner {
      recv_slab,
      fd_slab,
      recv_need_arm_li,
      cancel_li,
      recv_multi_off,
      ..
    } = &mut *inner;
    let tag = recv_slab
      .iter()
      .next()
      .map(|(key, _)| recv_udata(key))
      .unwrap();
    let mut waker_li = Vec::new();
    assert!(apply_multishot_completion::<RecvPump>(
      recv_slab,
      fd_slab,
      MultiApply {
        need_arm_li: recv_need_arm_li,
        cancel_li,
        multi_off: Some(recv_multi_off),
        waker_li: &mut waker_li,
      },
      Cqe {
        user_data: tag,
        res: -libc::EINVAL,
        flag: 0,
      },
    ));
    assert!(
      *recv_multi_off,
      "the completion retires the form for the loop"
    );
    assert_eq!(waker_li.len(), 1, "the rejection wakes the parked caller");
    assert_eq!(recv_slab.len(), 1, "the parked caller keeps the entry");
    recv_need_arm_li.len()
  };
  assert!(
    driver.inner.borrow().recv_multi_off,
    "every later read skips the form"
  );

  assert!(matches!(
    Pin::new(&mut wait).poll(&mut cx),
    Poll::Ready(MultiRecvOutcome::Item(RecvItem::Unsupported))
  ));
  drop(wait);
  {
    let inner = driver.inner.borrow();
    assert!(inner.recv_slab.is_empty(), "the drained entry is pruned");
    assert_eq!(
      inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
      Some(0),
      "the pruned entry clears its descriptor tag"
    );
    assert_eq!(
      inner.recv_need_arm_li.len(),
      arm_before,
      "the retired form queues no new probe submission"
    );
  }

  // Nothing is left to drain, so the fallback is reported without an open.
  let mut wait = MultiRecvWait::new(&driver.inner, test_fd(slot), None, pbuf, &cache);
  assert!(matches!(
    Pin::new(&mut wait).poll(&mut cx),
    Poll::Ready(MultiRecvOutcome::Item(RecvItem::Unsupported))
  ));
  drop(wait);
  let inner = driver.inner.borrow();
  assert!(
    inner.recv_slab.is_empty(),
    "the retired form opens no entry"
  );
  assert_eq!(inner.recv_need_arm_li.len(), arm_before);
}

/// Installs one driver-owned receive entry over a fresh descriptor slot.
///
/// The entry is armed and empty, so the first poll of a wait parks on it. The
/// descriptor slot holds two references: the handle's and the entry's.
fn driver_recv_entry(driver: &UringDriver) -> (Rc<PbufRing>, u32, ReadyKey) {
  let pbuf = PbufRing::inert();
  let mut inner = driver.inner.borrow_mut();
  let mut entry = armed_entry();
  entry.pbuf = Rc::clone(&pbuf);
  let key = inner.recv_slab.insert(entry);
  let tag = recv_udata(key);
  let slot = inner.fd_slab.insert(FdEntry::for_test(probe_fd(), 2, tag));
  inner.recv_slab.get_mut(key).unwrap().state.fd = Some(test_fd(slot));
  (pbuf, slot, key)
}

/// Delivers one raw completion to the driver-owned receive entry.
fn deliver(driver: &UringDriver, cqe: Cqe) -> Vec<Waker> {
  let mut inner = driver.inner.borrow_mut();
  let DriverInner {
    recv_slab,
    fd_slab,
    recv_need_arm_li,
    cancel_li,
    recv_multi_off,
    ..
  } = &mut *inner;
  let mut waker_li = Vec::new();
  assert!(apply_multishot_completion::<RecvPump>(
    recv_slab,
    fd_slab,
    MultiApply {
      need_arm_li: recv_need_arm_li,
      cancel_li,
      multi_off: Some(recv_multi_off),
      waker_li: &mut waker_li,
    },
    cqe,
  ));
  waker_li
}

/// Delivers a terminal error that leaves its outcome in the entry state.
fn deliver_terminal(driver: &UringDriver, tag: u64, code: i32) -> Vec<Waker> {
  deliver(
    driver,
    Cqe {
      user_data: tag,
      res: -code,
      flag: 0,
    },
  )
}

/// Delivers a clean end of stream, which is a terminal outcome.
fn deliver_eof(driver: &UringDriver, tag: u64) -> Vec<Waker> {
  deliver(
    driver,
    Cqe {
      user_data: tag,
      res: 0,
      flag: 0,
    },
  )
}

/// A caller that observes a terminal result then leaves releases the entry.
#[test]
fn a_caller_observing_a_terminal_error_prunes_its_entry() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (pbuf, slot, key) = driver_recv_entry(&driver);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut wait = MultiRecvWait::new(&driver.inner, test_fd(slot), None, pbuf, &cache);
  assert!(Pin::new(&mut wait).poll(&mut cx).is_pending());
  assert_eq!(
    deliver_terminal(&driver, recv_udata(key), libc::ECONNREFUSED).len(),
    1
  );
  assert!(matches!(
    Pin::new(&mut wait).poll(&mut cx),
    Poll::Ready(MultiRecvOutcome::Item(RecvItem::Err(_)))
  ));
  drop(wait);
  let mut inner = driver.inner.borrow_mut();
  assert!(inner.recv_slab.is_empty(), "the observed entry is pruned");
  assert_eq!(
    inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0)
  );
  assert!(
    inner.take_detachable_fd(slot).is_some(),
    "the entry released its reference"
  );
}

/// A caller dropped before it repolls still releases the terminal entry.
#[test]
fn a_dropped_caller_prunes_the_terminal_entry() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (pbuf, slot, key) = driver_recv_entry(&driver);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut wait = MultiRecvWait::new(&driver.inner, test_fd(slot), None, pbuf, &cache);
  assert!(Pin::new(&mut wait).poll(&mut cx).is_pending());
  assert_eq!(
    deliver_terminal(&driver, recv_udata(key), libc::EINVAL).len(),
    1
  );
  drop(wait);
  let mut inner = driver.inner.borrow_mut();
  assert!(
    inner.recv_slab.is_empty(),
    "the drop prunes the finished entry"
  );
  assert_eq!(
    inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0)
  );
  assert!(
    inner.take_detachable_fd(slot).is_some(),
    "the descriptor is detachable once the entry leaves"
  );
}

/// The last departing caller of two releases the entry; the other still sees
/// the terminal result instead of a closed handle.
#[test]
fn a_second_caller_still_observes_the_terminal_result() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (pbuf, slot, key) = driver_recv_entry(&driver);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut left = MultiRecvWait::new(&driver.inner, test_fd(slot), None, Rc::clone(&pbuf), &cache);
  let mut right = MultiRecvWait::new(&driver.inner, test_fd(slot), None, pbuf, &cache);
  assert!(Pin::new(&mut left).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut right).poll(&mut cx).is_pending());
  assert_eq!(
    deliver_terminal(&driver, recv_udata(key), libc::ECONNREFUSED).len(),
    2
  );
  drop(left);
  assert_eq!(
    driver.inner.borrow().recv_slab.len(),
    1,
    "one parked caller keeps the entry"
  );
  assert!(matches!(
    Pin::new(&mut right).poll(&mut cx),
    Poll::Ready(MultiRecvOutcome::Item(RecvItem::Err(_)))
  ));
  drop(right);
  assert!(
    driver.inner.borrow().recv_slab.is_empty(),
    "the last caller prunes the entry"
  );
}

/// Drives both parked callers through a clean end of stream in the given order.
///
/// The end is a terminal outcome, so neither caller may observe `Closed`: both
/// read `Eof`, and the last one prunes the entry and clears its slot tag.
fn eof_reaches_both(first_left: bool) {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (pbuf, slot, key) = driver_recv_entry(&driver);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut left = MultiRecvWait::new(&driver.inner, test_fd(slot), None, Rc::clone(&pbuf), &cache);
  let mut right = MultiRecvWait::new(&driver.inner, test_fd(slot), None, pbuf, &cache);
  assert!(Pin::new(&mut left).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut right).poll(&mut cx).is_pending());
  assert_eq!(
    deliver_eof(&driver, recv_udata(key)).len(),
    2,
    "the end keeps both parked callers registered"
  );
  for is_left in if first_left {
    [true, false]
  } else {
    [false, true]
  } {
    let poll = if is_left {
      Pin::new(&mut left).poll(&mut cx)
    } else {
      Pin::new(&mut right).poll(&mut cx)
    };
    assert!(matches!(
      poll,
      Poll::Ready(MultiRecvOutcome::Item(RecvItem::Eof))
    ));
  }
  drop((left, right));
  let mut inner = driver.inner.borrow_mut();
  assert!(
    inner.recv_slab.is_empty(),
    "the last caller prunes the entry"
  );
  assert_eq!(
    inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0),
    "the pruned entry clears its descriptor tag"
  );
  assert!(
    inner.take_detachable_fd(slot).is_some(),
    "the entry released its reference"
  );
}

/// Both poll orders of the end of stream hand `Eof` to each caller.
#[test]
fn a_left_first_end_of_stream_reaches_both_callers() {
  eof_reaches_both(true);
}

/// The reverse poll order behaves the same.
#[test]
fn a_right_first_end_of_stream_reaches_both_callers() {
  eof_reaches_both(false);
}

/// A caller dropped after the end still leaves `Eof` to the parked one.
#[test]
fn a_dropped_caller_still_leaves_the_end_of_stream_to_the_other() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (pbuf, slot, key) = driver_recv_entry(&driver);
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut left = MultiRecvWait::new(&driver.inner, test_fd(slot), None, Rc::clone(&pbuf), &cache);
  let mut right = MultiRecvWait::new(&driver.inner, test_fd(slot), None, pbuf, &cache);
  assert!(Pin::new(&mut left).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut right).poll(&mut cx).is_pending());
  assert_eq!(deliver_eof(&driver, recv_udata(key)).len(), 2);
  drop(left);
  assert_eq!(
    driver.inner.borrow().recv_slab.len(),
    1,
    "the parked caller keeps the entry"
  );
  assert!(matches!(
    Pin::new(&mut right).poll(&mut cx),
    Poll::Ready(MultiRecvOutcome::Item(RecvItem::Eof))
  ));
  drop(right);
  let mut inner = driver.inner.borrow_mut();
  assert!(
    inner.recv_slab.is_empty(),
    "the last caller prunes the ended entry"
  );
  assert_eq!(
    inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0)
  );
  assert!(inner.take_detachable_fd(slot).is_some());
}

/// A settle-detach pauses the armed entry instead of closing it, and the guard
/// resume re-arms it once the caller leaves.
#[test]
fn a_settle_detach_pauses_and_resumes_the_armed_receive() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (_pbuf, slot, key) = driver_recv_entry(&driver);
  {
    let mut inner = driver.inner.borrow_mut();
    assert!(
      inner.pause_multi_recv_for_detach(slot),
      "an armed entry is paused"
    );
    let entry = inner
      .recv_slab
      .get(key)
      .expect("the entry stays in the slab");
    assert!(entry.detaching, "the pause freezes the arm");
    assert!(entry.state.cancelling, "the pause queues one cancel");
    assert!(!entry.wants_arm(), "a paused entry never re-arms");
    assert!(entry.is_armed(), "the entry keeps its kernel request");
    assert_eq!(inner.cancel_li, vec![recv_udata(key)]);
    assert!(
      inner.pause_multi_recv_for_detach(slot),
      "a paused entry still reports the armed state"
    );
    assert_eq!(
      inner.cancel_li.len(),
      1,
      "a second pause queues no second cancel"
    );
    assert!(
      inner.take_detachable_fd(slot).is_none(),
      "the paused entry keeps the descriptor pinned"
    );
    inner.resume_multi_recv_after_detach(slot);
    let entry = inner
      .recv_slab
      .get(key)
      .expect("the entry stays in the slab");
    assert!(!entry.detaching, "the resume unfreezes the arm");
    assert!(entry.is_armed(), "the resume leaves a live request armed");
    assert!(
      !inner.recv_need_arm_li.contains(&key),
      "an armed entry needs no fresh arm"
    );
    assert!(inner.pause_multi_recv_for_detach(slot));
  }
  // The cancel completion disarms the entry; the resume then queues the arm
  // that a dropped settle future would otherwise lose.
  let tag = recv_udata(key);
  deliver_terminal_cancel(&driver, tag);
  let mut inner = driver.inner.borrow_mut();
  assert!(
    !inner.multi_recv_armed(slot),
    "the cancel disarmed the entry"
  );
  assert!(!inner.multi_recv_has_unread(slot));
  inner.resume_multi_recv_after_detach(slot);
  let entry = inner
    .recv_slab
    .get(key)
    .expect("the entry stays in the slab");
  assert!(!entry.detaching, "the resume unfreezes the cancelled arm");
  assert!(
    inner.recv_need_arm_li.contains(&key),
    "a resumed disarmed entry queues its arm"
  );
}

/// Delivers the cancel completion the kernel reports for a paused entry.
fn deliver_terminal_cancel(driver: &UringDriver, tag: u64) -> Vec<Waker> {
  deliver(
    driver,
    Cqe {
      user_data: tag,
      res: -libc::ECANCELED,
      flag: 0,
    },
  )
}

/// A payload the kernel read before the cancel reaches the waiters even while
/// the entry still holds the descriptor reference.
#[test]
fn a_detach_waiter_wakes_on_payload_before_the_cancel() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (_pbuf, slot, key) = driver_recv_entry(&driver);
  let tag = recv_udata(key);
  let waker = Waker::noop().clone();
  {
    let mut inner = driver.inner.borrow_mut();
    assert!(inner.pause_multi_recv_for_detach(slot));
    inner.register_detach_wait(slot, &waker);
    let mut out = Vec::new();
    inner.drain_ready_detach_wakers(&mut out);
    assert!(
      out.is_empty(),
      "an armed quiet entry keeps the waiter parked"
    );
  }
  // A continuing completion leaves the entry armed while the block is queued,
  // exactly like payload that lands between the pause and the cancel.
  let wakers = deliver(
    &driver,
    Cqe {
      user_data: tag,
      res: 4,
      flag: IORING_CQE_F_MORE | IORING_CQE_F_BUFFER,
    },
  );
  assert!(
    wakers.is_empty(),
    "no receive caller is parked on the paused entry"
  );
  let mut inner = driver.inner.borrow_mut();
  assert!(inner.multi_recv_has_unread(slot));
  assert!(
    inner.multi_recv_armed(slot),
    "the kernel request is still live"
  );
  let mut out = Vec::new();
  inner.drain_ready_detach_wakers(&mut out);
  assert_eq!(out.len(), 1, "preserved payload wakes the detach waiter");
  assert!(
    inner.detach_wait_li.is_empty(),
    "the waiter leaves the list"
  );
}

/// A quiet paused entry is dropped only once the cancel disarmed it, and the
/// descriptor then becomes detachable.
#[test]
fn a_quiet_paused_entry_is_dropped_after_its_cancel() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (_pbuf, slot, key) = driver_recv_entry(&driver);
  let tag = recv_udata(key);
  let waker = Waker::noop().clone();
  {
    let mut inner = driver.inner.borrow_mut();
    assert!(inner.pause_multi_recv_for_detach(slot));
    inner.register_detach_wait(slot, &waker);
    let mut out = Vec::new();
    inner.drain_ready_detach_wakers(&mut out);
    assert!(out.is_empty());
  }
  deliver_terminal_cancel(&driver, tag);
  let mut inner = driver.inner.borrow_mut();
  assert!(!inner.multi_recv_armed(slot));
  assert!(!inner.multi_recv_has_unread(slot));
  let mut out = Vec::new();
  inner.drain_ready_detach_wakers(&mut out);
  assert_eq!(out.len(), 1, "the disarmed entry wakes the waiter");
  let wakers = inner.drop_multi_slabs(slot);
  assert!(wakers.is_empty(), "a quiet entry parks no caller");
  assert!(!inner.multi_recv_armed(slot));
  assert!(!inner.multi_recv_has_unread(slot));
  assert!(
    inner.take_detachable_fd(slot).is_some(),
    "the dropped entry released the descriptor"
  );
}

/// While a `MultiRecv` entry is active, direct `tcp_recv` fails fast with
/// `EBUSY` instead of reading out of order from the socket.
#[test]
fn tcp_recv_rejects_active_multi_recv_with_ebusy() {
  use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll},
  };

  use hio_trait::{Domain, SockType, TcpDriver};

  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let sock = driver.adopt_owned(probe_fd(), Domain::V4, SockType::Stream);
  let (fd, _) = driver.sock_target_rc(&sock).expect("adopted socket live");
  let slot = fd.slot();
  let pbuf = PbufRing::inert();
  let _key = driver.inner.borrow_mut().open_multi_recv(fd, None, pbuf);
  let mut fut = pin!(driver.tcp_recv(&sock, vec![0u8; 64]));
  let mut cx = Context::from_waker(Waker::noop());
  match fut.as_mut().poll(&mut cx) {
    Poll::Ready((Err(err), _)) => {
      assert_eq!(err.raw_os_error(), Some(libc::EBUSY));
    }
    other => panic!("expected EBUSY while MultiRecv is active, got {other:?}"),
  }
  let _ = driver.inner.borrow_mut().drop_multi_slabs(slot);
}

/// `MultiRecvReadyWait` resolves immediately when unread data is queued and
/// drops cleanly without cancelling the entry when still pending.
#[test]
fn multi_recv_ready_wait_is_non_destructive() {
  use std::{
    future::Future,
    pin::pin,
    task::{Context, Poll},
  };

  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let (_pbuf, slot, key) = driver_recv_entry(&driver);
  let mut cx = Context::from_waker(Waker::noop());

  {
    let mut wait = pin!(MultiRecvReadyWait::new(&driver.inner, key));
    assert!(matches!(wait.as_mut().poll(&mut cx), Poll::Pending));
  }
  // Dropping the pending wait must keep the entry intact and clear the waker.
  {
    let inner = driver.inner.borrow();
    let entry = inner.recv_slab.get(key).expect("entry stays live");
    assert!(entry.state.waker.is_empty());
    assert!(entry.state.armed);
  }

  // Queue an unread outcome; the wait resolves immediately without popping it.
  {
    let mut inner = driver.inner.borrow_mut();
    inner
      .recv_slab
      .get_mut(key)
      .expect("entry live")
      .ready_li
      .push_back(RecvItem::Eof);
  }
  {
    let mut wait = pin!(MultiRecvReadyWait::new(&driver.inner, key));
    assert!(matches!(wait.as_mut().poll(&mut cx), Poll::Ready(Ok(()))));
  }
  assert!(driver.inner.borrow().multi_recv_has_unread(slot));
  let _ = driver.inner.borrow_mut().drop_multi_slabs(slot);
}
