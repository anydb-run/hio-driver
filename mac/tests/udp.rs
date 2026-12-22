#![cfg(all(target_os = "macos", feature = "udp"))]

//! Integration tests of the macOS datagram layer.
//!
//! Each test runs one driver on one thread and drives it with a real waker: a
//! pending operation parks inside `submit_wait`, and the readiness event
//! collected by `kevent64` wakes the very task that is waiting.
//!
//! The suite pins the observable contracts: loopback datagrams round-trip over
//! IPv4 and IPv6 with the source address intact, 64-datagram batches move
//! without loss, the non-blocking paths report an empty socket as `None` and
//! drain a queued burst at once, segmentation offload splits each segment into
//! its own datagram, the traffic-class byte reaches the peer, cancelled futures
//! leak neither descriptors nor allocations, and a process without the private
//! `recvmsg_x`/`sendmsg_x` symbols still moves batches through the per-message
//! fallback.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
#![expect(
  clippy::disallowed_methods,
  reason = "the test re-launches itself as a child process to check the missing-symbol fallback"
)]
use std::{
  env, io,
  io::ErrorKind,
  mem::{size_of, take},
  net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, UdpSocket},
  process::Command,
  rc::Rc,
  time::{Duration, Instant},
};

use hio_mac::{MacDriver, MacWake};
use hio_trait::{
  Domain, DriverCfg, IoBuf, IoBufMut, IoDriver, IoError, IoSliceMutRaw, IoSliceRaw, NetDriver,
  NetStdDriver, SetLen, SockCfg, SockType, UdpBatch, UdpBatchMut, UdpDriver, UdpPktMeta,
};

#[path = "support/net.rs"]
mod net;
mod support;

use net::{TEST_TIMEOUT, block_on, poll_once};
use support::{open_fd_cnt, process_guard};

/// Socket handle of the macOS driver.
type Sock = <MacDriver as NetDriver>::Sock;

/// Sleep slice used between completion polls of the non-blocking helpers.
const WAIT_SLICE: Duration = Duration::from_millis(20);

/// Datagrams moved by one batch in the tests.
const BATCH_CNT: usize = 64;

/// Writable bytes offered to every receive slot.
const SLOT_LEN: usize = 2048;

/// Send or receive buffer that leaves no room for a whole burst.
const TIGHT_BUF: usize = 1024;

/// Batches a burst probe pushes through a tight send buffer.
const PRESSURE_PROBE_CNT: usize = 64;

/// Writable bytes of the undersized slot in the truncation case.
const TINY_SLOT: usize = 32;

/// Payload length that overflows one tiny slot.
const BIG_PKT_LEN: usize = 128;

/// Environment variable that forces the per-message fallback.
const FALLBACK_ENV: &str = "HIO_MAC_UDP_NO_MSG_X";

/// Metadata value used to fill unused batch slots.
const EMPTY_META: UdpPktMeta = UdpPktMeta {
  addr: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)),
  len: 0,
  gso_seg: 0,
  ecn: 0,
  truncated: false,
};

/// Sets one integer socket option on a raw descriptor.
fn set_buf(fd: libc::c_int, opt: libc::c_int, size: libc::c_int) {
  // SAFETY: `size` is a live `c_int`, and the kernel reads exactly one `c_int`
  // for these buffer options.
  let res = unsafe {
    libc::setsockopt(
      fd,
      libc::SOL_SOCKET,
      opt,
      (&raw const size).cast::<libc::c_void>(),
      size_of::<libc::c_int>() as libc::socklen_t,
    )
  };
  assert_eq!(res, 0, "setsockopt {opt} failed");
}

/// Creates one driver and its wake handle.
fn new_driver() -> (Rc<MacDriver>, MacWake) {
  MacDriver::new(&DriverCfg::new()).expect("create the macOS driver")
}

/// Opens and adopts one datagram socket.
fn open_dgram(driver: &MacDriver, domain: Domain, cfg: &SockCfg) -> Sock {
  let unbound = driver
    .sock_open(domain, SockType::Dgram, cfg)
    .expect("open the datagram socket");
  driver
    .sock_adopt(unbound)
    .expect("adopt the datagram socket")
}

/// Binds one IPv4 datagram socket to an ephemeral loopback port.
fn bound_v4(driver: &MacDriver) -> (Sock, SocketAddr) {
  let sock = open_dgram(driver, Domain::V4, &SockCfg::new());
  let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback address");
  driver
    .udp_bind(&sock, addr)
    .expect("bind the datagram socket");
  let local = driver
    .udp_local_addr(&sock)
    .expect("read the bound address");
  (sock, local)
}

/// Binds one IPv6 datagram socket, or reports that loopback is unavailable.
fn bound_v6(driver: &MacDriver) -> Option<(Sock, SocketAddr)> {
  bound_v6_mode(driver, true, "[::1]:0")
}

/// Binds one dual-stack IPv6 datagram socket, or reports that it is unavailable.
fn bound_v6_dual(driver: &MacDriver) -> Option<(Sock, SocketAddr)> {
  bound_v6_mode(driver, false, "[::]:0")
}

/// Binds one IPv6 datagram socket with the requested `v6_only` mode at `bind`.
fn bound_v6_mode(driver: &MacDriver, v6_only: bool, bind: &str) -> Option<(Sock, SocketAddr)> {
  let cfg = SockCfg::new().with_v6_only(Some(v6_only));
  let unbound = match driver.sock_open(Domain::V6, SockType::Dgram, &cfg) {
    Ok(unbound) => unbound,
    Err(err) if err.raw_os_error() == Some(libc::EAFNOSUPPORT) => {
      eprintln!("skipping IPv6 case: {err}");
      return None;
    }
    Err(err) => panic!("open the IPv6 socket: {err}"),
  };
  let sock = driver.sock_adopt(unbound).expect("adopt the IPv6 socket");
  let addr: SocketAddr = bind.parse().expect("IPv6 bind address");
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
    Err(err) => panic!("bind the IPv6 socket: {err}"),
  }
  let local = driver
    .udp_local_addr(&sock)
    .expect("read the IPv6 bound address");
  Some((sock, local))
}

/// Runs the test named `name` again in a child that forces the per-message path.
fn run_fallback_child(name: &str) {
  let exe = env::current_exe().expect("locate the test binary");
  let status = Command::new(exe)
    .args(["--exact", name, "--nocapture"])
    .env(FALLBACK_ENV, "1")
    .status()
    .expect("spawn the fallback child");
  assert!(status.success(), "the per-message fallback child failed");
}

/// Blocks until the kernel reports `fd` as readable.
fn wait_readable(fd: libc::c_int) {
  let mut pfd = libc::pollfd {
    fd,
    events: libc::POLLIN,
    revents: 0,
  };
  loop {
    // SAFETY: `pfd` names one live descriptor and one poll entry, and the call
    // only reads its readiness.
    let ready = unsafe { libc::poll(&raw mut pfd, 1, TEST_TIMEOUT.as_millis() as libc::c_int) };
    if ready > 0 {
      return;
    }
    if ready == 0 {
      panic!("the datagram never became readable");
    }
    let err = IoError::from(io::Error::last_os_error());
    assert!(
      err.kind() == io::ErrorKind::Interrupted,
      "poll the datagram readiness: {err}"
    );
    pfd.revents = 0;
  }
}

/// Reads and discards every datagram already queued on `sock`.
fn drain_queued(driver: &MacDriver, sock: &Sock) {
  let mut scratch = [0u8; SLOT_LEN];
  while let Some(Ok(_)) = driver.try_recv_from(sock, &mut scratch) {}
}

/// Receives exactly `want` datagrams through the asynchronous batch path.
fn drain_batch(driver: &MacDriver, wake: &MacWake, sock: &Sock, want: usize) -> Vec<Vec<u8>> {
  let deadline = Instant::now() + TEST_TIMEOUT;
  let mut out = Vec::with_capacity(want);
  while out.len() < want {
    let batch = TestBatchMut {
      slot_li: (0..want - out.len()).map(|_| vec![0u8; SLOT_LEN]).collect(),
      meta_li: Vec::new(),
    };
    let (res, batch) = block_on(driver, wake, driver.udp_recv_batch(sock, batch));
    let n = res.expect("batch receive failed");
    assert!(n > 0, "batch receive made no progress");
    assert!(Instant::now() < deadline, "datagrams never arrived");
    for (slot, meta) in batch.slot_li.iter().zip(&batch.meta_li).take(n) {
      assert_eq!(meta.len, slot.len());
      out.push(slot[..meta.len].to_vec());
    }
  }
  out
}

/// Drains exactly `cnt` datagrams with the non-blocking batch path.
fn collect_try_batch(driver: &MacDriver, sock: &Sock, cnt: usize) -> Vec<(Vec<u8>, UdpPktMeta)> {
  let deadline = Instant::now() + TEST_TIMEOUT;
  let mut out = Vec::with_capacity(cnt);
  while out.len() < cnt {
    let want = cnt - out.len();
    let mut slot_li: Vec<Vec<u8>> = (0..want).map(|_| vec![0u8; SLOT_LEN]).collect();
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
        assert!(Instant::now() < deadline, "batch drain never completed");
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
      }
    }
  }
  out
}

/// Retries one non-blocking receive until a datagram arrives.
fn try_recv_ready(driver: &MacDriver, sock: &Sock, buf: &mut [u8]) -> (usize, SocketAddr) {
  let deadline = Instant::now() + TEST_TIMEOUT;
  loop {
    match driver.try_recv_from(sock, buf) {
      Some(Ok(out)) => return out,
      Some(Err(err)) => panic!("try receive failed: {err}"),
      None => {
        assert!(Instant::now() < deadline, "datagram never arrived");
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
      }
    }
  }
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

// SAFETY: every slot is decomposed with `IoBufMut::into_raw_mut`, its token stays
// in `Raw`, `set_batch_len` keeps every reported length inside the matching
// capacity, and `from_raw_mut_batch` rebuilds the container from exactly those
// tokens.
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
fn udp_loopback_roundtrip() {
  let _guard = process_guard();
  let base = open_fd_cnt();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);
  assert!(server_addr.ip().is_loopback());
  assert_ne!(server_addr.port(), 0, "the bind must choose a port");

  let payload = b"macos udp".to_vec();
  let (res, buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, payload.clone(), server_addr),
  );
  assert_eq!(res.expect("send the payload"), payload.len());
  assert_eq!(buf, payload, "the send must hand the buffer back");
  let (res, buf) = block_on(&driver, &wake, driver.udp_recv_from(&server, vec![0u8; 64]));
  let (n, peer) = res.expect("receive the payload");
  assert_eq!(n, payload.len());
  assert_eq!(peer, client_addr, "the receive must report the source");
  assert_eq!(&buf[..n], payload.as_slice());

  // A zero-byte datagram is a valid datagram, not end of stream.
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, Vec::<u8>::new(), server_addr),
  );
  assert_eq!(res.expect("send the empty datagram"), 0);
  let (res, _buf) = block_on(&driver, &wake, driver.udp_recv_from(&server, vec![0u8; 8]));
  let (n, peer) = res.expect("receive the empty datagram");
  assert_eq!(n, 0);
  assert_eq!(peer, client_addr);

  // A connected socket keeps its local address readable and its sends working.
  driver
    .udp_connect(&client, server_addr)
    .expect("connect the datagram socket");
  assert_eq!(
    driver
      .udp_local_addr(&client)
      .expect("read the connected local address"),
    client_addr
  );
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, b"after".to_vec(), server_addr),
  );
  assert_eq!(res.expect("send from the connected socket"), 5);
  let (res, buf) = block_on(&driver, &wake, driver.udp_recv_from(&server, vec![0u8; 8]));
  let (n, peer) = res.expect("receive from the unconnected peer");
  assert_eq!(&buf[..n], b"after".as_slice());
  assert_eq!(peer, client_addr);

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");

  if let Some((server6, server6_addr)) = bound_v6(&driver) {
    let (client6, client6_addr) =
      bound_v6(&driver).expect("IPv6 loopback became unavailable between binds");
    let (res, _buf) = block_on(
      &driver,
      &wake,
      driver.udp_send_to(&client6, b"v6".to_vec(), server6_addr),
    );
    assert_eq!(res.expect("send over IPv6"), 2);
    let (res, buf) = block_on(&driver, &wake, driver.udp_recv_from(&server6, vec![0u8; 8]));
    let (n, peer) = res.expect("receive over IPv6");
    assert_eq!(&buf[..n], b"v6".as_slice());
    assert_eq!(peer, client6_addr);
    driver
      .udp_connect(&client6, server6_addr)
      .expect("connect the IPv6 socket");
    assert_eq!(
      driver
        .udp_local_addr(&client6)
        .expect("read the IPv6 local address"),
      client6_addr
    );
    block_on(&driver, &wake, driver.sock_close(client6)).expect("close the IPv6 client");
    block_on(&driver, &wake, driver.sock_close(server6)).expect("close the IPv6 server");
  }

  drop(wake);
  drop(driver);
  assert_eq!(open_fd_cnt(), base, "descriptors leaked");
}

#[test]
fn udp_batch_64_lossless() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);
  set_buf(server.raw_fd(), libc::SO_RCVBUF, 1 << 20);

  let payload_li: Vec<Vec<u8>> = (0..BATCH_CNT).map(|i| vec![i as u8; 8 + i % 9]).collect();
  let batch = TestBatch {
    pkt_li: payload_li.clone(),
    addr_li: vec![server_addr; BATCH_CNT],
  };
  let (res, batch) = block_on(&driver, &wake, driver.udp_send_batch(&client, batch));
  assert_eq!(res.expect("batch send failed"), BATCH_CNT);
  assert_eq!(
    batch.pkt_li.len(),
    BATCH_CNT,
    "the batch must come back intact"
  );

  let mut seen_li = Vec::with_capacity(BATCH_CNT);
  while seen_li.len() < BATCH_CNT {
    let batch = TestBatchMut {
      slot_li: (0..BATCH_CNT).map(|_| vec![0u8; 64]).collect(),
      meta_li: Vec::new(),
    };
    let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
    let n = res.expect("batch receive failed");
    assert!(n > 0, "batch receive made no progress");
    for (slot, meta) in batch.slot_li.iter().zip(&batch.meta_li).take(n) {
      assert_eq!(meta.addr, client_addr, "batch receive lost the source");
      seen_li.push(slot[..meta.len].to_vec());
    }
  }
  let mut want = payload_li;
  want.sort();
  seen_li.sort();
  assert_eq!(seen_li, want, "batch payloads were lost or corrupted");

  // Broadcast mode: one destination receives the whole burst in send order.
  let pkt_li: Vec<Vec<u8>> = (0..BATCH_CNT).map(|i| vec![i as u8; 4]).collect();
  let pkt_ref_li: Vec<&[u8]> = pkt_li.iter().map(Vec::as_slice).collect();
  let res = driver.try_send_batch(&client, &pkt_ref_li, &[server_addr]);
  assert_eq!(
    res
      .expect("broadcast must not block")
      .expect("broadcast failed"),
    BATCH_CNT
  );
  let drained = collect_try_batch(&driver, &server, BATCH_CNT);
  for (i, (data, meta)) in drained.iter().enumerate() {
    assert_eq!(meta.len, 4);
    assert_eq!(meta.addr, client_addr);
    assert_eq!(data.as_slice(), [i as u8; 4].as_slice());
  }

  // An empty batch sends nothing, whether the destination list is empty or not.
  let res = driver.try_send_batch(&client, &[], &[]);
  assert_eq!(
    res
      .expect("the empty batch must not block")
      .expect("the empty batch failed"),
    0
  );
  let res = driver.try_send_batch(&client, &[], &[server_addr]);
  assert_eq!(
    res
      .expect("the empty packet list must not block")
      .expect("the empty packet list failed"),
    0
  );
  let empty = TestBatch {
    pkt_li: Vec::new(),
    addr_li: Vec::new(),
  };
  let (res, _batch) = block_on(&driver, &wake, driver.udp_send_batch(&client, empty));
  assert_eq!(res.expect("the empty batch send failed"), 0);

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
}

#[test]
fn udp_connected_batch_peer() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (other, other_addr) = bound_v4(&driver);
  let (client, _client_addr) = bound_v4(&driver);
  driver
    .udp_connect(&client, server_addr)
    .expect("connect the datagram socket");

  // A burst to the connected peer is accepted by the batched fast path.
  let pkt_li: [&[u8]; 3] = [b"a", b"bb", b"ccc"];
  let res = driver.try_send_batch(&client, &pkt_li, &[server_addr]);
  assert_eq!(
    res
      .expect("a peer burst must not block")
      .expect("a peer burst failed"),
    3
  );
  let got: Vec<Vec<u8>> = collect_try_batch(&driver, &server, 3)
    .into_iter()
    .map(|(data, _meta)| data)
    .collect();
  assert_eq!(got, vec![b"a".to_vec(), b"bb".to_vec(), b"ccc".to_vec()]);

  // XNU ignores header addresses on the batched fast path of a connected socket,
  // so a different destination is rejected instead of reaching the peer.
  let err = driver
    .try_send_batch(&client, &pkt_li, &[other_addr])
    .expect("a mismatched burst must report an error")
    .expect_err("a mismatched burst was accepted");
  assert_eq!(err.raw_os_error(), Some(libc::EISCONN));
  let addr_li = [server_addr, other_addr];
  let mixed_li: [&[u8]; 2] = [b"x", b"y"];
  let err = driver
    .try_send_batch(&client, &mixed_li, &addr_li)
    .expect("a mixed burst must report an error")
    .expect_err("a mixed burst was accepted");
  assert_eq!(err.raw_os_error(), Some(libc::EISCONN));
  let err = driver
    .try_send_to(&client, b"x", other_addr)
    .expect("a mismatched send must report an error")
    .expect_err("a mismatched send was accepted");
  assert_eq!(err.raw_os_error(), Some(libc::EISCONN));
  let err = driver
    .try_send_gso(&client, &[b"x".as_slice()], other_addr, 1)
    .expect("a mismatched segmented send must report an error")
    .expect_err("a mismatched segmented send was accepted");
  assert_eq!(err.raw_os_error(), Some(libc::EISCONN));

  // The connected peer still receives a segmented send.
  let payload = b"split".to_vec();
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_gso(&client, payload.clone(), server_addr, 2),
  );
  assert_eq!(res.expect("a peer segmented send failed"), payload.len());
  let got = drain_batch(&driver, &wake, &server, 3);
  assert_eq!(got.concat(), payload);

  // The asynchronous single send reports the same mismatch.
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, b"x".to_vec(), other_addr),
  );
  assert_eq!(
    res
      .expect_err("a mismatched asynchronous send was accepted")
      .raw_os_error(),
    Some(libc::EISCONN)
  );

  // None of the rejected attempts reached the other socket.
  let mut scratch = [0u8; 8];
  assert!(driver.try_recv_from(&other, &mut scratch).is_none());

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
  block_on(&driver, &wake, driver.sock_close(other)).expect("close the other socket");
}

#[test]
fn udp_try_fast_path() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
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

  // A queued datagram drains without waiting.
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
  assert_eq!(&buf[..n], b"fast".as_slice());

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
    res
      .expect("paired mode must not block")
      .expect("paired send failed"),
    6
  );
  let first: Vec<Vec<u8>> = collect_try_batch(&driver, &server, 3)
    .into_iter()
    .map(|(data, _meta)| data)
    .collect();
  let second: Vec<Vec<u8>> = collect_try_batch(&driver, &server_b, 3)
    .into_iter()
    .map(|(data, _meta)| data)
    .collect();
  assert_eq!(first, vec![vec![0u8; 3], vec![2u8; 3], vec![4u8; 3]]);
  assert_eq!(second, vec![vec![1u8; 3], vec![3u8; 3], vec![5u8; 3]]);

  // An empty destination list is a caller contract violation, refused before
  // any datagram leaves (see the batch send contract in `hio_trait::udp`).
  let err = driver
    .try_send_batch(&client, &[b"x".as_slice()], &[])
    .expect("an empty destination list must not block")
    .expect_err("an empty destination list must be refused");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  // The vectored send reports payload bytes, not segment counts.
  let seg_li: [&[u8]; 3] = [b"one", b"two", b"six"];
  let res = driver.try_send_gso(&client, &seg_li, server_addr, 3);
  assert_eq!(
    res
      .expect("vectored send must not block")
      .expect("vectored send failed"),
    9
  );
  let drained = collect_try_batch(&driver, &server, 3);
  let joined: Vec<u8> = drained
    .iter()
    .flat_map(|(data, _meta)| data.iter().copied())
    .collect();
  assert_eq!(joined, b"onetwosix".as_slice());

  // A zero segment size is refused before any datagram leaves.
  let err = driver
    .try_send_gso(&client, &[b"x".as_slice()], server_addr, 0)
    .expect("a zero segment size must be reported")
    .expect_err("a zero segment size was accepted");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  let res = driver.try_send_gso(&client, &[], server_addr, 4);
  assert_eq!(
    res
      .expect("an empty segment list must not block")
      .expect("an empty segment list failed"),
    0
  );

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
  block_on(&driver, &wake, driver.sock_close(server_b)).expect("close the second server");
}

#[test]
fn udp_send_gso_split_seg() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (client, _client_addr) = bound_v4(&driver);
  set_buf(server.raw_fd(), libc::SO_RCVBUF, 1 << 20);

  // An exact multiple yields one intact datagram per segment.
  let seg = 1200usize;
  let payload: Vec<u8> = (0..4 * seg).map(|i| (i % 251) as u8).collect();
  let (res, buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_gso(&client, payload.clone(), server_addr, seg as u16),
  );
  assert_eq!(res.expect("gso send failed"), payload.len());
  assert_eq!(buf, payload, "the send must hand the buffer back");
  let got = drain_batch(&driver, &wake, &server, 4);
  assert_eq!(got.iter().map(Vec::len).collect::<Vec<_>>(), [seg; 4]);
  assert_eq!(got.concat(), payload);

  // A trailing short segment is allowed.
  let short: Vec<u8> = (0..4 * seg + 10).map(|i| (i % 239) as u8).collect();
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_gso(&client, short.clone(), server_addr, seg as u16),
  );
  assert_eq!(res.expect("short trailing segment failed"), short.len());
  let got = drain_batch(&driver, &wake, &server, 5);
  assert_eq!(
    got.iter().map(Vec::len).collect::<Vec<_>>(),
    [seg, seg, seg, seg, 10]
  );
  assert_eq!(got.concat(), short);

  // More segments than one batched call may carry are split into windows.
  let seg = 40usize;
  let seg_cnt = 65usize;
  let payload: Vec<u8> = (0..seg * seg_cnt).map(|i| (i % 251) as u8).collect();
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_gso(&client, payload.clone(), server_addr, seg as u16),
  );
  assert_eq!(res.expect("windowed gso send failed"), payload.len());
  let got = drain_batch(&driver, &wake, &server, seg_cnt);
  assert_eq!(got.len(), seg_cnt);
  assert!(got.iter().all(|part| part.len() == seg));
  assert_eq!(got.concat(), payload);

  // A payload below one segment still travels as one datagram.
  let tiny = vec![7u8; 100];
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_gso(&client, tiny.clone(), server_addr, 1200),
  );
  assert_eq!(res.expect("single segment send failed"), tiny.len());
  let got = drain_batch(&driver, &wake, &server, 1);
  assert_eq!(got[0], tiny);

  // A zero segment size is refused before any datagram leaves.
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_gso(&client, vec![1u8; 8], server_addr, 0),
  );
  assert_eq!(
    res.expect_err("a zero segment size was accepted").kind(),
    io::ErrorKind::InvalidInput
  );

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
}

#[test]
fn udp_tuning_and_ecn() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (client, _client_addr) = bound_v4(&driver);

  driver.set_gro(&server, true).expect("enable coalescing");
  driver.set_gro(&server, false).expect("disable coalescing");
  assert_eq!(
    driver.gso_max_seg(&client),
    1,
    "macOS has no kernel segmentation offload"
  );

  // The ECN code point of the traffic-class byte reaches the peer.
  let tos = 0x02u8;
  driver
    .set_tos_ecn(&client, tos)
    .expect("set the ECN code point");
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, b"ecn".to_vec(), server_addr),
  );
  assert_eq!(res.expect("send the marked datagram"), 3);
  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("receive the marked datagram"), 1);
  assert_eq!(
    batch.meta_li[0].ecn & 0x03,
    tos & 0x03,
    "the ECN mark was lost on loopback"
  );

  // The IPv6 traffic class travels through the same ancillary decoder.
  if let Some((server6, server6_addr)) = bound_v6(&driver) {
    let (client6, _client6_addr) =
      bound_v6(&driver).expect("IPv6 loopback became unavailable between binds");
    driver
      .set_tos_ecn(&client6, tos)
      .expect("set the IPv6 traffic class");
    let (res, _buf) = block_on(
      &driver,
      &wake,
      driver.udp_send_to(&client6, b"ecn6".to_vec(), server6_addr),
    );
    assert_eq!(res.expect("send the marked IPv6 datagram"), 4);
    let batch = TestBatchMut {
      slot_li: vec![vec![0u8; 16]],
      meta_li: Vec::new(),
    };
    let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server6, batch));
    assert_eq!(res.expect("receive the marked IPv6 datagram"), 1);
    assert_eq!(
      batch.meta_li[0].ecn & 0x03,
      tos & 0x03,
      "the IPv6 ECN mark was lost on loopback"
    );
    block_on(&driver, &wake, driver.sock_close(client6)).expect("close the IPv6 client");
    block_on(&driver, &wake, driver.sock_close(server6)).expect("close the IPv6 server");
  }

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
}

#[test]
fn udp_cancel_and_foreign_handle() {
  let _guard = process_guard();
  let base = open_fd_cnt();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (client, _client_addr) = bound_v4(&driver);
  let live = open_fd_cnt();

  // Dropping a parked receive must restore its buffer and release nothing else.
  {
    let future = driver.udp_recv_from(&server, vec![0u8; 16]);
    assert!(
      poll_once(&wake, future).is_pending(),
      "an empty socket must park the receive"
    );
  }
  {
    let batch = TestBatchMut {
      slot_li: (0..4).map(|_| vec![0u8; 16]).collect(),
      meta_li: Vec::new(),
    };
    let future = driver.udp_recv_batch(&server, batch);
    assert!(
      poll_once(&wake, future).is_pending(),
      "an empty socket must park the batch receive"
    );
  }
  assert_eq!(
    open_fd_cnt(),
    live,
    "a cancelled receive leaked a descriptor"
  );

  // The socket still works after the cancellations.
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, b"live".to_vec(), server_addr),
  );
  assert_eq!(res.expect("send after cancellation"), 4);
  let (res, buf) = block_on(&driver, &wake, driver.udp_recv_from(&server, vec![0u8; 8]));
  let (n, _peer) = res.expect("receive after cancellation");
  assert_eq!(&buf[..n], b"live".as_slice());

  // A handle adopted by another loop must be rejected by every operation.
  let (foreign, foreign_wake) = new_driver();
  let addr: SocketAddr = "127.0.0.1:0".parse().expect("loopback address");
  let err = foreign
    .udp_bind(&server, addr)
    .expect_err("a foreign bind must fail");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  let err = foreign
    .udp_local_addr(&server)
    .expect_err("a foreign local-address lookup must fail");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  let err = foreign
    .set_tos_ecn(&server, 0)
    .expect_err("a foreign tuning call must fail");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  let err = foreign
    .try_recv_from(&server, &mut [0u8; 4][..])
    .expect("a foreign receive must report an error")
    .expect_err("a foreign receive was accepted");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  let err = foreign
    .try_send_to(&server, b"x", addr)
    .expect("a foreign send must report an error")
    .expect_err("a foreign send was accepted");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
  let (res, _buf) = block_on(
    &foreign,
    &foreign_wake,
    foreign.udp_send_to(&server, b"x".to_vec(), addr),
  );
  assert_eq!(
    res
      .expect_err("a foreign asynchronous send was accepted")
      .kind(),
    io::ErrorKind::InvalidInput
  );
  drop(foreign_wake);
  drop(foreign);

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
  drop(wake);
  drop(driver);
  assert_eq!(open_fd_cnt(), base, "descriptors leaked");
}

#[test]
fn udp_batch_without_msg_x() {
  // The parent starts a child with the fallback enabled, so the per-message
  // `recvmsg`/`sendmsg` path runs even on a kernel that offers the batched calls.
  if env::var_os(FALLBACK_ENV).is_some() {
    fallback_roundtrip();
    return;
  }
  run_fallback_child("udp_batch_without_msg_x");
}

/// Moves batches through the per-message fallback path.
fn fallback_roundtrip() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);
  set_buf(server.raw_fd(), libc::SO_RCVBUF, 1 << 20);

  let pkt_li: Vec<Vec<u8>> = (0..8).map(|i| vec![i as u8; 6]).collect();
  let batch = TestBatch {
    pkt_li: pkt_li.clone(),
    addr_li: vec![server_addr; 8],
  };
  let (res, _batch) = block_on(&driver, &wake, driver.udp_send_batch(&client, batch));
  assert_eq!(res.expect("fallback batch send failed"), 8);
  let mut got = drain_batch(&driver, &wake, &server, 8);
  got.sort();
  let mut want = pkt_li;
  want.sort();
  assert_eq!(got, want);
  assert_eq!(
    client_addr,
    driver.udp_local_addr(&client).expect("local address")
  );

  // The coalesced send also uses one `sendmsg` per segment in the fallback.
  let payload: Vec<u8> = (0..300).map(|i| (i % 251) as u8).collect();
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_gso(&client, payload.clone(), server_addr, 100),
  );
  assert_eq!(res.expect("fallback coalesced send failed"), payload.len());
  let got = drain_batch(&driver, &wake, &server, 3);
  assert_eq!(got.concat(), payload);

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
}

#[test]
fn udp_send_batch_cancel_safety() {
  let _guard = process_guard();
  let base = open_fd_cnt();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (client, _client_addr) = bound_v4(&driver);
  set_buf(client.raw_fd(), libc::SO_SNDBUF, TIGHT_BUF as libc::c_int);
  set_buf(server.raw_fd(), libc::SO_RCVBUF, TIGHT_BUF as libc::c_int);
  let live = open_fd_cnt();
  assert_eq!(driver.ready_live_cnt(), 2, "each handle owns one slot");

  // The parked send state cannot be produced on Darwin, so the cancelled batch
  // is exercised on the receive side, which parks on an empty socket
  // deterministically: the guard must unwind mid-wait, release no descriptor and
  // leave the readiness table untouched.
  let batch = TestBatchMut {
    slot_li: (0..BATCH_CNT).map(|_| vec![0u8; 64]).collect(),
    meta_li: Vec::new(),
  };
  assert!(
    poll_once(&wake, driver.udp_recv_batch(&server, batch)).is_pending(),
    "an empty socket must park the batch receive"
  );
  assert_eq!(
    driver.ready_live_cnt(),
    2,
    "a cancelled batch leaked a readiness slot"
  );
  assert_eq!(open_fd_cnt(), live, "a cancelled batch leaked a descriptor");

  // Darwin applies no send backpressure to loopback UDP: the receiver discards
  // the datagrams that overflow its queue while every send still succeeds, so a
  // tight send buffer cannot park `udp_send_batch`. This bounded probe pins that
  // behaviour, which is why no pending send exists to cancel above.
  let pkt_li: Vec<Vec<u8>> = (0..BATCH_CNT).map(|_| vec![b'x'; 64]).collect();
  let pkt_ref_li: Vec<&[u8]> = pkt_li.iter().map(Vec::as_slice).collect();
  for _ in 0..PRESSURE_PROBE_CNT {
    let res = driver
      .try_send_batch(&client, &pkt_ref_li, &[server_addr])
      .expect("a loopback burst must never block on Darwin");
    assert_eq!(res.expect("a loopback burst failed"), BATCH_CNT);
  }
  drain_queued(&driver, &server);

  // The sockets keep working after the cancellation.
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the probed server");
  let (server, server_addr) = bound_v4(&driver);
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, b"live".to_vec(), server_addr),
  );
  assert_eq!(res.expect("send after cancellation"), 4);
  let (res, buf) = block_on(&driver, &wake, driver.udp_recv_from(&server, vec![0u8; 8]));
  let (n, _peer) = res.expect("receive after cancellation");
  assert_eq!(&buf[..n], b"live".as_slice());

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
  drop(wake);
  drop(driver);
  assert_eq!(open_fd_cnt(), base, "descriptors leaked");
}

/// Receives one oversized datagram through `udp_recv_batch` and checks the bound.
fn truncated_datagram_case() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (client, client_addr) = bound_v4(&driver);

  let payload = vec![0xa5u8; BIG_PKT_LEN];
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, payload, server_addr),
  );
  assert_eq!(res.expect("send the oversized datagram"), BIG_PKT_LEN);

  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; TINY_SLOT]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("receive the oversized datagram"), 1);
  assert_eq!(
    batch.meta_li[0].len, TINY_SLOT,
    "the slot capacity must bound the reported length"
  );
  assert_eq!(batch.slot_li[0].len(), TINY_SLOT);
  assert_eq!(batch.meta_li[0].addr, client_addr);
  assert_eq!(batch.slot_li[0], vec![0xa5u8; TINY_SLOT]);

  // A real zero-byte datagram must still count as one datagram: it names its
  // sender, unlike the end-of-stream report of a read-shut socket.
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, Vec::new(), server_addr),
  );
  assert_eq!(res.expect("send the empty datagram"), 0);
  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
  assert_eq!(
    res.expect("receive the empty datagram"),
    1,
    "a zero-byte datagram must count"
  );
  assert_eq!(batch.meta_li[0].len, 0);
  assert_eq!(batch.meta_li[0].addr, client_addr);

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
}

#[test]
fn udp_recv_batch_truncates_oversized() {
  // Both receive implementations must bound the length by the slot capacity.
  truncated_datagram_case();
  if env::var_os(FALLBACK_ENV).is_none() {
    run_fallback_child("udp_recv_batch_truncates_oversized");
  }
}

/// Applies `SHUT_RD` to a connected datagram socket and checks the batch EOF path.
fn shutdown_read_case() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (client, client_addr) = bound_v4(&driver);

  // Darwin refuses `SHUT_RD` on an unconnected datagram socket, so the receiver
  // is fixed to the peer first.
  let (server, _server_addr) = bound_v4(&driver);
  driver
    .udp_connect(&server, client_addr)
    .expect("connect the receiving socket");
  // SAFETY: `server` is a live connected socket, and the call only changes its
  // receive state.
  let res = unsafe { libc::shutdown(server.raw_fd(), libc::SHUT_RD) };
  assert_eq!(res, 0, "shutdown the read side");

  // An empty read-shut socket reports end of stream instead of parking.
  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]; 4],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("the read-shut socket must not fail"), 0);
  assert!(batch.meta_li.is_empty());
  assert!(
    batch.slot_li.iter().all(Vec::is_empty),
    "an end-of-stream batch must set no length"
  );
  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, _batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
  assert_eq!(
    res.expect("a read-shut socket must stay at end of stream"),
    0
  );
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the read-shut socket");

  // A queued datagram does not survive `SHUT_RD`: XNU flushes the receive queue
  // of a datagram socket, so the first batch after the shutdown already reports
  // end of stream even though the datagram was readable just before it.
  let (server, server_addr) = bound_v4(&driver);
  driver
    .udp_connect(&server, client_addr)
    .expect("connect the receiving socket");
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, b"queued".to_vec(), server_addr),
  );
  assert_eq!(res.expect("send the queued datagram"), 6);
  wait_readable(server.raw_fd());
  // SAFETY: `server` is a live connected socket, and the call only changes its
  // receive state.
  let res = unsafe { libc::shutdown(server.raw_fd(), libc::SHUT_RD) };
  assert_eq!(res, 0, "shutdown the read side");
  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, _batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
  assert_eq!(
    res.expect("a flushed socket must report end of stream"),
    0,
    "SHUT_RD discards the queued datagram"
  );

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
}

#[test]
fn udp_shutdown_read_batch_eof() {
  shutdown_read_case();
  if env::var_os(FALLBACK_ENV).is_none() {
    run_fallback_child("udp_shutdown_read_batch_eof");
  }
}

/// Checks that a connected socket rejects a foreign batch destination.
fn connected_mismatch_case() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);
  let (other, other_addr) = bound_v4(&driver);
  let (client, _client_addr) = bound_v4(&driver);
  driver
    .udp_connect(&client, server_addr)
    .expect("connect the client");

  let pkt_li: [&[u8]; 2] = [b"x", b"y"];
  let err = driver
    .try_send_batch(&client, &pkt_li, &[other_addr])
    .expect("a mismatched batch must report an error")
    .expect_err("a mismatched batch was accepted");
  assert_eq!(err.raw_os_error(), Some(libc::EISCONN));
  let err = driver
    .try_send_gso(&client, &[b"x".as_slice()], other_addr, 1)
    .expect("a mismatched segmented send must report an error")
    .expect_err("a mismatched segmented send was accepted");
  assert_eq!(err.raw_os_error(), Some(libc::EISCONN));

  // The matching peer still travels through the selected send path: the batched
  // call ignores the header address, while the fallback retries `sendmsg`
  // without it after the kernel answers `EISCONN`.
  let res = driver.try_send_batch(&client, &pkt_li, &[server_addr]);
  assert_eq!(
    res
      .expect("a peer batch must not block")
      .expect("a peer batch failed"),
    2
  );
  let got: Vec<Vec<u8>> = collect_try_batch(&driver, &server, 2)
    .into_iter()
    .map(|(data, _meta)| data)
    .collect();
  assert_eq!(got, vec![b"x".to_vec(), b"y".to_vec()]);

  // A different plain IPv6 address is not the peer just because the port
  // agrees: neither address has an IPv4-mapped form, which a mapped-only
  // comparison would read as equality.
  if let Some((server6, server6_addr)) = bound_v6(&driver) {
    let (client6, _client6_addr) =
      bound_v6(&driver).expect("IPv6 loopback became unavailable between binds");
    driver
      .udp_connect(&client6, server6_addr)
      .expect("connect the IPv6 client");
    let stranger = SocketAddr::new(
      Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 2).into(),
      server6_addr.port(),
    );
    let err = driver
      .try_send_batch(&client6, &[b"x".as_slice()], &[stranger])
      .expect("a foreign IPv6 destination must report an error")
      .expect_err("a foreign IPv6 destination was accepted");
    assert_eq!(err.raw_os_error(), Some(libc::EISCONN));
    let res = driver.try_send_batch(&client6, &[b"peer".as_slice()], &[server6_addr]);
    assert_eq!(
      res
        .expect("an IPv6 peer batch must not block")
        .expect("an IPv6 peer batch failed"),
      1
    );
    let got = collect_try_batch(&driver, &server6, 1);
    assert_eq!(got[0].0, b"peer".to_vec());
    block_on(&driver, &wake, driver.sock_close(client6)).expect("close the IPv6 client");
    block_on(&driver, &wake, driver.sock_close(server6)).expect("close the IPv6 server");
  }

  // None of the rejected attempts reached the other socket.
  let mut scratch = [0u8; 8];
  assert!(driver.try_recv_from(&other, &mut scratch).is_none());

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
  block_on(&driver, &wake, driver.sock_close(other)).expect("close the other socket");
}

#[test]
fn udp_connected_send_eisconn() {
  connected_mismatch_case();
  if env::var_os(FALLBACK_ENV).is_none() {
    run_fallback_child("udp_connected_send_eisconn");
  }
}

#[test]
fn udp_sock_from_std_roundtrip() {
  let _guard = process_guard();
  let base = open_fd_cnt();
  let (driver, wake) = new_driver();
  let (server, server_addr) = bound_v4(&driver);

  let std_udp = UdpSocket::bind("127.0.0.1:0").expect("bind the standard udp socket");
  let client_addr = std_udp.local_addr().expect("read the standard udp address");
  let client = driver
    .sock_from_std_udp(std_udp)
    .expect("adopt the standard udp socket");
  assert_eq!(client.sock_type(), SockType::Dgram);
  assert_eq!(client.domain(), Domain::V4);
  assert_eq!(
    driver
      .udp_local_addr(&client)
      .expect("read the adopted address"),
    client_addr
  );
  assert_eq!(driver.ready_live_cnt(), 2, "each handle owns one slot");

  let (res, buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, b"std".to_vec(), server_addr),
  );
  assert_eq!(res.expect("send from the adopted socket"), 3);
  assert_eq!(buf, b"std".to_vec());
  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
  assert_eq!(res.expect("receive from the adopted socket"), 1);
  assert_eq!(&batch.slot_li[0][..3], b"std".as_slice());
  assert_eq!(batch.meta_li[0].addr, client_addr);

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the adopted socket");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
  drop(wake);
  drop(driver);
  assert_eq!(open_fd_cnt(), base, "descriptors leaked");
}

#[test]
fn udp_dual_stack_ecn() {
  let _guard = process_guard();
  let base = open_fd_cnt();
  let (driver, wake) = new_driver();
  let Some((server, server_addr)) = bound_v6_dual(&driver) else {
    return;
  };
  let port = server_addr.port();
  assert_ne!(port, 0, "the bind must choose a port");
  let (client, client_addr) = bound_v4(&driver);

  let tos = 0x02u8;
  driver
    .set_tos_ecn(&client, tos)
    .expect("set the v4 ECN code point");
  driver
    .set_tos_ecn(&server, tos)
    .expect("set the dual-stack traffic class");

  // A v4 datagram reaches the dual-stack socket through the IPv6 receive path.
  let dest = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&client, b"v4".to_vec(), dest),
  );
  assert_eq!(res.expect("send a v4 datagram"), 2);
  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&server, batch));
  assert_eq!(
    res.expect("receive a v4 datagram on the dual-stack socket"),
    1
  );
  assert_eq!(&batch.slot_li[0][..2], b"v4".as_slice());
  assert_eq!(
    batch.meta_li[0].ecn & 0x03,
    tos & 0x03,
    "the v4 mark was lost on the dual-stack socket"
  );
  assert_eq!(
    batch.meta_li[0].addr,
    SocketAddr::new(
      Ipv4Addr::LOCALHOST.to_ipv6_mapped().into(),
      client_addr.port()
    ),
    "the v4 sender must arrive in its mapped form"
  );

  // The traffic class set on the dual-stack socket reaches an IPv4 peer.
  let mapped = SocketAddr::new(
    Ipv4Addr::LOCALHOST.to_ipv6_mapped().into(),
    client_addr.port(),
  );
  let (res, _buf) = block_on(
    &driver,
    &wake,
    driver.udp_send_to(&server, b"back".to_vec(), mapped),
  );
  assert_eq!(
    res.expect("send from the dual-stack socket to a mapped peer"),
    4
  );
  let batch = TestBatchMut {
    slot_li: vec![vec![0u8; 16]],
    meta_li: Vec::new(),
  };
  let (res, batch) = block_on(&driver, &wake, driver.udp_recv_batch(&client, batch));
  assert_eq!(res.expect("receive the marked datagram"), 1);
  assert_eq!(&batch.slot_li[0][..4], b"back".as_slice());
  assert_eq!(
    batch.meta_li[0].ecn & 0x03,
    tos & 0x03,
    "the dual-stack mark was lost on the IPv4 peer"
  );

  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the dual-stack socket");
  drop(wake);
  drop(driver);
  assert_eq!(open_fd_cnt(), base, "descriptors leaked");
}
