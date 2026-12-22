use std::{
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  rc::Rc,
};

use hio_trait::{Domain, DriverCfg, SockType};

use super::*;
use crate::UringDriver;
#[cfg(feature = "tcp")]
use crate::{bufring::PbufRing, recvm::MultiRecvWait};

/// Builds a loop, or skips the test on a kernel that refuses to build a ring.
fn test_driver() -> Option<Rc<UringDriver>> {
  UringDriver::new(&DriverCfg::new())
    .ok()
    .map(|(driver, _wake)| driver)
}

/// Opens a non-blocking pipe and returns its read and write ends.
///
/// The read end observes the write end closing without racing numeric
/// descriptor reuse across parallel tests.
fn probe_pipe() -> (OwnedFd, OwnedFd) {
  let mut fd_li = [-1_i32; 2];
  // SAFETY: `fd_li` addresses two writable `c_int` slots, and a successful call
  // returns two fresh descriptors that no other owner holds.
  let res = unsafe { libc::pipe2(fd_li.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) };
  assert_eq!(res, 0, "pipe2 must open a test pipe");
  // SAFETY: the call above created both descriptors, and this value owns each
  // one exactly once.
  unsafe {
    (
      OwnedFd::from_raw_fd(fd_li[0]),
      OwnedFd::from_raw_fd(fd_li[1]),
    )
  }
}

/// Whether the read end of a test pipe already observes end of stream.
fn read_eof(fd: RawFd) -> bool {
  let mut byte = 0_u8;
  // SAFETY: `fd` is an open read end and `byte` is a one-byte writable slot.
  unsafe { libc::read(fd, (&raw mut byte).cast(), 1) == 0 }
}

/// A closed handle returns its slot to the table, so adopting again reuses it.
#[test]
fn a_closed_handle_returns_its_slot_for_reuse() {
  let Some(driver) = test_driver() else {
    return;
  };
  let mut slot_li = Vec::new();
  for _ in 0..8 {
    let (read, write) = probe_pipe();
    let sock = driver.adopt_owned(write, Domain::V4, SockType::Stream);
    assert_ne!(sock.fd_slot, NO_FD_SLOT, "an adopted socket owns a slot");
    slot_li.push(sock.fd_slot);
    drop(sock);
    assert!(
      read_eof(read.as_raw_fd()),
      "a dropped socket must close its descriptor"
    );
  }
  assert!(
    slot_li.iter().all(|&slot| slot == slot_li[0]),
    "the table must recycle the released slot instead of growing"
  );
  assert_eq!(
    driver.inner.borrow().fd_slab.slot_cnt(),
    1,
    "one live socket needs one contiguous slot"
  );
}

/// A clone keeps the descriptor open after the handle detaches.
#[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
#[test]
fn a_shared_reference_keeps_the_descriptor_open() {
  let Some(driver) = test_driver() else {
    return;
  };
  let (read, write) = probe_pipe();
  let mut sock = driver.adopt_owned(write, Domain::V4, SockType::Stream);
  let shared = sock.cloned_fd().expect("the socket owns a descriptor");
  assert!(
    sock.detach_fd().is_none(),
    "a clone blocks the unique detach"
  );
  assert_eq!(driver.inner.borrow().fd_slab.len(), 1);
  assert!(
    !read_eof(read.as_raw_fd()),
    "the clone must keep the descriptor open"
  );
  drop(shared);
  assert!(
    read_eof(read.as_raw_fd()),
    "the last reference closes the descriptor"
  );
  assert!(driver.inner.borrow().fd_slab.is_empty());
}

/// A unique handle hands its descriptor out without keeping a slot.
#[test]
fn a_unique_detach_returns_the_descriptor() {
  let Some(driver) = test_driver() else {
    return;
  };
  let (read, write) = probe_pipe();
  let raw = write.as_raw_fd();
  let mut sock = driver.adopt_owned(write, Domain::V4, SockType::Stream);
  let owned = sock.detach_fd().expect("a unique detach returns the fd");
  assert_eq!(owned.as_raw_fd(), raw);
  assert!(driver.inner.borrow().fd_slab.is_empty());
  assert!(
    !read_eof(read.as_raw_fd()),
    "the caller still owns the descriptor"
  );
  drop(owned);
  assert!(read_eof(read.as_raw_fd()));
}

/// A handle dropped inside the driver borrow parks its release instead of
/// panicking, and the next drain closes the descriptor.
#[test]
fn a_reentrant_drop_defers_its_release() {
  let Some(driver) = test_driver() else {
    return;
  };
  let (read, write) = probe_pipe();
  let sock = driver.adopt_owned(write, Domain::V4, SockType::Stream);
  let had_fixed = sock.fixed_idx().is_some();
  {
    let borrow = driver.inner.borrow_mut();
    // Dropping here runs while the cell is borrowed, which the reference must
    // absorb instead of taking the borrow again.
    drop(sock);
    assert!(
      !read_eof(read.as_raw_fd()),
      "the descriptor stays open while the release is parked"
    );
    if had_fixed {
      assert_eq!(borrow.fixed_fd.live_cnt(), 1);
    }
  }
  drain_pending_fd_release();
  assert!(
    read_eof(read.as_raw_fd()),
    "the drain closes the descriptor the borrow had parked"
  );
  assert!(driver.inner.borrow().fd_slab.is_empty());
  assert_eq!(driver.fixed_fd_live_cnt(), 0);
}

/// A close parked inside the driver borrow retires its multishot receive entry
/// and its descriptor slot on the next drain.
#[cfg(feature = "tcp")]
#[test]
fn a_reentrant_close_retires_its_multishot_receive_entry() {
  use std::{
    cell::Cell,
    pin::Pin,
    task::{Context, Waker},
  };

  let Some(driver) = test_driver() else {
    return;
  };
  let (read, write) = probe_pipe();
  let sock = driver.adopt_owned(write, Domain::V4, SockType::Stream);
  let cache = Cell::new(0);
  {
    // The first poll opens the multishot receive entry and parks on it.
    let mut wait = MultiRecvWait::new(
      &driver.inner,
      sock.cloned_fd().expect("the handle owns a descriptor"),
      None,
      PbufRing::inert(),
      &cache,
    );
    let waker = Waker::noop().clone();
    let mut cx = Context::from_waker(&waker);
    assert!(Pin::new(&mut wait).poll(&mut cx).is_pending());
  }
  assert_eq!(
    driver.inner.borrow().recv_slab.len(),
    1,
    "the poll opened one receive entry"
  );
  {
    let _borrow = driver.inner.borrow_mut();
    // Dropping under the borrow parks the whole release on the next drain.
    drop(sock);
  }
  drain_pending_fd_release();
  let inner = driver.inner.borrow();
  assert!(
    inner.recv_slab.is_empty(),
    "the drain retires the multishot receive entry"
  );
  assert!(
    inner.fd_slab.is_empty(),
    "the drain releases the descriptor slot"
  );
  drop(inner);
  assert!(read_eof(read.as_raw_fd()));
}

/// A handle that outlives its loop reports no descriptor and drops cleanly.
#[test]
fn a_handle_without_its_loop_reports_no_descriptor() {
  let (read, write) = probe_pipe();
  let Some(driver) = test_driver() else {
    return;
  };
  let sock = driver.adopt_owned(write, Domain::V4, SockType::Stream);
  assert_eq!(sock.raw_fd(), sock.fd_raw);
  drop(driver);
  assert!(
    read_eof(read.as_raw_fd()),
    "teardown closes every adopted socket descriptor"
  );
  assert_eq!(sock.raw_fd(), -1);
  assert!(sock.borrowed_fd().is_none());
  // Dropping the orphan handle must observe the released table, not re-borrow
  // a loop that is already gone.
  drop(sock);
}

/// A reserved fixed slot reaches the kernel only after the promotion threshold.
#[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
#[test]
fn a_socket_promotes_its_fixed_slot_after_the_threshold() {
  let Some(driver) = UringDriver::new(&DriverCfg::new().with_fixed_fd_cap(4))
    .ok()
    .map(|(driver, _wake)| driver)
  else {
    return;
  };
  let (read, write) = probe_pipe();
  let sock = driver.adopt_owned(write, Domain::V4, SockType::Stream);
  let idx = sock.fixed_idx().expect("the table reserves an index");
  assert!(
    sock.ready_fixed_idx().is_none(),
    "adoption must not register the slot"
  );
  for _ in 1..FIXED_SLOT_PROMOTE {
    let (_, used) = driver.sock_target_rc(&sock).expect("target resolution");
    assert_eq!(
      used, None,
      "a short-lived socket stays on the raw descriptor"
    );
  }
  let (_, used) = driver.sock_target_rc(&sock).expect("target resolution");
  assert_eq!(
    used,
    Some(idx),
    "the threshold registers the reserved index"
  );
  assert!(sock.ready_fixed_idx().is_some());
  // Later resolutions reuse the registered index without another attempt.
  let (_, used) = driver.sock_target_rc(&sock).expect("target resolution");
  assert_eq!(used, Some(idx));
  drop(sock);
  assert!(read_eof(read.as_raw_fd()));
  assert_eq!(driver.fixed_fd_live_cnt(), 0);
}

/// A rejected detach leaves the handle and its descriptor fully usable.
///
/// The in-flight reference blocks the unique detach, so `try_detach_sock`
/// reports `WouldBlock` without clearing the slot, the fixed index or the
/// descriptor.
#[cfg(any(feature = "tcp", feature = "udp", feature = "uds"))]
#[test]
fn a_busy_handle_survives_a_rejected_detach() {
  use hio_trait::{ErrorKind, NetDriver};

  let Some(driver) = test_driver() else {
    return;
  };
  let (read, write) = probe_pipe();
  let sock = driver.adopt_owned(write, Domain::V4, SockType::Stream);
  let raw = sock.raw_fd();
  let shared = sock.cloned_fd().expect("the socket owns a descriptor");

  let Err((sock, err)) = driver.try_detach_sock(sock) else {
    panic!("an in-flight reference must reject the detach");
  };
  assert_eq!(err.kind(), ErrorKind::WouldBlock);
  assert_eq!(sock.raw_fd(), raw, "the handle keeps its descriptor");
  assert_eq!(
    driver.inner.borrow().fd_slab.len(),
    1,
    "the slot is still live"
  );

  // The pipe still carries bytes through the rejected handle.
  let byte = [7u8];
  // SAFETY: `raw` is the live write end owned by `sock`, and `byte` is a
  // one-byte readable slot.
  let wrote = unsafe { libc::write(raw, byte.as_ptr().cast(), 1) };
  assert_eq!(wrote, 1);
  let mut got = [0u8; 1];
  // SAFETY: `got` is a one-byte writable slot and `read` is the other end of
  // the same pipe.
  let read_cnt = unsafe { libc::read(read.as_raw_fd(), got.as_mut_ptr().cast(), 1) };
  assert_eq!(read_cnt, 1);
  assert_eq!(got[0], 7);

  drop(shared);
  let (fd, domain) = driver
    .try_detach_sock(sock)
    .map_err(|(_, err)| err)
    .expect("the unique handle detaches");
  let sock = driver
    .sock_adopt(UringUnboundSock::from_raw(fd, domain, SockType::Stream))
    .expect("re-adopt");
  assert_eq!(sock.raw_fd(), raw);
  drop(sock);
  assert!(read_eof(read.as_raw_fd()), "the descriptor closes once");
}

/// Copying an incremental fallback slice inside `POOL_BUF_MAX` borrows from the
/// backing `BufPool` instead of allocating a bare `Vec`, while oversized slices
/// still fall back to the heap cleanly.
#[cfg(feature = "tcp")]
#[test]
fn rent_copy_uses_pooled_store_inside_pool_class() {
  use super::pool::BufStore;

  let pool = UringBufPoolInner::inert(4, 4096);
  let pooled_copy = pool.rent_copy(&[0x5au8; 2048]);
  assert_eq!(&*pooled_copy, &[0x5au8; 2048]);
  let slots = pool.rent_li.borrow();
  assert!(matches!(
    slots[0].store,
    Some(BufStore::Plain(PlainBufStore::Pooled(_)))
  ));
  drop(slots);
  drop(pooled_copy);

  let oversized = pool.rent_copy(&vec![0x7bu8; POOL_BUF_MAX + 64]);
  assert_eq!(oversized.len(), POOL_BUF_MAX + 64);
  let slots = pool.rent_li.borrow();
  assert!(matches!(
    slots[0].store,
    Some(BufStore::Plain(PlainBufStore::Heap(_)))
  ));
}
