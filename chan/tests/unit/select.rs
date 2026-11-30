//! Same-core wake-locality tests for `Select`, included from `src/select.rs`.

use std::{
  pin::pin,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use super::{Select, SelectMode};
use crate::mpsc;

struct CountWaker(AtomicUsize);

impl Wake for CountWaker {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// A selector wake reports the thread that armed the wait, not the thread
/// that happens to run the producer.
///
/// The selector records its arm thread, so a producer task that wakes its own
/// selector on the same thread flips the channel hint on. A cross-thread wake
/// still reports `false`, which keeps the conservative cross-core budget.
#[test]
fn select_wake_reports_same_core() {
  let (tx, rx) = mpsc::bounded_block::<u64>(4);
  let mut sel = Select::new(SelectMode::Rr);
  let slot = sel.add(&rx);
  {
    let mut fut = pin!(sel.select_async());
    let wake_cnt = Arc::new(CountWaker(AtomicUsize::new(0)));
    let waker = Waker::from(Arc::clone(&wake_cnt));
    let mut cx = Context::from_waker(&waker);
    let mut parked = false;
    for _ in 0..4 {
      let before = wake_cnt.0.load(Ordering::Relaxed);
      assert!(
        fut.as_mut().poll(&mut cx).is_pending(),
        "an empty selector must stay pending"
      );
      if wake_cnt.0.load(Ordering::Relaxed) == before {
        parked = true;
        break;
      }
    }
    assert!(
      parked,
      "the selector must reach a parked arm without a pending self-wake"
    );
    // Same thread: the producer task would run here, so a same-thread wake
    // is the honest classification of this wake.
    tx.try_send(7).expect("send");
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(Ok(tok)) => {
        assert_eq!(tok.slot_idx(), slot);
        assert_eq!(tok.recv(&rx), 7);
      }
      other => panic!("selector did not become ready: {}", other.is_ready()),
    }
  }
  assert!(
    rx.shared.is_same_core(),
    "a same-thread select wake must report a same-thread handoff"
  );
}

/// Control: the hint exists and a same-thread peer can set it, it is just
/// never reached through a selector.
#[test]
fn plain_same_thread_park_wake_sets_the_hint() {
  let (tx, rx) = mpsc::bounded_block::<u64>(1);
  let arx = rx.into_async();
  let mut fut = pin!(arx.recv());
  let waker = Waker::noop();
  let mut cx = Context::from_waker(waker);
  assert!(fut.as_mut().poll(&mut cx).is_pending(), "must park");
  tx.try_send(7).expect("send");
  match fut.as_mut().poll(&mut cx) {
    Poll::Ready(Ok(v)) => assert_eq!(v, 7),
    other => panic!("recv did not become ready: {}", other.is_ready()),
  }
  assert!(
    arx.shared.is_same_core(),
    "a same-thread async wake must flip the hint on"
  );
}

/// A producer on another thread must keep the conservative cross-core budget.
#[test]
fn select_wake_from_other_thread_reports_non_local() {
  let (tx, rx) = mpsc::bounded_block::<u64>(4);
  let mut sel = Select::new(SelectMode::Rr);
  let slot = sel.add(&rx);
  {
    let mut fut = pin!(sel.select_async());
    let wake_cnt = Arc::new(CountWaker(AtomicUsize::new(0)));
    let waker = Waker::from(Arc::clone(&wake_cnt));
    let mut cx = Context::from_waker(&waker);
    let mut parked = false;
    for _ in 0..4 {
      let before = wake_cnt.0.load(Ordering::Relaxed);
      assert!(
        fut.as_mut().poll(&mut cx).is_pending(),
        "an empty selector must stay pending"
      );
      if wake_cnt.0.load(Ordering::Relaxed) == before {
        parked = true;
        break;
      }
    }
    assert!(parked, "the selector must park before the producer runs");
    // A scoped spawn joins before returning without naming the banned
    // free-function `std::thread::spawn`.
    thread::scope(|scope| {
      scope.spawn(|| tx.try_send(7).expect("send"));
    });
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(Ok(tok)) => {
        assert_eq!(tok.slot_idx(), slot);
        assert_eq!(tok.recv(&rx), 7);
      }
      other => panic!("selector did not become ready: {}", other.is_ready()),
    }
  }
  assert!(
    !rx.shared.is_same_core(),
    "a cross-thread select wake must keep the cross-core hint off"
  );
}
