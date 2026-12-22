use std::{
  mem::size_of,
  net::{Ipv4Addr, SocketAddr, SocketAddrV4},
  pin::pin,
  ptr,
  task::{Context, Poll, Waker},
};

use hio_trait::{Domain, DriverCfg, NetDriver, SockCfg, SockType, UdpDriver};
use windows_sys::Win32::Networking::WinSock::{IPPROTO_UDP, UDP_COALESCED_INFO, UDP_SEND_MSG_SIZE};

use super::{
  CMSGHDR, CTRL_DATA_OFF, CTRL_WORD_CNT, IP_TOS, IPPROTO_IP, IPPROTO_IPV6, IPV6_TCLASS, WSABUF,
  WSAMSG, cmsg_align, cmsg_len, cmsg_space, decode_ctrl, put_u32_cmsg,
};
use crate::{iocp::WinDriver, net::WinSock};

/// Binds one IPv4 datagram socket to an ephemeral loopback port.
fn bound_v4(driver: &WinDriver) -> (WinSock, SocketAddr) {
  let loopback = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0));
  let unbound = driver
    .sock_open(Domain::V4, SockType::Dgram, &SockCfg::new())
    .expect("open a datagram socket");
  let sock = driver
    .sock_adopt(unbound)
    .expect("adopt the datagram socket");
  driver.udp_bind(&sock, loopback).expect("bind loopback");
  let addr = driver
    .udp_local_addr(&sock)
    .expect("read the local address");
  (sock, addr)
}

/// Builds one message header over `len` bytes of `ctrl`.
fn msg_of(ctrl: &mut [u64; CTRL_WORD_CNT], len: usize) -> WSAMSG {
  WSAMSG {
    name: ptr::null_mut(),
    namelen: 0,
    lpBuffers: ptr::null_mut(),
    dwBufferCount: 0,
    Control: WSABUF {
      len: len as u32,
      buf: ctrl.as_mut_ptr().cast(),
    },
    dwFlags: 0,
  }
}

/// Reads the header of the first control message.
fn head_of(ctrl: &[u64; CTRL_WORD_CNT]) -> CMSGHDR {
  // SAFETY: the buffer starts with one header the encoder wrote.
  unsafe { ctrl.as_ptr().cast::<CMSGHDR>().read_unaligned() }
}

/// Reads the `u32` payload of the first control message.
fn value_of(ctrl: &[u64; CTRL_WORD_CNT]) -> u32 {
  // SAFETY: the payload follows the header at the aligned data offset.
  unsafe {
    ctrl
      .as_ptr()
      .cast::<u8>()
      .add(CTRL_DATA_OFF)
      .cast::<u32>()
      .read_unaligned()
  }
}

#[test]
fn layout_matches_windows_macro() {
  assert_eq!(CTRL_DATA_OFF, 16);
  assert_eq!(cmsg_len(4), 20);
  assert_eq!(cmsg_space(4), 24);
}

#[test]
fn encode_writes_one_u32_message() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let len = put_u32_cmsg(&mut ctrl, IPPROTO_UDP, UDP_SEND_MSG_SIZE, 1400);
  assert_eq!(len, 24);
  let hdr = head_of(&ctrl);
  assert_eq!(hdr.cmsg_len, 20);
  assert_eq!(hdr.cmsg_level, IPPROTO_UDP);
  assert_eq!(hdr.cmsg_type, UDP_SEND_MSG_SIZE);
  assert_eq!(value_of(&ctrl), 1400);
}

#[test]
fn decode_reads_the_coalesced_size() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let len = put_u32_cmsg(&mut ctrl, IPPROTO_UDP, UDP_COALESCED_INFO as i32, 1200);
  let msg = msg_of(&mut ctrl, len);
  assert_eq!(decode_ctrl(&msg), (1200, 0));
}

#[test]
fn decode_clamps_the_coalesced_size() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let len = put_u32_cmsg(
    &mut ctrl,
    IPPROTO_UDP,
    UDP_COALESCED_INFO as i32,
    u32::from(u16::MAX) + 1,
  );
  let msg = msg_of(&mut ctrl, len);
  assert_eq!(decode_ctrl(&msg), (u16::MAX, 0));
}

#[test]
fn decode_reads_the_ecn_bits() {
  for (level, kind) in [(IPPROTO_IP, IP_TOS), (IPPROTO_IPV6, IPV6_TCLASS)] {
    let mut ctrl = [0u64; CTRL_WORD_CNT];
    let len = put_u32_cmsg(&mut ctrl, level, kind, 0xab);
    let msg = msg_of(&mut ctrl, len);
    assert_eq!(decode_ctrl(&msg), (0, 0xab & 0x03));
  }
}

/// Writes one `u32` message at byte offset `off` of `ctrl`.
///
/// The offset is the one the decoder steps to, which is only eight-aligned on
/// a 64-bit target, so the header is written unaligned.
fn put_msg_at(
  ctrl: &mut [u64; CTRL_WORD_CNT],
  off: usize,
  level: i32,
  kind: i32,
  val: u32,
) -> usize {
  // SAFETY: `off` starts a message inside `ctrl`, and one header with its
  // four-byte payload stays inside the buffer.
  unsafe {
    let base = ctrl.as_mut_ptr().cast::<u8>().add(off);
    base.cast::<CMSGHDR>().write_unaligned(CMSGHDR {
      cmsg_len: cmsg_len(size_of::<u32>()),
      cmsg_level: level,
      cmsg_type: kind,
    });
    base.add(CTRL_DATA_OFF).cast::<u32>().write_unaligned(val);
  }
  cmsg_space(size_of::<u32>())
}

#[test]
fn decode_walks_every_control_message() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let second_off = cmsg_align(cmsg_len(size_of::<u32>()));
  put_msg_at(&mut ctrl, 0, IPPROTO_UDP, UDP_COALESCED_INFO as i32, 900);
  let second = put_msg_at(&mut ctrl, second_off, IPPROTO_IP, IP_TOS, 0x03);
  let msg = msg_of(&mut ctrl, second_off + second);
  assert_eq!(decode_ctrl(&msg), (900, 3));
}

#[test]
fn decode_skips_an_unknown_message() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let second_off = cmsg_align(cmsg_len(size_of::<u32>()));
  put_msg_at(&mut ctrl, 0, 0x7fff, 0x7fff, 5);
  let second = put_msg_at(
    &mut ctrl,
    second_off,
    IPPROTO_UDP,
    UDP_COALESCED_INFO as i32,
    700,
  );
  let msg = msg_of(&mut ctrl, second_off + second);
  assert_eq!(decode_ctrl(&msg), (700, 0));
}

#[test]
fn decode_ignores_a_short_buffer() {
  for len in [0usize, 4, CTRL_DATA_OFF - 1] {
    let mut ctrl = [0u64; CTRL_WORD_CNT];
    let msg = msg_of(&mut ctrl, len);
    assert_eq!(decode_ctrl(&msg), (0, 0));
  }
}

#[test]
fn decode_ignores_a_header_below_the_data_offset() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let _ = put_u32_cmsg(&mut ctrl, IPPROTO_UDP, UDP_COALESCED_INFO as i32, 900);
  // A corrupt length that does not even cover the header must stop the walk
  // instead of reading a payload that is not there.
  // SAFETY: the buffer starts with the header the encoder wrote.
  unsafe {
    ctrl.as_mut_ptr().cast::<CMSGHDR>().write(CMSGHDR {
      cmsg_len: CTRL_DATA_OFF - 1,
      cmsg_level: IPPROTO_UDP,
      cmsg_type: UDP_COALESCED_INFO as i32,
    })
  };
  let msg = msg_of(&mut ctrl, 24);
  assert_eq!(decode_ctrl(&msg), (0, 0));
}

#[test]
fn decode_ignores_a_message_past_the_filled_bytes() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  let _ = put_u32_cmsg(&mut ctrl, IPPROTO_UDP, UDP_COALESCED_INFO as i32, 900);
  // The declared length reaches twice as far as the buffer the kernel filled,
  // so the walk must reject the message before reading its payload.
  // SAFETY: the buffer starts with the header the encoder wrote.
  unsafe {
    ctrl.as_mut_ptr().cast::<CMSGHDR>().write(CMSGHDR {
      cmsg_len: 4096,
      cmsg_level: IPPROTO_UDP,
      cmsg_type: UDP_COALESCED_INFO as i32,
    })
  };
  let msg = msg_of(&mut ctrl, 24);
  assert_eq!(decode_ctrl(&msg), (0, 0));
}

#[test]
fn decode_ignores_a_truncated_payload() {
  let mut ctrl = [0u64; CTRL_WORD_CNT];
  // A whole header followed by only one payload byte.
  // SAFETY: four words hold the whole message that is declared here.
  unsafe {
    ctrl.as_mut_ptr().cast::<CMSGHDR>().write(CMSGHDR {
      cmsg_len: CTRL_DATA_OFF + 1,
      cmsg_level: IPPROTO_UDP,
      cmsg_type: UDP_COALESCED_INFO as i32,
    });
  }
  let msg = msg_of(&mut ctrl, 24);
  assert_eq!(decode_ctrl(&msg), (0, 0));
}

/// A connected send that the kernel accepts must not allocate a slot.
///
/// The asynchronous layer first tries the plain `send()` fast path, so a
/// datagram the connected socket can take at once never reaches the completion
/// port, exactly like `udp_send_to` and the reactor backend.
#[test]
fn connected_send_takes_the_nonblocking_fast_path() {
  let (driver, _wake) = WinDriver::new(&DriverCfg::new()).expect("create the Windows driver");
  let (_server, server_addr) = bound_v4(&driver);
  let (client, _client_addr) = bound_v4(&driver);
  driver
    .udp_connect(&client, server_addr)
    .expect("connect the client");

  let before = driver.inner().borrow().alloc_slot_cnt;
  let mut fut = pin!(driver.udp_send_connected(&client, b"fast".to_vec()));
  let (res, buf) = match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
    Poll::Ready(out) => out,
    Poll::Pending => panic!("a ready socket must send without parking"),
  };
  assert_eq!(res.expect("connected send failed"), 4);
  assert_eq!(buf, b"fast");
  assert_eq!(
    driver.inner().borrow().alloc_slot_cnt,
    before,
    "the fast path must not allocate an overlapped slot"
  );
}

/// A queued datagram must yield its full metadata without a completion-port
/// slot.
///
/// The asynchronous metadata receive first tries the non-blocking `WSARecvMsg`
/// form, so a datagram the socket can hand over at once never reaches the
/// completion port, exactly like `udp_recv_from` and the reactor backend.
#[test]
fn meta_recv_takes_the_nonblocking_fast_path() {
  let (driver, _wake) = WinDriver::new(&DriverCfg::new()).expect("create the Windows driver");
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);

  driver
    .try_send_to(&client, b"fast", server_addr)
    .expect("try send reports a result")
    .expect("queue one datagram");

  let before = driver.inner().borrow().alloc_slot_cnt;
  let mut fut = pin!(driver.udp_recv_meta_from(&server, vec![0u8; 8]));
  let (res, buf) = match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
    Poll::Ready(out) => out,
    Poll::Pending => panic!("a queued datagram must receive without parking"),
  };
  let meta = res.expect("meta receive failed");
  assert_eq!(meta.addr, client_addr);
  assert_eq!(meta.len, 4);
  assert!(!meta.truncated);
  assert_eq!(buf, b"fast");
  assert_eq!(
    driver.inner().borrow().alloc_slot_cnt,
    before,
    "the fast path must not allocate an overlapped slot"
  );
}
