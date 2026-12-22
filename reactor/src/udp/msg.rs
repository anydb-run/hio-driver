//! Message headers, batch header preparation and per-message fallback loops.

#[cfg(not(target_os = "linux"))]
use std::ops::{Deref, DerefMut};
use std::{
  mem::{self, MaybeUninit, size_of},
  os::fd::RawFd,
  ptr::{from_mut, null_mut},
};

#[cfg(not(target_os = "linux"))]
use hio_posix::net_ext::decode_cmsg;
#[cfg(target_os = "linux")]
use hio_posix::net_ext::{decode_mmsg_meta, fill_recv_mmsg, fill_send_mmsg};
use hio_posix::{
  err::{retry_eintr_size, would_block},
  net::SockAddrBuf,
  net_ext::{CTRL_BYTE_CNT, CTRL_WORD_CNT},
};
use hio_trait::{IoResult, IoSliceMutRaw, IoSliceRaw, UdpPktMeta};
#[cfg(not(target_os = "linux"))]
use libc::MSG_TRUNC;
use libc::{EISCONN, MSG_DONTWAIT, iovec, msghdr, recvmsg, sendmsg, sockaddr_storage};

use crate::host::ReactorHost;

/// One message header plus the payload length the kernel reported.
///
/// On Linux `recvmmsg`/`sendmmsg` take `libc::mmsghdr` directly, so the
/// platform struct is the header; on non-Linux (Darwin `recvmsg_x`) the header
/// matches `msghdr_x` and appends the length.
#[cfg(target_os = "linux")]
pub type MsghdrX = libc::mmsghdr;

/// One message header plus the payload length the kernel reported.
///
/// XNU's private `recvmsg_x` appends that count as `msg_datalen`.
#[cfg(not(target_os = "linux"))]
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MsghdrX {
  /// Header the kernel reads and writes.
  hdr: msghdr,
  /// Byte length of the data in `msg_iov`.
  pub datalen: usize,
}

#[cfg(not(target_os = "linux"))]
impl MsghdrX {
  /// Header with a null address, no vectors and no ancillary data.
  pub const EMPTY: Self = Self {
    // SAFETY: an all-zero `msghdr` is a valid value; helpers assign every field
    // the kernel reads before submission.
    hdr: unsafe { mem::zeroed() },
    datalen: 0,
  };
}

#[cfg(not(target_os = "linux"))]
const _: () = assert!(size_of::<MsghdrX>() == size_of::<msghdr>() + size_of::<usize>());
#[cfg(not(target_os = "linux"))]
const _: () = assert!(mem::offset_of!(MsghdrX, datalen) == size_of::<msghdr>());

#[cfg(not(target_os = "linux"))]
impl Deref for MsghdrX {
  type Target = msghdr;

  #[inline]
  fn deref(&self) -> &msghdr {
    &self.hdr
  }
}

#[cfg(not(target_os = "linux"))]
impl DerefMut for MsghdrX {
  #[inline]
  fn deref_mut(&mut self) -> &mut msghdr {
    &mut self.hdr
  }
}

/// Header with a null address, no vectors and no ancillary data.
#[cfg(target_os = "linux")]
#[inline]
pub fn empty_msg() -> MsghdrX {
  // SAFETY: an all-zero `mmsghdr` is a valid C struct layout; helpers assign
  // every field the kernel reads before submission.
  unsafe { mem::zeroed() }
}

/// Header with a null address, no vectors and no ancillary data.
#[cfg(not(target_os = "linux"))]
#[inline]
pub const fn empty_msg() -> MsghdrX {
  MsghdrX::EMPTY
}

/// Borrows the standard message-header prefix of `msg`.
#[cfg(target_os = "linux")]
#[inline]
pub(super) fn hdr(msg: &MsghdrX) -> &msghdr {
  &msg.msg_hdr
}

/// Borrows the standard message-header prefix of `msg`.
#[cfg(not(target_os = "linux"))]
#[inline]
pub(super) fn hdr(msg: &MsghdrX) -> &msghdr {
  &msg.hdr
}

/// Mutably borrows the standard message-header prefix of `msg`.
#[cfg(target_os = "linux")]
#[inline]
pub(super) fn hdr_mut(msg: &mut MsghdrX) -> &mut msghdr {
  &mut msg.msg_hdr
}

/// Mutably borrows the standard message-header prefix of `msg`.
#[cfg(not(target_os = "linux"))]
#[inline]
pub(super) fn hdr_mut(msg: &mut MsghdrX) -> &mut msghdr {
  &mut msg.hdr
}

/// Pointer to the standard message-header prefix of `msg`.
#[inline]
pub(super) fn hdr_ptr(msg: &MsghdrX) -> *const msghdr {
  hdr(msg)
}

/// Stores the received byte count reported by a single `recvmsg` call.
#[cfg(target_os = "linux")]
#[inline]
pub(super) fn set_datalen(msg: &mut MsghdrX, len: usize) {
  msg.msg_len = len as _;
}

/// Stores the received byte count reported by a single `recvmsg` call.
#[cfg(not(target_os = "linux"))]
#[inline]
pub(super) fn set_datalen(msg: &mut MsghdrX, len: usize) {
  msg.datalen = len;
}

/// Fills one receive header, its vector entry, its address and its control
/// buffer from raw parts.
#[cfg(target_os = "linux")]
#[inline]
pub(super) fn fill_recv_msg_x(
  hdr_slot: &mut MaybeUninit<MsghdrX>,
  iov_slot: &mut MaybeUninit<iovec>,
  sa_slot: &mut MaybeUninit<SockAddrBuf>,
  ctrl: *mut [u64; CTRL_WORD_CNT],
  slot: IoSliceMutRaw,
) {
  fill_recv_mmsg(hdr_slot, iov_slot, sa_slot, ctrl, slot);
}

/// Fills one receive header, its vector entry, its address and its control
/// buffer from raw parts.
#[cfg(not(target_os = "linux"))]
pub(super) fn fill_recv_msg_x(
  hdr_slot: &mut MaybeUninit<MsghdrX>,
  iov_slot: &mut MaybeUninit<iovec>,
  sa_slot: &mut MaybeUninit<SockAddrBuf>,
  ctrl: *mut [u64; CTRL_WORD_CNT],
  slot: IoSliceMutRaw,
) {
  let iov_ptr = iov_slot.write(iovec {
    iov_base: slot.ptr.cast(),
    iov_len: slot.len,
  });
  let sa = sa_slot.write(SockAddrBuf::uninit());
  let mut hdr = MsghdrX::EMPTY;
  hdr.msg_name = sa.as_mut_ptr().cast();
  hdr.msg_namelen = sa.addr_len() as _;
  hdr.msg_iov = iov_ptr;
  hdr.msg_iovlen = 1;
  hdr.msg_control = ctrl.cast();
  hdr.msg_controllen = CTRL_BYTE_CNT as _;
  hdr_slot.write(hdr);
}

/// Fills one send header, its vector entry and its destination from raw parts.
///
/// `sa` is `None` on a connected socket whose destination is the fixed peer: a
/// named destination makes the kernel answer `EISCONN` once per call before a
/// retry drops it, so the cheaper address-less header sends the same datagram.
#[cfg(target_os = "linux")]
#[inline]
pub(super) fn fill_send_msg_x(
  hdr_slot: &mut MaybeUninit<MsghdrX>,
  iov_slot: &mut MaybeUninit<iovec>,
  pkt: IoSliceRaw,
  sa: Option<&SockAddrBuf>,
) {
  fill_send_mmsg(hdr_slot, iov_slot, pkt, sa);
}

/// Fills one send header, its vector entry and its destination from raw parts.
///
/// `sa` is `None` on a connected socket whose destination is the fixed peer: a
/// named destination makes the kernel answer `EISCONN` once per call before a
/// retry drops it, so the cheaper address-less header sends the same datagram.
#[cfg(not(target_os = "linux"))]
pub(super) fn fill_send_msg_x(
  hdr_slot: &mut MaybeUninit<MsghdrX>,
  iov_slot: &mut MaybeUninit<iovec>,
  pkt: IoSliceRaw,
  sa: Option<&SockAddrBuf>,
) {
  let iov_ptr = iov_slot.write(iovec {
    iov_base: pkt.ptr.cast_mut().cast(),
    iov_len: pkt.len,
  });
  let mut hdr = MsghdrX::EMPTY;
  if let Some(sa) = sa {
    hdr.msg_name = sa.as_ptr().cast_mut().cast();
    hdr.msg_namelen = sa.addr_len() as _;
  }
  hdr.msg_iov = iov_ptr;
  hdr.msg_iovlen = 1;
  hdr_slot.write(hdr);
}

/// Reads the metadata of one received slot.
#[cfg(target_os = "linux")]
#[inline]
pub(super) fn take_recv_meta(
  hdr: &MsghdrX,
  sa: &mut SockAddrBuf,
  cap: usize,
) -> IoResult<UdpPktMeta> {
  decode_mmsg_meta(hdr, sa, cap)
}

/// Reads the metadata of one received slot.
#[cfg(not(target_os = "linux"))]
pub(super) fn take_recv_meta(
  hdr: &MsghdrX,
  sa: &mut SockAddrBuf,
  cap: usize,
) -> IoResult<UdpPktMeta> {
  // `hdr.msg_name` points at `sa`'s own storage, which the kernel filled, and
  // `msg_namelen` carries the length it wrote.
  sa.set_len(hdr.msg_namelen);
  let (gso_seg, ecn) = decode_cmsg(&hdr.hdr);
  Ok(UdpPktMeta {
    addr: sa.to_addr()?,
    len: hdr.datalen.min(cap),
    gso_seg,
    ecn,
    truncated: hdr.msg_flags & MSG_TRUNC != 0,
  })
}

/// Receives one datagram per prepared header with plain `recvmsg` calls.
///
/// This is the fallback of a batched loop when the batched symbol is absent or
/// rejected. The accepted prefix is reported even when the last call would
/// block or fail, because those datagrams were already delivered.
pub fn recv_msg_loop(fd: RawFd, hdr_li: &mut [MsghdrX]) -> Option<IoResult<usize>> {
  let mut got = 0;
  for msg in hdr_li {
    let n = match retry_eintr_size(|| {
      // The kernel writes the address, control and flag fields back through the
      // header, so a retry has to restore every value it was offered.
      let hdr = hdr_mut(msg);
      hdr.msg_namelen = size_of::<sockaddr_storage>() as _;
      hdr.msg_controllen = CTRL_BYTE_CNT as _;
      hdr.msg_flags = 0;
      // SAFETY: the header names one live vector entry, one live address buffer and
      // one live control buffer in the caller's frame, and `fd` is a live socket.
      unsafe { recvmsg(fd, from_mut(hdr), MSG_DONTWAIT) }
    }) {
      Ok(n) => n,
      Err(err) if would_block(&err) => {
        return if got == 0 { None } else { Some(Ok(got)) };
      }
      Err(err) => {
        return if got == 0 {
          Some(Err(err))
        } else {
          Some(Ok(got))
        };
      }
    };
    // A read-shut socket reports end of stream as a zero-byte message that
    // carries no source address, while a real zero-byte datagram always names
    // its sender. The prefix already received stays valid in the first case.
    if n == 0 && hdr(msg).msg_namelen == 0 {
      return Some(Ok(got));
    }
    // `recvmsg` does not maintain the trailing length, so the count it
    // returned is stored there to let one decoder serve both paths.
    set_datalen(msg, n);
    got += 1;
  }
  Some(Ok(got))
}

/// Sends one datagram per prepared header with plain `sendmsg` calls.
///
/// This is the fallback of a batched loop. The accepted prefix is reported even
/// when the last call would block, because those datagrams already left.
pub fn send_msg_loop<H: ReactorHost>(fd: RawFd, hdr_li: &[MsghdrX]) -> Option<IoResult<usize>> {
  for (sent, src) in hdr_li.iter().enumerate() {
    let mut msg = *src;
    loop {
      // SAFETY: the header names one live vector entry and one live destination
      // address in the caller's frame, and `fd` is a live socket.
      match retry_eintr_size(|| unsafe { sendmsg(fd, hdr_ptr(&msg), MSG_DONTWAIT | H::SEND_FLAG) })
      {
        Ok(_) => break,
        // A connected socket rejects an explicit destination, so the retry drops
        // it and reaches the peer the socket is already fixed to.
        Err(err) if err.raw_os_error() == Some(EISCONN) && !hdr(&msg).msg_name.is_null() => {
          let hdr = hdr_mut(&mut msg);
          hdr.msg_name = null_mut();
          hdr.msg_namelen = 0;
        }
        Err(err) if would_block(&err) => {
          return if sent == 0 { None } else { Some(Ok(sent)) };
        }
        Err(err) => {
          return if sent == 0 {
            Some(Err(err))
          } else {
            Some(Ok(sent))
          };
        }
      }
    }
  }
  Some(Ok(hdr_li.len()))
}
