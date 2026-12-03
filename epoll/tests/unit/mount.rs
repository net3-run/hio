use super::*;

#[test]
fn slot_reuse_and_broadcast_wake() {
  let mut state = MountState::new();
  let first = state.alloc();
  let second = state.alloc();
  assert_eq!(state.watch_cnt(), 2);

  let mut waker_li = Vec::new();
  state.on_event(&mut waker_li);
  assert!(state.slot_mut(first).is_some_and(|slot| slot.dirty));
  assert!(state.slot_mut(second).is_some_and(|slot| slot.dirty));

  assert!(state.remove(first).is_none());
  assert_eq!(state.watch_cnt(), 1);
  // The freed index is handed out again under a new generation.
  let third = state.alloc();
  assert_eq!(third.idx, first.idx);
  assert_ne!(third, first);
  assert_eq!(state.watch_cnt(), 2);

  assert!(state.remove(second).is_none());
  assert!(state.remove(third).is_none());
  // A repeated release must not queue the index again or underflow the count.
  assert!(state.remove(third).is_none());
  assert_eq!(state.watch_cnt(), 0);
}

#[test]
fn unknown_slot_is_ignored() {
  let mut state = MountState::new();
  assert!(state.slot_mut(ReadyKey::new(0, 1)).is_none());
  // An unknown index is dropped instead of indexing out of bounds.
  assert!(state.remove(ReadyKey::new(7, 1)).is_none());
  assert_eq!(state.watch_cnt(), 0);
}
