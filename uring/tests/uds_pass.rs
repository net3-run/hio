#![cfg(all(target_os = "linux", feature = "uds"))]
#![cfg(not(miri))]

//! `SCM_RIGHTS` handle passing on the completion loop.
//!
//! A receive reads its descriptor list out of the message control buffer, which
//! lives inside the boxed per-request state. This case sends several handles
//! together with a payload and reads every received handle back, so a control
//! buffer that is walked after its owner is released fails here instead of in
//! production.

#![expect(
  clippy::disallowed_macros,
  reason = "the test binary reports a skipped kernel path on stderr"
)]
use std::{
  env, fs,
  future::Future,
  ops::Deref,
  os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd},
  path::{Path, PathBuf},
  pin::pin,
  process,
  rc::Rc,
  task::{Context, Poll, Waker},
  time::{Duration, Instant},
};

use hio_trait::{
  DriverCfg, ErrorKind, IoDriver, NetDriver, PathView, UdsDriver, UdsHandlePassDriver,
};
use hio_uring::UringDriver;
use libc::{F_GETFD, c_void, fcntl, memfd_create, pread};

/// Wall-clock bound of one asynchronous operation.
const OP_TIMEOUT: Duration = Duration::from_secs(10);

/// Sleep slice used between completion polls.
const WAIT_SLICE: Duration = Duration::from_millis(5);

/// Creates one completion-loop driver, or `None` when the host cannot run it.
fn new_driver() -> Option<Rc<UringDriver>> {
  match UringDriver::new(&DriverCfg::new()) {
    Ok((driver, _wake)) => Some(driver),
    Err(err)
      if matches!(
        err.kind(),
        ErrorKind::Unsupported | ErrorKind::PermissionDenied
      ) || matches!(
        err.raw_os_error(),
        Some(libc::ENOSYS | libc::EPERM | libc::EACCES | libc::ENOMEM)
      ) =>
    {
      eprintln!("skipping io_uring: {err}");
      None
    }
    Err(err) => panic!("io_uring driver creation failed: {err}"),
  }
}

/// Drives `fut` to completion on `driver`, waiting between polls.
fn block_on<F: Future>(driver: &UringDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  let deadline = Instant::now() + OP_TIMEOUT;
  loop {
    match fut.as_mut().poll(&mut cx) {
      Poll::Ready(out) => return out,
      Poll::Pending => {
        assert!(Instant::now() < deadline, "operation did not complete");
        driver.submit_wait(Some(WAIT_SLICE)).expect("wait failed");
      }
    }
  }
}

/// Borrows `path` as the contract view.
fn view(path: &Path) -> PathView<'_> {
  PathView::from(path)
}

/// Anonymous in-memory file carrying `body`.
fn mem_fd(body: &[u8]) -> OwnedFd {
  let name = c"hio_uds_pass".as_ptr();
  // SAFETY: `name` is a valid NUL-terminated string and no flags are set.
  let fd = unsafe { memfd_create(name, 0) };
  assert!(fd >= 0, "memfd creation failed");
  // SAFETY: `fd` is a fresh descriptor owned by this value.
  let fd = unsafe { OwnedFd::from_raw_fd(fd) };
  // SAFETY: `body` is readable and `fd` is an open file.
  let wrote = unsafe { libc::write(fd.as_raw_fd(), body.as_ptr().cast::<c_void>(), body.len()) };
  assert_eq!(wrote as usize, body.len(), "memfd write failed");
  fd
}

/// Reads the whole content of an open descriptor.
fn read_all(fd: RawFd) -> Vec<u8> {
  let mut out = vec![0u8; 32];
  // SAFETY: `out` is writable and `fd` is an open file.
  let len = unsafe { pread(fd, out.as_mut_ptr().cast::<c_void>(), out.len(), 0) };
  assert!(len >= 0, "descriptor read failed");
  out.truncate(len as usize);
  out
}

/// Reports whether `fd` still names an open descriptor.
fn is_open(fd: RawFd) -> bool {
  // SAFETY: `F_GETFD` only reads the descriptor flags.
  unsafe { fcntl(fd, F_GETFD) >= 0 }
}

/// Socket file removed when the test ends.
struct SocketPath(PathBuf);

impl SocketPath {
  /// Builds one unused filesystem path under the temporary directory.
  fn new() -> Self {
    Self(env::temp_dir().join(format!("hio_uring_pass_{}.sock", process::id())))
  }
}

impl Deref for SocketPath {
  type Target = Path;

  #[inline]
  fn deref(&self) -> &Path {
    &self.0
  }
}

impl AsRef<Path> for SocketPath {
  #[inline]
  fn as_ref(&self) -> &Path {
    &self.0
  }
}

impl Drop for SocketPath {
  fn drop(&mut self) {
    let _ = fs::remove_file(&self.0);
  }
}

/// Several handles travelling with one payload arrive intact.
#[test]
fn handle_list_round_trip_keeps_payload() {
  let Some(driver) = new_driver() else {
    return;
  };
  let path = SocketPath::new();
  let listener = driver.uds_bind(view(&path)).expect("uds bind failed");
  driver.uds_listen(&listener, 4).expect("uds listen failed");
  let client = block_on(&driver, driver.uds_connect(view(&path))).expect("uds connect failed");
  let unbound = block_on(&driver, driver.uds_accept_unbound(&listener)).expect("uds accept failed");
  let server = driver.sock_adopt(unbound).expect("uds adoption failed");

  let first = mem_fd(b"first-handle");
  let second = mem_fd(b"second-handle");
  let handle_li = [first.as_raw_fd(), second.as_raw_fd()];
  let payload = b"payload-with-handles";
  let (res, _payload) = block_on(
    &driver,
    driver.uds_send_with_handle(&client, payload.to_vec(), &handle_li),
  );
  assert_eq!(res.expect("handle send failed"), payload.len());

  let mut out_handle_li = Vec::new();
  let (res, got) = block_on(
    &driver,
    driver.uds_recv_with_handle(&server, vec![0u8; 64], &mut out_handle_li),
  );
  let got_len = res.expect("handle receive failed");
  assert_eq!(&got[..got_len], payload, "payload bytes changed");
  assert_eq!(
    out_handle_li.len(),
    handle_li.len(),
    "descriptor count mismatch"
  );
  assert_eq!(read_all(out_handle_li[0]), b"first-handle".as_slice());
  assert_eq!(read_all(out_handle_li[1]), b"second-handle".as_slice());

  let recv_li: Vec<OwnedFd> = out_handle_li
    .iter()
    .map(|&fd| {
      // SAFETY: each received descriptor is owned by this completion.
      unsafe { OwnedFd::from_raw_fd(fd) }
    })
    .collect();
  drop(recv_li);
  for &fd in &out_handle_li {
    assert!(!is_open(fd), "a received descriptor leaked");
  }
  assert!(is_open(handle_li[0]), "a sent handle was closed");
  assert!(is_open(handle_li[1]), "a sent handle was closed");

  // Closing the connection proves the descriptors handed out are the only
  // kernel-visible side effect of the exchange.
  block_on(&driver, driver.sock_close(client)).expect("client close failed");
  block_on(&driver, driver.sock_close(server)).expect("server close failed");
  block_on(&driver, driver.sock_close(listener)).expect("listener close failed");
}
