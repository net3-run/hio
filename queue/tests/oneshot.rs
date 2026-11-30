//! Single-value handoff: blocking, async, cancellation and drop semantics.

#![expect(
  clippy::disallowed_methods,
  reason = "the test drives real sender and receiver threads across cores"
)]
use std::{
  future::Future,
  pin::pin,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Context, Poll, Wake},
  thread,
};

use hio_queue::{RecvErr, TryRecvErr, oneshot};

#[test]
fn send_then_blocking_recv_moves_the_value_once() {
  let (tx, rx) = oneshot::<u64>();
  tx.send(7).expect("receiver alive");
  assert_eq!(rx.recv().expect("value arrives"), 7);
}

#[test]
fn dropped_sender_closes_the_receiver() {
  let (tx, rx) = oneshot::<u8>();
  drop(tx);
  assert_eq!(rx.try_recv(), Err(TryRecvErr::Closed));
  assert_eq!(rx.recv(), Err(RecvErr::Closed));
}

#[test]
fn cancel_closes_without_a_value() {
  let (tx, rx) = oneshot::<u8>();
  tx.cancel();
  assert_eq!(rx.try_recv(), Err(TryRecvErr::Closed));
  let (tx, rx) = oneshot::<u8>();
  rx.cancel();
  assert!(tx.is_closed());
  assert_eq!(tx.send(1), Err(1));
}

#[test]
fn sender_wakes_a_blocked_receiver() {
  let (tx, rx) = oneshot::<u32>();
  let handle = thread::spawn(move || rx.recv().expect("woken value"));
  thread::yield_now();
  tx.send(42).expect("receiver alive");
  assert_eq!(handle.join().expect("receiver thread"), 42);
}

struct CountWake(Arc<AtomicUsize>);

impl Wake for CountWake {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::AcqRel);
  }
}

#[test]
fn pending_poll_wakes_once_when_the_value_arrives() {
  let (tx, rx) = oneshot::<u8>();
  let cnt = Arc::new(AtomicUsize::new(0));
  let waker = Arc::new(CountWake(Arc::clone(&cnt))).into();
  let mut cx = Context::from_waker(&waker);
  let rx = rx;
  let mut fut = pin!(rx);
  assert!(matches!(fut.as_mut().poll(&mut cx), Poll::Pending));
  tx.send(9).expect("receiver alive");
  assert!(cnt.load(Ordering::Acquire) >= 1);
  assert_eq!(fut.as_mut().poll(&mut cx), Poll::Ready(Ok(9)));
}

#[test]
fn receiver_drop_takes_the_published_drop_path() {
  #[derive(Debug)]
  struct Tracked(Arc<AtomicUsize>);
  impl Drop for Tracked {
    fn drop(&mut self) {
      self.0.fetch_add(1, Ordering::AcqRel);
    }
  }
  let cnt = Arc::new(AtomicUsize::new(0));
  let (tx, rx) = oneshot::<Tracked>();
  drop(rx);
  assert!(tx.send(Tracked(Arc::clone(&cnt))).is_err());
  assert_eq!(cnt.load(Ordering::Acquire), 1);
}
