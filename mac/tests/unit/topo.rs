//! Thread-class and page-size assertions of the topology layer.
//!
//! The QoS reader, the pinned-class hint and the sysctl helper are private to
//! the crate, so the tests compile only through the `#[path]` include of
//! `src/topo.rs` and keep their private access.

use super::*;
use crate::tune::{QOS_USER_INTERACTIVE, QOS_UTILITY};

/// The sysctl answer and the cached buffer probe must name the same page.
#[test]
fn page_byte_matches_the_kernel() {
  let probed = probe_page_byte();
  let kernel = sysctl_u32(c"hw.pagesize").expect("hw.pagesize");
  assert_eq!(probed, kernel, "sysctl is the authoritative page size");
  let cached = u32::try_from(hio_buf::page_byte()).expect("page size fits u32");
  assert_eq!(probed, cached, "the cached probe must agree");
  assert!(probed >= tune::MIN_PAGE_BYTE, "a page is never below 4 KiB");
}

/// The real libpthread entry point must classify the calling thread.
#[test]
fn qos_entry_point_classifies_the_calling_thread() {
  apply_background_qos();
  assert_eq!(qos_self(), Some(QOS_UTILITY), "utility class applies");
  apply_event_loop_qos();
  assert_eq!(
    qos_self(),
    Some(QOS_USER_INTERACTIVE),
    "interactive class applies"
  );
  // The worker hook is the same call, so it has to land on utility too.
  background_worker_init();
  assert_eq!(qos_self(), Some(QOS_UTILITY), "worker hook applies utility");
}

/// A driver built after an efficiency-core pin must keep that class.
#[test]
fn event_loop_qos_respects_an_existing_pin() {
  PINNED_HINT.with(|hint| hint.set(Some((1, QOS_UTILITY))));
  apply_event_loop_qos();
  assert_eq!(
    qos_self(),
    Some(QOS_UTILITY),
    "driver construction must not undo a pinned efficiency class"
  );
  PINNED_HINT.with(|hint| hint.set(None));
}
