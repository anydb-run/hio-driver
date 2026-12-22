//! Sticky state of the cached `UDP_SEGMENT` probe.

use super::*;

/// The stuck state is only reachable when the kernel accepts the probe and
/// refuses the reset, so the test installs it directly and proves the answer
/// never falls back to a domain maximum or re-probes with the descriptor.
#[test]
fn stuck_probe_seg_is_sticky() {
  let aux = UdpAux::new();
  aux.gso_state.set(GSO_STUCK);
  for _ in 0..3 {
    // A negative descriptor proves the stuck branch answers without a probe.
    assert_eq!(aux.gso_max_seg(-1, Domain::V4), GSO_PROBE_SEG as u16);
  }
  assert!(aux.gso_disabled());
  assert_eq!(aux.gso_state(), GSO_STUCK);
}
