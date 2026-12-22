use super::*;

/// Generation a tagged token carries.
fn token_gen(token: u64) -> u32 {
  ReadyKey::decode(token & !WATCH_TAG_BIT).r#gen
}

#[test]
fn slot_reuse_rejects_stale_token() {
  let mut state = WatchState::new();
  let first = state.alloc();
  assert_ne!(first, u64::MAX);
  assert_eq!(token_gen(first), 1);

  let mut waker_li = Vec::new();
  state.on_event(first, EPOLLIN as u32, &mut waker_li);
  assert!(state.slot_mut(first).is_some_and(|slot| slot.ready));

  assert!(state.remove(first).is_some());
  // The released token no longer names a live slot.
  assert!(state.remove(first).is_none());
  assert!(state.slot_mut(first).is_none());

  let second = state.alloc();
  assert_ne!(second, u64::MAX);
  // The free index is reused with a new generation.
  assert_eq!(second as u32, first as u32);
  assert_ne!(second, first);
  assert_eq!(token_gen(second), 2);

  // A stale event of the previous generation is ignored.
  state.on_event(first, EPOLLIN as u32, &mut waker_li);
  assert!(state.slot_mut(second).is_some_and(|slot| !slot.ready));
  assert!(state.remove(first).is_none());
  assert!(state.remove(second).is_some());
}
