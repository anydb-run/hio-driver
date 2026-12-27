//! File and filesystem driver over the two Linux backends.

use std::{
  fs::{Metadata, OpenOptions, canonicalize, symlink_metadata},
  future::Future,
  io::{Error as StdIoError, ErrorKind as StdErrorKind},
  mem::MaybeUninit,
  os::{
    fd::{AsRawFd, OwnedFd, RawFd},
    unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt},
  },
  path::Path,
};

#[cfg(feature = "poll")]
use hio_epoll::EpollFile;
use hio_trait::{
  Advise, BufResult, BulkDirEntry, DirEntry, ErrorKind, FileStat, FsBulkDirDriver, FsDriver,
  FsExtDriver, IoBuf, IoBufMut, IoError, IoResult, IoSliceRaw, IoVecBuf, IoVecBufMut, OpenOpt,
  PathOwned, PathView, SyncMode, VolumeInfo,
};
#[cfg(all(feature = "uring", feature = "poll"))]
use hio_trait::{TXT_FOREIGN_HANDLE, foreign_handle};
#[cfg(feature = "uring")]
use hio_uring::UringFile;

use super::LinuxDriver;
#[cfg(feature = "poll")]
use super::unsupported;

/// Message reported when fixed-buffer I/O is requested from a readiness loop.
#[cfg(feature = "poll")]
const TXT_NO_FIXED_BUF: &str = "the epoll backend does not support fixed buffers";

/// File handle adopted by one loop.
pub enum LinuxFile {
  /// File driven by an `io_uring` loop.
  #[cfg(feature = "uring")]
  Uring(UringFile),
  /// File driven by an `epoll` loop.
  #[cfg(feature = "poll")]
  Poll(EpollFile),
}

impl LinuxFile {
  /// Raw descriptor, or `-1` once the handle was closed.
  #[inline]
  pub fn raw_fd(&self) -> RawFd {
    forward_enum!(self, LinuxFile, |file| file.raw_fd())
  }
}

impl AsRawFd for LinuxFile {
  #[inline]
  fn as_raw_fd(&self) -> RawFd {
    self.raw_fd()
  }
}

impl LinuxDriver {
  /// Claims an existing block device for offline provisioning. The caller
  /// supplies the authorized device number, never a number inferred here.
  pub fn open_block_exclusive(&self, path: &Path, expected_dev: u64) -> IoResult<LinuxFile> {
    let check = |meta: Metadata| {
      if !meta.file_type().is_block_device() || meta.rdev() != expected_dev {
        return Err(IoError::new(ErrorKind::InvalidInput));
      }
      Ok(())
    };
    let path = canonicalize(path)?;
    check(symlink_metadata(&path)?)?;
    let file = OpenOptions::new()
      .read(true)
      .write(true)
      .custom_flags(libc::O_DIRECT | libc::O_EXCL | libc::O_NOFOLLOW)
      .open(path)?;
    check(file.metadata()?)?;
    self.file_from_owned_fd(file.into())
  }

  /// Adopts a file without reopening it. An error drops the owned descriptor.
  pub fn file_from_owned_fd(&self, fd: OwnedFd) -> IoResult<LinuxFile> {
    forward_map!(self, LinuxFile, |driver| driver.file_from_owned_fd(fd))
  }

  /// Registers `buf_li` as the fixed buffers of this driver.
  ///
  /// # Safety
  ///
  /// Every buffer in `buf_li` must stay valid, and neither be freed nor
  /// reallocated, until [`Self::unregister_buf_li`] returns or the driver is
  /// dropped.
  pub unsafe fn register_buf_li(&self, buf_li: &[IoSliceRaw]) -> IoResult<()> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { driver.register_buf_li(buf_li) }
      }
      // The readiness loop keeps no fixed-buffer table at all, so it reports
      // the capability instead of accepting a registration it would ignore.
      #[cfg(feature = "poll")]
      Self::Poll(_) => {
        let _ = buf_li;
        Err(unsupported(TXT_NO_FIXED_BUF))
      }
      #[cfg(not(any(feature = "uring", feature = "poll")))]
      _ => {
        let _ = buf_li;
        match *self {}
      }
    }
  }

  /// Drops the fixed-buffer registration of this driver.
  pub fn unregister_buf_li(&self) -> IoResult<()> {
    match self {
      #[cfg(feature = "uring")]
      Self::Uring(driver) => driver.unregister_buf_li(),
      // Nothing was ever registered on the readiness loop.
      #[cfg(feature = "poll")]
      Self::Poll(_) => Ok(()),
      #[cfg(not(any(feature = "uring", feature = "poll")))]
      _ => match *self {},
    }
  }

  /// Reads into registered fixed buffer `buf_index` at `off`.
  ///
  /// # Safety
  ///
  /// `[ptr, ptr + len)` must lie within the buffer registered at `buf_index`
  /// and stay unaliased until the returned future finishes or is cancelled and
  /// reaped.
  pub async unsafe fn file_read_fixed_at(
    &self,
    file: &LinuxFile,
    buf_index: u16,
    ptr: *mut u8,
    len: usize,
    off: u64,
  ) -> IoResult<usize> {
    match (self, file) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxFile::Uring(file)) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { driver.file_read_fixed_at(file, buf_index, ptr, len, off) }.await
      }
      #[cfg(feature = "poll")]
      (Self::Poll(_), LinuxFile::Poll(_)) => {
        let _ = (buf_index, ptr, len, off);
        Err(unsupported(TXT_NO_FIXED_BUF))
      }
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle(TXT_FOREIGN_HANDLE)),
      #[cfg(not(any(feature = "uring", feature = "poll")))]
      _ => {
        let _ = (buf_index, ptr, len, off);
        match *self {}
      }
    }
  }

  /// Writes from registered fixed buffer `buf_index` at `off`.
  ///
  /// # Safety
  ///
  /// `[ptr, ptr + len)` must lie within the buffer registered at `buf_index`
  /// and stay valid and immutable until the returned future finishes or is
  /// cancelled and reaped.
  pub async unsafe fn file_write_fixed_at(
    &self,
    file: &LinuxFile,
    buf_index: u16,
    ptr: *const u8,
    len: usize,
    off: u64,
  ) -> IoResult<usize> {
    match (self, file) {
      #[cfg(feature = "uring")]
      (Self::Uring(driver), LinuxFile::Uring(file)) => {
        // SAFETY: forwarded from this method's contract.
        unsafe { driver.file_write_fixed_at(file, buf_index, ptr, len, off) }.await
      }
      #[cfg(feature = "poll")]
      (Self::Poll(_), LinuxFile::Poll(_)) => {
        let _ = (buf_index, ptr, len, off);
        Err(unsupported(TXT_NO_FIXED_BUF))
      }
      #[cfg(all(feature = "uring", feature = "poll"))]
      _ => Err(foreign_handle(TXT_FOREIGN_HANDLE)),
      #[cfg(not(any(feature = "uring", feature = "poll")))]
      _ => {
        let _ = (buf_index, ptr, len, off);
        match *self {}
      }
    }
  }

  /// Queries usable capacity in bytes (`BLKGETSIZE64` on Linux block devices,
  /// `fstat.st_size` on regular files).
  pub async fn block_size_byte(&self, file: &LinuxFile) -> IoResult<u64> {
    let fd = file.raw_fd();
    if fd < 0 {
      return Err(IoError::new(ErrorKind::InvalidInput));
    }
    let st = fstat_raw(fd)?;
    if (st.st_mode & libc::S_IFMT) == libc::S_IFBLK {
      const BLKGETSIZE64: libc::Ioctl = 0x8008_1272_u32 as libc::Ioctl;
      let mut size: u64 = 0;
      // SAFETY: `fd` is a live block-device descriptor and `size` is a writable `u64`.
      let rc = unsafe { libc::ioctl(fd, BLKGETSIZE64, &raw mut size) };
      if rc < 0 {
        return Err(StdIoError::last_os_error().into());
      }
      return Ok(size);
    }
    Ok(u64::try_from(st.st_size).unwrap_or(0))
  }

  /// Queries logical sector size in bytes (`BLKSSZGET` on Linux block devices,
  /// page size / 4096 on regular files).
  pub fn logical_sector_byte(&self, file: &LinuxFile) -> IoResult<u32> {
    let fd = file.raw_fd();
    if fd < 0 {
      return Err(IoError::new(ErrorKind::InvalidInput));
    }
    let st = fstat_raw(fd)?;
    if (st.st_mode & libc::S_IFMT) == libc::S_IFBLK {
      const BLKSSZGET: libc::Ioctl = 0x1268 as libc::Ioctl;
      let mut ssz: libc::c_int = 0;
      // SAFETY: `fd` is a live block-device descriptor and `ssz` is a writable `c_int`.
      let rc = unsafe { libc::ioctl(fd, BLKSSZGET, &raw mut ssz) };
      if rc < 0 {
        return Err(StdIoError::last_os_error().into());
      }
      let val = u32::try_from(ssz).map_err(|_| IoError::new(ErrorKind::InvalidData))?;
      if val == 0 || !val.is_power_of_two() {
        return Err(IoError::new(ErrorKind::InvalidData));
      }
      return Ok(val);
    }
    // SAFETY: `sysconf(_SC_PAGESIZE)` has no preconditions.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    Ok(u32::try_from(page).unwrap_or(4096).max(4096))
  }

  /// Discards `[offset, offset + len)` via `BLKDISCARD` on block devices or
  /// `fallocate(FALLOC_FL_PUNCH_HOLE | FALLOC_FL_KEEP_SIZE)` on regular files.
  pub async fn discard_range(&self, file: &LinuxFile, offset: u64, len: u64) -> IoResult<()> {
    if len == 0 {
      return Ok(());
    }
    if offset.checked_add(len).is_none() {
      return Err(IoError::new(ErrorKind::InvalidInput));
    }
    let fd = file.raw_fd();
    if fd < 0 {
      return Err(IoError::new(ErrorKind::InvalidInput));
    }
    let st = fstat_raw(fd)?;
    let kind = st.st_mode & libc::S_IFMT;
    if kind == libc::S_IFBLK {
      const BLKDISCARD: libc::Ioctl = 0x1277 as libc::Ioctl;
      let range: [u64; 2] = [offset, len];
      loop {
        // SAFETY: `fd` is a live block-device descriptor and `range` holds two `u64`s.
        let rc = unsafe { libc::ioctl(fd, BLKDISCARD, range.as_ptr()) };
        if rc == 0 {
          return Ok(());
        }
        let err = StdIoError::last_os_error();
        if err.kind() == StdErrorKind::Interrupted {
          continue;
        }
        if matches!(
          err.raw_os_error(),
          Some(libc::EOPNOTSUPP | libc::ENOTTY | libc::ENOSYS)
        ) {
          return Err(IoError::new(ErrorKind::Unsupported));
        }
        return Err(err.into());
      }
    }
    if kind == libc::S_IFREG {
      let max_off = libc::off_t::MAX as u64;
      if offset.checked_add(len).is_none_or(|end| end > max_off) {
        return Err(IoError::new(ErrorKind::InvalidInput));
      }
      loop {
        // SAFETY: `fd` is a live regular file descriptor and `offset`/`len` fit in `off_t`.
        let rc = unsafe {
          libc::fallocate(
            fd,
            libc::FALLOC_FL_PUNCH_HOLE | libc::FALLOC_FL_KEEP_SIZE,
            offset as libc::off_t,
            len as libc::off_t,
          )
        };
        if rc == 0 {
          return Ok(());
        }
        let err = StdIoError::last_os_error();
        if err.kind() == StdErrorKind::Interrupted {
          continue;
        }
        if matches!(err.raw_os_error(), Some(libc::EOPNOTSUPP | libc::ENOSYS)) {
          return Err(IoError::new(ErrorKind::Unsupported));
        }
        return Err(err.into());
      }
    }
    Err(IoError::new(ErrorKind::Unsupported))
  }

  /// Preallocates and extends `file` to at least `len` bytes using `fallocate`.
  pub async fn preallocate(&self, file: &LinuxFile, len: u64) -> IoResult<()> {
    if len == 0 {
      return Ok(());
    }
    let st = self.file_stat(file).await?;
    if st.size >= len {
      return Ok(());
    }
    self.file_alloc(file, 0, len).await?;
    let after = self.file_stat(file).await?;
    if after.size < len {
      self.file_set_len(file, len).await?;
    }
    Ok(())
  }
}

fn fstat_raw(fd: RawFd) -> IoResult<libc::stat> {
  let mut st = MaybeUninit::<libc::stat>::uninit();
  loop {
    // SAFETY: `fd` is an open file descriptor and `st` is writable.
    let rc = unsafe { libc::fstat(fd, st.as_mut_ptr()) };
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

impl FsDriver for LinuxDriver {
  type File = LinuxFile;

  fn file_open<'a, 'b>(
    &'a self,
    path: PathView<'b>,
    opt: OpenOpt,
  ) -> impl Future<Output = IoResult<Self::File>> + use<'a, 'b> {
    forward_async_map!(
      self,
      |driver| driver.file_open(path, opt),
      |res| res.map(LinuxFile::Uring),
      |res| res.map(LinuxFile::Poll)
    )
  }

  fn file_read_at<'a, B: IoBufMut>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_read_at(file, buf, off),
      (Err(foreign_handle(TXT_FOREIGN_HANDLE)), buf)
    )
  }

  fn file_write_at<'a, B: IoBuf>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_write_at(file, buf, off),
      (Err(foreign_handle(TXT_FOREIGN_HANDLE)), buf)
    )
  }

  fn file_sync<'a>(
    &'a self,
    file: &'a Self::File,
    mode: SyncMode,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_sync(file, mode),
      Err(foreign_handle(TXT_FOREIGN_HANDLE))
    )
  }

  fn file_set_len<'a>(
    &'a self,
    file: &'a Self::File,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_set_len(file, len),
      Err(foreign_handle(TXT_FOREIGN_HANDLE))
    )
  }

  fn file_alloc<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_alloc(file, off, len),
      Err(foreign_handle(TXT_FOREIGN_HANDLE))
    )
  }

  fn file_advise<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
    mode: Advise,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_advise(file, off, len, mode),
      Err(foreign_handle(TXT_FOREIGN_HANDLE))
    )
  }

  fn file_stat<'a>(
    &'a self,
    file: &'a Self::File,
  ) -> impl Future<Output = IoResult<FileStat>> + use<'a> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_stat(file),
      Err(foreign_handle(TXT_FOREIGN_HANDLE))
    )
  }

  fn file_close<'a>(&'a self, file: Self::File) -> impl Future<Output = IoResult<()>> + use<'a> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_close(file),
      Err(foreign_handle(TXT_FOREIGN_HANDLE))
    )
  }

  fn fs_stat<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<FileStat>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_stat(path))
  }

  fn fs_mkdir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_mkdir(path))
  }

  fn fs_mkdir_all<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_mkdir_all(path))
  }

  fn fs_unlink<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_unlink(path))
  }

  fn fs_rmdir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_rmdir(path))
  }

  fn fs_rename<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    forward_async!(self, |driver| driver.fs_rename(src, dst))
  }

  fn fs_sync_dir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_sync_dir(path))
  }

  fn fs_read_dir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<Vec<DirEntry>>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_read_dir(path))
  }
}

impl FsExtDriver for LinuxDriver {
  type RawHandle = RawFd;

  /// # Safety
  /// Forwarded from [`hio_trait::FsExtDriver::register_buf_li`]: every buffer
  /// must stay valid until unregistration or driver drop.
  unsafe fn register_buf_li(&self, buf_li: &[IoSliceRaw]) -> IoResult<()> {
    // SAFETY: forwarded from this method's contract.
    unsafe { LinuxDriver::register_buf_li(self, buf_li) }
  }

  /// # Safety
  /// No fixed transfer may still reference a registered buffer.
  unsafe fn unregister_buf_li(&self) -> IoResult<()> {
    LinuxDriver::unregister_buf_li(self)
  }

  /// # Safety
  /// `raw` must be an open descriptor whose exclusive ownership moves into the
  /// driver on success, exactly as the contract of the inner backend requires.
  unsafe fn file_from_raw(&self, raw: Self::RawHandle) -> IoResult<Self::File> {
    // SAFETY: the caller transferred ownership of `raw` per this method's
    // contract.
    forward_map!(self, LinuxFile, |driver| unsafe {
      driver.file_from_raw(raw)
    })
  }

  fn file_readv_at<'a, B: IoVecBufMut>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_readv_at(file, buf, off),
      (Err(foreign_handle(TXT_FOREIGN_HANDLE)), buf)
    )
  }

  fn file_writev_at<'a, B: IoVecBuf>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_writev_at(file, buf, off),
      (Err(foreign_handle(TXT_FOREIGN_HANDLE)), buf)
    )
  }

  fn file_try_lock_range<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
    exclusive: bool,
  ) -> impl Future<Output = IoResult<bool>> + use<'a> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_try_lock_range(file, off, len, exclusive),
      Err(foreign_handle(TXT_FOREIGN_HANDLE))
    )
  }

  fn file_unlock_range<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    forward_async_pair!(
      self,
      file,
      LinuxFile,
      |driver, file| driver.file_unlock_range(file, off, len),
      Err(foreign_handle(TXT_FOREIGN_HANDLE))
    )
  }

  fn fs_read_link<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<PathOwned>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_read_link(path))
  }

  fn fs_symlink<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    forward_async!(self, |driver| driver.fs_symlink(src, dst))
  }

  fn fs_hard_link<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    forward_async!(self, |driver| driver.fs_hard_link(src, dst))
  }

  fn fs_set_time<'a, 'b>(
    &'a self,
    path: PathView<'b>,
    atime_ns: Option<i64>,
    mtime_ns: Option<i64>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_set_time(path, atime_ns, mtime_ns))
  }
}

impl FsBulkDirDriver for LinuxDriver {
  fn fs_read_dir_bulk<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<Vec<BulkDirEntry>>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_read_dir_bulk(path))
  }

  fn fs_volume_info<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<VolumeInfo>> + use<'a, 'b> {
    forward_async!(self, |driver| driver.fs_volume_info(path))
  }
}
