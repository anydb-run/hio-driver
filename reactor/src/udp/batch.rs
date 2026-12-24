//! One-call datagram batches.

use std::{mem::MaybeUninit, net::SocketAddr, os::fd::RawFd, slice::from_raw_parts_mut};

use hio_posix::{
  net::SockAddrBuf,
  net_ext::{BATCH_MAX, CTRL_WORD_CNT},
};
use hio_trait::{IoResult, IoSliceMutRaw, IoSliceRaw, UdpPktMeta, batch_recv_cnt, batch_send_cnt};
use libc::iovec;

use super::{
  msg::{MsghdrX, fill_recv_msg_x, fill_send_msg_x, take_recv_meta},
  raw::check_dest,
};
use crate::host::ReactorHost;

/// Loop hook that moves one datagram batch in one system call.
///
/// A loop without a batched call keeps the per-message fallback, so both
/// implementations expose the same exact per-slot metadata.
pub trait UdpBatchHost: ReactorHost {
  /// Receives up to `hdr_li.len()` prepared datagrams.
  fn recv_batch(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>>;

  /// Sends `hdr_li.len()` prepared datagrams.
  ///
  /// The headers are exclusive because `sendmmsg(2)` writes each message's
  /// `msg_len` back through the header.
  fn send_batch(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>>;
}

/// Receives up to [`BATCH_MAX`] datagrams with one non-blocking operation.
///
/// `None` is returned strictly when the kernel reports `WouldBlock`; every other
/// outcome, including a real error, comes back as `Some`.
pub(super) fn recv_batch_raw<H: ReactorHost + UdpBatchHost>(
  fd: RawFd,
  slice_li: &mut [IoSliceMutRaw],
  meta_li: &mut [UdpPktMeta],
) -> Option<IoResult<usize>> {
  let cnt = batch_recv_cnt(slice_li.len(), meta_li.len(), BATCH_MAX);
  if cnt == 0 {
    return Some(Ok(0));
  }
  let mut hdr_li = [const { MaybeUninit::<MsghdrX>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<iovec>::uninit() }; BATCH_MAX];
  let mut sa_li = [const { MaybeUninit::<SockAddrBuf>::uninit() }; BATCH_MAX];
  let mut ctrl_li = [const { MaybeUninit::<[u64; CTRL_WORD_CNT]>::uninit() }; BATCH_MAX];
  for (((hdr, iov), (sa, ctrl)), slot) in hdr_li
    .iter_mut()
    .zip(iov_li.iter_mut())
    .zip(sa_li.iter_mut().zip(ctrl_li.iter_mut()))
    .zip(slice_li.iter().copied())
    .take(cnt)
  {
    fill_recv_msg_x(hdr, iov, sa, ctrl.as_mut_ptr(), slot);
  }
  // SAFETY: `hdr_li[..cnt]` was just initialized above.
  let hdr_slice = unsafe { from_raw_parts_mut(hdr_li.as_mut_ptr().cast::<MsghdrX>(), cnt) };
  let n = match H::recv_batch(fd, hdr_slice) {
    Some(Ok(n)) => n,
    other => return other,
  };
  if let Err(err) = decode_recv_meta(meta_li, hdr_slice, &mut sa_li, slice_li, n) {
    return Some(Err(err));
  }
  Some(Ok(n))
}

/// Fills the exact metadata of the first `n` received slots.
///
/// The kernel already consumed the batch, so a slot whose source address cannot
/// be decoded reports the error instead of fabricating a peer.
fn decode_recv_meta(
  meta_li: &mut [UdpPktMeta],
  hdr_li: &[MsghdrX],
  sa_li: &mut [MaybeUninit<SockAddrBuf>],
  slice_li: &[IoSliceMutRaw],
  n: usize,
) -> IoResult<()> {
  for ((meta, hdr), (sa, slot)) in meta_li
    .iter_mut()
    .zip(hdr_li.iter())
    .zip(sa_li.iter_mut().zip(slice_li.iter()))
    .take(n)
  {
    // SAFETY: `sa_li[..cnt]` was initialized before `recv_batch`.
    let sa = unsafe { sa.assume_init_mut() };
    *meta = take_recv_meta(hdr, sa, slot.len)?;
  }
  Ok(())
}

/// Sends up to [`BATCH_MAX`] datagrams with one non-blocking operation.
///
/// A single destination address broadcasts every packet to it; otherwise the
/// addresses pair one to one with the packets. An empty queue reports zero,
/// while queued packets without any destination are rejected with
/// `InvalidInput` instead of silently disappearing. `None` is returned strictly
/// when the kernel reports `WouldBlock`.
pub(super) fn send_batch_raw<H: ReactorHost + UdpBatchHost>(
  fd: RawFd,
  peer: Option<SocketAddr>,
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
  let dest_li = if broadcast {
    &addr_li[..1]
  } else {
    &addr_li[..cnt]
  };
  if let Err(err) = check_dest(peer, dest_li) {
    return Some(Err(err));
  }
  let mut hdr_li = [const { MaybeUninit::<MsghdrX>::uninit() }; BATCH_MAX];
  let mut iov_li = [const { MaybeUninit::<iovec>::uninit() }; BATCH_MAX];
  let mut sa_li = [const { MaybeUninit::<SockAddrBuf>::uninit() }; BATCH_MAX];
  // `check_dest` above passed, so a cached peer equals every destination here
  // and the headers can go out without an address at all.
  let connected = peer.is_some();
  if broadcast {
    let sa = if connected {
      None
    } else {
      let sa = sa_li[0].write(SockAddrBuf::from_addr_for(addr_li[0], dual_stack_v6));
      Some(&*sa)
    };
    for ((hdr, iov), pkt) in hdr_li
      .iter_mut()
      .zip(iov_li.iter_mut())
      .zip(pkt_li.iter().copied())
      .take(cnt)
    {
      fill_send_msg_x(hdr, iov, pkt, sa);
    }
  } else {
    for (((hdr, iov), (sa_slot, pkt)), addr) in hdr_li
      .iter_mut()
      .zip(iov_li.iter_mut())
      .zip(sa_li.iter_mut().zip(pkt_li.iter().copied()))
      .zip(addr_li.iter().copied())
      .take(cnt)
    {
      let sa = if connected {
        None
      } else {
        let sa = sa_slot.write(SockAddrBuf::from_addr_for(addr, dual_stack_v6));
        Some(&*sa)
      };
      fill_send_msg_x(hdr, iov, pkt, sa);
    }
  }
  // SAFETY: `hdr_li[..cnt]` was initialized above, and the exclusive slice lets
  // the kernel write each message's trailing length back without aliasing.
  let hdr_slice = unsafe { from_raw_parts_mut(hdr_li.as_mut_ptr().cast::<MsghdrX>(), cnt) };
  H::send_batch(fd, hdr_slice)
}

#[cfg(test)]
#[path = "../../tests/unit/batch.rs"]
mod tests;
