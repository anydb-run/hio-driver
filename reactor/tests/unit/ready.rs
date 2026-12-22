//! Readiness unit cases: segment keys, generation reuse and waker parking.

use std::{
  rc::Rc,
  task::{Context, Poll, Waker},
};

#[cfg(feature = "tcp")]
use hio_buf::SizeClass;
use hio_slab::{GEN_MAX, READY_PER_SEG};
use hio_trait::{Domain, SockType};

use super::{waker::WakerLi, *};

/// Stand-in readiness state bound to one table slot.
fn sock_ready() -> Rc<SockReady> {
  Rc::new(SockReady::detached(Domain::V4, SockType::Stream))
}

#[test]
fn key_differs_across_segment() {
  // The extra two slots force a third, partial segment past the two full ones.
  let sock_cnt = READY_PER_SEG * 2 + 2;
  let mut table = SockReadyTable::new();
  let mut ready_li = Vec::with_capacity(sock_cnt);
  let mut key_li = Vec::with_capacity(sock_cnt);
  for _ in 0..sock_cnt {
    let ready = sock_ready();
    key_li.push(table.register(Rc::downgrade(&ready)));
    ready_li.push(ready);
  }
  assert_eq!(table.live_cnt(), sock_cnt, "every registration stays live");
  assert_eq!(
    table.live_seg_cnt(),
    3,
    "three segments must cover the registrations"
  );
  // A handout that also left its index in the claim list would hand the same
  // slot to the next registration and overwrite the first socket.
  let mut udata_li: Vec<u64> = key_li.iter().map(|key| key.encode()).collect();
  udata_li.sort_unstable();
  udata_li.dedup();
  assert_eq!(
    udata_li.len(),
    sock_cnt,
    "consecutive registrations must never share a slot"
  );
  for (idx, (key, ready)) in key_li.iter().zip(&ready_li).enumerate() {
    assert_eq!(key.idx as usize, idx, "slots are handed out in order");
    let bound = table.lookup(*key).expect("a live key must resolve");
    assert!(
      Rc::ptr_eq(&bound, ready),
      "a key must resolve to the socket it was handed to"
    );
  }
  for key in &key_li {
    assert!(table.unregister(*key), "a live key must be released");
  }
  assert_eq!(table.live_cnt(), 0, "every slot must be released");
  assert!(
    key_li.iter().all(|key| table.lookup(*key).is_none()),
    "a released key must never resolve again"
  );
  assert_eq!(
    table.reclaim_idle(),
    3,
    "the idle pass closes every segment"
  );
  assert_eq!(table.live_seg_cnt(), 0, "no segment stays open");
  assert!(table.slot_li.is_empty(), "the slot array is truncated");
  assert!(table.free_li.is_empty(), "no stale index stays claimable");
}

#[test]
fn slot_reuse_advances_the_generation() {
  let mut table = SockReadyTable::new();
  let ready = sock_ready();
  let first = table.register(Rc::downgrade(&ready));
  assert_eq!(first.idx, 0, "the first handout is the segment base");
  assert_eq!(first.r#gen, 1, "the first key carries generation one");
  table.unregister(first);
  let second = sock_ready();
  let next = table.register(Rc::downgrade(&second));
  assert_eq!(next.idx, first.idx, "the freed slot is reused first");
  assert_ne!(next.r#gen, first.r#gen, "reuse must advance the generation");
  assert!(
    table.lookup(first).is_none(),
    "a stale key must not resolve to the new socket"
  );
  assert!(
    Rc::ptr_eq(
      &table.lookup(next).expect("the fresh key must resolve"),
      &second
    ),
    "the fresh key must resolve to its own socket"
  );
  assert!(
    !table.unregister(first),
    "a stale key must not free a live slot"
  );
  assert_eq!(table.live_cnt(), 1, "the stale release changes nothing");
}

#[test]
fn a_slot_that_used_the_last_generation_wraps_to_one() {
  let mut table = SockReadyTable::new();
  let ready = sock_ready();
  let first = table.register(Rc::downgrade(&ready));
  assert!(table.unregister(first));
  table.set_slot_gen(first.idx, GEN_MAX);
  let last = table.register(Rc::downgrade(&ready));
  assert_eq!(last.idx, first.idx, "the freed slot is reused");
  assert_eq!(
    last.r#gen, GEN_MAX,
    "the slot hands out the last generation"
  );
  assert!(table.unregister(last));
  assert!(
    table.free_li.contains(&last.idx),
    "a slot at the last generation stays claimable"
  );
  let wrapped = table.register(Rc::downgrade(&ready));
  assert_eq!(wrapped.idx, last.idx);
  assert_eq!(
    wrapped.r#gen, 1,
    "the generation wraps instead of retiring the slot"
  );
}

#[test]
fn a_reclaimed_segment_hands_out_a_key_above_its_history() {
  let mut table = SockReadyTable::new();
  let mut ready_li = Vec::with_capacity(READY_PER_SEG);
  let mut key_li = Vec::with_capacity(READY_PER_SEG);
  for _ in 0..READY_PER_SEG {
    let ready = sock_ready();
    key_li.push(table.register(Rc::downgrade(&ready)));
    ready_li.push(ready);
  }
  for key in &key_li {
    assert!(table.unregister(*key));
  }
  // One slot is about to hand out the last generation while another is far
  // below it; the reclaimed floor must stay above both.
  table.set_slot_gen(0, GEN_MAX);
  table.set_slot_gen(1, 500);
  assert_eq!(table.reclaim_idle(), 1, "the idle trailing segment closes");
  let fresh = sock_ready();
  let key = table.register(Rc::downgrade(&fresh));
  assert_eq!(key.idx, 0, "the segment reopens at the same base");
  assert_eq!(
    key.r#gen, GEN_MAX,
    "the new segment starts above the removed history"
  );
  assert!(
    key_li
      .iter()
      .all(|old| old.idx != key.idx || old.r#gen != key.r#gen),
    "a fresh key must not alias a generation the removed segment handed out"
  );
}

#[test]
fn an_older_segment_reclaimed_last_keeps_its_history() {
  let mut table = SockReadyTable::new();
  let mut ready_li = Vec::with_capacity(READY_PER_SEG * 2);
  let mut key_li = Vec::with_capacity(READY_PER_SEG * 2);
  for _ in 0..READY_PER_SEG * 2 {
    let ready = sock_ready();
    key_li.push(table.register(Rc::downgrade(&ready)));
    ready_li.push(ready);
  }
  // Reclaim the later segment first, which advances the floor past the older
  // segment's start while the older one still holds live slots.
  for key in &key_li[READY_PER_SEG..] {
    assert!(table.unregister(*key));
  }
  assert_eq!(table.reclaim_idle(), 1);
  // Slot zero has churned through generations one to three, while slot one
  // only handed out generation one.
  table.set_slot_gen(0, 4);
  table.set_slot_gen(1, 2);
  for key in &key_li[..READY_PER_SEG] {
    assert!(table.unregister(*key));
  }
  assert_eq!(table.reclaim_idle(), 1);
  let fresh = sock_ready();
  let key = table.register(Rc::downgrade(&fresh));
  assert_eq!(
    key.r#gen, 4,
    "the floor stays above the older segment's unwrapped history"
  );
}

#[test]
fn an_interior_free_segment_is_reclaimed_only_with_the_tail() {
  let mut table = SockReadyTable::new();
  let sock_cnt = READY_PER_SEG + 1;
  let mut ready_li = Vec::with_capacity(sock_cnt);
  let mut key_li = Vec::with_capacity(sock_cnt);
  for _ in 0..sock_cnt {
    let ready = sock_ready();
    key_li.push(table.register(Rc::downgrade(&ready)));
    ready_li.push(ready);
  }
  for key in &key_li[..READY_PER_SEG] {
    assert!(table.unregister(*key));
  }
  assert_eq!(
    table.reclaim_idle(),
    0,
    "the trailing segment still holds a live slot"
  );
  assert_eq!(
    table.live_seg_cnt(),
    2,
    "the interior segment stays allocated"
  );
  assert!(table.unregister(key_li[READY_PER_SEG]));
  assert_eq!(
    table.reclaim_idle(),
    2,
    "both segments leave once the tail is free"
  );
  assert_eq!(table.live_seg_cnt(), 0, "no segment stays allocated");
}

#[test]
#[cfg(feature = "tcp")]
fn event_bit_follows_the_report() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  ready.clear(!0);
  let mut waker_li = Vec::new();
  ready.on_event(
    ReadyEvent {
      readable: true,
      writable: false,
      eof: true,
      err: false,
      hint: Some(12),
    },
    0,
    &mut waker_li,
  );
  assert!(waker_li.is_empty(), "no waiter was parked");
  assert!(ready.has(READ_KERNEL_MASK), "the read side must be cached");
  assert!(ready.has(RD_EOF), "the half-close must be cached");
  assert_eq!(ready.take_rd_hint(), 12, "the hint must be stored");
  assert_eq!(ready.take_rd_hint(), 0, "the hint must be taken once");
}

#[test]
fn rejected_change_wakes_reader_and_writer() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  ready.rd_waker.borrow_mut().park(Waker::noop());
  ready.wr_waker.borrow_mut().park(Waker::noop());
  let mut waker_li = Vec::new();
  ready.on_error(&mut waker_li);
  assert_eq!(waker_li.len(), 2);
  assert!(ready.has(RD_ERR), "the error must be cached");
}

#[test]
fn rejected_interest_clears_ready_bits_and_reports_the_error() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  let mut waker_li = Vec::new();
  ready.on_event(
    ReadyEvent {
      readable: true,
      writable: true,
      eof: true,
      err: false,
      hint: None,
    },
    0,
    &mut waker_li,
  );
  assert!(
    ready.has(RD_READY | WR_READY | RD_EOF),
    "the report must be cached"
  );
  ready.mark_write_armed();
  ready.rd_waker.borrow_mut().park(Waker::noop());
  ready.note_interest_error(libc::EPERM, &mut waker_li);
  assert_eq!(waker_li.len(), 1, "only the parked reader was released");
  assert!(
    !ready.has(RD_READY | WR_READY | RD_ASSUMED | RD_EOF),
    "a rejected change must drop every cached ready bit"
  );
  assert!(
    !ready.write_armed(),
    "an unknown kernel interest must be disarmed so the next arm re-issues it"
  );
  let mut cx = Context::from_waker(Waker::noop());
  match ready.poll_read(&mut cx, READ_MASK) {
    Poll::Ready(Err(err)) => assert_eq!(
      err.raw_os_error(),
      Some(libc::EPERM),
      "the next poll must report the rejected change"
    ),
    _ => panic!("a rejected interest must fail the next poll"),
  }
  assert!(
    ready.poll_read(&mut cx, READ_MASK).is_pending(),
    "the failure is reported exactly once"
  );
}

#[cfg(feature = "tcp")]
#[test]
fn size_class_upgrades_on_a_full_block_and_saturates() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  assert_eq!(
    ready.rd_size_class(),
    SizeClass::K4,
    "a fresh socket starts at 4 KiB"
  );
  ready.note_recv_class(SizeClass::K4.block_size(), SizeClass::K4.block_size());
  assert_eq!(ready.rd_size_class(), SizeClass::K16);
  ready.note_recv_class(SizeClass::K16.block_size(), SizeClass::K16.block_size());
  assert_eq!(ready.rd_size_class(), SizeClass::K64);
  ready.note_recv_class(SizeClass::K64.block_size(), SizeClass::K64.block_size());
  assert_eq!(
    ready.rd_size_class(),
    SizeClass::K64,
    "the largest class must saturate instead of wrapping"
  );
}

#[cfg(feature = "tcp")]
#[test]
fn size_class_downgrades_after_consecutive_short_reads() {
  let ready = SockReady::detached(Domain::V4, SockType::Stream);
  let short = 64;
  let cap = SizeClass::K4.block_size();
  // Two short reads are not yet a run.
  ready.note_recv_class(short, cap);
  ready.note_recv_class(short, cap);
  assert_eq!(ready.rd_size_class(), SizeClass::K4);
  // The third short read steps one tier down.
  ready.note_recv_class(short, cap);
  assert_eq!(ready.rd_size_class(), SizeClass::K2);
  // A middle-sized read breaks the run without changing the tier.
  ready.note_recv_class(SizeClass::K1.block_size() + 1, cap);
  assert_eq!(ready.rd_size_class(), SizeClass::K2);
  ready.note_recv_class(short, cap);
  ready.note_recv_class(short, cap);
  assert_eq!(
    ready.rd_size_class(),
    SizeClass::K2,
    "the run must restart after a middle-sized read"
  );
  ready.note_recv_class(short, cap);
  assert_eq!(ready.rd_size_class(), SizeClass::K1);
  for _ in 0..8 {
    ready.note_recv_class(short, cap);
  }
  assert_eq!(
    ready.rd_size_class(),
    SizeClass::K1,
    "the smallest class must saturate instead of wrapping"
  );
}

/// Re-parks of one task under the executor's poll vtable collapse onto one
/// entry, and a genuinely different task keeps its own.
#[test]
fn park_merges_only_handles_that_name_one_task() {
  use core::task::{RawWaker, RawWakerVTable};

  // Two stand-in task identities plus the two vtable shapes of the executor.
  // The identities are two live allocations, so their addresses are guaranteed
  // to differ: two zero-initialized `static`s may be merged into one address,
  // which would make the fixture prove nothing. They are boxes rather than
  // leaked ones because the waker vtables below never dereference `data`, so
  // the boxes may drop at the end of the test and Miri's leak check stays
  // meaningful.
  let task = Box::new(0u8);
  let other = Box::new(0u8);
  let task_ptr: *const u8 = &raw const *task;
  let other_ptr: *const u8 = &raw const *other;
  assert_ne!(
    task_ptr, other_ptr,
    "the two task identities must not share an address"
  );
  static VT_LOCAL: RawWakerVTable = RawWakerVTable::new(clone_local, wake, wake_by_ref, drop_none);
  static VT_REMOTE: RawWakerVTable =
    RawWakerVTable::new(clone_remote, wake, wake_by_ref, drop_none);

  unsafe fn clone_local(data: *const ()) -> RawWaker {
    RawWaker::new(data, &VT_LOCAL)
  }
  unsafe fn clone_remote(data: *const ()) -> RawWaker {
    RawWaker::new(data, &VT_REMOTE)
  }
  unsafe fn wake(_data: *const ()) {}
  unsafe fn wake_by_ref(_data: *const ()) {}
  unsafe fn drop_none(_data: *const ()) {}

  // SAFETY: the vtables never dereference `data` and free nothing, so every
  // handle built from one of the two stand-in tokens is inert.
  let local = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_LOCAL)) };
  // SAFETY: same identity, cloned fresh so its handle differs.
  let local_again = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_LOCAL)) };
  // SAFETY: same as above, with the second stand-in task.
  let foreign = unsafe { Waker::from_raw(RawWaker::new(other_ptr.cast(), &VT_LOCAL)) };
  // SAFETY: the payload of one task under the executor's other vtable shape.
  let remote = unsafe { Waker::from_raw(RawWaker::new(task_ptr.cast(), &VT_REMOTE)) };
  assert!(
    local.will_wake(&local_again),
    "re-clones of one handle must will_wake"
  );
  assert!(
    !local.will_wake(&remote),
    "the two vtable shapes must differ in RawWaker identity"
  );

  let mut li = WakerLi::default();
  for _ in 0..8 {
    li.park(&local);
    li.park(&local_again);
  }
  assert_eq!(li.rest_li.len(), 0, "one task must hold one entry");
  let mut out = Vec::new();
  li.take_all(&mut out);
  assert_eq!(out.len(), 1, "the same task must be woken once");

  // A genuinely different task still gets its own entry.
  li.park(&local);
  li.park(&foreign);
  assert_eq!(li.rest_li.len(), 1, "a second task must be kept");

  // The payload of one task under a foreign vtable proves nothing: the
  // handles stay separate instead of merging over the shared `data`.
  let mut li = WakerLi::default();
  li.park(&local);
  li.park(&remote);
  assert_eq!(
    li.rest_li.len(),
    1,
    "same payload under different vtables must not merge"
  );
}
