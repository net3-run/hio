//! Forwarded future ownership cases.

use std::{
  cell::Cell,
  future::{Future, Pending, pending},
  pin::{Pin, pin},
  rc::Rc,
  task::{Context, Poll, Waker},
};

use super::BackendFut;
#[cfg(any(feature = "fs", feature = "tcp", feature = "uds", feature = "udp"))]
use super::mapped;

/// One forwarded future whose backend legs both stay pending.
type Fut<T> = BackendFut<Pending<T>, Pending<T>, T>;

/// Future that reports `Ready` on every poll.
struct Always(i32);

impl Future for Always {
  type Output = i32;

  fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<i32> {
    Poll::Ready(self.0)
  }
}

/// Value that counts its drops.
struct Tracked(Rc<Cell<u32>>);

impl Drop for Tracked {
  fn drop(&mut self) {
    self.0.set(self.0.get() + 1);
  }
}

#[test]
fn ready_poll_transfers_the_value_once() {
  let drop_cnt = Rc::new(Cell::new(0));
  let mut fut = Box::pin(Fut::ready(Tracked(Rc::clone(&drop_cnt))));
  let poll = fut.as_mut().poll(&mut Context::from_waker(Waker::noop()));
  let Poll::Ready(value) = poll else {
    panic!("a ready future must complete on its first poll");
  };
  drop(fut);
  assert_eq!(
    drop_cnt.get(),
    0,
    "the resolved future must not free the value"
  );
  drop(value);
  assert_eq!(drop_cnt.get(), 1);
}

#[test]
fn unpolled_ready_drops_the_value_once() {
  let drop_cnt = Rc::new(Cell::new(0));
  drop(Fut::ready(Tracked(Rc::clone(&drop_cnt))));
  assert_eq!(drop_cnt.get(), 1);
}

#[test]
fn pending_backend_future_is_dropped_once() {
  let drop_cnt = Rc::new(Cell::new(0));
  drop(Fut::<Tracked>::uring(pending()));
  assert_eq!(drop_cnt.get(), 0);
}

/// A resolved `Ready` variant must panic on a second poll instead of reading a
/// moved-out value.
#[test]
#[should_panic(expected = "backend future polled after completion")]
fn ready_backend_future_panics_on_second_poll() {
  let mut fut = pin!(Fut::ready(7));
  let mut cx = Context::from_waker(Waker::noop());
  assert_eq!(fut.as_mut().poll(&mut cx), Poll::Ready(7));
  let _ = fut.as_mut().poll(&mut cx);
}

/// A completed mapped future must panic on a second poll instead of running
/// the consumed mapping again.
#[test]
#[cfg(any(feature = "fs", feature = "tcp", feature = "uds", feature = "udp"))]
#[should_panic(expected = "mapped future polled after completion")]
fn mapped_future_panics_on_second_poll() {
  let mut fut = pin!(mapped(Always(1), |x| x + 1));
  let mut cx = Context::from_waker(Waker::noop());
  assert_eq!(fut.as_mut().poll(&mut cx), Poll::Ready(2));
  let _ = fut.as_mut().poll(&mut cx);
}
