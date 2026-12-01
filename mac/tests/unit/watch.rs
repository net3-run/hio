//! Watch-token slot reuse and directory-snapshot diff assertions.
//!
//! The token table and the diff helper are private to the crate, so the tests
//! compile only through the `#[path]` include of `src/watch.rs` and keep
//! their private access.

use std::os::unix::ffi::OsStringExt;

use hio_slab::GEN_MAX;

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

#[test]
fn dir_snapshot_diff_reports_create_and_remove() {
  let prev_li = vec![OsString::from("a"), OsString::from("b")];
  let cur_li = vec![OsString::from("b"), OsString::from("c")];
  let mut out_li = Vec::new();
  assert_eq!(diff_dir_name_li(&prev_li, &cur_li, &mut out_li), 2);
  assert_eq!(out_li[0].kind, DirEventKind::Create);
  assert_eq!(out_li[0].name.as_bytes(), b"c");
  assert_eq!(out_li[1].kind, DirEventKind::Remove);
  assert_eq!(out_li[1].name.as_bytes(), b"a");
}

#[test]
fn dir_diff_handles_empty_snapshot() {
  let mut out_li = Vec::new();
  assert_eq!(diff_dir_name_li(&[], &[], &mut out_li), 0);
  assert!(out_li.is_empty());

  let cur_li = vec![OsString::from("a")];
  assert_eq!(diff_dir_name_li(&[], &cur_li, &mut out_li), 1);
  assert_eq!(out_li[0].kind, DirEventKind::Create);
  assert_eq!(out_li[0].name.as_bytes(), b"a");

  out_li.clear();
  assert_eq!(diff_dir_name_li(&cur_li, &[], &mut out_li), 1);
  assert_eq!(out_li[0].kind, DirEventKind::Remove);
  assert_eq!(out_li[0].name.as_bytes(), b"a");
}

#[test]
fn dir_diff_handles_non_utf8_name() {
  let prev_li = vec![OsString::from_vec(b"a\xff".to_vec())];
  let cur_li = vec![OsString::from_vec(b"b\xfe".to_vec())];
  let mut out_li = Vec::new();
  assert_eq!(diff_dir_name_li(&prev_li, &cur_li, &mut out_li), 2);
  assert_eq!(out_li[0].kind, DirEventKind::Create);
  assert_eq!(out_li[0].name.as_bytes(), b"b\xfe");
  assert_eq!(out_li[1].kind, DirEventKind::Remove);
  assert_eq!(out_li[1].name.as_bytes(), b"a\xff");
}

#[test]
fn slot_retires_after_last_generation() {
  let mut state = WatchState::with_gen(GEN_MAX);
  let last = state.alloc(WatchKind::Dir {
    pending_flag: 0,
    err: None,
    waker: None,
  });
  assert_eq!(token_key(last), ReadyKey::new(0, GEN_MAX));
  assert!(state.get_mut(last).is_some());

  assert!(matches!(state.remove(last), Some(WatchKind::Dir { .. })));
  // The exhausted slot is retired rather than handed out again, so the next
  // handout opens a fresh index.
  assert!(state.get_mut(last).is_none());

  let next = state.alloc(WatchKind::Proc {
    res: None,
    waker: None,
  });
  assert_eq!(token_key(next).idx, 1);
  assert_eq!(state.slot_li.slot_cnt(), 2);
  assert!(state.get_mut(next).is_some());
  assert!(matches!(state.remove(next), Some(WatchKind::Proc { .. })));
}
