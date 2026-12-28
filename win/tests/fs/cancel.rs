//! Offload and overlapped cancellation tests.

use super::*;

#[test]
fn cancel_pending_offload_job() {
  let dir = TempDir::new("cancel_offload");
  let path = dir.path().join("cancel.bin");
  // The inline open answers on this thread, so the cancellation path needs a
  // driver that really hands `open` to the worker.
  let driver = WinDriver::new(&DriverCfg::new().with_inline_open(false))
    .expect("create the Windows driver")
    .0;
  let file = open_rw(&driver, &path);
  write_at(&driver, &file, 0, &payload(FILE_LEN));
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);

  // A metadata job completes only through the offload drain, so the first poll
  // is pending even when the worker already finished the call.
  {
    let mut future = pin!(driver.file_sync(&file, SyncMode::Full));
    assert!(
      future.as_mut().poll(&mut cx).is_pending(),
      "the flush must be in flight"
    );
  }
  {
    let mut future = pin!(driver.file_alloc(&file, 0, ALLOC_LEN));
    assert!(
      future.as_mut().poll(&mut cx).is_pending(),
      "the reservation must be in flight"
    );
  }
  {
    let mut future = pin!(driver.file_stat(&file));
    assert!(
      future.as_mut().poll(&mut cx).is_pending(),
      "the metadata request must be in flight"
    );
  }
  // An open whose future vanished still creates the entry it asked for and
  // closes the handle it produced when the outcome is drained.
  let vanished = dir.path().join("vanished.bin");
  {
    let mut future = pin!(driver.file_open(vp(&vanished), open_create()));
    assert!(
      future.as_mut().poll(&mut cx).is_pending(),
      "the open must be in flight"
    );
  }
  pump_until_idle(&driver);
  assert!(
    vanished.exists(),
    "the cancelled open must still create the entry"
  );
  assert_eq!(
    driver.fs_offload_pending_cnt(),
    0,
    "a cancelled job kept its slot"
  );
  assert_eq!(
    driver.fs_offload_orphan_cnt(),
    0,
    "a cancelled job kept its payload"
  );

  // The handle still works after every cancellation.
  write_at(&driver, &file, 0, b"tail");
  assert_eq!(read_at(&driver, &file, 0, 4), b"tail");
  block_on(&driver, driver.file_close(file)).expect("close the file");
}

/// Cancels an overlapped read that the port already owns and closes the file
/// before the cancellation drains.
///
/// A regular cached file may answer `ReadFile` inline, so the pending read is
/// issued on an empty named pipe where the kernel has to park the request. The
/// handle still travels with the orphan payload until the completion arrives.
#[test]
fn cancel_pending_overlapped_read_with_close() {
  let driver = new_driver();
  let pipe_name = format!(r"\\.\pipe\hio_win_fs_cancel_{}", process::id());
  let wide: Vec<u16> = OsStr::new(&pipe_name).encode_wide().chain([0]).collect();
  // SAFETY: `wide` is a NUL-terminated name that stays alive for the call, the
  // optional security descriptor is null, and a success is a fresh handle owned
  // here. The server side stays synchronous so `ConnectNamedPipe` cannot post a
  // completion the loop would have to harvest.
  let server = unsafe {
    CreateNamedPipeW(
      wide.as_ptr(),
      PIPE_ACCESS_DUPLEX,
      PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
      1,
      0,
      0,
      0,
      ptr::null(),
    )
  };
  assert_ne!(server, INVALID_HANDLE_VALUE, "create the named pipe");

  // The driver opens the client end; its empty inbound queue keeps the read
  // pending. The connection is already established when the open returns, so
  // `ConnectNamedPipe` finishes immediately with `ERROR_PIPE_CONNECTED`.
  let file = block_on(
    &driver,
    driver.file_open(vp(Path::new(&pipe_name)), OpenOpt::new().with_read(true)),
  )
  .expect("open the pipe client");
  // SAFETY: `server` is the pipe handle created above and the null overlay asks
  // for the synchronous form.
  let _ = unsafe { ConnectNamedPipe(server, ptr::null_mut()) };

  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  {
    let mut future = pin!(driver.file_read_at(&file, vec![0u8; 64], 0));
    assert!(
      future.as_mut().poll(&mut cx).is_pending(),
      "an empty pipe read must stay pending"
    );
  }
  block_on(&driver, driver.file_close(file))
    .expect("close the file while the overlapped read is orphaned");
  pump_until_idle(&driver);
  assert_eq!(
    driver.live_slot_cnt(),
    0,
    "the slot of the cancelled read must be released"
  );
  assert_eq!(
    driver.orphan_cnt(),
    0,
    "the overlapped cancellation must release its orphan"
  );

  // SAFETY: `server` is still the live pipe handle created above.
  let _ = unsafe { CloseHandle(server) };
}
