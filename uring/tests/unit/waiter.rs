//! Field-level assertions for the inline-first waker list.
//!
//! The accessors are gone from [`MultiWaker`], so these tests read the fields
//! directly, exactly like the driver does.

use std::task::Waker;

use super::*;

/// Inline caller of a waker list.
fn inline_token(li: &MultiWaker) -> Option<u64> {
  li.first.as_ref().map(|(token, _)| *token)
}

/// Parked callers of a waker list.
fn parked_cnt(li: &MultiWaker) -> usize {
  usize::from(li.first.is_some()) + li.rest_li.len()
}

/// Tokens parked beyond the inline slot.
fn spilled_token_li(li: &MultiWaker) -> Vec<u64> {
  li.rest_li.iter().map(|(token, _)| *token).collect()
}

/// The first caller rides the inline slot and the rest spill to the list.
#[test]
fn the_first_caller_rides_the_inline_slot() {
  let waker = Waker::noop().clone();
  let mut li = MultiWaker::new();
  assert_eq!(inline_token(&li), None);
  li.park(0, &waker);
  assert_eq!(inline_token(&li), Some(0));
  assert!(li.rest_li.is_empty());
  li.park(1, &waker);
  assert_eq!(inline_token(&li), Some(0));
  assert_eq!(spilled_token_li(&li), vec![1]);
}

/// A repoll replaces its own waker without disturbing another caller.
#[test]
fn a_repoll_keeps_other_callers() {
  let waker = Waker::noop().clone();
  let mut li = MultiWaker::new();
  li.park(0, &waker);
  li.park(1, &waker);
  li.park(1, &waker);
  assert_eq!(parked_cnt(&li), 2);
  assert_eq!(spilled_token_li(&li), vec![1]);
}

/// Removing the inline caller promotes a spilled one into its slot.
#[test]
fn removing_the_inline_caller_promotes_a_spilled_one() {
  let waker = Waker::noop().clone();
  let mut li = MultiWaker::new();
  li.park(0, &waker);
  li.park(1, &waker);
  li.remove(0);
  assert_eq!(inline_token(&li), Some(1));
  assert!(li.rest_li.is_empty());
  li.remove(1);
  assert_eq!(inline_token(&li), None);
  assert_eq!(parked_cnt(&li), 0);
}

/// Removing a spilled caller leaves the inline slot untouched.
#[test]
fn removing_a_spilled_caller_keeps_the_inline_slot() {
  let waker = Waker::noop().clone();
  let mut li = MultiWaker::new();
  li.park(0, &waker);
  li.park(1, &waker);
  li.park(2, &waker);
  li.remove(1);
  assert_eq!(inline_token(&li), Some(0));
  assert_eq!(spilled_token_li(&li), vec![2]);
}

/// Draining moves every waker out and leaves no allocation behind.
#[test]
fn draining_empties_the_list() {
  let waker = Waker::noop().clone();
  let mut li = MultiWaker::new();
  li.park(0, &waker);
  li.park(1, &waker);
  let mut out = Vec::new();
  li.drain(&mut out);
  assert_eq!(out.len(), 2);
  assert_eq!(inline_token(&li), None);
  assert!(li.rest_li.is_empty());
}
