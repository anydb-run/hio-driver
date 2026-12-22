//! Arithmetic and fallback rules of the pure tuning helpers.
//!
//! Every helper here is `pub(crate)`, so the tests compile only through the
//! `#[path]` include of `src/tune.rs` and keep their private access.

use super::*;

/// Timer-wheel tick the conservative profile installs.
const DEFAULT_TIMER_TICK_NS: u64 = 1_000_000;

#[test]
fn wait_timeout_rounds_up_to_a_whole_tick() {
  let tick = DEFAULT_TIMER_TICK_NS;
  assert_eq!(
    wait_timeout(Duration::from_micros(1), tick),
    Duration::from_millis(1)
  );
  assert_eq!(
    wait_timeout(Duration::from_micros(1_500), tick),
    Duration::from_millis(2)
  );
  assert_eq!(
    wait_timeout(Duration::from_millis(2), tick),
    Duration::from_millis(2)
  );
}

#[test]
fn wait_timeout_preserves_zero_and_unbounded() {
  assert!(wait_timeout(Duration::ZERO, 1_000_000).is_zero());
  assert_eq!(
    wait_timeout(Duration::MAX, 1_000_000),
    Duration::MAX,
    "a saturated rounding must stay unbounded"
  );
  assert_eq!(
    wait_timeout(Duration::from_micros(250), 0),
    Duration::from_micros(250),
    "a zero tick disables the floor"
  );
}

#[test]
fn align_span_covers_the_requested_range() {
  assert_eq!(align_span(0, 1, 16_384), Some((0, 16_384)));
  assert_eq!(align_span(4096, 4096, 16_384), Some((0, 16_384)));
  assert_eq!(align_span(16_384, 0, 16_384), Some((16_384, 0)));
  assert_eq!(align_span(5, 7, 0), Some((5, 7)));
}

#[test]
fn align_span_rejects_an_unrepresentable_end() {
  assert_eq!(align_span(u64::MAX - 1, 8, 4096), None);
}

#[test]
fn align_span_keeps_a_request_near_max_off_representable() {
  // The request fits the bound, but rounding its end would cross it; keeping
  // the original span lets `file_alloc` accept a range that really fits.
  assert_eq!(align_span(MAX_OFF - 100, 100, 4096), None);
  // `2^63` is page aligned, so `MAX_OFF - 8191` is a whole page and its
  // rounded end stays below the bound.
  let off = MAX_OFF - 8_191;
  assert_eq!(align_span(off, 1, 4096), Some((off, 4096)));
  // An end already past the bound keeps the original span for the range
  // check that reports `EINVAL`.
  assert_eq!(align_span(MAX_OFF, 2, 4096), None);
}

#[test]
fn page_byte_falls_back_below_the_minimum() {
  assert_eq!(page_byte_from(Some(16_384), 4096), 16_384);
  assert_eq!(page_byte_from(Some(1024), 16_384), 16_384);
  assert_eq!(page_byte_from(None, 1024), MIN_PAGE_BYTE);
}

#[test]
fn env_flag_accepts_every_non_zero_value() {
  let os = OsStr::new;
  assert!(env_flag_os(Some(os("1"))));
  assert!(env_flag_os(Some(os("true"))));
  assert!(!env_flag_os(Some(os("0"))));
  assert!(!env_flag_os(Some(os(""))));
  assert!(!env_flag_os(None));
}
