//! Tests for custom-aligned `FixedBufPool`, `preallocate`, and block primitives.

use std::{
  cell::Cell,
  env::temp_dir,
  fs,
  future::Future,
  path::PathBuf,
  process,
  rc::Rc,
  time::{Duration, SystemTime, UNIX_EPOCH},
};

use hio_buf::{ALIGN_16K, block_io_align, io_align};
use hio_fs::{FixedBufPool, OpenOpt};
use hio_mock::MockDriver;
use hio_trait::{
  Advise, BufResult, Cap, DirEntry, DriverCfg, ErrorKind, FileStat, FsDriver, FsExtDriver, IoBuf,
  IoBufMut, IoDriver, IoError, IoResult, IoSliceRaw, IoVecBuf, IoVecBufMut,
  OpenOpt as DriverOpenOpt, PathOwned, PathView, SyncMode,
};

struct RegMockDriver {
  inner: Rc<MockDriver>,
  reg_align_ok: Cell<bool>,
}

impl RegMockDriver {
  fn new() -> Self {
    let (inner, _) = MockDriver::new(&DriverCfg::default()).unwrap();
    Self {
      inner,
      reg_align_ok: Cell::new(true),
    }
  }
}

impl IoDriver for RegMockDriver {
  type Wake = <MockDriver as IoDriver>::Wake;

  fn cap(&self) -> Cap {
    let mut cap = self.inner.cap();
    cap.fixed_buf = true;
    cap
  }

  fn submit_wait(&self, timeout: Option<Duration>) -> IoResult<usize> {
    self.inner.submit_wait(timeout)
  }

  fn flush_submit(&self) -> IoResult<usize> {
    self.inner.flush_submit()
  }

  fn local_wake(&self) -> Self::Wake {
    self.inner.local_wake()
  }
}

impl FsDriver for RegMockDriver {
  type File = <MockDriver as FsDriver>::File;

  fn file_open<'a, 'b>(
    &'a self,
    path: PathView<'b>,
    opt: DriverOpenOpt,
  ) -> impl Future<Output = IoResult<Self::File>> + use<'a, 'b> {
    self.inner.file_open(path, opt)
  }

  fn file_read_at<'a, B: IoBufMut>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.inner.file_read_at(file, buf, off)
  }

  fn file_write_at<'a, B: IoBuf>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.inner.file_write_at(file, buf, off)
  }

  fn file_sync<'a>(
    &'a self,
    file: &'a Self::File,
    mode: SyncMode,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    self.inner.file_sync(file, mode)
  }

  fn file_set_len<'a>(
    &'a self,
    file: &'a Self::File,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    self.inner.file_set_len(file, len)
  }

  fn file_alloc<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    self.inner.file_alloc(file, off, len)
  }

  fn file_advise<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
    mode: Advise,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    self.inner.file_advise(file, off, len, mode)
  }

  fn file_stat<'a>(
    &'a self,
    file: &'a Self::File,
  ) -> impl Future<Output = IoResult<FileStat>> + use<'a> {
    self.inner.file_stat(file)
  }

  fn file_close<'a>(&'a self, file: Self::File) -> impl Future<Output = IoResult<()>> + use<'a> {
    self.inner.file_close(file)
  }

  fn fs_stat<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<FileStat>> + use<'a, 'b> {
    self.inner.fs_stat(path)
  }

  fn fs_mkdir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    self.inner.fs_mkdir(path)
  }

  fn fs_mkdir_all<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    self.inner.fs_mkdir_all(path)
  }

  fn fs_unlink<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    self.inner.fs_unlink(path)
  }

  fn fs_rmdir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    self.inner.fs_rmdir(path)
  }

  fn fs_rename<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    self.inner.fs_rename(src, dst)
  }

  fn fs_sync_dir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    self.inner.fs_sync_dir(path)
  }

  fn fs_read_dir<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<Vec<DirEntry>>> + use<'a, 'b> {
    self.inner.fs_read_dir(path)
  }
}

impl FsExtDriver for RegMockDriver {
  type RawHandle = u64;

  unsafe fn register_buf_li(&self, buf_li: &[IoSliceRaw]) -> IoResult<()> {
    let min_align = block_io_align();
    let all_ok = buf_li
      .iter()
      .all(|s| s.ptr.addr().is_multiple_of(min_align));
    self.reg_align_ok.set(all_ok);
    Ok(())
  }

  unsafe fn unregister_buf_li(&self) -> IoResult<()> {
    Ok(())
  }

  unsafe fn file_from_raw(&self, _raw: Self::RawHandle) -> IoResult<Self::File> {
    Err(IoError::new(ErrorKind::Unsupported))
  }

  fn file_readv_at<'a, B: IoVecBufMut>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.inner.file_readv_at(file, buf, off)
  }

  fn file_writev_at<'a, B: IoVecBuf>(
    &'a self,
    file: &'a Self::File,
    buf: B,
    off: u64,
  ) -> impl Future<Output = BufResult<usize, B>> + use<'a, B> {
    self.inner.file_writev_at(file, buf, off)
  }

  fn file_try_lock_range<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
    exclusive: bool,
  ) -> impl Future<Output = IoResult<bool>> + use<'a> {
    self.inner.file_try_lock_range(file, off, len, exclusive)
  }

  fn file_unlock_range<'a>(
    &'a self,
    file: &'a Self::File,
    off: u64,
    len: u64,
  ) -> impl Future<Output = IoResult<()>> + use<'a> {
    self.inner.file_unlock_range(file, off, len)
  }

  fn fs_read_link<'a, 'b>(
    &'a self,
    path: PathView<'b>,
  ) -> impl Future<Output = IoResult<PathOwned>> + use<'a, 'b> {
    self.inner.fs_read_link(path)
  }

  fn fs_symlink<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    self.inner.fs_symlink(src, dst)
  }

  fn fs_hard_link<'a, 'b, 'c>(
    &'a self,
    src: PathView<'b>,
    dst: PathView<'c>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b, 'c> {
    self.inner.fs_hard_link(src, dst)
  }

  fn fs_set_time<'a, 'b>(
    &'a self,
    path: PathView<'b>,
    atime_ns: Option<i64>,
    mtime_ns: Option<i64>,
  ) -> impl Future<Output = IoResult<()>> + use<'a, 'b> {
    self.inner.fs_set_time(path, atime_ns, mtime_ns)
  }
}

#[test]
fn fixed_buf_pool_16k_alignment_and_validation() {
  let drv = Rc::new(RegMockDriver::new());
  let align = block_io_align().max(ALIGN_16K);
  let pool = FixedBufPool::new_16k(Rc::clone(&drv), 4, align * 2).unwrap();
  assert_eq!(pool.align(), align);
  assert!(drv.reg_align_ok.get());

  let buf = pool.try_acquire().unwrap();
  assert_eq!(buf.align(), align);
  assert_eq!(buf.as_ptr().addr() % align, 0);
  drop(buf);
  pool.unregister().unwrap();

  // Reject non-power-of-two or unaligned block size.
  assert_eq!(
    FixedBufPool::new_with_align(Rc::clone(&drv), 2, align, align + 1)
      .unwrap_err()
      .kind(),
    ErrorKind::InvalidInput
  );
  assert_eq!(
    FixedBufPool::new_with_align(Rc::clone(&drv), 2, align + 512, align)
      .unwrap_err()
      .kind(),
    ErrorKind::InvalidInput
  );
  if io_align() > 512 {
    assert_eq!(
      FixedBufPool::new_with_align(drv, 2, 4096, 512)
        .unwrap_err()
        .kind(),
      ErrorKind::InvalidInput
    );
  }
}

#[cfg(all(not(miri), any(target_os = "macos", target_os = "linux")))]
#[path = "support/os.rs"]
mod os_driver;

#[cfg(all(not(miri), any(target_os = "macos", target_os = "linux")))]
mod os_block_tests {
  #[cfg(target_os = "linux")]
  use hio_linux::LinuxDriver as TestDriver;
  #[cfg(target_os = "macos")]
  use hio_mac::MacDriver as TestDriver;

  use super::*;

  fn temp_file(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map(|d| d.as_nanos())
      .unwrap_or_default();
    temp_dir().join(format!("hio-fs-block-{tag}-{}-{nanos}.bin", process::id()))
  }

  #[test]
  fn file_preallocate_size_sector_and_discard() {
    let (driver, _wake) = TestDriver::new(&DriverCfg::default()).unwrap();
    let path = temp_file("prim");
    struct Clean(PathBuf);
    impl Drop for Clean {
      fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
      }
    }
    let _clean = Clean(path.clone());

    os_driver::block_on_os(&driver, async {
      let file = OpenOpt::new(Rc::clone(&driver))
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .await
        .unwrap();
      let target = 64 * 1024_u64;
      file.preallocate(target).await.unwrap();
      assert_eq!(file.block_size_byte().await.unwrap(), target);
      assert!(file.logical_sector_byte().await.unwrap() >= 512);

      let discard_res = file.discard_range(0, 16 * 1024).await;
      #[cfg(target_os = "linux")]
      discard_res.unwrap();
      #[cfg(not(target_os = "linux"))]
      assert_eq!(discard_res.unwrap_err().kind(), ErrorKind::Unsupported);

      file.close().await.unwrap();
    });
  }
}
