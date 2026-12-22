//! In-crate assertion of the UTF-16LE path decoder.
//!
//! `name_of_wide` is private, so the UTF-16LE byte blocks are fed to it
//! directly, including a slice whose start is not two-byte aligned.

use super::*;

/// A slice starting one byte into a buffer must decode the same as an aligned
/// one instead of shifting every unit by a byte.
#[test]
fn odd_aligned_slice_decodes_in_place() {
  let raw = [0xFFu8, b'a', 0, b'b', 0, b'c', 0];
  assert_eq!(name_of_wide(&raw[1..]).as_bytes(), b"abc");
}

/// An aligned slice decodes every two-byte unit.
#[test]
fn even_aligned_slice_decodes() {
  let raw = [b'a', 0, b'b', 0];
  assert_eq!(name_of_wide(&raw).as_bytes(), b"ab");
}

/// A trailing odd byte is not a complete unit and is dropped.
#[test]
fn trailing_odd_byte_is_dropped() {
  let raw = [b'a', 0, b'b'];
  assert_eq!(name_of_wide(&raw).as_bytes(), b"a");
}

/// A surrogate pair combines into one four-byte WTF-8 sequence.
#[test]
fn surrogate_pair_encodes_as_four_bytes() {
  let raw = [0x3D, 0xD8, 0x00, 0xDE];
  assert_eq!(name_of_wide(&raw).as_bytes(), [0xF0, 0x9F, 0x98, 0x80]);
}

/// An unpaired high surrogate survives as a three-byte WTF-8 sequence.
#[test]
fn unpaired_high_surrogate_is_preserved() {
  let raw = [0x00, 0xD8];
  assert_eq!(name_of_wide(&raw).as_bytes(), [0xED, 0xA0, 0x80]);
}
