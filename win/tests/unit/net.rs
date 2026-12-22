use std::io;

use hio_trait::IoError;
#[cfg(feature = "udp")]
use windows_sys::Win32::Networking::WinSock::{WSAEINVAL, WSAENOPROTOOPT, WSAEOPNOTSUPP};
use windows_sys::Win32::{
  Foundation::{
    ERROR_CANCELLED, ERROR_CONNECTION_ABORTED, ERROR_CONNECTION_COUNT_LIMIT,
    ERROR_CONNECTION_REFUSED, ERROR_GRACEFUL_DISCONNECT, ERROR_HOST_UNREACHABLE,
    ERROR_INVALID_HANDLE, ERROR_NETNAME_DELETED, ERROR_NETWORK_UNREACHABLE,
    ERROR_OPERATION_ABORTED, ERROR_PORT_UNREACHABLE, ERROR_SEM_TIMEOUT,
  },
  Networking::WinSock::{
    WSAECONNABORTED, WSAECONNREFUSED, WSAECONNRESET, WSAEHOSTUNREACH, WSAENETUNREACH, WSAETIMEDOUT,
  },
};

#[cfg(feature = "udp")]
use super::ext_unsupported_err;
use super::normalize_sock_err;

/// Every Win32 completion code the driver remaps, beside the Winsock code it
/// must become and the kind that code reports.
const MAPPED_LI: [(u32, i32, io::ErrorKind); 9] = [
  (
    ERROR_CONNECTION_REFUSED,
    WSAECONNREFUSED,
    io::ErrorKind::ConnectionRefused,
  ),
  (
    ERROR_CONNECTION_COUNT_LIMIT,
    WSAECONNREFUSED,
    io::ErrorKind::ConnectionRefused,
  ),
  (
    ERROR_NETNAME_DELETED,
    WSAECONNRESET,
    io::ErrorKind::ConnectionReset,
  ),
  (
    ERROR_PORT_UNREACHABLE,
    WSAECONNRESET,
    io::ErrorKind::ConnectionReset,
  ),
  (
    ERROR_GRACEFUL_DISCONNECT,
    WSAECONNRESET,
    io::ErrorKind::ConnectionReset,
  ),
  (
    ERROR_CONNECTION_ABORTED,
    WSAECONNABORTED,
    io::ErrorKind::ConnectionAborted,
  ),
  (
    ERROR_HOST_UNREACHABLE,
    WSAEHOSTUNREACH,
    io::ErrorKind::HostUnreachable,
  ),
  (
    ERROR_NETWORK_UNREACHABLE,
    WSAENETUNREACH,
    io::ErrorKind::NetworkUnreachable,
  ),
  (ERROR_SEM_TIMEOUT, WSAETIMEDOUT, io::ErrorKind::TimedOut),
];

#[test]
fn normalize_maps_win32_code() {
  for (win32, winsock, kind) in MAPPED_LI {
    let err = normalize_sock_err(IoError::from(io::Error::from_raw_os_error(win32 as i32)));
    assert_eq!(err.raw_os_error(), Some(winsock));
    assert_eq!(err.kind(), kind);
  }
}

#[test]
fn normalize_keeps_unmapped_code() {
  let err = normalize_sock_err(IoError::from(io::Error::from_raw_os_error(
    ERROR_INVALID_HANDLE as i32,
  )));
  assert_eq!(err.raw_os_error(), Some(ERROR_INVALID_HANDLE as i32));
}

/// A cancelled operation means the socket or handle went away, so it becomes
/// the portable closed-handle error instead of the timeout std derives from
/// 995.
#[test]
fn normalize_maps_cancelled_completion_to_closed() {
  for code in [ERROR_OPERATION_ABORTED, ERROR_CANCELLED] {
    let err = normalize_sock_err(IoError::from(io::Error::from_raw_os_error(code as i32)));
    assert_eq!(err, IoError::closed(), "code {code} names a dead handle");
    assert_ne!(
      err.kind(),
      io::ErrorKind::TimedOut,
      "code {code} is a cancellation, not a timeout"
    );
    assert_ne!(err.kind(), io::ErrorKind::ConnectionAborted);
  }
}

/// A peer abort keeps its own class: only a dead local handle becomes closed.
#[test]
fn normalize_keeps_peer_abort_distinct() {
  let err = normalize_sock_err(IoError::from(io::Error::from_raw_os_error(
    ERROR_CONNECTION_ABORTED as i32,
  )));
  assert_eq!(err.kind(), io::ErrorKind::ConnectionAborted);
  assert_ne!(err, IoError::closed());
}

/// Only a provider that lacks the extension folds into "no entry point"; any
/// other query failure must reach the caller instead of silently degrading.
#[cfg(feature = "udp")]
#[test]
fn ext_unsupported_only_folds_missing_provider() {
  for code in [WSAEINVAL, WSAENOPROTOOPT, WSAEOPNOTSUPP] {
    let err = IoError::from(io::Error::from_raw_os_error(code));
    assert!(
      ext_unsupported_err(&err),
      "code {code} names a missing extension"
    );
  }
  for code in [WSAECONNRESET, ERROR_INVALID_HANDLE as i32, 0] {
    let err = IoError::from(io::Error::from_raw_os_error(code));
    assert!(!ext_unsupported_err(&err), "code {code} is a real failure");
  }
}
