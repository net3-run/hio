//! Behavior of the single-core one-shot channel.
//!
//! Each test drives both handles through one ordering of send, poll, close and
//! drop, and tracks a `DropProbe` so a leak or a double drop fails the test
//! instead of passing silently. Every waker is a zero-dependency `RawWaker`
//! probe whose clone, wake and drop calls are counted and can run a re-entrant
//! callback, so the re-entrancy the channel must survive is exercised directly.

#[cfg(panic = "unwind")]
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::{
  cell::Cell,
  future::Future,
  pin::Pin,
  ptr,
  rc::Rc,
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};

use hio_sync::{
  RecvError, TryRecvError,
  oneshot::{Receiver, Sender, channel},
};

/// Panic message of a probe waker configured to panic on wake.
const PROBE_PANIC_MSG: &str = "probe waker asked to panic";
/// Assertion message when a panic-enabled probe waker did not panic.
#[cfg(panic = "unwind")]
const EXPECT_PANIC_MSG: &str = "the probe waker was expected to panic";
/// Assertion message for a value that must be dropped exactly once.
const DROP_ONCE_MSG: &str = "the value must be dropped exactly once";
/// Assertion message for a value that must still be alive.
const LIVE_MSG: &str = "the value must still be alive";
/// Assertion message for a value that must not be dropped yet.
const NO_DROP_MSG: &str = "the value must not be dropped yet";
/// Assertion message for a receiver that must stay pending.
const PENDING_MSG: &str = "the receiver must stay pending";
/// Assertion message for a receiver that must yield the sent value.
const VALUE_MSG: &str = "the receiver must yield the sent value";
/// Assertion message for a channel that must look closed.
const CLOSED_MSG: &str = "the channel must look closed";
/// Assertion message for a sender that must see the closed receiver.
const TX_CLOSED_MSG: &str = "the sender must see the closed receiver";
/// Assertion message for a peer that must be woken exactly once.
const WAKE_ONE_MSG: &str = "the peer must be woken exactly once";
/// Assertion message for a wake that must not happen.
const NO_WAKE_MSG: &str = "no wake must happen";
/// Assertion message for a waker that must be cloned exactly once.
const CLONE_ONE_MSG: &str = "the waker must be cloned exactly once";
/// Assertion message for a send that must succeed.
const SEND_MSG: &str = "the send must succeed";
/// Assertion message for a send that must fail on a closed receiver.
const SEND_CLOSED_MSG: &str = "the send must fail on a closed receiver";
/// Assertion message for an empty non-blocking receive.
const EMPTY_MSG: &str = "the channel must be empty";
/// Assertion message for a resolved closed future.
const CLOSED_FUT_MSG: &str = "the closed future must resolve";
/// Assertion message for a handle that a hook must have consumed.
const CONSUMED_MSG: &str = "the hook must consume the handle";
/// Assertion message for a slot that must hold its receiver.
const SLOT_MSG: &str = "the slot must hold the receiver";
/// Assertion message for a receiver that a hook must have dropped.
const DROPPED_MSG: &str = "the hook must drop the receiver";

/// Panics with `msg` when `cond` is false.
fn ensure(cond: bool, msg: &str) {
  assert!(cond, "{msg}");
}

/// Takes the value out of a receiver poll that must be ready.
fn take_ready<T>(poll: Poll<Result<T, RecvError>>) -> Option<T> {
  if let Poll::Ready(Ok(val)) = poll {
    Some(val)
  } else {
    None
  }
}

// ---------------------------------------------------------------------------
// Tracked value
// ---------------------------------------------------------------------------

/// Counters shared by a [`DropProbe`] and the test that watches it.
struct Shared {
  /// Values currently alive.
  live: Cell<usize>,
  /// Values dropped so far.
  drop_cnt: Cell<usize>,
}

impl Shared {
  /// Creates zeroed counters.
  fn new() -> Rc<Self> {
    Rc::new(Self {
      live: Cell::new(0),
      drop_cnt: Cell::new(0),
    })
  }
}

/// Value whose drop is counted, so a leak or a double drop fails the test.
struct DropProbe {
  /// Counters this value reports to.
  shared: Rc<Shared>,
}

impl DropProbe {
  /// Creates one live value and counts it.
  fn new(shared: &Rc<Shared>) -> Self {
    shared.live.set(shared.live.get() + 1);
    Self {
      shared: Rc::clone(shared),
    }
  }
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.shared.live.set(self.shared.live.get() - 1);
    self.shared.drop_cnt.set(self.shared.drop_cnt.get() + 1);
  }
}

// ---------------------------------------------------------------------------
// Deterministic waker probe
// ---------------------------------------------------------------------------

/// Hook run from the probe waker and passed the stored argument.
type Hook = unsafe fn(*const ());

/// Shared state behind a probed waker.
struct Probe {
  /// Number of times the waker was woken.
  wake_cnt: Cell<usize>,
  /// Number of times a probe waker was dropped.
  drop_cnt: Cell<usize>,
  /// Number of times a probe waker was cloned.
  clone_cnt: Cell<usize>,
  /// Callback run from `clone`.
  clone_hook: Cell<Option<Hook>>,
  /// Callback run from `wake` and `wake_by_ref`.
  wake_hook: Cell<Option<Hook>>,
  /// Callback run from the probe destructor.
  drop_hook: Cell<Option<Hook>>,
  /// Argument passed to every hook.
  arg: Cell<*const ()>,
  /// Makes `wake` panic, which exercises the wake path under unwind.
  panic_on_wake: Cell<bool>,
}

impl Probe {
  /// Creates an idle probe.
  fn new() -> Self {
    Self {
      wake_cnt: Cell::new(0),
      drop_cnt: Cell::new(0),
      clone_cnt: Cell::new(0),
      clone_hook: Cell::new(None),
      wake_hook: Cell::new(None),
      drop_hook: Cell::new(None),
      arg: Cell::new(ptr::null()),
      panic_on_wake: Cell::new(false),
    }
  }

  /// Runs `hook` with the stored argument when the test installed one.
  fn run_hook(hook: &Cell<Option<Hook>>, arg: *const ()) {
    if let Some(func) = hook.get() {
      // SAFETY: the test installs a hook together with an argument that stays
      // valid until the probe waker is dropped.
      unsafe { func(arg) };
    }
  }
}

/// Clones the probe waker.
unsafe fn probe_clone(data: *const ()) -> RawWaker {
  // SAFETY: `data` points to a live `Rc<Probe>` owned by the caller's waker;
  // incrementing the strong count hands the new waker its own count.
  unsafe { Rc::increment_strong_count(data.cast::<Probe>()) };
  // SAFETY: the pointer still owns a live probe for the whole call.
  let probe = unsafe { &*data.cast::<Probe>() };
  probe.clone_cnt.set(probe.clone_cnt.get() + 1);
  Probe::run_hook(&probe.clone_hook, probe.arg.get());
  RawWaker::new(data, &PROBE_VTABLE)
}

/// Wakes the probe waker, consuming one strong reference.
unsafe fn probe_wake(data: *const ()) {
  // SAFETY: `data` owns one strong count of `Rc<Probe>`, which this call
  // consumes.
  let probe = unsafe { Rc::from_raw(data.cast::<Probe>()) };
  probe.wake_cnt.set(probe.wake_cnt.get() + 1);
  ensure(!probe.panic_on_wake.get(), PROBE_PANIC_MSG);
  Probe::run_hook(&probe.wake_hook, probe.arg.get());
}

/// Wakes the probe waker without consuming a strong reference.
unsafe fn probe_wake_ref(data: *const ()) {
  // SAFETY: `data` points to a live `Rc<Probe>` still owned by the caller's
  // waker, so only a shared borrow is formed.
  let probe = unsafe { &*data.cast::<Probe>() };
  probe.wake_cnt.set(probe.wake_cnt.get() + 1);
  ensure(!probe.panic_on_wake.get(), PROBE_PANIC_MSG);
  Probe::run_hook(&probe.wake_hook, probe.arg.get());
}

/// Drops one strong reference of the probe waker.
unsafe fn probe_drop(data: *const ()) {
  // SAFETY: `data` owns one strong count of `Rc<Probe>`, which this call
  // consumes.
  let probe = unsafe { Rc::from_raw(data.cast::<Probe>()) };
  probe.drop_cnt.set(probe.drop_cnt.get() + 1);
  Probe::run_hook(&probe.drop_hook, probe.arg.get());
}

/// Vtable of the probe waker.
static PROBE_VTABLE: RawWakerVTable =
  RawWakerVTable::new(probe_clone, probe_wake, probe_wake_ref, probe_drop);

/// Builds one probe waker and the shared state behind it.
fn probe_waker() -> (Waker, Rc<Probe>) {
  let probe = Rc::new(Probe::new());
  let raw = RawWaker::new(Rc::into_raw(Rc::clone(&probe)).cast::<()>(), &PROBE_VTABLE);
  // SAFETY: the raw waker owns one strong count of `probe` and the vtable
  // functions uphold the `RawWaker` contract.
  let waker = unsafe { Waker::from_raw(raw) };
  (waker, probe)
}

/// Polls `fut` once with `waker`.
fn poll_once<F: Future>(fut: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
  fut.poll(&mut Context::from_waker(waker))
}

// ---------------------------------------------------------------------------
// Re-entrant hook payloads
// ---------------------------------------------------------------------------

/// Slot holding a receiver across a re-entrant hook.
type ReceiverSlot = Cell<Option<Pin<Box<Receiver<DropProbe>>>>>;

/// Context for a hook that drops the receiver stored in its slot.
struct DropReceiverCtx {
  /// Receiver the hook drops.
  slot: ReceiverSlot,
}

/// Drops the receiver stored in the context behind `arg`.
///
/// # Safety
///
/// `arg` must point to a live `DropReceiverCtx` that outlives the probe waker,
/// and the hook must run outside any borrow of its slot.
unsafe fn drop_receiver(arg: *const ()) {
  // SAFETY: the caller upholds the context contract above.
  let ctx = unsafe { &*arg.cast::<DropReceiverCtx>() };
  drop(ctx.slot.take());
}

/// Context for a hook that consumes or drops the stored sender.
struct SenderCtx {
  /// Sender the hook consumes.
  tx: Cell<Option<Sender<DropProbe>>>,
  /// Counters a value sent by the hook reports to.
  shared: Rc<Shared>,
}

/// Drops the sender stored in the context behind `arg`.
///
/// # Safety
///
/// `arg` must point to a live `SenderCtx` that outlives the probe waker, and
/// the hook must run outside any borrow of its slot.
unsafe fn drop_sender(arg: *const ()) {
  // SAFETY: the caller upholds the context contract above.
  let ctx = unsafe { &*arg.cast::<SenderCtx>() };
  drop(ctx.tx.take());
}

/// Sends a fresh probe through the sender stored behind `arg`.
///
/// # Safety
///
/// `arg` must point to a live `SenderCtx` that outlives the probe waker, and
/// the hook must run outside any borrow of its slot.
unsafe fn send_probe(arg: *const ()) {
  // SAFETY: the caller upholds the context contract above.
  let ctx = unsafe { &*arg.cast::<SenderCtx>() };
  let Some(tx) = ctx.tx.take() else {
    return;
  };
  ensure(tx.send(DropProbe::new(&ctx.shared)).is_ok(), SEND_MSG);
}

/// Panics from a probe hook, which exercises a destructor that unwinds.
///
/// # Safety
///
/// The argument is never read.
#[cfg(panic = "unwind")]
unsafe fn panic_hook(_: *const ()) {
  panic!("{PROBE_PANIC_MSG}");
}

// ---------------------------------------------------------------------------
// Send and receive orderings
// ---------------------------------------------------------------------------

#[test]
fn send_then_poll() {
  let shared = Shared::new();
  let (tx, mut rx) = channel();
  ensure(tx.send(DropProbe::new(&shared)).is_ok(), SEND_MSG);
  ensure(shared.live.get() == 1, LIVE_MSG);
  let (waker, probe) = probe_waker();
  let val = take_ready(poll_once(Pin::new(&mut rx), &waker)).expect(VALUE_MSG);
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(shared.drop_cnt.get() == 0, NO_DROP_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
}

#[test]
fn poll_then_send() {
  let shared = Shared::new();
  let (tx, mut rx) = channel();
  let (waker, probe) = probe_waker();
  ensure(
    matches!(poll_once(Pin::new(&mut rx), &waker), Poll::Pending),
    PENDING_MSG,
  );
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(tx.send(DropProbe::new(&shared)).is_ok(), SEND_MSG);
  ensure(probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  let val = take_ready(poll_once(Pin::new(&mut rx), &waker)).expect(VALUE_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
}

#[test]
fn send_then_drop_receiver_unread() {
  let shared = Shared::new();
  let (tx, rx) = channel();
  ensure(tx.send(DropProbe::new(&shared)).is_ok(), SEND_MSG);
  ensure(shared.live.get() == 1, LIVE_MSG);
  drop(rx);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
}

#[test]
fn send_wakes_receiver_drop() {
  let shared = Shared::new();
  let (tx, rx) = channel();
  let (waker, probe) = probe_waker();
  let ctx = DropReceiverCtx {
    slot: Cell::new(Some(Box::pin(rx))),
  };
  probe.wake_hook.set(Some(drop_receiver));
  probe.arg.set(ptr::from_ref(&ctx).cast());
  {
    let mut fut = ctx.slot.take().expect(SLOT_MSG);
    ensure(
      matches!(poll_once(fut.as_mut(), &waker), Poll::Pending),
      PENDING_MSG,
    );
    ctx.slot.set(Some(fut));
  }
  ensure(tx.send(DropProbe::new(&shared)).is_ok(), SEND_MSG);
  ensure(probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(ctx.slot.take().is_none(), DROPPED_MSG);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
}

#[test]
fn drop_sender_then_poll() {
  let (tx, mut rx) = channel::<DropProbe>();
  let (waker, probe) = probe_waker();
  drop(tx);
  ensure(
    matches!(rx.try_recv(), Err(TryRecvError::Closed)),
    CLOSED_MSG,
  );
  ensure(
    matches!(
      poll_once(Pin::new(&mut rx), &waker),
      Poll::Ready(Err(RecvError))
    ),
    CLOSED_MSG,
  );
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);
}

#[test]
fn drop_sender_wakes_poll() {
  let (tx, mut rx) = channel::<DropProbe>();
  let (waker, probe) = probe_waker();
  ensure(
    matches!(poll_once(Pin::new(&mut rx), &waker), Poll::Pending),
    PENDING_MSG,
  );
  drop(tx);
  ensure(probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(
    matches!(
      poll_once(Pin::new(&mut rx), &waker),
      Poll::Ready(Err(RecvError))
    ),
    CLOSED_MSG,
  );
}

// ---------------------------------------------------------------------------
// Close orderings
// ---------------------------------------------------------------------------

#[test]
fn close_before_send() {
  let shared = Shared::new();
  let (mut tx, mut rx) = channel();
  let (waker, probe) = probe_waker();
  let mut closed = tx.closed();
  ensure(
    matches!(poll_once(Pin::new(&mut closed), &waker), Poll::Pending),
    PENDING_MSG,
  );
  rx.close();
  ensure(probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(
    matches!(poll_once(Pin::new(&mut closed), &waker), Poll::Ready(())),
    CLOSED_FUT_MSG,
  );
  drop(closed);
  ensure(tx.is_closed(), TX_CLOSED_MSG);
  let back = tx.send(DropProbe::new(&shared)).expect_err(SEND_CLOSED_MSG);
  ensure(shared.live.get() == 1, LIVE_MSG);
  ensure(shared.drop_cnt.get() == 0, NO_DROP_MSG);
  drop(back);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
}

#[test]
fn send_before_close() {
  let shared = Shared::new();
  let (tx, mut rx) = channel();
  ensure(tx.send(DropProbe::new(&shared)).is_ok(), SEND_MSG);
  rx.close();
  let val = rx.try_recv().expect(VALUE_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);

  let shared = Shared::new();
  let (tx, mut rx) = channel();
  ensure(tx.send(DropProbe::new(&shared)).is_ok(), SEND_MSG);
  rx.close();
  let (waker, probe) = probe_waker();
  let val = take_ready(poll_once(Pin::new(&mut rx), &waker)).expect(VALUE_MSG);
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
}

#[test]
fn closed_after_close_resolves() {
  let (mut tx, mut rx) = channel::<DropProbe>();
  rx.close();
  let (waker, _) = probe_waker();
  let mut closed = tx.closed();
  ensure(
    matches!(poll_once(Pin::new(&mut closed), &waker), Poll::Ready(())),
    CLOSED_FUT_MSG,
  );
  drop(closed);
  ensure(tx.is_closed(), TX_CLOSED_MSG);
}

#[test]
fn try_recv_state() {
  let shared = Shared::new();
  let (tx, mut rx) = channel();
  ensure(matches!(rx.try_recv(), Err(TryRecvError::Empty)), EMPTY_MSG);
  ensure(tx.send(DropProbe::new(&shared)).is_ok(), SEND_MSG);
  let val = rx.try_recv().expect(VALUE_MSG);
  drop(val);
  ensure(
    matches!(rx.try_recv(), Err(TryRecvError::Closed)),
    CLOSED_MSG,
  );
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
}

// ---------------------------------------------------------------------------
// Re-entrant hooks and drop while polling
// ---------------------------------------------------------------------------

#[test]
fn drop_receiver_while_polling() {
  let (mut tx, mut rx) = channel::<DropProbe>();
  let (rx_waker, rx_probe) = probe_waker();
  let (tx_waker, tx_probe) = probe_waker();
  let mut closed = tx.closed();
  ensure(
    matches!(poll_once(Pin::new(&mut closed), &tx_waker), Poll::Pending),
    PENDING_MSG,
  );
  ensure(
    matches!(poll_once(Pin::new(&mut rx), &rx_waker), Poll::Pending),
    PENDING_MSG,
  );
  drop(rx);
  ensure(tx_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(rx_probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(rx_probe.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(
    matches!(poll_once(Pin::new(&mut closed), &tx_waker), Poll::Ready(())),
    CLOSED_FUT_MSG,
  );
  drop(closed);
  ensure(tx.is_closed(), TX_CLOSED_MSG);
}

#[test]
fn clone_hook_on_receiver() {
  let shared = Shared::new();
  let (tx, mut rx) = channel();
  let ctx = SenderCtx {
    tx: Cell::new(Some(tx)),
    shared: Rc::clone(&shared),
  };
  let (waker, probe) = probe_waker();
  probe.clone_hook.set(Some(send_probe));
  probe.arg.set(ptr::from_ref(&ctx).cast());
  let val = take_ready(poll_once(Pin::new(&mut rx), &waker)).expect(VALUE_MSG);
  ensure(probe.clone_cnt.get() == 1, CLONE_ONE_MSG);
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  ensure(shared.live.get() == 1, LIVE_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
}

#[test]
fn drop_hook_on_receiver() {
  let (tx, mut rx) = channel::<DropProbe>();
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let ctx = SenderCtx {
    tx: Cell::new(Some(tx)),
    shared: Shared::new(),
  };
  ensure(
    matches!(poll_once(Pin::new(&mut rx), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  old_probe.drop_hook.set(Some(drop_sender));
  old_probe.arg.set(ptr::from_ref(&ctx).cast());
  ensure(
    matches!(
      poll_once(Pin::new(&mut rx), &new_waker),
      Poll::Ready(Err(RecvError))
    ),
    CLOSED_MSG,
  );
  ensure(new_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  // The waker outlives the context, so disarm the hook before it drops.
  old_probe.drop_hook.set(None);
}

#[test]
fn clone_hook_on_closed() {
  let (mut tx, rx) = channel::<DropProbe>();
  let ctx = DropReceiverCtx {
    slot: Cell::new(Some(Box::pin(rx))),
  };
  let (waker, probe) = probe_waker();
  probe.clone_hook.set(Some(drop_receiver));
  probe.arg.set(ptr::from_ref(&ctx).cast());
  let mut closed = tx.closed();
  ensure(
    matches!(poll_once(Pin::new(&mut closed), &waker), Poll::Ready(())),
    CLOSED_FUT_MSG,
  );
  ensure(probe.wake_cnt.get() == 0, NO_WAKE_MSG);
  ensure(ctx.slot.take().is_none(), DROPPED_MSG);
  drop(closed);
  ensure(tx.is_closed(), TX_CLOSED_MSG);
}

#[test]
fn drop_hook_on_closed() {
  let (mut tx, rx) = channel::<DropProbe>();
  let (old_waker, old_probe) = probe_waker();
  let (new_waker, new_probe) = probe_waker();
  let ctx = DropReceiverCtx {
    slot: Cell::new(Some(Box::pin(rx))),
  };
  let mut closed = tx.closed();
  ensure(
    matches!(poll_once(Pin::new(&mut closed), &old_waker), Poll::Pending),
    PENDING_MSG,
  );
  old_probe.drop_hook.set(Some(drop_receiver));
  old_probe.arg.set(ptr::from_ref(&ctx).cast());
  ensure(
    matches!(
      poll_once(Pin::new(&mut closed), &new_waker),
      Poll::Ready(())
    ),
    CLOSED_FUT_MSG,
  );
  ensure(new_probe.wake_cnt.get() == 1, WAKE_ONE_MSG);
  ensure(ctx.slot.take().is_none(), DROPPED_MSG);
  drop(closed);
  ensure(tx.is_closed(), TX_CLOSED_MSG);
  // The waker outlives the context, so disarm the hook before it drops.
  old_probe.drop_hook.set(None);
}

// ---------------------------------------------------------------------------
// Unwind safety
// ---------------------------------------------------------------------------

#[cfg(panic = "unwind")]
#[test]
fn wake_panic_in_send() {
  let shared = Shared::new();
  let (tx, mut rx) = channel();
  let (waker, probe) = probe_waker();
  ensure(
    matches!(poll_once(Pin::new(&mut rx), &waker), Poll::Pending),
    PENDING_MSG,
  );
  probe.panic_on_wake.set(true);
  let result = catch_unwind(AssertUnwindSafe(|| tx.send(DropProbe::new(&shared))));
  ensure(result.is_err(), EXPECT_PANIC_MSG);
  ensure(shared.live.get() == 1, LIVE_MSG);
  let val = rx.try_recv().expect(VALUE_MSG);
  drop(val);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
}

#[cfg(panic = "unwind")]
#[test]
fn wake_panic_in_close() {
  let (mut tx, mut rx) = channel::<DropProbe>();
  let (waker, probe) = probe_waker();
  let mut closed = tx.closed();
  ensure(
    matches!(poll_once(Pin::new(&mut closed), &waker), Poll::Pending),
    PENDING_MSG,
  );
  probe.panic_on_wake.set(true);
  let result = catch_unwind(AssertUnwindSafe(|| rx.close()));
  ensure(result.is_err(), EXPECT_PANIC_MSG);
  drop(closed);
  ensure(tx.is_closed(), TX_CLOSED_MSG);
  ensure(
    tx.send(DropProbe::new(&Shared::new())).is_err(),
    SEND_CLOSED_MSG,
  );
}

#[cfg(panic = "unwind")]
#[test]
fn unread_value_survives_waker_drop_panic() {
  let shared = Shared::new();
  let (tx, mut rx) = channel();
  let ctx = SenderCtx {
    tx: Cell::new(Some(tx)),
    shared: Rc::clone(&shared),
  };
  let (waker, probe) = probe_waker();
  // The clone hook sends the value, and the stored clone then panics when the
  // receiver drops it, unwinding out of the middle of the receive.
  probe.clone_hook.set(Some(send_probe));
  probe.drop_hook.set(Some(panic_hook));
  probe.arg.set(ptr::from_ref(&ctx).cast());
  let result = catch_unwind(AssertUnwindSafe(|| poll_once(Pin::new(&mut rx), &waker)));
  ensure(result.is_err(), EXPECT_PANIC_MSG);
  ensure(ctx.tx.take().is_none(), CONSUMED_MSG);
  ensure(shared.drop_cnt.get() == 1, DROP_ONCE_MSG);
  ensure(shared.live.get() == 0, DROP_ONCE_MSG);
  // The local waker outlives the context, so disarm the hook before it drops.
  probe.drop_hook.set(None);
}
