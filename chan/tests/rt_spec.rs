//! Tests for `#[cfg(feature = "rt")]` `TaskWakeRef`, 4KB wheel timeouts, and 1 Hz reclaim hooks.

#![cfg(feature = "rt")]
#![expect(
  clippy::disallowed_methods,
  reason = "the tests drive real producer, consumer and parker threads across cores"
)]
use core::{cell::Cell, time::Duration};
use std::{rc::Rc, thread};

use hio_chan::{RecvTimeoutErr, SendTimeoutErr, mpsc, spsc};
use hio_exec::{Executor, RECLAIM_INTERVAL_NS};
use hio_mock::MockPlatform;
use hio_trait::{Clock, DriverCfg, Platform};

#[derive(Clone, Default)]
struct ManualClock {
  now_ns: Rc<Cell<u64>>,
}

impl ManualClock {
  fn new() -> Self {
    Self {
      now_ns: Rc::new(Cell::new(0)),
    }
  }

  fn advance(&self, dur: Duration) {
    let delta = dur.as_nanos().min(u128::from(u64::MAX)) as u64;
    self.now_ns.set(self.now_ns.get().saturating_add(delta));
  }
}

impl Clock for ManualClock {
  fn now_ns(&self) -> u64 {
    self.now_ns.get()
  }
}

#[test]
fn rt_direct_wake_same_core_wheel_timeout_and_1hz_reclaim() {
  let (driver, _wake) = MockPlatform::new_driver(&DriverCfg::new()).expect("mock driver");
  let clock = ManualClock::new();
  let exec = Executor::with_clock(driver, clock.clone());

  // Same-core ping-pong via `TaskWakeRef` zero-atomic LIFO handoff.
  let (tx, rx) = spsc::bounded_async::<usize>(2);
  let (out_tx, out_rx) = mpsc::unbounded_async::<usize>();

  let total = if cfg!(miri) { 16usize } else { 200usize };
  exec.spawn(async move {
    for i in 0..total {
      tx.send(i + 1).await.expect("same-core send");
    }
  });
  exec.spawn(async move {
    let mut sum = 0usize;
    while let Ok(v) = rx.recv().await {
      sum += v;
    }
    out_tx.send(sum).await.expect("out send");
  });

  let sum = exec.block_on(async move { out_rx.recv().await.expect("out recv") });
  assert_eq!(sum, (1..=total).sum());

  // 4KB timing wheel zero-alloc send_timeout / recv_timeout payload recovery.
  let (btx, brx) = spsc::bounded_async::<String>(1);
  btx.try_send("full".to_owned()).expect("fill");
  let timed_err = Rc::new(Cell::new(false));
  let timed_err_c = Rc::clone(&timed_err);
  let recv_err = Rc::new(Cell::new(false));
  let recv_err_c = Rc::clone(&recv_err);

  exec.spawn(async move {
    let err = btx
      .send_timeout("payload".to_owned(), Duration::from_millis(10))
      .await
      .expect_err("wheel send timeout");
    assert_eq!(err, SendTimeoutErr::Timeout("payload".to_owned()));
    timed_err_c.set(true);
    let _ = brx.try_recv();
    let rerr = brx
      .recv_timeout(Duration::from_millis(10))
      .await
      .expect_err("wheel recv timeout");
    assert_eq!(rerr, RecvTimeoutErr::Timeout);
    recv_err_c.set(true);
  });

  let _ = exec.poll_step(8).expect("arm first wheel timer");
  clock.advance(Duration::from_millis(15));
  let _ = exec
    .poll_step(8)
    .expect("fire send timeout & arm recv timeout");
  clock.advance(Duration::from_millis(15));
  let _ = exec.poll_step(8).expect("fire recv timeout");
  assert!(timed_err.get() && recv_err.get());

  // 1 Hz reclaim hook frees spare segmented blocks without extra tasks.
  let (stx, srx) = mpsc::unbounded_async::<usize>();
  let hook_id = exec.block_on(async { srx.register_reclaim().expect("register reclaim") });
  let item_cnt = if cfg!(miri) { 70usize } else { 200usize };
  let prod = thread::spawn(move || {
    for i in 0..item_cnt {
      let _ = stx.try_send(i);
    }
  });
  prod.join().expect("prod");
  for _ in 0..item_cnt {
    assert!(srx.try_recv().is_ok());
  }
  clock.advance(Duration::from_nanos(RECLAIM_INTERVAL_NS + 1_000));
  let _ = exec.poll_step(8).expect("run 1Hz reclaim");
  let _ = hook_id;
}
