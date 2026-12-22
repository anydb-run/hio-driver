use super::*;

/// Shortest deadline the tests arm; the value itself is irrelevant.
const DEADLINE: Duration = Duration::from_millis(5);

/// An expiry record keeps its tag out of the free list until the request
/// consumes it, so a reused tag can never inherit the old record.
#[test]
fn an_unconsumed_expiry_keeps_its_tag_reserved() {
  let mut ts = LinkTs::new(1);
  let (first, _) = ts.alloc(DEADLINE);
  ts.complete(first.tag, true);
  // The only preallocated slot is reserved by the pending record, so the next
  // deadline lands in the overflow table instead of reusing the tag.
  let (second, second_addr) = ts.alloc(DEADLINE);
  assert_ne!(
    second.tag, first.tag,
    "a pending expiry tag must not be reused"
  );
  assert_ne!(second_addr, 0, "the overflow slot has a stable address");
  assert!(
    !ts.take_fired(second.tag, second.r#gen),
    "the overflow tag carries no record"
  );
  assert!(
    ts.take_fired(first.tag, first.r#gen),
    "the pending record must be consumable"
  );
  assert!(
    !ts.take_fired(first.tag, first.r#gen),
    "a record is consumed exactly once"
  );
  // Only now does the preallocated tag come back.
  let (third, _) = ts.alloc(DEADLINE);
  assert_eq!(
    third.tag, first.tag,
    "the consumed tag returns to the free list"
  );
  assert_ne!(
    third.r#gen, first.r#gen,
    "the reused slot carries a new generation"
  );
}

/// A deadline that did not expire releases its slot immediately, because the
/// request it guarded keeps its own result.
#[test]
fn a_cancelled_deadline_releases_its_tag_at_once() {
  let mut ts = LinkTs::new(1);
  let (tag, _) = ts.alloc(DEADLINE);
  ts.complete(tag.tag, false);
  assert!(!ts.take_fired(tag.tag, tag.r#gen), "no record was written");
  let (again, _) = ts.alloc(DEADLINE);
  assert_eq!(again.tag, tag.tag, "the tag is reusable right away");
  assert_ne!(again.r#gen, tag.r#gen, "the reuse advances the generation");
}

/// The overflow table grows on demand and hands its slots out again.
#[test]
fn overflow_slots_grow_and_recycle() {
  let mut ts = LinkTs::new(1);
  let (tag_a, addr_a) = ts.alloc(DEADLINE);
  let (tag_b, addr_b) = ts.alloc(DEADLINE);
  let (tag_c, addr_c) = ts.alloc(DEADLINE);
  assert_ne!(tag_a.tag, tag_b.tag);
  assert_ne!(tag_b.tag, tag_c.tag);
  assert_ne!(addr_a, 0);
  assert_ne!(addr_b, addr_c, "each overflow slot owns its own timespec");
  ts.complete(tag_b.tag, true);
  assert!(ts.take_fired(tag_b.tag, tag_b.r#gen));
  let (tag_d, addr_d) = ts.alloc(DEADLINE);
  assert_eq!(
    tag_d.tag, tag_b.tag,
    "a released overflow slot is handed out first"
  );
  assert_ne!(tag_d.r#gen, tag_b.r#gen);
  assert_ne!(addr_d, 0);
  assert_eq!(
    addr_d, addr_b,
    "a reused overflow slot keeps its allocation"
  );
}

/// A deadline abandoned before its completion is released by that
/// completion, with no expiry record left for a request that no longer exists.
#[test]
fn an_abandoned_deadline_is_released_by_its_completion() {
  let mut ts = LinkTs::new(1);
  let (tag, _) = ts.alloc(DEADLINE);
  ts.abandon(tag.tag, tag.r#gen);
  ts.complete(tag.tag, true);
  assert!(
    !ts.take_fired(tag.tag, tag.r#gen),
    "no request is left to read the expiry record"
  );
  let (again, _) = ts.alloc(DEADLINE);
  assert_eq!(
    again.tag, tag.tag,
    "the abandoned slot comes back after the report"
  );
}

/// An expiry the kernel reported before the future dropped is consumed by the
/// abandonment, so the slot is free at once.
#[test]
fn abandoning_after_the_expiry_landed_releases_the_slot() {
  let mut ts = LinkTs::new(1);
  let (tag, _) = ts.alloc(DEADLINE);
  ts.complete(tag.tag, true);
  ts.abandon(tag.tag, tag.r#gen);
  assert!(
    !ts.take_fired(tag.tag, tag.r#gen),
    "the record left together with the abandoned request"
  );
  let (again, _) = ts.alloc(DEADLINE);
  assert_eq!(again.tag, tag.tag, "the slot is reusable right away");
}

/// Abandoning a deadline that already completed without expiring must not
/// leave a mark that would swallow the next owner's expiry.
#[test]
fn abandoning_a_released_deadline_is_a_no_op() {
  let mut ts = LinkTs::new(1);
  let (tag, _) = ts.alloc(DEADLINE);
  ts.complete(tag.tag, false);
  ts.abandon(tag.tag, tag.r#gen);
  let (again, _) = ts.alloc(DEADLINE);
  assert_eq!(again.tag, tag.tag);
  assert_ne!(again.r#gen, tag.r#gen);
  ts.complete(again.tag, true);
  assert!(
    ts.take_fired(again.tag, again.r#gen),
    "a stale abandonment must not turn the new expiry into a plain cancellation"
  );
}

/// The same abandonment rules cover a boxed overflow slot.
#[test]
fn an_abandoned_overflow_slot_is_released_too() {
  let mut ts = LinkTs::new(1);
  let (fixed, _) = ts.alloc(DEADLINE);
  let (overflow, _) = ts.alloc(DEADLINE);
  assert_ne!(overflow.tag, fixed.tag);
  ts.abandon(overflow.tag, overflow.r#gen);
  ts.complete(overflow.tag, true);
  assert!(!ts.take_fired(overflow.tag, overflow.r#gen));
  let (again, _) = ts.alloc(DEADLINE);
  assert_eq!(
    again.tag, overflow.tag,
    "the overflow slot is handed out again"
  );
}

/// An unarmed deadline (never pushed to the ring) frees its slot directly.
#[test]
fn an_unarmed_deadline_frees_its_slot() {
  let mut ts = LinkTs::new(2);
  let (tag, _) = ts.alloc(DEADLINE);
  ts.release_unarmed(tag.tag);
  let (again, _) = ts.alloc(DEADLINE);
  assert_eq!(again.tag, tag.tag);
  assert_ne!(again.r#gen, tag.r#gen);
  assert!(!ts.take_fired(tag.tag, tag.r#gen));
}

/// A future that outlived its deadline keeps the generation of the released
/// slot; once a new operation reuses the tag, its stale calls must be no-ops
/// and the new operation's expiry must still be recorded once.
#[test]
fn a_stale_generation_cannot_touch_a_reused_slot() {
  let mut ts = LinkTs::new(1);
  let (old, _) = ts.alloc(DEADLINE);
  // The request finished first, so the kernel cancelled the deadline entry and
  // this completion released the slot while its future still held the tag.
  ts.complete(old.tag, false);
  let (new, _) = ts.alloc(DEADLINE);
  assert_eq!(new.tag, old.tag, "the slot index is reused");
  assert_ne!(new.r#gen, old.r#gen, "the reuse advances the generation");

  assert!(
    !ts.take_fired(old.tag, old.r#gen),
    "a stale expiry lookup must not read the new operation's record"
  );
  ts.abandon(old.tag, old.r#gen);
  // Neither stale call released the new reservation, so its tag stays
  // reserved and the next handout cannot take it.
  let (third, _) = ts.alloc(DEADLINE);
  assert_ne!(third.tag, new.tag, "the new deadline still owns its slot");

  ts.complete(new.tag, true);
  assert!(
    ts.take_fired(new.tag, new.r#gen),
    "the new operation's own expiry is unaffected"
  );
  assert!(
    !ts.take_fired(old.tag, old.r#gen),
    "the stale reservation never sees the new record"
  );
}

/// The overflow table applies the same generation rule.
#[test]
fn a_stale_generation_cannot_touch_a_reused_overflow_slot() {
  let mut ts = LinkTs::new(1);
  let (fixed, _) = ts.alloc(DEADLINE);
  let (old, _) = ts.alloc(DEADLINE);
  assert_ne!(
    old.tag, fixed.tag,
    "the second deadline lives in the overflow table"
  );
  ts.complete(old.tag, false);
  let (new, _) = ts.alloc(DEADLINE);
  assert_eq!(new.tag, old.tag, "the overflow slot index is reused");
  assert_ne!(new.r#gen, old.r#gen);

  assert!(!ts.take_fired(old.tag, old.r#gen));
  ts.abandon(old.tag, old.r#gen);
  // A stale release would hand the slot out again at this point.
  let (third, _) = ts.alloc(DEADLINE);
  assert_ne!(
    third.tag, new.tag,
    "the new overflow reservation is untouched"
  );

  ts.complete(new.tag, true);
  assert!(ts.take_fired(new.tag, new.r#gen));
}
