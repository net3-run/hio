//! Tests for process-local zero-heap futex `park::{wait, wait_timeout, wake_one, wake_all}`.

#![expect(
  clippy::disallowed_methods,
  reason = "the test drives real producer, consumer and parker threads across cores"
)]
use core::{
  sync::atomic::{AtomicU32, AtomicUsize, Ordering},
  time::Duration,
};
use std::{sync::Arc, thread};

use hio_queue::park;

#[test]
fn park_mismatch_and_timeout_accuracy() {
  let atom = AtomicU32::new(7);
  // Immediate return when expected != current value.
  park::wait(&atom, 6);
  assert!(park::wait_timeout(&atom, 6, Duration::from_millis(50)));

  // Zero duration and short timeout expire cleanly.
  assert!(!park::wait_timeout(&atom, 7, Duration::ZERO));
  assert!(!park::wait_timeout(&atom, 7, Duration::from_millis(5)));
}

#[test]
fn park_wake_one_relay_and_wake_all() {
  let stage = Arc::new(AtomicU32::new(0));
  let s1 = Arc::clone(&stage);
  let t1 = thread::spawn(move || {
    while s1.load(Ordering::Acquire) == 0 {
      park::wait(&s1, 0);
    }
    assert_eq!(s1.load(Ordering::Acquire), 1);
  });

  while stage.load(Ordering::Acquire) != 0 {
    thread::yield_now();
  }
  thread::sleep(Duration::from_millis(2));
  stage.store(1, Ordering::Release);
  park::wake_one(&stage);
  t1.join().expect("join t1");

  // Now verify wake_all wakes multiple waiters parked on the same address.
  let gate = Arc::new(AtomicU32::new(0));
  let done_cnt = Arc::new(AtomicUsize::new(0));
  let waiter_cnt = if cfg!(miri) { 2usize } else { 4usize };
  let mut handle_li = Vec::with_capacity(waiter_cnt);
  for _ in 0..waiter_cnt {
    let g = Arc::clone(&gate);
    let d = Arc::clone(&done_cnt);
    handle_li.push(thread::spawn(move || {
      while g.load(Ordering::Acquire) == 0 {
        park::wait(&g, 0);
      }
      d.fetch_add(1, Ordering::Release);
    }));
  }

  thread::sleep(Duration::from_millis(3));
  gate.store(1, Ordering::Release);
  park::wake_all(&gate);
  for h in handle_li {
    h.join().expect("join wake_all waiter");
  }
  assert_eq!(done_cnt.load(Ordering::Acquire), waiter_cnt);
}
