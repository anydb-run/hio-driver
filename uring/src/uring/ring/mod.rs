#![cfg(target_os = "linux")]

//! Zero-wrapper `io_uring` ring: progressive feature negotiation, shared-ring
//! memory layout and inline timed submission.

use std::{
  ffi::c_void,
  io,
  mem::size_of,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  ptr::{null, null_mut},
  sync::{
    Arc,
    atomic::{AtomicU32, Ordering, fence},
  },
  time::Duration,
};

use hio_trait::{DriverCfg, IoError, IoResult, PollMode, SetupTier};
#[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
use libc::iovec;
use libc::off_t;

use super::abi::{
  Cqe, DEFAULT_PAGE_SIZE, IO_URING_OP_SUPPORTED, IORING_ENTER_EXT_ARG, IORING_ENTER_GETEVENTS,
  IORING_ENTER_NO_IOWAIT, IORING_ENTER_REGISTERED_RING, IORING_ENTER_SQ_WAKEUP,
  IORING_FEAT_CQE_SKIP, IORING_FEAT_EXT_ARG, IORING_FEAT_NO_IOWAIT, IORING_FEAT_REG_REG_RING,
  IORING_FEAT_SINGLE_MMAP, IORING_OFF_CQ_RING, IORING_OFF_SQ_RING, IORING_OFF_SQES,
  IORING_REGISTER_PROBE, IORING_REGISTER_RING_FDS, IORING_REGISTER_USE_REGISTERED_RING,
  IORING_SETUP_CLAMP, IORING_SETUP_COOP_TASKRUN, IORING_SETUP_CQSIZE, IORING_SETUP_DEFER_TASKRUN,
  IORING_SETUP_IOPOLL, IORING_SETUP_NO_MMAP, IORING_SETUP_NO_SQARRAY, IORING_SETUP_SINGLE_ISSUER,
  IORING_SETUP_SQPOLL, IORING_SETUP_SUBMIT_ALL, IORING_SETUP_TASKRUN_FLAG, IORING_SQ_CQ_OVERFLOW,
  IORING_SQ_NEED_WAKEUP, IORING_SQ_TASKRUN, IORING_UNREGISTER_RING_FDS, IoUringGeteventArg,
  IoUringParam, IoUringProbe, IoUringRsrcUpdate, KERN_MAX_CQ_ENTRY, KERN_MAX_ENTRY, KRING_SIZE,
  KernelTimespec, PROBE_OP_MAX, Sqe, op_code, sys_io_uring_enter, sys_io_uring_register,
  sys_io_uring_setup,
};
#[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
use super::abi::{IORING_REGISTER_BUFFERS, IORING_UNREGISTER_BUFFERS};
use crate::wake::WakeInner;

mod enter;
mod map;
mod probe;
mod setup;

use map::MapRegion;
pub(crate) use probe::ProbeMap;
use probe::{register_ring_fd, run_probe};
#[cfg(test)]
use setup::{negotiate_setup, sq_idle_ms, tier_flag};

/// Raw ring state shared with the kernel through mapped pages.
pub(crate) struct RawRing {
  /// Descriptor index used by `io_uring_enter`, registered or raw.
  pub enter_fd: RawFd,
  /// Whether the ring descriptor was registered with itself.
  pub ring_registered: bool,
  /// Whether register commands may address the ring by its registered index.
  reg_reg_ring: bool,
  /// Setup flags the kernel accepted.
  pub setup_flag: u32,
  /// Setup tier whose candidate the kernel accepted.
  setup_tier: SetupTier,
  /// Feature bits the kernel reported.
  pub feat_flag: u32,
  /// Submission ring depth the kernel settled on.
  sq_entry_cnt: u32,
  /// Completion ring depth the kernel settled on.
  cq_entry_cnt: u32,
  /// Whether a blocking wait may carry `IORING_ENTER_NO_IOWAIT`.
  pub no_iowait: bool,
  /// Whether a partial submission is retried on the same call.
  submit_all: bool,
  /// Submission queue entry mapping.
  sqe_map: MapRegion,
  /// Ring region holding both queue headers.
  ring_map: MapRegion,
  /// Completion queue region, or an interior alias of `ring_map`.
  cq_map: MapRegion,
  /// First submission queue entry.
  sqe_ptr: *mut Sqe,
  /// Shared submission head cursor.
  sq_head: *const AtomicU32,
  /// Shared submission tail cursor.
  sq_tail: *const AtomicU32,
  /// Shared submission flags word.
  sq_flag: *const AtomicU32,
  /// Shared completion head cursor.
  cq_head: *const AtomicU32,
  /// Shared completion tail cursor.
  cq_tail: *const AtomicU32,
  /// First completion queue entry.
  cqe_ptr: *const Cqe,
  /// Completion ring depth minus one.
  cq_mask: u32,
  /// Submission ring depth minus one.
  sq_mask: u32,
  /// Local next submission tail.
  sq_tail_raw: u32,
  /// Tail value already published to the kernel.
  sq_published: u32,
  /// Last observed submission head cursor.
  ///
  /// The kernel advances this cursor monotonically, so a cached value below the
  /// live one only understates the free space and is refreshed on a full ring.
  cached_sq_head: u32,
  /// Local completion consumer cursor.
  ///
  /// This side is the single consumer, so it owns the cursor and only publishes
  /// it to the kernel after draining the entries it names.
  cq_head_raw: u32,
  /// Operation support table.
  pub probe: ProbeMap,
  /// Ring descriptor and wake state, shared with every wake handle.
  ///
  /// Declared after the mappings so they are released first, while the
  /// descriptor stays open for as long as any clone of the wake handle lives.
  wake_inner: Arc<WakeInner>,
}

impl RawRing {
  /// Runs one register command through the descriptor the kernel expects.
  pub(crate) fn register(&self, op: u32, arg: *const c_void, nr_arg: u32) -> IoResult<i32> {
    let (op, fd) = if self.reg_reg_ring {
      (op | IORING_REGISTER_USE_REGISTERED_RING, self.enter_fd)
    } else {
      (op, self.ring_raw_fd())
    };
    sys_io_uring_register(fd, op, arg, nr_arg)
  }

  /// Registers the `cnt` `iovec` entries at `buf_li` as fixed buffers.
  ///
  /// The file layer registers its scatter/gather pool, while TCP and UDP use
  /// the same table for `SEND_ZC` when it is already registered.
  #[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
  pub(crate) fn register_buf_li(&self, buf_li: *const iovec, cnt: u32) -> IoResult<i32> {
    self.register(IORING_REGISTER_BUFFERS, buf_li.cast::<c_void>(), cnt)
  }

  /// Drops every registered fixed buffer.
  #[cfg(any(feature = "fs", feature = "tcp", feature = "udp"))]
  pub(crate) fn unregister_buf_li(&self) -> IoResult<i32> {
    self.register(IORING_UNREGISTER_BUFFERS, null(), 0)
  }

  /// Copies one entry into the submission ring.
  ///
  /// Returns the entry back when the ring has no room, so the caller can retry
  /// after a submission instead of losing the request.
  pub(crate) fn push_sqe(&mut self, sqe: Sqe) -> Result<(), Sqe> {
    // The cached head only moves forward, so a ring that looks full against it
    // may still have room; the shared cursor is read again only in that case.
    if self.sq_tail_raw.wrapping_sub(self.cached_sq_head) >= self.sq_entry_cnt {
      self.cached_sq_head = self.sq_head_load();
      if self.sq_tail_raw.wrapping_sub(self.cached_sq_head) >= self.sq_entry_cnt {
        return Err(sqe);
      }
    }
    let idx = (self.sq_tail_raw & self.sq_mask) as usize;
    // SAFETY: `idx` is inside the SQEs mapping and the slot is free because the
    // distance to the shared head is below the depth. The SQ index array was
    // filled with its identity mapping once at setup, so the slot already
    // points at this entry.
    unsafe { self.sqe_ptr.add(idx).write(sqe) };
    self.sq_tail_raw = self.sq_tail_raw.wrapping_add(1);
    Ok(())
  }

  /// Stages `sqe` into a slot the caller proved free.
  ///
  /// A caller that checked [`Self::sq_free`] for this entry right before has
  /// already ruled out a full queue, so this write cannot fail and returns no
  /// rollback path. The cached head is refreshed when it looks full, because
  /// `sq_free` may have read a newer shared head.
  pub(crate) fn push_sqe_known(&mut self, sqe: Sqe) {
    if self.sq_tail_raw.wrapping_sub(self.cached_sq_head) >= self.sq_entry_cnt {
      self.cached_sq_head = self.sq_head_load();
    }
    debug_assert!(
      self.sq_tail_raw.wrapping_sub(self.cached_sq_head) < self.sq_entry_cnt,
      "the caller reserved a free SQ slot"
    );
    let idx = (self.sq_tail_raw & self.sq_mask) as usize;
    // SAFETY: the caller proved the slot free, and the SQ index array was
    // filled with its identity mapping once at setup.
    unsafe { self.sqe_ptr.add(idx).write(sqe) };
    self.sq_tail_raw = self.sq_tail_raw.wrapping_add(1);
  }

  /// Consumes every published completion, passing each entry to `f`.
  pub(crate) fn drain_cqe(&mut self, mut f: impl FnMut(Cqe)) -> usize {
    // The local cursor already equals the head the kernel last saw, so the
    // drain never rereads it from the shared page.
    let head = self.cq_head_raw;
    // SAFETY: `cq_tail` addresses the shared completion tail for the whole ring
    // lifetime, and the Acquire load observes the kernel's publication.
    let tail = unsafe { &*self.cq_tail }.load(Ordering::Acquire);
    let cnt = tail.wrapping_sub(head) as usize;
    for offset in 0..cnt {
      let idx = head.wrapping_add(offset as u32) & self.cq_mask;
      // SAFETY: `idx` is inside the CQ ring and the tail proves the kernel
      // published this entry before the Acquire load above.
      let cqe = unsafe { self.cqe_ptr.add(idx as usize).read() };
      f(cqe);
    }
    if cnt > 0 {
      // SAFETY: the pointer addresses the shared completion head cursor for the
      // whole ring lifetime; the Release store publishes that the entries above
      // were consumed and their slots are reusable.
      unsafe { &*self.cq_head }.store(tail, Ordering::Release);
      self.cq_head_raw = tail;
    }
    cnt
  }
}

impl Drop for RawRing {
  fn drop(&mut self) {
    if self.ring_registered {
      let update = IoUringRsrcUpdate {
        offset: self.enter_fd as u32,
        resv: 0,
        data: 0,
      };
      let _ = self.register(
        IORING_UNREGISTER_RING_FDS,
        (&raw const update).cast::<c_void>(),
        1,
      );
    }
    // The three regions are unmapped by their own drop after this body and
    // before the descriptor closes; naming their bases here keeps the mappings
    // observably part of the ring state.
    let _ = (self.sqe_map.base, self.ring_map.base, self.cq_map.base);
  }
}

/// Reports the page size the kernel maps with.
pub(crate) fn page_size() -> usize {
  // SAFETY: `sysconf` only reads a process-wide constant and has no memory
  // preconditions.
  let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
  if size <= 0 {
    DEFAULT_PAGE_SIZE
  } else {
    size as usize
  }
}

/// Rounds `len` up to a whole number of `page` bytes.
pub(crate) fn round_up_page(len: usize, page: usize) -> usize {
  len.div_ceil(page) * page
}

#[cfg(test)]
#[path = "../../../tests/unit/ring.rs"]
mod test;
