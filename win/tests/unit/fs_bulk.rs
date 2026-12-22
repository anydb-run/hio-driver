//! In-crate assertion of the bulk directory batch parser.
//!
//! `parse_batch` is private, so the short trailing record is fed to it as a
//! synthetic kernel batch.

use core::mem::{offset_of, size_of};

use windows_sys::Win32::Storage::FileSystem::FILE_ID_BOTH_DIR_INFO;

use super::*;

/// Builds one synthetic batch with a single `a` entry carrying `file_id`.
fn batch_of_file_id(file_id: i64) -> Vec<u8> {
  let name_byte = size_of::<u16>();
  let mut buf = vec![0u8; FIXED_INFO_SIZE + name_byte];
  let length_off = offset_of!(FILE_ID_BOTH_DIR_INFO, FileNameLength);
  buf[length_off..length_off + size_of::<u32>()].copy_from_slice(&(name_byte as u32).to_le_bytes());
  let id_off = offset_of!(FILE_ID_BOTH_DIR_INFO, FileId);
  buf[id_off..id_off + size_of::<i64>()].copy_from_slice(&file_id.to_le_bytes());
  buf[FIXED_INFO_SIZE..].copy_from_slice(&u16::from(b'a').to_le_bytes());
  buf
}

/// A last batch entry ends right after its one-unit name, at 106 bytes, so
/// parsing must not require the struct's 112-byte tail padding.
#[test]
fn parse_batch_one_unit_name_without_tail_padding() {
  let name_byte = size_of::<u16>();
  let mut buf = vec![0u8; FIXED_INFO_SIZE + name_byte];
  let length_off = offset_of!(FILE_ID_BOTH_DIR_INFO, FileNameLength);
  buf[length_off..length_off + size_of::<u32>()].copy_from_slice(&(name_byte as u32).to_le_bytes());
  buf[FIXED_INFO_SIZE..].copy_from_slice(&u16::from(b'a').to_le_bytes());

  let mut out_li = Vec::new();
  let mut map = entry_of;
  parse_batch(&buf, &mut out_li, &mut map).expect("a 106-byte last entry must parse");
  assert_eq!(out_li.len(), 1, "the single entry is collected");
  assert_eq!(out_li[0].name.as_bytes(), b"a", "the name decodes");
}

/// `FileId` is a 64-bit reference number, so its sign bit is part of the id
/// rather than an error to clamp away.
#[test]
fn parse_batch_file_id_keeps_top_bit() {
  let buf = batch_of_file_id(i64::MIN);
  let mut out_li = Vec::new();
  let mut map = entry_of;
  parse_batch(&buf, &mut out_li, &mut map).expect("a batch with one entry parses");
  assert_eq!(
    out_li[0].ino,
    1u64 << 63,
    "the high bit survives as the top bit"
  );
}

/// A negative bit pattern must be reinterpreted, not clamped or sign-extended.
#[test]
fn parse_batch_file_id_keeps_low_bits_of_negative_pattern() {
  let buf = batch_of_file_id(-2);
  let mut out_li = Vec::new();
  let mut map = entry_of;
  parse_batch(&buf, &mut out_li, &mut map).expect("a batch with one entry parses");
  assert_eq!(out_li[0].ino, u64::MAX - 1, "every bit is preserved");
}
