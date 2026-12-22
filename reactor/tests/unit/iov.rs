//! Iovec table storage-branch cases.

use std::slice;

use hio_trait::{IoSliceMutRaw, IoSliceRaw};

use crate::iov::{INLINE_IOV_CNT, IovMut, IovRaw};

/// Segment count that spills the table to the heap.
const WIDE: usize = INLINE_IOV_CNT + 4;
/// Live entries a short decomposition leaves in that spilled table.
const LIVE: usize = INLINE_IOV_CNT - 2;

fn raw_entry(data: &[u8], idx: usize) -> IoSliceRaw {
  IoSliceRaw {
    ptr: data[idx..].as_ptr(),
    len: idx + 1,
  }
}

fn mut_entry(data: &mut [u8], idx: usize) -> IoSliceMutRaw {
  IoSliceMutRaw {
    ptr: data[idx..].as_mut_ptr(),
    len: idx + 1,
  }
}

#[test]
fn raw_view_follows_heap_branch_for_short_write() {
  let data = [0u8; WIDE];
  let mut iov = IovRaw::new();
  let dst = iov.dst(WIDE);
  for (idx, slot) in dst[..LIVE].iter_mut().enumerate() {
    *slot = raw_entry(&data, idx);
  }
  let view = iov.view(LIVE);
  assert_eq!(view.len(), LIVE);
  for (idx, got) in view.iter().enumerate() {
    assert_eq!((got.ptr, got.len), (data[idx..].as_ptr(), idx + 1));
  }
}

#[test]
fn raw_view_follows_inline_branch_for_short_write() {
  let data = [0u8; WIDE];
  let mut iov = IovRaw::new();
  let dst = iov.dst(INLINE_IOV_CNT);
  for (idx, slot) in dst[..LIVE].iter_mut().enumerate() {
    *slot = raw_entry(&data, idx);
  }
  let view = iov.view(LIVE);
  assert_eq!(view.len(), LIVE);
  for (idx, got) in view.iter().enumerate() {
    assert_eq!((got.ptr, got.len), (data[idx..].as_ptr(), idx + 1));
  }
}

#[test]
fn mut_ptr_follows_heap_branch_for_short_write() {
  let mut data = [0u8; WIDE];
  let mut iov = IovMut::new();
  let dst = iov.dst(WIDE);
  for (idx, slot) in dst[..LIVE].iter_mut().enumerate() {
    *slot = mut_entry(&mut data, idx);
  }
  // SAFETY: `dst` initialized the first `LIVE` entries of the selected table.
  let got = unsafe { slice::from_raw_parts(iov.ptr(), LIVE) };
  for (idx, got) in got.iter().enumerate() {
    assert_eq!((got.ptr, got.len), (data[idx..].as_mut_ptr(), idx + 1));
  }
}
