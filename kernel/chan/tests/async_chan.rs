//! Tests for stack-pinned async endpoints, blocking<->async interop, timer racing, and cancel safety.

#![expect(
  clippy::disallowed_methods,
  reason = "the tests drive real producer and consumer threads across cores"
)]
use core::{
  future::{Future, poll_fn},
  pin::pin,
  sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};
use std::{
  panic::{AssertUnwindSafe, catch_unwind},
  sync::Arc,
  task::{Context, Poll, Wake, Waker},
  thread::{self, Thread},
};

use hio_chan::{
  SendTimeoutErr, mpmc, mpsc, spsc,
  stream::{AsyncSink, AsyncStream},
};

struct ThreadWaker {
  thread: Thread,
  woken: AtomicBool,
}

impl Wake for ThreadWaker {
  fn wake(self: Arc<Self>) {
    self.woken.store(true, Ordering::Release);
    self.thread.unpark();
  }
}

fn mini_block_on<F: Future>(fut: F) -> F::Output {
  let state = Arc::new(ThreadWaker {
    thread: thread::current(),
    woken: AtomicBool::new(false),
  });
  let waker = Waker::from(Arc::clone(&state));
  let mut cx = Context::from_waker(&waker);
  let mut fut_pin = pin!(fut);
  loop {
    state.woken.store(false, Ordering::Release);
    if let Poll::Ready(out) = fut_pin.as_mut().poll(&mut cx) {
      return out;
    }
    if !state.woken.swap(false, Ordering::AcqRel) {
      thread::park();
    }
  }
}

fn noop_waker() -> &'static Waker {
  Waker::noop()
}

#[test]
fn hybrid_async_blocking_conversion_and_timer_payload_recovery() {
  // Blocking sender <-> Async receiver.
  let (tx, mut arx) = mpsc::bounded_block_async::<usize>(8);
  let total = if cfg!(miri) { 40usize } else { 400usize };
  let prod = thread::spawn(move || {
    for i in 0..total {
      tx.send(i).expect("blocking send");
    }
  });
  let sum = mini_block_on(async {
    let mut acc = 0usize;
    while let Ok(v) = arx.recv().await {
      acc += v;
    }
    acc
  });
  prod.join().expect("prod join");
  assert_eq!(sum, (0..total).sum());

  // AsyncTx <-> Rx conversion preserving refcounts.
  let (atx, brx) = spsc::bounded_async_block::<usize>(2);
  let btx = atx.into_blocking();
  btx.send(11).expect("converted send");
  let arx2 = brx.into_async();
  assert_eq!(arx2.try_recv().expect("converted recv"), 11);
  let mut atx2 = btx.into_async();

  // Fill bounded(2) and test `send_with_timer` payload recovery when timer expires immediately.
  atx2.try_send(1).expect("fill 1");
  atx2.try_send(2).expect("fill 2");
  let err = mini_block_on(atx2.send_with_timer(99, async {}))
    .expect_err("ready timer must time out full send");
  assert_eq!(err, SendTimeoutErr::Timeout(99));
  assert_eq!(err.into_inner(), 99);
}

#[test]
fn async_stream_sink_and_cancellation_storm_no_deadlock() {
  let (mut atx, mut arx) = spsc::bounded_async::<usize>(4);
  let nw = noop_waker();
  let mut cx = Context::from_waker(nw);
  let mut sink = pin!(AsyncSink::new(&mut atx));
  let mut stream = pin!(AsyncStream::new(&mut arx));

  assert_eq!(
    sink.as_mut().poll_send(Some(42), &mut cx),
    Poll::Ready(Ok(()))
  );
  assert_eq!(stream.as_mut().poll_next(&mut cx), Poll::Ready(Some(42)));

  // Drop armed futures mid-flight under MPMC contention to verify O(1) unlink + baton pass.
  let (mtx, mrx) = mpmc::bounded_async::<usize>(2);
  let done = Arc::new(AtomicUsize::new(0));
  let iter_cnt = if cfg!(miri) { 12usize } else { 100usize };

  let t1 = {
    let tx = mtx.clone();
    thread::spawn(move || {
      let nw = noop_waker();
      let mut cx = Context::from_waker(nw);
      for i in 0..iter_cnt {
        // Every third attempt parks once and immediately drops/cancels.
        if i % 3 == 0 {
          let pending = {
            let mut f = pin!(tx.send(i + 1));
            f.as_mut().poll(&mut cx).is_pending()
          };
          if pending {
            let _ = mini_block_on(tx.send(i + 1));
          }
        } else {
          mini_block_on(tx.send(i + 1)).expect("mpmc send");
        }
      }
    })
  };

  let mut sum = 0usize;
  let mut got = 0usize;
  mini_block_on(async {
    while got < iter_cnt {
      let early = {
        let mut cancel_poll = pin!(mrx.recv());
        let nw = noop_waker();
        let mut ncx = Context::from_waker(nw);
        cancel_poll.as_mut().poll(&mut ncx)
      };
      if let Poll::Ready(Ok(v)) = early {
        sum += v;
        got += 1;
        done.fetch_add(1, Ordering::Relaxed);
        continue;
      }

      let fut = mrx.recv();
      let mut fut_pin = pin!(fut);
      let res = poll_fn(|cx| fut_pin.as_mut().poll(cx)).await;
      if let Ok(v) = res {
        sum += v;
        got += 1;
        done.fetch_add(1, Ordering::Relaxed);
      }
    }
  });
  t1.join().expect("prod");
  assert_eq!(done.load(Ordering::Relaxed), iter_cnt);
  assert_eq!(sum, (1..=iter_cnt).sum());
}

#[test]
fn completed_recv_fut_rejects_repoll_without_consuming_another_item() {
  let (mut tx, mut rx) = spsc::unbounded_async::<u32>();
  mini_block_on(tx.send(1)).expect("send 1");
  mini_block_on(tx.send(2)).expect("send 2");

  let payload = {
    let mut fut = pin!(rx.recv());
    let nw = noop_waker();
    let mut cx = Context::from_waker(nw);
    assert_eq!(fut.as_mut().poll(&mut cx), Poll::Ready(Ok(1)));

    catch_unwind(AssertUnwindSafe(|| fut.as_mut().poll(&mut cx)))
      .expect_err("repolling a completed RecvFut must panic")
  };
  let msg = payload
    .downcast_ref::<&str>()
    .copied()
    .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
    .unwrap_or_default();
  assert!(msg.contains("RecvFut polled after completion"), "{msg}");

  // The second message must still be queued for the caller.
  assert_eq!(rx.try_recv(), Ok(2));
}
