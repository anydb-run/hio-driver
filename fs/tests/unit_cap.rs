//! Boundary coverage of the vector-capacity guard used by `read_to_end`.

use hio_fs::{__READ_CHUNK as READ_CHUNK, __VEC_MAX as VEC_MAX, __cap_after_check as cap_after};
use hio_trait::ErrorKind;

#[test]
fn cap_after_grows_from_zero() {
  assert_eq!(cap_after(0).expect("first chunk fits"), READ_CHUNK);
}

#[test]
fn cap_after_accepts_exactly_vec_max() {
  let len = VEC_MAX - READ_CHUNK;
  assert_eq!(cap_after(len).expect("last chunk fits"), VEC_MAX);
}

#[test]
fn cap_after_rejects_one_past_vec_max() {
  for len in [VEC_MAX - READ_CHUNK + 1, VEC_MAX, usize::MAX] {
    let err = cap_after(len).expect_err("past the vector limit");
    assert_eq!(err.kind(), ErrorKind::InvalidData, "len {len}");
  }
}
