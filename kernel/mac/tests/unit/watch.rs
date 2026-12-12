//! Watch-token slot reuse assertions.
//!
//! The token table is private to the crate, so the tests compile only through
//! the `#[path]` include of `src/watch.rs` and keep their private access.
#![expect(
  clippy::disallowed_types,
  reason = "the test counts wakes from a shared waker"
)]

use std::{
  pin::pin,
  sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
  },
  task::{Context, Wake},
};

use hio_slab::GEN_MAX;
use hio_trait::DriverCfg;

use super::*;

/// Builds a directory vnode report carrying `token` and `flag`.
fn dir_ev(token: u64, flag: u32) -> kevent64_s {
  kevent64_s {
    ident: 0,
    filter: EVFILT_VNODE,
    flags: 0,
    fflags: flag,
    data: 0,
    udata: token,
    ext: [0, 0],
  }
}

/// Key a watch token carries.
fn token_key(token: u64) -> ReadyKey {
  ReadyKey::decode(token & !WATCH_UDATA_BIT)
}

#[test]
fn slot_reuse_rejects_stale_token() {
  let mut state = WatchState::new();
  let first = state.alloc(WatchKind::Dir {
    pending_flag: 0,
    err: None,
    waker: None,
    waker_gen: 0,
  });
  assert_ne!(first, u64::MAX);
  assert_eq!(token_key(first), ReadyKey::new(0, 1));

  let mut waker_li = Vec::new();
  state.on_event(&dir_ev(first, NOTE_WRITE), &mut waker_li);
  assert!(matches!(
    state.get_mut(first),
    Some(WatchKind::Dir { pending_flag, .. }) if *pending_flag == NOTE_WRITE
  ));

  assert!(matches!(state.remove(first), Some(WatchKind::Dir { .. })));
  assert!(state.get_mut(first).is_none());
  assert!(state.remove(first).is_none());

  let second = state.alloc(WatchKind::Proc {
    res: None,
    waker: None,
  });
  // The free index is reused with a new generation.
  assert_eq!(token_key(second).idx, token_key(first).idx);
  assert_ne!(second, first);
  assert_eq!(token_key(second), ReadyKey::new(0, 2));

  // A late report of the released generation is ignored.
  state.on_event(&dir_ev(first, NOTE_WRITE), &mut waker_li);
  assert!(matches!(
    state.get_mut(second),
    Some(WatchKind::Proc { res: None, .. })
  ));
  assert!(state.remove(first).is_none());
  assert!(matches!(state.remove(second), Some(WatchKind::Proc { .. })));
}

/// Two waits of one task install indistinguishable wakers, so cancelling the
/// first one must leave the second install in place.
#[test]
fn cancelled_wait_keeps_the_other_install_of_one_task() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let token = driver.inner().borrow_mut().watch.alloc(WatchKind::Dir {
    pending_flag: 0,
    err: None,
    waker: None,
    waker_gen: 0,
  });
  {
    let mut inner = driver.inner().borrow_mut();
    let Some(WatchKind::Dir {
      waker_gen, waker, ..
    }) = inner.watch.get_mut(token)
    else {
      panic!("the allocated slot is a directory watch");
    };
    *waker_gen = 2;
    *waker = Some(Waker::noop().clone());
  }
  // The first wait was cancelled; its install count is older than the live one.
  drop(DirWaitGuard {
    driver: &driver,
    token,
    waker_gen: 1,
  });
  assert!(
    matches!(
      driver.inner().borrow_mut().watch.get_mut(token),
      Some(WatchKind::Dir { waker: Some(_), .. })
    ),
    "a cancelled wait must not clear a concurrent wait's waker"
  );
  // Cancelling the live wait removes exactly its own install.
  drop(DirWaitGuard {
    driver: &driver,
    token,
    waker_gen: 2,
  });
  assert!(matches!(
    driver.inner().borrow_mut().watch.get_mut(token),
    Some(WatchKind::Dir { waker: None, .. })
  ));
}

#[test]
fn slot_wraps_after_last_generation() {
  let mut state = WatchState::with_gen(GEN_MAX);
  let last = state.alloc(WatchKind::Dir {
    pending_flag: 0,
    err: None,
    waker: None,
    waker_gen: 0,
  });
  assert_eq!(token_key(last), ReadyKey::new(0, GEN_MAX));
  assert!(state.get_mut(last).is_some());

  assert!(matches!(state.remove(last), Some(WatchKind::Dir { .. })));
  // The generation wraps instead of retiring the slot, so the next handout
  // reuses index zero under generation one.
  assert!(state.get_mut(last).is_none());

  let next = state.alloc(WatchKind::Proc {
    res: None,
    waker: None,
  });
  assert_eq!(token_key(next), ReadyKey::new(0, 1));
  assert_eq!(state.slot_li.slot_cnt(), 1);
  assert!(state.get_mut(next).is_some());
  assert!(matches!(state.remove(next), Some(WatchKind::Proc { .. })));
}

/// Wakes a parked task and counts the calls.
struct CountWake(Arc<AtomicUsize>);

impl Wake for CountWake {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// A re-poll that switches wakers must replace the parked one, so the next
/// event wakes the current waker and not the stale one.
#[test]
fn re_poll_with_another_waker_replaces_the_parked_waker() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("create the macOS driver");
  let watch = driver
    .dir_watch_open(PathView::new(b"."), WatchFilter::ALL)
    .expect("open the directory watch");
  let stale_cnt = Arc::new(AtomicUsize::new(0));
  let live_cnt = Arc::new(AtomicUsize::new(0));
  let stale_waker = Waker::from(Arc::new(CountWake(Arc::clone(&stale_cnt))));
  let live_waker = Waker::from(Arc::new(CountWake(Arc::clone(&live_cnt))));
  let mut stale_cx = Context::from_waker(&stale_waker);
  let mut live_cx = Context::from_waker(&live_waker);
  let mut out_li = Vec::new();
  {
    let mut fut = pin!(driver.dir_watch_next(&watch, &mut out_li));
    assert!(fut.as_mut().poll(&mut stale_cx).is_pending());
    assert!(fut.as_mut().poll(&mut live_cx).is_pending());
    let mut waker_li = Vec::new();
    driver
      .inner()
      .borrow_mut()
      .watch
      .on_event(&dir_ev(watch.token, NOTE_WRITE), &mut waker_li);
    for waker in waker_li {
      waker.wake();
    }
    assert_eq!(stale_cnt.load(Ordering::Relaxed), 0);
    assert_eq!(live_cnt.load(Ordering::Relaxed), 1);
    assert!(fut.as_mut().poll(&mut stale_cx).is_ready());
  }
  driver
    .dir_watch_close(watch)
    .expect("close the directory watch");
}
