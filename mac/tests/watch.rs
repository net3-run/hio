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
  env, fs,
  os::fd::{AsRawFd, FromRawFd, OwnedFd},
  path::PathBuf,
  process::{self, Command, Stdio},
  sync::atomic::{AtomicU64, Ordering},
  thread,
  time::Duration,
};

use hio_exec::{Executor, sleep};
use hio_mac::MacDriver;
use hio_trait::{DirEventKind, DriverCfg, ProcExitStatus, RawPollKind, WatchDriver, WatchFilter};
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
fn dir_watch_vnode_dirty_and_bounded_snapshot_overflow() {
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

    // Bounded snapshot mode with cap = 2 overflows cleanly when 3 files are present.
    let snap_watch = exec
      .driver()
      .dir_watch_open(vp(&tmp.dir), WatchFilter::ALL)
      .expect("open snap watch")
      .with_snap_cap(2);
    let d_clone = tmp.dir.clone();
    let writer = thread::spawn(move || {
      thread::sleep(Duration::from_millis(25));
      fs::write(d_clone.join("f1"), b"1").expect("f1");
      fs::write(d_clone.join("f2"), b"2").expect("f2");
      fs::write(d_clone.join("f3"), b"3").expect("f3");
    });

    // EVFILT_VNODE may surface f1 before f2/f3 complete, so poll until Overflow arrives.
    let mut snap_ev_li = Vec::new();
    let mut saw_overflow = false;
    for _ in 0..8 {
      let _ = exec
        .driver()
        .dir_watch_next(&snap_watch, &mut snap_ev_li)
        .await
        .expect("snap next");
      if snap_ev_li.iter().any(|e| e.kind == DirEventKind::Overflow) {
        saw_overflow = true;
        break;
      }
    }
    writer.join().expect("writer join");
    assert!(
      saw_overflow,
      "expected Overflow when entry count exceeds snap_cap(2), last batch: {snap_ev_li:?}"
    );
    exec
      .driver()
      .dir_watch_close(snap_watch)
      .expect("close snap");
  });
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
