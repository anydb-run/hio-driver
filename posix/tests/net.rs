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
  net::SockAddrBuf,
  net_ext::{set_linger, sock_linger},
};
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
