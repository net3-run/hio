//! Reference accounting of the cross-thread root waker under a real thread.

use std::{sync::Mutex, thread};

use hio_trait::IoResult;

use super::*;
use crate::task::current_owner_id;

/// Wake source that only reports success, so a test never blocks on a loop.
#[derive(Clone)]
struct CountingWake;

impl RemoteWake for CountingWake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

/// Wake hook that owns one root waker and drops it when the hook drops.
struct WakerHook {
  /// Waker released together with the hook payload.
  waker: Mutex<Option<Waker>>,
}

impl Clone for WakerHook {
  fn clone(&self) -> Self {
    let waker = self
      .waker
      .lock()
      .unwrap_or_else(|poison| poison.into_inner())
      .clone();
    Self {
      waker: Mutex::new(waker),
    }
  }
}

impl RemoteWake for WakerHook {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

/// A hook destructor dropping a local waker must release a local count,
/// because the close has not converted it into a strong count yet.
#[test]
fn close_drops_hook_waker_while_still_open() {
  let root = RootWake::new(current_owner_id(), CountingWake);
  let waker = root.waker();
  assert_eq!(root.sig.owner.local_cnt.get(), 1);
  root.set_wake(WakerHook {
    waker: Mutex::new(Some(waker)),
  });
  root.close();
  assert_eq!(root.sig.owner.local_cnt.get(), 0);
  assert_eq!(root.sig.escaped.load(Ordering::Acquire), CLOSED_BIT);
}

/// A local waker released on another thread after the owner handle is gone
/// must find the converted strong count and free the signal exactly once.
#[test]
#[expect(
  clippy::disallowed_methods,
  reason = "the test releases a waker on a real thread to exercise the cross-core path"
)]
fn late_foreign_wake_and_drop_after_close() {
  let root = RootWake::new(current_owner_id(), CountingWake);
  let waker = root.waker();
  // Closing converts the surviving local reference into a strong count, so
  // the waker keeps the signal reachable after the owner handle is gone.
  root.close();
  drop(root);
  thread::spawn(move || {
    waker.wake_by_ref();
    drop(waker);
  })
  .join()
  .unwrap();
}

/// Local increments must drain the foreign releases, keeping the local
/// count and `escaped` far below the close bit.
#[test]
#[expect(
  clippy::disallowed_methods,
  reason = "the test drops the waker list on a real thread to exercise the cross-core path"
)]
fn local_increment_drains_escaped_count() {
  let root = RootWake::new(current_owner_id(), CountingWake);
  let cnt = ESCAPE_RECLAIM_THRESHOLD as usize;
  let mut waker_li = Vec::with_capacity(cnt);
  for _ in 0..cnt {
    waker_li.push(root.waker());
  }
  assert_eq!(root.sig.owner.local_cnt.get(), ESCAPE_RECLAIM_THRESHOLD);
  assert_eq!(root.sig.escaped.load(Ordering::Acquire), 0);
  thread::spawn(move || drop(waker_li)).join().unwrap();
  assert_eq!(root.sig.owner.local_cnt.get(), ESCAPE_RECLAIM_THRESHOLD);
  assert_eq!(
    root.sig.escaped.load(Ordering::Acquire),
    ESCAPE_RECLAIM_THRESHOLD
  );
  // The next local reference crosses the drain mark and folds the foreign
  // releases back into the local count.
  let waker = root.waker();
  assert_eq!(root.sig.owner.local_cnt.get(), 1);
  assert_eq!(root.sig.escaped.load(Ordering::Acquire), 0);
  drop(waker);
  assert_eq!(root.sig.owner.local_cnt.get(), 0);
}
