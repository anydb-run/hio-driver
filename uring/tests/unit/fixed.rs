use super::{FixedBufRange, range_slot};

/// Sorted tuple and overlap flag the way `register_buf_li` builds them.
fn table(entries: &[(u64, u64, u16)]) -> (Vec<FixedBufRange>, bool) {
  let mut table: Vec<_> = entries
    .iter()
    .map(|&(lo, hi, idx)| (lo, hi, 0, idx))
    .collect();
  table.sort_unstable_by_key(|&(lo, ..)| lo);
  let mut max_hi = 0;
  let mut overlap = false;
  for entry in &mut table {
    overlap |= entry.0 < max_hi;
    max_hi = max_hi.max(entry.1);
    entry.2 = max_hi;
  }
  (table, overlap)
}

/// Looks a payload up in a prepared table.
fn slot(table: &(Vec<FixedBufRange>, bool), start: u64, end: u64) -> Option<u16> {
  range_slot(&table.0, start, end, table.1)
}

#[test]
fn hit_returns_original_index_after_sort() {
  // Registration order is not address order, so indices must survive the sort.
  let table = table(&[
    (0x3000, 0x3100, 2),
    (0x1000, 0x1100, 0),
    (0x2000, 0x2100, 1),
  ]);
  assert!(!table.1, "disjoint slots never overlap");
  assert_eq!(slot(&table, 0x1000, 0x1080), Some(0));
  assert_eq!(slot(&table, 0x2080, 0x2100), Some(1));
  assert_eq!(slot(&table, 0x3000, 0x3001), Some(2));
}

#[test]
fn boundary_and_crossing() {
  let table = table(&[(0x1000, 0x1100, 7)]);
  // Whole range and every boundary is a hit.
  assert_eq!(slot(&table, 0x1000, 0x1100), Some(7));
  assert_eq!(slot(&table, 0x10ff, 0x1100), Some(7));
  // One byte outside either end is a miss.
  assert_eq!(slot(&table, 0x0fff, 0x1000), None);
  assert_eq!(slot(&table, 0x10ff, 0x1101), None);
}

#[test]
fn disjoint_and_empty() {
  let table = table(&[(0x1000, 0x1100, 0), (0x2000, 0x2100, 1)]);
  // A range spanning both slots is not fixed-form.
  assert_eq!(slot(&table, 0x10f0, 0x2010), None);
  // An address below every slot, and an empty table, miss without panicking.
  assert_eq!(slot(&table, 0x0800, 0x0900), None);
  assert_eq!(range_slot(&[], 0x1000, 0x1001, false), None);
}

#[test]
fn high_address_miss_returns_before_the_search() {
  let table = table(&[(0x1000, 0x1100, 0), (0x2000, 0x2100, 1)]);
  // A payload above every slot is the common miss of a registered pool, and the
  // cached high bound answers it before any binary search.
  assert_eq!(slot(&table, 0x1_0000_0000, 0x1_0000_0010), None);
}

#[test]
fn large_disjoint_table_hits_on_the_first_probe() {
  let entries: Vec<_> = (0..1000)
    .map(|idx| {
      (
        0x10_0000 * idx as u64,
        0x10_0000 * idx as u64 + 0x100,
        idx as u16,
      )
    })
    .collect();
  let table = table(&entries);
  assert!(!table.1);
  assert_eq!(
    slot(&table, 0x10_0000 * 500 + 0x10, 0x10_0000 * 500 + 0x20),
    Some(500)
  );
  assert_eq!(slot(&table, 0x10_0000 * 500 + 0x10, 0x10_0000 * 501), None);
}

#[test]
fn overlapping_prefers_latest_then_scans_back() {
  // The last table entries start later; the earlier one is the only cover
  // for the tall range, so the backward scan has to reach it.
  let table = table(&[(0x1000, 0x2000, 9), (0x1100, 0x1200, 3)]);
  assert!(table.1, "the tall slot overlaps the short one");
  assert_eq!(slot(&table, 0x1100, 0x1200), Some(3));
  assert_eq!(slot(&table, 0x1100, 0x1f00), Some(9));
  // No slot reaches this end, and the prefix bound stops the scan at once.
  assert_eq!(slot(&table, 0x1100, 0x3000), None);
}
