//! Submission-queue and staged-registration assertions of the event loop.
//!
//! The tests stage changes and inspect the loop state directly, so they compile
//! only through the `#[path]` include of `src/kqueue.rs` and keep their private
//! access. The socket fixtures are shared with the `net` unit tests, which
//! exercise the same staged-pair marking from the socket layer.

#[cfg(feature = "net")]
use std::{fs::File, os::fd::OwnedFd, rc::Rc};
use std::{
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  thread,
  time::Instant,
};

#[cfg(feature = "net")]
use hio_reactor::SockReady;
use hio_trait::RemoteWake;
#[cfg(feature = "net")]
use hio_trait::{Domain, SockType};
use libc::{EV_ADD, EV_CLEAR, EV_RECEIPT, EVFILT_READ};

use super::*;

/// Changes that force the chunked flush in the batch tests.
const LARGE_CHANGE_CNT: usize = 140;

/// Time the helper thread waits before it wakes the parked loop.
const ARM_DELAY: Duration = Duration::from_millis(20);

/// Bound the waiting loop gives its helper.
const WAIT_BOUND: Duration = Duration::from_secs(2);

/// Failure message shared by the waits of the receipt test.
const RECEIPT_WAIT: &str = "a receipt must not swallow the wait";

/// Builds a change that only registers an `EVFILT_USER` event.
fn user_change(ident: u64, flag: u16) -> kevent64_s {
  kevent64_s {
    ident,
    filter: EVFILT_USER,
    flags: flag,
    fflags: 0,
    data: 0,
    udata: 0,
    ext: [0, 0],
  }
}

#[test]
fn submit_wait_with_receipt_still_harvests_wake() {
  let (driver, wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  // A receipt makes the kernel skip the scan of the same call, so the change
  // has to be flushed on its own before the wait starts. The receipt travels
  // through the staging helper, which keeps the O(1) receipt count current.
  driver
    .inner
    .borrow_mut()
    .stage_change(user_change(1, EV_ADD | EV_CLEAR | EV_RECEIPT));
  // The helper keeps ringing the loop until a wake was harvested: a wake that
  // lands before the loop resets to idle only turns the next turn into a
  // non-blocking scan that sees no kernel event.
  let armed = Arc::new(AtomicBool::new(false));
  let helper_armed = Arc::clone(&armed);
  // Both sides share one deadline, so the whole test is bounded by
  // `WAIT_BOUND` even when the first turn returns early without an event.
  let deadline = Instant::now() + WAIT_BOUND;
  let helper = thread::spawn(move || {
    while !helper_armed.load(Ordering::Relaxed) && Instant::now() < deadline {
      thread::sleep(ARM_DELAY);
      wake.wake().expect("wake the parked loop");
    }
  });
  // The first turn flushes the receipt whether it blocks or not.
  driver.submit_wait(Some(WAIT_BOUND)).expect(RECEIPT_WAIT);
  assert_eq!(
    driver.pending_change_cnt(),
    0,
    "the receipt must leave the staged list"
  );
  // A turn that only reaped the racing notification counted no event, so keep
  // waiting until one wake event is actually harvested.
  while driver.wake_event_cnt() < 1 && Instant::now() < deadline {
    let left = deadline.saturating_duration_since(Instant::now());
    driver.submit_wait(Some(left)).expect(RECEIPT_WAIT);
  }
  armed.store(true, Ordering::Relaxed);
  helper.join().expect("waking helper");
  assert!(
    driver.wake_event_cnt() >= 1,
    "the wake must still be harvested"
  );
}

#[test]
fn flush_submit_error_preserves_uncommitted_tail() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let mut change_li = Vec::with_capacity(LARGE_CHANGE_CNT);
  // The first change names a dead descriptor, so its chunk is rejected even
  // though the rest of it is valid.
  change_li.push(kevent64_s {
    ident: u64::MAX,
    filter: EVFILT_READ,
    flags: EV_ADD | EV_CLEAR,
    fflags: 0,
    data: 0,
    udata: 0,
    ext: [0, 0],
  });
  change_li.extend((1..LARGE_CHANGE_CNT).map(|idx| user_change(idx as u64 + 1, EV_ADD | EV_CLEAR)));
  driver.inner.borrow_mut().change_li = change_li;
  assert!(
    driver.flush_submit().is_err(),
    "a dead descriptor must fail the flush"
  );
  assert_eq!(
    driver.pending_change_cnt(),
    LARGE_CHANGE_CNT - EVENT_BATCH_CAP,
    "the rejected chunk is consumed and the later chunk stays staged"
  );
}

#[test]
fn submit_wait_large_change_batch() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  driver.inner.borrow_mut().change_li = (1..=LARGE_CHANGE_CNT)
    .map(|ident| user_change(ident as u64, EV_ADD | EV_CLEAR))
    .collect();
  driver
    .submit_wait(Some(Duration::ZERO))
    .expect("a large batch must be flushed before the scan");
  assert_eq!(
    driver.pending_change_cnt(),
    0,
    "the whole batch must reach the kernel"
  );
}

/// Readiness state of one socket a pending registration marks.
#[cfg(feature = "net")]
pub(crate) fn sock_ready() -> Rc<SockReady> {
  Rc::new(SockReady::detached(Domain::V4, SockType::Stream))
}

/// One staged filter of the pair `key` addresses.
#[cfg(feature = "net")]
fn reg_change(ident: u64, filter: i16, key: ReadyKey) -> kevent64_s {
  kevent64_s {
    ident,
    filter,
    flags: EV_ADD | EV_CLEAR,
    fflags: 0,
    data: 0,
    udata: key.encode(),
    ext: [0, 0],
  }
}

/// One pending registration whose last staged filter sits at `end_idx`.
#[cfg(feature = "net")]
pub(crate) fn pending_reg(ready: &Rc<SockReady>, key: ReadyKey, end_idx: usize) -> PendingReg {
  PendingReg {
    key,
    ready: Rc::clone(ready),
    end_idx,
  }
}

#[test]
#[cfg(feature = "net")]
fn split_pair_keeps_its_socket_pending_and_renumbers_the_suffix() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let first = sock_ready();
  let second = sock_ready();
  let first_key = ReadyKey::new(0, 1);
  let second_key = ReadyKey::new(1, 1);
  {
    let mut inner = driver.inner.borrow_mut();
    inner.change_li = vec![
      reg_change(1, EVFILT_READ, first_key),
      reg_change(1, EVFILT_WRITE, first_key),
      reg_change(2, EVFILT_READ, second_key),
      reg_change(2, EVFILT_WRITE, second_key),
    ];
    inner.pending_reg_li = vec![
      pending_reg(&first, first_key, 1),
      pending_reg(&second, second_key, 3),
    ];
  }
  // Only the read filter of the first pair reached the kernel.
  mark_pending_prefix(&mut driver.inner.borrow_mut().pending_reg_li, 1);
  {
    let inner = driver.inner.borrow();
    assert!(
      !first.registered(),
      "a half-submitted pair must not count as registered"
    );
    assert_eq!(
      inner.pending_reg_li.len(),
      2,
      "a half-submitted pair stays pending"
    );
    assert_eq!(
      inner.pending_reg_li[0].end_idx, 0,
      "the surviving write filter is the new front"
    );
    assert_eq!(
      inner.pending_reg_li[1].end_idx, 2,
      "the untouched suffix is renumbered against the new front"
    );
  }
  // The write filter that was left behind now reaches the kernel.
  mark_pending_prefix(&mut driver.inner.borrow_mut().pending_reg_li, 1);
  {
    let inner = driver.inner.borrow();
    assert!(
      first.registered(),
      "the remaining write filter completes the first pair"
    );
    assert!(!second.registered(), "the second pair is still staged");
    assert_eq!(inner.pending_reg_li.len(), 1);
    assert_eq!(
      inner.pending_reg_li[0].end_idx, 1,
      "the second pair moves to the front"
    );
  }
  mark_pending_prefix(&mut driver.inner.borrow_mut().pending_reg_li, 2);
  assert!(
    second.registered(),
    "the second pair marks its socket once fully consumed"
  );
  assert!(
    driver.inner.borrow().pending_reg_li.is_empty(),
    "no registration stays pending"
  );
}

#[test]
#[cfg(feature = "net")]
fn purge_pending_realigns_split_and_intact_pairs() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let first = sock_ready();
  let purged = sock_ready();
  let tail = sock_ready();
  let first_key = ReadyKey::new(0, 1);
  let purged_key = ReadyKey::new(1, 1);
  let tail_key = ReadyKey::new(2, 1);
  {
    let mut inner = driver.inner.borrow_mut();
    // The first socket already lost its read filter to an earlier
    // submission, so only its write filter is still staged.
    inner.change_li = vec![
      reg_change(1, EVFILT_WRITE, first_key),
      reg_change(2, EVFILT_READ, purged_key),
      reg_change(2, EVFILT_WRITE, purged_key),
      reg_change(3, EVFILT_READ, tail_key),
      reg_change(3, EVFILT_WRITE, tail_key),
    ];
    inner.pending_reg_li = vec![
      pending_reg(&first, first_key, 0),
      pending_reg(&purged, purged_key, 2),
      pending_reg(&tail, tail_key, 4),
    ];
  }
  driver.inner.borrow_mut().purge_pending(purged_key);
  {
    let inner = driver.inner.borrow();
    assert_eq!(
      inner.change_li.len(),
      5,
      "a release only tombstones its pair and never shifts the tail"
    );
    assert_eq!(
      inner.pending_reg_li[0].end_idx, 0,
      "the split pair keeps its front"
    );
    assert_eq!(
      inner.pending_reg_li[1].end_idx, 4,
      "the tail registration keeps its index until the tail is compacted"
    );
  }
  // The release only tombstones the pair; the next submission compacts the
  // tail once, so the indices of the other registrations settle here.
  driver.inner.borrow_mut().compact_dead_change();
  {
    let inner = driver.inner.borrow();
    assert_eq!(
      inner.change_li.len(),
      3,
      "both filters of the purged socket leave the staged list"
    );
    assert_eq!(inner.pending_reg_li.len(), 2);
    assert_eq!(inner.pending_reg_li[0].key, first_key);
    assert_eq!(
      inner.pending_reg_li[0].end_idx, 0,
      "a lone write filter stays at the front"
    );
    assert_eq!(inner.pending_reg_li[1].key, tail_key);
    assert_eq!(
      inner.pending_reg_li[1].end_idx, 2,
      "the intact pair moves up behind the split one"
    );
  }
  // The lone write filter still completes its own pair without touching the
  // tail registration.
  mark_pending_prefix(&mut driver.inner.borrow_mut().pending_reg_li, 1);
  assert!(first.registered(), "the split pair still completes");
  assert!(!tail.registered(), "the tail pair is still staged");
  {
    let inner = driver.inner.borrow();
    assert_eq!(inner.pending_reg_li.len(), 1);
    assert_eq!(inner.pending_reg_li[0].end_idx, 1);
  }
  mark_pending_prefix(&mut driver.inner.borrow_mut().pending_reg_li, 2);
  assert!(
    tail.registered(),
    "the re-derived index marks the tail pair"
  );
}

/// A submitted batch marks its sockets through the recorded handles, even
/// when none of their keys is in the readiness table.
///
/// The keys below were never registered, so a decode-then-`lookup` marking
/// path would find no slot and leave every socket unregistered. The recorded
/// `Rc<SockReady>` reaches each socket in O(1) per consumed pair, so the cost
/// stays independent of the staged change count.
#[test]
#[cfg(feature = "net")]
fn mark_registered_marks_without_ready_table_lookup() {
  const PAIR_CNT: usize = 1024;
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let mut ready_li = Vec::with_capacity(PAIR_CNT);
  let mut pending_li = Vec::with_capacity(PAIR_CNT);
  for idx in 0..PAIR_CNT {
    let ready = sock_ready();
    let key = ReadyKey::new(idx as u32, 1);
    let inner = driver.inner.borrow();
    assert!(
      inner.reactor.ready.lookup(key).is_none(),
      "the fixture key must not resolve through the readiness table"
    );
    drop(inner);
    pending_li.push(pending_reg(&ready, key, 2 * idx + 1));
    ready_li.push(ready);
  }
  mark_pending_prefix(&mut pending_li, 2 * PAIR_CNT);
  assert!(pending_li.is_empty(), "the whole batch is consumed");
  assert!(
    ready_li.iter().all(|ready| ready.registered()),
    "every socket must be marked from its recorded handle, not from a lookup"
  );
}

/// Counts every release still queued on this thread.
#[cfg(feature = "net")]
fn queued_release_cnt() -> usize {
  DEFER_RELEASE.with(|queue| queue.len())
}

/// Opens one descriptor for a queued release.
#[cfg(feature = "net")]
fn null_fd() -> OwnedFd {
  File::open("/dev/null")
    .expect("open the null device")
    .into()
}

/// A turn drains only the group of its own loop.
///
/// Another loop keeps a much longer queue here; draining this loop must not
/// walk, purge or close any of those entries, and the other group must still
/// be there for its own turn.
#[test]
#[cfg(feature = "net")]
fn drain_deferred_release_only_takes_its_own_group() {
  const OTHER_CNT: usize = 128;
  let (busy, _busy_wake) = MacDriver::new(&DriverCfg::new()).expect("create the busy driver");
  let (idle, _idle_wake) = MacDriver::new(&DriverCfg::new()).expect("create the idle driver");
  let busy_owner = Rc::downgrade(&busy.inner);
  let idle_owner = Rc::downgrade(&idle.inner);
  for idx in 0..OTHER_CNT {
    defer_release(&busy_owner, ReadyKey::new(idx as u32, 1), null_fd());
  }
  defer_release(&idle_owner, ReadyKey::new(0, 1), null_fd());
  // A staged change of the busy loop must survive the other loop's drain.
  busy.inner.borrow_mut().change_li = vec![reg_change(9, EVFILT_READ, ReadyKey::new(0, 1))];
  assert_eq!(queued_release_cnt(), OTHER_CNT + 1);

  idle.drain_deferred_release();
  assert_eq!(
    queued_release_cnt(),
    OTHER_CNT,
    "only the own release is consumed and the other loop's stay queued"
  );
  assert_eq!(
    busy.inner.borrow().change_li.len(),
    1,
    "the other loop's staged change must not be purged"
  );

  busy.drain_deferred_release();
  assert_eq!(queued_release_cnt(), 0, "the busy group drains later");
}

/// An idle pass that releases a fully tombstoned tail forgets its receipts.
///
/// The buffer is dropped without a submission, so nothing recomputes the
/// receipt count from the remaining changes; the cleanup branch itself must
/// clear it, or a dead `EV_RECEIPT` keeps the flush probe armed forever.
#[test]
#[cfg(feature = "net")]
fn reclaim_idle_resets_receipt_count_of_tombstoned_tail() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  {
    let mut inner = driver.inner.borrow_mut();
    // The capacity clears the idle bound even after the single entry is
    // tombstoned, so the cleanup branch is the one under test.
    inner.change_li = Vec::with_capacity(IDLE_CHANGE_CAP + 1);
    inner.stage_change(user_change(1, EV_ADD | EV_CLEAR | EV_RECEIPT));
    // A release tombstones every staged entry without shifting the tail.
    inner.dead_change_cnt = inner.change_li.len();
    assert_eq!(inner.staged_len(), 0, "the tombstoned tail is not staged");
    assert_eq!(inner.receipt_stage_cnt, 1, "the receipt is still counted");
  }
  driver.reclaim_idle();
  let inner = driver.inner.borrow();
  assert_eq!(
    inner.receipt_stage_cnt, 0,
    "an idle reset must forget receipts that left with the buffer"
  );
  assert!(
    inner.change_li.is_empty(),
    "the idle reset releases the oversized buffer"
  );
}
