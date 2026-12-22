// Buffered-write policy of one file handle.
//
// The single-buffer and vectored entries share the probe/inline decision, so
// these tests drive both shapes through the same handle and check the state
// they leave behind.
#[path = "../support/drive.rs"]
mod drive;

use std::{
  cell::Cell,
  path::{Path, PathBuf},
  time::Duration,
};

use drive::block_on;
use fs::File;
use hio_test_support::tmp_path;
use hio_trait::{DriverCfg, ErrorKind, FsDriver, FsExtDriver, OpenOpt, PathOwned};

use super::*;

const OP_TIMEOUT: Duration = Duration::from_secs(5);
const WAIT_SLICE: Duration = Duration::from_millis(5);

/// Creates one completion-loop driver, or `None` when the host cannot run it.
fn new_driver() -> Option<Rc<UringDriver>> {
  match UringDriver::new(&DriverCfg::new()) {
    Ok((driver, _wake)) => Some(driver),
    Err(err)
      if matches!(
        err.kind(),
        ErrorKind::Unsupported | ErrorKind::PermissionDenied
      ) =>
    {
      None
    }
    Err(err) => panic!("io_uring driver creation failed: {err}"),
  }
}

/// Adopts one temporary file without a loop, for the state-machine cases.
fn detached_file(tag: &str) -> (UringFile, PathBuf) {
  let path = tmp_path(tag);
  let fd = File::options()
    .read(true)
    .write(true)
    .create(true)
    .truncate(true)
    .open(&path)
    .expect("create temp file");
  (
    UringFile::from_owned_fd(fd.into(), Weak::new(), &Cell::new(false), false),
    path,
  )
}

/// Opens one file with read and write access, creating it when missing.
fn open_rw(driver: &UringDriver, path: &Path) -> UringFile {
  let owned = PathOwned::from(path);
  let opt = OpenOpt::new()
    .with_read(true)
    .with_write(true)
    .with_create(true);
  block_on(driver, driver.file_open(owned.as_view(), opt)).expect("open")
}

/// Records a nowait refusal until the handle switches to the inline mode.
#[test]
fn a_probe_streak_switches_to_inline_and_a_hit_clears_it() {
  let (file, path) = detached_file("streak");

  for _ in 1..NOWAIT_RETRY_MAX {
    file.note_nowait(false);
  }
  assert_eq!(file.write_mode.get(), WriteMode::Probe);
  assert_eq!(file.nowait_retry.get(), NOWAIT_RETRY_MAX - 1);

  file.note_nowait(true);
  assert_eq!(file.nowait_retry.get(), 0, "a hit clears the streak");

  for _ in 0..NOWAIT_RETRY_MAX {
    file.note_nowait(false);
  }
  assert_eq!(file.write_mode.get(), WriteMode::Inline);
  assert_eq!(file.nowait_retry.get(), NOWAIT_RETRY_MAX);
  drop(file);
  let _ = fs::remove_file(&path);
}

/// Both entry shapes route through one state machine, so writing through the
/// single-buffer entry and then through the vectored entry leaves the same
/// policy behind.
#[test]
fn write_at_then_writev_at_share_the_write_mode() {
  let Some(driver) = new_driver() else {
    return;
  };
  let path = tmp_path("shared");
  let file = open_rw(&driver, &path);

  let (res, _) = block_on(&driver, driver.file_write_at(&file, b"hello".to_vec(), 0));
  assert_eq!(res.expect("single write"), 5);
  let after_single = (file.write_mode.get(), file.nowait_off.get());

  let (res, _) = block_on(
    &driver,
    driver.file_writev_at(&file, [b" wor".as_slice(), b"ld".as_slice()], 5),
  );
  assert_eq!(res.expect("vectored write"), 6);
  let after_vec = (file.write_mode.get(), file.nowait_off.get());

  assert_eq!(
    after_single, after_vec,
    "both entries must learn the same write policy"
  );
  assert_eq!(fs::read(&path).expect("read back"), b"hello world");
  drop(file);
  let _ = fs::remove_file(&path);
}

/// The inline mode performs the blocking call directly and never probes first.
///
/// A read-only descriptor refuses a positional write with `EBADF`, which the
/// probe records as an unsupported flag. Forcing the handle to the inline mode
/// makes the flag staying clear proof that the probe was skipped.
#[test]
fn inline_mode_skips_the_probe() {
  let path = tmp_path("readonly");
  File::create(&path).expect("create temp file");
  let read_only = File::open(&path).expect("open read-only");
  let payload = b"x";
  let iov = IoSliceRaw {
    ptr: payload.as_ptr(),
    len: payload.len(),
  };

  let probed = UringFile::from_owned_fd(read_only.into(), Weak::new(), &Cell::new(false), false);
  assert!(
    probed
      .try_fast_write(probed.raw_fd(), &[iov], 0, true)
      .is_none()
  );
  assert!(probed.nowait_off.get(), "the probe reports EBADF");

  let inline = probed;
  inline.write_mode.set(WriteMode::Inline);
  inline.nowait_off.set(false);
  let res = inline
    .try_fast_write(inline.raw_fd(), &[iov], 0, true)
    .expect("the inline mode performs the call itself");
  assert!(res.is_err(), "positional write on a read-only file fails");
  assert!(
    !inline.nowait_off.get(),
    "the inline mode must not probe before writing"
  );
  assert_eq!(inline.write_mode.get(), WriteMode::Inline);
  drop(inline);
  let _ = fs::remove_file(&path);
}
