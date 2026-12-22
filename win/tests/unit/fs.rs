use std::{
  future::Future,
  io,
  pin::pin,
  task::{Context, Poll, Waker},
};

use hio_trait::{DriverCfg, IoError, OpenOpt, PathView};

use super::*;
use crate::{iocp::WinDriver, path::path_view_to_wide};

/// Encodes raw path bytes and returns the units, terminator included.
fn encode(bytes: &[u8]) -> Vec<u16> {
  let wide = path_view_to_wide(PathView::new(bytes)).expect("the bytes encode");
  wide[..].to_vec()
}

/// A tick count is converted by offsetting the epoch first and scaling after,
/// so an off-by-one-unit offset would move the result by a whole second.
#[test]
fn tick_conversion_offsets_the_unix_epoch() {
  assert_eq!(tick_to_ns(UNIX_EPOCH_TICK), 0);
  assert_eq!(tick_to_ns(UNIX_EPOCH_TICK + 10_000_000), 1_000_000_000);
  // 1601 lies below the signed 64-bit nanosecond range, so a tick count that
  // far back saturates instead of wrapping into a positive timestamp.
  let before_epoch = -i128::from(UNIX_EPOCH_TICK) * NS_PER_TICK;
  assert_eq!(before_epoch, -11_644_473_600_000_000_000);
  assert_eq!(tick_to_ns(0), i64::MIN);
}

/// Access, creation disposition and flags must match the documented mapping.
#[test]
fn open_opt_maps_to_create_param() {
  let overlapped = FILE_ATTRIBUTE_NORMAL | FILE_FLAG_OVERLAPPED;

  let read = open_param(OpenOpt::new().with_read(true)).expect("a read open is valid");
  assert_eq!(read.access, GENERIC_READ);
  assert_eq!(read.disposition, OPEN_EXISTING);
  assert_eq!(read.file_attr, overlapped);

  let create = open_param(OpenOpt::new().with_write(true).with_create(true))
    .expect("a creating write open is valid");
  assert_eq!(create.access, GENERIC_WRITE);
  assert_eq!(create.disposition, OPEN_ALWAYS);

  let fresh = open_param(OpenOpt::new().with_write(true).with_create_new(true))
    .expect("an exclusive create is valid");
  assert_eq!(fresh.disposition, CREATE_NEW);

  let direct = open_param(OpenOpt::new().with_read(true).with_direct(true))
    .expect("a direct read open is valid");
  assert_eq!(direct.file_attr, overlapped | FILE_FLAG_NO_BUFFERING);

  assert!(
    open_param(OpenOpt::new()).is_err(),
    "an open without access must fail"
  );
  assert!(
    open_param(OpenOpt::new().with_create(true)).is_err(),
    "a create without write access must fail"
  );
  assert!(
    open_param(OpenOpt::new().with_append(true).with_truncate(true)).is_err(),
    "an append handle must not truncate an existing file"
  );
}

/// The encoding appends one terminator and refuses an interior NUL unit.
#[test]
fn path_encoding_terminates_and_rejects_interior_nul() {
  let expected: Vec<u16> = "dir\\file.txt".encode_utf16().chain([0]).collect();
  assert_eq!(encode(b"dir\\file.txt"), expected);

  assert!(
    path_view_to_wide(PathView::new(b"a\0b")).is_err(),
    "an interior NUL unit must be rejected"
  );
}

/// A lone surrogate and a supplementary code point keep their exact units.
#[test]
fn path_encoding_preserves_wtf8_surrogates() {
  // U+D800 is not a scalar value, but WTF-8 stores it as `ED A0 80` and the
  // encoder must hand that unit to the kernel instead of replacing it.
  assert_eq!(encode(&[0xED, 0xA0, 0x80]), [0xD800, 0]);
  // U+1F600 (😀) needs a surrogate pair in UTF-16.
  assert_eq!(encode(&[0xF0, 0x9F, 0x98, 0x80]), [0xD83D, 0xDE00, 0]);
}

/// The `0xE1` lead byte covers U+1000..U+17FF and is never overlong.
#[test]
fn path_encoding_decodes_the_e1_range() {
  assert_eq!(encode(&[0xE1, 0x80, 0x80]), [0x1000, 0]);
  assert_eq!(encode(&[0xE1, 0x82, 0xA0]), [0x10A0, 0]);
  assert_eq!(encode(&[0xE1, 0x9F, 0xBF]), [0x17FF, 0]);
  assert_eq!(encode(&[0xE2, 0x82, 0xAC]), [0x20AC, 0]);
}

/// A byte without the `0b10xxxxxx` prefix cannot continue a sequence.
#[test]
fn path_encoding_rejects_invalid_continuation() {
  // `0xC2` promises one continuation byte, but `0x41` is ASCII: the lead
  // becomes U+FFFD and the trailing byte resynchronizes instead of decoding
  // into a silent U+0081.
  assert_eq!(encode(&[0xC2, 0x41]), [0xFFFD, 0x0041, 0]);
  assert_eq!(encode(&[0xE1, 0x41, 0x41]), [0xFFFD, 0x0041, 0x0041, 0]);
}

/// An overlong three-byte sequence decodes below the shortest form.
#[test]
fn path_encoding_rejects_overlong_three_byte() {
  // `0xE0 0x80 0x80` spells U+0000 in three bytes; each byte must fall back
  // to U+FFFD instead of yielding a terminator mid-path.
  assert_eq!(encode(&[0xE0, 0x80, 0x80]), [0xFFFD, 0xFFFD, 0xFFFD, 0]);
}

/// An overlong four-byte sequence decodes below U+10000.
#[test]
fn path_encoding_rejects_overlong_four_byte() {
  assert_eq!(
    encode(&[0xF0, 0x80, 0x80, 0x80]),
    [0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0]
  );
}

/// A four-byte lead above U+10FFFF has no valid code point.
#[test]
fn path_encoding_rejects_out_of_range_four_byte() {
  for lead in 0xF5..=0xF7u8 {
    assert_eq!(
      encode(&[lead, 0xBF, 0xBF, 0xBF]),
      [0xFFFD, 0xFFFD, 0xFFFD, 0xFFFD, 0],
      "lead {lead:#04X} must decode as U+FFFD"
    );
  }
}

/// Error the injected ring build reports.
fn unsupported_build() -> IoError {
  IoError::from(io::Error::new(
    io::ErrorKind::Unsupported,
    "injected ring build failure",
  ))
}

/// Polls a future that the injected failure must complete at once.
fn poll_ready<F: Future>(future: F) -> F::Output {
  let mut future = pin!(future);
  let mut cx = Context::from_waker(Waker::noop());
  match future.as_mut().poll(&mut cx) {
    Poll::Ready(out) => out,
    Poll::Pending => panic!("the injected build error must complete the future"),
  }
}

/// A ring build error is the result of the request and is never retried on the
/// completion port, so exactly one slot is allocated and released.
#[test]
fn ring_build_error_is_returned_without_retry() {
  let driver = WinDriver::new(&DriverCfg::new())
    .expect("create the Windows driver")
    .0;
  // The injected failure returns before the ring resolves the references.
  let fixed = FixedIoRef {
    file_idx: 0,
    buf_idx: 0,
    buf_off: 0,
  };

  driver.inner().borrow_mut().ring_build_err = Some(unsupported_build());
  let before = driver.inner().borrow().alloc_slot_cnt;
  // SAFETY: the build fails before any reference reaches the kernel.
  let res = poll_ready(unsafe { driver.ioring_read_fixed(fixed, 8, 0) });
  assert_eq!(
    res
      .expect_err("a ring build error must reach the caller")
      .kind(),
    io::ErrorKind::Unsupported
  );
  assert_eq!(
    driver.inner().borrow().alloc_slot_cnt - before,
    1,
    "the failed build must allocate exactly one slot"
  );

  driver.inner().borrow_mut().ring_build_err = Some(unsupported_build());
  let before = driver.inner().borrow().alloc_slot_cnt;
  // SAFETY: the build fails before any reference reaches the kernel.
  let res = poll_ready(unsafe { driver.ioring_write_fixed(fixed, 8, 0) });
  assert_eq!(
    res
      .expect_err("a ring build error must reach the caller")
      .kind(),
    io::ErrorKind::Unsupported
  );
  assert_eq!(
    driver.inner().borrow().alloc_slot_cnt - before,
    1,
    "the failed build must allocate exactly one slot"
  );
}
