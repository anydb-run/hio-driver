//! In-crate assertion of the operation pool.
//!
//! `OpPool` and `OpCell` are crate-private, so the stable-address contract of
//! a lent cell is pinned from inside the crate.

use std::{cell::RefCell, rc::Rc};

use super::*;

thread_local! {
  /// Pool the tests lend cells from.
  static POOL: Rc<RefCell<OpPool<u64>>> = Rc::new(RefCell::new(OpPool::new()));
}

#[test]
fn a_chunk_lends_all_of_its_cells() {
  let mut pool = OpPool::<u64>::new();
  let mut addr_li = Vec::with_capacity(CELL_PER_CHUNK);
  for _ in 0..CELL_PER_CHUNK {
    let (idx, slot) = pool.take();
    // SAFETY: `take` lends an uninitialized cell of `u64`, written once here
    // and read by the matching `give`.
    unsafe { slot.as_ptr().write(idx as u64) };
    addr_li.push(slot.as_ptr() as usize);
  }
  assert_eq!(
    pool.chunk_li.len(),
    1,
    "one chunk covers CELL_PER_CHUNK cells"
  );

  let (idx, slot) = pool.take();
  // SAFETY: as above; this cell belongs to the second chunk.
  unsafe { slot.as_ptr().write(idx as u64) };
  assert_eq!(pool.chunk_li.len(), 2, "exhausting a chunk grows the pool");
  assert_eq!(idx as usize, CELL_PER_CHUNK);

  for idx in 0..CELL_PER_CHUNK as u32 {
    assert_eq!(pool.give(idx), idx as u64);
  }
  for _ in 0..CELL_PER_CHUNK {
    let (idx, slot) = pool.take();
    assert!(
      addr_li.contains(&(slot.as_ptr() as usize)),
      "a returned cell keeps its stable address"
    );
    pool.give(idx);
  }
  assert_eq!(
    pool.chunk_li.len(),
    2,
    "returned cells reuse the existing chunks"
  );
}

#[test]
fn cells_are_reused_at_a_stable_address() {
  let addr = {
    let guard = OpPool::lend(&POOL, 7u64);
    assert_eq!(guard.get(), &7);
    guard.ptr()
  };
  // The released cell is the first one handed out again, at the same address.
  let guard = OpPool::lend(&POOL, 9u64);
  assert_eq!(guard.ptr(), addr, "a released cell is lent out again");
  assert_eq!(guard.get(), &9, "the released cell holds the new value");
}
