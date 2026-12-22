#![cfg(all(target_os = "linux", feature = "watch"))]

//! Integration tests for the `inotify` event stream parser in `hio_linux_sys::watch`.
//!
//! The parser walks kernel event records, so every case feeds it one synthetic
//! record laid out exactly like the kernel reports it.

use hio_linux_sys::watch::LinuxDirWatch;
use hio_trait::PathView;

/// A removal the kernel performs itself closes the watch instead of leaving it
/// registered on a descriptor number it may reuse.
#[test]
fn kernel_ignored_watch_reports_closed() {
  use std::{env, fs, os::unix::ffi::OsStrExt, process, thread, time::Duration};

  use hio_trait::WatchFilter;

  let dir = env::temp_dir().join(format!("hio-watch-ignore-{}", process::id()));
  let _ = fs::remove_dir_all(&dir);
  fs::create_dir_all(&dir).expect("create watched directory");
  let byte_li = dir.as_os_str().as_bytes().to_vec();
  let watch =
    LinuxDirWatch::open(PathView::new(&byte_li), WatchFilter::ALL).expect("register the watch");
  assert!(!watch.is_closed(), "a fresh watch is live");
  // Removing the tree makes the kernel drop the watch and report `IN_IGNORED`.
  fs::remove_dir_all(&dir).expect("remove watched directory");
  let mut out_li = Vec::new();
  let mut closed = false;
  for _ in 0..100 {
    // A closed handle reports `EBADF`; a live one returns zero or more events.
    if watch.drain_event_li(&mut out_li).is_err() {
      closed = true;
      break;
    }
    if watch.is_closed() {
      closed = true;
      break;
    }
    thread::sleep(Duration::from_millis(5));
  }
  assert!(closed, "the kernel-ignored watch must report closed");
  assert!(
    watch.drain_event_li(&mut out_li).is_err(),
    "a dead watch must keep failing instead of spinning on an empty queue"
  );
}
