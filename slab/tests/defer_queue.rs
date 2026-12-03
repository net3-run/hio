//! Deferred work queue: drain, reentrant push, owner retention and pruning.

use std::rc::{Rc, Weak};

use hio_slab::DeferQueue;

struct Owner(u8);

#[test]
fn drain_runs_entries_in_push_order() {
  let queue = DeferQueue::<(), u8>::new();
  assert!(queue.is_empty());
  queue.push((), 1);
  queue.push((), 2);
  assert!(!queue.is_empty());
  let mut seen = Vec::new();
  queue.drain_with(|_, item| seen.push(item));
  assert_eq!(seen, [1, 2]);
  assert!(queue.is_empty());
}

#[test]
fn push_during_drain_stays_queued_for_the_next_turn() {
  let queue = DeferQueue::<(), u8>::new();
  queue.push((), 1);
  let mut seen = Vec::new();
  let mut extra = Some(2u8);
  queue.drain_with(|_, item| {
    seen.push(item);
    if let Some(next) = extra.take() {
      queue.push((), next);
    }
  });
  assert_eq!(seen, [1]);
  assert!(!queue.is_empty());
  queue.drain_with(|_, item| seen.push(item));
  assert_eq!(seen, [1, 2]);
  assert!(queue.is_empty());
}

#[test]
fn retain_other_drops_only_the_named_owner() {
  let first = Rc::new(Owner(1));
  let second = Rc::new(Owner(2));
  let queue = DeferQueue::<Weak<Owner>, u8>::new();
  queue.push(Rc::downgrade(&first), 10);
  queue.push(Rc::downgrade(&second), 20);
  queue.push(Rc::downgrade(&first), 30);

  queue.retain_other(&Rc::downgrade(&first));
  let mut seen = Vec::new();
  queue.drain_with(|owner, item| {
    seen.push((owner.upgrade().expect("the owner stays alive").0, item));
  });
  assert_eq!(seen, [(2, 20)]);
  assert!(queue.is_empty());
}

#[test]
fn drain_prunes_a_dead_owner_without_running_it() {
  let owner = Rc::new(Owner(7));
  let queue = DeferQueue::<Weak<Owner>, u8>::new();
  queue.push(Rc::downgrade(&owner), 7);
  drop(owner);

  let mut visited = false;
  queue.drain_with(|_, _| visited = true);
  assert!(!visited);
  assert!(queue.is_empty());
}

/// Entry whose destructor queues one more item the way a released handle does
/// while its owner retains the queue.
struct PushOnDrop {
  id: u8,
  owner: Weak<Owner>,
  queue: Rc<DeferQueue<Weak<Owner>, PushOnDrop>>,
  respawn: bool,
}

impl Drop for PushOnDrop {
  fn drop(&mut self) {
    if self.respawn {
      self.queue.push(
        self.owner.clone(),
        PushOnDrop {
          id: 99,
          owner: self.owner.clone(),
          queue: Rc::clone(&self.queue),
          respawn: false,
        },
      );
    }
  }
}

#[test]
fn retain_keeps_survivors_before_an_item_pushed_by_a_drop() {
  let keep = Rc::new(Owner(1));
  let removed = Rc::new(Owner(2));
  let queue = Rc::new(DeferQueue::<Weak<Owner>, PushOnDrop>::new());
  let push = |owner: &Rc<Owner>, id: u8, respawn: bool| {
    queue.push(
      Rc::downgrade(owner),
      PushOnDrop {
        id,
        owner: Rc::downgrade(owner),
        queue: Rc::clone(&queue),
        respawn,
      },
    );
  };
  push(&keep, 1, false);
  push(&removed, 2, true);
  push(&keep, 3, false);

  // Dropping entry 2 queues entry 99; the survivors 1 and 3 must stay ahead.
  queue.retain_other(&Rc::downgrade(&removed));
  let mut seen = Vec::new();
  queue.drain_with(|_, item| seen.push(item.id));
  assert_eq!(seen, [1, 3, 99]);
  assert!(queue.is_empty());
}

#[test]
fn prune_dead_keeps_live_entries() {
  let live = Rc::new(Owner(3));
  let dead = Rc::new(Owner(4));
  let queue = DeferQueue::<Weak<Owner>, u8>::new();
  queue.push(Rc::downgrade(&live), 1);
  queue.push(Rc::downgrade(&dead), 2);
  drop(dead);

  queue.prune_dead();
  assert_eq!(queue.len(), 1);
  let mut seen = Vec::new();
  queue.drain_with(|_, item| seen.push(item));
  assert_eq!(seen, [1]);
}
