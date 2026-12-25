#![cfg(all(target_os = "linux", feature = "tcp"))]
#![cfg(not(miri))]

//! Loopback tests for zero-copy send fallback under `RLIMIT_MEMLOCK` pressure.

#[path = "support/drive.rs"]
mod drive;
pub mod support;

use std::time::Duration;

use drive::block_on;
use hio_trait::{Domain, NetDriver, SockCfg, SockType, TcpDriver};
use hio_uring::{UringDriver, UringSock};
use libc::{RLIMIT_MEMLOCK, getrlimit, rlimit, setrlimit};
use support::new_driver;

/// Wall-clock bound of one asynchronous operation.
const OP_TIMEOUT: Duration = Duration::from_secs(5);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(5);

/// Restores `RLIMIT_MEMLOCK` soft limit on drop so test cases stay isolated.
struct MemlockGuard {
  prev: rlimit,
  active: bool,
}

impl MemlockGuard {
  fn cap_bytes(limit: u64) -> Self {
    let mut prev = rlimit {
      rlim_cur: 0,
      rlim_max: 0,
    };
    // SAFETY: `prev` is aligned writable storage for `libc::rlimit`.
    let got = unsafe { getrlimit(RLIMIT_MEMLOCK, &raw mut prev) };
    if got != 0 || prev.rlim_cur <= limit {
      return Self {
        prev,
        active: false,
      };
    }
    let capped = rlimit {
      rlim_cur: limit,
      rlim_max: prev.rlim_max,
    };
    // SAFETY: `limit < prev.rlim_cur <= prev.rlim_max`, so lowering the soft limit is valid.
    let set = unsafe { setrlimit(RLIMIT_MEMLOCK, &raw const capped) };
    Self {
      prev,
      active: set == 0,
    }
  }
}

impl Drop for MemlockGuard {
  fn drop(&mut self) {
    if self.active {
      // SAFETY: restoring the original soft limit (`<= rlim_max`) is valid.
      unsafe {
        setrlimit(RLIMIT_MEMLOCK, &raw const self.prev);
      }
    }
  }
}

fn send_all_zc(
  driver: &UringDriver,
  client: &UringSock,
  server: &UringSock,
  pattern: &'static [u8],
) {
  let mut sent = 0;
  let mut got = Vec::with_capacity(pattern.len());
  while sent < pattern.len() || got.len() < pattern.len() {
    if sent < pattern.len() {
      let (res, _) = block_on(driver, driver.tcp_send_zc(client, &pattern[sent..]));
      let cnt = res.expect("zero-copy send failed");
      assert!(cnt > 0, "zero-copy send made no progress");
      sent += cnt;
    }
    while got.len() < sent {
      let (res, buf) = block_on(driver, driver.tcp_recv(server, vec![0u8; 8192]));
      let cnt = res.expect("loopback receive failed");
      assert!(cnt > 0, "loopback receive made no progress");
      got.extend_from_slice(&buf[..cnt]);
    }
  }
  assert_eq!(got, pattern);
}

#[test]
fn tcp_send_zc_falls_back_on_memlock_enomem_and_recovers() {
  let Some(driver) = new_driver() else {
    return;
  };
  let listener_ub = driver
    .sock_open(
      Domain::V4,
      SockType::Stream,
      &SockCfg::new().with_reuse_addr(true),
    )
    .expect("open listener");
  let listener = driver.sock_adopt(listener_ub).expect("adopt listener");
  driver
    .tcp_bind(&listener, "127.0.0.1:0".parse().expect("loopback addr"))
    .expect("bind listener");
  driver.tcp_listen(&listener, 16).expect("listen");
  let local = driver.tcp_local_addr(&listener).expect("local addr");

  let client_ub = driver
    .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
    .expect("open client");
  let client = driver.sock_adopt(client_ub).expect("adopt client");
  block_on(&driver, driver.tcp_connect(&client, local)).expect("connect");
  let (srv_ub, _) = block_on(&driver, driver.tcp_accept_unbound(&listener)).expect("accept");
  let server = driver.sock_adopt(srv_ub).expect("adopt server");

  const LEN: usize = 64 * 1024;
  let pattern: &'static [u8] = Box::leak(
    (0..LEN)
      .map(|idx| ((idx * 17 + 3) % 251) as u8)
      .collect::<Vec<u8>>()
      .into_boxed_slice(),
  );

  // Lower RLIMIT_MEMLOCK to 1 page so kernel IORING_OP_SEND_ZC rejects pinning
  // with -ENOMEM and triggers single-transfer tcp_send fallback.
  {
    let _guard = MemlockGuard::cap_bytes(4096);
    send_all_zc(&driver, &client, &server, pattern);
  }

  // Once RLIMIT_MEMLOCK is restored, subsequent large transfers continue succeeding.
  send_all_zc(&driver, &client, &server, pattern);

  block_on(&driver, driver.sock_close(client)).expect("close client");
  block_on(&driver, driver.sock_close(server)).expect("close server");
  block_on(&driver, driver.sock_close(listener)).expect("close listener");
}
