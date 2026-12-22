#![cfg(all(target_os = "linux", feature = "fs"))]
#![cfg(not(miri))]

//! Fixed-descriptor registration of opened files.
//!
//! The file layer takes a slot in the loop's fixed table when one is free, so
//! its transfers address an index instead of a descriptor. The cases below walk
//! the lifecycle: a full table falls back to the raw descriptor, and a close
//! returns its index to the table so the next open can reuse it.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports skipped platform cases on stderr"
)]
#[path = "support/drive.rs"]
mod drive;
pub mod support;

use std::{fs, path::Path, time::Duration};

use drive::block_on;
use hio_test_support::tmp_path;
use hio_trait::{DriverCfg, FsDriver, OpenOpt, PathOwned};
use hio_uring::UringDriver;
use support::new_driver_with;

/// Wall-clock bound of one asynchronous operation.
const OP_TIMEOUT: Duration = Duration::from_secs(5);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(5);

/// Opens one file with read and write access, creating it when missing.
fn open_rw(driver: &UringDriver, path: &Path) -> hio_uring::UringFile {
  let owned = PathOwned::from(path);
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  block_on(driver, driver.file_open(owned.as_view(), opt)).expect("open")
}

/// Writes and reads back one payload through the file handle.
fn round_trip(driver: &UringDriver, file: &hio_uring::UringFile, payload: &[u8]) {
  let (res, _buf) = block_on(driver, driver.file_write_at(file, payload.to_vec(), 0));
  assert_eq!(res.expect("write"), payload.len());
  let (res, buf) = block_on(
    driver,
    driver.file_read_at(file, vec![0u8; payload.len()], 0),
  );
  let read = res.expect("read");
  assert_eq!(&buf[..read], payload);
}

#[test]
fn a_full_table_falls_back_and_a_close_reuses_the_slot() {
  let Some(driver) = new_driver_with(&DriverCfg::new().with_fixed_fd_cap(1)) else {
    return;
  };
  let first = tmp_path("a");
  let second = tmp_path("b");
  let third = tmp_path("c");

  let file_a = open_rw(&driver, &first);
  // A kernel without fixed-file registration keeps the raw-descriptor path,
  // which the rest of the case still exercises; its table stays empty.
  let active_cnt = u32::from(driver.fixed_fd_active());
  if active_cnt == 0 {
    eprintln!("fixed-file registration unavailable; checking the fallback");
  }
  assert_eq!(
    driver.fixed_fd_live_cnt(),
    active_cnt,
    "the first file takes a slot exactly when the table is registered"
  );

  // The table has one slot, so the second file keeps its raw descriptor while
  // every operation still succeeds.
  let file_b = open_rw(&driver, &second);
  assert_eq!(
    driver.fixed_fd_live_cnt(),
    active_cnt,
    "a full table must not hand out a second slot"
  );
  round_trip(&driver, &file_a, b"first-payload");
  round_trip(&driver, &file_b, b"second-payload");

  block_on(&driver, driver.file_close(file_a)).expect("close first");
  assert_eq!(driver.fixed_fd_live_cnt(), 0, "the close returns its slot");

  // The released index is handed to the next open instead of growing the table.
  let file_c = open_rw(&driver, &third);
  assert_eq!(
    driver.fixed_fd_live_cnt(),
    active_cnt,
    "the slot is reused exactly when the table is registered"
  );
  round_trip(&driver, &file_c, b"third-payload");

  block_on(&driver, driver.file_close(file_b)).expect("close second");
  block_on(&driver, driver.file_close(file_c)).expect("close third");
  assert_eq!(driver.fixed_fd_live_cnt(), 0);

  let _ = fs::remove_file(first);
  let _ = fs::remove_file(second);
  let _ = fs::remove_file(third);
}
