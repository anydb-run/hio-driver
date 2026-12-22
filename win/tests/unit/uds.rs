use std::{
  ffi::OsString,
  io,
  mem::size_of,
  os::windows::ffi::OsStringExt,
  path::{Path, PathBuf},
};

use hio_trait::PathView;
use windows_sys::Win32::Networking::WinSock::{AF_UNIX, SOCKADDR_UN};

use super::{SUN_PATH_LEN, SUN_PATH_OFF, UnixAddr, empty_unix_addr};

/// Borrows `path` as the WTF-8 view the encoder accepts.
fn view(path: &Path) -> PathView<'_> {
  PathView::new(path.as_os_str().as_encoded_bytes())
}

#[test]
fn unix_addr_encodes_utf8_path() {
  let path = Path::new(r"C:\tmp\hio.sock");
  let sa = UnixAddr::from_path(view(path)).expect("encode a valid path");
  let name = path.to_str().expect("the test path is utf-8").as_bytes();
  assert_eq!(sa.addr.sun_family, AF_UNIX);
  assert_eq!(sa.len, (SUN_PATH_OFF + name.len() + 1) as i32);
  let got: Vec<u8> = sa.addr.sun_path[..name.len()]
    .iter()
    .map(|&byte| byte as u8)
    .collect();
  assert_eq!(got, name, "the encoded name must match the path");
  assert_eq!(
    sa.addr.sun_path[name.len()],
    0,
    "the encoded name must be NUL-terminated"
  );
}

#[test]
fn unix_addr_rejects_unencodable_path() {
  let case_li = [
    (Path::new(""), "empty"),
    (Path::new("\0abstract"), "leading NUL"),
    (Path::new("bad\0path"), "interior NUL"),
  ];
  for (path, case) in case_li {
    let err = UnixAddr::from_path(view(path))
      .err()
      .expect("an unencodable path was encoded");
    assert_eq!(err.kind(), io::ErrorKind::InvalidInput, "{case}");
  }
}

#[test]
fn unix_addr_rejects_non_utf8_path() {
  // A lone surrogate has no UTF-8 representation, so `to_str` refuses it.
  let path = PathBuf::from(OsString::from_wide(&[0xD800]));
  let err = UnixAddr::from_path(view(&path))
    .err()
    .expect("a non-utf8 path was encoded");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
}

#[test]
fn unix_addr_path_length_boundary() {
  // The terminator needs one spare byte, so the longest name fills the field
  // exactly while one more byte is rejected.
  let max = "s".repeat(SUN_PATH_LEN - 1);
  let sa = UnixAddr::from_path(view(Path::new(&max))).expect("encode the longest path");
  assert_eq!(sa.len as usize, size_of::<SOCKADDR_UN>());
  let too_long = "s".repeat(SUN_PATH_LEN);
  let err = UnixAddr::from_path(view(Path::new(&too_long)))
    .err()
    .expect("an oversized path was encoded");
  assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
}

#[test]
fn empty_addr_is_three_byte() {
  let (addr, len) = empty_unix_addr();
  assert_eq!(addr.sun_family, AF_UNIX);
  assert_eq!(len, 3, "the empty address is the family word plus one NUL");
  assert!(
    addr.sun_path.iter().all(|&byte| byte == 0),
    "the empty address must carry no name"
  );
}
