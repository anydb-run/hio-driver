//! Sendfile assertions that need the private socket handle.
//!
//! The tests compile only through the `#[path]` include of `src/tcp.rs`, so they
//! can mark a handle closed the way an in-flight close does and observe the
//! descriptor the transfer would otherwise reuse.

use std::{
  net::{TcpListener, TcpStream},
  pin::pin,
  task::{Context, Poll, Waker},
};

use hio_reactor::ReactorHost;
use hio_trait::{DriverCfg, NetStdDriver};
use libc::EBADF;

use super::*;

#[test]
fn close_while_parked_fails_with_ebadf() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let listener = TcpListener::bind("127.0.0.1:0").expect("bind a loopback listener");
  let peer = TcpStream::connect(listener.local_addr().expect("read the bound address"))
    .expect("connect the loopback listener");
  let (server, _client) = listener.accept().expect("accept the client");
  let sock = driver
    .sock_from_std_tcp(server)
    .expect("adopt the connected stream");

  // Keep the cached write bit clear so the first poll parks on writable
  // readiness before any byte reaches `sendfile`.
  sock.0.ready().clear(MacDriver::CLEAR_WRITE);
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  let mut send_fut = pin!(driver.send_file_fd(-1, &sock, 0, 16));
  assert!(
    send_fut.as_mut().poll(&mut cx).is_pending(),
    "the cleared write bit must park the transfer"
  );

  // A close during the wait must surface as `EBADF` instead of handing the
  // kernel the descriptor number the closed handle used to own.
  let mut waker_li = Vec::new();
  sock.0.ready().mark_closed(&mut waker_li);
  let Poll::Ready(Err(err)) = send_fut.as_mut().poll(&mut cx) else {
    panic!("a closed socket must end the transfer");
  };
  assert_eq!(err.raw_os_error(), Some(EBADF));
  drop(waker_li);
  drop(peer);
}

#[test]
fn a_closed_handle_has_no_send_target() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let listener = TcpListener::bind("127.0.0.1:0").expect("bind a loopback listener");
  let peer = TcpStream::connect(listener.local_addr().expect("read the bound address"))
    .expect("connect the loopback listener");
  let (server, _client) = listener.accept().expect("accept the client");
  let sock = driver
    .sock_from_std_tcp(server)
    .expect("adopt the connected stream");

  // `send_file_fd` re-reads the descriptor after every wait, so a closed handle
  // must fail that re-read instead of yielding the number it used to own.
  let mut waker_li = Vec::new();
  sock.0.ready().mark_closed(&mut waker_li);
  let err = sock_target(&*driver, &sock.0).expect_err("a closed handle has no target");
  assert_eq!(err.raw_os_error(), Some(EBADF));
  drop(waker_li);
  drop(peer);
}
