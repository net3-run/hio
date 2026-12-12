#![cfg(all(target_os = "macos", feature = "watch"))]
#![expect(
  clippy::disallowed_types,
  reason = "integration tests share process-wide fixtures across threads with a lock and counters"
)]

//! Integration tests for [`WatchDriver`] on macOS (`EVFILT_VNODE`, `EVFILT_PROC`, pipes).

#![expect(
  clippy::disallowed_methods,
  reason = "the test crosses a real thread boundary to exercise the cross-core wake and process path"
)]
use std::{
  env, fs, io,
  os::fd::{AsRawFd, FromRawFd, OwnedFd},
  path::PathBuf,
  process::{self, Command, Stdio},
  sync::{
    Arc,
    atomic::{AtomicU64, AtomicUsize, Ordering},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
  time::{Duration, Instant},
};

use hio_exec::{Executor, sleep};
use hio_mac::MacDriver;
use hio_trait::{DriverCfg, IoDriver, ProcExitStatus, RawPollKind, WatchDriver, WatchFilter};
use libc::{F_SETFD, F_SETFL, FD_CLOEXEC, O_NONBLOCK, SIGKILL, fcntl, kill, pipe, read, write};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir {
  dir: PathBuf,
}

impl TempDir {
  fn new(tag: &str) -> Self {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("hio_mac_watch_{}_{tag}_{seq}", process::id()));
    fs::create_dir_all(&dir).expect("create temp dir");
    Self { dir }
  }
}

impl Drop for TempDir {
  fn drop(&mut self) {
    let _ = fs::remove_dir_all(&self.dir);
  }
}

fn make_nonblock_pipe() -> (OwnedFd, OwnedFd) {
  let mut pipe_fd = [0; 2];
  // SAFETY: `pipe_fd` holds 2 writable `c_int` slots.
  assert_eq!(unsafe { pipe(pipe_fd.as_mut_ptr()) }, 0);
  // SAFETY: fresh pipe fds.
  let rd = unsafe { OwnedFd::from_raw_fd(pipe_fd[0]) };
  // SAFETY: fresh pipe fds.
  let wr = unsafe { OwnedFd::from_raw_fd(pipe_fd[1]) };
  for fd in [rd.as_raw_fd(), wr.as_raw_fd()] {
    // SAFETY: live pipe fd.
    unsafe {
      assert!(fcntl(fd, F_SETFD, FD_CLOEXEC) >= 0);
      assert!(fcntl(fd, F_SETFL, O_NONBLOCK) >= 0);
    }
  }
  (rd, wr)
}

#[test]
fn proc_wait_exit_code_sigkill_and_esrch_race() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::new(driver);

  exec.block_on(async {
    // 1. Clean non-zero exit code.
    let mut child = Command::new("/bin/sh")
      .args(["-c", "exit 42"])
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()
      .expect("spawn exit 42");
    let st = exec
      .driver()
      .proc_wait_exit(child.id())
      .await
      .expect("wait exit 42");
    let _ = child.wait();
    assert_eq!(st, ProcExitStatus::Exited(42));

    // 2. Terminated via SIGKILL -> Signaled(9).
    let mut sleeper = Command::new("/bin/sleep")
      .arg("10")
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()
      .expect("spawn sleep");
    let spid = sleeper.id();
    let driver_ref = exec.driver();
    let wait_fut = driver_ref.proc_wait_exit(spid);
    exec.spawn(async move {
      sleep(Duration::from_millis(20)).await;
      // SAFETY: killing child spawned in this test.
      unsafe {
        let _ = kill(spid as libc::pid_t, SIGKILL);
      }
    });
    let st2 = wait_fut.await.expect("wait sigkill");
    let _ = sleeper.wait();
    assert_eq!(st2, ProcExitStatus::Signaled(SIGKILL));

    // 3. Process exits BEFORE kevent64(EVFILT_PROC) registration -> ESRCH fallback reaps it.
    let mut fast = Command::new("/usr/bin/true")
      .stdout(Stdio::null())
      .stderr(Stdio::null())
      .spawn()
      .expect("spawn true");
    let fpid = fast.id();
    thread::sleep(Duration::from_millis(120));
    let st3 = exec
      .driver()
      .proc_wait_exit(fpid)
      .await
      .expect("wait pre-exited race");
    let _ = fast.wait();
    assert_eq!(st3, ProcExitStatus::Exited(0));
  });
}

#[test]
fn dir_watch_vnode_dirty() {
  let tmp = TempDir::new("dir");
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::new(driver);

  exec.block_on(async {
    let watch = exec
      .driver()
      .dir_watch_open(vp(&tmp.dir), WatchFilter::ALL)
      .expect("open dir watch");
    let file_path = tmp.dir.join("hello.txt");
    let fp_clone = file_path.clone();
    thread::spawn(move || {
      thread::sleep(Duration::from_millis(25));
      fs::write(&fp_clone, b"abc").expect("write file");
    });

    let mut ev_li = Vec::new();
    let cnt = exec
      .driver()
      .dir_watch_next(&watch, &mut ev_li)
      .await
      .expect("dir watch next");
    assert!(cnt >= 1);
    assert!(ev_li.iter().all(|e| e.name.is_empty()));
    exec.driver().dir_watch_close(watch).expect("close watch");
  });
}

/// Wakes a parked task and counts the calls.
struct CountWake(Arc<AtomicUsize>);

impl Wake for CountWake {
  fn wake(self: Arc<Self>) {
    self.0.fetch_add(1, Ordering::Relaxed);
  }
}

/// Two waits of one task share a wake target but own distinct installs, so
/// cancelling one must leave the other woken by the next kernel report.
#[test]
fn cancelled_concurrent_dir_wait_keeps_the_other_waker() {
  let tmp = TempDir::new("concurrent");
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let watch = driver
    .dir_watch_open(vp(&tmp.dir), WatchFilter::ALL)
    .expect("open dir watch");

  let wake_cnt = Arc::new(AtomicUsize::new(0));
  let waker = Waker::from(Arc::new(CountWake(Arc::clone(&wake_cnt))));
  let mut cx = Context::from_waker(&waker);
  let mut out_a = Vec::new();
  let mut out_b = Vec::new();
  let mut first = Box::pin(driver.dir_watch_next(&watch, &mut out_a));
  let mut second = Box::pin(driver.dir_watch_next(&watch, &mut out_b));
  assert!(first.as_mut().poll(&mut cx).is_pending());
  assert!(second.as_mut().poll(&mut cx).is_pending());
  // The first wait is cancelled; the second still owns the live install.
  drop(first);
  fs::write(tmp.dir.join("seen"), b"x").expect("write the watched file");

  let deadline = Instant::now() + Duration::from_secs(2);
  while wake_cnt.load(Ordering::Relaxed) == 0 && Instant::now() < deadline {
    driver
      .submit_wait(Some(Duration::from_millis(20)))
      .expect("drive the macOS loop");
  }
  assert!(
    wake_cnt.load(Ordering::Relaxed) > 0,
    "the surviving wait must still be woken after its peer was cancelled"
  );
  assert!(
    matches!(second.as_mut().poll(&mut cx), Poll::Ready(Ok(cnt)) if cnt >= 1),
    "the surviving wait observes the directory change"
  );
  drop(second);
  driver.dir_watch_close(watch).expect("close dir watch");
}

/// A close through another loop is rejected, and the consumed handle is
/// released by its owning loop on drop so the owner can register again.
#[test]
fn foreign_dir_watch_close_is_rejected() {
  let tmp = TempDir::new("foreign");
  let (owner, _owner_wake) = MacDriver::new(&DriverCfg::new()).expect("owner driver");
  let (other, _other_wake) = MacDriver::new(&DriverCfg::new()).expect("other driver");
  let watch = owner
    .dir_watch_open(vp(&tmp.dir), WatchFilter::ALL)
    .expect("open dir watch");
  let err = other
    .dir_watch_close(watch)
    .expect_err("a foreign close must be rejected");
  assert_eq!(
    err.kind(),
    io::ErrorKind::InvalidInput,
    "a foreign close reports InvalidInput"
  );
  let again = owner
    .dir_watch_open(vp(&tmp.dir), WatchFilter::ALL)
    .expect("reopen on the owning driver");
  owner.dir_watch_close(again).expect("close the new watch");
}

#[test]
fn raw_fd_wait_pipe_rw_and_hup() {
  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::new(driver);

  exec.block_on(async {
    let (rd, wr) = make_nonblock_pipe();
    let rd_raw = rd.as_raw_fd();
    let wr_raw = wr.as_raw_fd();

    let w_ready = exec
      .driver()
      .raw_fd_wait(wr_raw, RawPollKind::Write)
      .await
      .expect("wait write");
    assert!(w_ready.writable);

    let t = thread::spawn(move || {
      thread::sleep(Duration::from_millis(25));
      let msg = b"ping";
      // SAFETY: `msg` is 4 readable bytes and `wr` stays live across write.
      let wrote = unsafe { write(wr.as_raw_fd(), msg.as_ptr().cast(), msg.len()) };
      assert_eq!(wrote, 4);
      thread::sleep(Duration::from_millis(40));
      drop(wr);
    });

    let r_ready = exec
      .driver()
      .raw_fd_wait(rd_raw, RawPollKind::Read)
      .await
      .expect("wait read");
    assert!(r_ready.readable);

    // Ensure `raw_fd_wait` did not consume any bytes from the pipe.
    let mut buf = [0u8; 4];
    // SAFETY: `buf` is 4 writable bytes on live `rd_raw`.
    let n = unsafe { read(rd_raw, buf.as_mut_ptr().cast(), buf.len()) };
    assert_eq!(n, 4);
    assert_eq!(&buf, b"ping");

    let hup_ready = exec
      .driver()
      .raw_fd_wait(rd_raw, RawPollKind::ReadWrite)
      .await
      .expect("wait hup");
    assert!(hup_ready.hup);
    t.join().expect("writer join");
  });
}

use std::path::Path as StdPath;

use hio_trait::PathView;

/// Borrows `path` as the contract view.
fn vp<T: AsRef<StdPath> + ?Sized>(path: &T) -> PathView<'_> {
  PathView::from(path.as_ref())
}

/// Locks the rejection of a raw watch on a descriptor the loop adopted as a
/// socket: a same-ident knote would silently replace the socket filter's
/// `udata` and the socket would never report readiness again.
#[test]
#[cfg(feature = "net")]
fn raw_fd_wait_rejects_a_socket_of_this_loop() {
  use std::io::ErrorKind;

  use hio_trait::{Domain, NetDriver, SockCfg, SockType};

  let (driver, _wake) = MacDriver::new(&DriverCfg::new()).expect("driver");
  let exec = Executor::new(driver);

  exec.block_on(async {
    let sock = exec
      .driver()
      .sock_adopt(
        exec
          .driver()
          .sock_open(Domain::V4, SockType::Stream, &SockCfg::new())
          .expect("open sock"),
      )
      .expect("adopt sock");
    let err = exec
      .driver()
      .raw_fd_wait(sock.as_raw_fd(), RawPollKind::Read)
      .await
      .expect_err("an adopted socket is refused");
    assert_eq!(
      err.kind(),
      ErrorKind::InvalidInput,
      "the rejection is an invalid-input error"
    );
  });
}
