//! Batched UDP send and receive on the `io_uring` loop.
//!
//! The first datagram of a batch runs as a cancel-safe ring entry that parks the
//! shared owner token, while the remaining datagrams ride one non-blocking
//! `recvmmsg` or `sendmmsg` call so a burst does not pay one ring entry per
//! packet.

use std::{
  mem::MaybeUninit, net::SocketAddr, os::fd::RawFd, ptr::null_mut, slice::from_raw_parts_mut,
};

use hio_posix::{
  net::SockAddrBuf,
  net_ext::{
    BATCH_MAX, CTRL_WORD_CNT, decode_mmsg_meta, fill_recv_mmsg, fill_send_mmsg, recv_mmsg_batch,
    send_mmsg_batch,
  },
};
use hio_slab::SlotKey;
use hio_trait::{
  BatchMutRawGuard, BatchRawGuard, IoError, IoResult, IoSliceMutRaw, IoSliceRaw, UdpBatch,
  UdpBatchMut, UdpPktMeta, batch_recv_cnt, batch_send_cnt,
};

use super::op::{finish_recv_slot, prep_recv_slot};
use crate::{
  cancel::{CTX_BYTE_CNT, UringOp, res_len},
  net::{SharedFd, msg::MsgSlotGuard},
  uring::abi::{
    Sqe,
    op_code::{OP_RECVMSG, OP_SENDMSG},
  },
};

pub(super) struct RecvBatchFirstOp<B: UdpBatchMut> {
  /// Datagram descriptor, shared with the handle.
  pub(super) fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  pub(super) fixed_idx: Option<u32>,
  /// Owner token of every slot in the batch.
  pub(super) guard: BatchMutRawGuard<B>,
  /// Writable address of the first slot.
  pub(super) ptr: *mut u8,
  /// Writable capacity of the first slot.
  pub(super) len: usize,
}

impl<B: UdpBatchMut> UringOp for RecvBatchFirstOp<B> {
  type Raw = (BatchMutRawGuard<B>, MsgSlotGuard, SharedFd);
  type Output = (IoResult<(usize, UdpPktMeta)>, BatchMutRawGuard<B>);

  #[inline]
  fn kind(&self) -> u8 {
    OP_RECVMSG
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      guard,
      ptr,
      len,
    } = self;
    let (sqe, (slot, guard, fd)) = prep_recv_slot((fd, fixed_idx), (ptr, len), true, key, || guard);
    (sqe, (guard, slot, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, slot, fd) = raw;
    // SAFETY: `slot` completed on `fd` with `res`.
    let out = unsafe { finish_recv_slot(slot, fd, res, true) }.map(|meta| (meta.len, meta));
    (out, guard)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.guard)
  }
}

/// Send of the first datagram of a batch, cancel-safe through its guard.
pub(super) struct SendBatchFirstOp<B: UdpBatch> {
  /// Datagram descriptor, shared with the handle.
  pub(super) fd: SharedFd,
  /// Fixed-table index of the socket, when it owns one.
  pub(super) fixed_idx: Option<u32>,
  /// Owner token of every packet in the batch.
  pub(super) guard: BatchRawGuard<B>,
  /// Payload of the first packet.
  pub(super) pkt: IoSliceRaw,
  /// Destination of the first packet.
  pub(super) addr: SocketAddr,
}

impl<B: UdpBatch> UringOp for SendBatchFirstOp<B> {
  type Raw = (BatchRawGuard<B>, MsgSlotGuard, SharedFd);
  type Output = (IoResult<usize>, BatchRawGuard<B>);

  #[inline]
  fn kind(&self) -> u8 {
    OP_SENDMSG
  }

  fn submit(
    self,
    key: SlotKey,
    _slot_ctx_ptr: *mut [MaybeUninit<u8>; CTX_BYTE_CNT],
  ) -> (Sqe, Self::Raw) {
    let Self {
      fd,
      fixed_idx,
      guard,
      pkt,
      addr,
    } = self;
    let mut slot = MsgSlotGuard::new();
    let base = slot.as_mut_ptr();
    // SAFETY: `base` addresses the pooled slot, whose allocation never moves,
    // so every pointer stored in the header stays valid until the completion.
    // The slot and the batch payloads are disjoint.
    unsafe {
      (*base).addr = SockAddrBuf::from_addr(addr);
      (*base).slice_li[0].iov_base = pkt.ptr.cast_mut().cast();
      (*base).slice_li[0].iov_len = pkt.len;
      let msg = &raw mut (*base).msg;
      (*msg).msg_name = (*base).addr.as_ptr().cast_mut().cast();
      (*msg).msg_namelen = (*base).addr.addr_len();
      (*msg).msg_iov = &raw mut (*base).slice_li[0];
      (*msg).msg_iovlen = 1 as _;
      (*msg).msg_control = null_mut();
      (*msg).msg_controllen = 0;
    }
    // SAFETY: the pointer still addresses the live pooled slot.
    let msg_ptr = unsafe { &raw const (*base).msg };
    let sqe = Sqe::prep_sendmsg(fd.as_raw_fd(), msg_ptr, libc::MSG_NOSIGNAL, key.encode())
      .with_maybe_fixed(fixed_idx);
    (sqe, (guard, slot, fd))
  }

  unsafe fn complete(raw: Self::Raw, res: i32, _cqe_flag: u32) -> Self::Output {
    let (guard, slot, fd) = raw;
    // The completion proves the kernel finished with the descriptor.
    drop(fd);
    // The completion proves the kernel no longer reads the header or the
    // payload, so the slot can be released before the batch is rebuilt.
    drop(slot);
    (res_len(res), guard)
  }

  #[inline]
  fn fail(self, err: IoError) -> Self::Output {
    (Err(err), self.guard)
  }
}

/// Receives up to [`BATCH_MAX`] datagrams with one non-blocking `recvmmsg`.
///
/// `None` is returned strictly when the kernel reports `WouldBlock`; every other
/// outcome, including a real error, comes back as `Some`.
pub(super) fn recv_batch_raw(
  fd: RawFd,
  slice_li: &mut [IoSliceMutRaw],
  meta_li: &mut [UdpPktMeta],
) -> Option<IoResult<usize>> {
  let cnt = batch_recv_cnt(slice_li.len(), meta_li.len(), BATCH_MAX);
  if cnt == 0 {
    return Some(Ok(0));
  }
  let mut hdr_li = [const { MaybeUninit::<libc::mmsghdr>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<libc::iovec>::uninit() }; BATCH_MAX];
  let mut sa_li = [const { MaybeUninit::<SockAddrBuf>::uninit() }; BATCH_MAX];
  let mut ctrl_li = [const { MaybeUninit::<[u64; CTRL_WORD_CNT]>::uninit() }; BATCH_MAX];
  for (((hdr, iov), (sa, ctrl)), slot) in hdr_li
    .iter_mut()
    .zip(iov_li.iter_mut())
    .zip(sa_li.iter_mut().zip(ctrl_li.iter_mut()))
    .zip(slice_li.iter().copied())
    .take(cnt)
  {
    fill_recv_mmsg(hdr, iov, sa, ctrl.as_mut_ptr(), slot);
  }
  // SAFETY: `hdr_li[..cnt]` was just initialized above.
  let hdr_slice = unsafe { from_raw_parts_mut(hdr_li.as_mut_ptr().cast::<libc::mmsghdr>(), cnt) };
  let n = match recv_mmsg_batch(fd, hdr_slice) {
    Some(Ok(n)) => n,
    other => return other,
  };
  for ((meta, hdr), (sa, slot)) in meta_li
    .iter_mut()
    .zip(hdr_li.iter())
    .zip(sa_li.iter_mut().zip(slice_li.iter()))
    .take(n)
  {
    // SAFETY: the slot lies inside the `0..cnt` prefix initialized before
    // `recvmmsg`, and the kernel filled each one it reported.
    let hdr = unsafe { hdr.assume_init_ref() };
    // SAFETY: the same prefix initialized the address buffer.
    let sa = unsafe { sa.assume_init_mut() };
    *meta = match decode_mmsg_meta(hdr, sa, slot.len) {
      Ok(meta) => meta,
      Err(err) => return Some(Err(err)),
    };
  }
  Some(Ok(n))
}

/// Sends up to [`BATCH_MAX`] datagrams with one non-blocking `sendmmsg`.
///
/// A single destination address broadcasts every packet to it; otherwise the
/// addresses pair one to one with the packets. An empty queue reports zero,
/// while queued packets without any destination are rejected with
/// `InvalidInput` instead of silently disappearing. `None` is returned strictly
/// when the kernel reports `WouldBlock`.
pub(super) fn send_batch_raw(
  fd: RawFd,
  pkt_li: &[IoSliceRaw],
  addr_li: &[SocketAddr],
  dual_stack_v6: bool,
) -> Option<IoResult<usize>> {
  let cnt = match batch_send_cnt(pkt_li.len(), addr_li.len(), BATCH_MAX) {
    Ok(cnt) => cnt,
    Err(err) => return Some(Err(err)),
  };
  if cnt == 0 {
    return Some(Ok(0));
  }
  let broadcast = addr_li.len() == 1;
  let mut hdr_li = [const { MaybeUninit::<libc::mmsghdr>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<libc::iovec>::uninit() }; BATCH_MAX];
  let mut sa_li = [const { MaybeUninit::<SockAddrBuf>::uninit() }; BATCH_MAX];
  if broadcast {
    let sa = sa_li[0].write(SockAddrBuf::from_addr_for(addr_li[0], dual_stack_v6));
    for ((hdr, iov), pkt) in hdr_li
      .iter_mut()
      .zip(iov_li.iter_mut())
      .zip(pkt_li.iter().copied())
      .take(cnt)
    {
      fill_send_mmsg(hdr, iov, pkt, Some(sa));
    }
  } else {
    for (((hdr, iov), (sa_slot, pkt)), addr) in hdr_li
      .iter_mut()
      .zip(iov_li.iter_mut())
      .zip(sa_li.iter_mut().zip(pkt_li.iter().copied()))
      .zip(addr_li.iter().copied())
      .take(cnt)
    {
      let sa = sa_slot.write(SockAddrBuf::from_addr_for(addr, dual_stack_v6));
      fill_send_mmsg(hdr, iov, pkt, Some(sa));
    }
  }
  // SAFETY: `hdr_li[..cnt]` was initialized above, and the exclusive slice lets
  // the kernel write each message's trailing length back without aliasing.
  let hdr_slice = unsafe { from_raw_parts_mut(hdr_li.as_mut_ptr().cast::<libc::mmsghdr>(), cnt) };
  send_mmsg_batch(fd, hdr_slice, libc::MSG_DONTWAIT | libc::MSG_NOSIGNAL)
}
