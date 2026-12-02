#![cfg(all(target_os = "linux", feature = "watch"))]

//! Integration tests for the `inotify` event stream parser in `hio_linux_sys::watch`.
//!
//! The parser walks kernel event records, so every case feeds it one synthetic
//! record laid out exactly like the kernel reports it.

use hio_linux_sys::watch::LinuxDirWatch;
use hio_trait::{DirEventKind, PathView};
use libc::{IN_CREATE, IN_Q_OVERFLOW};

/// Appends one synthetic `inotify_event` record, padding `name` with NUL
/// bytes exactly as the kernel does.
fn push_event(buf: &mut Vec<u8>, wd: i32, mask: u32, name: &[u8]) {
  // The kernel reports no name bytes for a watch-level event, and pads a
  // child name with its NUL terminator to a four-byte boundary.
  let len = if name.is_empty() {
    0
  } else {
    (name.len() + 1).div_ceil(4) * 4
  };
  buf.extend_from_slice(&(wd as u32).to_ne_bytes());
  buf.extend_from_slice(&mask.to_ne_bytes());
  buf.extend_from_slice(&0u32.to_ne_bytes());
  buf.extend_from_slice(&(len as u32).to_ne_bytes());
  buf.extend_from_slice(name);
  buf.resize(buf.len() + len - name.len(), 0);
}

#[test]
fn parse_inotify_overflow_and_raw_name() {
  let mut buf = Vec::new();
  push_event(&mut buf, -1, IN_Q_OVERFLOW, b"");
  let mut out_li = Vec::new();
  LinuxDirWatch::parse_inotify_buf(&buf, &mut out_li);
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, DirEventKind::Overflow);
  assert!(out_li[0].name.is_empty());

  let raw_name = b"raw_\xff\xfe";
  let mut buf = Vec::new();
  push_event(&mut buf, 1, IN_CREATE, raw_name);
  let mut out_li = Vec::new();
  LinuxDirWatch::parse_inotify_buf(&buf, &mut out_li);
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, DirEventKind::Create);
  assert_eq!(out_li[0].name.as_bytes(), raw_name);
}

/// A removal the kernel performs itself closes the watch instead of leaving it
/// registered on a descriptor number it may reuse.
#[test]
fn kernel_ignored_watch_reports_closed() {
  use std::{env, fs, os::unix::ffi::OsStrExt, process, thread, time::Duration};

  use hio_trait::WatchFilter;

  let dir = env::temp_dir().join(format!("hio-watch-ignore-{}", process::id()));
  let _ = fs::remove_dir_all(&dir);
  fs::create_dir_all(&dir).expect("create watched directory");
  let byte_li = dir.as_os_str().as_bytes().to_vec();
  let watch =
    LinuxDirWatch::open(PathView::new(&byte_li), WatchFilter::ALL).expect("register the watch");
  assert!(!watch.is_closed(), "a fresh watch is live");
  // Removing the tree makes the kernel drop the watch and report `IN_IGNORED`.
  fs::remove_dir_all(&dir).expect("remove watched directory");
  let mut out_li = Vec::new();
  let mut closed = false;
  for _ in 0..100 {
    // A closed handle reports `EBADF`; a live one returns zero or more events.
    if watch.drain_event_li(&mut out_li).is_err() {
      closed = true;
      break;
    }
    if watch.is_closed() {
      closed = true;
      break;
    }
    thread::sleep(Duration::from_millis(5));
  }
  assert!(closed, "the kernel-ignored watch must report closed");
  assert!(
    watch.drain_event_li(&mut out_li).is_err(),
    "a dead watch must keep failing instead of spinning on an empty queue"
  );
}
