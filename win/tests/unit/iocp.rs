//! Private-table assertions of the completion-port loop.
//!
//! `OrphanTable` and `PageAddrTable` never leave the loop, so these tests read
//! them from inside the crate instead of through the public API.

use std::any::Any;

use hio_slab::SlotKey;

use super::*;

/// Wraps `tag` in the opaque payload the orphan table stores.
fn payload(tag: u32) -> Box<dyn Any> {
  Box::new(tag)
}

/// Takes the tag back out of a payload an orphan entry returned.
fn payload_tag(payload: Box<dyn Any>) -> u32 {
  *payload
    .downcast::<u32>()
    .expect("the orphan table returns the payload it was given")
}

/// Base address the page tests bind to page index `idx`.
fn page_base(idx: usize) -> usize {
  0x1000 + idx * 0x1000
}

#[test]
fn orphan_insert_remove_and_stale_generation() {
  let mut table = OrphanTable::new();
  assert!(table.is_empty());
  table.insert(SlotKey::new(5, 1), payload(50));
  table.insert(SlotKey::new(2, 1), payload(20));
  table.insert(SlotKey::new(9, 1), payload(90));
  assert_eq!(table.len(), 3);
  assert_eq!(payload_tag(table.remove(SlotKey::new(5, 1)).unwrap()), 50);
  assert_eq!(table.len(), 2);
  assert!(
    table.remove(SlotKey::new(7, 1)).is_none(),
    "an absent slot names no entry"
  );
  assert!(
    table.remove(SlotKey::new(2, 2)).is_none(),
    "a stale generation names no entry"
  );
  assert_eq!(payload_tag(table.remove(SlotKey::new(2, 1)).unwrap()), 20);
  assert_eq!(payload_tag(table.remove(SlotKey::new(9, 1)).unwrap()), 90);
  assert!(table.is_empty());
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "duplicate active orphan slot key")]
fn orphan_insert_same_key_breaks_invariant() {
  let mut table = OrphanTable::new();
  table.insert(SlotKey::new(3, 1), payload(1));
  table.insert(SlotKey::new(3, 1), payload(2));
}

#[test]
fn orphan_reuses_idx_after_remove() {
  let mut table = OrphanTable::new();
  table.insert(SlotKey::new(4, 1), payload(1));
  assert_eq!(payload_tag(table.remove(SlotKey::new(4, 1)).unwrap()), 1);
  table.insert(SlotKey::new(4, 2), payload(2));
  assert_eq!(table.len(), 1);
  assert!(
    table.remove(SlotKey::new(4, 1)).is_none(),
    "the generation keeps the replaced entry unreachable"
  );
  assert_eq!(
    table.len(),
    1,
    "a stale generation leaves the live entry in place"
  );
  assert_eq!(payload_tag(table.remove(SlotKey::new(4, 2)).unwrap()), 2);
}

#[test]
fn orphan_trim_releases_empty_allocation() {
  let mut table = OrphanTable::new();
  for idx in 0..256u32 {
    table.insert(SlotKey::new(idx, 1), payload(idx));
  }
  assert!(table.entry_map.capacity() > IDLE_AUX_CAP);
  for idx in 0..256u32 {
    assert!(table.remove(SlotKey::new(idx, 1)).is_some());
  }
  assert!(table.is_empty());
  table.trim();
  assert_eq!(
    table.entry_map.capacity(),
    0,
    "an empty table above the cap releases every byte"
  );
}

#[test]
fn orphan_trim_keeps_small_empty_allocation() {
  let mut table = OrphanTable::new();
  for idx in 0..8u32 {
    table.insert(SlotKey::new(idx, 1), payload(idx));
  }
  for idx in 0..8u32 {
    assert!(table.remove(SlotKey::new(idx, 1)).is_some());
  }
  let cap = table.entry_map.capacity();
  assert!(cap <= IDLE_AUX_CAP);
  table.trim();
  assert_eq!(
    table.entry_map.capacity(),
    cap,
    "an empty table below the cap keeps its allocation for the next burst"
  );
}

#[test]
fn page_addr_insert_get_remove() {
  let mut table = PageAddrTable::new();
  assert_eq!(table.get(page_base(1)), None);
  table.insert(page_base(3), 3);
  table.insert(page_base(1), 1);
  table.insert(page_base(2), 2);
  assert_eq!(table.get(page_base(1)), Some(1));
  assert_eq!(table.get(page_base(2)), Some(2));
  assert_eq!(table.get(page_base(3)), Some(3));
  assert_eq!(table.get(page_base(4)), None);
  table.remove(page_base(2));
  assert_eq!(table.get(page_base(2)), None);
  assert_eq!(table.entry_map.len(), 2);
  table.remove(page_base(9));
  assert_eq!(
    table.entry_map.len(),
    2,
    "removing an absent base keeps every binding"
  );
}

#[test]
fn page_addr_insert_overwrites_binding() {
  let mut table = PageAddrTable::new();
  table.insert(page_base(1), 1);
  table.insert(page_base(1), 7);
  assert_eq!(table.entry_map.len(), 1);
  assert_eq!(table.get(page_base(1)), Some(7));
}

#[test]
fn page_addr_trim_releases_empty_allocation() {
  let mut table = PageAddrTable::new();
  for idx in 0..256 {
    table.insert(page_base(idx), idx as u32);
  }
  assert!(table.entry_map.capacity() > IDLE_AUX_CAP);
  for idx in 0..256 {
    table.remove(page_base(idx));
  }
  table.trim();
  assert_eq!(table.entry_map.capacity(), 0);
}

#[test]
fn wait_ms_rounds_up() {
  assert_eq!(wait_ms(Some(Duration::from_nanos(1)), true), 1);
  assert_eq!(wait_ms(Some(Duration::from_millis(1)), true), 1);
  assert_eq!(
    wait_ms(
      Some(Duration::from_millis(1) + Duration::from_nanos(1)),
      true
    ),
    2
  );
  assert_eq!(wait_ms(Some(Duration::from_micros(1_999)), true), 2);
  assert_eq!(
    wait_ms(Some(Duration::MAX), true),
    INFINITE - 1,
    "an effectively infinite timeout must stay below INFINITE"
  );
  assert_eq!(
    wait_ms(Some(Duration::from_millis(1)), false),
    0,
    "a non-blocking turn never waits"
  );
  assert_eq!(
    wait_ms(None, true),
    INFINITE,
    "a blocking turn without a timeout waits forever"
  );
}
