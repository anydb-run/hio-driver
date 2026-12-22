//! In-crate assertions of the `IoRing` bridge.
//!
//! The tests build ring entries through `IoRingBridge` and drive the raw slot
//! table of `WinDriver`, which only the crate itself can reach; the public
//! driver surface is covered by `tests/ioring.rs`. A kernel without `IoRing`
//! makes every test return early.

use core::ptr;
use std::{
  env::temp_dir,
  fs::remove_file,
  os::windows::{
    ffi::OsStrExt,
    io::{AsRawHandle, OwnedHandle},
  },
  path::PathBuf,
  process::id,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use hio_trait::{DriverCfg, IoDriver, IoResult};
use windows_sys::Win32::{
  Foundation::{
    ERROR_HANDLE_EOF, ERROR_MR_MID_NOT_FOUND, HANDLE, INVALID_HANDLE_VALUE, RtlNtStatusToDosError,
  },
  Storage::FileSystem::{
    CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ,
    FILE_SHARE_WRITE,
  },
};

use super::*;
use crate::iocp::{CancelTarget, WinDriver};

/// Wall-clock bound of one asynchronous test step.
const TEST_TIMEOUT: Duration = Duration::from_secs(5);

/// One wait of a polling turn.
const POLL_WAIT: Duration = Duration::from_millis(20);

/// Waves the re-arm stress test submits.
const WAVE_CNT: usize = 32;

/// Build flag value without write-through or drain.
const NO_FLAG: u32 = 0;

/// Creates a driver on the calling thread.
fn new_driver() -> Rc<WinDriver> {
  WinDriver::new(&DriverCfg::new())
    .expect("create the Windows driver")
    .0
}

/// Runs `call` against the ring of `driver`.
fn with_bridge<T>(
  driver: &WinDriver,
  call: impl FnOnce(&mut IoRingBridge) -> IoResult<T>,
) -> IoResult<T> {
  let mut inner = driver.inner().borrow_mut();
  let bridge = inner
    .ioring
    .as_mut()
    .expect("the ring is present after a successful probe");
  call(bridge)
}

/// Waits until the ring completion of `key` reaches the slot.
fn wait_slot(driver: &WinDriver, key: SlotKey) -> IoResult<usize> {
  let mut cx = Context::from_waker(Waker::noop());
  let deadline = Instant::now() + TEST_TIMEOUT;
  loop {
    match driver.poll_slot(key, &mut cx) {
      Poll::Ready(res) => return res,
      Poll::Pending => {
        assert!(
          Instant::now() < deadline,
          "the IoRing operation must complete"
        );
        driver.submit_wait(Some(POLL_WAIT))?;
      }
    }
  }
}

/// Temporary file opened for asynchronous ring access.
struct TempFile {
  /// Open handle; taken before the file is removed.
  handle: Option<OwnedHandle>,
  /// Path removed when the test ends.
  path: PathBuf,
}

impl TempFile {
  /// Creates and truncates a uniquely named file under the temp directory.
  fn create(tag: &str) -> Self {
    let mut path = temp_dir();
    path.push(format!("hio_ioring_{}_{tag}.tmp", id()));
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: `wide` is a NUL-terminated UTF-16 path, the security attribute
    // is null, and the returned handle is a fresh object owned by this value.
    let handle = unsafe {
      CreateFileW(
        wide.as_ptr(),
        GENERIC_READ | GENERIC_WRITE,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        ptr::null(),
        CREATE_ALWAYS,
        FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OVERLAPPED,
        ptr::null_mut(),
      )
    };
    assert_ne!(handle, INVALID_HANDLE_VALUE, "create the temporary file");
    // SAFETY: the handle is fresh and owned by this value.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    Self {
      handle: Some(handle),
      path,
    }
  }

  /// Raw handle handed to the ring.
  fn raw(&self) -> HANDLE {
    self
      .handle
      .as_ref()
      .expect("the temporary file is open")
      .as_raw_handle()
  }
}

impl Drop for TempFile {
  fn drop(&mut self) {
    drop(self.handle.take());
    let _ = remove_file(&self.path);
  }
}

#[test]
fn hresult_translation() {
  assert_eq!(hresult_to_win32(S_OK), 0);
  assert_eq!(hresult_to_win32(S_FALSE), 0);

  let eof_hr = (WIN32_FACILITY_BASE | ERROR_HANDLE_EOF) as HRESULT;
  assert_eq!(hresult_to_win32(eof_hr), ERROR_HANDLE_EOF as i32);
  assert_eq!(
    hresult_to_io_error(eof_hr).raw_os_error(),
    Some(ERROR_HANDLE_EOF as i32)
  );

  let status = 0xC000_0002u32 as NTSTATUS;
  let nt_hr = 0xD000_0002u32 as HRESULT;
  // SAFETY: `status` is a documented `NTSTATUS` value.
  let mapped = unsafe { RtlNtStatusToDosError(status) };
  if mapped != 0 && mapped != ERROR_MR_MID_NOT_FOUND {
    assert_eq!(hresult_to_win32(nt_hr), mapped as i32);
  }

  // A non-Win32, non-NT failure keeps its own value.
  let fail = 0x8000_4005u32 as HRESULT;
  assert_eq!(hresult_to_win32(fail), fail);
}

#[test]
fn write_flush_read_roundtrip() {
  let driver = new_driver();
  let Some(info) = driver.ioring_info() else {
    return;
  };
  if !info.can_write {
    return;
  }
  let file = TempFile::create("rw");
  let payload = b"hio ioring roundtrip";

  let (wkey, _w_ov) = driver.alloc_slot();
  with_bridge(&driver, |bridge| {
    bridge.build_write(
      FileRef::Raw(file.raw()),
      BufRef::Raw(payload.as_ptr().cast_mut()),
      payload.len() as u32,
      0,
      wkey,
      NO_FLAG,
    )?;
    bridge.flush_submit().map(|_| ())
  })
  .expect("submit the ring write");
  assert_eq!(
    wait_slot(&driver, wkey).expect("the ring write completes"),
    payload.len()
  );

  if info.can_flush {
    let (fkey, _f_ov) = driver.alloc_slot();
    with_bridge(&driver, |bridge| {
      bridge.build_flush(
        FileRef::Raw(file.raw()),
        fkey,
        fs::FILE_FLUSH_DEFAULT,
        NO_FLAG,
      )?;
      bridge.flush_submit().map(|_| ())
    })
    .expect("submit the ring flush");
    wait_slot(&driver, fkey).expect("the ring flush completes");
  }

  let mut back = vec![0u8; payload.len()];
  let (rkey, _r_ov) = driver.alloc_slot();
  with_bridge(&driver, |bridge| {
    bridge.build_read(
      FileRef::Raw(file.raw()),
      BufRef::Raw(back.as_mut_ptr()),
      back.len() as u32,
      0,
      rkey,
      NO_FLAG,
    )?;
    bridge.flush_submit().map(|_| ())
  })
  .expect("submit the ring read");
  assert_eq!(
    wait_slot(&driver, rkey).expect("the ring read completes"),
    payload.len()
  );
  assert_eq!(
    &back,
    payload.as_slice(),
    "the read returns the written bytes"
  );
  assert!(
    driver.ioring_sentinel_cnt() >= 1,
    "the ring must wake the loop through the wait packet"
  );
  assert!(
    driver.ioring_cqe_cnt() >= 2,
    "the loop must pop every ring completion"
  );
}

#[test]
fn sequential_wave_keep_rearming() {
  let driver = new_driver();
  let Some(info) = driver.ioring_info() else {
    return;
  };
  if !info.can_write {
    return;
  }
  let file = TempFile::create("wave");
  let data = [0x5au8; WAVE_CNT];
  for wave in 0..WAVE_CNT {
    let (key, _ov) = driver.alloc_slot();
    with_bridge(&driver, |bridge| {
      bridge.build_write(
        FileRef::Raw(file.raw()),
        BufRef::Raw(data[wave..].as_ptr().cast_mut()),
        1,
        wave as u64,
        key,
        NO_FLAG,
      )?;
      bridge.flush_submit().map(|_| ())
    })
    .expect("submit one wave");
    assert_eq!(
      wait_slot(&driver, key).expect("the wave completes"),
      1,
      "one byte per wave"
    );
  }
  assert!(
    driver.ioring_sentinel_cnt() >= WAVE_CNT as u64,
    "every wave must deliver its own sentinel"
  );
  assert!(
    driver.ioring_cqe_cnt() >= WAVE_CNT as u64,
    "every wave must be harvested"
  );
}

#[test]
fn batch_beyond_sq_size_auto_flushes() {
  let driver = new_driver();
  let Some(info) = driver.ioring_info() else {
    return;
  };
  if !info.can_write {
    return;
  }
  let file = TempFile::create("batch");
  let count = info.sq_size as usize + 4;
  let data = vec![0xa5u8; count];
  let mut key_li = Vec::with_capacity(count);
  for (idx, byte) in data.iter().enumerate() {
    let (key, _ov) = driver.alloc_slot();
    key_li.push(key);
    with_bridge(&driver, |bridge| {
      bridge.build_write(
        FileRef::Raw(file.raw()),
        BufRef::Raw(ptr::from_ref(byte).cast_mut()),
        1,
        idx as u64,
        key,
        NO_FLAG,
      )
    })
    .expect("a full submission queue flushes and retries");
  }
  with_bridge(&driver, |bridge| bridge.flush_submit().map(|_| ())).expect("submit the last batch");
  for key in key_li {
    assert_eq!(
      wait_slot(&driver, key).expect("the batched write completes"),
      1
    );
  }
  assert!(
    driver.ioring_cqe_cnt() >= count as u64,
    "every batched completion must be harvested"
  );
}

#[test]
fn abandoned_read_cancels_and_releases_the_slot() {
  let driver = new_driver();
  let Some(info) = driver.ioring_info() else {
    return;
  };
  if !info.can_read {
    return;
  }
  let file = TempFile::create("cancel");
  let mut buf = vec![0u8; 64];
  let (key, _ov) = driver.alloc_slot();
  with_bridge(&driver, |bridge| {
    bridge.build_read(
      FileRef::Raw(file.raw()),
      BufRef::Raw(buf.as_mut_ptr()),
      buf.len() as u32,
      0,
      key,
      NO_FLAG,
    )?;
    bridge.flush_submit().map(|_| ())
  })
  .expect("submit the read that will be abandoned");

  driver.abandon_slot(key, CancelTarget::IoRing(file.raw()), ());
  let deadline = Instant::now() + TEST_TIMEOUT;
  while driver.live_slot_cnt() != 0 || driver.orphan_cnt() != 0 {
    assert!(
      Instant::now() < deadline,
      "the cancelled read must release its slot"
    );
    driver
      .submit_wait(Some(POLL_WAIT))
      .expect("harvest the cancelled read");
  }
  assert_eq!(driver.orphan_cnt(), 0, "the orphan table must drain");
  assert_eq!(driver.live_slot_cnt(), 0, "the slot must be released");
}
