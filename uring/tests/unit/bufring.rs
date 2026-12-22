//! Unit tests of the incremental provided-buffer cursor, view lifecycle and
//! ring sizing.

use hio_trait::DriverCfg;

use super::*;
use crate::UringDriver;

/// Every pool the kernel ring can cover gets a ring at least as large as the
/// pool; a larger pool saturates the ring at the kernel maximum.
#[test]
fn a_ring_covers_every_pool_it_is_created_for() {
  for cap in 0..=u16::MAX {
    let ring_cap = ring_cap_for(cap);
    assert!(usize::from(ring_cap) <= RING_CAP_MAX);
    assert!(ring_cap.is_power_of_two());
    assert!(ring_cap >= RING_CAP_MIN as u16);
    let target_cap = cap.min(ring_cap);
    assert!(target_cap <= ring_cap);
    if usize::from(cap) <= RING_CAP_MAX {
      assert!(
        ring_cap >= cap,
        "ring capacity {ring_cap} must cover pool capacity {cap}"
      );
    }
  }
  assert_eq!(ring_cap_for(32_768), 32_768);
  assert_eq!(ring_cap_for(32_769), 32_768);
}

/// A pool above the kernel ring maximum keeps a ring over its first `RING_CAP_MAX`
/// identifiers, and the remaining blocks use the plain receive.
#[test]
fn a_pool_above_the_ring_maximum_keeps_a_prefix_ring() {
  let Ok((driver, _wake)) = UringDriver::new(&DriverCfg::new()) else {
    return;
  };
  let pool = UringBufPoolInner::inert(32_769, 64);
  let pbuf = PbufRing::try_register(
    &driver.inner,
    Rc::downgrade(&pool),
    32_769,
    64,
    Rc::new(Cell::new(0)),
  )
  .expect("the prefix ring must register");
  assert_eq!(pbuf.target_cap, 32_768);
  assert!(pbuf.is_active());
  let state = pbuf.state.borrow();
  assert_eq!(state.slot_li.len(), 32_768);
  assert!(
    state.spare_bid_li.is_empty(),
    "a saturated ring publishes no spare identifier"
  );
}

/// Incremental ring and the pool that serves its views.
fn inc_ring(buf_len: u32) -> (Rc<UringBufPoolInner>, Rc<PbufRing>) {
  let pool = UringBufPoolInner::inert(4, 64);
  let ring = PbufRing::inert_inc(Rc::downgrade(&pool), buf_len);
  (pool, ring)
}

/// A completion the closing path discards still advances the shared cursor, so
/// the next completion reads past the bytes it appended instead of replaying
/// them.
#[test]
fn discarded_incremental_completion_advances_the_shared_cursor() {
  let (_pool, ring) = inc_ring(64);
  // The first completion exposes bytes 0..4 and advances the cursor to 4.
  let first = ring.consume_inc(0, 4).expect("first view");
  assert_eq!(&*first, &[0, 1, 2, 3]);
  // The kernel appended five more bytes to the block, but the connection that
  // owned it closed, so no caller receives them.
  ring.discard_completion(0, 5, true);
  let next = ring.consume_inc(0, 3).expect("next view");
  assert_eq!(
    &*next,
    &[9, 10, 11],
    "the cursor must include the discarded bytes"
  );
}

/// A terminal completion cannot republish a block a zero-copy view still reads;
/// the last view completes the recycle.
#[test]
fn terminal_completion_waits_for_the_last_view() {
  let (_pool, ring) = inc_ring(64);
  let view = ring.consume_inc(0, 4).expect("view");
  assert_eq!(ring.state.borrow().inc_li[0].view_cnt, 1);
  ring.discard_completion(0, 4, false);
  assert!(
    ring.state.borrow().slot_li[0].is_some(),
    "the block stays owned while a view reads it"
  );
  assert!(
    ring.state.borrow().spare_bid_li.is_empty(),
    "the block must not return to the ring behind a live view"
  );
  drop(view);
  assert_eq!(ring.state.borrow().inc_li[0].view_cnt, 0);
  assert!(
    ring.state.borrow().slot_li[0].is_none(),
    "the last view recycles the block"
  );
  assert_eq!(
    ring.state.borrow().spare_bid_li.as_slice(),
    &[0],
    "the recycled block returns to the pool"
  );
}

/// A block of `u16::MAX + 1` bytes fits exactly `u16::MAX + 1` one-byte
/// completions, so the view count reaches its limit while the block still owns
/// one byte. The last completion must copy instead of saturating the count,
/// otherwise releasing the earlier views would recycle the block behind a live
/// window.
#[test]
fn a_block_that_fills_the_view_count_falls_back_to_a_copy() {
  let (_pool, ring) = inc_ring(u32::from(u16::MAX) + 1);
  let mut view_li = Vec::with_capacity(usize::from(u16::MAX));
  for _ in 0..u16::MAX {
    view_li.push(ring.consume_inc(0, 1).expect("one-byte view"));
  }
  assert_eq!(view_li.len(), 65_535);
  assert_eq!(ring.state.borrow().inc_li[0].view_cnt, u16::MAX);
  // The last byte of the block arrives as a terminal completion, which retires
  // the block once every view is gone.
  let copied = ring.take_selected(0, 1, false).expect("fallback copy");
  assert_eq!(&*copied, &[0xff], "the fallback copies the fresh byte");
  assert_eq!(
    ring.state.borrow().inc_li[0].view_cnt,
    u16::MAX,
    "a copied completion holds no view"
  );
  assert!(ring.state.borrow().inc_li[0].retire);
  let last = view_li.pop().expect("the block filled every view slot");
  for view in view_li {
    drop(view);
  }
  assert!(
    ring.state.borrow().slot_li[0].is_some(),
    "the block stays owned while the last view reads it"
  );
  drop(last);
  assert_eq!(ring.state.borrow().inc_li[0].view_cnt, 0);
  assert!(
    ring.state.borrow().slot_li[0].is_none(),
    "the last view recycles the retired block"
  );
  assert_eq!(&*copied, &[0xff], "the copy stays intact past the recycle");
}

/// A ring the kernel did not accept as incremental allocates no per-identifier
/// cursor, view count or retire flag.
#[test]
fn a_non_incremental_ring_allocates_no_incremental_metadata() {
  let ring = PbufRing::inert();
  assert_eq!(
    ring.state.borrow().inc_li.capacity(),
    0,
    "non-incremental rings keep the metadata table empty"
  );
}

/// A ring dropped with an unpublished tail clears the shared dirty count, so
/// the loop stops walking its dead weak handle.
#[test]
fn dropping_a_ring_with_a_pending_tail_clears_the_dirty_count() {
  let (pool, ring) = inc_ring(64);
  let dirty = Rc::clone(&ring.tail_dirty);
  let store = ring.state.borrow_mut().slot_li[0]
    .take()
    .expect("the seeded ring owns block zero");
  ring.push_entry(0, store);
  assert_eq!(dirty.get(), 1, "the unpublished tail marks the ring dirty");
  drop(pool);
  drop(ring);
  assert_eq!(dirty.get(), 0, "dropping the ring clears its own count");
}

/// Incremental completions larger than 1 KiB inside a single block stay on
/// zero-copy views without falling back to copying.
#[test]
fn large_intra_block_slice_returns_zero_copy_view() {
  let (_pool, ring) = inc_ring(16 * 1024);
  let first = ring.consume_inc(0, 4096).expect("4 KiB view");
  let second = ring.consume_inc(0, 8192).expect("8 KiB view");
  assert_eq!(first.len(), 4096);
  assert_eq!(second.len(), 8192);
  let state = ring.state.borrow();
  assert_eq!(state.inc_li[0].view_cnt, 2);
  assert_eq!(state.inc_li[0].consumed, 12_288);
  let base_ptr = state.slot_li[0].as_ref().expect("slot 0").base_ptr_cap().0;
  // View pointers land directly inside the ring block allocation.
  assert_eq!(first.as_ptr(), base_ptr);
  // SAFETY: `base_ptr` spans 16 KiB, so `+ 4096` stays inside the block.
  assert_eq!(second.as_ptr(), unsafe { base_ptr.add(4096) });
  drop(state);
  ring.discard_completion(0, 0, false);
  assert!(ring.state.borrow().slot_li[0].is_some());
  drop(first);
  drop(second);
  assert!(ring.state.borrow().slot_li[0].is_none());
}

/// Transient `-ENOBUFS` publishes a spare block and re-arms instead of retiring
/// permanently; only when no spare block remains does `MultiRecv` retire.
#[test]
fn multi_recv_on_enobuf_recovers_while_spare_exists_then_retires() {
  use core::task::Waker;
  use std::{collections::VecDeque, fs::File, os::fd::OwnedFd};

  use hio_slab::{GenSlab, Slab};

  use crate::{
    multishot::{MultiApply, MultiShotEntry, MultiShotState, apply_multishot_completion},
    net::SharedFd,
    recvm::{MultiRecv, MultiRecvOutcome, RecvItem, RecvPump, recv_udata},
    uring::abi::Cqe,
  };

  let (pool, ring) = inc_ring(64);
  ring.state.borrow_mut().spare_bid_li.push(4);
  let fd: OwnedFd = File::open("/dev/null").expect("open /dev/null").into();
  let mut state = MultiShotState::new(SharedFd::from_test_fd(fd), None);
  state.armed = true;
  let mut slab = GenSlab::new();
  let key = slab.insert(MultiRecv {
    state,
    pbuf: Rc::clone(&ring),
    ready_li: VecDeque::new(),
    eof: false,
    detaching: false,
  });
  let waker = Waker::noop().clone();
  slab
    .get_mut(key)
    .expect("entry")
    .parked_waker()
    .park(0, &waker);

  // First -ENOBUFS consumes spare bid 4 and keeps the entry live for re-arm.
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
      user_data: recv_udata(key),
      res: -libc::ENOBUFS,
      flag: 0,
    },
  ));
  assert_eq!(ring.enobuf_cnt(), 1);
  assert!(ring.state.borrow().spare_bid_li.is_empty());
  assert!(
    waker_li.is_empty(),
    "recovery must not retire or spuriously wake"
  );
  assert_eq!(need_arm_li.as_slice(), &[key]);
  let entry = slab.get(key).expect("recovered entry");
  assert!(entry.arm_wanted());
  assert!(entry.idle().is_none());

  // Second -ENOBUFS finds no spare blocks left and retires for fallback.
  drop(pool);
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
      user_data: recv_udata(key),
      res: -libc::ENOBUFS,
      flag: 0,
    },
  ));
  assert_eq!(waker_li.len(), 1);
  let entry = slab
    .get(key)
    .expect("retired entry stays for parked caller");
  assert!(!entry.arm_wanted());
  assert!(matches!(
    entry.idle(),
    Some(MultiRecvOutcome::Item(RecvItem::Unsupported))
  ));
}
