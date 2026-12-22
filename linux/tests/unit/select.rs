#[cfg(all(feature = "uring", feature = "poll"))]
use std::io;
use std::os::unix::ffi::OsStrExt;

use hio_trait::ErrorKind;

use super::*;

/// A cached `io_uring` success that is refused later is answered by the
/// readiness loop, and the cache flips so the next driver skips the setup.
#[cfg(all(feature = "uring", feature = "poll"))]
#[test]
fn a_refused_capability_flips_the_cached_uring_answer() {
  let cache = UringCache::new();
  cache.set(UringState::Available);
  let mut uring_try_cnt = 0usize;
  let mut poll_cnt = 0usize;
  let backend = pick_dual(
    &cache,
    || {
      uring_try_cnt += 1;
      // The kernel refused every setup tier: a capability answer, not a
      // shortage.
      Err(IoError::from(io::Error::from_raw_os_error(EINVAL)))
    },
    || {
      poll_cnt += 1;
      Ok("epoll")
    },
  );
  assert_eq!(backend, Ok("epoll"));
  assert_eq!(uring_try_cnt, 1, "the cached success is still retried once");
  assert_eq!(
    cache.get(),
    UringState::Unavailable,
    "the refusal is cached"
  );
  // The second choice must not touch the ring factory at all.
  let backend = pick_dual(
    &cache,
    || -> IoResult<&str> { panic!("an unavailable cache must skip the ring") },
    || {
      poll_cnt += 1;
      Ok("epoll")
    },
  );
  assert_eq!(backend, Ok("epoll"));
  assert_eq!(poll_cnt, 2);
}

/// A resource shortage is not a capability answer, so it falls back without
/// rewriting a cached success.
#[cfg(all(feature = "uring", feature = "poll"))]
#[test]
fn a_transient_shortage_keeps_the_cached_answer() {
  let cache = UringCache::new();
  cache.set(UringState::Available);
  let backend = pick_dual(
    &cache,
    || Err(IoError::from(io::Error::from_raw_os_error(EMFILE))),
    || Ok("epoll"),
  );
  assert_eq!(backend, Ok("epoll"));
  assert_eq!(cache.get(), UringState::Available);
}

/// An unset override leaves the decision to the one-time kernel probe.
#[test]
fn an_absent_override_stays_automatic() {
  assert_eq!(backend_from_env(None), Ok(LinuxBackend::Auto));
}

/// Every accepted spelling resolves to its backend.
#[test]
fn the_override_names_one_backend() {
  assert_eq!(
    backend_from_env(Some(OsStr::new("epoll"))),
    Ok(LinuxBackend::Epoll)
  );
  assert_eq!(
    backend_from_env(Some(OsStr::new("poll"))),
    Ok(LinuxBackend::Epoll)
  );
  assert_eq!(
    backend_from_env(Some(OsStr::new("uring"))),
    Ok(LinuxBackend::IoUring)
  );
  assert_eq!(
    backend_from_env(Some(OsStr::new("io_uring"))),
    Ok(LinuxBackend::IoUring)
  );
}

/// `auto` and the empty string both keep the automatic probe.
#[test]
fn an_auto_or_empty_override_stays_automatic() {
  assert_eq!(
    backend_from_env(Some(OsStr::new("auto"))),
    Ok(LinuxBackend::Auto)
  );
  assert_eq!(
    backend_from_env(Some(OsStr::new(""))),
    Ok(LinuxBackend::Auto)
  );
}

/// A value outside the accepted set is a configuration error.
#[test]
fn an_unknown_override_is_rejected() {
  let err = backend_from_env(Some(OsStr::new("chaos"))).expect_err("an unknown value is rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

/// A value the platform cannot decode as UTF-8 is a configuration error,
/// not an unset variable.
#[test]
fn a_non_utf8_override_is_rejected() {
  let err = backend_from_env(Some(OsStr::from_bytes(b"\xff\xfe")))
    .expect_err("a non-UTF-8 value is rejected");
  assert_eq!(err.kind(), ErrorKind::InvalidInput);
}
