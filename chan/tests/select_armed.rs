//! Regression tests of the armed-selector protocol on a receiver shared by
//! several selectors: a selector that leaves its wait must not disarm the
//! channel for the selectors still sleeping on it.

#![expect(
  clippy::disallowed_methods,
  reason = "the tests drive real producer and consumer threads across cores"
)]
use std::{
  future::Future,
  pin::pin,
  sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
  },
  task::{Context, Poll, Wake, Waker},
  thread::{self, Thread},
  time::{Duration, Instant},
};

use hio_chan::{AsyncTxOp, BlockTx, Rx, Select, SelectMode, SelectRx, mpmc, mpsc};

/// Long enough for a woken selector to win; a disarmed one runs into it.
const WAKE_MAX: Duration = Duration::from_secs(1);
/// Time both selectors need to get past their spin phase and park.
const PARK_SETTLE: Duration = Duration::from_millis(30);
/// How long a peer parks before giving up, less than `PARK_SETTLE`.
const PEER_PARK: Duration = Duration::from_millis(15);
/// Item sent on the shared stream.
const SHARED_VAL: usize = 7;
/// Item sent on the private stream of the leaving selector.
const PRIVATE_VAL: usize = 1;
/// Selectors sharing one receiver in every round.
const SELECTOR_CNT: usize = 2;
/// Rounds a peer leaves through a timeout while the sleeper stays parked.
const TIMEOUT_ROUND_CNT: usize = 8;

/// How a selector waits on its two streams.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Leave {
  /// Block until woken.
  Park,
  /// Give up after `PEER_PARK`.
  Timeout,
  /// Block up to `WAKE_MAX`, leaving through the private stream.
  Wake,
}

/// Whether a selector blocks or stays pending in `select_async`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
  Block,
  Async,
}

struct ThreadWake {
  thread: Thread,
  woken: AtomicBool,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.woken.store(true, Ordering::Release);
    self.thread.unpark();
  }
}

fn mini_block_on<F: Future>(fut: F) -> F::Output {
  let state = Arc::new(ThreadWake {
    thread: thread::current(),
    woken: AtomicBool::new(false),
  });
  let waker = Waker::from(Arc::clone(&state));
  let mut cx = Context::from_waker(&waker);
  let mut p = pin!(fut);
  loop {
    state.woken.store(false, Ordering::Release);
    if let Poll::Ready(res) = p.as_mut().poll(&mut cx) {
      return res;
    }
    if !state.woken.swap(false, Ordering::AcqRel) {
      thread::park();
    }
  }
}

/// True once a selector thread finished within `WAKE_MAX`, so a lost wake
/// fails the test instead of hanging it.
fn woke_in_time(done: &AtomicBool) -> bool {
  let deadline = Instant::now() + WAKE_MAX;
  while !done.load(Ordering::Acquire) && Instant::now() < deadline {
    thread::sleep(Duration::from_millis(1));
  }
  done.load(Ordering::Acquire)
}

/// Waits until every selector registered, then until they all parked.
fn wait_parked(ready: &AtomicUsize) {
  while ready.load(Ordering::Acquire) < SELECTOR_CNT {
    thread::yield_now();
  }
  thread::sleep(PARK_SETTLE);
}

/// Selects on the shared `a_rx` and the private `b_rx`. Returns the join
/// handle and a flag set once the thread finished; the thread yields the item
/// it took, or `None` when it gave up.
fn select_shared<A, B>(
  a_rx: A,
  b_rx: B,
  ready: Arc<AtomicUsize>,
  mode: Mode,
  leave: Leave,
) -> (thread::JoinHandle<Option<usize>>, Arc<AtomicBool>)
where
  A: SelectRx<Item = usize> + Send + 'static,
  B: SelectRx<Item = usize> + Send + 'static,
{
  let done = Arc::new(AtomicBool::new(false));
  let done_in = Arc::clone(&done);
  let handle = thread::spawn(move || {
    let mut sel = Select::new(SelectMode::Rr);
    sel.add(&a_rx);
    let slot_b = sel.add(&b_rx);
    ready.fetch_add(1, Ordering::AcqRel);
    let tok = match (mode, leave) {
      (Mode::Block, Leave::Park) => Some(sel.select().expect("parked selector")),
      (Mode::Block, Leave::Timeout) => sel.select_timeout(PEER_PARK).ok(),
      (Mode::Block, Leave::Wake) => Some(sel.select_timeout(WAKE_MAX).expect("woken selector")),
      (Mode::Async, _) => Some(mini_block_on(sel.select_async()).expect("pending selector")),
    };
    let on_b = leave == Leave::Wake;
    let got = tok.map(|tok| {
      assert_eq!(
        tok.slot_idx() == slot_b,
        on_b,
        "selector woke on the wrong stream"
      );
      if on_b {
        tok.recv(&b_rx)
      } else {
        tok.recv(&a_rx)
      }
    });
    done_in.store(true, Ordering::Release);
    got
  });
  (handle, done)
}

/// The cancellation peer: pending in `select_async` until `go` speaks, then
/// drops the future without taking anything.
fn cancel_selector<A, B>(
  a_rx: A,
  b_rx: B,
  ready: Arc<AtomicUsize>,
  go: Rx<mpsc::Ring<usize>>,
) -> (thread::JoinHandle<Option<usize>>, Arc<AtomicBool>)
where
  A: SelectRx<Item = usize> + Send + 'static,
  B: SelectRx<Item = usize> + Send + 'static,
{
  let done = Arc::new(AtomicBool::new(false));
  let done_in = Arc::clone(&done);
  let handle = thread::spawn(move || {
    let mut sel = Select::new(SelectMode::Rr);
    sel.add(&a_rx);
    sel.add(&b_rx);
    ready.fetch_add(1, Ordering::AcqRel);
    {
      // Leaving this block drops the pending future: the cancellation path.
      let mut fut = pin!(sel.select_async());
      let mut cx = Context::from_waker(Waker::noop());
      assert!(fut.as_mut().poll(&mut cx).is_pending());
      go.recv().expect("go");
    }
    done_in.store(true, Ordering::Release);
    None
  });
  (handle, done)
}

/// Runs `round_cnt` rounds on one shared stream: a sleeper parks, a peer
/// leaves by `leave`, and the sleeper must still take the shared item.
fn check_blocking<A>(shared: (impl BlockTx<usize>, A), leave: Leave, round_cnt: usize)
where
  A: SelectRx<Item = usize> + Send + Clone + 'static,
{
  let (a_tx, a_rx) = shared;
  for round in 0..round_cnt {
    let ready = Arc::new(AtomicUsize::new(0));
    let (b_tx, b_rx) = mpsc::bounded_block::<usize>(1);
    let (peer, peer_done) =
      select_shared(a_rx.clone(), b_rx, Arc::clone(&ready), Mode::Block, leave);
    let (sleeper_b_tx, sleeper_b_rx) = mpsc::bounded_block::<usize>(1);
    let (sleeper, sleeper_done) = select_shared(
      a_rx.clone(),
      sleeper_b_rx,
      Arc::clone(&ready),
      Mode::Block,
      Leave::Park,
    );
    wait_parked(&ready);
    if leave == Leave::Wake {
      b_tx.send(PRIVATE_VAL).expect("private send");
    }
    assert!(woke_in_time(&peer_done), "peer hung in round {round}");
    assert_eq!(
      peer.join().expect("peer"),
      (leave == Leave::Wake).then_some(PRIVATE_VAL),
      "peer left the wrong way in round {round}"
    );
    a_tx.send(SHARED_VAL).expect("shared send");
    assert!(
      woke_in_time(&sleeper_done),
      "sleeper lost its wake in round {round}"
    );
    assert_eq!(sleeper.join().expect("sleeper"), Some(SHARED_VAL));
    drop(sleeper_b_tx);
  }
}

/// The async counterpart of [`check_blocking`] for one round: the peer takes
/// its private item, or drops its pending future when `cancel` is set.
fn check_async<A>(shared: (impl AsyncTxOp<usize>, A), cancel: bool)
where
  A: SelectRx<Item = usize> + Send + Clone + 'static,
{
  let (a_tx, a_rx) = shared;
  let ready = Arc::new(AtomicUsize::new(0));
  let (b_tx, b_rx) = mpsc::bounded_async::<usize>(1);
  let (go_tx, go_rx) = mpsc::bounded_block::<usize>(1);
  let (peer, peer_done) = if cancel {
    cancel_selector(a_rx.clone(), b_rx, Arc::clone(&ready), go_rx)
  } else {
    drop(go_rx);
    select_shared(
      a_rx.clone(),
      b_rx,
      Arc::clone(&ready),
      Mode::Async,
      Leave::Wake,
    )
  };
  let (sleeper_b_tx, sleeper_b_rx) = mpsc::bounded_async::<usize>(1);
  let (sleeper, sleeper_done) = select_shared(
    a_rx.clone(),
    sleeper_b_rx,
    Arc::clone(&ready),
    Mode::Async,
    Leave::Park,
  );
  wait_parked(&ready);
  if cancel {
    go_tx.send(PRIVATE_VAL).expect("go");
  } else {
    b_tx.try_send(PRIVATE_VAL).expect("private send");
  }
  assert!(woke_in_time(&peer_done), "peer hung");
  assert_eq!(peer.join().expect("peer"), (!cancel).then_some(PRIVATE_VAL));
  a_tx.try_send(SHARED_VAL).expect("shared send");
  assert!(woke_in_time(&sleeper_done), "sleeper lost its wake");
  assert_eq!(sleeper.join().expect("sleeper"), Some(SHARED_VAL));
  drop(sleeper_b_tx);
}

/// A selector leaving its wait, through its private stream or a timeout,
/// must not disarm a receiver another selector still sleeps on.
#[test]
fn select_shared_receiver_stays_armed_after_a_peer_leaves() {
  check_blocking(mpmc::bounded_block::<usize>(8), Leave::Wake, 1);
  check_blocking(mpmc::unbounded_block::<usize>(), Leave::Wake, 1);
  check_blocking(mpmc::one_block::<usize>(), Leave::Wake, 1);
  check_blocking(
    mpmc::bounded_block::<usize>(8),
    Leave::Timeout,
    TIMEOUT_ROUND_CNT,
  );
}

/// The async counterpart: a peer completing or cancelled while pending must
/// not disarm the stream another task keeps waiting on.
#[test]
fn select_async_shared_receiver_stays_armed_after_a_peer_leaves() {
  check_async(mpmc::bounded_async::<usize>(8), false);
  check_async(mpmc::unbounded_async::<usize>(), true);
}
