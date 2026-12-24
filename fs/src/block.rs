//! Block-device geometry queries and hole-punch / discard primitives.
//!
//! On Linux, block devices query capacity via `BLKGETSIZE64`, logical sector
//! size via `BLKSSZGET`, and discard blocks via `BLKDISCARD`; regular files
//! punch holes via `fallocate(FALLOC_FL_PUNCH_HOLE | FALLOC_FL_KEEP_SIZE)`.
//! Unsupported platforms return [`ErrorKind::Unsupported`] explicitly instead
//! of silently succeeding.

#[cfg(unix)]
use core::mem::MaybeUninit;
#[cfg(unix)]
use std::{
  io::{Error as StdIoError, ErrorKind as StdErrorKind},
  os::fd::RawFd,
};

#[cfg(unix)]
use hio_buf::io_align;
#[cfg(unix)]
use hio_trait::{ErrorKind, IoError, IoResult};
#[cfg(all(unix, target_os = "linux"))]
use libc::{
  ENOSYS, ENOTTY, EOPNOTSUPP, FALLOC_FL_KEEP_SIZE, FALLOC_FL_PUNCH_HOLE, Ioctl, S_IFBLK, S_IFMT,
  S_IFREG, c_int, fallocate, ioctl, off_t,
};
#[cfg(unix)]
use libc::{fstat, stat};

/// Queries the byte capacity of an open descriptor (`BLKGETSIZE64` on Linux
/// block devices, `fstat.st_size` on regular files).
#[cfg(unix)]
pub fn block_size_byte_fd(fd: RawFd) -> IoResult<u64> {
  let st = fstat_fd(fd)?;
  #[cfg(target_os = "linux")]
  if (st.st_mode & S_IFMT) == S_IFBLK {
    // Linux `_IOR(0x12, 114, u64)` (`BLKGETSIZE64`).
    const BLKGETSIZE64: Ioctl = 0x8008_1272_u32 as Ioctl;
    let mut size: u64 = 0;
    // SAFETY: `fd` is a live block-device descriptor and `size` is a writable `u64`.
    let rc = unsafe { ioctl(fd, BLKGETSIZE64, &raw mut size) };
    if rc < 0 {
      return Err(StdIoError::last_os_error().into());
    }
    return Ok(size);
  }
  Ok(u64::try_from(st.st_size).unwrap_or(0))
}

/// Queries the logical sector size in bytes (`BLKSSZGET` on Linux block
/// devices, `io_align()` on regular files and non-Linux Unix targets).
#[cfg(unix)]
pub fn logical_sector_byte_fd(fd: RawFd) -> IoResult<u32> {
  let st = fstat_fd(fd)?;
  #[cfg(target_os = "linux")]
  if (st.st_mode & S_IFMT) == S_IFBLK {
    // Linux `_IO(0x12, 104)` (`BLKSSZGET`).
    const BLKSSZGET: Ioctl = 0x1268 as Ioctl;
    let mut ssz: c_int = 0;
    // SAFETY: `fd` is a live block-device descriptor and `ssz` is a writable `c_int`.
    let rc = unsafe { ioctl(fd, BLKSSZGET, &raw mut ssz) };
    if rc < 0 {
      return Err(StdIoError::last_os_error().into());
    }
    let val = u32::try_from(ssz).map_err(|_| IoError::new(ErrorKind::InvalidData))?;
    if val == 0 || !val.is_power_of_two() {
      return Err(IoError::new(ErrorKind::InvalidData));
    }
    return Ok(val);
  }
  let _ = st;
  Ok(io_align() as u32)
}

/// Discards or hole-punches `[offset, offset + len)` on an open descriptor.
///
/// On Linux block devices, issues `BLKDISCARD`; on Linux regular files, issues
/// `fallocate(FALLOC_FL_PUNCH_HOLE | FALLOC_FL_KEEP_SIZE)`. On unsupported
/// platforms (such as macOS or non-regular/non-block descriptors), returns
/// [`ErrorKind::Unsupported`] without masking the missing capability.
#[cfg(unix)]
pub fn discard_range_fd(fd: RawFd, offset: u64, len: u64) -> IoResult<()> {
  if len == 0 {
    return Ok(());
  }
  if offset.checked_add(len).is_none() {
    return Err(IoError::new(ErrorKind::InvalidInput));
  }
  #[cfg(target_os = "linux")]
  {
    let st = fstat_fd(fd)?;
    let kind = st.st_mode & S_IFMT;
    if kind == S_IFBLK {
      // Linux `_IO(0x12, 119)` (`BLKDISCARD`).
      const BLKDISCARD: Ioctl = 0x1277 as Ioctl;
      let range: [u64; 2] = [offset, len];
      loop {
        // SAFETY: `fd` is a live block-device descriptor and `range` holds two initialized `u64`s.
        let rc = unsafe { ioctl(fd, BLKDISCARD, range.as_ptr()) };
        if rc == 0 {
          return Ok(());
        }
        let err = StdIoError::last_os_error();
        if err.kind() == StdErrorKind::Interrupted {
          continue;
        }
        if matches!(err.raw_os_error(), Some(EOPNOTSUPP | ENOTTY | ENOSYS)) {
          return Err(IoError::new(ErrorKind::Unsupported));
        }
        return Err(err.into());
      }
    }
    if kind == S_IFREG {
      let max_off = off_t::MAX as u64;
      let end = offset.checked_add(len).filter(|&end| end <= max_off);
      if end.is_none() {
        return Err(IoError::new(ErrorKind::InvalidInput));
      }
      loop {
        // SAFETY: `fd` is a live regular file descriptor and `offset`/`len` fit in `off_t`.
        let rc = unsafe {
          fallocate(
            fd,
            FALLOC_FL_PUNCH_HOLE | FALLOC_FL_KEEP_SIZE,
            offset as off_t,
            len as off_t,
          )
        };
        if rc == 0 {
          return Ok(());
        }
        let err = StdIoError::last_os_error();
        if err.kind() == StdErrorKind::Interrupted {
          continue;
        }
        if matches!(err.raw_os_error(), Some(EOPNOTSUPP | ENOSYS)) {
          return Err(IoError::new(ErrorKind::Unsupported));
        }
        return Err(err.into());
      }
    }
    Err(IoError::new(ErrorKind::Unsupported))
  }
  #[cfg(not(target_os = "linux"))]
  {
    let _ = fstat_fd(fd)?;
    Err(IoError::new(ErrorKind::Unsupported))
  }
}

#[cfg(unix)]
fn fstat_fd(fd: RawFd) -> IoResult<stat> {
  let mut st = MaybeUninit::<stat>::uninit();
  loop {
    // SAFETY: `fd` is provided by a live `File` handle and `st` is writable.
    let rc = unsafe { fstat(fd, st.as_mut_ptr()) };
    if rc == 0 {
      // SAFETY: `fstat` succeeded and initialized `st`.
      return Ok(unsafe { st.assume_init() });
    }
    let err = StdIoError::last_os_error();
    if err.kind() != StdErrorKind::Interrupted {
      return Err(err.into());
    }
  }
}
