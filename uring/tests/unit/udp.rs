//! Pure-logic tests of the multishot `recvmsg` completion machinery.
//!
//! The kernel writes one `IoUringRecvmsgOut` header, the reserved address and
//! ancillary regions and the payload into every selected block, and the
//! completion result covers exactly that stride. The parse must hand out the
//! reported lengths and the payload tail, refuse a block the kernel never
//! filled, decode the source address and ancillary metadata, and retire the
//! form both for an old kernel that executes the entry single-shot and for one
//! that rejects it outright.

use std::{
  cell::Cell,
  fs::File,
  io::ErrorKind,
  mem::size_of,
  net::{Ipv4Addr, SocketAddr},
  os::fd::OwnedFd,
  pin::Pin,
  ptr::copy_nonoverlapping,
  rc::{Rc, Weak},
  slice::{from_raw_parts, from_raw_parts_mut},
  task::{Context, Poll, Waker},
};

use hio_slab::{GenSlab, IN_FLIGHT_GEN_MAX, Slab};
use hio_trait::{DriverCfg, GSO_SEG_CAP, IoSliceRaw, check_gso_seg_cnt};
use libc::{ECANCELED, ECONNREFUSED, EINVAL, IP_TOS, IPPROTO_IP, SOL_UDP};

use super::{batch::send_batch_raw, *};
use crate::{
  UringDriver,
  multishot::{MultiApply, MultiShotWait, apply_multishot_completion},
  uring::{
    DriverInner,
    abi::{Cqe, IORING_CQE_BUFFER_SHIFT, IORING_CQE_F_BUFFER, IORING_CQE_F_MORE},
    inner::FdEntry,
  },
};

/// A `recvmsg` key at the in-flight generation cap round-trips through its tag.
#[test]
fn a_recvmsg_key_at_the_generation_cap_round_trips() {
  let key = ReadyKey::new(u32::MAX, IN_FLIGHT_GEN_MAX);
  let tag = recvmsg_udata(key);
  assert_eq!(recvmsg_key(tag), key);
  assert_eq!(recvmsg_key_of(tag), Some(key));
}

/// `SOL_UDP` option that reports the coalesced segment size.
const UDP_GRO_OPT: i32 = 104;

/// Port the synthetic peer address names.
const PEER_PORT: u16 = 5555;

/// Segment size the synthetic ancillary message reports.
const GRO_SEG: i32 = 1200;

/// ECN codepoint the synthetic ancillary message reports.
const TOS_ECN: i32 = 3;

/// Octets of the synthetic peer address.
const PEER_IP: [u8; 4] = [10, 0, 0, 7];

/// Descriptor the entry owns without ever reaching the kernel.
fn probe_fd() -> OwnedFd {
  File::open("/dev/null")
    .expect("the tests need /dev/null")
    .into()
}

/// Armed entry over one stand-in descriptor and an inert ring.
fn armed_entry() -> MultiRecvMsg {
  let mut state = MultiShotState::new(SharedFd::from_test_fd(probe_fd()), None);
  state.armed = true;
  MultiRecvMsg {
    state,
    pbuf: PbufRing::inert(),
    // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
    // the pump restates every field the kernel reads before it arms the entry.
    msg: Box::new(unsafe { zeroed() }),
    ready_li: VecDeque::new(),
  }
}

/// Serializes one kernel header ahead of the reserved regions of `block`.
fn put_hdr(block: &mut Vec<u8>, namelen: u32, controllen: u32, payloadlen: u32, flag: u32) {
  block.extend_from_slice(&namelen.to_ne_bytes());
  block.extend_from_slice(&controllen.to_ne_bytes());
  block.extend_from_slice(&payloadlen.to_ne_bytes());
  block.extend_from_slice(&flag.to_ne_bytes());
  block.resize(RECVMSG_HEAD_RESERVE, 0);
}

/// Writes one ancillary message at `off` and reports the bytes it occupies.
///
/// The header is written through the real `cmsghdr` layout, so the test follows
/// whichever length field the C library of the target uses.
fn put_cmsg(block: &mut [u8], off: usize, level: i32, kind: i32, data: &[u8]) -> usize {
  // SAFETY: `off` is eight-byte aligned inside `block` and the caller keeps the
  // whole message inside it, so the header and its payload are writable.
  let cmsg = unsafe { block.as_mut_ptr().add(off).cast::<libc::cmsghdr>() };
  // SAFETY: the same bounds as above; `data.len()` bytes follow the header
  // inside the control region.
  unsafe {
    (*cmsg).cmsg_len = libc::CMSG_LEN(data.len() as u32) as _;
    (*cmsg).cmsg_level = level;
    (*cmsg).cmsg_type = kind;
    copy_nonoverlapping(data.as_ptr(), libc::CMSG_DATA(cmsg), data.len());
  }
  // SAFETY: `CMSG_SPACE` only computes an alignment-padded length and is
  // declared unsafe by `libc` because its C macro form may index an array.
  unsafe { libc::CMSG_SPACE(data.len() as u32) as usize }
}

/// Builds one filled block holding an IPv4 peer, one `IP_TOS` and one
/// `SOL_UDP`/`UDP_GRO` message and `payload`.
fn filled_block(payload: &[u8]) -> Vec<u8> {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  // SAFETY: `ctrl` is `u64` aligned and the two messages fit inside it, as the
  // compile-time assertions of the module prove.
  let ctrl_bytes = unsafe { from_raw_parts_mut(ctrl.as_mut_ptr().cast::<u8>(), CTRL_BYTE_CNT) };
  let mut ctrl_len = put_cmsg(ctrl_bytes, 0, IPPROTO_IP, IP_TOS, &TOS_ECN.to_ne_bytes());
  ctrl_len += put_cmsg(
    ctrl_bytes,
    ctrl_len,
    SOL_UDP,
    UDP_GRO_OPT,
    &GRO_SEG.to_ne_bytes(),
  );
  let mut block = Vec::new();
  put_hdr(
    &mut block,
    size_of::<libc::sockaddr_in>() as u32,
    ctrl_len as u32,
    payload.len() as u32,
    0,
  );
  // A Linux `sockaddr_in` starts with the family word, then the port in network
  // order, then the four address octets; the field is written byte-wise so the
  // block needs no address alignment of its own.
  let name_off = size_of::<IoUringRecvmsgOut>();
  block[name_off..name_off + 2].copy_from_slice(&(libc::AF_INET as u16).to_ne_bytes());
  block[name_off + 2..name_off + 4].copy_from_slice(&PEER_PORT.to_be_bytes());
  block[name_off + 4..name_off + 8].copy_from_slice(&PEER_IP);
  let ctrl_off = name_off + RECVMSG_NAME_RESERVE;
  block[ctrl_off..ctrl_off + ctrl_len].copy_from_slice(&ctrl_bytes[..ctrl_len]);
  block.extend_from_slice(payload);
  block
}

/// Copies `byte_li` into eight-byte-aligned storage.
///
/// The kernel hands out blocks from page-aligned arenas, so the ancillary walk
/// may read `cmsghdr` values in place; a plain `Vec<u8>` only guarantees byte
/// alignment, which is why the synthetic blocks are copied here first.
fn aligned(byte_li: &[u8]) -> (Vec<u64>, usize) {
  let mut word_li = vec![0u64; byte_li.len().div_ceil(size_of::<u64>())];
  // SAFETY: the vector owns `word_li.len() * 8` bytes, so `byte_li.len()` bytes
  // fit at its base.
  unsafe {
    copy_nonoverlapping(
      byte_li.as_ptr(),
      word_li.as_mut_ptr().cast::<u8>(),
      byte_li.len(),
    );
  }
  let len = byte_li.len();
  (word_li, len)
}

/// A completed block reports its address length and hands out the payload tail.
#[test]
fn a_block_reports_the_name_and_hands_out_the_payload() {
  let mut block = Vec::new();
  put_hdr(&mut block, 16, 0, 5, 0);
  block.extend_from_slice(b"hello");
  let head = parse_recvmsg_out(&block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).unwrap();
  assert_eq!(
    head.namelen, 16,
    "the header reports the peer address length"
  );
  assert_eq!(
    head.controllen, 0,
    "the header reports the ancillary length"
  );
  assert_eq!(
    head.payload, b"hello",
    "the payload starts behind the reservations"
  );
}

/// The reported address length follows the kernel, not the reservation.
///
/// The kernel reports the pre-truncation length, which may exceed the address
/// region the submission reserved; the parse passes it through instead of
/// clamping it to the reservation.
#[test]
fn a_truncated_address_still_reports_its_full_length() {
  let mut block = Vec::new();
  put_hdr(
    &mut block,
    u32::try_from(RECVMSG_NAME_RESERVE).unwrap() + 72,
    0,
    2,
    0,
  );
  block.extend_from_slice(b"ok");
  let head = parse_recvmsg_out(&block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).unwrap();
  assert_eq!(head.namelen, RECVMSG_NAME_RESERVE + 72);
  assert_eq!(head.payload, b"ok");
}

/// A block the kernel never filled past the reservations parses as none.
///
/// The kernel fails the receive with `-EFAULT` instead of writing such a
/// block, so a short block is either a truncated completion of an older kernel
/// or memory the parse must never expose.
#[test]
fn a_block_shorter_than_the_reservation_parses_as_none() {
  assert!(parse_recvmsg_out(&[0u8; 8], RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).is_none());
  let mut block = Vec::new();
  put_hdr(&mut block, 16, 0, 0, 0);
  block.pop();
  assert!(parse_recvmsg_out(&block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).is_none());
}

/// A zero-length datagram fills exactly the reservation and hands out an
/// empty payload instead of refusing the block.
#[test]
fn an_empty_datagram_hands_out_an_empty_payload() {
  let mut block = Vec::new();
  put_hdr(&mut block, 16, 0, 0, 0);
  let head = parse_recvmsg_out(&block, RECVMSG_NAME_RESERVE, RECVMSG_CTRL_RESERVE).unwrap();
  assert_eq!(
    head.namelen, 16,
    "the header reports the peer address length"
  );
  assert!(
    head.payload.is_empty(),
    "no payload follows the reservation"
  );
}

/// A completed block decodes its peer address, both ancillary values and the
/// payload.
#[test]
fn a_completed_block_decodes_address_ecn_and_segment() {
  let (word_li, len) = aligned(&filled_block(b"hello"));
  // SAFETY: the vector owns at least `len` initialized bytes and stays alive
  // for the whole call.
  let block = unsafe { from_raw_parts(word_li.as_ptr().cast::<u8>(), len) };
  let (meta, payload) = decode_recvmsg_meta(block).expect("a filled block decodes");
  assert_eq!(
    meta.addr,
    SocketAddr::from((Ipv4Addr::new(10, 0, 0, 7), PEER_PORT)),
    "the address region decodes to the peer"
  );
  assert_eq!(meta.len, 5, "the reported length covers only the payload");
  assert_eq!(payload, b"hello");
  assert_eq!(meta.ecn, TOS_ECN as u8, "IP_TOS carries the ECN bits");
  assert_eq!(
    meta.gso_seg, GRO_SEG as u16,
    "UDP_GRO carries the segment size"
  );
}

/// A datagram without ancillary data reports zero segment size and ECN.
#[test]
fn a_block_without_ancillary_reports_zero_metadata() {
  let mut block = Vec::new();
  put_hdr(&mut block, 0, 0, 2, 0);
  block.extend_from_slice(b"ok");
  let (word_li, len) = aligned(&block);
  // SAFETY: the vector owns at least `len` initialized bytes and stays alive
  // for the whole call.
  let block = unsafe { from_raw_parts(word_li.as_ptr().cast::<u8>(), len) };
  let (meta, payload) = decode_recvmsg_meta(block).expect("a filled block decodes");
  assert_eq!(payload, b"ok");
  assert_eq!(meta.len, 2);
  assert_eq!(meta.addr, META_ZERO.addr, "an empty name reports no peer");
  assert_eq!(meta.ecn, 0);
  assert_eq!(meta.gso_seg, 0);
}

/// A datagram completion without a continuation is the single-shot signature:
/// the kernel executed the submission one-shot, so the entry and the whole loop
/// retire the form.
///
/// The block the old kernel selected holds a raw payload without the kernel
/// header, so it is recycled unparsed and the entry stops re-arming while the
/// single-shot managed receive keeps the socket served.
#[test]
fn a_completion_without_more_retires_the_form() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = recvmsg_udata(key);
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  let mut multi_off = false;
  assert!(apply_multishot_completion::<RecvmsgPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut cancel_li,
      multi_off: Some(&mut multi_off),
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: 8,
      flag: IORING_CQE_F_BUFFER | (3 << IORING_CQE_BUFFER_SHIFT),
    },
  ));
  assert!(
    slab.get(key).is_none(),
    "a retired entry that reaches no caller releases its slot"
  );
  assert!(cancel_li.is_empty(), "a retired entry asks for no cancel");
  assert!(
    multi_off,
    "one old kernel is the same for every socket of the loop"
  );
}

/// A completion the entry cannot serve retires it and cancels the kernel
/// request, so it never competes with the single-shot fallback.
#[test]
fn an_unservable_completion_cancels_the_armed_entry() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = recvmsg_udata(key);
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  // A continuation without a selected block cannot be handed out.
  assert!(apply_multishot_completion::<RecvmsgPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut cancel_li,
      multi_off: Some(&mut false),
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: 4,
      flag: IORING_CQE_F_MORE,
    },
  ));
  let entry = slab.get(key).expect("the retired entry awaits its cancel");
  assert!(entry.state.retired, "an unservable block retires the entry");
  assert!(entry.state.armed, "the kernel still holds the request");
  assert!(entry.state.cancelling, "the retire queued one cancel");
  assert_eq!(cancel_li, vec![tag], "the cancel names the entry tag");

  assert!(apply_multishot_completion::<RecvmsgPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut cancel_li,
      multi_off: Some(&mut false),
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: -ECANCELED,
      flag: 0,
    },
  ));
  assert!(
    slab.get(key).is_none(),
    "the terminal cancel releases a retired entry with no caller"
  );
}

/// A completion the kernel rejected with `EINVAL` retires the form for the loop.
///
/// The rejection describes the kernel, so no other datagram socket of the loop
/// may pay another failing arm; every managed receive drops to the single-shot
/// path from then on.
#[test]
fn an_einval_completion_retires_the_form_for_the_loop() {
  let mut slab = GenSlab::new();
  let key = slab.insert(armed_entry());
  let tag = recvmsg_udata(key);
  let mut cancel_li = Vec::new();
  let mut need_arm_li = Vec::new();
  let mut waker_li = Vec::new();
  let mut multi_off = false;
  assert!(apply_multishot_completion::<RecvmsgPump>(
    &mut slab,
    &mut Slab::new(),
    MultiApply {
      need_arm_li: &mut need_arm_li,
      cancel_li: &mut cancel_li,
      multi_off: Some(&mut multi_off),
      waker_li: &mut waker_li,
    },
    Cqe {
      user_data: tag,
      res: -EINVAL,
      flag: 0,
    },
  ));
  assert!(
    slab.get(key).is_none(),
    "a rejected entry with no caller leaves the slab"
  );
  assert!(
    multi_off,
    "the loop remembers the rejection for every socket"
  );
}

/// A fresh entry serves nothing until the kernel reports a datagram.
#[test]
fn a_fresh_entry_is_armed_and_empty() {
  let entry = armed_entry();
  assert!(entry.is_armed());
  assert!(!entry.wants_arm(), "an armed entry needs no arm entry");
  assert!(entry.idle_outcome().is_none(), "an armed entry is not idle");
}

/// A queued batch without any destination is rejected, not silently dropped.
#[test]
fn a_batch_without_destinations_is_rejected() {
  let pkt_li = [IoSliceRaw {
    ptr: b"ping".as_ptr(),
    len: 4,
  }];
  let res = send_batch_raw(-1, &pkt_li, &[], false);
  let Some(Err(err)) = res else {
    panic!("a destination-less batch must fail before any syscall");
  };
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

/// An empty queue stays a zero-send, and one broadcast address covers the batch.
#[test]
fn an_empty_batch_reports_zero_before_any_destination_check() {
  let res = send_batch_raw(-1, &[], &[], false);
  assert_eq!(res, Some(Ok(0)), "an empty queue is not a wait");
}

/// A coalesced send wider than the shared segment cap is rejected.
#[test]
fn a_gso_table_over_the_segment_cap_is_rejected() {
  assert!(
    check_gso_seg_cnt(GSO_SEG_CAP).is_ok(),
    "the cap itself fits"
  );
  let err = check_gso_seg_cnt(GSO_SEG_CAP + 1).expect_err("the surplus table is rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

/// A rejected `recvmsg` form is remembered on the loop, so later managed reads
/// skip the probe submission and go straight to the single-shot entry.
#[test]
fn a_rejected_form_skips_the_next_recvmsg_probe() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let mut inner = driver.inner.borrow_mut();
  {
    let DriverInner {
      recvmsg_slab,
      fd_slab,
      recvmsg_need_arm_li,
      cancel_li,
      recvmsg_multi_off,
      ..
    } = &mut *inner;
    let key = recvmsg_slab.insert(armed_entry());
    let tag = recvmsg_udata(key);
    let mut waker_li = Vec::new();
    assert!(apply_multishot_completion::<RecvmsgPump>(
      recvmsg_slab,
      fd_slab,
      MultiApply {
        need_arm_li: recvmsg_need_arm_li,
        cancel_li,
        multi_off: Some(recvmsg_multi_off),
        waker_li: &mut waker_li,
      },
      Cqe {
        user_data: tag,
        res: -EINVAL,
        flag: 0,
      },
    ));
  }
  assert!(
    inner.recvmsg_multi_off,
    "the completion retires the form for the loop"
  );
  assert!(
    RecvmsgPump::form_off(&inner),
    "every later datagram read skips the form"
  );
  let arm_before = inner.recvmsg_need_arm_li.len();
  drop(inner);

  let cache = Cell::new(0);
  let mut wait: MultiShotWait<'_, RecvmsgPump> = MultiShotWait::new(
    &driver.inner,
    SharedFd::from_test_fd(probe_fd()),
    None,
    PbufRing::inert(),
    &cache,
  );
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  assert!(matches!(
    Pin::new(&mut wait).poll(&mut cx),
    Poll::Ready(RecvmsgOutcome::Unsupported)
  ));
  drop(wait);
  let inner = driver.inner.borrow();
  assert_eq!(
    inner.recvmsg_need_arm_li.len(),
    arm_before,
    "the retired form queues no new probe submission"
  );
  assert!(
    inner.recvmsg_slab.iter().next().is_none(),
    "the retired form opens no new entry"
  );
}

/// Handle naming `slot` without owning a reference.
fn test_fd(slot: u32) -> SharedFd {
  SharedFd::new_retained(Weak::new(), slot, -1)
}

/// Installs one `recvmsg` entry bound to a fresh slot and `pbuf`.
fn slot_entry(inner: &mut DriverInner, pbuf: &Rc<PbufRing>, armed: bool) -> (u32, ReadyKey) {
  let mut entry = armed_entry();
  entry.state.armed = armed;
  entry.pbuf = Rc::clone(pbuf);
  let key = inner.recvmsg_slab.insert(entry);
  let tag = recvmsg_udata(key);
  let slot = inner.fd_slab.insert(FdEntry::for_test(probe_fd(), 2, tag));
  inner.recvmsg_slab.get_mut(key).unwrap().state.fd = Some(test_fd(slot));
  (slot, key)
}

/// A loop that retired the form retires the entries still waiting for an arm:
/// each parked caller reads `Unsupported` and the last one releases the socket.
#[test]
fn a_retired_form_keeps_pending_arms_registered() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let pbuf = PbufRing::inert();
  let slot = {
    let mut inner = driver.inner.borrow_mut();
    let (slot, key) = slot_entry(&mut inner, &pbuf, false);
    inner.recvmsg_need_arm_li.push(key);
    slot
  };
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut left: MultiShotWait<'_, RecvmsgPump> =
    MultiShotWait::new(&driver.inner, test_fd(slot), None, Rc::clone(&pbuf), &cache);
  let mut right: MultiShotWait<'_, RecvmsgPump> =
    MultiShotWait::new(&driver.inner, test_fd(slot), None, pbuf, &cache);
  assert!(Pin::new(&mut left).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut right).poll(&mut cx).is_pending());
  let mut waker_li = Vec::new();
  {
    let mut inner = driver.inner.borrow_mut();
    inner.recvmsg_multi_off = true;
    inner
      .pump_multi_recvmsg(&mut waker_li)
      .expect("pump_multi_recvmsg");
  }
  assert_eq!(
    waker_li.len(),
    2,
    "the retirement wakes both parked callers"
  );
  for is_left in [true, false] {
    let poll = if is_left {
      Pin::new(&mut left).poll(&mut cx)
    } else {
      Pin::new(&mut right).poll(&mut cx)
    };
    assert!(matches!(poll, Poll::Ready(RecvmsgOutcome::Unsupported)));
  }
  drop((left, right));
  let mut inner = driver.inner.borrow_mut();
  assert!(inner.recvmsg_slab.is_empty(), "the last caller prunes");
  assert_eq!(
    inner.fd_slab.get(slot).map(|entry| entry.multi_udata),
    Some(0)
  );
  assert!(
    inner.take_detachable_fd(slot).is_some(),
    "the entry released its socket reference"
  );
}

/// A pending arm is retired while an armed entry keeps its caller registered
/// for its own completion, which still reaches that caller as an error.
#[test]
fn a_retired_form_leaves_armed_entries_to_their_completions() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let pbuf = PbufRing::inert();
  let (pending_slot, armed_slot, armed_key) = {
    let mut inner = driver.inner.borrow_mut();
    let (pending_slot, pending_key) = slot_entry(&mut inner, &pbuf, false);
    inner.recvmsg_need_arm_li.push(pending_key);
    let (armed_slot, armed_key) = slot_entry(&mut inner, &pbuf, true);
    (pending_slot, armed_slot, armed_key)
  };
  let waker = Waker::noop().clone();
  let mut cx = Context::from_waker(&waker);
  let cache = Cell::new(0);
  let mut pending: MultiShotWait<'_, RecvmsgPump> = MultiShotWait::new(
    &driver.inner,
    test_fd(pending_slot),
    None,
    Rc::clone(&pbuf),
    &cache,
  );
  let mut armed: MultiShotWait<'_, RecvmsgPump> = MultiShotWait::new(
    &driver.inner,
    test_fd(armed_slot),
    None,
    Rc::clone(&pbuf),
    &cache,
  );
  assert!(Pin::new(&mut pending).poll(&mut cx).is_pending());
  assert!(Pin::new(&mut armed).poll(&mut cx).is_pending());
  let mut waker_li = Vec::new();
  {
    let mut inner = driver.inner.borrow_mut();
    inner.recvmsg_multi_off = true;
    inner
      .pump_multi_recvmsg(&mut waker_li)
      .expect("pump_multi_recvmsg");
    let entry = inner.recvmsg_slab.get(armed_key).unwrap();
    assert!(
      !entry.state.retired,
      "the armed entry keeps its kernel request"
    );
    assert!(
      !entry.state.waker.is_empty(),
      "the armed entry keeps its parked caller"
    );
  }
  assert_eq!(waker_li.len(), 1, "only the pending entry is retired");
  assert!(matches!(
    Pin::new(&mut pending).poll(&mut cx),
    Poll::Ready(RecvmsgOutcome::Unsupported)
  ));
  // The armed entry's own terminal completion still reaches its caller.
  {
    let mut inner = driver.inner.borrow_mut();
    let DriverInner {
      recvmsg_slab,
      fd_slab,
      recvmsg_need_arm_li,
      cancel_li,
      recvmsg_multi_off,
      ..
    } = &mut *inner;
    let mut woken = Vec::new();
    assert!(apply_multishot_completion::<RecvmsgPump>(
      recvmsg_slab,
      fd_slab,
      MultiApply {
        need_arm_li: recvmsg_need_arm_li,
        cancel_li,
        multi_off: Some(recvmsg_multi_off),
        waker_li: &mut woken,
      },
      Cqe {
        user_data: recvmsg_udata(armed_key),
        res: -ECONNREFUSED,
        flag: 0,
      },
    ));
    assert_eq!(woken.len(), 1, "the terminal completion wakes its caller");
  }
  assert!(matches!(
    Pin::new(&mut armed).poll(&mut cx),
    Poll::Ready(RecvmsgOutcome::Err(_))
  ));
  drop((pending, armed));
  let mut inner = driver.inner.borrow_mut();
  assert!(inner.recvmsg_slab.is_empty(), "both entries leave the slab");
  assert_eq!(
    inner.fd_slab.get(armed_slot).map(|entry| entry.multi_udata),
    Some(0)
  );
  assert!(inner.take_detachable_fd(armed_slot).is_some());
}
