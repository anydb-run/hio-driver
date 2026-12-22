//! Unit tests of volume magic-number widening and case-fold gating.

use super::*;

/// Bit 31 of a magic must survive as the low 32 bits when widened.
#[test]
fn negative_i32_magic_keeps_bit_pattern() {
  for magic in [0xF2F5_2010u32, 0xFF53_4D42, 0x9123_683E] {
    assert_eq!((magic as i32).magic_u64(), u64::from(magic));
  }
}

/// Only ext4 and f2fs are probed for `FS_CASEFOLD_FL`.
#[test]
fn casefold_magic_recognizes_only_ext4_and_f2fs() {
  assert!(casefold_magic(0xF2F5_2010));
  assert!(!casefold_magic(0x2011_BAB0));
}

/// The libc constant widens to the same value on every ABI.
#[test]
fn f2fs_magic_widens_without_sign_extension() {
  assert_eq!(F2FS_SUPER_MAGIC.magic_u64(), 0xF2F5_2010);
}
