#![cfg(all(target_os = "linux", feature = "tcp"))]
#![cfg(not(miri))]

//! Loopback tests for zero-copy send `-ENOMEM` fallback, exponential cooldown,
//! and recovery once `RLIMIT_MEMLOCK` pressure clears.

#[path = "support/drive.rs"]
mod drive;
pub mod support;

use std::{
  cell::Cell,
  fs::read_to_string,
  io::{Error as IoError, Write as _, stderr},
  rc::Rc,
  time::Duration,
};

use drive::block_on;
use hio_trait::{Domain, IoBuf, NetDriver, SockCfg, SockType, TcpDriver};
use hio_uring::{UringDriver, UringSock, op_code};
use libc::{EINVAL, RLIMIT_MEMLOCK, getrlimit, rlimit, setrlimit};
use support::new_driver;

/// Wall-clock bound of one asynchronous operation.
const OP_TIMEOUT: Duration = Duration::from_secs(5);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(5);

/// Capability bit for `CAP_IPC_LOCK` in `/proc/self/status` `CapEff`.
const CAP_IPC_LOCK_BIT: u32 = 14;

/// Payload threshold above which `tcp_send_zc` uses `IORING_OP_SEND_ZC`.
const SEND_ZC_MIN_LEN: usize = 16 * 1024;

/// Outcome of attempting to lower `RLIMIT_MEMLOCK` for the current process.
enum MemlockMode {
  /// Soft limit was lowered from `prev` and will be restored on drop.
  Lowered,
  /// Soft limit was already at or below the requested cap.
  AlreadyCapped,
  /// `getrlimit` or `setrlimit` failed with an OS errno.
  Failed(i32),
}

/// Restores `RLIMIT_MEMLOCK` soft limit on drop so test phases stay isolated.
struct MemlockGuard {
  prev: rlimit,
  mode: MemlockMode,
}

impl MemlockGuard {
  fn cap_bytes(limit: u64) -> Self {
    let mut prev = rlimit {
      rlim_cur: 0,
      rlim_max: 0,
    };
    // SAFETY: `prev` is aligned writable storage for `libc::rlimit`.
    if unsafe { getrlimit(RLIMIT_MEMLOCK, &raw mut prev) } != 0 {
      return Self {
        prev,
        mode: MemlockMode::Failed(IoError::last_os_error().raw_os_error().unwrap_or(EINVAL)),
      };
    }
    if prev.rlim_cur <= limit {
      return Self {
        prev,
        mode: MemlockMode::AlreadyCapped,
      };
    }
    let capped = rlimit {
      rlim_cur: limit,
      rlim_max: prev.rlim_max,
    };
    // SAFETY: `limit < prev.rlim_cur <= prev.rlim_max`, so lowering the soft limit is valid.
    if unsafe { setrlimit(RLIMIT_MEMLOCK, &raw const capped) } != 0 {
      return Self {
        prev,
        mode: MemlockMode::Failed(IoError::last_os_error().raw_os_error().unwrap_or(EINVAL)),
      };
    }
    Self {
      prev,
      mode: MemlockMode::Lowered,
    }
  }

  fn can_restore_above(&self, min_bytes: u64) -> bool {
    matches!(self.mode, MemlockMode::Lowered) && self.prev.rlim_cur >= min_bytes
  }
}

impl Drop for MemlockGuard {
  fn drop(&mut self) {
    if matches!(self.mode, MemlockMode::Lowered) {
      // SAFETY: restoring the original soft limit (`<= rlim_max`) is valid.
      unsafe {
        setrlimit(RLIMIT_MEMLOCK, &raw const self.prev);
      }
    }
  }
}

/// Owned buffer that tracks exact drop count across zero-copy and fallback paths.
struct DropTrackBuf {
  data: Vec<u8>,
  off: usize,
  drops: Rc<Cell<usize>>,
}

impl DropTrackBuf {
  fn new(data: Vec<u8>, drops: Rc<Cell<usize>>) -> Self {
    Self {
      data,
      off: 0,
      drops,
    }
  }

  fn advance(&mut self, cnt: usize) {
    self.off += cnt;
  }

  fn is_done(&self) -> bool {
    self.off >= self.data.len()
  }
}

impl Drop for DropTrackBuf {
  fn drop(&mut self) {
    self.drops.set(self.drops.get() + 1);
  }
}

// SAFETY: `data` stays at a fixed heap address across `into_raw` until `from_raw`
// returns ownership to the caller.
unsafe impl IoBuf for DropTrackBuf {
  type Raw = Self;

  fn as_init(&self) -> &[u8] {
    &self.data[self.off..]
  }

  fn into_raw(self) -> (Self::Raw, *const u8, usize) {
    let ptr = self.as_init().as_ptr();
    let len = self.as_init().len();
    (self, ptr, len)
  }

  unsafe fn from_raw(raw: Self::Raw) -> Self {
    raw
  }
}

fn has_cap_ipc_lock() -> bool {
  let Ok(status) = read_to_string("/proc/self/status") else {
    return false;
  };
  for line in status.lines() {
    if let Some(hex) = line.strip_prefix("CapEff:")
      && let Ok(mask) = u64::from_str_radix(hex.trim(), 16)
    {
      return (mask & (1_u64 << CAP_IPC_LOCK_BIT)) != 0;
    }
  }
  false
}

fn make_pattern(len: usize, seed: usize) -> Vec<u8> {
  (0..len)
    .map(|idx| (((idx + seed) * 17 + 3) % 251) as u8)
    .collect()
}

/// Sends `pattern` inside a [`DropTrackBuf`], verifies every received byte on
/// `server`, asserts exact single drop semantics, and returns the count of
/// `tcp_send_zc` calls whose remaining payload was `>= SEND_ZC_MIN_LEN`.
fn send_tracked_all(
  driver: &UringDriver,
  client: &UringSock,
  server: &UringSock,
  pattern: &[u8],
  drops: &Rc<Cell<usize>>,
) -> usize {
  let mut buf = DropTrackBuf::new(pattern.to_vec(), Rc::clone(drops));
  let mut recv_scratch = vec![0u8; 8192];
  let mut eligible_calls = 0usize;
  let mut sent = 0usize;
  let mut got = 0usize;
  while !buf.is_done() || got < sent {
    if !buf.is_done() {
      if buf.as_init().len() >= SEND_ZC_MIN_LEN {
        eligible_calls += 1;
      }
      let (res, back) = block_on(driver, driver.tcp_send_zc(client, buf));
      let cnt = res.expect("zero-copy send failed");
      assert!(cnt > 0, "zero-copy send made no progress");
      buf = back;
      buf.advance(cnt);
      sent += cnt;
    }
    while got < sent {
      let (res, back) = block_on(driver, driver.tcp_recv(server, recv_scratch));
      let cnt = res.expect("loopback receive failed");
      assert!(cnt > 0, "loopback receive made no progress");
      assert_eq!(
        &back[..cnt],
        &pattern[got..got + cnt],
        "loopback payload mismatch"
      );
      got += cnt;
      recv_scratch = back;
    }
  }
  let drops_before = drops.get();
  drop(buf);
  assert_eq!(
    drops.get(),
    drops_before + 1,
    "owned buffer must drop exactly once after send completion"
  );
  eligible_calls
}

/// Runs healthy baseline, 1000-send `-ENOMEM` logarithmic backoff, and
/// post-restore `OP_SEND_ZC` recovery sequentially inside one test binary so
/// process-global `RLIMIT_MEMLOCK` changes cannot race concurrent tests.
#[test]
fn tcp_send_zc_falls_back_on_memlock_enomem_backs_off_and_recovers() {
  let Some(driver) = new_driver() else {
    return;
  };
  if !driver.supports_op(op_code::OP_SEND_ZC) {
    let _ = writeln!(
      stderr(),
      "skipping tcp_zc: kernel does not support IORING_OP_SEND_ZC"
    );
    return;
  }
  if has_cap_ipc_lock() {
    let _ = writeln!(
      stderr(),
      "skipping tcp_zc: process holds CAP_IPC_LOCK so RLIMIT_MEMLOCK is not enforced"
    );
    return;
  }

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
  let pat0 = make_pattern(LEN, 0);
  let drops = Rc::new(Cell::new(0usize));

  // 1. Healthy baseline proves OP_SEND_ZC stays enabled with zero cooldown skips.
  send_tracked_all(&driver, &client, &server, &pat0, &drops);
  assert!(driver.send_zc_enabled());
  assert_eq!(driver.send_zc_enomem_cnt(), 0);
  assert_eq!(driver.send_zc_cooldown_skip_cnt(), 0);
  assert_eq!(driver.send_zc_cooldown_rem(), 0);
  assert_eq!(drops.get(), 1);

  // 2. Cap RLIMIT_MEMLOCK to 0 so OP_SEND_ZC consistently fails with -ENOMEM.
  let guard = MemlockGuard::cap_bytes(0);
  if let MemlockMode::Failed(code) = guard.mode {
    block_on(&driver, driver.sock_close(client)).expect("close client");
    block_on(&driver, driver.sock_close(server)).expect("close server");
    block_on(&driver, driver.sock_close(listener)).expect("close listener");
    let _ = writeln!(
      stderr(),
      "skipping tcp_zc: unable to lower RLIMIT_MEMLOCK (errno={code})"
    );
    return;
  }

  let enomem_base = driver.send_zc_enomem_cnt();
  let skip_base = driver.send_zc_cooldown_skip_cnt();
  let first_calls = send_tracked_all(&driver, &client, &server, &pat0, &drops);
  assert_eq!(drops.get(), 2);
  let first_enomem = driver.send_zc_enomem_cnt() - enomem_base;
  assert!(
    first_enomem >= 1,
    "capped RLIMIT_MEMLOCK must trigger -ENOMEM fallback (calls={first_calls})"
  );
  assert!(
    driver.send_zc_cooldown_rem() > 0,
    "-ENOMEM fallback must arm cooldown backoff"
  );

  let mut total_eligible = first_calls;
  for iter in 1..1000usize {
    let pat = make_pattern(LEN, iter & 0xff);
    total_eligible += send_tracked_all(&driver, &client, &server, &pat, &drops);
  }
  assert_eq!(drops.get(), 1001);

  let enomem_delta = driver.send_zc_enomem_cnt() - enomem_base;
  let skip_delta = driver.send_zc_cooldown_skip_cnt() - skip_base;
  assert!(
    (2..=16).contains(&enomem_delta),
    "1000 sends under sustained -ENOMEM must probe logarithmically (got {enomem_delta} out of {total_eligible} calls)"
  );
  assert_eq!(
    enomem_delta + skip_delta,
    total_eligible as u64,
    "every eligible large send must either hit -ENOMEM fallback or skip via cooldown"
  );
  assert!(
    driver.send_zc_enabled(),
    "-ENOMEM backoff must not permanently disable OP_SEND_ZC"
  );

  // 3. Restore RLIMIT_MEMLOCK and verify cooldown probes recover OP_SEND_ZC.
  let can_recover = guard.can_restore_above(LEN as u64);
  drop(guard);
  if !can_recover {
    block_on(&driver, driver.sock_close(client)).expect("close client");
    block_on(&driver, driver.sock_close(server)).expect("close server");
    block_on(&driver, driver.sock_close(listener)).expect("close listener");
    let _ = writeln!(
      stderr(),
      "skipping tcp_zc recovery phase: initial RLIMIT_MEMLOCK below 64 KiB"
    );
    return;
  }

  let probe_budget = driver.send_zc_cooldown_rem() as usize + 2;
  let enomem_before_rec = driver.send_zc_enomem_cnt();
  let drops_before_rec = drops.get();
  for _ in 0..probe_budget {
    send_tracked_all(&driver, &client, &server, &pat0, &drops);
  }
  assert_eq!(drops.get(), drops_before_rec + probe_budget);
  assert_eq!(
    driver.send_zc_enomem_cnt(),
    enomem_before_rec,
    "restored RLIMIT_MEMLOCK must clear -ENOMEM on probe"
  );
  assert_eq!(
    driver.send_zc_cooldown_rem(),
    0,
    "successful probe must clear remaining cooldown"
  );

  let skip_after_rec = driver.send_zc_cooldown_skip_cnt();
  send_tracked_all(&driver, &client, &server, &pat0, &drops);
  assert_eq!(drops.get(), drops_before_rec + probe_budget + 1);
  assert_eq!(
    driver.send_zc_cooldown_skip_cnt(),
    skip_after_rec,
    "recovered core must not bypass OP_SEND_ZC"
  );

  // Briefly re-cap RLIMIT_MEMLOCK to confirm OP_SEND_ZC is genuinely active again.
  {
    let recheck = MemlockGuard::cap_bytes(0);
    assert!(
      !matches!(recheck.mode, MemlockMode::Failed(_)),
      "re-capping RLIMIT_MEMLOCK must remain allowed"
    );
    let before = driver.send_zc_enomem_cnt();
    send_tracked_all(&driver, &client, &server, &pat0, &drops);
    assert_eq!(
      driver.send_zc_enomem_cnt(),
      before + 1,
      "re-capping RLIMIT_MEMLOCK after recovery must reach OP_SEND_ZC again"
    );
    assert_eq!(drops.get(), drops_before_rec + probe_budget + 2);
    drop(recheck);
  }

  block_on(&driver, driver.sock_close(client)).expect("close client");
  block_on(&driver, driver.sock_close(server)).expect("close server");
  block_on(&driver, driver.sock_close(listener)).expect("close listener");
}
