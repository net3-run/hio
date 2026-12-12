//! Unit tests of the `InotifyMux` waker lifecycle.

use std::{
  cell::Cell,
  env, fs,
  path::{Path, PathBuf},
  pin::Pin,
  process, ptr,
  task::{Context, Poll, RawWaker, RawWakerVTable, Waker},
};

use libc::{IN_CREATE, IN_Q_OVERFLOW};

use super::*;

/// Scratch directory created for one watch and removed when the test returns.
struct TempDir(PathBuf);

impl TempDir {
  /// Creates an empty directory named after `tag` and the test process.
  fn new(tag: &str) -> Self {
    let dir = env::temp_dir().join(format!("hio-watch-mux-{}-{tag}", process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create the watched directory");
    Self(dir)
  }

  /// Path view of the directory bytes the watch registers.
  fn view(&self) -> PathView<'_> {
    PathView::new(self.0.as_os_str().as_encoded_bytes())
  }

  /// Path of a child file inside the directory.
  fn child(&self) -> PathBuf {
    self.0.join("created")
  }
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.0);
  }
}

/// Counter a test waker bumps on every wake.
type WakeCnt = Cell<usize>;

static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop_none);

/// Builds a waker that increments `cnt` on every wake.
///
/// The waker borrows `cnt`, so the caller keeps the cell alive past every
/// handle.
fn count_waker(cnt: &WakeCnt) -> Waker {
  let data = ptr::from_ref(cnt).cast::<()>();
  // SAFETY: the vtable only casts the pointer back to the same `WakeCnt` and
  // never frees it.
  unsafe { Waker::from_raw(RawWaker::new(data, &VTABLE)) }
}

unsafe fn clone(data: *const ()) -> RawWaker {
  RawWaker::new(data, &VTABLE)
}

unsafe fn wake(data: *const ()) {
  // SAFETY: `count_waker` only builds handles over a live `WakeCnt`.
  let cnt = unsafe { &*data.cast::<WakeCnt>() };
  cnt.set(cnt.get() + 1);
}

unsafe fn wake_by_ref(data: *const ()) {
  // SAFETY: same as `wake`; the handle stays owned by the caller.
  unsafe { wake(data) }
}

unsafe fn drop_none(_data: *const ()) {}

/// Polls `fut` once with `waker`.
fn poll_once<F: Future>(fut: Pin<&mut F>, waker: &Waker) -> Poll<F::Output> {
  fut.poll(&mut Context::from_waker(waker))
}

/// Borrows the waker one watch parked, absent when the wait is not parked.
///
/// `None` is the expected state of a cancelled or completed wait.
fn parked(watch: &LinuxDirWatch) -> bool {
  watch
    .mux
    .state
    .borrow()
    .watch_of
    .get(&watch.id)
    .is_some_and(|entry| entry.waker.is_some())
}

/// A cancelled wait must clear its waker and the poller handoff must reach the
/// surviving sibling instead of a dead one.
#[test]
fn cancelled_wait_clears_its_waker_and_poller_hands_off() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir_a = TempDir::new("a");
  let dir_b = TempDir::new("b");
  let dir_c = TempDir::new("c");
  let _watch_a = mux
    .add_watch(dir_a.view(), WatchFilter::ALL)
    .expect("watch a");
  let watch_b = mux
    .add_watch(dir_b.view(), WatchFilter::ALL)
    .expect("watch b");
  let watch_c = mux
    .add_watch(dir_c.view(), WatchFilter::ALL)
    .expect("watch c");

  // Task A holds exclusive kernel-poll leadership, like a poller parked on the
  // shared descriptor.
  let poller = mux.try_claim_poller().expect("the first claim wins");

  let b_cnt = WakeCnt::new(0);
  let b_waker = count_waker(&b_cnt);
  let mut fut_b = Box::pin(watch_b.wait_ready());
  assert!(poll_once(fut_b.as_mut(), &b_waker).is_pending());
  assert!(parked(&watch_b), "the wait must register its waker");
  drop(fut_b);
  assert!(
    !parked(&watch_b),
    "cancelling the wait must clear its waker so the handoff cannot wake a dead task"
  );

  let c_cnt = WakeCnt::new(0);
  let c_waker = count_waker(&c_cnt);
  let mut fut_c = Box::pin(watch_c.wait_ready());
  assert!(poll_once(fut_c.as_mut(), &c_waker).is_pending());
  // Releasing leadership must reach the only live waiter.
  drop(poller);
  assert_eq!(
    c_cnt.get(),
    1,
    "the poller handoff must wake the live sibling"
  );
  assert!(
    matches!(poll_once(fut_c.as_mut(), &c_waker), Poll::Ready(Ok(()))),
    "the woken sibling must observe the opened leadership"
  );
  drop(fut_c);

  // The surviving watch drains the event its own directory produced.
  let child = dir_c.child();
  fs::write(&child, b"x").expect("create the child file");
  let mut out_li = Vec::new();
  let n = watch_c
    .drain_event_li(&mut out_li)
    .expect("the surviving watch must still receive events");
  assert!(n > 0, "the created file must be reported");
  assert!(
    out_li.iter().any(|ev| ev.kind == DirEventKind::Create
      && ev.name.as_bytes() == child.file_name().unwrap().as_encoded_bytes()),
    "the event must name the created file"
  );
}

/// Waker whose destructor closes the watched handle synchronously.
///
/// A replaced waker dropped while the state is borrowed would make that close
/// panic on `borrow_mut`, so this proves the replacement leaves the borrow.
struct Reenter {
  /// Watch the destructor closes, kept alive by the test.
  watch: *const LinuxDirWatch,
}

static REENTER_VTABLE: RawWakerVTable =
  RawWakerVTable::new(reenter_clone, noop_wake, noop_wake_by_ref, reenter_drop);

/// Builds a waker whose last handle closes `watch` when dropped.
fn reenter_waker(re: &Reenter) -> Waker {
  let data = ptr::from_ref(re).cast::<()>();
  // SAFETY: the vtable casts the pointer back to the same live `Reenter`.
  unsafe { Waker::from_raw(RawWaker::new(data, &REENTER_VTABLE)) }
}

unsafe fn reenter_clone(data: *const ()) -> RawWaker {
  RawWaker::new(data, &REENTER_VTABLE)
}

unsafe fn noop_wake(_data: *const ()) {}

unsafe fn noop_wake_by_ref(_data: *const ()) {}

unsafe fn reenter_drop(data: *const ()) {
  // SAFETY: `reenter_waker` only builds handles over a live `Reenter`, whose
  // watch outlives every handle.
  let watch = unsafe { &*(*data.cast::<Reenter>()).watch };
  watch.close();
}

/// The waker one wait replaces must drop outside the state borrow.
#[test]
fn replaced_waker_drops_outside_the_state_borrow() {
  let mux = Rc::new(InotifyMux::open().expect("open the multiplexer"));
  let dir = TempDir::new("replace");
  let watch = mux.add_watch(dir.view(), WatchFilter::ALL).expect("watch");
  let poller = mux.try_claim_poller().expect("claim the poller");
  let re = Reenter {
    watch: &raw const watch,
  };

  let mut fut = Box::pin(watch.wait_ready());
  let first = reenter_waker(&re);
  assert!(poll_once(fut.as_mut(), &first).is_pending());
  assert!(
    !watch.is_closed(),
    "installing the first waker must not close the watch"
  );
  // The second poll replaces the parked reenter waker; its destructor runs
  // after the state borrow ends instead of panicking inside the replace.
  let _keep_first = first;
  assert!(poll_once(fut.as_mut(), Waker::noop()).is_pending());
  assert!(
    watch.is_closed(),
    "the replaced waker destructor must have closed the watch"
  );
  drop(fut);
  drop(poller);
  assert!(
    Path::new(&dir.0).exists(),
    "the directory outlives the watch"
  );
}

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

/// The record walker decodes overflow records and exposes raw name bytes.
#[test]
fn parse_inotify_overflow_and_raw_name() {
  let mut buf = Vec::new();
  push_event(&mut buf, -1, IN_Q_OVERFLOW, b"");
  let mut out_li = Vec::new();
  parse_inotify_each(&buf, |_wd, _mask, ev| out_li.extend(ev));
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, DirEventKind::Overflow);
  assert!(out_li[0].name.is_empty());

  let raw_name = b"raw_\xff\xfe";
  let mut buf = Vec::new();
  push_event(&mut buf, 1, IN_CREATE, raw_name);
  let mut out_li = Vec::new();
  parse_inotify_each(&buf, |_wd, _mask, ev| out_li.extend(ev));
  assert_eq!(out_li.len(), 1);
  assert_eq!(out_li[0].kind, DirEventKind::Create);
  assert_eq!(out_li[0].name.as_bytes(), raw_name);
}
