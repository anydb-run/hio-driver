//! Portable socket tuning, `FIONREAD` inspection and scatter/gather limits.
//!
//! Every helper takes a raw descriptor so the Linux and Darwin backends share
//! one implementation of the option round-trips, and the layout assertions pin
//! the scatter/gather view to the kernel `iovec` so a caller may hand a slice
//! table to `recvmsg`/`sendmsg` without a copy.

#[cfg(target_os = "linux")]
use std::{
  mem::{MaybeUninit, zeroed},
  ptr::null_mut,
};
use std::{
  mem::{align_of, size_of},
  net::{Ipv4Addr, SocketAddr},
  os::fd::RawFd,
  time::Duration,
};

#[cfg(target_os = "linux")]
use hio_trait::UdpPktMeta;
use hio_trait::{
  IoError, IoResult, IoSliceMutRaw, IoSliceRaw, SockKeepAlive, TXT_OPT_RANGE, assert_align,
  assert_size,
};
#[cfg(not(target_vendor = "apple"))]
use libc::SO_LINGER as LINGER_OPT;
// Apple kernels measure `SO_LINGER` in clock ticks; `SO_LINGER_SEC` keeps the
// public interface in seconds on every target.
#[cfg(target_vendor = "apple")]
use libc::SO_LINGER_SEC as LINGER_OPT;
#[cfg(target_os = "macos")]
use libc::TCP_KEEPALIVE as TCP_IDLE_OPT;
#[cfg(not(target_os = "macos"))]
use libc::TCP_KEEPIDLE as TCP_IDLE_OPT;
use libc::{
  CMSG_DATA, CMSG_FIRSTHDR, CMSG_LEN, CMSG_NXTHDR, ENOPROTOOPT, ENOTCONN, ENOTSUP, EOPNOTSUPP,
  FIONREAD, IP_ADD_MEMBERSHIP, IP_DROP_MEMBERSHIP, IP_RECVTOS, IP_TOS, IP_TTL, IPPROTO_IP,
  IPPROTO_IPV6, IPPROTO_TCP, IPV6_RECVTCLASS, IPV6_TCLASS, SO_BROADCAST, SO_KEEPALIVE, SOL_SOCKET,
  TCP_KEEPINTVL, c_int, cmsghdr, getpeername, in_addr, ioctl, iovec, ip_mreq, linger, msghdr,
};
#[cfg(target_os = "linux")]
use libc::{
  CMSG_SPACE, EINVAL, EIO, EPERM, MSG_DONTWAIT, MSG_TRUNC, SOL_UDP, c_uint, mmsghdr, recvmmsg,
  sendmmsg,
};

#[cfg(target_os = "linux")]
use crate::err::{retry_eintr, would_block};
use crate::{
  err::{invalid_input, last_os_err},
  net::{SockAddrBuf, get_sock_opt, get_sock_opt_int, set_sock_opt, set_sock_opt_int},
};

assert_size!(IoSliceRaw, size_of::<iovec>());
assert_align!(IoSliceRaw, align_of::<iovec>());
assert_size!(IoSliceMutRaw, size_of::<iovec>());
assert_align!(IoSliceMutRaw, align_of::<iovec>());

/// Largest number of entries one scatter/gather call may carry.
pub use crate::MAX_IOV_CNT;

/// Whether `err` reports that the socket does not implement an option.
fn opt_unsupported(err: &IoError) -> bool {
  matches!(
    err.raw_os_error(),
    Some(code) if code == ENOPROTOOPT || code == ENOTSUP || code == EOPNOTSUPP
  )
}

/// Builds one overflow error for a socket option value.
fn opt_overflow() -> IoError {
  invalid_input(TXT_OPT_RANGE)
}

/// `TCP_KEEPCNT` socket option helpers converged behind one platform switch.
mod keepcnt {
  use std::os::fd::RawFd;

  use hio_trait::IoResult;
  use libc::c_int;

  #[cfg(any(
    target_os = "linux",
    target_os = "android",
    target_os = "freebsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "netbsd"
  ))]
  mod imp {
    use libc::{IPPROTO_TCP, TCP_KEEPCNT};

    use super::*;
    use crate::net_ext::{get_sock_opt_int, opt_unsupported, set_sock_opt_int};

    /// Reads `TCP_KEEPCNT` on targets that define it.
    pub(in crate::net_ext) fn get(fd: RawFd) -> IoResult<Option<u32>> {
      match get_sock_opt_int(fd, IPPROTO_TCP, TCP_KEEPCNT) {
        Ok(v) if v > 0 => Ok(Some(v as u32)),
        Ok(_) => Ok(None),
        Err(err) if opt_unsupported(&err) => Ok(None),
        Err(err) => Err(err),
      }
    }

    /// Validates and applies `TCP_KEEPCNT` when requested on supported targets.
    pub(in crate::net_ext) fn set(fd: RawFd, cnt: c_int) -> IoResult<()> {
      set_sock_opt_int(fd, IPPROTO_TCP, TCP_KEEPCNT, cnt)
    }
  }

  #[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "freebsd",
    target_os = "macos",
    target_os = "ios",
    target_os = "netbsd"
  )))]
  mod imp {
    use super::*;

    /// Returns `None` on targets without `TCP_KEEPCNT`.
    pub(in crate::net_ext) fn get(_fd: RawFd) -> IoResult<Option<u32>> {
      Ok(None)
    }

    /// Ignores `TCP_KEEPCNT` on targets whose kernel does not define it.
    pub(in crate::net_ext) fn set(_fd: RawFd, _cnt: c_int) -> IoResult<()> {
      Ok(())
    }
  }

  pub(super) use imp::{get, set};
}

/// Reads the keep-alive schedule of `fd`.
///
/// A non-TCP socket rejects the idle and interval options; both then report
/// zero instead of failing, because the enable flag is still meaningful.
pub fn sock_keepalive(fd: RawFd) -> IoResult<SockKeepAlive> {
  let enabled = get_sock_opt_int(fd, SOL_SOCKET, SO_KEEPALIVE)? != 0;
  let idle_sec = match get_sock_opt_int(fd, IPPROTO_TCP, TCP_IDLE_OPT) {
    Ok(v) => v as u32,
    Err(err) if opt_unsupported(&err) => 0,
    Err(err) => return Err(err),
  };
  let interval_sec = match get_sock_opt_int(fd, IPPROTO_TCP, TCP_KEEPINTVL) {
    Ok(v) => v as u32,
    Err(err) if opt_unsupported(&err) => 0,
    Err(err) => return Err(err),
  };
  let probe_cnt = keepcnt::get(fd)?;
  Ok(SockKeepAlive {
    enabled,
    idle_sec,
    interval_sec,
    probe_cnt,
  })
}

/// Applies the keep-alive schedule in `cfg` to `fd`.
pub fn set_keepalive(fd: RawFd, cfg: SockKeepAlive) -> IoResult<()> {
  // Every value must fit the kernel integer before any option changes, so a
  // rejected schedule leaves the socket untouched.
  let idle = c_int::try_from(cfg.idle_sec).map_err(|_| opt_overflow())?;
  let interval = c_int::try_from(cfg.interval_sec).map_err(|_| opt_overflow())?;
  let probe_cnt = cfg
    .probe_cnt
    .map(|cnt| c_int::try_from(cnt).map_err(|_| opt_overflow()))
    .transpose()?;
  set_sock_opt_int(fd, SOL_SOCKET, SO_KEEPALIVE, c_int::from(cfg.enabled))?;
  if cfg.idle_sec > 0 {
    set_sock_opt_int(fd, IPPROTO_TCP, TCP_IDLE_OPT, idle)?;
  }
  if cfg.interval_sec > 0 {
    set_sock_opt_int(fd, IPPROTO_TCP, TCP_KEEPINTVL, interval)?;
  }
  if let Some(cnt) = probe_cnt {
    keepcnt::set(fd, cnt)?;
  }
  Ok(())
}

/// Sets `TCP_USER_TIMEOUT`, the oldest unacknowledged data the kernel tolerates.
///
/// Linux and Android express the timeout in milliseconds; a non-zero
/// sub-millisecond duration rounds up to `1` ms instead of disabling the timer,
/// and other targets report [`ErrorKind::Unsupported`](hio_trait::ErrorKind::Unsupported).
#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn set_tcp_user_timeout(fd: RawFd, dur: Duration) -> IoResult<()> {
  // The kernel field is a signed millisecond count, so a longer duration clamps
  // instead of overflowing.
  let ms = if dur.is_zero() {
    0
  } else {
    dur.as_millis().max(1).min(c_int::MAX as u128) as c_int
  };
  set_sock_opt_int(fd, IPPROTO_TCP, libc::TCP_USER_TIMEOUT, ms)
}

/// Sets `TCP_USER_TIMEOUT` on a target whose kernel does not define it.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
pub fn set_tcp_user_timeout(_fd: RawFd, _dur: Duration) -> IoResult<()> {
  Err(IoError::new(hio_trait::ErrorKind::Unsupported))
}

/// Reads the `SO_LINGER` timeout of `fd`.
pub fn sock_linger(fd: RawFd) -> IoResult<Option<Duration>> {
  // SAFETY: `linger` is a plain C structure that is valid when zeroed, and the
  // kernel writes exactly one value of that layout through the pointer.
  let value: linger = get_sock_opt(fd, SOL_SOCKET, LINGER_OPT)?;
  if value.l_onoff == 0 {
    Ok(None)
  } else {
    Ok(Some(Duration::from_secs(value.l_linger as u64)))
  }
}

/// Applies the `SO_LINGER` timeout `dur` to `fd`.
pub fn set_linger(fd: RawFd, dur: Option<Duration>) -> IoResult<()> {
  let value = match dur {
    None => linger {
      l_onoff: 0,
      l_linger: 0,
    },
    // A non-zero sub-second duration rounds up to 1 s: the kernel reads
    // `l_linger == 0` with `l_onoff != 0` as an abortive close, so zero must
    // stay reserved for `Duration::ZERO`.
    Some(dur) => linger {
      l_onoff: 1,
      l_linger: if dur.is_zero() {
        0
      } else {
        c_int::try_from(dur.as_secs().max(1)).map_err(|_| opt_overflow())?
      },
    },
  };
  set_sock_opt(fd, SOL_SOCKET, LINGER_OPT, &value)
}

/// Reads whether `SO_BROADCAST` is enabled on `fd`.
pub fn sock_broadcast(fd: RawFd) -> IoResult<bool> {
  Ok(get_sock_opt_int(fd, SOL_SOCKET, SO_BROADCAST)? != 0)
}

/// Sets `SO_BROADCAST` on `fd`.
pub fn set_broadcast(fd: RawFd, enabled: bool) -> IoResult<()> {
  set_sock_opt_int(fd, SOL_SOCKET, SO_BROADCAST, c_int::from(enabled))
}

/// Reads the `IP_TTL` hop limit of `fd`.
pub fn sock_ip_ttl(fd: RawFd) -> IoResult<u32> {
  Ok(get_sock_opt_int(fd, IPPROTO_IP, IP_TTL)? as u32)
}

/// Sets the `IP_TTL` hop limit of `fd`.
pub fn set_ip_ttl(fd: RawFd, ttl: u32) -> IoResult<()> {
  let value = c_int::try_from(ttl).map_err(|_| opt_overflow())?;
  set_sock_opt_int(fd, IPPROTO_IP, IP_TTL, value)
}

/// Joins IPv4 multicast `group` through local interface `iface`.
pub fn sock_join_multicast_v4(fd: RawFd, group: Ipv4Addr, iface: Ipv4Addr) -> IoResult<()> {
  multicast_membership(fd, IP_ADD_MEMBERSHIP, group, iface)
}

/// Leaves IPv4 multicast `group` on local interface `iface`.
pub fn sock_leave_multicast_v4(fd: RawFd, group: Ipv4Addr, iface: Ipv4Addr) -> IoResult<()> {
  multicast_membership(fd, IP_DROP_MEMBERSHIP, group, iface)
}

/// Applies one IPv4 multicast membership change.
fn multicast_membership(fd: RawFd, opt: c_int, group: Ipv4Addr, iface: Ipv4Addr) -> IoResult<()> {
  let req = ip_mreq {
    imr_multiaddr: in_addr {
      s_addr: u32::from_ne_bytes(group.octets()),
    },
    imr_interface: in_addr {
      s_addr: u32::from_ne_bytes(iface.octets()),
    },
  };
  set_sock_opt(fd, IPPROTO_IP, opt, &req)
}

/// Readable byte count queued on `fd` (`FIONREAD`).
pub fn sock_fionread(fd: RawFd) -> IoResult<usize> {
  let mut avail: c_int = 0;
  // SAFETY: `FIONREAD` writes exactly one readable byte count through `avail`.
  let res = unsafe { ioctl(fd, FIONREAD as _, &raw mut avail) };
  if res < 0 {
    Err(last_os_err())
  } else {
    Ok(avail as usize)
  }
}

/// Peer `fd` is connected to, or `None` when it has no fixed peer.
pub fn sock_peer(fd: RawFd) -> IoResult<Option<SocketAddr>> {
  let mut sa = SockAddrBuf::uninit();
  // SAFETY: `sa` owns one address-sized buffer and reports that capacity, so
  // the kernel writes at most one address into it.
  let res = unsafe { getpeername(fd, sa.as_mut_ptr(), sa.len_mut()) };
  if res < 0 {
    let err = last_os_err();
    return if err.raw_os_error() == Some(ENOTCONN) {
      Ok(None)
    } else {
      Err(err)
    };
  }
  sa.to_addr().map(Some)
}

/// Whether `lhs` and `rhs` name the same endpoint.
///
/// A dual-stack socket reports an IPv4 peer in its IPv4-mapped IPv6 form, so
/// that spelling and the plain IPv4 one name the same peer.
pub fn same_sock_addr(lhs: SocketAddr, rhs: SocketAddr) -> bool {
  if lhs == rhs {
    return true;
  }
  match (lhs, rhs) {
    (SocketAddr::V6(left), SocketAddr::V6(right)) => {
      // Only a mapped pair may be compared through its IPv4 form; two plain
      // IPv6 addresses both map to `None`, so the full address must decide.
      let left_v4 = left.ip().to_ipv4_mapped();
      let right_v4 = right.ip().to_ipv4_mapped();
      left.port() == right.port()
        && left.scope_id() == right.scope_id()
        && match (left_v4, right_v4) {
          (Some(left), Some(right)) => left == right,
          _ => left.ip() == right.ip(),
        }
    }
    (SocketAddr::V6(v6), SocketAddr::V4(v4)) | (SocketAddr::V4(v4), SocketAddr::V6(v6)) => {
      v6.port() == v4.port() && v6.ip().to_ipv4_mapped() == Some(*v4.ip())
    }
    _ => false,
  }
}

/// Datagrams one batched UDP call may carry.
pub const BATCH_MAX: usize = 64;

/// 64-bit words reserved for the ancillary data of one message.
pub const CTRL_WORD_CNT: usize = 8;

/// Bytes reserved for the ancillary data of one message.
pub const CTRL_BYTE_CNT: usize = CTRL_WORD_CNT * size_of::<u64>();

/// Bits of the traffic-class byte that carry the ECN code point.
pub const ECN_MASK: u8 = 0x03;

/// `SOL_UDP` send segmentation offload option.
#[cfg(target_os = "linux")]
pub const UDP_SEGMENT: c_int = 103;

/// `SOL_UDP` receive coalescing option.
#[cfg(target_os = "linux")]
pub const UDP_GRO: c_int = 104;

/// Segment size used to probe `UDP_SEGMENT` support.
#[cfg(target_os = "linux")]
pub const GSO_PROBE_SEG: c_int = 1400;

/// Cached state before the `UDP_SEGMENT` probe ran.
#[cfg(target_os = "linux")]
pub const GSO_UNKNOWN: u8 = 0;

/// Cached state when the `UDP_SEGMENT` probe succeeded.
#[cfg(target_os = "linux")]
pub const GSO_OK: u8 = 1;

/// Cached state when `UDP_SEGMENT` was rejected or disabled.
#[cfg(target_os = "linux")]
pub const GSO_OFF: u8 = 2;

/// Cached state when the probe succeeded but the neutral reset failed.
///
/// The kernel keeps segmenting at [`GSO_PROBE_SEG`] and the option can no
/// longer be reverted, so every later send reports exactly that size as its
/// largest segment and offload counts as disabled.
#[cfg(target_os = "linux")]
pub const GSO_STUCK: u8 = 3;

const _: () = assert!(CTRL_BYTE_CNT >= size_of::<cmsghdr>() + size_of::<c_int>());

/// Converts `MSG_*` flags to the type `recvmmsg`/`sendmmsg` take.
///
/// glibc declares the flag argument as `c_int` while musl declares it as
/// `c_uint`, so the conversion disappears at compile time.
#[cfg(all(target_os = "linux", target_env = "musl"))]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_uint {
  flag as c_uint
}

#[cfg(all(target_os = "linux", not(target_env = "musl")))]
#[inline]
const fn mmsg_flag(flag: c_int) -> c_int {
  flag
}

/// Fills one receive `mmsghdr`, its vector entry and its address buffer.
#[cfg(target_os = "linux")]
#[inline]
pub fn fill_recv_mmsg(
  hdr_slot: &mut MaybeUninit<mmsghdr>,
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
  // SAFETY: `mmsghdr` is a plain C struct valid when zeroed; every field the
  // kernel reads is assigned below.
  let mut hdr: mmsghdr = unsafe { zeroed() };
  hdr.msg_hdr.msg_name = sa.as_mut_ptr().cast();
  hdr.msg_hdr.msg_namelen = sa.addr_len();
  hdr.msg_hdr.msg_iov = iov_ptr;
  hdr.msg_hdr.msg_iovlen = 1 as _;
  hdr.msg_hdr.msg_control = ctrl.cast();
  hdr.msg_hdr.msg_controllen = CTRL_BYTE_CNT as _;
  hdr_slot.write(hdr);
}

/// Fills one send `mmsghdr` and its vector entry from raw parts.
///
/// `sa` is `None` on a connected socket whose destination is the fixed peer: a
/// named destination makes the kernel answer `EISCONN` once per call before a
/// retry drops it, so the cheaper address-less header sends the same datagram.
#[cfg(target_os = "linux")]
#[inline]
pub fn fill_send_mmsg(
  hdr_slot: &mut MaybeUninit<mmsghdr>,
  iov_slot: &mut MaybeUninit<iovec>,
  pkt: IoSliceRaw,
  sa: Option<&SockAddrBuf>,
) {
  let iov_ptr = iov_slot.write(iovec {
    iov_base: pkt.ptr.cast_mut().cast(),
    iov_len: pkt.len,
  });
  // SAFETY: `mmsghdr` is a plain C struct valid when zeroed; every field the
  // kernel reads is assigned below.
  let mut hdr: mmsghdr = unsafe { zeroed() };
  if let Some(sa) = sa {
    hdr.msg_hdr.msg_name = sa.as_ptr().cast_mut().cast();
    hdr.msg_hdr.msg_namelen = sa.addr_len();
  }
  hdr.msg_hdr.msg_iov = iov_ptr;
  hdr.msg_hdr.msg_iovlen = 1 as _;
  hdr_slot.write(hdr);
}

/// Receives up to `hdr_li.len()` datagrams with one non-blocking `recvmmsg`.
///
/// `None` is returned strictly when the kernel reports `WouldBlock`; every
/// other outcome, including a real error, comes back as `Some`.
#[cfg(target_os = "linux")]
pub fn recv_mmsg_batch(fd: RawFd, hdr_li: &mut [mmsghdr]) -> Option<IoResult<usize>> {
  match retry_eintr(|| {
    // SAFETY: `hdr_li` holds one initialized header per message, each naming
    // live vectors, address storage and control buffers in the caller's frame.
    unsafe {
      recvmmsg(
        fd,
        hdr_li.as_mut_ptr(),
        hdr_li.len() as c_uint,
        mmsg_flag(MSG_DONTWAIT),
        null_mut(),
      )
    }
  }) {
    Ok(n) => Some(Ok(n as usize)),
    Err(err) if would_block(&err) => None,
    Err(err) => Some(Err(err)),
  }
}

/// Sends `hdr_li.len()` datagrams with one non-blocking `sendmmsg`.
///
/// `None` is returned strictly when the kernel reports `WouldBlock`; every
/// other outcome, including a real error, comes back as `Some`.
#[cfg(target_os = "linux")]
pub fn send_mmsg_batch(fd: RawFd, hdr_li: &mut [mmsghdr], flags: c_int) -> Option<IoResult<usize>> {
  match retry_eintr(|| {
    // SAFETY: `hdr_li` holds one initialized header per message, and the
    // exclusive slice lets `sendmmsg` write each `msg_len` back.
    unsafe {
      sendmmsg(
        fd,
        hdr_li.as_mut_ptr(),
        hdr_li.len() as c_uint,
        mmsg_flag(flags),
      )
    }
  }) {
    Ok(n) => Some(Ok(n as usize)),
    Err(err) if would_block(&err) => None,
    Err(err) => Some(Err(err)),
  }
}

/// Decodes the address, length and ancillary metadata of one received slot.
#[cfg(target_os = "linux")]
#[inline]
pub fn decode_mmsg_meta(hdr: &mmsghdr, sa: &mut SockAddrBuf, cap: usize) -> IoResult<UdpPktMeta> {
  // The kernel wrote the source address through `msg_name`, which points at
  // `sa`'s storage, and reported its length in `msg_namelen`.
  sa.set_len(hdr.msg_hdr.msg_namelen);
  let (gso_seg, ecn) = decode_cmsg(&hdr.msg_hdr);
  Ok(UdpPktMeta {
    addr: sa.to_addr()?,
    len: (hdr.msg_len as usize).min(cap),
    gso_seg,
    ecn,
    truncated: hdr.msg_hdr.msg_flags & MSG_TRUNC != 0,
  })
}

/// Whether `err` reports that the kernel rejected segmentation offload.
#[cfg(target_os = "linux")]
#[inline]
pub fn is_gso_err(err: &IoError) -> bool {
  matches!(
    err.raw_os_error(),
    Some(EINVAL | EIO | ENOPROTOOPT | EPERM | EOPNOTSUPP)
  )
}

/// Reads `UDP_GRO` segment size and ECN code point from ancillary data.
///
/// Absent ancillary messages report zero, and a malformed payload is ignored
/// instead of reading outside the control buffer the kernel filled.
pub fn decode_cmsg(msg: &msghdr) -> (u16, u8) {
  #[cfg(target_os = "linux")]
  let mut gso_seg = 0u16;
  #[cfg(not(target_os = "linux"))]
  let gso_seg = 0u16;
  let mut ecn = 0u8;
  // SAFETY: `CMSG_LEN(0)` only computes the aligned header length and reads no
  // memory.
  let head_len = unsafe { CMSG_LEN(0) } as usize;
  let base = msg.msg_control.cast::<u8>();
  let total: usize = msg.msg_controllen as _;
  // SAFETY: `msg` describes a control buffer the kernel filled, so the first
  // message pointer is either null or inside that buffer.
  let mut cmsg = unsafe { CMSG_FIRSTHDR(msg) };
  while !cmsg.is_null() {
    // SAFETY: `cmsg` names one ancillary header inside the control buffer, so
    // its declared length is readable.
    let cmsg_len = unsafe { (*cmsg).cmsg_len } as usize;
    let off = cmsg.cast::<u8>().addr().wrapping_sub(base.addr());
    // A truncated or malformed message must never hand out a payload range that
    // reaches past the buffer the kernel filled.
    if cmsg_len < head_len || off.saturating_add(cmsg_len) > total {
      break;
    }
    // SAFETY: the bound above proves the whole message, header included, lies
    // inside the control buffer, so its fields and payload are readable.
    let (level, kind, data) = unsafe {
      (
        (*cmsg).cmsg_level,
        (*cmsg).cmsg_type,
        CMSG_DATA(cmsg).cast_const(),
      )
    };
    let payload = cmsg_len - head_len;
    match (level, kind) {
      #[cfg(target_os = "linux")]
      (SOL_UDP, UDP_GRO) => {
        if payload >= size_of::<c_int>() {
          // SAFETY: payload has at least one `c_int`, read unaligned.
          let val = unsafe { data.cast::<c_int>().read_unaligned() };
          gso_seg = val.clamp(0, c_int::from(u16::MAX)) as u16;
        } else if payload >= size_of::<u16>() {
          // SAFETY: payload has at least one `u16`, read unaligned.
          gso_seg = unsafe { data.cast::<u16>().read_unaligned() };
        }
      }
      (IPPROTO_IP, IP_TOS | IP_RECVTOS) | (IPPROTO_IPV6, IPV6_TCLASS | IPV6_RECVTCLASS) => {
        if payload >= size_of::<c_int>() {
          // SAFETY: payload has at least one `c_int`, read unaligned.
          let tos = unsafe { data.cast::<c_int>().read_unaligned() } as u8;
          ecn = tos & ECN_MASK;
        } else if payload >= 1 {
          // SAFETY: the payload holds at least one byte.
          ecn = unsafe { *data } & ECN_MASK;
        }
      }
      _ => {}
    }
    // SAFETY: `msg` and `cmsg` still describe the same control buffer.
    cmsg = unsafe { CMSG_NXTHDR(msg, cmsg) };
  }
  (gso_seg, ecn)
}

/// Writes one `SOL_UDP`/`UDP_SEGMENT` ancillary message into `ctrl`.
///
/// Returns the number of control bytes the kernel must be told about.
#[cfg(target_os = "linux")]
pub fn put_seg_cmsg(ctrl: &mut [u64; CTRL_WORD_CNT], seg_size: u16) -> usize {
  let cmsg = ctrl.as_mut_ptr().cast::<cmsghdr>();
  // SAFETY: `ctrl` is `u64`-aligned with `CTRL_BYTE_CNT >= 64` bytes, so this
  // message and its payload fit inside it.
  unsafe {
    (*cmsg).cmsg_len = CMSG_LEN(size_of::<u16>() as c_uint) as _;
    (*cmsg).cmsg_level = SOL_UDP;
    (*cmsg).cmsg_type = UDP_SEGMENT;
    CMSG_DATA(cmsg).cast::<u16>().write_unaligned(seg_size);
    CMSG_SPACE(size_of::<u16>() as c_uint) as usize
  }
}
