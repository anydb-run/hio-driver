#![cfg(all(target_os = "linux", feature = "udp"))]
#![cfg(not(miri))]

//! Loopback UDP integration tests for the `io_uring` datagram backend.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
pub mod support;

use std::{
  ffi::c_void,
  future::Future,
  io,
  mem::{size_of, take},
  net::{Ipv4Addr, SocketAddr, SocketAddrV4},
  os::fd::RawFd,
  pin::pin,
  task::{Context, Poll, Waker},
  time::Instant,
};

use hio_linux::{LinuxBackend, LinuxDriver, LinuxSock};
use hio_trait::{
  Domain, DriverCfg, ErrorKind, IoBuf, IoBufMut, IoDriver, IoSliceMutRaw, IoSliceRaw, NetDriver,
  NetExtDriver, SetLen, SockCfg, SockType, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta,
};
use support::{
  OP_TIMEOUT, WAIT_SLICE, block_on, check_cancel,
  fd::{fd_lock, open_fd_cnt},
  new_driver,
  socket::get_opt_int,
  try_driver,
};

/// Metadata value used to fill unused batch slots.
const EMPTY_META: UdpPktMeta = UdpPktMeta {
  addr: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)),
  len: 0,
  gso_seg: 0,
  ecn: 0,
  truncated: false,
};

/// Applies one integer socket option.
fn set_opt_int(fd: RawFd, level: libc::c_int, opt: libc::c_int, val: libc::c_int) {
  // SAFETY: `val` is a live `c_int`, and the kernel reads exactly one `c_int`
  // for these integer options.
  let res = unsafe {
    libc::setsockopt(
      fd,
      level,
      opt,
      (&raw const val).cast::<c_void>(),
      size_of::<libc::c_int>() as libc::socklen_t,
    )
  };
  assert_eq!(res, 0, "setsockopt {level}/{opt} failed");
}

/// Opens and adopts one datagram socket.
fn open_dgram(driver: &LinuxDriver, domain: Domain, cfg: &SockCfg) -> LinuxSock {
  let unbound = driver
    .sock_open(domain, SockType::Dgram, cfg)
    .expect("socket open failed");
  driver.sock_adopt(unbound).expect("adopt failed")
}

/// Binds one IPv4 datagram socket to an ephemeral loopback port.
fn bound_v4(driver: &LinuxDriver) -> (LinuxSock, SocketAddr) {
  let sock = open_dgram(driver, Domain::V4, &SockCfg::new());
  let addr: SocketAddr = "127.0.0.1:0".parse().expect("bad loopback address");
  driver.udp_bind(&sock, addr).expect("bind failed");
  let local = driver.udp_local_addr(&sock).expect("local address failed");
  (sock, local)
}

/// Binds one IPv6 datagram socket, or reports that loopback is unavailable.
fn bound_v6(driver: &LinuxDriver) -> Option<(LinuxSock, SocketAddr)> {
  let cfg = SockCfg::new().with_v6_only(Some(true));
  let sock = match driver.sock_open(Domain::V6, SockType::Dgram, &cfg) {
    Ok(unbound) => driver.sock_adopt(unbound).expect("v6 adopt failed"),
    Err(err) if err.raw_os_error() == Some(libc::EAFNOSUPPORT) => {
      eprintln!("skipping IPv6 case: {err}");
      return None;
    }
    Err(err) => panic!("v6 socket open failed: {err}"),
  };
  let addr: SocketAddr = "[::1]:0".parse().expect("bad v6 loopback address");
  match driver.udp_bind(&sock, addr) {
    Ok(()) => {}
    Err(err)
      if matches!(
        err.raw_os_error(),
        Some(libc::EADDRNOTAVAIL | libc::EAFNOSUPPORT | libc::ENETUNREACH)
      ) =>
    {
      eprintln!("skipping IPv6 case: {err}");
      return None;
    }
    Err(err) => panic!("v6 bind failed: {err}"),
  }
  let local = driver.udp_local_addr(&sock).expect("v6 local failed");
  Some((sock, local))
}

/// Receives datagrams until at least `want` payload bytes arrived.
///
/// Every datagram keeps its metadata so a coalesced receive can be told apart
/// from a split one.
fn drain_batch(
  driver: &LinuxDriver,
  sock: &LinuxSock,
  want: usize,
  peer: SocketAddr,
) -> Vec<(Vec<u8>, UdpPktMeta)> {
  let deadline = Instant::now() + OP_TIMEOUT;
  let mut out = Vec::new();
  let mut total = 0usize;
  while total < want {
    let batch = TestBatchMut {
      // A coalesced receive can deliver one packet of up to 64 KiB, so the slot
      // must never truncate it.
      slot_li: (0..8).map(|_| vec![0u8; 65_536]).collect(),
      meta_li: Vec::new(),
    };
    let (res, batch) = block_on(driver, driver.udp_recv_batch(sock, batch));
    let n = res.expect("batch receive failed");
    assert!(n > 0, "batch receive made no progress");
    assert!(Instant::now() < deadline, "datagrams never arrived");
    for i in 0..n {
      let meta = batch.meta_li[i];
      assert_eq!(meta.addr, peer, "unexpected source address");
      let data = batch.slot_li[i][..meta.len].to_vec();
      total += data.len();
      out.push((data, meta));
    }
  }
  out
}

/// Batch of datagrams sent together, one destination per datagram.
struct TestBatch {
  /// Payloads in send order.
  pkt_li: Vec<Vec<u8>>,
  /// Destinations paired with the payloads.
  addr_li: Vec<SocketAddr>,
}

// SAFETY: every datagram is decomposed with `IoBuf::into_raw`, its token stays in
// `Raw`, exactly `limit` entries are written into both destination slices, and
// `from_raw_batch` rebuilds the container from exactly those tokens.
unsafe impl UdpBatch for TestBatch {
  type Raw = Vec<(<Vec<u8> as IoBuf>::Raw, SocketAddr)>;

  fn batch_len(&self) -> usize {
    self.pkt_li.len().min(self.addr_li.len())
  }

  fn batch_cap(&self) -> usize {
    self.pkt_li.capacity()
  }

  fn into_raw_batch(
    mut self,
    slice_li: &mut [IoSliceRaw],
    addr_li: &mut [SocketAddr],
  ) -> (Self::Raw, usize) {
    let limit = self.batch_len().min(slice_li.len()).min(addr_li.len());
    let addr_src = take(&mut self.addr_li);
    let mut raw_li = Vec::with_capacity(limit);
    for (slot, (buf, addr)) in self.pkt_li.drain(..).zip(addr_src).enumerate() {
      if slot >= limit {
        drop(buf);
        continue;
      }
      let (raw, ptr, len) = buf.into_raw();
      raw_li.push((raw, addr));
      slice_li[slot] = IoSliceRaw { ptr, len };
      addr_li[slot] = addr;
    }
    (raw_li, limit)
  }

  unsafe fn from_raw_batch(raw: Self::Raw) -> Self {
    let (pkt_li, addr_li) = raw
      .into_iter()
      .map(|(item, addr)| {
        // SAFETY: `item` came from one un-restored `into_raw` call.
        (unsafe { <Vec<u8> as IoBuf>::from_raw(item) }, addr)
      })
      .unzip();
    Self { pkt_li, addr_li }
  }
}

/// Batch of datagram slots filled by one receive.
struct TestBatchMut {
  /// Writable slots in receive order.
  slot_li: Vec<Vec<u8>>,
  /// Metadata of the datagrams actually received.
  meta_li: Vec<UdpPktMeta>,
}

// SAFETY: every slot is decomposed with `IoBufMut::into_raw_mut`, its token
// stays in `Raw`, `set_batch_len` keeps every reported length inside the
// matching capacity, and `from_raw_mut_batch` rebuilds the container from
// exactly those tokens.
unsafe impl UdpBatchMut for TestBatchMut {
  type Raw = Vec<<Vec<u8> as IoBuf>::Raw>;

  fn batch_len(&self) -> usize {
    self.slot_li.len()
  }

  fn batch_cap(&self) -> usize {
    self.slot_li.capacity()
  }

  fn into_raw_mut_batch(mut self, slice_li: &mut [IoSliceMutRaw]) -> (Self::Raw, usize) {
    let limit = self.slot_li.len().min(slice_li.len());
    let mut raw_li = Vec::with_capacity(limit);
    for (slot, buf) in self.slot_li.drain(..).enumerate() {
      if slot >= limit {
        drop(buf);
        continue;
      }
      let (raw, ptr, len) = buf.into_raw_mut();
      raw_li.push(raw);
      slice_li[slot] = IoSliceMutRaw { ptr, len };
    }
    (raw_li, limit)
  }

  unsafe fn from_raw_mut_batch(raw: Self::Raw) -> Self {
    let slot_li = raw
      .into_iter()
      .map(|item| {
        // SAFETY: `item` came from one un-restored `into_raw_mut` call.
        unsafe { <Vec<u8> as IoBuf>::from_raw(item) }
      })
      .collect();
    Self {
      slot_li,
      meta_li: Vec::new(),
    }
  }

  unsafe fn set_batch_len(&mut self, meta_li: &[UdpPktMeta]) {
    for (slot, buf) in self.slot_li.iter_mut().enumerate() {
      let len = meta_li.get(slot).map_or(0, |meta| meta.len);
      // SAFETY: the caller guarantees each reported length fits the matching
      // slot capacity and that the bytes below it are initialized.
      unsafe { <Vec<u8> as SetLen>::set_len(buf, len) };
    }
    self.meta_li.clear();
    self.meta_li.extend_from_slice(meta_li);
  }
}

#[test]
fn udp_async_roundtrip_v4_and_v6() {
  let _lock = fd_lock();
  let driver = new_driver(DriverCfg::new().with_fixed_fd_cap(8));
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);
  assert!(server_addr.ip().is_loopback() && server_addr.port() != 0);

  let (res, buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"hello".to_vec(), server_addr),
  );
  assert_eq!(res.expect("send failed"), 5);
  assert_eq!(&buf[..], b"hello");
  // The buffer starts with a visible length of zero, so the completion has to
  // expose exactly the bytes the kernel wrote instead of the capacity offered.
  let (res, buf) = block_on(
    &driver,
    driver.udp_recv_from(&server, Vec::<u8>::with_capacity(64)),
  );
  let (n, peer) = res.expect("receive failed");
  assert_eq!(n, 5);
  assert_eq!(peer, client_addr, "receive reported the wrong source");
  assert_eq!(buf.len(), n);
  assert_eq!(buf.as_slice(), b"hello".as_slice());

  // A zero-byte datagram is a valid datagram, not end of stream.
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client, Vec::<u8>::new(), server_addr),
  );
  assert_eq!(res.expect("empty send failed"), 0);
  let (res, _buf) = block_on(&driver, driver.udp_recv_from(&server, vec![0u8; 8]));
  let (n, peer) = res.expect("empty receive failed");
  assert_eq!(n, 0);
  assert_eq!(peer, client_addr);

  // A connected socket keeps its local address readable and its sends working.
  driver
    .udp_connect(&client, server_addr)
    .expect("connect failed");
  assert_eq!(
    driver.udp_local_addr(&client).expect("local failed"),
    client_addr
  );
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"after".to_vec(), server_addr),
  );
  assert_eq!(res.expect("connected send failed"), 5);
  let (res, buf) = block_on(&driver, driver.udp_recv_from(&server, vec![0u8; 8]));
  let (n, _peer) = res.expect("connected receive failed");
  assert_eq!(&buf[..n], b"after");

  block_on(&driver, driver.sock_close(client)).expect("client close failed");
  block_on(&driver, driver.sock_close(server)).expect("server close failed");

  let Some((server6, server6_addr)) = bound_v6(&driver) else {
    return;
  };
  let (client6, client6_addr) =
    bound_v6(&driver).expect("IPv6 loopback became unavailable between binds");
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client6, b"v6".to_vec(), server6_addr),
  );
  assert_eq!(res.expect("v6 send failed"), 2);
  let (res, buf) = block_on(&driver, driver.udp_recv_from(&server6, vec![0u8; 8]));
  let (n, peer) = res.expect("v6 receive failed");
  assert_eq!(&buf[..n], b"v6");
  assert_eq!(peer, client6_addr);
  block_on(&driver, driver.sock_close(client6)).expect("v6 client close failed");
  block_on(&driver, driver.sock_close(server6)).expect("v6 server close failed");
}

#[test]
fn udp_async_batch_64() {
  let _lock = fd_lock();
  let driver = new_driver(DriverCfg::new());
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);

  let payload_li: Vec<Vec<u8>> = (0..64usize).map(|i| vec![i as u8; 8 + i % 9]).collect();
  let batch = TestBatch {
    pkt_li: payload_li.clone(),
    addr_li: vec![server_addr; 64],
  };
  let (res, _batch) = block_on(&driver, driver.udp_send_batch(&client, batch));
  assert_eq!(res.expect("batch send failed"), 64);

  let deadline = Instant::now() + OP_TIMEOUT;
  let mut seen_li = Vec::new();
  while seen_li.len() < 64 {
    let batch = TestBatchMut {
      slot_li: (0..64).map(|_| vec![0u8; 64]).collect(),
      meta_li: Vec::new(),
    };
    let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
    let n = res.expect("batch receive failed");
    assert!(n > 0, "batch receive made no progress");
    assert!(Instant::now() < deadline, "batched datagrams never arrived");
    for i in 0..n {
      let meta = batch.meta_li[i];
      assert_eq!(meta.addr, client_addr, "batch receive lost the source");
      assert_eq!(meta.len, batch.slot_li[i].len());
      seen_li.push(batch.slot_li[i][..meta.len].to_vec());
    }
  }

  let mut want = payload_li;
  want.sort();
  seen_li.sort();
  assert_eq!(seen_li, want, "batch payloads were lost or corrupted");

  block_on(&driver, driver.sock_close(client)).expect("client close failed");
  block_on(&driver, driver.sock_close(server)).expect("server close failed");
}

#[test]
fn udp_try_fast_path() {
  let _lock = fd_lock();
  let driver = new_driver(DriverCfg::new());
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);

  // An empty socket reports `WouldBlock` instead of an error.
  let mut scratch = [0u8; 64];
  assert!(driver.try_recv_from(&server, &mut scratch).is_none());
  {
    let mut slot_li = vec![vec![0u8; 32]; 4];
    let mut buf_li: Vec<&mut [u8]> = slot_li.iter_mut().map(Vec::as_mut_slice).collect();
    let mut meta_li = [EMPTY_META; 4];
    assert!(
      driver
        .try_recv_batch(&server, &mut buf_li, &mut meta_li)
        .is_none()
    );
  }

  // Broadcast mode: one destination receives the whole burst.
  let pkt_li: Vec<Vec<u8>> = (0..64).map(|i| vec![i as u8; 4]).collect();
  let pkt_ref_li: Vec<&[u8]> = pkt_li.iter().map(Vec::as_slice).collect();
  let res = driver.try_send_batch(&client, &pkt_ref_li, &[server_addr]);
  assert_eq!(
    res
      .expect("broadcast must not block")
      .expect("broadcast failed"),
    64
  );
  let drained = collect_try_batch(&driver, &server, 64);
  for (i, (data, meta)) in drained.iter().enumerate() {
    assert_eq!(meta.len, 4);
    assert_eq!(meta.addr, client_addr);
    assert_eq!(data.as_slice(), [i as u8; 4].as_slice());
  }

  // Paired mode: one destination per packet.
  let (server_b, server_b_addr) = bound_v4(&driver);
  let pkt_li: Vec<Vec<u8>> = (0..6).map(|i| vec![i as u8; 3]).collect();
  let pkt_ref_li: Vec<&[u8]> = pkt_li.iter().map(Vec::as_slice).collect();
  let addr_li = [
    server_addr,
    server_b_addr,
    server_addr,
    server_b_addr,
    server_addr,
    server_b_addr,
  ];
  let res = driver.try_send_batch(&client, &pkt_ref_li, &addr_li);
  assert_eq!(
    res.expect("paired must not block").expect("paired failed"),
    6
  );
  let first = collect_try_batch(&driver, &server, 3);
  let second = collect_try_batch(&driver, &server_b, 3);
  let first: Vec<Vec<u8>> = first.into_iter().map(|(data, _meta)| data).collect();
  let second: Vec<Vec<u8>> = second.into_iter().map(|(data, _meta)| data).collect();
  assert_eq!(first, vec![vec![0u8; 3], vec![2u8; 3], vec![4u8; 3]]);
  assert_eq!(second, vec![vec![1u8; 3], vec![3u8; 3], vec![5u8; 3]]);

  // Single-datagram fast paths.
  let res = driver.try_send_to(&client, b"fast", server_addr);
  assert_eq!(
    res
      .expect("try send must not block")
      .expect("try send failed"),
    4
  );
  let mut buf = [0u8; 8];
  let (n, peer) = try_recv_ready(&driver, &server, &mut buf);
  assert_eq!((n, peer), (4, client_addr));
  assert_eq!(&buf[..n], b"fast");

  // A zero-length datagram still round-trips, but a zero-capacity receive slot
  // is refused before the syscall so the datagram stays queued.
  let res = driver.try_send_to(&client, b"", server_addr);
  assert_eq!(res.expect("empty must not block").expect("empty failed"), 0);
  let mut empty = [];
  let err = driver
    .try_recv_from(&server, &mut empty)
    .expect("a definite error, never WouldBlock")
    .expect_err("an empty receive buffer must fail");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let (n, peer) = try_recv_ready(&driver, &server, &mut buf);
  assert_eq!((n, peer), (0, client_addr));
  assert_eq!(&buf[..4], b"fast", "a zero-length receive wrote nothing");

  // An empty batch sends nothing.
  let res = driver.try_send_batch(&client, &[], &[server_addr]);
  assert_eq!(
    res
      .expect("empty batch must not block")
      .expect("empty batch failed"),
    0
  );

  block_on(&driver, driver.sock_close(client)).expect("client close failed");
  block_on(&driver, driver.sock_close(server)).expect("server close failed");
  block_on(&driver, driver.sock_close(server_b)).expect("server b close failed");
}

/// Retries one non-blocking receive until a datagram arrives.
///
/// Loopback delivery can land in a softirq after the send returns, so a single
/// non-blocking attempt is allowed to report an empty socket first.
fn try_recv_ready(driver: &LinuxDriver, sock: &LinuxSock, buf: &mut [u8]) -> (usize, SocketAddr) {
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    match driver.try_recv_from(sock, buf) {
      Some(Ok(out)) => return out,
      Some(Err(err)) => panic!("try receive failed: {err}"),
      None => {
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
        assert!(Instant::now() < deadline, "datagram never arrived");
      }
    }
  }
}

/// Drains exactly `cnt` datagrams with the non-blocking batch path.
fn collect_try_batch(
  driver: &LinuxDriver,
  sock: &LinuxSock,
  cnt: usize,
) -> Vec<(Vec<u8>, UdpPktMeta)> {
  let deadline = Instant::now() + OP_TIMEOUT;
  let mut out = Vec::with_capacity(cnt);
  while out.len() < cnt {
    let want = cnt - out.len();
    let mut slot_li = vec![vec![0u8; 16]; want];
    let mut meta_li = vec![EMPTY_META; want];
    let res = {
      let mut buf_li: Vec<&mut [u8]> = slot_li.iter_mut().map(Vec::as_mut_slice).collect();
      driver.try_recv_batch(sock, &mut buf_li, &mut meta_li)
    };
    match res {
      Some(Ok(n)) => {
        assert!(n > 0, "batch drain made no progress");
        out.extend(
          slot_li
            .into_iter()
            .zip(meta_li)
            .take(n)
            .map(|(slot, meta)| (slot[..meta.len].to_vec(), meta)),
        );
      }
      Some(Err(err)) => panic!("batch drain failed: {err}"),
      None => {
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
        assert!(Instant::now() < deadline, "batch drain never completed");
      }
    }
  }
  out
}

#[test]
fn udp_gso_gro_roundtrip() {
  let _lock = fd_lock();
  let driver = new_driver(DriverCfg::new());
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);
  driver
    .set_gro(&server, true)
    .expect("gro request must be accepted");
  let seg_max = driver.gso_max_seg(&client);
  // The contract reports the largest IPv4 segment payload in bytes, not the
  // batch count of segments.
  assert!(
    seg_max == 1 || seg_max == 65_507,
    "unexpected segment max {seg_max}"
  );

  // Four segments travel either coalesced or split, but always intact.
  let seg = 1200usize;
  let payload: Vec<u8> = (0..4800).map(|i| i as u8).collect();
  let (res, buf) = block_on(
    &driver,
    driver.udp_send_gso(&client, payload.clone(), server_addr, 1200),
  );
  assert_eq!(res.expect("gso send failed"), 4800);
  assert_eq!(buf, payload);
  let got = drain_batch(&driver, &server, payload.len(), client_addr);
  assert_eq!(
    got.iter().map(|(data, _)| data.len()).sum::<usize>(),
    payload.len()
  );
  let joined: Vec<u8> = got
    .iter()
    .flat_map(|(data, _)| data.iter().copied())
    .collect();
  assert_eq!(joined, payload, "gso payload was corrupted");
  for (data, meta) in &got {
    assert_eq!(data.len(), meta.len);
    assert_eq!(data.len() % seg, 0, "unexpected datagram size");
    if data.len() > seg {
      assert_eq!(
        usize::from(meta.gso_seg),
        seg,
        "coalesced receive lost the segment size"
      );
    }
  }

  // The vectored fast path reports payload bytes, not segment counts.
  let seg_li: Vec<&[u8]> = payload.chunks(seg).collect();
  let res = driver.try_send_gso(&client, &seg_li, server_addr, 1200);
  assert_eq!(
    res
      .expect("vectored gso must not block")
      .expect("vectored gso failed"),
    payload.len()
  );
  let got = drain_batch(&driver, &server, payload.len(), client_addr);
  let joined: Vec<u8> = got
    .iter()
    .flat_map(|(data, _)| data.iter().copied())
    .collect();
  assert_eq!(joined, payload);

  // A trailing short segment is allowed.
  let small = b"hello world!".to_vec();
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_gso(&client, small.clone(), server_addr, 5),
  );
  assert_eq!(res.expect("short segment send failed"), small.len());
  let got = drain_batch(&driver, &server, small.len(), client_addr);
  let joined: Vec<u8> = got
    .iter()
    .flat_map(|(data, _)| data.iter().copied())
    .collect();
  assert_eq!(joined, small);

  // A payload that fits one segment takes the plain datagram path.
  let tiny = vec![7u8; 100];
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_gso(&client, tiny.clone(), server_addr, 1200),
  );
  assert_eq!(res.expect("single segment send failed"), tiny.len());
  let got = drain_batch(&driver, &server, tiny.len(), client_addr);
  assert_eq!(got.len(), 1, "a single segment must stay one datagram");
  assert_eq!(got[0].0, tiny);

  // A zero segment size is refused before any datagram leaves.
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_gso(&client, vec![1u8; 8], server_addr, 0),
  );
  assert_eq!(
    res.expect_err("zero segment accepted").kind(),
    io::ErrorKind::InvalidInput
  );
  let first = [1u8; 8];
  let second = [2u8; 8];
  let err = driver
    .try_send_gso(&client, &[&first, &second], server_addr, 0)
    .expect("zero segment must be reported")
    .expect_err("zero segment accepted");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

  // One segment delegates to the single-datagram fast path.
  let res = driver.try_send_gso(&client, &[&first[..]], server_addr, 8);
  assert_eq!(
    res
      .expect("single segment must not block")
      .expect("single segment failed"),
    8
  );
  let got = drain_batch(&driver, &server, 8, client_addr);
  assert_eq!(got[0].0.as_slice(), first.as_slice());

  // A batch larger than one IP packet must split into several sendmsg windows
  // instead of failing with EMSGSIZE.
  set_opt_int(
    client.raw_fd(),
    libc::SOL_SOCKET,
    libc::SO_SNDBUF,
    512 * 1024,
  );
  set_opt_int(
    server.raw_fd(),
    libc::SOL_SOCKET,
    libc::SO_RCVBUF,
    512 * 1024,
  );
  // 64 segments of 1400 bytes is 89_600 bytes, well above the IPv4 cap.
  let big_seg = 1400usize;
  let big_len = big_seg * 64;
  let big: Vec<u8> = (0..big_len).map(|i| (i % 251) as u8).collect();
  let (res, buf) = block_on(
    &driver,
    driver.udp_send_gso(&client, big.clone(), server_addr, big_seg as u16),
  );
  assert_eq!(res.expect("large gso send failed"), big_len);
  assert_eq!(buf, big);
  let got = drain_batch(&driver, &server, big.len(), client_addr);
  let joined: Vec<u8> = got
    .iter()
    .flat_map(|(data, _)| data.iter().copied())
    .collect();
  assert_eq!(joined, big, "large gso payload was corrupted");

  // The vectored path advances one window per call until the batch lands.
  let mut sent = 0usize;
  let deadline = Instant::now() + OP_TIMEOUT;
  while sent < big.len() {
    let rest: Vec<&[u8]> = big[sent..].chunks(big_seg).collect();
    match driver.try_send_gso(&client, &rest, server_addr, big_seg as u16) {
      Some(Ok(n)) => {
        assert!(n > 0, "vectored gso made no progress");
        sent += n;
      }
      Some(Err(err)) => panic!("vectored gso failed: {err}"),
      None => {
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
        assert!(Instant::now() < deadline, "vectored gso never drained");
      }
    }
  }
  assert_eq!(sent, big.len());
  let got = drain_batch(&driver, &server, big.len(), client_addr);
  let joined: Vec<u8> = got
    .iter()
    .flat_map(|(data, _)| data.iter().copied())
    .collect();
  assert_eq!(joined, big, "vectored large gso payload was corrupted");

  // IPv6 spends 20 more header bytes, so its payload budget is 65_487 bytes.
  if let Some((server6, server6_addr)) = bound_v6(&driver) {
    let (client6, client6_addr) =
      bound_v6(&driver).expect("IPv6 loopback became unavailable between binds");
    driver
      .set_gro(&server6, true)
      .expect("v6 gro request must be accepted");
    let seg_max6 = driver.gso_max_seg(&client6);
    assert!(
      seg_max6 == 1 || seg_max6 == 65_487,
      "unexpected v6 segment max {seg_max6}"
    );
    set_opt_int(
      client6.raw_fd(),
      libc::SOL_SOCKET,
      libc::SO_SNDBUF,
      512 * 1024,
    );
    set_opt_int(
      server6.raw_fd(),
      libc::SOL_SOCKET,
      libc::SO_RCVBUF,
      512 * 1024,
    );
    let big6: Vec<u8> = (0..big_len).map(|i| (i % 239) as u8).collect();
    let (res, buf) = block_on(
      &driver,
      driver.udp_send_gso(&client6, big6.clone(), server6_addr, big_seg as u16),
    );
    assert_eq!(res.expect("v6 large gso send failed"), big_len);
    assert_eq!(buf, big6);
    let got = drain_batch(&driver, &server6, big6.len(), client6_addr);
    let joined: Vec<u8> = got
      .iter()
      .flat_map(|(data, _)| data.iter().copied())
      .collect();
    assert_eq!(joined, big6, "v6 large gso payload was corrupted");
    block_on(&driver, driver.sock_close(client6)).expect("v6 client close failed");
    block_on(&driver, driver.sock_close(server6)).expect("v6 server close failed");
  }

  block_on(&driver, driver.sock_close(client)).expect("client close failed");
  block_on(&driver, driver.sock_close(server)).expect("server close failed");
}

#[test]
fn udp_set_tos_ecn_v4_and_v6() {
  let _lock = fd_lock();
  let driver = new_driver(DriverCfg::new());
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);

  driver
    .set_tos_ecn(&client, 0x02)
    .expect("tos setting failed");
  assert_eq!(
    get_opt_int(client.raw_fd(), libc::IPPROTO_IP, libc::IP_TOS) & 0xff,
    0x02
  );
  // The receiver asks for the traffic-class byte and reads it back.
  set_opt_int(server.raw_fd(), libc::IPPROTO_IP, libc::IP_RECVTOS, 1);
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client, b"ecn".to_vec(), server_addr),
  );
  assert_eq!(res.expect("ecn send failed"), 3);
  let got = collect_try_batch(&driver, &server, 1);
  assert_eq!(got[0].1.addr, client_addr);
  assert_eq!(got[0].1.len, 3);
  assert_eq!(got[0].1.ecn & 0x03, 0x02, "ECN bits were not delivered");
  assert_eq!(got[0].0.as_slice(), b"ecn".as_slice());

  block_on(&driver, driver.sock_close(client)).expect("client close failed");
  block_on(&driver, driver.sock_close(server)).expect("server close failed");

  let Some((server6, server6_addr)) = bound_v6(&driver) else {
    return;
  };
  let (client6, client6_addr) =
    bound_v6(&driver).expect("IPv6 loopback became unavailable between binds");
  driver
    .set_tos_ecn(&client6, 0x02)
    .expect("traffic class setting failed");
  assert_eq!(
    get_opt_int(client6.raw_fd(), libc::IPPROTO_IPV6, libc::IPV6_TCLASS),
    0x02
  );
  set_opt_int(
    server6.raw_fd(),
    libc::IPPROTO_IPV6,
    libc::IPV6_RECVTCLASS,
    1,
  );
  let (res, _buf) = block_on(
    &driver,
    driver.udp_send_to(&client6, b"v6".to_vec(), server6_addr),
  );
  assert_eq!(res.expect("v6 ecn send failed"), 2);
  let got = collect_try_batch(&driver, &server6, 1);
  assert_eq!(got[0].1.addr, client6_addr);
  assert_eq!(got[0].1.len, 2);
  assert_eq!(got[0].1.ecn & 0x03, 0x02, "v6 ECN bits were not delivered");
  assert_eq!(got[0].0.as_slice(), b"v6".as_slice());

  block_on(&driver, driver.sock_close(client6)).expect("v6 client close failed");
  block_on(&driver, driver.sock_close(server6)).expect("v6 server close failed");
}

#[test]
fn udp_recv_batch_parked_cmsg_and_drain() {
  let _lock = fd_lock();
  let driver = new_driver(DriverCfg::new());
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);
  driver
    .set_gro(&server, true)
    .expect("gro request must be accepted");
  set_opt_int(server.raw_fd(), libc::IPPROTO_IP, libc::IP_RECVTOS, 1);
  driver
    .set_tos_ecn(&client, 0x02)
    .expect("tos setting failed");

  let payload_li = [b"one".as_slice(), b"two".as_slice()];
  let got: Vec<(Vec<u8>, UdpPktMeta)> = {
    // The first poll runs against an empty socket, so the receive parks inside
    // the ring and its ancillary data is decoded by the completion instead of
    // the non-blocking fast path.
    let batch = TestBatchMut {
      slot_li: (0..4).map(|_| vec![0u8; 64]).collect(),
      meta_li: Vec::new(),
    };
    let mut fut = pin!(driver.udp_recv_batch(&server, batch));
    let waker = Waker::noop();
    let mut cx = Context::from_waker(waker);
    assert!(
      fut.as_mut().poll(&mut cx).is_pending(),
      "an empty socket must park the receive"
    );

    for payload in payload_li {
      let (res, _buf) = block_on(
        &driver,
        driver.udp_send_to(&client, payload.to_vec(), server_addr),
      );
      assert_eq!(res.expect("send failed"), payload.len());
    }

    let deadline = Instant::now() + OP_TIMEOUT;
    let (res, batch) = loop {
      match fut.as_mut().poll(&mut cx) {
        Poll::Ready(out) => break out,
        Poll::Pending => {
          driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
          assert!(Instant::now() < deadline, "parked receive never completed");
        }
      }
    };
    let n = res.expect("parked receive failed");
    assert!(
      (1..=payload_li.len()).contains(&n),
      "parked receive reported {n} datagrams"
    );
    let mut got: Vec<(Vec<u8>, UdpPktMeta)> = (0..n)
      .map(|i| {
        let meta = batch.meta_li[i];
        (batch.slot_li[i][..meta.len].to_vec(), meta)
      })
      .collect();
    // The opportunistic drain behind the completion may leave a datagram queued.
    if got.len() < payload_li.len() {
      got.extend(collect_try_batch(
        &driver,
        &server,
        payload_li.len() - got.len(),
      ));
    }
    got
  };

  let joined: Vec<u8> = got
    .iter()
    .flat_map(|(data, _)| data.iter().copied())
    .collect();
  assert_eq!(joined.as_slice(), b"onetwo".as_slice(), "payload corrupted");
  for (data, meta) in &got {
    assert_eq!(meta.addr, client_addr, "parked receive lost the source");
    assert_eq!(meta.len, data.len());
    assert_eq!(meta.ecn & 0x03, 0x02, "ancillary ECN was not decoded");
  }

  block_on(&driver, driver.sock_close(client)).expect("client close failed");
  block_on(&driver, driver.sock_close(server)).expect("server close failed");
}

#[test]
fn udp_foreign_closed_cancel_and_fd_cleanup() {
  let _lock = fd_lock();
  let base = open_fd_cnt();
  {
    let driver = new_driver(DriverCfg::new().with_fixed_fd_cap(8));
    let (server, server_addr) = bound_v4(&driver);
    let (client, _client_addr) = bound_v4(&driver);

    // A handle adopted by another loop is rejected before any system call.
    let other = new_driver(DriverCfg::new().with_fixed_fd_cap(8));
    let foreign = open_dgram(&other, Domain::V4, &SockCfg::new());
    assert_eq!(
      driver
        .udp_local_addr(&foreign)
        .expect_err("foreign local accepted")
        .kind(),
      io::ErrorKind::InvalidInput
    );
    let (res, _buf) = block_on(
      &driver,
      driver.udp_send_to(&foreign, b"x".to_vec(), server_addr),
    );
    assert_eq!(
      res.expect_err("foreign send accepted").kind(),
      io::ErrorKind::InvalidInput
    );
    let err = driver
      .try_send_to(&foreign, b"x", server_addr)
      .expect("foreign try send must report")
      .expect_err("foreign try send accepted");
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput);

    // A detached handle reports the unified closed-handle error instead of the
    // invalid-input error a foreign handle gets.
    let mut closed = open_dgram(&driver, Domain::V4, &SockCfg::new());
    if driver.backend() == LinuxBackend::Epoll {
      assert!(closed.detach_fd().is_none());
      block_on(&driver, driver.sock_close(closed)).expect("close failed");
    } else {
      let fd = closed.detach_fd().expect("detach failed");
      drop(fd);
      let err = driver
        .try_send_to(&closed, b"x", server_addr)
        .expect("closed try send must report")
        .expect_err("closed try send accepted");
      assert_eq!(
        err.kind(),
        io::ErrorKind::Other,
        "a closed handle reports the unified closed-handle error"
      );
      let (res, _buf) = block_on(
        &driver,
        driver.udp_send_to(&closed, b"x".to_vec(), server_addr),
      );
      assert_eq!(
        res.expect_err("closed send accepted").kind(),
        io::ErrorKind::Other,
        "a closed handle reports the unified closed-handle error"
      );
    }

    // In-flight receives disappear without leaking a slot or a buffer.
    {
      let mut fut = pin!(driver.udp_recv_from(&server, vec![0u8; 32]));
      let waker = Waker::noop();
      let mut cx = Context::from_waker(waker);
      assert!(fut.as_mut().poll(&mut cx).is_pending());
    }
    {
      let batch = TestBatchMut {
        slot_li: (0..4).map(|_| vec![0u8; 32]).collect(),
        meta_li: Vec::new(),
      };
      let mut fut = pin!(driver.udp_recv_batch(&server, batch));
      let waker = Waker::noop();
      let mut cx = Context::from_waker(waker);
      assert!(fut.as_mut().poll(&mut cx).is_pending());
    }
    check_cancel(&driver, 2);

    block_on(&driver, driver.sock_close(client)).expect("client close failed");
    block_on(&driver, driver.sock_close(server)).expect("server close failed");
    drop(other);
  }
  assert_eq!(open_fd_cnt(), base, "UDP paths leaked a descriptor");
}

/// A batch with one empty used slot is refused before the ring is touched.
///
/// The empty slot would consume a datagram without delivering it, so the whole
/// batch must fail up front, and both queued datagrams must still arrive.
#[test]
fn udp_batch_empty_slot_is_rejected_without_consuming() {
  let _lock = fd_lock();
  let driver = new_driver(DriverCfg::new());
  let (server, server_addr) = bound_v4(&driver);
  let (client, _client_addr) = bound_v4(&driver);
  for payload in [&b"a"[..], &b"b"[..]] {
    let (res, _buf) = block_on(
      &driver,
      driver.udp_send_to(&client, payload.to_vec(), server_addr),
    );
    assert_eq!(res.expect("send failed"), payload.len());
  }

  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 1], Vec::new()],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, driver.udp_recv_batch(&server, batch));
  let err = res.expect_err("a batch with an empty slot must fail before the ring");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  assert_eq!(
    batch.slot_li.len(),
    2,
    "the refused batch is handed back whole"
  );

  let mut first = [0u8; 1];
  let mut second = [];
  let mut buf_li = [&mut first[..], &mut second[..]];
  let mut meta_li = [EMPTY_META; 2];
  let err = driver
    .try_recv_batch(&server, &mut buf_li, &mut meta_li)
    .expect("a definite error, never WouldBlock")
    .expect_err("a batch with an empty slot must fail before the ring");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  // Neither refusal consumed a datagram: a well-formed batch sees both.
  let got = collect_try_batch(&driver, &server, 2);
  assert_eq!(got[0].0, b"a");
  assert_eq!(got[1].0, b"b");

  block_on(&driver, driver.sock_close(client)).expect("client close failed");
  block_on(&driver, driver.sock_close(server)).expect("server close failed");
}

fn bound_v6_mode(
  driver: &LinuxDriver,
  v6_only: bool,
  bind_str: &str,
) -> Option<(LinuxSock, SocketAddr)> {
  let cfg = SockCfg::new()
    .with_v6_only(Some(v6_only))
    .with_dont_frag(true)
    .with_reuse_addr_port();
  let sock = match driver.sock_open(Domain::V6, SockType::Dgram, &cfg) {
    Ok(unbound) => driver.sock_adopt(unbound).expect("v6 adopt failed"),
    Err(err) if err.raw_os_error() == Some(libc::EAFNOSUPPORT) => {
      eprintln!("skipping IPv6 case: {err}");
      return None;
    }
    Err(err) => panic!("v6 socket open failed: {err}"),
  };
  let addr: SocketAddr = bind_str.parse().expect("bad v6 bind address");
  match driver.udp_bind(&sock, addr) {
    Ok(()) => {}
    Err(err)
      if matches!(
        err.raw_os_error(),
        Some(libc::EADDRNOTAVAIL | libc::EAFNOSUPPORT | libc::ENETUNREACH)
      ) =>
    {
      eprintln!("skipping IPv6 case: {err}");
      let _ = block_on(driver, driver.sock_close(sock));
      return None;
    }
    Err(err) => panic!("v6 bind failed: {err}"),
  }
  let local = driver.udp_local_addr(&sock).expect("v6 local failed");
  Some((sock, local))
}

fn verify_udp_dual_stack_on(driver: &LinuxDriver) {
  let Some((server, server_addr)) = bound_v6_mode(driver, false, "[::]:0") else {
    return;
  };
  assert!(driver.dont_frag_ok(&server), "dual-stack dont_frag missing");
  let port = server_addr.port();
  assert_ne!(port, 0);

  let (c4, c4_addr) = bound_v4(driver);
  let Some((c6, c6_addr)) = bound_v6_mode(driver, true, "[::1]:0") else {
    block_on(driver, driver.sock_close(c4)).expect("v4 close failed");
    block_on(driver, driver.sock_close(server)).expect("server close failed");
    return;
  };

  let v4_dest = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
  let v6_dest: SocketAddr = format!("[::1]:{port}").parse().expect("bad v6 dest");

  // 1. IPv4 -> dual-stack [::]:port via udp_recv_from must normalize peer to SocketAddr::V4.
  let (res, _) = block_on(
    driver,
    driver.udp_send_to(&c4, b"ping-v4".to_vec(), v4_dest),
  );
  assert_eq!(res.expect("v4 send failed"), 7);
  let (res, buf) = block_on(driver, driver.udp_recv_from(&server, vec![0u8; 32]));
  let (n, peer) = res.expect("dual-stack recv_from failed");
  assert_eq!(&buf[..n], b"ping-v4");
  assert_eq!(peer, c4_addr);
  assert!(peer.is_ipv4(), "mapped v4 peer must normalize to V4");

  // 2. Dual-stack server replies directly to SocketAddr::V4 via udp_send_to + udp_send_vec_to.
  let (res, _) = block_on(
    driver,
    driver.udp_send_to(&server, b"pong-v4".to_vec(), peer),
  );
  assert_eq!(res.expect("dual-stack send_to v4 failed"), 7);
  let (res, buf) = block_on(driver, driver.udp_recv_from(&c4, vec![0u8; 32]));
  let (n, back_peer) = res.expect("v4 client recv failed");
  assert_eq!(&buf[..n], b"pong-v4");
  assert_eq!(back_peer, v4_dest);

  let segs: [&[u8]; 2] = [b"vec-", b"v4"];
  let (res, _) = block_on(driver, driver.udp_send_vec_to(&server, segs, peer));
  assert_eq!(res.expect("dual-stack send_vec_to v4 failed"), 6);
  let dst = [vec![0u8; 16]];
  let (res, dst) = block_on(driver, driver.udp_recv_vec_from(&c4, dst));
  let (n, _) = res.expect("v4 recv_vec_from failed");
  assert_eq!(&dst[0][..n], b"vec-v4");

  // 3. IPv6 -> dual-stack [::]:port via udp_recv_meta_from and batch echo back.
  let (res, _) = block_on(
    driver,
    driver.udp_send_to(&c6, b"ping-v6".to_vec(), v6_dest),
  );
  assert_eq!(res.expect("v6 send failed"), 7);
  let (res, buf) = block_on(driver, driver.udp_recv_meta_from(&server, vec![0u8; 32]));
  let meta = res.expect("dual-stack recv_meta_from failed");
  assert_eq!(&buf[..meta.len], b"ping-v6");
  assert_eq!(meta.addr, c6_addr);
  assert!(meta.addr.is_ipv6());

  // 4. Batch send from dual-stack [::]:port to mixed [V4, V6] peers in one call.
  let batch = TestBatch {
    pkt_li: vec![b"mix-v4".to_vec(), b"mix-v6".to_vec()],
    addr_li: vec![c4_addr, c6_addr],
  };
  let (res, _) = block_on(driver, driver.udp_send_batch(&server, batch));
  assert_eq!(res.expect("mixed batch send failed"), 2);
  let (res, b4) = block_on(driver, driver.udp_recv_from(&c4, vec![0u8; 16]));
  assert_eq!(&b4[..res.expect("c4 mixed recv").0], b"mix-v4");
  let (res, b6) = block_on(driver, driver.udp_recv_from(&c6, vec![0u8; 16]));
  assert_eq!(&b6[..res.expect("c6 mixed recv").0], b"mix-v6");

  // 5. Dual-stack udp_recv_vec_from normalizes IPv4 peer to SocketAddr::V4.
  let (res, _) = block_on(driver, driver.udp_send_to(&c4, b"rv4".to_vec(), v4_dest));
  assert_eq!(res.expect("v4 send for vec"), 3);
  let rdst = [vec![0u8; 16]];
  let (res, rdst) = block_on(driver, driver.udp_recv_vec_from(&server, rdst));
  let (n, vec_peer) = res.expect("dual-stack recv_vec_from failed");
  assert_eq!(&rdst[0][..n], b"rv4");
  assert_eq!(vec_peer, c4_addr);

  // 5b. Dual-stack udp_recv_batch + try_send_to normalize IPv4 peer to SocketAddr::V4.
  assert_eq!(
    driver
      .try_send_to(&c4, b"batch4", v4_dest)
      .transpose()
      .expect("try_send_to v4 failed"),
    Some(6)
  );
  let rbatch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, rbatch) = block_on(driver, driver.udp_recv_batch(&server, rbatch));
  assert_eq!(res.expect("dual-stack udp_recv_batch failed"), 1);
  assert_eq!(&rbatch.slot_li[0][..rbatch.meta_li[0].len], b"batch4");
  assert_eq!(rbatch.meta_li[0].addr, c4_addr);
  assert_eq!(
    driver
      .try_send_to(&server, b"try4", c4_addr)
      .transpose()
      .expect("dual-stack try_send_to v4 failed"),
    Some(4)
  );
  let (res, got_try) = block_on(driver, driver.udp_recv_from(&c4, vec![0u8; 16]));
  assert_eq!(&got_try[..res.expect("c4 recv try4").0], b"try4");

  // 6. Dual-stack udp_connect to SocketAddr::V4 works and preserves canonical peer.
  let Some((dual_cli, _)) = bound_v6_mode(driver, false, "[::]:0") else {
    block_on(driver, driver.sock_close(c4)).expect("v4 close failed");
    block_on(driver, driver.sock_close(c6)).expect("v6 close failed");
    block_on(driver, driver.sock_close(server)).expect("server close failed");
    return;
  };
  driver
    .udp_connect(&dual_cli, c4_addr)
    .expect("dual-stack udp_connect to V4 failed");
  let (res, _) = block_on(
    driver,
    driver.udp_send_connected(&dual_cli, b"conn4".to_vec()),
  );
  assert_eq!(res.expect("dual-stack connected send failed"), 5);
  let (res, got) = block_on(driver, driver.udp_recv_from(&c4, vec![0u8; 16]));
  let (n, _) = res.expect("c4 recv from connected dual-stack failed");
  assert_eq!(&got[..n], b"conn4");

  // 7. v6_only = Some(true) strictly isolates IPv4 destinations.
  let err_conn = driver
    .udp_connect(&c6, c4_addr)
    .expect_err("v6_only=true socket must reject IPv4 connect");
  assert!(
    err_conn.kind() == ErrorKind::InvalidInput
      || matches!(
        err_conn.raw_os_error(),
        Some(libc::EAFNOSUPPORT | libc::EINVAL | libc::ENETUNREACH)
      ),
    "unexpected v6_only=true udp_connect error: {err_conn}"
  );
  let (res, _) = block_on(driver, driver.udp_send_to(&c6, b"no".to_vec(), c4_addr));
  let err_send = res.expect_err("v6_only=true socket must reject IPv4 send_to");
  assert!(
    err_send.kind() == ErrorKind::InvalidInput
      || matches!(
        err_send.raw_os_error(),
        Some(libc::EAFNOSUPPORT | libc::EINVAL | libc::ENETUNREACH)
      ),
    "unexpected v6_only=true udp_send_to error: {err_send}"
  );
  // Sending from IPv4 to a v6_only=true listener port must not arrive on c6.
  let c6_v4_target = SocketAddr::from((Ipv4Addr::LOCALHOST, c6_addr.port()));
  let _ = block_on(
    driver,
    driver.udp_send_to(&c4, b"drop".to_vec(), c6_v4_target),
  );
  let mut scratch = [0u8; 16];
  assert!(
    driver.try_recv_from(&c6, &mut scratch).is_none(),
    "v6_only=true socket must not receive IPv4 traffic"
  );

  block_on(driver, driver.sock_close(dual_cli)).expect("dual_cli close failed");
  block_on(driver, driver.sock_close(c4)).expect("v4 close failed");
  block_on(driver, driver.sock_close(c6)).expect("v6 close failed");
  block_on(driver, driver.sock_close(server)).expect("server close failed");
}

#[test]
fn udp_dual_stack_v6_mapping_and_v6_only_isolation() {
  let _lock = fd_lock();
  #[cfg(feature = "uring")]
  if let Some(driver) = try_driver(LinuxBackend::IoUring) {
    verify_udp_dual_stack_on(&driver);
  }
  #[cfg(feature = "poll")]
  if let Some(driver) = try_driver(LinuxBackend::Epoll) {
    verify_udp_dual_stack_on(&driver);
  }
}

#[test]
fn udp_multi_source_explicit_ip_bind_with_reuseport_freebind_dont_frag() {
  let _lock = fd_lock();
  let driver = new_driver(DriverCfg::new());
  let cfg_v4 = SockCfg::new()
    .with_reuse_addr_port()
    .with_freebind(true)
    .with_dont_frag(true);
  let s1 = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Dgram, &cfg_v4)
        .expect("s1 open failed"),
    )
    .expect("s1 adopt failed");
  let a1: SocketAddr = "127.0.0.1:0".parse().expect("bad addr");
  driver.udp_bind(&s1, a1).expect("s1 bind failed");
  let bound1 = driver.udp_local_addr(&s1).expect("s1 local failed");
  assert!(driver.dont_frag_ok(&s1));
  assert_eq!(
    get_opt_int(s1.raw_fd(), libc::SOL_SOCKET, libc::SO_REUSEPORT),
    1
  );
  assert_eq!(
    get_opt_int(s1.raw_fd(), libc::IPPROTO_IP, libc::IP_FREEBIND),
    1
  );

  // Second socket explicitly bound to the same local IP and port via SO_REUSEPORT.
  let s2 = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Dgram, &cfg_v4)
        .expect("s2 open failed"),
    )
    .expect("s2 adopt failed");
  driver
    .udp_bind(&s2, bound1)
    .expect("s2 reuseport bind failed");
  assert_eq!(driver.udp_local_addr(&s2).expect("s2 local failed"), bound1);
  assert!(driver.dont_frag_ok(&s2));

  // Non-local IP bind works when IP_FREEBIND is enabled.
  let s3 = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Dgram, &cfg_v4)
        .expect("s3 open failed"),
    )
    .expect("s3 adopt failed");
  let nonlocal: SocketAddr = format!("192.0.2.1:{}", bound1.port())
    .parse()
    .expect("bad nonlocal addr");
  match driver.udp_bind(&s3, nonlocal) {
    Ok(()) => assert_eq!(driver.udp_local_addr(&s3).expect("s3 local"), nonlocal),
    Err(err) if matches!(err.raw_os_error(), Some(libc::EPERM | libc::EACCES)) => {
      eprintln!("skipping freebind non-local check: {err}");
    }
    Err(err) => panic!("freebind bind failed unexpectedly: {err}"),
  }

  block_on(&driver, driver.sock_close(s1)).expect("s1 close failed");
  block_on(&driver, driver.sock_close(s2)).expect("s2 close failed");
  block_on(&driver, driver.sock_close(s3)).expect("s3 close failed");
}
