#![cfg(all(unix, feature = "net"))]

//! Address decoder tests of the shared socket buffer.

use std::{
  io,
  mem::size_of,
  net::SocketAddr,
  os::fd::{AsRawFd, FromRawFd, OwnedFd},
  time::Duration,
};

use hio_posix::{
  net::{SockAddrBuf, apply_sock_cfg, is_dual_stack_v6},
  net_ext::{set_linger, sock_linger},
};
use hio_trait::{Domain, SockCfg, SockType};
use libc::{sockaddr_in, sockaddr_in6, socklen_t};

/// Decodes `addr` while claiming the kernel wrote only `len` bytes.
fn with_len(addr: SocketAddr, len: socklen_t) -> io::Result<SocketAddr> {
  let mut buf = SockAddrBuf::from_addr(addr);
  buf.set_len(len);
  buf.to_addr().map_err(Into::into)
}

#[test]
fn from_addr_round_trips_every_variant() {
  for addr in [
    "127.0.0.1:8080"
      .parse::<SocketAddr>()
      .expect("bad v4 address"),
    "[::1]:8080".parse::<SocketAddr>().expect("bad v6 address"),
    "[fe80::1%4]:53"
      .parse::<SocketAddr>()
      .expect("bad scoped v6 address"),
  ] {
    let buf = SockAddrBuf::from_addr(addr);
    assert_eq!(buf.to_addr().expect("decoding failed"), addr);
  }
}

#[test]
fn addr_len_rejects_truncated_address() {
  let v4: SocketAddr = "127.0.0.1:80".parse().expect("bad v4 address");
  assert_eq!(
    with_len(v4, 0)
      .expect_err("zero length was accepted")
      .kind(),
    io::ErrorKind::InvalidData
  );
  assert_eq!(
    with_len(v4, size_of::<sockaddr_in>() as socklen_t - 1)
      .expect_err("truncated v4 length was accepted")
      .kind(),
    io::ErrorKind::InvalidData
  );
  let v6: SocketAddr = "[::1]:80".parse().expect("bad v6 address");
  assert_eq!(
    with_len(v6, size_of::<sockaddr_in6>() as socklen_t - 1)
      .expect_err("truncated v6 length was accepted")
      .kind(),
    io::ErrorKind::InvalidData
  );
}

#[test]
fn uninit_reports_an_unsupported_family() {
  let buf = SockAddrBuf::uninit();
  assert_eq!(
    buf
      .to_addr()
      .expect_err("an untouched buffer has no address")
      .kind(),
    io::ErrorKind::Unsupported
  );
}

#[test]
fn linger_round_trips_through_the_kernel() {
  // SAFETY: `socket` only reads its argument list and returns a fresh stream
  // descriptor or -1.
  let raw = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
  assert!(raw >= 0, "socket: {}", io::Error::last_os_error());
  // SAFETY: `raw` is a fresh descriptor this test owns, closed when it drops.
  let fd = unsafe { OwnedFd::from_raw_fd(raw) };
  let raw = fd.as_raw_fd();
  let dur = Duration::from_secs(5);
  set_linger(raw, Some(dur)).expect("setting a linger timeout failed");
  assert_eq!(
    sock_linger(raw).expect("reading a linger timeout failed"),
    Some(dur)
  );
  // A positive sub-second duration rounds up to one second instead of turning
  // into an abortive close.
  set_linger(raw, Some(Duration::from_millis(500))).expect("setting a sub-second linger failed");
  assert_eq!(
    sock_linger(raw).expect("reading a sub-second linger failed"),
    Some(Duration::from_secs(1))
  );
  // Only a zero duration maps to `l_linger = 0`.
  set_linger(raw, Some(Duration::ZERO)).expect("setting a zero linger failed");
  assert_eq!(
    sock_linger(raw).expect("reading a zero linger failed"),
    Some(Duration::ZERO)
  );
  set_linger(raw, None).expect("clearing the linger timeout failed");
  assert_eq!(
    sock_linger(raw).expect("reading a cleared linger timeout failed"),
    None
  );
}

#[cfg(target_vendor = "apple")]
#[test]
fn linger_units_match_the_native_second_option() {
  use libc::{SO_LINGER_SEC, SOL_SOCKET, getsockopt, linger, setsockopt, socklen_t};

  // Reads the native second-based option so the wrapper cannot hide a unit
  // mismatch by writing and reading the same constant.
  fn native_get(raw: i32) -> linger {
    let mut value = linger {
      l_onoff: 0,
      l_linger: 0,
    };
    let mut len = size_of::<linger>() as socklen_t;
    // SAFETY: `value` and `len` outlive the call and describe writable storage
    // of exactly the size the kernel expects for `SOL_SOCKET`/`SO_LINGER_SEC`.
    let rc = unsafe {
      getsockopt(
        raw,
        SOL_SOCKET,
        SO_LINGER_SEC,
        (&raw mut value).cast(),
        &raw mut len,
      )
    };
    assert_eq!(rc, 0, "getsockopt: {}", io::Error::last_os_error());
    value
  }

  // SAFETY: `socket` only reads its argument list and returns a fresh stream
  // descriptor or -1.
  let raw = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
  assert!(raw >= 0, "socket: {}", io::Error::last_os_error());
  // SAFETY: `raw` is a fresh descriptor this test owns, closed when it drops.
  let fd = unsafe { OwnedFd::from_raw_fd(raw) };
  let raw = fd.as_raw_fd();

  set_linger(raw, Some(Duration::from_secs(2))).expect("setting a linger timeout failed");
  let value = native_get(raw);
  assert_eq!((value.l_onoff, value.l_linger), (1, 2));

  let value = linger {
    l_onoff: 1,
    l_linger: 2,
  };
  // SAFETY: `value` is a fully initialized `linger` and its size matches the
  // length passed to the kernel.
  let rc = unsafe {
    setsockopt(
      raw,
      SOL_SOCKET,
      SO_LINGER_SEC,
      (&raw const value).cast(),
      size_of::<linger>() as socklen_t,
    )
  };
  assert_eq!(rc, 0, "setsockopt: {}", io::Error::last_os_error());
  assert_eq!(
    sock_linger(raw).expect("reading a native linger timeout failed"),
    Some(Duration::from_secs(2))
  );
}

#[test]
fn from_addr_for_maps_v4_only_when_dual_stack_v6() {
  let v4: SocketAddr = "127.0.0.1:8080".parse().expect("bad v4 address");

  let mapped = SockAddrBuf::from_addr_for(v4, true);
  assert_eq!(mapped.addr_len() as usize, size_of::<sockaddr_in6>());
  // SAFETY: `from_addr_for` wrote a complete `sockaddr_in6`.
  let family = i32::from(unsafe { (*mapped.as_ptr()).sa_family });
  assert_eq!(family, libc::AF_INET6);
  // Decoding normalizes `::ffff:127.0.0.1` back to canonical `SocketAddr::V4`.
  assert_eq!(mapped.to_addr().expect("mapped decode failed"), v4);

  let native_v4 = SockAddrBuf::from_addr_for(v4, false);
  assert_eq!(native_v4.addr_len() as usize, size_of::<sockaddr_in>());
  // SAFETY: `from_addr_for` wrote a complete `sockaddr_in`.
  let v4_family = i32::from(unsafe { (*native_v4.as_ptr()).sa_family });
  assert_eq!(v4_family, libc::AF_INET);
  assert_eq!(native_v4.to_addr().expect("v4 decode failed"), v4);

  let explicit_mapped: SocketAddr = "[::ffff:10.1.2.3]:443"
    .parse()
    .expect("bad mapped v6 address");
  let expected_v4: SocketAddr = "10.1.2.3:443".parse().expect("bad canonical v4");
  assert_eq!(
    SockAddrBuf::from_addr(explicit_mapped)
      .to_addr()
      .expect("explicit mapped decode failed"),
    expected_v4
  );

  let v6: SocketAddr = "[::1]:8080".parse().expect("bad v6 address");
  assert_eq!(
    SockAddrBuf::from_addr_for(v6, true)
      .to_addr()
      .expect("v6 decode failed"),
    v6
  );
  let scoped: SocketAddr = "[fe80::1%4]:53".parse().expect("bad scoped v6 address");
  assert_eq!(
    SockAddrBuf::from_addr_for(scoped, true)
      .to_addr()
      .expect("scoped v6 decode failed"),
    scoped
  );
}

#[cfg(target_os = "linux")]
#[test]
fn multi_source_sock_cfg_applies_reuseport_freebind_and_dont_frag() {
  use hio_posix::net::get_sock_opt_int;
  #[cfg(feature = "udp")]
  use hio_posix::net::is_dont_frag;

  // SAFETY: `socket` only reads its arguments and returns a fresh descriptor or -1.
  let raw_v4 = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
  assert!(raw_v4 >= 0, "v4 socket: {}", io::Error::last_os_error());
  // SAFETY: `raw_v4` is a fresh descriptor owned by this test.
  let fd_v4 = unsafe { OwnedFd::from_raw_fd(raw_v4) };
  let cfg_v4 = SockCfg::new()
    .with_reuse_addr_port()
    .with_freebind(true)
    .with_dont_frag(true);
  apply_sock_cfg(fd_v4.as_raw_fd(), Domain::V4, SockType::Dgram, &cfg_v4)
    .expect("apply v4 cfg failed");
  assert_eq!(
    get_sock_opt_int(fd_v4.as_raw_fd(), libc::SOL_SOCKET, libc::SO_REUSEPORT)
      .expect("SO_REUSEPORT"),
    1
  );
  assert_eq!(
    get_sock_opt_int(fd_v4.as_raw_fd(), libc::IPPROTO_IP, libc::IP_FREEBIND).expect("IP_FREEBIND"),
    1
  );
  assert_eq!(
    get_sock_opt_int(fd_v4.as_raw_fd(), libc::IPPROTO_IP, libc::IP_MTU_DISCOVER)
      .expect("IP_MTU_DISCOVER"),
    libc::IP_PMTUDISC_PROBE
  );
  #[cfg(feature = "udp")]
  assert!(is_dont_frag(fd_v4.as_raw_fd(), Domain::V4));
  assert!(!is_dual_stack_v6(fd_v4.as_raw_fd(), Domain::V4));

  // SAFETY: `socket` only reads its arguments and returns a fresh descriptor or -1.
  let raw_v6 = unsafe { libc::socket(libc::AF_INET6, libc::SOCK_DGRAM, 0) };
  if raw_v6 < 0 {
    let err = io::Error::last_os_error();
    if err.raw_os_error() == Some(libc::EAFNOSUPPORT) {
      return;
    }
    panic!("v6 socket: {err}");
  }
  // SAFETY: `raw_v6` is a fresh descriptor owned by this test.
  let fd_v6 = unsafe { OwnedFd::from_raw_fd(raw_v6) };
  let cfg_v6 = SockCfg::new()
    .with_reuse_addr_port()
    .with_freebind(true)
    .with_dont_frag(true)
    .with_v6_only(Some(false));
  apply_sock_cfg(fd_v6.as_raw_fd(), Domain::V6, SockType::Dgram, &cfg_v6)
    .expect("apply v6 dual-stack cfg failed");
  assert_eq!(
    get_sock_opt_int(fd_v6.as_raw_fd(), libc::SOL_SOCKET, libc::SO_REUSEPORT)
      .expect("v6 SO_REUSEPORT"),
    1
  );
  assert_eq!(
    get_sock_opt_int(fd_v6.as_raw_fd(), libc::IPPROTO_IPV6, libc::IPV6_V6ONLY)
      .expect("IPV6_V6ONLY"),
    0
  );
  assert_eq!(
    get_sock_opt_int(fd_v6.as_raw_fd(), libc::IPPROTO_IPV6, libc::IPV6_FREEBIND)
      .expect("IPV6_FREEBIND"),
    1
  );
  assert_eq!(
    get_sock_opt_int(fd_v6.as_raw_fd(), libc::IPPROTO_IPV6, libc::IPV6_DONTFRAG)
      .expect("IPV6_DONTFRAG"),
    1
  );
  assert!(is_dual_stack_v6(fd_v6.as_raw_fd(), Domain::V6));
  #[cfg(feature = "udp")]
  assert!(is_dont_frag(fd_v6.as_raw_fd(), Domain::V6));
}
