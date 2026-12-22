#![cfg(all(target_os = "windows", feature = "tcp"))]

//! Integration tests of the Windows TCP layer.
//!
//! Each test runs one driver on one thread and drives it with a real waker: the
//! future parks inside `submit_wait`, and the completion harvested from the
//! completion port wakes the very task that is waiting. No test polls in a loop
//! without a matching wait.
//!
//! The suite pins the observable contracts: the extension cache performs each
//! `WSAIoctl` once, an adopted socket reports the skip-completion mode, the
//! managed receive rents exactly the class `FIONREAD` announced and nothing
//! while idle, an accepted handle survives a hand-off to another loop, a
//! cancelled future leaves neither a slot nor an orphan behind, and
//! `TransmitFile` moves a whole file range from a non-zero offset.

#![expect(
  clippy::disallowed_methods,
  reason = "the test drives real peer threads and a std channel across cores"
)]
#[cfg(feature = "fs")]
use std::{
  env, fs,
  os::windows::io::AsRawHandle,
  path::PathBuf,
  process,
  sync::atomic::{AtomicU64, Ordering},
};
use std::{
  future::{Future, poll_fn},
  io::{self, Read, Write},
  net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, TcpStream, UdpSocket},
  pin::pin,
  rc::Rc,
  sync::{Arc, mpsc},
  task::{Context, Poll, Wake as TaskWake, Waker},
  thread,
  time::{Duration, Instant},
};

use hio_buf::SizeClass;
use hio_trait::{
  Domain, DriverCfg, ErrorKind, IoBuf, IoDriver, IoError, IoResult, NetDriver, NetStdDriver,
  RemoteWake, Shutdown, SockCfg, SockType, TcpDriver,
};
use hio_win::{WinDriver, WinWake, ZeroRecvProbe};
use parking_lot::{Mutex, MutexGuard};

/// Socket handle of the Windows driver.
type Sock = <WinDriver as NetDriver>::Sock;

/// Unbound handle produced by an accept.
type Unbound = <WinDriver as NetDriver>::UnboundSock;

/// Managed buffer pool of the Windows driver.
type BufPool = <WinDriver as NetDriver>::BufPool;

/// Wall-clock bound of one asynchronous step.
const TEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Listener backlog used by every test.
const BACKLOG: i32 = 128;

/// Loopback address the IPv4 listeners bind.
const LOOPBACK_V4: SocketAddr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0));

/// Loopback address the IPv6 listener binds.
const LOOPBACK_V6: SocketAddr = SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0));

/// Payload bytes moved over the backpressured socket in the half-close test.
const BIG_LEN: usize = 512 * 1024;

/// Socket buffer size that forces backpressure in the transfer tests.
const TIGHT_BUF: usize = 8 * 1024;

/// Largest chunk one plain receive offers the kernel.
const RECV_CHUNK: usize = 64 * 1024;

/// Payload written by a single send while the send buffer is filled.
const FILL_CHUNK: usize = 32 * 1024;

/// Rounds of a stream call cancelled after its first pending poll.
const CANCEL_ROUND: usize = 32;

/// Bound on the sends used to fill a socket buffer.
const FILL_ITER: usize = 4096;

/// First payload handed to `ConnectEx` in its large-payload edge test.
const CONNECT_LEN: usize = 256 * 1024;

/// Payload streamed through managed receives above the largest pool block.
const STREAM_LEN: usize = 128 * 1024;

/// Segments of the vector tests, above the stack table of the driver.
const SEG_CNT: usize = 24;

/// Segments that stay inside the inline table of the driver.
const INLINE_SEG_CNT: usize = 8;

/// Payload bytes carried by each segment of the vector tests.
const SEG_LEN: usize = 128;

/// Size of the file transferred by the `TransmitFile` test.
#[cfg(feature = "fs")]
const FILE_LEN: usize = 512 * 1024;

/// Offset the `TransmitFile` test starts from.
#[cfg(feature = "fs")]
const FILE_OFF: u64 = 4096;

/// Trailing bytes a past-EOF transfer must still deliver.
#[cfg(feature = "fs")]
const TAIL_LEN: usize = 1024;

/// Range requested past the file tail; the file ends first.
#[cfg(feature = "fs")]
const TAIL_REQ: u64 = 16 * 1024;

/// Offset of the trailing range; only the last [`TAIL_LEN`] bytes remain.
#[cfg(feature = "fs")]
const TAIL_OFF: u64 = (FILE_LEN - TAIL_LEN) as u64;

/// Serializes the tests that rely on a quiet completion port.
///
/// A slot table counts only the operations of its own driver, so the lock is
/// not needed for correctness; it keeps a busy sibling from stretching the
/// bounded waits of the cancellation tests.
static PROCESS_LOCK: Mutex<()> = Mutex::new(());

/// Counter that keeps temporary file names unique.
#[cfg(feature = "fs")]
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Takes the process-wide test lock, ignoring poisoning by a failed sibling.
fn process_guard() -> MutexGuard<'static, ()> {
  PROCESS_LOCK.lock()
}

/// Creates one loop and its wake handle.
fn new_driver() -> (Rc<WinDriver>, WinWake) {
  let (driver, wake) = WinDriver::new(&DriverCfg::new()).expect("create the windows driver");
  (driver, wake)
}

/// Wakes the loop that owns the task instead of spinning.
struct LoopWake {
  /// Handle that interrupts the driver's completion port.
  wake: WinWake,
}

impl LoopWake {
  /// Raises the loop wake handle.
  #[inline]
  fn raise(&self) {
    self.wake.wake().expect("wake the windows loop");
  }
}

impl TaskWake for LoopWake {
  #[inline]
  fn wake(self: Arc<Self>) {
    self.raise();
  }

  #[inline]
  fn wake_by_ref(self: &Arc<Self>) {
    self.raise();
  }
}

/// Polls `future` once with a waker that interrupts `wake`'s loop.
fn poll_once<F: Future>(wake: &WinWake, future: F) -> Poll<F::Output> {
  let waker = Waker::from(Arc::new(LoopWake { wake: wake.clone() }));
  let mut cx = Context::from_waker(&waker);
  let mut future = pin!(future);
  future.as_mut().poll(&mut cx)
}

/// Runs `future` to completion on the calling thread.
///
/// Every `Pending` turn parks inside [`IoDriver::submit_wait`], whose timeout is
/// the remaining test budget; a completion harvested from the port raises the
/// [`LoopWake`] waker, which ends the sleep and lets the future make progress.
fn block_on<F: Future>(driver: &WinDriver, wake: &WinWake, future: F) -> F::Output {
  let waker = Waker::from(Arc::new(LoopWake { wake: wake.clone() }));
  let mut cx = Context::from_waker(&waker);
  let mut future = pin!(future);
  let deadline = Instant::now() + TEST_TIMEOUT;
  loop {
    if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
      return out;
    }
    let remain = deadline.saturating_duration_since(Instant::now());
    assert!(!remain.is_zero(), "a TCP future exceeded the test deadline");
    driver
      .submit_wait(Some(remain))
      .expect("drive the windows loop");
  }
}

/// Drives the loop until every cancelled operation reported back.
fn drain_orphan(driver: &WinDriver) {
  let deadline = Instant::now() + TEST_TIMEOUT;
  while driver.orphan_cnt() > 0 {
    let remain = deadline.saturating_duration_since(Instant::now());
    assert!(
      !remain.is_zero(),
      "a cancelled operation never reported back"
    );
    driver
      .submit_wait(Some(remain))
      .expect("drive the windows loop");
  }
  assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
}

/// Polls two futures side by side on the same driver.
///
/// The send and receive halves of a backpressured transfer have to make
/// progress together; polling them from one task keeps the whole test on a
/// single core without a helper socket thread.
async fn join2<A, B>(first: impl Future<Output = A>, second: impl Future<Output = B>) -> (A, B) {
  let mut first = pin!(first);
  let mut second = pin!(second);
  let mut first_out = None;
  let mut second_out = None;
  poll_fn(|cx| {
    if first_out.is_none()
      && let Poll::Ready(out) = first.as_mut().poll(cx)
    {
      first_out = Some(out);
    }
    if second_out.is_none()
      && let Poll::Ready(out) = second.as_mut().poll(cx)
    {
      second_out = Some(out);
    }
    match (first_out.is_some(), second_out.is_some()) {
      (true, true) => {
        let Some(first) = first_out.take() else {
          unreachable!("the first half was just observed as complete");
        };
        let Some(second) = second_out.take() else {
          unreachable!("the second half was just observed as complete");
        };
        Poll::Ready((first, second))
      }
      _ => Poll::Pending,
    }
  })
  .await
}

/// Blocks rented by `pool`.
fn rented_block_cnt(pool: &BufPool) -> usize {
  pool.live_buf_cnt()
}

/// Opens, binds and listens on `bind`, reporting the address the kernel chose.
fn try_listen(
  driver: &WinDriver,
  domain: Domain,
  bind: SocketAddr,
  cfg: SockCfg,
) -> IoResult<(Sock, SocketAddr)> {
  let unbound = driver.sock_open(domain, SockType::Stream, &cfg)?;
  let sock = driver.sock_adopt(unbound)?;
  driver.tcp_bind(&sock, bind)?;
  driver.tcp_listen(&sock, BACKLOG)?;
  let addr = driver.tcp_local_addr(&sock)?;
  Ok((sock, addr))
}

/// Opens, binds and listens on a loopback socket.
fn listen(driver: &WinDriver, cfg: SockCfg) -> (Sock, SocketAddr) {
  try_listen(driver, Domain::V4, LOOPBACK_V4, cfg).expect("bind the loopback listener")
}

/// Sends every byte of `data`, honouring partial writes.
async fn send_all(driver: &WinDriver, sock: &Sock, data: &[u8]) -> IoResult<usize> {
  let mut sent = 0;
  while sent < data.len() {
    let (res, _buf) = driver.tcp_send(sock, data[sent..].to_vec()).await;
    let n = res?;
    if n == 0 {
      return Err(IoError::from(io::Error::new(
        io::ErrorKind::WriteZero,
        "the peer accepted no byte",
      )));
    }
    sent += n;
  }
  Ok(sent)
}

/// Reads until `len` bytes arrived or the peer closed the stream.
async fn read_exact_len(driver: &WinDriver, sock: &Sock, len: usize) -> IoResult<Vec<u8>> {
  let mut out = Vec::with_capacity(len);
  while out.len() < len {
    let chunk = vec![0u8; (len - out.len()).min(RECV_CHUNK)];
    let (res, buf) = driver.tcp_recv(sock, chunk).await;
    let n = res?;
    if n == 0 {
      break;
    }
    out.extend_from_slice(&buf[..n]);
  }
  Ok(out)
}

/// Reads managed blocks until `len` bytes arrived or the peer closed.
async fn read_managed_len(
  driver: &WinDriver,
  sock: &Sock,
  pool: &BufPool,
  len: usize,
) -> IoResult<Vec<u8>> {
  let mut out = Vec::with_capacity(len);
  while out.len() < len {
    let buf = driver.tcp_recv_managed(sock, pool).await?;
    if buf.is_empty() {
      break;
    }
    out.extend_from_slice(buf.as_slice());
  }
  Ok(out)
}

/// Connects a fresh loopback socket to `addr` on the calling loop.
fn connect(driver: &WinDriver, wake: &WinWake, addr: SocketAddr, cfg: SockCfg) -> Sock {
  let domain = if addr.is_ipv6() {
    Domain::V6
  } else {
    Domain::V4
  };
  let client = driver
    .sock_adopt(
      driver
        .sock_open(domain, SockType::Stream, &cfg)
        .expect("open the client"),
    )
    .expect("adopt the client");
  block_on(driver, wake, driver.tcp_connect(&client, addr)).expect("connect the client");
  client
}

/// Accepts one connection on `listener` and adopts the accepted handle.
fn accept(driver: &WinDriver, wake: &WinWake, listener: &Sock) -> Sock {
  let (unbound, _) =
    block_on(driver, wake, driver.tcp_accept_unbound(listener)).expect("accept the client");
  driver
    .sock_adopt(unbound)
    .expect("adopt the accepted socket")
}

/// Fills the send buffer of `sock` and reports whether a send finally parked.
///
/// The caller never drains the peer during the fill, so the writer reaches
/// backpressure once the kernel send buffer holds no more room.
fn fill_send_buf(driver: &WinDriver, wake: &WinWake, sock: &Sock) -> bool {
  let chunk = vec![0x5au8; FILL_CHUNK];
  for _ in 0..FILL_ITER {
    match poll_once(wake, driver.tcp_send(sock, chunk.clone())) {
      Poll::Ready((Ok(n), _buf)) => assert!(n > 0, "a partial send must move bytes"),
      Poll::Ready((Err(err), _buf)) => panic!("send failed while filling: {err}"),
      Poll::Pending => return true,
    }
  }
  false
}

#[test]
fn tcp_loopback_echo_and_unbound_handoff() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  assert!(
    listener.skip_iocp_on_success(),
    "an IFS socket must skip the completion record of an inline success"
  );

  let (slot_tx, slot_rx) = mpsc::channel::<Unbound>();
  let (addr_tx, addr_rx) = mpsc::channel::<SocketAddr>();
  let payload = b"cross-thread-handoff".to_vec();

  let client_payload = payload.clone();
  let client = thread::spawn(move || {
    let mut stream = TcpStream::connect(addr).expect("connect the loopback listener");
    stream
      .set_nodelay(true)
      .expect("disable nagle on the client");
    addr_tx
      .send(stream.local_addr().expect("read the client address"))
      .expect("report the client address");
    stream.write_all(&client_payload).expect("send the ping");
    let mut echo = vec![0u8; client_payload.len()];
    stream.read_exact(&mut echo).expect("read the echo");
    assert_eq!(echo, client_payload, "the echo must be byte exact");
  });

  let worker_payload = payload.clone();
  let worker = thread::spawn(move || {
    let (worker_driver, worker_wake) = new_driver();
    let unbound = slot_rx.recv().expect("receive the accepted socket");
    let sock = worker_driver
      .sock_adopt(unbound)
      .expect("adopt the handed-off socket");
    assert!(
      sock.skip_iocp_on_success(),
      "the adopted socket must keep the skip mode"
    );
    assert_eq!(
      worker_driver
        .tcp_local_addr(&sock)
        .expect("read the handoff local address"),
      addr,
      "the adopted socket must keep the listener address"
    );
    let (res, buf) = block_on(
      &worker_driver,
      &worker_wake,
      worker_driver.tcp_recv(&sock, vec![0u8; 64]),
    );
    let n = res.expect("receive the ping");
    assert_eq!(&buf[..n], worker_payload.as_slice());
    let (res, _) = block_on(
      &worker_driver,
      &worker_wake,
      worker_driver.tcp_send(&sock, worker_payload),
    );
    assert_eq!(res.expect("send the echo"), n);
    block_on(&worker_driver, &worker_wake, worker_driver.sock_close(sock))
      .expect("close the adopted socket");
    assert_eq!(worker_driver.live_slot_cnt(), 0, "no slot may leak");
    drop(worker_driver);
    drop(worker_wake);
  });

  let (unbound, peer) =
    block_on(&driver, &wake, driver.tcp_accept_unbound(&listener)).expect("accept the client");
  let client_addr = addr_rx.recv().expect("receive the client address");
  assert_eq!(peer, client_addr, "the accept must report the peer address");
  slot_tx
    .send(unbound)
    .expect("hand the accepted socket over");

  client
    .join()
    .expect("the client thread must finish cleanly");
  worker
    .join()
    .expect("the worker thread must finish cleanly");

  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  assert_eq!(driver.live_slot_cnt(), 0, "no slot may leak");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_ipv6_loopback_and_v6_only() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let listener_cfg = SockCfg::new().with_v6_only(Some(true));
  let (listener, addr) = match try_listen(&driver, Domain::V6, LOOPBACK_V6, listener_cfg) {
    Ok(bound) => bound,
    // A host with IPv6 disabled cannot reach its own v6 loopback.
    Err(err) if matches!(err.kind(), ErrorKind::AddrNotAvailable | ErrorKind::Other) => {
      return;
    }
    Err(err) => panic!("bind the IPv6 loopback listener: {err}"),
  };
  assert!(
    addr.is_ipv6(),
    "an IPv6 listener must report an IPv6 address"
  );

  let client = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);
  let client_addr = driver
    .tcp_local_addr(&client)
    .expect("read the client local address");
  assert!(
    client_addr.is_ipv6(),
    "the client must stay on the IPv6 family"
  );
  assert_eq!(
    driver
      .tcp_local_addr(&server)
      .expect("read the accepted local address"),
    addr,
    "the accepted socket must keep the listener address"
  );
  assert_eq!(
    driver
      .tcp_peer_addr(&server)
      .expect("read the accepted peer address"),
    client_addr,
    "the accepted socket must report the client address"
  );
  assert_eq!(
    driver
      .tcp_peer_addr(&client)
      .expect("read the client peer address"),
    addr,
    "the client must report the v6 listener address"
  );

  // The echo crosses the v6 loopback in both directions, byte exact.
  let ping = b"ipv6-loopback-ping".to_vec();
  let (res, _) = block_on(&driver, &wake, driver.tcp_send(&client, ping.clone()));
  assert_eq!(res.expect("send over the IPv6 loopback"), ping.len());
  let got = block_on(&driver, &wake, read_exact_len(&driver, &server, ping.len()))
    .expect("read over the IPv6 loopback");
  assert_eq!(got, ping, "the IPv6 echo must be byte exact");
  let (res, _) = block_on(&driver, &wake, driver.tcp_send(&server, got));
  assert_eq!(res.expect("echo over the IPv6 loopback"), ping.len());
  let back = block_on(&driver, &wake, read_exact_len(&driver, &client, ping.len()))
    .expect("read the IPv6 echo");
  assert_eq!(back, ping, "the IPv6 echo must return intact");

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the IPv6 server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the IPv6 client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the IPv6 listener");
  assert_eq!(driver.live_slot_cnt(), 0, "no slot may leak");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_ext_query_cached_once() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  let before = driver.wsa_ext_query_cnt();

  let first = TcpStream::connect(addr).expect("connect the first client");
  let server = accept(&driver, &wake, &listener);
  let after_accept = driver.wsa_ext_query_cnt();
  assert_eq!(
    after_accept,
    before + 2,
    "the first accept must resolve both accept entry points once"
  );

  let second = TcpStream::connect(addr).expect("connect the second client");
  let server2 = accept(&driver, &wake, &listener);
  assert_eq!(
    driver.wsa_ext_query_cnt(),
    after_accept,
    "a repeated accept must perform no ioctl"
  );

  let client = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the client"),
    )
    .expect("adopt the client");
  block_on(&driver, &wake, driver.tcp_connect(&client, addr)).expect("connect through ConnectEx");
  let after_connect = driver.wsa_ext_query_cnt();
  assert_eq!(
    after_connect,
    after_accept + 1,
    "the first connect must resolve ConnectEx once"
  );

  let client2 = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the second client"),
    )
    .expect("adopt the second client");
  block_on(&driver, &wake, driver.tcp_connect(&client2, addr)).expect("connect the second client");
  assert_eq!(
    driver.wsa_ext_query_cnt(),
    after_connect,
    "a repeated connect must perform no ioctl"
  );

  drop(first);
  drop(second);
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the first server");
  block_on(&driver, &wake, driver.sock_close(server2)).expect("close the second server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(client2)).expect("close the second client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_recv_managed_tier_and_idle() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  let pool = driver
    .buf_pool_new(16, 65_536)
    .expect("create the managed pool");
  assert_eq!(
    rented_block_cnt(&pool),
    0,
    "an idle connection must rent no block"
  );

  let tier_li = [
    (512usize, SizeClass::K1),
    (3 * 1024, SizeClass::K4),
    (12 * 1024, SizeClass::K16),
    (24 * 1024, SizeClass::K64),
  ];
  for (size, class) in tier_li {
    let client = connect(&driver, &wake, addr, SockCfg::new());
    let payload: Vec<u8> = (0..size).map(|idx| (idx % 251) as u8).collect();
    let sent = block_on(&driver, &wake, send_all(&driver, &client, &payload))
      .expect("send the tier payload");
    assert_eq!(sent, size);

    let server = accept(&driver, &wake, &listener);
    assert_eq!(
      rented_block_cnt(&pool),
      0,
      "the pool must stay empty until the receive runs"
    );
    let buf = block_on(&driver, &wake, driver.tcp_recv_managed(&server, &pool))
      .expect("receive one managed block");
    assert_eq!(
      buf.class(),
      class,
      "a {size}-byte announcement must rent {class:?}, not {:?}",
      buf.class()
    );
    assert_eq!(buf.cap(), class.block_size(), "the block size must match");
    assert_eq!(buf.buf_len(), size, "the whole payload must be visible");
    assert_eq!(buf.as_init(), payload.as_slice());
    drop(buf);
    assert_eq!(
      rented_block_cnt(&pool),
      0,
      "returning the block must empty the pool"
    );

    block_on(&driver, &wake, driver.sock_close(server)).expect("close the tier server");
    block_on(&driver, &wake, driver.sock_close(client)).expect("close the tier client");
  }

  // A stream above the largest block reassembles from several managed chunks.
  let client = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);
  let stream: Vec<u8> = (0..STREAM_LEN).map(|idx| (idx % 251) as u8).collect();
  let (sent, received) = block_on(
    &driver,
    &wake,
    join2(
      send_all(&driver, &client, &stream),
      read_managed_len(&driver, &server, &pool, STREAM_LEN),
    ),
  );
  assert_eq!(sent.expect("stream the payload"), STREAM_LEN);
  assert_eq!(
    received.expect("read the managed stream"),
    stream,
    "the managed blocks must reassemble the whole stream"
  );
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the stream server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the stream client");

  // A silent peer parks the managed receive without renting a block; dropping
  // the future releases the zero-byte probe's slot.
  let client = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);
  assert!(
    poll_once(&wake, driver.tcp_recv_managed(&server, &pool)).is_pending(),
    "an idle peer must park the managed receive"
  );
  assert_eq!(
    rented_block_cnt(&pool),
    0,
    "a parked managed receive must rent no block"
  );
  drain_orphan(&driver);

  // A half-close surfaces as a zero-length block and releases its rental.
  block_on(
    &driver,
    &wake,
    driver.tcp_shutdown(&client, Shutdown::Write),
  )
  .expect("half-close the managed client");
  let eof = block_on(&driver, &wake, driver.tcp_recv_managed(&server, &pool))
    .expect("read the end of the managed stream");
  assert_eq!(
    eof.buf_len(),
    0,
    "a write half-close must surface as an empty block"
  );
  drop(eof);
  assert_eq!(rented_block_cnt(&pool), 0, "the EOF block must return");

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the managed server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the managed client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(pool);
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_connect_with_first_payload() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());

  let first = b"win-connectex-first".to_vec();
  let client = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the client"),
    )
    .expect("adopt the client");
  let (res, back) = block_on(
    &driver,
    &wake,
    driver.tcp_connect_with(&client, addr, first.clone()),
  );
  assert_eq!(
    res.expect("connect with the first payload"),
    first.len(),
    "the first payload must ride the handshake"
  );
  assert_eq!(back, first);
  let server = accept(&driver, &wake, &listener);
  let got = block_on(
    &driver,
    &wake,
    read_exact_len(&driver, &server, first.len()),
  )
  .expect("read the first payload");
  assert_eq!(got, first, "the piggybacked payload must arrive intact");

  // An empty first payload still completes the handshake.
  let empty = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the empty client"),
    )
    .expect("adopt the empty client");
  let (res, back) = block_on(
    &driver,
    &wake,
    driver.tcp_connect_with(&empty, addr, Vec::new()),
  );
  assert_eq!(
    res.expect("an empty first payload must still connect"),
    0,
    "an empty first payload moves no byte"
  );
  assert!(back.is_empty(), "the empty payload must come back empty");
  let empty_server = accept(&driver, &wake, &listener);
  let ping = b"after-empty".to_vec();
  let (res, _) = block_on(&driver, &wake, driver.tcp_send(&empty, ping.clone()));
  assert_eq!(res.expect("send after an empty connect"), ping.len());
  let got = block_on(
    &driver,
    &wake,
    read_exact_len(&driver, &empty_server, ping.len()),
  )
  .expect("read after an empty connect");
  assert_eq!(
    got, ping,
    "an empty connect must still yield a usable stream"
  );

  // A large first payload may be queued only in part; the remainder follows it
  // with no byte duplicated.
  let payload: Vec<u8> = (0..CONNECT_LEN).map(|idx| (idx % 251) as u8).collect();
  let big = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the large client"),
    )
    .expect("adopt the large client");
  let (res, back) = block_on(
    &driver,
    &wake,
    driver.tcp_connect_with(&big, addr, payload.clone()),
  );
  let queued = res.expect("connect with a large first payload");
  assert!(
    queued <= CONNECT_LEN,
    "the handshake cannot queue more than it was given"
  );
  assert_eq!(back, payload, "the payload must come back unchanged");
  let big_server = accept(&driver, &wake, &listener);
  let (rest, received) = block_on(
    &driver,
    &wake,
    join2(
      send_all(&driver, &big, &payload[queued..]),
      read_exact_len(&driver, &big_server, CONNECT_LEN),
    ),
  );
  assert_eq!(
    rest.expect("send the first payload remainder"),
    CONNECT_LEN - queued
  );
  assert_eq!(
    received.expect("read the whole first payload"),
    payload,
    "the queued prefix plus the remainder must be byte exact"
  );

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(empty_server)).expect("close the empty server");
  block_on(&driver, &wake, driver.sock_close(empty)).expect("close the empty client");
  block_on(&driver, &wake, driver.sock_close(big_server)).expect("close the large server");
  block_on(&driver, &wake, driver.sock_close(big)).expect("close the large client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_vector_io_and_cancel() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  let client = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);

  // Above the stack table the segment table spills into the heap.
  let seg_li: Vec<Vec<u8>> = (0..SEG_CNT)
    .map(|seg| {
      (0..SEG_LEN)
        .map(|idx| (seg * SEG_LEN + idx) as u8)
        .collect()
    })
    .collect();
  let (res, back_li) = block_on(&driver, &wake, driver.tcp_send_vec(&client, seg_li.clone()));
  assert_eq!(res.expect("send the spilled vector"), SEG_CNT * SEG_LEN);
  assert_eq!(
    back_li, seg_li,
    "the spilled send vector must come back intact"
  );

  let recv_li: Vec<Vec<u8>> = (0..SEG_CNT).map(|_| vec![0u8; SEG_LEN]).collect();
  let (res, recv_li) = block_on(&driver, &wake, driver.tcp_recv_vec(&server, recv_li));
  assert_eq!(res.expect("receive the spilled vector"), SEG_CNT * SEG_LEN);
  let got: Vec<u8> = recv_li.iter().flatten().copied().collect();
  let expect: Vec<u8> = seg_li.iter().flatten().copied().collect();
  assert_eq!(
    got, expect,
    "the spilled receive vector must reassemble the payload"
  );

  // An empty vector moves nothing and returns the container.
  let empty_li: Vec<Vec<u8>> = Vec::new();
  let (res, empty_li) = block_on(&driver, &wake, driver.tcp_recv_vec(&server, empty_li));
  assert_eq!(res.expect("receive an empty vector"), 0);
  assert!(empty_li.is_empty(), "the empty vector must come back empty");

  // Cancelling an uncompleted vector receive restores and drops every segment.
  let idle_li: Vec<Vec<u8>> = (0..SEG_CNT).map(|_| vec![0u8; SEG_LEN]).collect();
  assert!(
    poll_once(&wake, driver.tcp_recv_vec(&server, idle_li)).is_pending(),
    "an idle peer must park the vector receive"
  );
  drain_orphan(&driver);

  let probe = b"probe".to_vec();
  let (res, _) = block_on(&driver, &wake, driver.tcp_send(&client, probe.clone()));
  assert_eq!(
    res.expect("send after a cancelled vector receive"),
    probe.len()
  );
  let probe_li = vec![vec![0u8; 16]];
  let (res, probe_li) = block_on(&driver, &wake, driver.tcp_recv_vec(&server, probe_li));
  assert_eq!(
    res.expect("receive after a cancelled vector receive"),
    probe.len()
  );
  let got: Vec<u8> = probe_li.iter().flatten().copied().collect();
  assert_eq!(
    got, probe,
    "the socket must stay usable after the cancellation"
  );

  // A send under backpressure parks, and dropping it releases its slot.
  assert!(
    fill_send_buf(&driver, &wake, &client),
    "the send buffer must eventually fill"
  );
  let blocked_li: Vec<Vec<u8>> = (0..SEG_CNT).map(|_| vec![0x33u8; SEG_LEN]).collect();
  assert!(
    poll_once(&wake, driver.tcp_send_vec(&client, blocked_li)).is_pending(),
    "a full send buffer must park the vector send"
  );
  drain_orphan(&driver);

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the vector server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the vector client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_empty_and_zero_vec() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  let client = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);
  assert_eq!(driver.live_slot_cnt(), 0, "an idle connection owns no slot");

  // A vector with no segment never reaches the kernel.
  let (res, back) = block_on(
    &driver,
    &wake,
    driver.tcp_send_vec(&client, Vec::<Vec<u8>>::new()),
  );
  assert_eq!(res.expect("send a vector with no segment"), 0);
  assert!(back.is_empty(), "the empty vector must come back empty");
  let (res, back) = block_on(
    &driver,
    &wake,
    driver.tcp_recv_vec(&server, Vec::<Vec<u8>>::new()),
  );
  assert_eq!(res.expect("receive a vector with no segment"), 0);
  assert!(back.is_empty(), "the empty vector must come back empty");

  // Two zero-length segments offer the kernel no byte on either half.
  let zero_li: Vec<Vec<u8>> = vec![Vec::new(); 2];
  let (res, back) = block_on(&driver, &wake, driver.tcp_send_vec(&client, zero_li));
  assert_eq!(res.expect("send zero-length segments"), 0);
  assert_eq!(back.len(), 2, "every zero-length segment must come back");
  assert!(
    back.iter().all(|seg| seg.is_empty()),
    "no segment may gain a byte"
  );
  let zero_li: Vec<Vec<u8>> = vec![Vec::new(); 2];
  let (res, back) = block_on(&driver, &wake, driver.tcp_recv_vec(&server, zero_li));
  assert_eq!(res.expect("receive zero-length segments"), 0);
  assert_eq!(back.len(), 2, "every zero-length segment must come back");
  assert!(
    back.iter().all(|seg| seg.is_empty()),
    "no segment may be filled"
  );
  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "a zero-length vector owns no slot"
  );

  // The stream survives untouched: the next probe arrives byte exact.
  let probe = b"after-zero-vec".to_vec();
  let (res, _) = block_on(&driver, &wake, driver.tcp_send(&client, probe.clone()));
  assert_eq!(res.expect("send the probe"), probe.len());
  let got = block_on(
    &driver,
    &wake,
    read_exact_len(&driver, &server, probe.len()),
  )
  .expect("read the probe");
  assert_eq!(got, probe, "the stream must stay byte exact");
  assert_eq!(driver.orphan_cnt(), 0, "no orphan may leak");

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the vector server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the vector client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_shutdown_backpressure() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let listener_cfg = SockCfg::new().with_rcv_buf(Some(TIGHT_BUF));
  let (listener, addr) = listen(&driver, listener_cfg);
  let client_cfg = SockCfg::new().with_snd_buf(Some(TIGHT_BUF));
  let client = connect(&driver, &wake, addr, client_cfg);
  let server = accept(&driver, &wake, &listener);

  // A tight send buffer plus a slow reader forces the writer to park; the two
  // halves run side by side on the one driver thread.
  let big: Vec<u8> = (0..BIG_LEN).map(|idx| (idx % 253) as u8).collect();
  let (sent, received) = block_on(
    &driver,
    &wake,
    join2(
      send_all(&driver, &client, &big),
      read_exact_len(&driver, &server, big.len()),
    ),
  );
  assert_eq!(sent.expect("send the large payload"), BIG_LEN);
  assert_eq!(
    received.expect("read the large payload"),
    big,
    "the backpressured transfer must be byte exact"
  );

  block_on(
    &driver,
    &wake,
    driver.tcp_shutdown(&client, Shutdown::Write),
  )
  .expect("half-close the write side");
  let (res, _) = block_on(&driver, &wake, driver.tcp_recv(&server, vec![0u8; 16]));
  assert_eq!(
    res.expect("read the end of stream"),
    0,
    "a write half-close must surface as EOF"
  );

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_std_adopt_and_error() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());

  // A standard TCP stream is adopted as is and keeps its kernel addresses.
  let stream = TcpStream::connect(addr).expect("connect the loopback listener");
  let client_addr = stream.local_addr().expect("read the client address");
  let (unbound, peer) =
    block_on(&driver, &wake, driver.tcp_accept_unbound(&listener)).expect("accept the client");
  assert_eq!(peer, client_addr, "the accept must report the peer address");
  let server = driver
    .sock_adopt(unbound)
    .expect("adopt the accepted socket");
  let client = driver
    .sock_from_std_tcp(stream)
    .expect("adopt the standard stream");
  assert_eq!(
    driver
      .tcp_local_addr(&server)
      .expect("accepted local address"),
    addr
  );
  assert_eq!(
    driver
      .tcp_peer_addr(&server)
      .expect("accepted peer address"),
    client_addr
  );
  assert_eq!(
    driver.tcp_peer_addr(&client).expect("client peer address"),
    addr
  );
  driver
    .tcp_set_nodelay(&server, true)
    .expect("enable nodelay on the accepted socket");

  // A zero-length send and a zero-capacity receive complete without a call.
  let (res, sent_buf) = block_on(&driver, &wake, driver.tcp_send(&server, Vec::new()));
  assert_eq!(res.expect("send an empty payload"), 0);
  assert!(
    sent_buf.is_empty(),
    "the empty payload must come back empty"
  );
  let (res, recv_buf) = block_on(&driver, &wake, driver.tcp_recv(&server, Vec::new()));
  assert_eq!(res.expect("receive into an empty buffer"), 0);
  assert!(recv_buf.is_empty(), "the empty buffer must come back empty");

  // The zero-copy entry falls back to the overlapped send and still delivers.
  let zc = b"zero-copy-entry".to_vec();
  let (res, back) = block_on(&driver, &wake, driver.tcp_send_zc(&client, zc.clone()));
  assert_eq!(res.expect("send through the zero-copy entry"), zc.len());
  assert_eq!(back, zc, "the zero-copy payload must come back unchanged");
  let got = block_on(&driver, &wake, read_exact_len(&driver, &server, zc.len()))
    .expect("read the zero-copy payload");
  assert_eq!(got, zc, "the zero-copy payload must arrive intact");

  // A handle owned by another loop is rejected.
  let (foreign_driver, foreign_wake) = new_driver();
  let foreign = foreign_driver
    .sock_adopt(
      foreign_driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the foreign socket"),
    )
    .expect("adopt the foreign socket");
  let err = driver
    .tcp_local_addr(&foreign)
    .expect_err("a foreign socket must be rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = block_on(&driver, &wake, driver.sock_close(foreign))
    .expect_err("a foreign close must be rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  drop(foreign_driver);
  drop(foreign_wake);

  // A standard UDP socket is adopted as a datagram handle and closes cleanly.
  let udp = UdpSocket::bind("127.0.0.1:0").expect("bind the standard udp socket");
  let udp_sock = driver
    .sock_from_std_udp(udp)
    .expect("adopt the standard udp socket");
  assert_eq!(udp_sock.sock_type(), SockType::Dgram);
  assert_eq!(udp_sock.domain(), Domain::V4);
  block_on(&driver, &wake, driver.sock_close(udp_sock)).expect("close the adopted udp socket");

  // A degenerate pool geometry is rejected before any arena is mapped.
  let err = driver
    .buf_pool_new(0, 16)
    .err()
    .expect("a zero capacity pool must be rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
  let err = driver
    .buf_pool_new(16, 0)
    .err()
    .expect("a zero length pool must be rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the accepted socket");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client socket");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_pending_cancel_no_leak() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  assert_eq!(driver.live_slot_cnt(), 0, "an idle listener owns no slot");

  // A pending accept is cancelled and the listener stays usable.
  assert!(
    poll_once(&wake, driver.tcp_accept_unbound(&listener)).is_pending(),
    "an empty backlog must park the accept"
  );
  drain_orphan(&driver);

  let stream = TcpStream::connect(addr).expect("connect the loopback listener");
  let (unbound, _) =
    block_on(&driver, &wake, driver.tcp_accept_unbound(&listener)).expect("accept the client");
  let server = driver
    .sock_adopt(unbound)
    .expect("adopt the accepted socket");
  let client = driver
    .sock_from_std_tcp(stream)
    .expect("adopt the standard stream");

  // A pending receive leaves the socket usable and the slot table empty.
  assert!(
    poll_once(&wake, driver.tcp_recv(&server, vec![0u8; 16])).is_pending(),
    "an empty stream must park the receive"
  );
  drain_orphan(&driver);
  let ping = b"ping".to_vec();
  let (res, _) = block_on(&driver, &wake, driver.tcp_send(&client, ping.clone()));
  assert_eq!(res.expect("send the ping"), ping.len());
  let (res, recv_buf) = block_on(&driver, &wake, driver.tcp_recv(&server, vec![0u8; 16]));
  let n = res.expect("receive the ping");
  assert_eq!(&recv_buf[..n], ping.as_slice());

  // A pending connect against a refused port reports the failure and frees its
  // slot; the port is bound and released first so nothing answers it.
  let refused = connect_refused(&driver, &wake);

  // A pending managed receive rents no block and releases its slot.
  let pool = driver
    .buf_pool_new(8, 65_536)
    .expect("create the managed pool");
  assert_eq!(rented_block_cnt(&pool), 0);
  assert!(
    poll_once(&wake, driver.tcp_recv_managed(&server, &pool)).is_pending(),
    "an empty stream must park the managed receive"
  );
  assert_eq!(
    rented_block_cnt(&pool),
    0,
    "a parked managed receive must rent no block"
  );
  drain_orphan(&driver);

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the accepted socket");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client socket");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  block_on(&driver, &wake, driver.sock_close(refused)).expect("close the refused client");
  assert_eq!(driver.live_slot_cnt(), 0, "no slot may leak");
  assert_eq!(driver.orphan_cnt(), 0, "no orphan may leak");
  drop(pool);
  drop(driver);
  drop(wake);
}

#[test]
fn zero_recv_probe_owns_its_slot() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  let client = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);

  // A probe whose completion never arrives still releases its slot when it is
  // dropped: the drop orphans the slot and cancels the receive.
  let probe = ZeroRecvProbe::arm(&driver, &server).expect("arm the readiness probe");
  assert_eq!(driver.live_slot_cnt(), 1, "the probe owns one slot");
  drop(probe);
  assert_eq!(
    driver.orphan_cnt(),
    1,
    "a dropped probe must orphan its slot"
  );
  drain_orphan(&driver);

  // A queued byte completes the probe and frees the slot without a drop.
  let ping = b"x".to_vec();
  let (res, _) = block_on(&driver, &wake, driver.tcp_send(&client, ping));
  res.expect("send the readiness byte");
  let mut probe = ZeroRecvProbe::arm(&driver, &server).expect("arm the ready probe");
  let waker = Waker::from(Arc::new(LoopWake { wake: wake.clone() }));
  let mut cx = Context::from_waker(&waker);
  let deadline = Instant::now() + TEST_TIMEOUT;
  loop {
    match probe.poll(&mut cx) {
      Poll::Ready(res) => {
        res.expect("the ready probe reports readiness");
        break;
      }
      Poll::Pending => {
        let remain = deadline.saturating_duration_since(Instant::now());
        assert!(!remain.is_zero(), "the ready probe never completed");
        driver
          .submit_wait(Some(remain))
          .expect("drive the windows loop");
      }
    }
  }
  assert_eq!(driver.live_slot_cnt(), 0, "the ready probe frees its slot");
  drop(probe);

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the accepted socket");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client socket");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  assert_eq!(driver.orphan_cnt(), 0, "no orphan may leak");
  assert_eq!(driver.live_slot_cnt(), 0, "no slot may leak");
}

#[test]
fn tcp_connect_with_cancel_no_leak() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  let mut parked = false;

  // Dropping a handshake that carries the first payload releases its slot.
  let client = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the cancelling client"),
    )
    .expect("adopt the cancelling client");
  let first = vec![0x7bu8; CONNECT_LEN];
  match poll_once(&wake, driver.tcp_connect_with(&client, addr, first)) {
    Poll::Pending => parked = true,
    Poll::Ready((res, _)) => assert!(res.is_ok(), "an inline handshake must succeed"),
  }
  drain_orphan(&driver);
  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "a dropped handshake must release its slot"
  );
  assert_eq!(
    driver.orphan_cnt(),
    0,
    "a dropped handshake must drain its orphan"
  );

  // The same holds when no peer answers: the connect parks until the future
  // is dropped, and the abandoned ConnectEx still drains.
  let (dead_listener, dead_addr) = listen(&driver, SockCfg::new());
  block_on(&driver, &wake, driver.sock_close(dead_listener)).expect("close the dead listener");
  let dead = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the refused client"),
    )
    .expect("adopt the refused client");
  match poll_once(
    &wake,
    driver.tcp_connect_with(&dead, dead_addr, vec![0x2eu8; SEG_LEN]),
  ) {
    Poll::Pending => parked = true,
    Poll::Ready((res, _)) => assert!(res.is_err(), "a closed port cannot answer the handshake"),
  }
  drain_orphan(&driver);
  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "a dropped refused handshake must release its slot"
  );
  assert_eq!(
    driver.orphan_cnt(),
    0,
    "a dropped refused handshake must drain its orphan"
  );
  assert!(parked, "at least one cancelled handshake must have parked");

  // The listener still serves a fresh handshake after both cancellations.
  let fresh = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);
  assert_eq!(driver.orphan_cnt(), 0, "accepting must create no orphan");

  block_on(&driver, &wake, driver.sock_close(server)).expect("close the accepted socket");
  block_on(&driver, &wake, driver.sock_close(fresh)).expect("close the fresh client");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the cancelling client");
  block_on(&driver, &wake, driver.sock_close(dead)).expect("close the refused client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  assert_eq!(driver.live_slot_cnt(), 0, "no slot may leak");
  assert_eq!(driver.orphan_cnt(), 0, "no orphan may leak");
  drop(driver);
  drop(wake);
}

/// Opens a client, closes the listener that answers its port, and returns the
/// client after its connect failed.
fn connect_refused(driver: &WinDriver, wake: &WinWake) -> Sock {
  let (dead_listener, dead_addr) = listen(driver, SockCfg::new());
  block_on(driver, wake, driver.sock_close(dead_listener)).expect("close the dead listener");
  let client = driver
    .sock_adopt(
      driver
        .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
        .expect("open the refused client"),
    )
    .expect("adopt the refused client");
  let err = block_on(driver, wake, driver.tcp_connect(&client, dead_addr))
    .expect_err("connecting a non-listening port must fail");
  assert_eq!(
    err.kind(),
    ErrorKind::ConnectionRefused,
    "a non-listening port must refuse the connect: {err}"
  );
  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "a refused connect must release its slot"
  );
  client
}

/// FNV-1a checksum of `data`.
#[cfg(feature = "fs")]
fn checksum(data: &[u8]) -> u64 {
  data.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
    (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
  })
}

/// Creates a uniquely named temporary file filled with `data`.
#[cfg(feature = "fs")]
fn write_temp_file(data: &[u8]) -> PathBuf {
  let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
  let path = env::temp_dir().join(format!("hio_win_transmit_{}_{seq}.bin", process::id()));
  fs::write(&path, data).expect("write the temporary file");
  path
}

#[cfg(feature = "fs")]
#[test]
fn win_send_file_handle() {
  let _guard = process_guard();
  let content: Vec<u8> = (0..FILE_LEN).map(|idx| (idx % 241) as u8).collect();
  let path = write_temp_file(&content);
  let file = fs::File::open(&path).expect("open the temporary file");
  let file_handle = file.as_raw_handle();

  let (driver, wake) = new_driver();
  let listener_cfg = SockCfg::new()
    .with_snd_buf(Some(TIGHT_BUF))
    .with_rcv_buf(Some(TIGHT_BUF));
  let (listener, addr) = listen(&driver, listener_cfg);
  let client = connect(
    &driver,
    &wake,
    addr,
    SockCfg::new().with_rcv_buf(Some(TIGHT_BUF)),
  );
  let server = accept(&driver, &wake, &listener);

  let zero = block_on(
    &driver,
    &wake,
    // SAFETY: `file` stays open for the whole test, and a zero-length range
    // hands nothing to the kernel.
    unsafe { driver.send_file_handle(file_handle, &server, 0, 0) },
  )
  .expect("a zero length transfer must succeed");
  assert_eq!(zero, 0, "a zero length transfer must move nothing");

  let len = (FILE_LEN as u64) - FILE_OFF;
  let (sent, received) = block_on(
    &driver,
    &wake,
    join2(
      // SAFETY: `file` stays open until this transfer completed below.
      unsafe { driver.send_file_handle(file_handle, &server, FILE_OFF, len) },
      read_exact_len(&driver, &client, len as usize),
    ),
  );
  assert_eq!(sent.expect("transfer the file range"), len);
  let received = received.expect("receive the file range");
  assert_eq!(received.len(), len as usize);
  let expect = &content[FILE_OFF as usize..];
  assert_eq!(
    checksum(&received),
    checksum(expect),
    "the transferred range must match the file bytes"
  );
  assert_eq!(
    received.as_slice(),
    expect,
    "the transferred range must be byte exact"
  );

  // A range that starts past the tail still moves the bytes the file holds.
  let (sent, received) = block_on(
    &driver,
    &wake,
    join2(
      // SAFETY: `file` stays open until this transfer completed below.
      unsafe { driver.send_file_handle(file_handle, &server, TAIL_OFF, TAIL_REQ) },
      read_exact_len(&driver, &client, TAIL_LEN),
    ),
  );
  assert_eq!(
    sent.expect("transfer the past-EOF range"),
    TAIL_LEN as u64,
    "a past-EOF request must stop at the file end"
  );
  let received = received.expect("receive the past-EOF range");
  assert_eq!(
    received.as_slice(),
    &content[FILE_LEN - TAIL_LEN..],
    "the past-EOF request must deliver exactly the trailing bytes"
  );

  // A transfer that starts at EOF has no byte left to move.
  let at_eof = block_on(
    &driver,
    &wake,
    // SAFETY: `file` stays open for the whole test, and an offset at EOF
    // returns immediately before handing any chunk to the kernel.
    unsafe { driver.send_file_handle(file_handle, &server, FILE_LEN as u64, TAIL_REQ) },
  )
  .expect("a transfer starting at EOF must return zero");
  assert_eq!(at_eof, 0, "a transfer starting at EOF moves nothing");

  // A transfer that parks under backpressure must release every slot when its
  // future is dropped; `file` stays live until the abandonment drains.
  let parked = poll_once(
    &wake,
    // SAFETY: `file` outlives the future and the abandonment drain below.
    unsafe { driver.send_file_handle(file_handle, &server, 0, FILE_LEN as u64) },
  );
  match parked {
    Poll::Pending => {}
    Poll::Ready(Ok(moved)) => assert!(moved > 0, "a completed transfer must move bytes"),
    Poll::Ready(Err(err)) => panic!("the parked transfer failed: {err}"),
  }
  drain_orphan(&driver);
  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "a dropped transfer must release its slot"
  );
  assert_eq!(
    driver.orphan_cnt(),
    0,
    "a dropped transfer must drain its orphan"
  );

  // Closing the sender first ends the stream, so the drain below only needs to
  // consume whatever bytes the aborted transfer had already queued.
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the sender");
  // Cancelling an in-flight `TransmitFile` may reset the connection instead of
  // letting the peer reach EOF; either outcome ends the drain.
  match block_on(&driver, &wake, read_exact_len(&driver, &client, FILE_LEN)) {
    Ok(_) => {}
    Err(err)
      if matches!(
        err.kind(),
        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
      ) => {}
    Err(err) => panic!("unexpected error draining aborted transfer: {err}"),
  }
  drop(file);
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the receiver");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
  fs::remove_file(&path).expect("remove the temporary file");
}

#[test]
fn cancelled_stream_calls_keep_kernel_descriptors_alive() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  let client = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);

  // Every pending receive is dropped right after its first poll, so the kernel
  // descriptor and the byte-count cell must stay at their addresses until the
  // cancellation completion is harvested.
  for _ in 0..CANCEL_ROUND {
    assert!(
      poll_once(&wake, driver.tcp_recv(&server, vec![0u8; 16])).is_pending(),
      "an empty stream must park the receive"
    );
  }
  drain_orphan(&driver);

  // The readiness probe hands the kernel a static zero-length descriptor and
  // no byte-count word, so dropping it pending must stay sound as well.
  for _ in 0..CANCEL_ROUND {
    let probe = ZeroRecvProbe::arm(&driver, &server).expect("arm the readiness probe");
    assert_eq!(driver.live_slot_cnt(), 1, "the probe owns one slot");
    drop(probe);
    drain_orphan(&driver);
  }

  // A full send buffer parks every send; a cancelled one keeps its descriptor
  // cell alive in the orphan table until the completion arrives.
  assert!(
    fill_send_buf(&driver, &wake, &client),
    "the send buffer must eventually fill"
  );
  for _ in 0..CANCEL_ROUND {
    assert!(
      poll_once(&wake, driver.tcp_send(&client, vec![0x5au8; FILL_CHUNK])).is_pending(),
      "a full send buffer must park the send"
    );
  }
  drain_orphan(&driver);

  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "a cancelled stream call leaks no slot"
  );
  assert_eq!(
    driver.orphan_cnt(),
    0,
    "a cancelled stream call leaks no orphan"
  );
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the accepted socket");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the client socket");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_vec_cancel_stress() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());
  let client = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);

  // The inline table and the spilled heap table each own their byte count at a
  // fixed address, so a pending receive dropped right after its first poll
  // never leaves the kernel writing into a freed frame.
  for _ in 0..CANCEL_ROUND {
    let inline_li: Vec<Vec<u8>> = (0..INLINE_SEG_CNT).map(|_| vec![0u8; SEG_LEN]).collect();
    assert!(
      poll_once(&wake, driver.tcp_recv_vec(&server, inline_li)).is_pending(),
      "an idle peer must park the inline vector receive"
    );
    let spilled_li: Vec<Vec<u8>> = (0..SEG_CNT).map(|_| vec![0u8; SEG_LEN]).collect();
    assert!(
      poll_once(&wake, driver.tcp_recv_vec(&server, spilled_li)).is_pending(),
      "an idle peer must park the spilled vector receive"
    );
  }
  drain_orphan(&driver);

  // A full send buffer parks both table shapes; dropping each one releases its
  // pooled byte-count cell only once the cancellation completion arrives.
  assert!(
    fill_send_buf(&driver, &wake, &client),
    "the send buffer must eventually fill"
  );
  for _ in 0..CANCEL_ROUND {
    let inline_li: Vec<Vec<u8>> = (0..INLINE_SEG_CNT).map(|_| vec![0x44u8; SEG_LEN]).collect();
    assert!(
      poll_once(&wake, driver.tcp_send_vec(&client, inline_li)).is_pending(),
      "a full send buffer must park the inline vector send"
    );
    let spilled_li: Vec<Vec<u8>> = (0..SEG_CNT).map(|_| vec![0x55u8; SEG_LEN]).collect();
    assert!(
      poll_once(&wake, driver.tcp_send_vec(&client, spilled_li)).is_pending(),
      "a full send buffer must park the spilled vector send"
    );
  }
  drain_orphan(&driver);

  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "a cancelled vector call leaks no slot"
  );
  assert_eq!(
    driver.orphan_cnt(),
    0,
    "a cancelled vector call leaks no orphan"
  );
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the vector server");
  block_on(&driver, &wake, driver.sock_close(client)).expect("close the vector client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}

#[test]
fn tcp_accept_connect_cancel_stress() {
  let _guard = process_guard();
  let (driver, wake) = new_driver();
  let (listener, addr) = listen(&driver, SockCfg::new());

  // Every pending accept is dropped right after its first poll, so the pooled
  // address storage and byte count must both survive the cancellation.
  for _ in 0..CANCEL_ROUND {
    assert!(
      poll_once(&wake, driver.tcp_accept_unbound(&listener)).is_pending(),
      "an empty backlog must park the accept"
    );
  }
  drain_orphan(&driver);

  // A connect against a closed port parks or refuses at once; either outcome
  // must let the pooled destination cell go to the releasing completion.
  let (dead_listener, dead_addr) = listen(&driver, SockCfg::new());
  block_on(&driver, &wake, driver.sock_close(dead_listener)).expect("close the dead listener");
  for _ in 0..CANCEL_ROUND {
    let client = driver
      .sock_adopt(
        driver
          .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
          .expect("open the cancelling client"),
      )
      .expect("adopt the cancelling client");
    if let Poll::Ready(res) = poll_once(&wake, driver.tcp_connect(&client, dead_addr)) {
      assert!(
        res.is_err(),
        "a closed port cannot answer the cancelled connect"
      );
    }
    drain_orphan(&driver);
    block_on(&driver, &wake, driver.sock_close(client)).expect("close the cancelling client");
  }

  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "a cancelled accept or connect leaks no slot"
  );
  assert_eq!(
    driver.orphan_cnt(),
    0,
    "a cancelled accept or connect leaks no orphan"
  );

  // The listener still serves a fresh handshake after every cancellation.
  let fresh = connect(&driver, &wake, addr, SockCfg::new());
  let server = accept(&driver, &wake, &listener);
  assert_eq!(driver.orphan_cnt(), 0, "accepting must create no orphan");
  block_on(&driver, &wake, driver.sock_close(server)).expect("close the fresh server");
  block_on(&driver, &wake, driver.sock_close(fresh)).expect("close the fresh client");
  block_on(&driver, &wake, driver.sock_close(listener)).expect("close the listener");
  drop(driver);
  drop(wake);
}
