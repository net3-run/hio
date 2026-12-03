#![cfg(all(unix, feature = "uds"))]
#![cfg(not(miri))]

//! `SCM_RIGHTS` control-message build and extraction against real descriptors.

use std::{
  io,
  mem::{size_of, size_of_val, zeroed},
  os::fd::RawFd,
};

use hio_posix::uds_pass::{CmsgPassBuf, extract_pass_fd_li, fill_pass_cmsg, validate_send_pass};
use libc::{CMSG_SPACE, F_GETFD, MSG_CTRUNC, c_uint, fcntl, msghdr};

/// Creates one pipe and returns its two descriptors.
fn pipe_fd() -> [RawFd; 2] {
  let mut fd_li = [0 as RawFd; 2];
  // SAFETY: `fd_li` holds two writable slots and a successful call fills both.
  assert_eq!(unsafe { libc::pipe(fd_li.as_mut_ptr()) }, 0);
  fd_li
}

/// Whether `fd` is still an open descriptor.
fn is_open(fd: RawFd) -> bool {
  // SAFETY: `F_GETFD` only reads the descriptor flags.
  (unsafe { fcntl(fd, F_GETFD) }) >= 0
}

/// Closes `fd`, ignoring an already-closed descriptor.
fn close_fd(fd: RawFd) {
  // SAFETY: `fd` is owned by this test and closed at most once.
  unsafe {
    let _ = libc::close(fd);
  }
}

/// Whether the pipe write end `peer_wr` reports `POLLERR` or `POLLHUP`
/// because the read end it was created with is closed in the kernel.
///
/// Linux reports `POLLERR` for that condition while Darwin reports
/// `POLLHUP`; neither flag is set while the read end stays open.
///
/// `POLLOUT` is requested because XNU skips polling pipe state entirely when
/// `events == 0`, so an empty event mask never surfaces the peer closure
/// there. Requesting `POLLOUT` does not affect the outcome when the read end
/// is still open: neither platform sets `POLLERR` or `POLLHUP`.
///
/// This survives a concurrent unit test that reuses a closed descriptor
/// number, because the peer is still owned by this test and the reported
/// error is a property of the pipe pair, not of the reused number.
fn peer_closed(peer_wr: RawFd) -> bool {
  loop {
    let mut pfd = libc::pollfd {
      fd: peer_wr,
      events: libc::POLLOUT,
      revents: 0,
    };
    // SAFETY: `pfd` names one descriptor this test owns and stays writable
    // for the whole call, and the zero timeout keeps the call non-blocking.
    let rc = unsafe { libc::poll(&raw mut pfd, 1, 0) };
    if rc >= 0 {
      return (pfd.revents & (libc::POLLERR | libc::POLLHUP)) != 0;
    }
    if io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
      return false;
    }
  }
}

#[test]
fn extract_round_trip() {
  let first = pipe_fd();
  let second = pipe_fd();
  let handle_li = [first[0], first[1], second[0], second[1]];
  assert_eq!(
    validate_send_pass(1, &handle_li).expect("validation failed"),
    // SAFETY: `CMSG_SPACE` takes a byte count that fits `c_uint`.
    unsafe { CMSG_SPACE(size_of_val(&handle_li) as c_uint) } as usize
  );

  let mut cbuf = CmsgPassBuf::zeroed();
  // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
  // every field the kernel reads is assigned below.
  let mut msg: msghdr = unsafe { zeroed() };
  fill_pass_cmsg(&mut msg, &mut cbuf, &handle_li).expect("control message build failed");

  // SAFETY: `msg` names the live `cbuf` control buffer, which stays in scope
  // for the whole call.
  let got =
    unsafe { extract_pass_fd_li(&msg, CmsgPassBuf::capacity()) }.expect("extraction failed");
  assert_eq!(got, handle_li);
  for &fd in &got {
    assert!(is_open(fd), "extracted descriptor {fd} is closed");
  }
  got.iter().copied().for_each(close_fd);
}

#[test]
fn truncation_closes_partial_handle() {
  let first = pipe_fd();
  let second = pipe_fd();
  let keep = pipe_fd();
  // Only the read ends of `first` and `second` fit the truncated control
  // message, so those two are the descriptors the extraction must close. The
  // write ends stay open and owned by this test, and `keep` proves the rest
  // of the offered list is left untouched.
  let handle_li = [first[0], second[0], keep[0], keep[1]];

  let mut cbuf = CmsgPassBuf::zeroed();
  // SAFETY: `msghdr` is a plain C structure that is valid when zeroed, and
  // every field the kernel reads is assigned below.
  let mut msg: msghdr = unsafe { zeroed() };
  fill_pass_cmsg(&mut msg, &mut cbuf, &handle_li).expect("control message build failed");

  // Offer room for only two descriptors and report the truncation the kernel
  // sets when it drops the rest of the control message.
  // SAFETY: `CMSG_SPACE` takes a byte count that fits `c_uint`.
  msg.msg_controllen = unsafe { CMSG_SPACE(size_of::<RawFd>() as c_uint * 2) } as _;
  msg.msg_flags = MSG_CTRUNC;

  // Both write ends are still open and the extraction has not run yet, so
  // neither peer may report hangup or error while its read end is alive.
  // That baseline proves the report seen after extraction is caused by the
  // extraction closing the two read ends.
  assert!(
    !peer_closed(first[1]) && !peer_closed(second[1]),
    "pipe write end reported a closed peer before extraction"
  );

  // SAFETY: `msg` names the live `cbuf` control buffer, which stays in scope
  // for the whole call.
  let err = unsafe { extract_pass_fd_li(&msg, CmsgPassBuf::capacity()) }
    .expect_err("truncated control message was accepted");
  assert_eq!(err.kind(), io::ErrorKind::InvalidData);

  // The closed read ends are proven through their still-open write ends: a
  // `POLLERR` (Linux) or `POLLHUP` (Darwin) report cannot come from a
  // descriptor number reused by another test thread, unlike an `F_GETFD`
  // probe of the closed number itself.
  for &peer_wr in &[first[1], second[1]] {
    assert!(
      peer_closed(peer_wr),
      "truncated descriptor peer {peer_wr} did not report hangup or error"
    );
    close_fd(peer_wr);
  }
  for &fd in &handle_li[2..] {
    assert!(is_open(fd), "descriptor {fd} was closed without extraction");
    close_fd(fd);
  }
}
